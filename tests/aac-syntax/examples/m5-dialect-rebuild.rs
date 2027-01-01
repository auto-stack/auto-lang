//! PLAN-1461: M5 AutoParser dialect plugin & independent clean-directory rebuild.
//!
//! Connects:
//!   1. Declarative version manifests (`m5-dialect-rebuild-manifest/1`) rebuilt in
//!      empty clean directories with zero workspace fallback or stale cache reuse.
//!   2. Parser-028 pure Auto direct overlay reader (`overlay_reader.at` on AV)
//!      reading real overlays (`auto-age.at`, `auto-ui-component.at`) from raw
//!      UTF-8 bytes, checking byte spans & variants, explicitly rejecting out-of-
//!      subset overlays (`ERR_UNSUPPORTED`), and cross-checking against independent
//!      Rust `ace_syntax_grammar::compile_profile_overlay`.
//!   3. Real binary `APG1` (container v1) and `APG2` (container v2 + `OVM1` overlay
//!      manifest) encoding, BLAKE3/ABI/OVM1 decoding, and generated Auto
//!      `rt_validate_apg_header` verification on AV.
//!   4. Real generated AACE frontend closure loading (`reopen_assembled_profile`)
//!      with observable CST/AST/diagnostic/byte-range differences across base vs
//!      overlay/extended generations (`auto-plain` APG1 -> `auto` APG2, `age-h0` ->
//!      `age-component`), verified byte-for-byte against independent Rust
//!      `ace_syntax_runtime`.
//!   5. Plugin lifecycle (`verify-plugin`, `switch`, `rollback`, `parse`) with
//!      named bad-package rejections preserving the active generation, cross-process
//!      reopen, PLAN-1444/1459 parse cache isolation, and 1459 `.m5sdk` packaging.
//!
//! Daily tests never invoke `cargo` or `rustc`; external tools (`auto-parser`,
//! `m5-frontend-sdk`, `m5-dialect-rebuild`) must be prepared beforehand or fail
//! with `M5DIALECT-PREPARE-MISSING`.

use std::collections::{BTreeMap, BTreeSet};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::rc::Rc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Duration;
#[path = "m5-platform/mod.rs"]
mod platform;
use platform::{current_target, is_link, TOOL_REL};

use ace_aac_syntax_conformance::m4_profiles::{
    publish_assembled_profile, reopen_assembled_profile, validate_profile_files,
    AACE_FRONTEND_FILES,
};
use ace_aac_syntax_conformance::BUDGET;
use ace_artifacts::codec::ChunkKind;
use ace_artifacts::identity::QueryKey;
use ace_artifacts::store::{ManagedStore, PutRequest, StoreError};
use ace_av::cache::split_units;
use ace_av_core::abc_verify::LoadedModule;
use ace_av_core::av::execute_entry_text;
use ace_av_core::contract::{ExecOutcome, Value, TEXT_STR_ENTRY_CAPABILITY};
use ace_av_core::function_code::FunctionCode;
use ace_av_core::mir::OwnerScope;
#[cfg(not(windows))]
use ace_av_core::platform_io::LinuxPlatformIo;
#[cfg(windows)]
use ace_av_core::platform_io::Win32PlatformIo;
use ace_av_core::program_snapshot::ProgramSnapshot;
use ace_av_core::{decode_abc, encode_abc, verify_abc, verify_mir, CancelFlag, ExecLimits};
use ace_core::runtime_contract::sha256_hex;
use ace_core::source::adapter::{compile_program_parts, RUNTIME_TEXT_CAPABILITY};
use ace_core::source::packages::{
    AssemblyBackend, PackageAssemblyContext, PackageModuleInput, ProviderChoice, TargetOs,
    PACKAGES_CAPABILITY,
};
use ace_core::source::parse_program_with;
use ace_core::source::SourceProfile;
use ace_core::verify::verify_auto_language;
use ace_lowering::{lower_checked_ac_auto_package_with_init, lower_checked_auto_language};
use ace_syntax_grammar::{compile_profile_overlay, inspect_overlay_header};
use ace_syntax_runtime::cst::{CstTree, FLAG_TRIVIA, NO_FIELD};
use ace_syntax_runtime::lexer::CompiledScanner;
use ace_syntax_runtime::parse::{parse_snapshot_with_ctx, CtxTokenText, ParseOutput};
use ace_syntax_runtime::program::{
    Budget, GrammarProgram, KIND_CALL, KIND_ERROR, KIND_MISSING, KIND_POSTFIX, RULE_KIND_BASE,
    TOKEN_KIND_BASE,
};
use ace_syntax_runtime::program_codec::{decode_program, encode_canonical, LoadBudget};
use ace_syntax_runtime::snapshot::{PageStore, Snapshot};
use ace_syntax_runtime::{
    GRAMMAR_SCHEMA_VERSION_STR, GRAMMAR_SCHEMA_VERSION_V2_STR, PARSER_ABI_VERSION,
    PARSER_ABI_VERSION_V4, RUNTIME_VERSION, SCANNER_ABI_VERSION, SCANNER_ABI_VERSION_V3,
};
use serde_json::{json, Value as JsonValue};

const MANIFEST_SCHEMA: &str = "m5-dialect-rebuild-manifest/1";
const OVERLAY_READER_SHA256: &str =
    "c153552143cd70c2bd28b9f2cf77df22f05f787cc31862d87e7d13bf167c8d34";
const AACE_MAX_VERIFY_ANALYSIS_BYTES: u64 = 16 * 1024 * 1024;

const APG_MAGIC: [u8; 4] = *b"APG1";
const APG_CONTAINER_VERSION_V1: u16 = 1;
const APG_CONTAINER_VERSION_V2: u16 = 2;
const APG_CHECKSUM_LEN: usize = 32;
const OVM_MAGIC: [u8; 4] = *b"OVM1";
const OVM_VERSION: u16 = 1;
const FLAG_HAS_HIGHLIGHT: u16 = 1 << 0;
const FLAG_HAS_FOLD: u16 = 1 << 1;
const FLAG_HAS_INJECTION: u16 = 1 << 2;
const FLAG_HAS_OUTLINE: u16 = 1 << 3;
const FLAG_HAS_OVERLAY: u16 = 1 << 4;
const FLAG_HAS_SYMBOLS: u16 = 1 << 5;

const EXPECTED_FACT_KEYS: [&str; 11] = [
    "grammar.name",
    "grammar.revision",
    "grammar.extends",
    "contextual.id",
    "contextual.spelling",
    "contextual.token",
    "contextual.role",
    "rule.name",
    "rule.step.of",
    "rule.step.resolved",
    "rule.step.field",
];

// Embedded read-only PLAN-1444/1459 cache modules (never modified here).
const CACHE_DRIVER_SOURCE: &str = include_str!("m5-frontend-cache-driver.at");
const FRONTEND_CACHE_SOURCE: &str = include_str!("../../../aac/store/frontend_cache.at");
const STORE_SOURCE: &str = include_str!("../../../aac/store/store.at");
const QUERY_SOURCE: &str = include_str!("../../../aac/driver/query.at");
const DIGEST_SOURCE: &str = include_str!("../../../aac/support/digest.at");

const CACHE_LAYER: &str = "ac1461-dialect-cst/v1";
const CACHE_ROOT_KIND: &str = "cst-record";
const CACHE_PROFILE_ID: &str = "ace-impl/gen0-av/1";
const CACHE_BUILD_SCHEMA: &str = "aac-build/1";
const CACHE_BRIDGE: &str = "aace-bridge/packages-av/1";
const CACHE_QUERY_KIND: &str = "parse-cst";
const CACHE_PROTOCOL: &str = "M5FC-AUTO/1";
const CACHE_VALID_SECONDS: u64 = 30 * 24 * 60 * 60;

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

const APG_HDR_CHECKER_AT: &str = r#"
fn apg_parse_csv_bytes(raw str) List<int> {
    var out = List<int>.new()
    let n = raw.len()
    var i = 0
    var cur = 0
    var have = 0
    for (i < n) {
        let cp = raw.char_at(i).to_codepoint()
        if (cp >= 48 && cp <= 57) {
            cur = cur * 10 + (cp - 48)
            have = 1
        } else {
            if (have != 0) {
                out.push(cur)
                cur = 0
                have = 0
            }
        }
        i = i + 1
    }
    if (have != 0) {
        out.push(cur)
    }
    return out
}

pub fn check_apg_hdr(raw str) Str {
    let bytes = apg_parse_csv_bytes(raw)
    let rc = rt_validate_apg_header(bytes)
    return rt_int_to_str(rc)
}
"#;

const DIALECT_PARSE_DRIVER_AT: &str = r#"use app.paged.paged_new
use app.paged.paged_len
use app.profile_identity.config_name
use app.profile_identity.profile_name
use app.profile_identity.generator_commit
use app.profile_identity.grammar_source_sha256
use app.profile_identity.grammar_name as locked_grammar_name
use app.profile_identity.grammar_id as locked_grammar_id
use app.profile_identity.source_hash as locked_source_hash
use app.profile_identity.domain_map_hash as locked_domain_hash
use app.profile_identity.overlay_list as locked_overlays
use app.profile_identity.modules_digest as locked_modules
use app.profile_identity.contract_version as locked_contract
use app.profile_identity.codec_version as locked_codec
use app.profile_identity.internal_page_elems as locked_internal_page
use app.profile_identity.host_page_elems as locked_host_page
use app.profile_identity.max_source_bytes as locked_max_source
use app.aace_frontend_rt.rt_str_to_paged_bytes
use app.aace_frontend_rt.paged_to_host_checked
use app.aace_frontend_rt.rt_int_to_str
use app.aace_frontend_rt.rt_validate_apg_header
use app.semantic_tree.active_frontend_contract
use app.semantic_frontend.frontend_grammar_name
use app.semantic_frontend.frontend_domain_map_hash
use app.semantic_frontend.frontend_codec_version
use app.semantic_frontend.frontend_overlay_count
use app.semantic_frontend.frontend_n_domain_roles
use app.semantic_frontend.frontend_parse_semantic_source
use app.semantic_frontend.frontend_observe_semantic_source
use app.semantic_frontend.frontend_cst_canonical
use app.semantic_frontend.frontend_ast_canonical
use app.semantic_frontend.frontend_render_diagnostics
use app.semantic_frontend.frontend_ast_stride
use app.semantic_frontend.frontend_rule_name
use app.semantic_frontend.frontend_n_rules
use app.semantic_frontend.frontend_n_tokens
use app.semantic_frontend.frontend_n_fields
use app.semantic_frontend.frontend_find_rule_kind
use app.semantic_frontend.frontend_extract_domain_role_rows
use std.env.get
use std.file.read_text
use std.file.write_text
use std.file.append_text

fn write_chunked(path Str, content Str) int {
    let rc0 = write_text(path.clone(), "")
    if (rc0 != 0) { return -1 }
    let n = content.len()
    var pos = 0
    for (pos < n) {
        var stop = pos + 400
        if (stop > n) { stop = n }
        let chunk = content.slice(pos, stop).clone()
        let rc = append_text(path.clone(), chunk)
        if (rc != 0) { return -1 }
        pos = stop
    }
    return 0
}

fn parse_csv_bytes(raw Str) List<int> {
    var out = List<int>.new()
    let n = raw.len()
    var i = 0
    var cur = 0
    var have = 0
    for (i < n) {
        let cp = raw.char_at(i).to_codepoint()
        if (cp >= 48 && cp <= 57) {
            cur = cur * 10 + (cp - 48)
            have = 1
        } else {
            if (have != 0) {
                out.push(cur)
                cur = 0
                have = 0
            }
        }
        i = i + 1
    }
    if (have != 0) {
        out.push(cur)
    }
    return out
}

fn host_src(s Str) List<List<int>> {
    let internal = rt_str_to_paged_bytes(s)
    var host = paged_new()
    let _n = paged_to_host_checked(internal, host)
    return host
}

fn main() int {
    let out_path = get("M5DR_OUT")
    let apg_raw = get("M5DR_APG_HDR")
    let apg_bytes = parse_csv_bytes(apg_raw)
    let apg_rc = rt_validate_apg_header(apg_bytes)
    let src_path = get("M5DR_SOURCE_PATH")
    let src = read_text(src_path)
    var pg = List<int>.new()
    var firsts = paged_new()
    var nullable = paged_new()
    var meta = List<int>.new()
    meta.push(0)
    var trees = paged_new()
    var edges = paged_new()
    var decls = paged_new()
    var rows = paged_new()
    var diags = paged_new()
    var caps = paged_new()
    let wrapped = host_src(src)
    var rws = paged_new()
    var rds = paged_new()
    let strict_rc = frontend_parse_semantic_source(pg, 0, wrapped, 0, 0, rws, rds, firsts, nullable)
    let strict_rows = paged_len(rws) / frontend_ast_stride()
    let strict_diags = paged_len(rds) / 4
    let obs_rc = frontend_observe_semantic_source(pg, 0, wrapped, 0, 0, meta, trees, edges, decls, rows, diags, caps)
    var out = "APG_HDR|rc=" + rt_int_to_str(apg_rc) + "\n"
    out = out + "IDENTITY|id=generated-auto-av grammar_name=" + frontend_grammar_name() + " grammar_id=" + locked_grammar_id() + " source_hash=" + locked_source_hash() + " domain_hash=" + frontend_domain_map_hash() + " contract=" + rt_int_to_str(active_frontend_contract()) + " codec=" + rt_int_to_str(frontend_codec_version()) + " internal_page=" + rt_int_to_str(locked_internal_page()) + " host_page=" + rt_int_to_str(locked_host_page()) + " max_source=" + rt_int_to_str(locked_max_source()) + " rules=" + rt_int_to_str(frontend_n_rules(pg)) + " tokens=" + rt_int_to_str(frontend_n_tokens(pg)) + " fields=" + rt_int_to_str(frontend_n_fields(pg)) + " domain_roles=" + rt_int_to_str(frontend_n_domain_roles()) + " overlays_n=" + rt_int_to_str(frontend_overlay_count()) + "\n"
    out = out + "LOCKED|config=" + config_name() + " profile=" + profile_name() + " generator=" + generator_commit()
    out = out + " grammar_sha=" + grammar_source_sha256() + " grammar_name=" + locked_grammar_name()
    out = out + " grammar_id=" + locked_grammar_id() + " source_hash=" + locked_source_hash()
    out = out + " domain_hash=" + locked_domain_hash() + " overlays=" + locked_overlays()
    out = out + " modules=" + locked_modules() + " contract=" + rt_int_to_str(locked_contract()) + " codec=" + rt_int_to_str(locked_codec())
    out = out + " internal_page=" + rt_int_to_str(locked_internal_page()) + " host_page=" + rt_int_to_str(locked_host_page())
    out = out + " max_source=" + rt_int_to_str(locked_max_source()) + "\n"
    out = out + "STRICT|rc=" + rt_int_to_str(strict_rc) + " rows=" + rt_int_to_str(strict_rows) + " diags=" + rt_int_to_str(strict_diags) + "\n"
    out = out + "OBSERVE|rc=" + rt_int_to_str(obs_rc) + " root=" + rt_int_to_str(meta.get(0))
    out = out + " cst_nodes=" + rt_int_to_str(paged_len(trees) / 8) + " edges=" + rt_int_to_str(paged_len(edges) / 2)
    out = out + " rows=" + rt_int_to_str(obs_rc) + " diags=" + rt_int_to_str(paged_len(diags) / 4) + "\n"
    out = out + "CST\n" + frontend_cst_canonical(trees, edges, decls, meta.get(0)) + "DIAGS\n" + frontend_render_diagnostics(diags)
    out = out + frontend_ast_canonical(rows)
    var rrows = paged_new()
    let nrr = frontend_extract_domain_role_rows(rows, rrows)
    out = out + "ROLES|n=" + rt_int_to_str(nrr) + "\n"
    out = out + "QUERY|n_rules=" + rt_int_to_str(frontend_n_rules(pg))
    out = out + " first_rule=" + frontend_rule_name(pg, 0)
    out = out + " find_fn=" + rt_int_to_str(frontend_find_rule_kind(pg, "fn-item"))
    out = out + " n_domain_roles=" + rt_int_to_str(frontend_n_domain_roles()) + "\n"
    return write_chunked(out_path, out)
}
"#;

static SCRATCH_SEQ: AtomicU64 = AtomicU64::new(0);

// ---------------------------------------------------------------------------
// Utility helpers
// ---------------------------------------------------------------------------

fn blake3_hex(bytes: &[u8]) -> String {
    blake3::hash(bytes).to_hex().to_string()
}

fn current_host() -> String {
    format!("{}/{}", std::env::consts::OS, std::env::consts::ARCH)
}

fn ensure_abs(path: &Path, label: &str) -> Result<(), String> {
    if !path.is_absolute() {
        return Err(format!("{label} must be absolute: {}", path.display()));
    }
    Ok(())
}

fn reject_linked_path(path: &Path) -> Result<(), String> {
    for ancestor in path.ancestors() {
        match std::fs::symlink_metadata(ancestor) {
            Ok(meta) if is_link(&meta) => {
                return Err(format!("linked plugin path: {}", ancestor.display()))
            }
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => {
                return Err(format!("stat {}: {e}", ancestor.display()))
            }
            _ => {}
        }
    }
    Ok(())
}

fn read_regular_file(path: &Path, label: &str) -> Result<Vec<u8>, String> {
    let meta = std::fs::symlink_metadata(path)
        .map_err(|e| format!("{label} missing/unreadable {}: {e}", path.display()))?;
    if is_link(&meta) {
        return Err(format!("{label} must not be a symlink: {}", path.display()));
    }
    if !meta.file_type().is_file() {
        return Err(format!("{label} is not a regular file: {}", path.display()));
    }
    std::fs::read(path).map_err(|e| format!("read {label} {}: {e}", path.display()))
}

fn read_regular_utf8(path: &Path, label: &str) -> Result<String, String> {
    let bytes = read_regular_file(path, label)?;
    String::from_utf8(bytes).map_err(|e| format!("{label} is not valid UTF-8: {e}"))
}

fn write_atomic_file(path: &Path, bytes: &[u8]) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|e| format!("create parent {}: {e}", parent.display()))?;
    }
    let tmp = path.with_extension(format!(
        "tmp-{}-{}",
        std::process::id(),
        SCRATCH_SEQ.fetch_add(1, Ordering::Relaxed)
    ));
    let mut f = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&tmp)
        .map_err(|e| format!("create {}: {e}", tmp.display()))?;
    f.write_all(bytes)
        .map_err(|e| format!("write {}: {e}", tmp.display()))?;
    f.sync_all()
        .map_err(|e| format!("sync {}: {e}", tmp.display()))?;
    drop(f);
    std::fs::rename(&tmp, path)
        .map_err(|e| format!("rename {} -> {}: {e}", tmp.display(), path.display()))
}

fn ensure_empty_or_absent_out_dir(out: &Path) -> Result<(), String> {
    ensure_abs(out, "output directory")?;
    match std::fs::symlink_metadata(out) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Ok(meta) => {
            if is_link(&meta) || !meta.file_type().is_dir() {
                return Err(format!(
                    "ERR_NONEMPTY_OUT: output path exists and is not an empty directory: {}",
                    out.display()
                ));
            }
            let mut entries = std::fs::read_dir(out)
                .map_err(|e| format!("read output dir {}: {e}", out.display()))?;
            if entries.next().is_some() {
                return Err(format!(
                    "ERR_NONEMPTY_OUT: output directory is not empty: {}",
                    out.display()
                ));
            }
            Ok(())
        }
        Err(e) => Err(format!("stat output dir {}: {e}", out.display())),
    }
}

fn run_on_big_stack<T: Send + 'static, F: FnOnce() -> Result<T, String> + Send + 'static>(
    f: F,
) -> Result<T, String> {
    let handle = std::thread::Builder::new()
        .name("m5-dialect-rebuild".into())
        .stack_size(32 * 1024 * 1024)
        .spawn(f)
        .map_err(|e| format!("spawn worker thread: {e}"))?;
    handle
        .join()
        .map_err(|_| "worker thread panicked".to_string())?
}

struct ScratchDir {
    path: PathBuf,
}

impl ScratchDir {
    fn new(tag: &str) -> Result<Self, String> {
        let base = ace_aac_syntax_conformance::scratch_root();
        let seq = SCRATCH_SEQ.fetch_add(1, Ordering::Relaxed);
        let path = base.join(format!("m5dr-{tag}-{}-{seq}", std::process::id()));
        let _ = std::fs::remove_dir_all(&path);
        std::fs::create_dir_all(&path)
            .map_err(|e| format!("create scratch {}: {e}", path.display()))?;
        Ok(Self { path })
    }
}

impl Drop for ScratchDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.path);
    }
}

fn copy_dir_recursive(src: &Path, dst: &Path) -> Result<(), String> {
    std::fs::create_dir_all(dst).map_err(|e| format!("create {}: {e}", dst.display()))?;
    let mut entries: Vec<PathBuf> = std::fs::read_dir(src)
        .map_err(|e| format!("read {}: {e}", src.display()))?
        .map(|r| r.map(|e| e.path()))
        .collect::<Result<Vec<_>, _>>()
        .map_err(|e| format!("list {}: {e}", src.display()))?;
    entries.sort();
    for p in entries {
        let meta =
            std::fs::symlink_metadata(&p).map_err(|e| format!("stat {}: {e}", p.display()))?;
        if is_link(&meta) {
            return Err(format!(
                "symlink forbidden in input/package: {}",
                p.display()
            ));
        }
        let target = dst.join(p.file_name().ok_or("missing file name")?);
        if meta.file_type().is_dir() {
            copy_dir_recursive(&p, &target)?;
        } else if meta.file_type().is_file() {
            std::fs::copy(&p, &target)
                .map_err(|e| format!("copy {} -> {}: {e}", p.display(), target.display()))?;
        } else {
            return Err(format!("unsupported non-file entry: {}", p.display()));
        }
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// Declarative version manifest (`m5-dialect-rebuild-manifest/1`)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Eq)]
struct OverlaySpec {
    name: String,
    revision: u64,
    path: String,
    sha256: String,
    blake3: String,
    reader_subset: String,
    expected_reader_error: Option<String>,
    expected_reader_detail: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct ModuleLockSpec {
    name: String,
    bytes: usize,
    sha256: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct AbiSpec {
    schema_version: String,
    runtime_version: String,
    scanner_abi_version: String,
    parser_abi_version: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct RebuildManifest {
    schema: String,
    input_group: String,
    generation: String,
    config: String,
    profile: String,
    grammar_name_base: String,
    grammar_path: String,
    grammar_sha256: String,
    grammar_blake3: String,
    overlays: Vec<OverlaySpec>,
    reader_source_commit: String,
    reader_adopted_commit: String,
    reader_path: String,
    reader_sha256: String,
    abi: AbiSpec,
    domain_map_hash: String,
    n_domain_roles: u32,
    container_format: String,
    container_version: u16,
    has_ovm1: bool,
    full_grammar_name: String,
    grammar_id: String,
    apg_expected_bytes: usize,
    apg_expected_blake3: String,
    generator: String,
    generator_commit: String,
    contract_version: u32,
    codec_version: u32,
    source_hash: String,
    bundle_dir: String,
    files: Vec<ModuleLockSpec>,
    runtime_host: String,
    target_triple: String,
}

fn json_str<'a>(v: &'a JsonValue, key: &str) -> Result<&'a str, String> {
    v.get(key)
        .and_then(|x| x.as_str())
        .ok_or_else(|| format!("manifest missing string field `{key}`"))
}

fn json_u64(v: &JsonValue, key: &str) -> Result<u64, String> {
    v.get(key)
        .and_then(|x| x.as_u64())
        .ok_or_else(|| format!("manifest missing unsigned int field `{key}`"))
}

fn json_bool(v: &JsonValue, key: &str) -> Result<bool, String> {
    v.get(key)
        .and_then(|x| x.as_bool())
        .ok_or_else(|| format!("manifest missing bool field `{key}`"))
}

fn parse_rebuild_manifest(raw: &str) -> Result<RebuildManifest, String> {
    let v: JsonValue =
        serde_json::from_str(raw).map_err(|e| format!("manifest JSON parse error: {e}"))?;
    let schema = json_str(&v, "schema")?.to_string();
    if schema != MANIFEST_SCHEMA {
        return Err(format!(
            "ERR_SCHEMA_MISMATCH: unsupported manifest schema `{schema}` (expected `{MANIFEST_SCHEMA}`)"
        ));
    }
    let g = v
        .get("grammar")
        .ok_or("manifest missing `grammar` object")?;
    let r = v
        .get("overlay_reader")
        .ok_or("manifest missing `overlay_reader` object")?;
    let a = v.get("abi").ok_or("manifest missing `abi` object")?;
    let dm = v
        .get("domain_mapping")
        .ok_or("manifest missing `domain_mapping` object")?;
    let pc = v
        .get("plugin_container")
        .ok_or("manifest missing `plugin_container` object")?;
    let gf = v
        .get("generated_frontend")
        .ok_or("manifest missing `generated_frontend` object")?;
    let tgt = v.get("target").ok_or("manifest missing `target` object")?;

    if json_str(gf, "generator_commit")?
        != ace_aac_syntax_conformance::m4_profiles::AUTO_PARSER_COMMIT
    {
        return Err("ERR_CLOSURE_DRIFT: unexpected generator identity".into());
    }
    let mut overlays = Vec::new();
    for ov in v
        .get("overlays")
        .and_then(|x| x.as_array())
        .ok_or("manifest missing `overlays` array")?
    {
        overlays.push(OverlaySpec {
            name: json_str(ov, "name")?.to_string(),
            revision: json_u64(ov, "revision")?,
            path: json_str(ov, "path")?.to_string(),
            sha256: json_str(ov, "sha256")?.to_string(),
            blake3: json_str(ov, "blake3")?.to_string(),
            reader_subset: json_str(ov, "reader_subset")?.to_string(),
            expected_reader_error: ov
                .get("expected_reader_error")
                .and_then(|x| x.as_str())
                .map(str::to_string),
            expected_reader_detail: ov
                .get("expected_reader_detail")
                .and_then(|x| x.as_str())
                .map(str::to_string),
        });
    }

    let mut files = Vec::new();
    for f in gf
        .get("files")
        .and_then(|x| x.as_array())
        .ok_or("manifest missing `generated_frontend.files` array")?
    {
        files.push(ModuleLockSpec {
            name: json_str(f, "name")?.to_string(),
            bytes: json_u64(f, "bytes")? as usize,
            sha256: json_str(f, "sha256")?.to_string(),
        });
    }

    Ok(RebuildManifest {
        schema,
        input_group: json_str(&v, "input_group")?.to_string(),
        generation: json_str(&v, "generation")?.to_string(),
        config: json_str(&v, "config")?.to_string(),
        profile: json_str(&v, "profile")?.to_string(),
        grammar_name_base: json_str(g, "name")?.to_string(),
        grammar_path: json_str(g, "path")?.to_string(),
        grammar_sha256: json_str(g, "sha256")?.to_string(),
        grammar_blake3: json_str(g, "blake3")?.to_string(),
        overlays,
        reader_source_commit: json_str(r, "source_commit")?.to_string(),
        reader_adopted_commit: json_str(r, "adopted_parser_commit")?.to_string(),
        reader_path: json_str(r, "path")?.to_string(),
        reader_sha256: json_str(r, "sha256")?.to_string(),
        abi: AbiSpec {
            schema_version: json_str(a, "schema_version")?.to_string(),
            runtime_version: json_str(a, "runtime_version")?.to_string(),
            scanner_abi_version: json_str(a, "scanner_abi_version")?.to_string(),
            parser_abi_version: json_str(a, "parser_abi_version")?.to_string(),
        },
        domain_map_hash: json_str(dm, "hash")?.to_string(),
        n_domain_roles: json_u64(dm, "n_domain_roles")? as u32,
        container_format: json_str(pc, "format")?.to_string(),
        container_version: json_u64(pc, "container_version")? as u16,
        has_ovm1: json_bool(pc, "has_ovm1")?,
        full_grammar_name: json_str(pc, "grammar_name")?.to_string(),
        grammar_id: json_str(pc, "grammar_id")?.to_string(),
        apg_expected_bytes: json_u64(pc, "expected_bytes")? as usize,
        apg_expected_blake3: json_str(pc, "expected_blake3")?.to_string(),
        generator: json_str(gf, "generator")?.to_string(),
        generator_commit: json_str(gf, "generator_commit")?.to_string(),
        contract_version: json_u64(gf, "contract_version")? as u32,
        codec_version: json_u64(gf, "codec_version")? as u32,
        source_hash: json_str(gf, "source_hash")?.to_string(),
        bundle_dir: json_str(gf, "bundle_dir")?.to_string(),
        files,
        runtime_host: json_str(tgt, "runtime_host")?.to_string(),
        target_triple: json_str(tgt, "triple")?.to_string(),
    })
}

fn check_manifest_host_target(m: &RebuildManifest) -> Result<(), String> {
    let host = current_host();
    if m.runtime_host != host {
        return Err(format!(
            "ERR_TARGET_MISMATCH: manifest runtime_host `{}` != actual `{host}`",
            m.runtime_host
        ));
    }
    let triple = current_target();
    if m.target_triple != triple {
        return Err(format!(
            "ERR_TARGET_MISMATCH: manifest target `{}` != actual `{triple}`",
            m.target_triple
        ));
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// Parser-028 pure Auto direct overlay reader (`overlay_reader.at` on AV)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Eq)]
struct OverlayFact {
    key: String,
    start: usize,
    end: usize,
    value: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct OverlayErr {
    category: String,
    start: usize,
    end: usize,
    detail: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum OverlayReaderOutcome {
    Ok(Vec<OverlayFact>),
    Err(OverlayErr),
}

fn compile_overlay_reader_cold(reader_src: &str) -> Result<(LoadedModule, u64), String> {
    if reader_src.contains('\r') {
        return Err("overlay_reader.at must be LF-only".into());
    }
    if reader_src.contains("use std.") {
        return Err("overlay_reader.at must have zero std.* imports".into());
    }
    let src_owned = reader_src.to_string();
    run_on_big_stack(move || {
        let prog = parse_program_with(&src_owned, SourceProfile::Auto)
            .map_err(|d| format!("overlay_reader parse failed: {}", d.message))?;
        let caps = vec![RUNTIME_TEXT_CAPABILITY.to_string()];
        let parts = compile_program_parts(
            &prog,
            &src_owned,
            "plan1461_overlay_reader",
            &caps,
            SourceProfile::Auto,
        )
        .map_err(|ds| {
            format!(
                "overlay_reader compile failed: {:?}",
                ds.iter().map(|d| &d.message).collect::<Vec<_>>()
            )
        })?;
        let mut checked = verify_auto_language(parts.bundle)
            .map_err(|ds| format!("overlay_reader verify failed: {ds:?}"))?;
        checked.require_capability(TEXT_STR_ENTRY_CAPABILITY);
        let mir_entry = checked
            .bundle()
            .modules
            .first()
            .and_then(|m| {
                m.defs
                    .iter()
                    .find(|d| d.id_text == "d_read_overlay" || d.id_text == "read_overlay")
                    .map(|d| d.id_text.clone())
            })
            .unwrap_or_else(|| "read_overlay".to_string());
        let mut mir = lower_checked_auto_language(&checked, &mir_entry, 1)
            .map_err(|e| format!("overlay_reader lower failed: {e:?}"))?;
        for cap in [RUNTIME_TEXT_CAPABILITY, TEXT_STR_ENTRY_CAPABILITY] {
            if !mir.capabilities.iter().any(|c| c == cap) {
                mir.capabilities.push(cap.to_string());
            }
        }
        let verified = verify_mir(&mir).map_err(|e| format!("overlay_reader MIR verify: {e:?}"))?;
        let analysis_bytes = verified.stats().analysis_bytes;
        if analysis_bytes > AACE_MAX_VERIFY_ANALYSIS_BYTES {
            return Err(format!(
                "overlay_reader analysis_bytes {analysis_bytes} > {AACE_MAX_VERIFY_ANALYSIS_BYTES}"
            ));
        }
        let abc = encode_abc(verified.module()).map_err(|e| format!("encode_abc: {e:?}"))?;
        let decoded = decode_abc(&abc.to_flat()).map_err(|e| format!("decode_abc: {e:?}"))?;
        let loaded = verify_abc(decoded, &verified.module().owner)
            .map_err(|e| format!("verify_abc: {e:?}"))?;
        Ok((loaded, analysis_bytes))
    })
}

fn compile_overlay_reader_cached(reader_src: &str) -> Result<(Arc<LoadedModule>, u64), String> {
    static CACHE: OnceLock<Mutex<BTreeMap<String, (Arc<LoadedModule>, u64)>>> = OnceLock::new();
    let sha = sha256_hex(reader_src.as_bytes());
    let map = CACHE.get_or_init(|| Mutex::new(BTreeMap::new()));
    if let Some(hit) = map.lock().map_err(|_| "reader cache lock")?.get(&sha) {
        return Ok(hit.clone());
    }
    let (loaded, bytes) = compile_overlay_reader_cold(reader_src)?;
    let arc = Arc::new(loaded);
    map.lock()
        .map_err(|_| "reader cache lock")?
        .insert(sha, (arc.clone(), bytes));
    Ok((arc, bytes))
}

fn parse_span(tok: &str) -> Result<(usize, usize), String> {
    let (a, b) = tok
        .split_once("..")
        .ok_or_else(|| format!("malformed byte range `{tok}`"))?;
    let start: usize = a
        .parse()
        .map_err(|_| format!("invalid range start `{tok}`"))?;
    let end: usize = b
        .parse()
        .map_err(|_| format!("invalid range end `{tok}`"))?;
    if start > end {
        return Err(format!("inverted byte range `{tok}`"));
    }
    Ok((start, end))
}

fn run_overlay_reader_on_av(
    loaded: &LoadedModule,
    raw_overlay: &str,
) -> Result<OverlayReaderOutcome, String> {
    let limits = ExecLimits {
        max_steps: 20_000_000,
        wall: Duration::from_secs(10),
        ..ExecLimits::default()
    };
    let (outcome, _) = execute_entry_text(
        loaded,
        &limits,
        &CancelFlag::new(false),
        &[raw_overlay.as_bytes()],
    );
    let raw = match outcome {
        ExecOutcome::Success {
            value: Value::Str(h),
            ..
        } => String::from_utf8(h.bytes().to_vec()).map_err(|e| format!("utf8 output: {e}"))?,
        other => return Err(format!("overlay_reader AV failed: {other:?}")),
    };
    if raw.contains('\r') || !raw.ends_with('\n') {
        return Err(format!(
            "overlay_reader output must be LF-terminated: {raw:?}"
        ));
    }
    let lines: Vec<&str> = raw.lines().collect();
    if lines.is_empty() {
        return Err("empty overlay_reader output".into());
    }
    if lines[0] == "OK" {
        if lines.len() != 1 + EXPECTED_FACT_KEYS.len() {
            return Err(format!(
                "expected {} facts after OK, got {}",
                EXPECTED_FACT_KEYS.len(),
                lines.len() - 1
            ));
        }
        let mut facts = Vec::with_capacity(EXPECTED_FACT_KEYS.len());
        for (idx, line) in lines[1..].iter().enumerate() {
            let (key, rest) = line
                .split_once(' ')
                .ok_or_else(|| format!("malformed fact line `{line}`"))?;
            if key != EXPECTED_FACT_KEYS[idx] {
                return Err(format!(
                    "fact order mismatch at {idx}: expected `{}`, got `{key}`",
                    EXPECTED_FACT_KEYS[idx]
                ));
            }
            let (span_tok, value) = rest
                .split_once(' ')
                .ok_or_else(|| format!("missing span/value in `{line}`"))?;
            let (start, end) = parse_span(span_tok)?;
            // Verify every fact slice matches the exact raw UTF-8 source bytes.
            let slice = raw_overlay
                .as_bytes()
                .get(start..end)
                .ok_or_else(|| format!("fact `{key}` span {start}..{end} out of source bounds"))?;
            let slice_str = std::str::from_utf8(slice)
                .map_err(|_| format!("fact `{key}` span {start}..{end} splits UTF-8 codepoint"))?;
            if slice_str != value {
                return Err(format!(
                    "fact `{key}` slice `{slice_str}` != reported value `{value}` at {start}..{end}"
                ));
            }
            facts.push(OverlayFact {
                key: key.to_string(),
                start,
                end,
                value: value.to_string(),
            });
        }
        // Verify local contextual reference resolution (`rule.step.resolved` == `contextual.id`).
        let ctx_id = &facts[3];
        let resolved = &facts[9];
        if ctx_id.start != resolved.start
            || ctx_id.end != resolved.end
            || ctx_id.value != resolved.value
        {
            return Err(format!(
                "rule.step.resolved ({} {}..{}) != contextual.id ({} {}..{})",
                resolved.value,
                resolved.start,
                resolved.end,
                ctx_id.value,
                ctx_id.start,
                ctx_id.end
            ));
        }
        return Ok(OverlayReaderOutcome::Ok(facts));
    }
    if let Some(rest) = lines[0].strip_prefix("ERR ") {
        if lines.len() != 1 {
            return Err(format!(
                "error output must contain 1 line (no partial facts), got {}:\n{raw}",
                lines.len()
            ));
        }
        let (category, rest2) = rest
            .split_once(' ')
            .ok_or_else(|| format!("malformed ERR line `{}`", lines[0]))?;
        let (span_tok, detail) = rest2
            .split_once(' ')
            .ok_or_else(|| format!("missing detail in ERR line `{}`", lines[0]))?;
        let (start, end) = parse_span(span_tok)?;
        if end > raw_overlay.len() {
            return Err(format!(
                "ERR span {start}..{end} exceeds source length {}",
                raw_overlay.len()
            ));
        }
        return Ok(OverlayReaderOutcome::Err(OverlayErr {
            category: category.to_string(),
            start,
            end,
            detail: detail.to_string(),
        }));
    }
    Err(format!("unexpected overlay_reader output:\n{raw}"))
}

fn fact_value<'a>(facts: &'a [OverlayFact], key: &str) -> &'a str {
    facts
        .iter()
        .find(|f| f.key == key)
        .map(|f| f.value.as_str())
        .unwrap_or("")
}

// ---------------------------------------------------------------------------
// Real APG1 / APG2 + OVM1 binary container codec (matching auto-parser-core)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Eq)]
struct OvmEntry {
    name: String,
    revision: u64,
    blake3: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct OverlayManifestBin {
    base_name: String,
    base_blake3: String,
    overlays: Vec<OvmEntry>,
}

#[derive(Debug, Clone)]
struct DecodedApg {
    container_version: u16,
    flags: u16,
    grammar_name: String,
    profile: String,
    abi: AbiSpec,
    grammar_id: String,
    program: GrammarProgram,
    overlay_manifest: Option<OverlayManifestBin>,
    blake3: String,
}

fn write_u32_str(out: &mut Vec<u8>, s: &str) {
    let bytes = s.as_bytes();
    out.extend_from_slice(&(bytes.len() as u32).to_le_bytes());
    out.extend_from_slice(bytes);
}

fn write_u32_bytes(out: &mut Vec<u8>, bytes: &[u8]) {
    out.extend_from_slice(&(bytes.len() as u32).to_le_bytes());
    out.extend_from_slice(bytes);
}

struct BinCursor<'a> {
    buf: &'a [u8],
    pos: usize,
}

impl<'a> BinCursor<'a> {
    fn new(buf: &'a [u8]) -> Self {
        Self { buf, pos: 0 }
    }

    fn remaining(&self) -> usize {
        self.buf.len().saturating_sub(self.pos)
    }

    fn read_u16(&mut self, label: &str) -> Result<u16, String> {
        if self.remaining() < 2 {
            return Err(format!("ERR_BAD_APG_TRUNCATED: truncated u16 for {label}"));
        }
        let v = u16::from_le_bytes([self.buf[self.pos], self.buf[self.pos + 1]]);
        self.pos += 2;
        Ok(v)
    }

    fn read_u32(&mut self, label: &str) -> Result<u32, String> {
        if self.remaining() < 4 {
            return Err(format!("ERR_BAD_APG_TRUNCATED: truncated u32 for {label}"));
        }
        let v = u32::from_le_bytes([
            self.buf[self.pos],
            self.buf[self.pos + 1],
            self.buf[self.pos + 2],
            self.buf[self.pos + 3],
        ]);
        self.pos += 4;
        Ok(v)
    }

    fn read_u64(&mut self, label: &str) -> Result<u64, String> {
        if self.remaining() < 8 {
            return Err(format!("ERR_BAD_APG_TRUNCATED: truncated u64 for {label}"));
        }
        let mut arr = [0u8; 8];
        arr.copy_from_slice(&self.buf[self.pos..self.pos + 8]);
        self.pos += 8;
        Ok(u64::from_le_bytes(arr))
    }

    fn read_bytes(&mut self, label: &str) -> Result<&'a [u8], String> {
        let len = self.read_u32(label)? as usize;
        if self.remaining() < len {
            return Err(format!(
                "ERR_BAD_APG_TRUNCATED: truncated payload for {label} (need {len}, have {})",
                self.remaining()
            ));
        }
        let slice = &self.buf[self.pos..self.pos + len];
        self.pos += len;
        Ok(slice)
    }

    fn read_str(&mut self, label: &str) -> Result<String, String> {
        let bytes = self.read_bytes(label)?;
        std::str::from_utf8(bytes)
            .map(str::to_string)
            .map_err(|_| format!("ERR_BAD_APG_TRUNCATED: invalid UTF-8 for {label}"))
    }
}

fn encode_ovm1(ovm: &OverlayManifestBin) -> Result<Vec<u8>, String> {
    if ovm.base_name.is_empty() || ovm.overlays.is_empty() {
        return Err("ERR_OVERLAY_MISMATCH: empty base_name or overlays".into());
    }
    let mut out = Vec::with_capacity(128 + ovm.overlays.len() * 96);
    out.extend_from_slice(&OVM_MAGIC);
    out.extend_from_slice(&OVM_VERSION.to_le_bytes());
    write_u32_str(&mut out, &ovm.base_name);
    write_u32_str(&mut out, &ovm.base_blake3);
    out.extend_from_slice(&(ovm.overlays.len() as u32).to_le_bytes());
    for entry in &ovm.overlays {
        write_u32_str(&mut out, &entry.name);
        out.extend_from_slice(&entry.revision.to_le_bytes());
        write_u32_str(&mut out, &entry.blake3);
    }
    Ok(out)
}

fn decode_ovm1(bytes: &[u8]) -> Result<OverlayManifestBin, String> {
    if bytes.len() < 6 || bytes[..4] != OVM_MAGIC {
        return Err("ERR_OVERLAY_MISMATCH: invalid OVM1 magic".into());
    }
    let ver = u16::from_le_bytes([bytes[4], bytes[5]]);
    if ver != OVM_VERSION {
        return Err(format!(
            "ERR_OVERLAY_MISMATCH: unsupported OVM version {ver}"
        ));
    }
    let mut cur = BinCursor::new(&bytes[6..]);
    let base_name = cur
        .read_str("ovm.base_name")
        .map_err(|e| format!("ERR_OVERLAY_MISMATCH: {e}"))?;
    let base_blake3 = cur
        .read_str("ovm.base_blake3")
        .map_err(|e| format!("ERR_OVERLAY_MISMATCH: {e}"))?;
    let count = cur
        .read_u32("ovm.count")
        .map_err(|e| format!("ERR_OVERLAY_MISMATCH: {e}"))? as usize;
    if count == 0 {
        return Err("ERR_OVERLAY_MISMATCH: zero overlays in OVM1".into());
    }
    let mut overlays = Vec::with_capacity(count);
    for _ in 0..count {
        let name = cur
            .read_str("ovm.entry.name")
            .map_err(|e| format!("ERR_OVERLAY_MISMATCH: {e}"))?;
        let revision = cur
            .read_u64("ovm.entry.revision")
            .map_err(|e| format!("ERR_OVERLAY_MISMATCH: {e}"))?;
        let blake3 = cur
            .read_str("ovm.entry.blake3")
            .map_err(|e| format!("ERR_OVERLAY_MISMATCH: {e}"))?;
        overlays.push(OvmEntry {
            name,
            revision,
            blake3,
        });
    }
    if cur.remaining() != 0 {
        return Err(format!(
            "ERR_OVERLAY_MISMATCH: {} trailing bytes in OVM1",
            cur.remaining()
        ));
    }
    Ok(OverlayManifestBin {
        base_name,
        base_blake3,
        overlays,
    })
}

fn abi_for_program(program: &GrammarProgram) -> AbiSpec {
    if program.uses_v2_extensions() {
        AbiSpec {
            schema_version: GRAMMAR_SCHEMA_VERSION_V2_STR.to_string(),
            runtime_version: RUNTIME_VERSION.to_string(),
            scanner_abi_version: SCANNER_ABI_VERSION_V3.to_string(),
            parser_abi_version: PARSER_ABI_VERSION_V4.to_string(),
        }
    } else {
        AbiSpec {
            schema_version: GRAMMAR_SCHEMA_VERSION_STR.to_string(),
            runtime_version: RUNTIME_VERSION.to_string(),
            scanner_abi_version: SCANNER_ABI_VERSION.to_string(),
            parser_abi_version: PARSER_ABI_VERSION.to_string(),
        }
    }
}

fn encode_apg(
    program: &GrammarProgram,
    profile: Option<&str>,
    overlay_manifest: Option<&OverlayManifestBin>,
) -> Result<Vec<u8>, String> {
    let (container_version, flags, ovm_bytes) = if let Some(ovm) = overlay_manifest {
        (
            APG_CONTAINER_VERSION_V2,
            FLAG_HAS_OVERLAY,
            Some(encode_ovm1(ovm)?),
        )
    } else {
        (APG_CONTAINER_VERSION_V1, 0u16, None)
    };
    let abi = abi_for_program(program);
    let program_bytes = encode_canonical(program);
    let mut out = Vec::with_capacity(256 + program_bytes.len());
    out.extend_from_slice(&APG_MAGIC);
    out.extend_from_slice(&container_version.to_le_bytes());
    out.extend_from_slice(&flags.to_le_bytes());
    write_u32_str(&mut out, &program.name);
    write_u32_str(&mut out, profile.unwrap_or(""));
    write_u32_str(&mut out, &abi.schema_version);
    write_u32_str(&mut out, &abi.runtime_version);
    write_u32_str(&mut out, &abi.scanner_abi_version);
    write_u32_str(&mut out, &abi.parser_abi_version);
    write_u32_str(&mut out, program.grammar_id().as_str());
    write_u32_bytes(&mut out, &program_bytes);
    write_u32_bytes(&mut out, &[]); // highlights
    write_u32_bytes(&mut out, &[]); // folds
    if let Some(ov) = ovm_bytes {
        write_u32_bytes(&mut out, &ov);
    }
    let digest = blake3::hash(&out);
    out.extend_from_slice(digest.as_bytes());
    Ok(out)
}

fn decode_and_verify_apg(bytes: &[u8]) -> Result<DecodedApg, String> {
    let min_len = 4 + 2 + 2 + APG_CHECKSUM_LEN;
    if bytes.len() < min_len {
        return Err(format!(
            "ERR_BAD_APG_TRUNCATED: container too short ({} < {min_len})",
            bytes.len()
        ));
    }
    if bytes[..4] != APG_MAGIC {
        return Err("ERR_BAD_APG_MAGIC: expected magic `APG1`".into());
    }
    let payload_end = bytes.len() - APG_CHECKSUM_LEN;
    let computed = blake3::hash(&bytes[..payload_end]);
    if computed.as_bytes() != &bytes[payload_end..] {
        return Err("ERR_BAD_APG_CHECKSUM: trailing BLAKE3 mismatch".into());
    }
    let mut cur = BinCursor::new(&bytes[4..payload_end]);
    let container_version = cur.read_u16("container_version")?;
    if container_version != APG_CONTAINER_VERSION_V1
        && container_version != APG_CONTAINER_VERSION_V2
    {
        return Err(format!(
            "ERR_BAD_CONTAINER_VERSION: unsupported container_version {container_version} (expected 1 or 2)"
        ));
    }
    let flags = cur.read_u16("flags")?;
    let allowed = if container_version == APG_CONTAINER_VERSION_V2 {
        FLAG_HAS_HIGHLIGHT
            | FLAG_HAS_FOLD
            | FLAG_HAS_INJECTION
            | FLAG_HAS_OUTLINE
            | FLAG_HAS_OVERLAY
            | FLAG_HAS_SYMBOLS
    } else {
        FLAG_HAS_HIGHLIGHT
            | FLAG_HAS_FOLD
            | FLAG_HAS_INJECTION
            | FLAG_HAS_OUTLINE
            | FLAG_HAS_SYMBOLS
    };
    if (flags & !allowed) != 0 {
        return Err(format!(
            "ERR_BAD_APG_FLAGS: disallowed flags 0x{flags:04x} for container v{container_version}"
        ));
    }
    let grammar_name = cur.read_str("grammar_name")?;
    let profile = cur.read_str("profile")?;
    let abi = AbiSpec {
        schema_version: cur.read_str("schema_version")?,
        runtime_version: cur.read_str("runtime_version")?,
        scanner_abi_version: cur.read_str("scanner_abi_version")?,
        parser_abi_version: cur.read_str("parser_abi_version")?,
    };
    let grammar_id = cur.read_str("grammar_id")?;
    let program_bytes = cur.read_bytes("program_bytes")?;
    let _hl = cur.read_bytes("highlight_bytes")?;
    let _fold = cur.read_bytes("fold_bytes")?;
    if (flags & FLAG_HAS_INJECTION) != 0 {
        let _ = cur.read_bytes("injection_bytes")?;
    }
    if (flags & FLAG_HAS_OUTLINE) != 0 {
        let _ = cur.read_bytes("outline_bytes")?;
    }
    let overlay_manifest = if (flags & FLAG_HAS_OVERLAY) != 0 {
        let ovm_bytes = cur.read_bytes("overlay_manifest")?;
        Some(decode_ovm1(ovm_bytes)?)
    } else {
        None
    };
    if (flags & FLAG_HAS_SYMBOLS) != 0 {
        let _ = cur.read_bytes("symbols_bytes")?;
    }
    if cur.remaining() != 0 {
        return Err(format!(
            "ERR_BAD_APG_TRUNCATED: {} trailing bytes before checksum",
            cur.remaining()
        ));
    }
    let program = decode_program(program_bytes, LoadBudget::FromWire)
        .map_err(|e| format!("ERR_BAD_APG_TRUNCATED: decode GrammarProgram: {e:?}"))?;
    if program.grammar_id().as_str() != grammar_id {
        return Err(format!(
            "ERR_GRAMMAR_ID_MISMATCH: header `{grammar_id}` != decoded `{}`",
            program.grammar_id().as_str()
        ));
    }
    let expected_abi = abi_for_program(&program);
    if abi != expected_abi {
        return Err(format!(
            "ERR_ABI_MISMATCH: header {abi:?} != expected {expected_abi:?}"
        ));
    }
    Ok(DecodedApg {
        container_version,
        flags,
        grammar_name,
        profile,
        abi,
        grammar_id,
        program,
        overlay_manifest,
        blake3: computed.to_hex().to_string(),
    })
}

fn apg_header_csv(bytes: &[u8]) -> String {
    bytes
        .iter()
        .take(48)
        .map(|b| b.to_string())
        .collect::<Vec<_>>()
        .join(",")
}

// ---------------------------------------------------------------------------
// Independent Rust syntax-runtime reference (from explicit grammar inputs)
// ---------------------------------------------------------------------------

struct SliceText<'a>(&'a [u8]);

impl CtxTokenText for SliceText<'_> {
    fn token_equals(&self, start: u64, end: u64, want: &str) -> bool {
        self.0
            .get(start as usize..end as usize)
            .is_some_and(|b| b == want.as_bytes())
    }
}

fn normalize_cst(canon: &str) -> String {
    canon
        .replace("4294967295", "-1")
        .replace("n4294967294", "n-1")
        .replace("n4294967293", "n-2")
        .replace("n4294967292", "n-3")
        .replace("n4294967291", "n-4")
}

fn reference_parse_with_program(
    grammar: &GrammarProgram,
    src: &str,
) -> Result<ParseOutput, String> {
    let scanner =
        CompiledScanner::compile(grammar).map_err(|e| format!("reference scanner: {e:?}"))?;
    let snap = Snapshot::from_text(&Rc::new(PageStore::new()), src);
    let ctx = SliceText(src.as_bytes());
    parse_snapshot_with_ctx(grammar, &scanner, &snap, &Budget::default(), Some(&ctx))
        .map_err(|e| format!("reference parse: {e:?}"))
}

fn reference_ast_rows(tree: &CstTree, grammar: &GrammarProgram) -> Vec<String> {
    let mut rows = Vec::new();
    let mut stack: Vec<(u32, i64, u32)> = vec![(tree.root, -1, NO_FIELD)];
    let mut next = 0i64;
    while let Some((node_id, parent, field)) = stack.pop() {
        let node = tree.node(node_id);
        if node.flags & FLAG_TRIVIA != 0 {
            continue;
        }
        let kind = match node.kind {
            KIND_ERROR => "error".to_string(),
            KIND_MISSING => "missing".to_string(),
            KIND_CALL => "call".to_string(),
            KIND_POSTFIX => "postfix".to_string(),
            k if k >= RULE_KIND_BASE => grammar.rule_name(k - RULE_KIND_BASE).to_string(),
            k => grammar.token_name(k - TOKEN_KIND_BASE).to_string(),
        };
        let role = if field == NO_FIELD {
            "_".to_string()
        } else {
            grammar.field_names[field as usize].clone()
        };
        let (start, end) = tree.abs_range(node_id);
        rows.push(format!(
            "{parent} {role} {kind} {start}..{end} 0 0 {}",
            node.flags
        ));
        let children = tree.children(node_id);
        let fields = tree.child_fields(node_id);
        let idx = next;
        next += 1;
        for (child, f) in children.into_iter().zip(fields).rev() {
            stack.push((child, idx, f));
        }
    }
    rows
}

fn reference_cache_node_rows(grammar: &GrammarProgram, src: &str) -> Result<Vec<String>, String> {
    let parsed = reference_parse_with_program(grammar, src)?;
    if !parsed.tree.diags.is_empty() {
        return Err(format!(
            "reference_cache_node_rows: source has {} diagnostics",
            parsed.tree.diags.len()
        ));
    }
    let tree = &parsed.tree;
    let mut rows = Vec::new();
    let mut stack: Vec<(u32, i64, i64)> = vec![(tree.root, -1, -1)];
    let mut next = 0i64;
    while let Some((node_id, parent, field)) = stack.pop() {
        let node = tree.node(node_id);
        let (start, end) = tree.abs_range(node_id);
        rows.push(format!(
            "{parent}|{}|{start}|{end}|{}|{field}",
            node.kind, node.flags
        ));
        let children = tree.children(node_id);
        let fields = tree.child_fields(node_id);
        let idx = next;
        next += 1;
        for (child, f) in children.into_iter().zip(fields).rev() {
            let f_signed = if f == NO_FIELD { -1 } else { f as i64 };
            stack.push((child, idx, f_signed));
        }
    }
    Ok(rows)
}

fn format_sections(cst: &str, diags: &str, ast: &str) -> String {
    let mut s = String::new();
    s.push_str("CST\n");
    s.push_str(cst);
    s.push('\n');
    s.push_str("DIAGS\n");
    if !diags.is_empty() {
        s.push_str(diags);
        s.push('\n');
    }
    s.push_str("AST\n");
    s.push_str(ast);
    s.push('\n');
    s
}

fn reference_sections_from_program(grammar: &GrammarProgram, src: &str) -> Result<String, String> {
    let parsed = reference_parse_with_program(grammar, src)?;
    let cst = normalize_cst(&parsed.tree.canonical());
    let cst = cst.trim_end_matches('\n');
    let mut diags = String::new();
    for (i, d) in parsed.tree.diags.iter().enumerate() {
        if i > 0 {
            diags.push('\n');
        }
        diags.push_str(&format!("{}..{} {}", d.start, d.end, d.message));
    }
    let ast = reference_ast_rows(&parsed.tree, grammar).join("\n");
    Ok(format_sections(cst, &diags, &ast))
}

fn extract_sections_from_driver_output(raw: &str) -> Result<String, String> {
    let lines: Vec<&str> = raw.lines().collect();
    let cs = lines
        .iter()
        .position(|l| *l == "CST")
        .ok_or("driver output missing CST")?;
    let ds = lines
        .iter()
        .position(|l| *l == "DIAGS")
        .ok_or("driver output missing DIAGS")?;
    let as_ = lines
        .iter()
        .position(|l| *l == "AST")
        .ok_or("driver output missing AST")?;
    let rs = lines
        .iter()
        .position(|l| l.starts_with("ROLES|"))
        .ok_or("driver output missing ROLES|")?;
    if !(cs < ds && ds < as_ && as_ < rs) {
        return Err("driver output sections out of order".into());
    }
    Ok(format_sections(
        &lines[cs + 1..ds].join("\n"),
        &lines[ds + 1..as_].join("\n"),
        &lines[as_ + 1..rs].join("\n"),
    ))
}

// ---------------------------------------------------------------------------
// AV package compilation & execution (parse driver + PLAN-1444 cache driver)
// ---------------------------------------------------------------------------

#[derive(Clone)]
struct CompiledUnits {
    sources_digest: String,
    bin: Vec<u8>,
    units: Vec<(usize, usize, String, String)>,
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
    let mut keep = BTreeSet::new();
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

fn retain_reachable_app_files(files: Vec<(String, String)>) -> Vec<(String, String)> {
    let by_id: BTreeMap<String, (String, String)> = files
        .into_iter()
        .map(|(name, src)| {
            let id = name.strip_suffix(".at").unwrap_or(&name).to_string();
            (id, (name, src))
        })
        .collect();
    let mut queue = vec!["main".to_string()];
    let mut keep = BTreeSet::new();
    while let Some(id) = queue.pop() {
        if !keep.insert(id.clone()) {
            continue;
        }
        if let Some((_, src)) = by_id.get(&id) {
            for line in src.lines() {
                if let Some(rest) = line.trim().strip_prefix("use app.") {
                    if let Some(dep) = rest.split('.').next() {
                        let dep = dep.trim();
                        if !dep.is_empty() {
                            queue.push(dep.to_string());
                        }
                    }
                }
            }
        }
    }
    by_id
        .into_values()
        .filter(|(name, _)| keep.contains(name.strip_suffix(".at").unwrap_or(name)))
        .collect()
}

fn sources_identity(mods: &[(String, String)]) -> String {
    let mut sorted = mods.to_vec();
    sorted.sort_by(|a, b| a.0.cmp(&b.0));
    let mut frame = String::from("m5dr/sources/1|");
    for (name, src) in &sorted {
        frame.push_str(&format!(
            "{name}:{}:{}|",
            src.len(),
            blake3_hex(src.as_bytes())
        ));
    }
    blake3_hex(frame.as_bytes())
}

fn compile_av_package_units(mods: Vec<(String, String)>) -> Result<CompiledUnits, String> {
    let kept = retain_reachable_app_files(mods);
    let sources_digest = sources_identity(&kept);
    let (raw_std, needs_in) =
        ace_source_query::modules::packages::assemble_auto_package_stdlib_inputs(&kept);
    let mut inputs = retain_reachable_std_inputs(raw_std, &kept);
    for (name, source) in &kept {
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
    let target = if cfg!(windows) {
        TargetOs::Windows
    } else {
        TargetOs::Linux
    };
    let ctx = PackageAssemblyContext::new(AssemblyBackend::Av, ProviderChoice::Auto, target);
    let product =
        ace_source_query::modules::packages::compile_package_product_auto_prepared_with_context(
            &inputs,
            "app::main",
            &caps,
            BUDGET,
            Some(&ctx),
            |_| Ok(()),
        )
        .map_err(|ds| {
            format!(
                "av package compile: {} {} {} @{}..{}",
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
    let mut mir = lower_checked_ac_auto_package_with_init(
        &product.compiled.checked,
        "d_main",
        1,
        &init_names,
    )
    .map_err(|e| format!("av package lower: {e:?}"))?;
    if !mir
        .capabilities
        .iter()
        .any(|c| c == RUNTIME_TEXT_CAPABILITY)
    {
        mir.capabilities.push(RUNTIME_TEXT_CAPABILITY.to_string());
    }
    let units = split_units(&mir).map_err(|e| format!("av package split: {e}"))?;
    let mut bin = Vec::new();
    let mut table = Vec::with_capacity(units.len());
    for unit in units.iter() {
        let verified = verify_mir(unit).map_err(|e| format!("verify_mir: {e:?}"))?;
        let abc = encode_abc(verified.module()).map_err(|e| format!("encode_abc: {e:?}"))?;
        let bytes = abc.to_flat();
        let owner = &verified.module().owner;
        table.push((
            bin.len(),
            bytes.len(),
            owner.schema.clone(),
            owner.module.clone(),
        ));
        bin.extend_from_slice(&bytes);
    }
    Ok(CompiledUnits {
        sources_digest,
        bin,
        units: table,
    })
}

fn link_units(units: &CompiledUnits) -> Result<ProgramSnapshot, String> {
    let mut codes = Vec::with_capacity(units.units.len());
    for (offset, len, schema, module) in &units.units {
        let bytes = units
            .bin
            .get(*offset..*offset + *len)
            .ok_or("unit byte range")?;
        let loaded = decode_abc(bytes).map_err(|_| "decode_abc".to_string())?;
        let owner = OwnerScope {
            schema: schema.clone(),
            module: module.clone(),
        };
        let loaded = verify_abc(loaded, &owner).map_err(|_| "verify_abc".to_string())?;
        let code = FunctionCode::admit_unit(loaded, 1).map_err(|_| "admit_unit".to_string())?;
        codes.push(Arc::new(code));
    }
    ProgramSnapshot::link(codes, "d_main", 1).map_err(|_| "link snapshot".to_string())
}

fn closure_cache_key(kind: &str, closure: &[(String, String)]) -> String {
    let mut sorted = closure.to_vec();
    sorted.sort_by(|a, b| a.0.cmp(&b.0));
    let mut frame = format!("m5dr/{kind}/1|");
    for (name, src) in &sorted {
        frame.push_str(&format!(
            "{name}:{}:{}|",
            src.len(),
            sha256_hex(src.as_bytes())
        ));
    }
    sha256_hex(frame.as_bytes())
}

fn parse_snapshot_for_closure(closure: &[(String, String)]) -> Result<Rc<ProgramSnapshot>, String> {
    static UNITS: OnceLock<Mutex<BTreeMap<String, Arc<CompiledUnits>>>> = OnceLock::new();
    thread_local! {
        static LOCAL_SNAPS: std::cell::RefCell<BTreeMap<String, Rc<ProgramSnapshot>>> =
            const { std::cell::RefCell::new(BTreeMap::new()) };
    }
    let key = closure_cache_key("parse", closure);
    if let Some(hit) = LOCAL_SNAPS.with(|m| m.borrow().get(&key).cloned()) {
        return Ok(hit);
    }
    let cells = UNITS.get_or_init(|| Mutex::new(BTreeMap::new()));
    let units = {
        let guard = cells.lock().map_err(|_| "parse units lock")?;
        guard.get(&key).cloned()
    };
    let units = match units {
        Some(u) => u,
        None => {
            let mut mods = closure.to_vec();
            mods.push(("main.at".to_string(), DIALECT_PARSE_DRIVER_AT.to_string()));
            let built = Arc::new(run_on_big_stack(move || compile_av_package_units(mods))?);
            cells
                .lock()
                .map_err(|_| "parse units lock")?
                .insert(key.clone(), built.clone());
            built
        }
    };
    let snap = Rc::new(link_units(&units)?);
    LOCAL_SNAPS.with(|m| m.borrow_mut().insert(key, snap.clone()));
    Ok(snap)
}

fn cache_snapshot_for_closure(
    closure: &[(String, String)],
) -> Result<(Rc<ProgramSnapshot>, String), String> {
    static UNITS: OnceLock<Mutex<BTreeMap<String, Arc<CompiledUnits>>>> = OnceLock::new();
    thread_local! {
        static LOCAL_SNAPS: std::cell::RefCell<BTreeMap<String, (Rc<ProgramSnapshot>, String)>> =
            const { std::cell::RefCell::new(BTreeMap::new()) };
    }
    let key = closure_cache_key("cache", closure);
    if let Some(hit) = LOCAL_SNAPS.with(|m| m.borrow().get(&key).cloned()) {
        return Ok(hit);
    }
    let cells = UNITS.get_or_init(|| Mutex::new(BTreeMap::new()));
    let units = {
        let guard = cells.lock().map_err(|_| "cache units lock")?;
        guard.get(&key).cloned()
    };
    let units = match units {
        Some(u) => u,
        None => {
            let mut mods = closure.to_vec();
            mods.push(("store.at".to_string(), STORE_SOURCE.to_string()));
            mods.push(("query.at".to_string(), QUERY_SOURCE.to_string()));
            mods.push(("digest.at".to_string(), DIGEST_SOURCE.to_string()));
            mods.push((
                "frontend_cache.at".to_string(),
                FRONTEND_CACHE_SOURCE.to_string(),
            ));
            mods.push(("main.at".to_string(), CACHE_DRIVER_SOURCE.to_string()));
            let built = Arc::new(run_on_big_stack(move || compile_av_package_units(mods))?);
            cells
                .lock()
                .map_err(|_| "cache units lock")?
                .insert(key.clone(), built.clone());
            built
        }
    };
    let sources_digest = units.sources_digest.clone();
    let snap = Rc::new(link_units(&units)?);
    LOCAL_SNAPS.with(|m| {
        m.borrow_mut()
            .insert(key, (snap.clone(), sources_digest.clone()))
    });
    Ok((snap, sources_digest))
}

fn exec_platform_driver(
    snapshot: &ProgramSnapshot,
    env: &BTreeMap<String, String>,
    out_env_key: &str,
) -> Result<String, String> {
    let grants: Vec<String> = PLATFORM_CAPS.iter().map(|s| (*s).to_string()).collect();
    let limits = ExecLimits {
        max_steps: 2_000_000_000,
        wall: Duration::from_secs(30),
        max_slot_bytes: 512 * 1024 * 1024,
        ..ExecLimits::default()
    };
    #[cfg(windows)]
    let _env = ace_aac_syntax_conformance::windows_driver_env::scoped_environment(env)?;
    #[cfg(windows)]
    let mut backend = Win32PlatformIo::default();
    #[cfg(not(windows))]
    let mut backend = LinuxPlatformIo::default();
    #[cfg(not(windows))]
    for (k, v) in env {
        backend
            .env_overrides
            .insert(k.as_bytes().to_vec(), Some(v.as_bytes().to_vec()));
    }
    let (outcome, _trace, _summary) = ace_av_core::av::execute_program_platform(
        snapshot,
        &limits,
        &CancelFlag::default(),
        &grants,
        None,
        &mut backend,
    )
    .map_err(|e| format!("av-admission {}", e.code))?;
    let code = match outcome {
        ExecOutcome::Success {
            value: Value::I32(v),
            ..
        } => v,
        ExecOutcome::Exit { code } => code,
        ExecOutcome::Trap { kind, .. } => return Err(format!("av-trap {kind:?}")),
        ExecOutcome::Resource { kind, .. } => return Err(format!("av-resource {kind:?}")),
        other => return Err(format!("av-outcome {other:?}")),
    };
    if code != 0 {
        return Err(format!("driver-exit {code}"));
    }
    let out_path = env
        .get(out_env_key)
        .ok_or_else(|| format!("missing `{out_env_key}`"))?;
    std::fs::read_to_string(out_path).map_err(|e| format!("read driver output {out_path}: {e}"))
}

fn compile_apg_checker_for_rt(rt_src: &str) -> Result<Arc<LoadedModule>, String> {
    static CACHE: OnceLock<Mutex<BTreeMap<String, Arc<LoadedModule>>>> = OnceLock::new();
    let sha = sha256_hex(rt_src.as_bytes());
    let map = CACHE.get_or_init(|| Mutex::new(BTreeMap::new()));
    if let Some(hit) = map.lock().map_err(|_| "apg checker lock")?.get(&sha) {
        return Ok(hit.clone());
    }
    let combined = format!("{rt_src}\n{APG_HDR_CHECKER_AT}");
    let loaded = run_on_big_stack(move || {
        let prog = parse_program_with(&combined, SourceProfile::Auto)
            .map_err(|d| format!("apg_checker parse: {}", d.message))?;
        let caps = vec![RUNTIME_TEXT_CAPABILITY.to_string()];
        let parts = compile_program_parts(
            &prog,
            &combined,
            "plan1461_apg_checker",
            &caps,
            SourceProfile::Auto,
        )
        .map_err(|ds| {
            format!(
                "apg_checker compile: {:?}",
                ds.iter().map(|d| &d.message).collect::<Vec<_>>()
            )
        })?;
        let mut checked = verify_auto_language(parts.bundle)
            .map_err(|ds| format!("apg_checker verify: {ds:?}"))?;
        checked.require_capability(TEXT_STR_ENTRY_CAPABILITY);
        let mir_entry = checked
            .bundle()
            .modules
            .first()
            .and_then(|m| {
                m.defs
                    .iter()
                    .find(|d| d.id_text == "d_check_apg_hdr" || d.id_text == "check_apg_hdr")
                    .map(|d| d.id_text.clone())
            })
            .unwrap_or_else(|| "check_apg_hdr".to_string());
        let mut mir = lower_checked_auto_language(&checked, &mir_entry, 1)
            .map_err(|e| format!("apg_checker lower: {e:?}"))?;
        for cap in [RUNTIME_TEXT_CAPABILITY, TEXT_STR_ENTRY_CAPABILITY] {
            if !mir.capabilities.iter().any(|c| c == cap) {
                mir.capabilities.push(cap.to_string());
            }
        }
        let verified = verify_mir(&mir).map_err(|e| format!("apg_checker verify_mir: {e:?}"))?;
        let abc = encode_abc(verified.module()).map_err(|e| format!("encode_abc: {e:?}"))?;
        let decoded = decode_abc(&abc.to_flat()).map_err(|e| format!("decode_abc: {e:?}"))?;
        let loaded = verify_abc(decoded, &verified.module().owner)
            .map_err(|e| format!("verify_abc: {e:?}"))?;
        Ok(Arc::new(loaded))
    })?;
    map.lock()
        .map_err(|_| "apg checker lock")?
        .insert(sha, loaded.clone());
    Ok(loaded)
}

fn run_av_apg_header_check(closure: &[(String, String)], apg_bytes: &[u8]) -> Result<i32, String> {
    let rt_src = closure
        .iter()
        .find(|(n, _)| n == "aace_frontend_rt.at")
        .map(|(_, s)| s.as_str())
        .ok_or("closure missing aace_frontend_rt.at")?;
    let loaded = compile_apg_checker_for_rt(rt_src)?;
    let csv = apg_header_csv(apg_bytes);
    let limits = ExecLimits {
        max_steps: 2_000_000,
        wall: Duration::from_secs(5),
        ..ExecLimits::default()
    };
    let (outcome, _) =
        execute_entry_text(&loaded, &limits, &CancelFlag::new(false), &[csv.as_bytes()]);
    let text = match outcome {
        ExecOutcome::Success {
            value: Value::Str(h),
            ..
        } => String::from_utf8(h.bytes().to_vec()).map_err(|e| format!("utf8 apg rc: {e}"))?,
        other => return Err(format!("apg_checker AV failed: {other:?}")),
    };
    text.trim()
        .parse::<i32>()
        .map_err(|e| format!("bad apg_checker rc `{text}`: {e}"))
}

fn run_av_parse_with_apg(
    closure: &[(String, String)],
    apg_bytes: &[u8],
    src_text: &str,
) -> Result<String, String> {
    let snap = parse_snapshot_for_closure(closure)?;
    let scratch = ScratchDir::new("parse")?;
    let src_file = scratch.path.join("input.at");
    let out_file = scratch.path.join("out.txt");
    std::fs::write(&src_file, src_text).map_err(|e| format!("write input: {e}"))?;
    let mut env = BTreeMap::new();
    env.insert("M5DR_SOURCE_PATH".into(), src_file.display().to_string());
    env.insert("M5DR_APG_HDR".into(), apg_header_csv(apg_bytes));
    env.insert("M5DR_OUT".into(), out_file.display().to_string());
    exec_platform_driver(&snap, &env, "M5DR_OUT")
}

// ---------------------------------------------------------------------------
// PLAN-1444/1459 Parse Cache Integration (generation-isolated)
// ---------------------------------------------------------------------------

#[derive(Default)]
struct CacheReport {
    fields: BTreeMap<String, String>,
    nodes: Vec<String>,
}

impl CacheReport {
    fn parse(text: &str) -> Self {
        let mut rep = Self::default();
        let mut in_nodes = false;
        for line in text.lines() {
            if line == "nodes_begin" {
                in_nodes = true;
                continue;
            }
            if line == "nodes_end" {
                in_nodes = false;
                continue;
            }
            if in_nodes {
                if !line.is_empty() {
                    rep.nodes.push(line.to_string());
                }
                continue;
            }
            if line == CACHE_PROTOCOL || line.trim().is_empty() {
                continue;
            }
            if let Some((k, v)) = line.split_once('\t') {
                rep.fields.insert(k.to_string(), v.to_string());
            }
        }
        rep
    }

    fn get(&self, k: &str) -> &str {
        self.fields.get(k).map(String::as_str).unwrap_or("")
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum CacheUse {
    Hit,
    Cold,
    Direct,
}

#[derive(Debug, Clone)]
struct CacheOutcome {
    use_kind: CacheUse,
    line: String,
    nodes: Vec<String>,
}

fn cache_pointer_target(cache_dir: &Path) -> String {
    std::fs::read_to_string(cache_dir.join("visible"))
        .map(|s| s.trim().to_string())
        .unwrap_or_else(|_| "<absent>".into())
}

fn cache_write_pointer(cache_dir: &Path, store_dir: &Path) -> Result<(), String> {
    write_atomic_file(
        &cache_dir.join("visible"),
        format!("{}\n", store_dir.display()).as_bytes(),
    )
}

fn cache_next_generation(cache_dir: &Path) -> Result<String, String> {
    let mut next = 0u64;
    for entry in std::fs::read_dir(cache_dir).map_err(|e| e.to_string())? {
        let entry = entry.map_err(|e| e.to_string())?;
        let name = entry.file_name().to_string_lossy().to_string();
        if let Some(n) = name.strip_prefix("gen").and_then(|t| t.parse::<u64>().ok()) {
            next = next.max(n + 1);
        }
    }
    Ok(format!("gen{next}"))
}

fn cache_generation_name(path: &str) -> String {
    let path = Path::new(path);
    if path.file_name().is_some_and(|s| s == "store") {
        if let Some(name) = path.parent().and_then(Path::file_name) {
            return name.to_string_lossy().into_owned();
        }
    }
    "none".to_string()
}

fn cache_identity_env(v: &VerifiedPlugin) -> BTreeMap<String, String> {
    let mut stdlib_mods = Vec::new();
    for (name, src) in &v.closure_files {
        if name == "paged.at" || name == "semantic_frontend.at" || name == "semantic_tree.at" {
            stdlib_mods.push((name.clone(), src.clone()));
        }
    }
    let stdlib_digest = sources_identity(&stdlib_mods);
    let target = format!("{}-{}/av", std::env::consts::ARCH, std::env::consts::OS);
    let mut map = BTreeMap::new();
    map.insert(
        "M5FC_SCHEMA".into(),
        format!("aace-frontend/v{}", v.manifest.contract_version),
    );
    map.insert("M5FC_PROFILE".into(), v.manifest.profile.clone());
    map.insert(
        "M5FC_OVERLAYS".into(),
        v.manifest
            .overlays
            .iter()
            .map(|o| o.name.as_str())
            .collect::<Vec<_>>()
            .join("\n"),
    );
    map.insert(
        "M5FC_DIALECT_MAP".into(),
        v.manifest.domain_map_hash.clone(),
    );
    map.insert("M5FC_GENERATOR".into(), v.manifest.generator.clone());
    map.insert("M5FC_ARTIFACT_DIGEST".into(), v.modules_digest.clone());
    map.insert("M5FC_BUILD_SCHEMA".into(), CACHE_BUILD_SCHEMA.into());
    map.insert("M5FC_TARGET".into(), target);
    map.insert("M5FC_BUILD_STDLIB".into(), stdlib_digest);
    map.insert("M5FC_BUILD_GRAMMAR".into(), v.apg.grammar_id.clone());
    map.insert("M5FC_IMPL".into(), CACHE_PROFILE_ID.into());
    map.insert("M5FC_BUILD_BRIDGE".into(), CACHE_BRIDGE.into());
    map.insert(
        "M5FC_TOOL".into(),
        format!(
            "{}@{}#apg-v{}-blake3={}",
            v.manifest.generator,
            v.manifest.generator_commit,
            v.apg.container_version,
            v.apg.blake3
        ),
    );
    map.insert("M5FC_QUERY_KIND".into(), CACHE_QUERY_KIND.into());
    map
}

fn cache_aware_parse(
    v: &VerifiedPlugin,
    src: &str,
    cache_dir: &Path,
) -> Result<CacheOutcome, String> {
    ensure_abs(cache_dir, "cache directory")?;
    if let Ok(meta) = std::fs::symlink_metadata(cache_dir) {
        if is_link(&meta) || !meta.file_type().is_dir() {
            return Err(format!(
                "cache directory must be a real directory: {}",
                cache_dir.display()
            ));
        }
    }
    std::fs::create_dir_all(cache_dir).map_err(|e| format!("create cache dir: {e}"))?;
    let (frontend, cache_sources) = cache_snapshot_for_closure(&v.closure_files)?;
    let pointer_before = cache_pointer_target(cache_dir);
    let input_digest = blake3_hex(src.as_bytes());
    let project = format!("m5dr/1461/{input_digest}");
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let scratch = ScratchDir::new("cache")?;
    let source_path = scratch.path.join("source.at");
    std::fs::write(&source_path, src).map_err(|e| format!("write source: {e}"))?;
    let identity = cache_identity_env(v);

    let make_env = |mode: &str, out: &Path, rec_in: &str, rec_out: &str| {
        let mut env = identity.clone();
        env.insert("M5FC_MODE".into(), mode.into());
        env.insert("M5FC_SOURCE".into(), source_path.display().to_string());
        env.insert("M5FC_OUT".into(), out.display().to_string());
        env.insert("M5FC_RECORD_IN".into(), rec_in.into());
        env.insert("M5FC_RECORD_OUT".into(), rec_out.into());
        env.insert("M5FC_INPUT_DIGEST".into(), input_digest.clone());
        env.insert(
            "M5FC_VALID_UNTIL".into(),
            (now + CACHE_VALID_SECONDS).to_string(),
        );
        env.insert("M5FC_NOW".into(), now.to_string());
        env.insert("M5FC_CANCEL".into(), "0".into());
        env.insert("M5FC_STALE_VERSION".into(), "0".into());
        env.insert("M5FC_RESTORE_OK".into(), "1".into());
        env.insert("M5FC_COMMIT_OK".into(), "1".into());
        env.insert("M5FC_NATIVE_OK".into(), "1".into());
        env.insert("M5FC_NODES".into(), "1".into());
        env
    };

    // 1. Restore from visible generation.
    let mut restore_state = "no-store".to_string();
    let mut healthy_store: Option<PathBuf> = None;
    let mut roots_before: Vec<String> = Vec::new();
    let mut record_bytes: Option<Vec<u8>> = None;
    if pointer_before != "<absent>" {
        let store_dir = PathBuf::from(&pointer_before);
        match ManagedStore::open_existing(&store_dir) {
            Ok(store) => match store.root_artifacts(&project, CACHE_ROOT_KIND) {
                Ok(mut roots) => {
                    roots.sort();
                    if roots.is_empty() {
                        healthy_store = Some(store_dir);
                        restore_state = "miss".into();
                    } else if roots.len() > 1 {
                        restore_state = "store-error".into();
                    } else {
                        roots_before = roots;
                        match store.get_artifact_by_id(&roots_before[0]) {
                            Ok(Some(a)) => {
                                record_bytes = Some(a.payload);
                                restore_state = "found".into();
                            }
                            Ok(None) => restore_state = "store-corrupt".into(),
                            Err(e) => {
                                restore_state =
                                    if matches!(e, StoreError::ChunkAddressMismatch { .. }) {
                                        "store-corrupt".into()
                                    } else {
                                        "store-error".into()
                                    };
                            }
                        }
                    }
                }
                Err(_) => restore_state = "store-error".into(),
            },
            Err(_) => restore_state = "store-corrupt-open".into(),
        }
    }

    // 2. Real admission check (producer_calls=0).
    let mut admit_code = String::new();
    let mut mismatch_axis = String::new();
    let mut restore_rep: Option<CacheReport> = None;
    if let Some(record) = &record_bytes {
        let rec_in = scratch.path.join("rec-in.txt");
        std::fs::write(&rec_in, record).map_err(|e| format!("write rec-in: {e}"))?;
        let out_f = scratch.path.join("restore.txt");
        let env = make_env("restore", &out_f, &rec_in.display().to_string(), "");
        let txt = exec_platform_driver(&frontend, &env, "M5FC_OUT")?;
        let rep = CacheReport::parse(&txt);
        admit_code = rep.get("admit_code").to_string();
        mismatch_axis = rep.get("mismatch_axis").to_string();
        restore_rep = Some(rep);
    }

    if restore_rep
        .as_ref()
        .is_some_and(|r| r.get("status") == "ok" && r.get("admit_code") == "0")
    {
        let rep = restore_rep.unwrap();
        // Restore admits an existing record without running the producer.
        // Only cold reports include freshly derived key fields.
        let line = format!(
            "CACHE|status=ok|hit=1|admit_code={admit_code}|axis={mismatch_axis}|producer_calls=0|action=hit|node_count={}|restore={restore_state}|gen={}|record_key={}|frontend_key={}|bound_key={}|cache_sources={cache_sources}",
            rep.nodes.len(),
            cache_generation_name(&pointer_before),
            rep.get("record_key"),
            rep.get("frontend_key"),
            rep.get("bound_key"),
        );
        return Ok(CacheOutcome {
            use_kind: CacheUse::Hit,
            line,
            nodes: rep.nodes,
        });
    }

    // 3. Cold producer build into healthy store or new isolated generation.
    let rec_out = scratch.path.join("rec-out.txt");
    let cold_out = scratch.path.join("cold.txt");
    let env = make_env("cold", &cold_out, "", &rec_out.display().to_string());
    let txt = exec_platform_driver(&frontend, &env, "M5FC_OUT")?;
    let cold = CacheReport::parse(&txt);
    if cold.get("status") != "ok" {
        return Ok(CacheOutcome {
            use_kind: CacheUse::Direct,
            line: format!(
                "CACHE|status=ok|hit=0|admit_code={admit_code}|axis={mismatch_axis}|producer_calls=1|action=direct|outcome={}|restore={restore_state}",
                cold.get("outcome")
            ),
            nodes: Vec::new(),
        });
    }
    if cold.get("publish_code") != "0" {
        return Err(format!(
            "cache publish refused: code {}",
            cold.get("publish_code")
        ));
    }
    let record = std::fs::read(&rec_out).map_err(|e| format!("read rec-out: {e}"))?;
    let record_key = cold.get("record_key").to_string();
    let (store_dir, action, switch_ptr) = if let Some(dir) = healthy_store {
        (dir, "cold-publish", false)
    } else {
        let gen = cache_next_generation(cache_dir)?;
        let dir = cache_dir.join(&gen).join("store");
        std::fs::create_dir_all(&dir).map_err(|e| format!("create isolated gen: {e}"))?;
        (dir, "cold-isolated", true)
    };
    let store = ManagedStore::open(&store_dir).map_err(|e| format!("open store: {e}"))?;
    let expected = if action == "cold-publish" && roots_before.len() == 1 {
        Some(roots_before[0].as_str())
    } else {
        None
    };
    let id = store
        .put_artifact(PutRequest {
            layer: CACHE_LAYER,
            key: QueryKey {
                layer: CACHE_LAYER,
                components: vec![("record_key".into(), record_key)],
            },
            kind: ChunkKind::CstPage,
            payload: record,
            edges: Vec::new(),
            project: None,
        })
        .map_err(|e| format!("put_artifact: {e}"))?;
    store
        .replace_current_root(&project, CACHE_ROOT_KIND, expected, &id)
        .map_err(|e| format!("replace_current_root: {e}"))?;
    if switch_ptr || pointer_before == "<absent>" {
        cache_write_pointer(cache_dir, &store_dir)?;
    }
    let gen_name = cache_generation_name(&store_dir.display().to_string());
    let line = format!(
        "CACHE|status=ok|hit=0|admit_code={admit_code}|axis={mismatch_axis}|producer_calls=1|action={action}|node_count={}|restore={restore_state}|gen={gen_name}|record_key={}|frontend_key={}|bound_key={}|cache_sources={cache_sources}",
        cold.nodes.len(),
        cold.get("record_key"),
        cold.get("frontend_key"),
        cold.get("bound_key"),
    );
    Ok(CacheOutcome {
        use_kind: CacheUse::Cold,
        line,
        nodes: cold.nodes,
    })
}

// ---------------------------------------------------------------------------
// Clean-directory declarative rebuild & plugin lifecycle
// ---------------------------------------------------------------------------

#[derive(Debug)]
struct RebuildReport {
    receipt_json: String,
    apg_path: PathBuf,
    closure_dir: PathBuf,
    apg_bytes_len: usize,
    apg_blake3: String,
    apg_av_rc: i32,
    overlay_reader_reports: Vec<JsonValue>,
}

fn rebuild_from_manifest(
    inputs_dir: &Path,
    manifest_path: &Path,
    out_dir: &Path,
    generator_bin: Option<&Path>,
    sdk_tool: Option<&Path>,
) -> Result<RebuildReport, String> {
    ensure_abs(inputs_dir, "inputs dir")?;
    ensure_abs(manifest_path, "manifest path")?;
    ensure_empty_or_absent_out_dir(out_dir)?;

    let manifest_raw = read_regular_utf8(manifest_path, "declarative manifest")?;
    let manifest = parse_rebuild_manifest(&manifest_raw)?;
    check_manifest_host_target(&manifest)?;

    // 1. Verify base grammar & overlay sources strictly from `inputs_dir`.
    let base_path = inputs_dir.join(&manifest.grammar_path);
    let base_bytes = read_regular_file(&base_path, "base grammar")?;
    let base_sha = sha256_hex(&base_bytes);
    let base_b3 = blake3_hex(&base_bytes);
    if base_sha != manifest.grammar_sha256 || base_b3 != manifest.grammar_blake3 {
        return Err(format!(
            "ERR_GRAMMAR_DRIFT: base grammar digest mismatch (sha={base_sha}, b3={base_b3})"
        ));
    }
    let base_src = String::from_utf8(base_bytes).map_err(|_| "base grammar not UTF-8")?;

    // 2. Verify Parser-028 overlay_reader.at strictly from `inputs_dir`.
    let reader_path = inputs_dir.join(&manifest.reader_path);
    let reader_bytes = read_regular_file(&reader_path, "Parser-028 overlay_reader.at")?;
    let reader_sha = sha256_hex(&reader_bytes);
    if reader_sha != manifest.reader_sha256 || reader_sha != OVERLAY_READER_SHA256 {
        return Err(format!(
            "ERR_READER_DRIFT: overlay_reader.at SHA-256 `{reader_sha}` != expected `{}`",
            manifest.reader_sha256
        ));
    }
    let reader_src = String::from_utf8(reader_bytes).map_err(|_| "overlay_reader not UTF-8")?;
    let (reader_mod, reader_analysis_bytes) = compile_overlay_reader_cached(&reader_src)?;

    // 3. Verify every declared overlay, run Parser-028 pure Auto reader on AV,
    //    and compare against independent Rust `inspect_overlay_header`.
    let mut overlay_sources: Vec<String> = Vec::with_capacity(manifest.overlays.len());
    let mut overlay_paths: Vec<PathBuf> = Vec::with_capacity(manifest.overlays.len());
    let mut ovm_entries: Vec<OvmEntry> = Vec::with_capacity(manifest.overlays.len());
    let mut reader_reports: Vec<JsonValue> = Vec::with_capacity(manifest.overlays.len());

    for ov in &manifest.overlays {
        let ov_path = inputs_dir.join(&ov.path);
        let ov_bytes = read_regular_file(&ov_path, &format!("overlay `{}`", ov.name))?;
        let ov_sha = sha256_hex(&ov_bytes);
        let ov_b3 = blake3_hex(&ov_bytes);
        if ov_sha != ov.sha256 || ov_b3 != ov.blake3 {
            return Err(format!(
                "ERR_OVERLAY_MISMATCH: overlay `{}` digest mismatch (sha={ov_sha}, b3={ov_b3})",
                ov.name
            ));
        }
        let ov_src =
            String::from_utf8(ov_bytes).map_err(|_| format!("overlay `{}` not UTF-8", ov.name))?;
        let rust_hdr = inspect_overlay_header(&ov_src).map_err(|e| {
            format!(
                "ERR_OVERLAY_MISMATCH: Rust inspect_overlay_header failed for `{}`: {e:?}",
                ov.name
            )
        })?;
        if rust_hdr.name != ov.name
            || rust_hdr.revision != ov.revision
            || rust_hdr.extends != manifest.grammar_name_base
        {
            return Err(format!(
                "ERR_OVERLAY_MISMATCH: Rust header {:?} != manifest `{}` rev {}",
                rust_hdr, ov.name, ov.revision
            ));
        }
        let auto_outcome = run_overlay_reader_on_av(&reader_mod, &ov_src)?;
        match (&ov.reader_subset as &str, auto_outcome) {
            ("supported", OverlayReaderOutcome::Ok(facts)) => {
                if fact_value(&facts, "grammar.name") != rust_hdr.name
                    || fact_value(&facts, "grammar.revision") != rust_hdr.revision.to_string()
                    || fact_value(&facts, "grammar.extends") != rust_hdr.extends
                {
                    return Err(format!(
                        "ERR_OVERLAY_MISMATCH: Auto overlay_reader facts disagree with Rust header for `{}`",
                        ov.name
                    ));
                }
                reader_reports.push(json!({
                    "overlay": ov.name,
                    "subset": "supported",
                    "status": "OK",
                    "analysis_bytes": reader_analysis_bytes,
                    "fact_count": facts.len(),
                    "contextual_id": fact_value(&facts, "contextual.id"),
                    "contextual_spelling": fact_value(&facts, "contextual.spelling"),
                    "rule_name": fact_value(&facts, "rule.name"),
                    "rule_step_of": fact_value(&facts, "rule.step.of"),
                    "rule_step_field": fact_value(&facts, "rule.step.field"),
                }));
            }
            ("unsupported", OverlayReaderOutcome::Err(err)) => {
                let want_cat = ov
                    .expected_reader_error
                    .as_deref()
                    .unwrap_or("ERR_UNSUPPORTED");
                if err.category != want_cat {
                    return Err(format!(
                        "ERR_OVERLAY_MISMATCH: overlay `{}` expected reader error `{want_cat}`, got `{}`",
                        ov.name, err.category
                    ));
                }
                if let Some(want_det) = &ov.expected_reader_detail {
                    if &err.detail != want_det {
                        return Err(format!(
                            "ERR_OVERLAY_MISMATCH: overlay `{}` expected reader detail `{want_det}`, got `{}`",
                            ov.name, err.detail
                        ));
                    }
                }
                reader_reports.push(json!({
                    "overlay": ov.name,
                    "subset": "unsupported",
                    "status": err.category,
                    "span": format!("{}..{}", err.start, err.end),
                    "detail": err.detail,
                    "analysis_bytes": reader_analysis_bytes,
                }));
            }
            (subset, other) => {
                return Err(format!(
                    "ERR_OVERLAY_MISMATCH: overlay `{}` subset `{subset}` got unexpected reader outcome {other:?}",
                    ov.name
                ));
            }
        }
        ovm_entries.push(OvmEntry {
            name: ov.name.clone(),
            revision: ov.revision,
            blake3: ov.blake3.clone(),
        });
        overlay_paths.push(ov_path);
        overlay_sources.push(ov_src);
    }

    // 4. Independent Rust grammar+overlay compile and APG1/APG2 container encoding.
    let ov_refs: Vec<&str> = overlay_sources.iter().map(String::as_str).collect();
    let program = compile_profile_overlay(&base_src, Some(&manifest.profile), &ov_refs)
        .map_err(|e| format!("Rust compile_profile_overlay failed: {e:?}"))?;
    if program.name != manifest.full_grammar_name {
        return Err(format!(
            "ERR_GRAMMAR_DRIFT: compiled name `{}` != manifest `{}`",
            program.name, manifest.full_grammar_name
        ));
    }
    if program.grammar_id().as_str() != manifest.grammar_id {
        return Err(format!(
            "ERR_GRAMMAR_ID_MISMATCH: compiled `{}` != manifest `{}`",
            program.grammar_id().as_str(),
            manifest.grammar_id
        ));
    }
    let ovm = if ovm_entries.is_empty() {
        None
    } else {
        Some(OverlayManifestBin {
            base_name: manifest.grammar_name_base.clone(),
            base_blake3: manifest.grammar_blake3.clone(),
            overlays: ovm_entries,
        })
    };
    let apg_bytes = encode_apg(&program, Some(&manifest.profile), ovm.as_ref())?;
    let decoded = decode_and_verify_apg(&apg_bytes)?;
    if decoded.container_version != manifest.container_version {
        return Err(format!(
            "ERR_BAD_CONTAINER_VERSION: encoded v{} != manifest v{}",
            decoded.container_version, manifest.container_version
        ));
    }
    if decoded.profile != manifest.profile || decoded.abi != manifest.abi {
        return Err(format!(
            "ERR_ABI_MISMATCH: decoded profile/abi (`{}`, {:?}) != manifest (`{}`, {:?})",
            decoded.profile, decoded.abi, manifest.profile, manifest.abi
        ));
    }
    if decoded.overlay_manifest.is_some() != manifest.has_ovm1 {
        return Err("ERR_OVERLAY_MISMATCH: OVM1 presence disagrees with manifest".into());
    }
    if apg_bytes.len() != manifest.apg_expected_bytes
        || decoded.blake3 != manifest.apg_expected_blake3
    {
        return Err(format!(
            "ERR_BAD_APG_CHECKSUM: encoded APG ({} B, {}) != manifest ({} B, {})",
            apg_bytes.len(),
            decoded.blake3,
            manifest.apg_expected_bytes,
            manifest.apg_expected_blake3
        ));
    }

    // 5. Materialize output directory & generated 5-module bundle (either via
    //    prepared standalone `auto-parser` binary OR strictly from `inputs_dir`).
    std::fs::create_dir_all(out_dir)
        .map_err(|e| format!("create output dir {}: {e}", out_dir.display()))?;
    let gen5_dir = out_dir.join("gen5");
    std::fs::create_dir_all(&gen5_dir)
        .map_err(|e| format!("create gen5 dir {}: {e}", gen5_dir.display()))?;
    let mut generator_mode = "staged-inputs";

    if let Some(gen_bin) = generator_bin {
        if !gen_bin.is_file() {
            return Err(format!(
                "M5DIALECT-PREPARE-MISSING: generator binary not found: {}",
                gen_bin.display()
            ));
        }
        // Live `auto-parser compile` cross-check against our Rust APG1/APG2 bytes.
        let cli_apg_path = out_dir.join("cli-check.apg");
        let mut cargs = vec![
            "compile".to_string(),
            base_path.display().to_string(),
            "--profile".to_string(),
            manifest.profile.clone(),
            "-o".to_string(),
            cli_apg_path.display().to_string(),
            "--json".to_string(),
        ];
        for ovp in &overlay_paths {
            cargs.push("--overlay".to_string());
            cargs.push(ovp.display().to_string());
        }
        let cout = Command::new(gen_bin)
            .current_dir(out_dir)
            .args(&cargs)
            .output()
            .map_err(|e| format!("spawn auto-parser compile: {e}"))?;
        if !cout.status.success() {
            return Err(format!(
                "auto-parser compile failed: {}",
                String::from_utf8_lossy(&cout.stderr)
            ));
        }
        let cli_apg_bytes = read_regular_file(&cli_apg_path, "cli compiled apg")?;
        let _ = std::fs::remove_file(&cli_apg_path);
        if cli_apg_bytes != apg_bytes {
            return Err(format!(
                "ERR_BAD_APG_CHECKSUM: live auto-parser compile ({} B, {}) != independent APG ({} B, {})",
                cli_apg_bytes.len(),
                blake3_hex(&cli_apg_bytes),
                apg_bytes.len(),
                decoded.blake3
            ));
        }

        // Live `auto-parser codegen` into `gen5_dir`.
        let mut gargs = vec![
            "codegen".to_string(),
            "--grammar".to_string(),
            base_path.display().to_string(),
            "--profile".to_string(),
            manifest.profile.clone(),
            "--target".to_string(),
            "aace-frontend".to_string(),
            "-o".to_string(),
            gen5_dir.display().to_string(),
            "--json".to_string(),
        ];
        for ovp in &overlay_paths {
            gargs.push("--overlay".to_string());
            gargs.push(ovp.display().to_string());
        }
        let gout = Command::new(gen_bin)
            .current_dir(out_dir)
            .args(&gargs)
            .output()
            .map_err(|e| format!("spawn auto-parser codegen: {e}"))?;
        if !gout.status.success() {
            return Err(format!(
                "auto-parser codegen failed: {}",
                String::from_utf8_lossy(&gout.stderr)
            ));
        }
        generator_mode = "live-auto-parser-cli";
    } else {
        let src_bundle = inputs_dir.join(&manifest.bundle_dir);
        for name in AACE_FRONTEND_FILES {
            let src_file = src_bundle.join(name);
            let raw = read_regular_file(&src_file, &format!("staged module `{name}`"))?;
            std::fs::write(gen5_dir.join(name), &raw)
                .map_err(|e| format!("write gen5 `{name}`: {e}"))?;
        }
    }

    // 6. Validate 5 generated modules against manifest AND PLAN-1438 lock.
    let mut gen5_files = Vec::with_capacity(5);
    for spec in &manifest.files {
        let raw = read_regular_file(&gen5_dir.join(&spec.name), &spec.name)?;
        if raw.contains(&b'\r') {
            return Err(format!("ERR_CLOSURE_DRIFT: `{}` contains CRLF", spec.name));
        }
        let sha = sha256_hex(&raw);
        if raw.len() != spec.bytes || sha != spec.sha256 {
            return Err(format!(
                "ERR_CLOSURE_DRIFT: `{}` drift (expected {} B {}, got {} B {sha})",
                spec.name,
                spec.bytes,
                spec.sha256,
                raw.len()
            ));
        }
        let text = String::from_utf8(raw).map_err(|_| format!("`{}` not UTF-8", spec.name))?;
        gen5_files.push((spec.name.clone(), text));
    }
    let validated = validate_profile_files(&manifest.config, &gen5_files)
        .map_err(|e| format!("ERR_CLOSURE_DRIFT: {e}"))?;
    if validated.domain_map_hash != manifest.domain_map_hash {
        return Err(format!(
            "ERR_MAPPING_MISMATCH: validated domain_map_hash `{}` != manifest `{}`",
            validated.domain_map_hash, manifest.domain_map_hash
        ));
    }
    if validated.source_hash != manifest.source_hash {
        return Err(format!(
            "ERR_CLOSURE_DRIFT: validated source_hash `{}` != manifest `{}`",
            validated.source_hash, manifest.source_hash
        ));
    }

    // 7. Publish assembled 10-file closure + binary APG container + manifest copy.
    let closure_dir = out_dir.join("closure");
    publish_assembled_profile(&manifest.config, Some(&gen5_dir), &closure_dir)
        .map_err(|e| format!("ERR_CLOSURE_DRIFT: publish_assembled_profile: {e}"))?;
    let (_, reopened_closure) = reopen_assembled_profile(&manifest.config, &closure_dir)
        .map_err(|e| format!("ERR_CLOSURE_DRIFT: reopen: {e}"))?;

    let apg_path = out_dir.join("plugin.apg");
    write_atomic_file(&apg_path, &apg_bytes)?;
    write_atomic_file(&out_dir.join("manifest.json"), manifest_raw.as_bytes())?;

    // 8. Verify generated `rt_validate_apg_header` on AV accepts the real APG container.
    let apg_av_rc = run_av_apg_header_check(&reopened_closure, &apg_bytes)?;
    if apg_av_rc != manifest.container_version as i32 {
        return Err(format!(
            "ERR_BAD_CONTAINER_VERSION: AV rt_validate_apg_header returned {apg_av_rc}, expected {}",
            manifest.container_version
        ));
    }

    // 9. Optional 1459 `.m5sdk` packaging from the freshly rebuilt `gen5_dir`.
    let mut sdk_manifest_sha: Option<String> = None;
    if let Some(tool) = sdk_tool {
        if !tool.is_file() {
            return Err(format!(
                "M5DIALECT-PREPARE-MISSING: m5-frontend-sdk binary not found: {}",
                tool.display()
            ));
        }
        let sdk_pkg = out_dir.join("sdk-package");
        let sdk_trusted = out_dir.join("trusted.m5sdk");
        let pout = Command::new(tool)
            .args([
                "package",
                "--config",
                &manifest.config,
                "--bundle",
                &gen5_dir.display().to_string(),
                "--out",
                &sdk_pkg.display().to_string(),
                "--trusted-out",
                &sdk_trusted.display().to_string(),
            ])
            .output()
            .map_err(|e| format!("spawn m5-frontend-sdk package: {e}"))?;
        if !pout.status.success() {
            return Err(format!(
                "m5-frontend-sdk package failed: {}",
                String::from_utf8_lossy(&pout.stderr)
            ));
        }
        let vout = Command::new(sdk_pkg.join(TOOL_REL))
            .args([
                "verify",
                "--sdk",
                &sdk_pkg.display().to_string(),
                "--trusted",
                &sdk_trusted.display().to_string(),
            ])
            .output()
            .map_err(|e| format!("spawn installed sdk verify: {e}"))?;
        if !vout.status.success() {
            return Err(format!(
                "installed m5-frontend-sdk verify failed: {}",
                String::from_utf8_lossy(&vout.stderr)
            ));
        }
        let trusted_bytes = read_regular_file(&sdk_trusted, "trusted.m5sdk")?;
        sdk_manifest_sha = Some(sha256_hex(&trusted_bytes));
    }

    // 10. Write normalized receipt (zero absolute temp paths -> deterministic across clean dirs).
    let mut closure_entries = Vec::new();
    let mut names: Vec<String> = std::fs::read_dir(&closure_dir)
        .map_err(|e| format!("list closure: {e}"))?
        .map(|r| r.map(|e| e.file_name().to_string_lossy().to_string()))
        .collect::<Result<Vec<_>, _>>()
        .map_err(|e| format!("list closure names: {e}"))?;
    names.sort();
    for name in names {
        let raw = read_regular_file(&closure_dir.join(&name), &name)?;
        closure_entries.push(json!({
            "name": name,
            "bytes": raw.len(),
            "sha256": sha256_hex(&raw),
        }));
    }

    let receipt = json!({
        "schema": "m5-dialect-rebuild-receipt/1",
        "input_group": manifest.input_group,
        "generation": manifest.generation,
        "config": manifest.config,
        "profile": manifest.profile,
        "generator_mode": generator_mode,
        "generator": manifest.generator,
        "generator_commit": manifest.generator_commit,
        "grammar_source_sha256": manifest.grammar_sha256,
        "grammar_name": decoded.grammar_name,
        "grammar_id": decoded.grammar_id,
        "domain_map_hash": manifest.domain_map_hash,
        "source_hash": manifest.source_hash,
        "modules_digest": validated.modules_digest,
        "plugin_container": {
            "format": manifest.container_format,
            "container_version": decoded.container_version,
            "flags": decoded.flags,
            "bytes": apg_bytes.len(),
            "blake3": decoded.blake3,
            "av_rt_validate_rc": apg_av_rc,
            "ovm1": decoded.overlay_manifest.as_ref().map(|o| json!({
                "base_name": o.base_name,
                "base_blake3": o.base_blake3,
                "overlays": o.overlays.iter().map(|e| json!({
                    "name": e.name,
                    "revision": e.revision,
                    "blake3": e.blake3,
                })).collect::<Vec<_>>()
            })),
        },
        "overlay_reader": {
            "source_commit": manifest.reader_source_commit,
            "adopted_parser_commit": manifest.reader_adopted_commit,
            "sha256": manifest.reader_sha256,
            "reports": reader_reports,
        },
        "target": {
            "runtime_host": manifest.runtime_host,
            "triple": manifest.target_triple,
        },
        "closure_files": closure_entries,
        "sdk_trusted_manifest_sha256": sdk_manifest_sha,
    });
    let receipt_json = serde_json::to_string_pretty(&receipt)
        .map_err(|e| format!("serialize receipt: {e}"))?
        + "\n";
    write_atomic_file(
        &out_dir.join("rebuild-receipt.json"),
        receipt_json.as_bytes(),
    )?;

    Ok(RebuildReport {
        receipt_json,
        apg_path,
        closure_dir,
        apg_bytes_len: apg_bytes.len(),
        apg_blake3: decoded.blake3,
        apg_av_rc,
        overlay_reader_reports: reader_reports,
    })
}

// ---------------------------------------------------------------------------
// Plugin installation, strict preflight (`verify-plugin`), switch, rollback
// ---------------------------------------------------------------------------

#[derive(Debug)]
struct VerifiedPlugin {
    gen_dir: PathBuf,
    manifest: RebuildManifest,
    apg_bytes: Vec<u8>,
    apg: DecodedApg,
    closure_dir: PathBuf,
    closure_files: Vec<(String, String)>,
    modules_digest: String,
    apg_av_rc: i32,
}

fn validate_version_name(version: &str) -> Result<(), String> {
    if version.is_empty()
        || !version
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'))
    {
        return Err(format!("ERR_ACTIVE_INVALID: {version}"));
    }
    Ok(())
}

fn install_rebuilt_generation(
    rebuilt_dir: &Path,
    install_root: &Path,
    version_name: &str,
) -> Result<PathBuf, String> {
    validate_version_name(version_name)?;
    ensure_abs(rebuilt_dir, "rebuilt dir")?;
    reject_linked_path(rebuilt_dir)?;
    reject_linked_path(&rebuilt_dir.join("closure"))?;
    reject_linked_path(&install_root.join(version_name))?;
    ensure_abs(install_root, "install root")?;
    let gen_dir = install_root.join(version_name);
    if gen_dir.exists() {
        return Err(format!(
            "generation `{version_name}` already installed at {}",
            gen_dir.display()
        ));
    }
    std::fs::create_dir_all(&gen_dir)
        .map_err(|e| format!("create generation dir {}: {e}", gen_dir.display()))?;
    for fname in ["manifest.json", "plugin.apg", "rebuild-receipt.json"] {
        let raw = read_regular_file(&rebuilt_dir.join(fname), fname)?;
        write_atomic_file(&gen_dir.join(fname), &raw)?;
    }
    copy_dir_recursive(&rebuilt_dir.join("closure"), &gen_dir.join("closure"))?;
    Ok(gen_dir)
}

fn verify_installed_plugin(
    install_root: &Path,
    version_name: &str,
    trusted_manifest_path: &Path,
) -> Result<VerifiedPlugin, String> {
    ensure_abs(install_root, "install root")?;
    validate_version_name(version_name)?;
    ensure_abs(trusted_manifest_path, "trusted manifest")?;
    reject_linked_path(trusted_manifest_path)?;
    reject_linked_path(&install_root.join(version_name).join("closure"))?;
    let root_canon = std::fs::canonicalize(install_root)
        .map_err(|e| format!("canonicalize install root: {e}"))?;
    let trusted_canon = std::fs::canonicalize(trusted_manifest_path)
        .map_err(|e| format!("canonicalize trusted manifest: {e}"))?;
    if trusted_canon.starts_with(&root_canon) {
        return Err(
            "ERR_MANIFEST_MISMATCH: trusted manifest must reside outside install root".into(),
        );
    }
    let gen_dir = root_canon.join(version_name);
    if !gen_dir.is_dir() {
        return Err(format!(
            "ERR_GENERATION_MISSING: generation `{version_name}` missing under {}",
            root_canon.display()
        ));
    }
    let trusted_bytes = read_regular_file(&trusted_canon, "trusted manifest")?;
    let pkg_bytes = read_regular_file(&gen_dir.join("manifest.json"), "package manifest")?;
    if trusted_bytes != pkg_bytes {
        return Err(
            "ERR_MANIFEST_MISMATCH: installed manifest.json differs from external trusted manifest"
                .into(),
        );
    }
    let trusted_str =
        std::str::from_utf8(&trusted_bytes).map_err(|_| "trusted manifest not UTF-8")?;
    let manifest = parse_rebuild_manifest(trusted_str)?;
    check_manifest_host_target(&manifest)?;

    // Decode and verify binary APG1 / APG2 container.
    let apg_bytes = read_regular_file(&gen_dir.join("plugin.apg"), "plugin.apg")?;
    let apg = decode_and_verify_apg(&apg_bytes)?;
    if apg.container_version != manifest.container_version {
        return Err(format!(
            "ERR_BAD_CONTAINER_VERSION: plugin.apg v{} != trusted manifest v{}",
            apg.container_version, manifest.container_version
        ));
    }
    if apg.profile != manifest.profile || apg.abi != manifest.abi {
        return Err(format!(
            "ERR_ABI_MISMATCH: plugin.apg profile/abi (`{}`, {:?}) != trusted manifest (`{}`, {:?})",
            apg.profile, apg.abi, manifest.profile, manifest.abi
        ));
    }
    if apg.overlay_manifest.is_some() != manifest.has_ovm1 {
        return Err(
            "ERR_OVERLAY_MISMATCH: plugin.apg OVM1 presence disagrees with manifest".into(),
        );
    }
    if let Some(ovm) = &apg.overlay_manifest {
        if ovm.base_name != manifest.grammar_name_base
            || ovm.base_blake3 != manifest.grammar_blake3
            || ovm.overlays.len() != manifest.overlays.len()
        {
            return Err("ERR_OVERLAY_MISMATCH: OVM1 base/count differs from manifest".into());
        }
        for (actual, want) in ovm.overlays.iter().zip(manifest.overlays.iter()) {
            if actual.name != want.name
                || actual.revision != want.revision
                || actual.blake3 != want.blake3
            {
                return Err(format!(
                    "ERR_OVERLAY_MISMATCH: OVM1 entry `{}` rev {} ({}) != manifest `{}` rev {} ({})",
                    actual.name,
                    actual.revision,
                    actual.blake3,
                    want.name,
                    want.revision,
                    want.blake3
                ));
            }
        }
    }
    if apg_bytes.len() != manifest.apg_expected_bytes || apg.blake3 != manifest.apg_expected_blake3
    {
        return Err(format!(
            "ERR_BAD_APG_CHECKSUM: plugin.apg ({} B, {}) != manifest ({} B, {})",
            apg_bytes.len(),
            apg.blake3,
            manifest.apg_expected_bytes,
            manifest.apg_expected_blake3
        ));
    }
    if apg.grammar_id != manifest.grammar_id || apg.grammar_name != manifest.full_grammar_name {
        return Err(format!(
            "ERR_GRAMMAR_ID_MISMATCH: plugin.apg `{}` ({}) != manifest `{}` ({})",
            apg.grammar_name, apg.grammar_id, manifest.full_grammar_name, manifest.grammar_id
        ));
    }

    // Reopen and validate the 10-file assembled closure strictly from disk.
    let closure_dir = gen_dir.join("closure");
    let (bundle, closure_files) = reopen_assembled_profile(&manifest.config, &closure_dir)
        .map_err(|e| format!("ERR_CLOSURE_DRIFT: {e}"))?;
    if bundle.domain_map_hash != manifest.domain_map_hash {
        return Err(format!(
            "ERR_MAPPING_MISMATCH: closure domain_map_hash `{}` != manifest `{}`",
            bundle.domain_map_hash, manifest.domain_map_hash
        ));
    }
    let want_overlays: Vec<String> = manifest.overlays.iter().map(|o| o.name.clone()).collect();
    if bundle.overlays != want_overlays {
        return Err(format!(
            "ERR_OVERLAY_MISMATCH: closure overlays {:?} != manifest {:?}",
            bundle.overlays, want_overlays
        ));
    }
    if bundle.grammar_id != manifest.grammar_id || bundle.source_hash != manifest.source_hash {
        return Err("ERR_CLOSURE_DRIFT: closure identity disagrees with manifest".into());
    }

    // Verify APG header on AV via generated `rt_validate_apg_header`.
    let apg_av_rc = run_av_apg_header_check(&closure_files, &apg_bytes)?;
    if apg_av_rc != manifest.container_version as i32 {
        return Err(format!(
            "ERR_BAD_CONTAINER_VERSION: AV rt_validate_apg_header returned {apg_av_rc}, expected {}",
            manifest.container_version
        ));
    }

    Ok(VerifiedPlugin {
        gen_dir,
        manifest,
        apg_bytes,
        apg,
        closure_dir,
        closure_files,
        modules_digest: bundle.modules_digest,
        apg_av_rc,
    })
}

fn read_active_version(install_root: &Path) -> Result<String, String> {
    let raw = read_regular_utf8(&install_root.join("active"), "active selector")?;
    let trimmed = raw.trim().to_string();
    validate_version_name(&trimmed)?;
    Ok(trimmed)
}

fn switch_active_plugin(
    install_root: &Path,
    candidate_version: &str,
    trusted_manifest_path: &Path,
) -> Result<VerifiedPlugin, String> {
    // Full preflight BEFORE touching `active`!
    let verified = verify_installed_plugin(install_root, candidate_version, trusted_manifest_path)?;
    write_atomic_file(
        &install_root.join("active"),
        format!("{candidate_version}\n").as_bytes(),
    )?;
    Ok(verified)
}

fn rollback_active_plugin(
    install_root: &Path,
    previous_version: &str,
    previous_trusted_manifest: &Path,
) -> Result<VerifiedPlugin, String> {
    switch_active_plugin(install_root, previous_version, previous_trusted_manifest)
}

fn split_sections(formatted: &str) -> Result<(&str, &str, &str), String> {
    let after_cst = formatted
        .strip_prefix("CST\n")
        .ok_or("formatted sections missing CST")?;
    let (cst, rest) = after_cst
        .split_once("\nDIAGS\n")
        .ok_or("formatted sections missing DIAGS")?;
    let (diags, ast) = if let Some((d, a)) = rest.split_once("\nAST\n") {
        (d, a)
    } else if let Some(a) = rest.strip_prefix("AST\n") {
        ("", a)
    } else {
        return Err("formatted sections missing AST".into());
    };
    Ok((cst, diags, ast))
}

fn parse_active_plugin_with_mode(
    install_root: &Path,
    trusted_manifest_path: &Path,
    source_path: &Path,
    cache_dir: Option<&Path>,
    allow_c72274c_slot_diag_delta: bool,
) -> Result<(VerifiedPlugin, String, Option<CacheOutcome>), String> {
    ensure_abs(source_path, "source path")?;
    let active = read_active_version(install_root)?;
    let verified = verify_installed_plugin(install_root, &active, trusted_manifest_path)?;
    let src = read_regular_utf8(source_path, "runtime source")?;
    let cache_out = if let Some(cd) = cache_dir {
        Some(cache_aware_parse(&verified, &src, cd)?)
    } else {
        None
    };
    if let Some(co) = &cache_out {
        if co.use_kind != CacheUse::Direct {
            let want_nodes = reference_cache_node_rows(&verified.apg.program, &src)?;
            if co.nodes != want_nodes {
                return Err(
                    "ERR_CACHE_NODE_MISMATCH: cached nodes differ from Rust reference".into(),
                );
            }
            return Ok((verified, String::new(), cache_out));
        }
    }
    let parsed_out = run_av_parse_with_apg(&verified.closure_files, &verified.apg_bytes, &src)?;
    let av_sections = extract_sections_from_driver_output(&parsed_out)?;
    let rust_sections = reference_sections_from_program(&verified.apg.program, &src)?;
    if av_sections != rust_sections {
        if allow_c72274c_slot_diag_delta {
            // Documented `auto-parser@c72274ca` delta: CST and AST are 100% byte-identical,
            // and every AV diagnostic line appears at the exact same span in Rust, while
            // Rust additionally emits `expected 'view' at the declared 'view' slot` on
            // `age-h0` contextual slot recovery.
            let (av_cst, av_diags, av_ast) = split_sections(&av_sections)?;
            let (ru_cst, ru_diags, ru_ast) = split_sections(&rust_sections)?;
            if av_cst != ru_cst || av_ast != ru_ast {
                return Err(format!(
                    "ERR_PARITY_MISMATCH: CST/AST differ even under slot-diag tolerance\n--- AV ---\n{av_sections}\n--- RUST ---\n{rust_sections}"
                ));
            }
            let ru_lines: Vec<&str> = ru_diags.lines().collect();
            for line in av_diags.lines() {
                if !ru_lines.contains(&line) {
                    return Err(format!(
                        "ERR_PARITY_MISMATCH: AV diag `{line}` missing from Rust diags:\n{ru_diags}"
                    ));
                }
            }
        } else {
            return Err(format!(
                "ERR_PARITY_MISMATCH: generated AV output differs from independent Rust syntax-runtime\n--- AV ---\n{av_sections}\n--- RUST ---\n{rust_sections}"
            ));
        }
    }
    Ok((verified, parsed_out, cache_out))
}

fn parse_active_plugin(
    install_root: &Path,
    trusted_manifest_path: &Path,
    source_path: &Path,
    cache_dir: Option<&Path>,
) -> Result<(VerifiedPlugin, String, Option<CacheOutcome>), String> {
    parse_active_plugin_with_mode(
        install_root,
        trusted_manifest_path,
        source_path,
        cache_dir,
        false,
    )
}

// ---------------------------------------------------------------------------
// Staging clean inputs (for standalone CLI / second clean dir V-04)
// ---------------------------------------------------------------------------

fn stage_clean_inputs(
    repo_root: &Path,
    out_inputs_dir: &Path,
    overlay_reader_override: Option<&Path>,
) -> Result<(), String> {
    ensure_empty_or_absent_out_dir(out_inputs_dir)?;
    std::fs::create_dir_all(out_inputs_dir)
        .map_err(|e| format!("create inputs dir {}: {e}", out_inputs_dir.display()))?;

    let copy_one = |src: &Path, rel: &str| -> Result<(), String> {
        let bytes = read_regular_file(src, rel)?;
        let dst = out_inputs_dir.join(rel);
        if let Some(parent) = dst.parent() {
            std::fs::create_dir_all(parent)
                .map_err(|e| format!("create parent {}: {e}", parent.display()))?;
        }
        std::fs::write(&dst, &bytes).map_err(|e| format!("write {}: {e}", dst.display()))
    };

    copy_one(
        &repo_root.join("grammars/auto-source.at"),
        "grammars/auto-source.at",
    )?;
    for ov in [
        "auto-file-mode.at",
        "auto-age.at",
        "auto-ui-component.at",
        "auto-config.at",
    ] {
        copy_one(
            &repo_root.join("grammars/overlays").join(ov),
            &format!("grammars/overlays/{ov}"),
        )?;
    }
    let fixtures_root = repo_root.join("tests/aac-syntax/fixtures/m5-dialect-rebuild");
    let reader_src_path = match overlay_reader_override {
        Some(p) => p.to_path_buf(),
        None => fixtures_root.join("overlay_reader.at"),
    };
    let reader_bytes = read_regular_file(&reader_src_path, "overlay_reader.at")?;
    let rsha = sha256_hex(&reader_bytes);
    if rsha != OVERLAY_READER_SHA256 {
        return Err(format!(
            "ERR_READER_DRIFT: overlay_reader.at `{}` sha256 {rsha} != {OVERLAY_READER_SHA256}",
            reader_src_path.display()
        ));
    }
    let reader_dst = out_inputs_dir.join("reader/overlay_reader.at");
    if let Some(parent) = reader_dst.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|e| format!("create parent {}: {e}", parent.display()))?;
    }
    std::fs::write(&reader_dst, &reader_bytes)
        .map_err(|e| format!("write staged overlay_reader.at: {e}"))?;

    copy_dir_recursive(
        &fixtures_root.join("manifests"),
        &out_inputs_dir.join("manifests"),
    )?;
    // Target-neutral grammar, APG and frontend identities are unchanged. Bind
    // staged copies of the pinned Spark source manifests to this native host
    // before they become the external trust anchors for install and rollback.
    #[cfg(all(windows, target_arch = "x86_64", target_env = "msvc"))]
    for item in std::fs::read_dir(out_inputs_dir.join("manifests")).map_err(|e| e.to_string())? {
        let path = item.map_err(|e| e.to_string())?.path();
        let mut m: JsonValue =
            serde_json::from_slice(&read_regular_file(&path, "source manifest")?)
                .map_err(|e| e.to_string())?;
        if m["schema"] != MANIFEST_SCHEMA
            || m["target"]
                != json!({
                    "runtime_host": "linux/aarch64", "triple": "aarch64-unknown-linux-gnu"
                })
        {
            return Err(format!(
                "ERR_TARGET_MISMATCH: unrecognized source manifest {}",
                path.display()
            ));
        }
        m["target"] = json!({"runtime_host": current_host(), "triple": current_target()});
        write_atomic_file(
            &path,
            &serde_json::to_vec_pretty(&m).map_err(|e| e.to_string())?,
        )?;
    }
    copy_dir_recursive(
        &fixtures_root.join("samples"),
        &out_inputs_dir.join("samples"),
    )?;
    for cfg in ["scalar", "auto-plain", "auto", "age-h0", "age-component"] {
        copy_dir_recursive(
            &repo_root
                .join("tests/aac-syntax/fixtures/aace-frontend")
                .join(cfg),
            &out_inputs_dir.join("bundles").join(cfg),
        )?;
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// CLI entrypoint
// ---------------------------------------------------------------------------

const USAGE: &str = "usage: m5-dialect-rebuild <stage-inputs|rebuild|install|verify-plugin|switch|rollback|parse|read-overlay> [options]";

fn parse_flags(
    args: Vec<std::ffi::OsString>,
    allowed: &[&str],
) -> Result<BTreeMap<String, String>, String> {
    let mut map = BTreeMap::new();
    let mut it = args.into_iter();
    while let Some(raw) = it.next() {
        let k = raw
            .into_string()
            .map_err(|_| format!("non-UTF-8 flag; {USAGE}"))?;
        if !allowed.contains(&k.as_str()) {
            return Err(format!("unknown flag `{k}`; {USAGE}"));
        }
        let v = it
            .next()
            .ok_or_else(|| format!("missing value for `{k}`; {USAGE}"))?
            .into_string()
            .map_err(|_| format!("non-UTF-8 value for `{k}`; {USAGE}"))?;
        if map.insert(k.clone(), v).is_some() {
            return Err(format!("duplicate flag `{k}`; {USAGE}"));
        }
    }
    Ok(map)
}

fn req(map: &mut BTreeMap<String, String>, k: &str) -> Result<String, String> {
    map.remove(k)
        .ok_or_else(|| format!("missing required `{k}`; {USAGE}"))
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args_os().skip(1);
    let cmd = args
        .next()
        .ok_or_else(|| format!("missing command; {USAGE}"))?
        .into_string()
        .map_err(|_| format!("non-UTF-8 command; {USAGE}"))?;
    let rest: Vec<std::ffi::OsString> = args.collect();

    match cmd.as_str() {
        "stage-inputs" => {
            let mut m = parse_flags(rest, &["--out", "--repo-root", "--overlay-reader"])?;
            let out = PathBuf::from(req(&mut m, "--out")?);
            let repo = m
                .remove("--repo-root")
                .map(PathBuf::from)
                .unwrap_or_else(|| Path::new(env!("CARGO_MANIFEST_DIR")).join("../.."));
            let reader = m.remove("--overlay-reader").map(PathBuf::from);
            stage_clean_inputs(&repo, &out, reader.as_deref())?;
            println!("M5DR|stage-inputs|status=ok|out={}", out.display());
        }
        "rebuild" => {
            let mut m = parse_flags(
                rest,
                &[
                    "--inputs",
                    "--manifest",
                    "--out",
                    "--generator-bin",
                    "--sdk-tool",
                ],
            )?;
            let inputs = PathBuf::from(req(&mut m, "--inputs")?);
            let manifest = PathBuf::from(req(&mut m, "--manifest")?);
            let out = PathBuf::from(req(&mut m, "--out")?);
            let gen_bin = m.remove("--generator-bin").map(PathBuf::from);
            let sdk_tool = m.remove("--sdk-tool").map(PathBuf::from);
            let rep = rebuild_from_manifest(
                &inputs,
                &manifest,
                &out,
                gen_bin.as_deref(),
                sdk_tool.as_deref(),
            )?;
            println!(
                "M5DR|rebuild|status=ok|out={}|apg={}|apg_bytes={}|apg_blake3={}|apg_av_rc={}|closure={}|overlay_reports={}|receipt_sha256={}",
                out.display(),
                rep.apg_path.display(),
                rep.apg_bytes_len,
                rep.apg_blake3,
                rep.apg_av_rc,
                rep.closure_dir.display(),
                rep.overlay_reader_reports.len(),
                sha256_hex(rep.receipt_json.as_bytes())
            );
        }
        "install" => {
            let mut m = parse_flags(rest, &["--rebuilt", "--install-root", "--version"])?;
            let rebuilt = PathBuf::from(req(&mut m, "--rebuilt")?);
            let root = PathBuf::from(req(&mut m, "--install-root")?);
            let ver = req(&mut m, "--version")?;
            let dir = install_rebuilt_generation(&rebuilt, &root, &ver)?;
            println!("M5DR|install|status=ok|version={ver}|dir={}", dir.display());
        }
        "verify-plugin" => {
            let mut m = parse_flags(rest, &["--install-root", "--version", "--trusted"])?;
            let root = PathBuf::from(req(&mut m, "--install-root")?);
            let ver = req(&mut m, "--version")?;
            let trusted = PathBuf::from(req(&mut m, "--trusted")?);
            let v = verify_installed_plugin(&root, &ver, &trusted)?;
            println!(
                "M5DR|verify-plugin|status=ok|version={ver}|config={}|apg_v={}|apg_av_rc={}|apg_blake3={}|grammar_id={}|closure={}",
                v.manifest.config,
                v.apg.container_version,
                v.apg_av_rc,
                v.apg.blake3,
                v.apg.grammar_id,
                v.closure_dir.display()
            );
        }
        "switch" => {
            let mut m = parse_flags(rest, &["--install-root", "--version", "--trusted"])?;
            let root = PathBuf::from(req(&mut m, "--install-root")?);
            let ver = req(&mut m, "--version")?;
            let trusted = PathBuf::from(req(&mut m, "--trusted")?);
            let v = switch_active_plugin(&root, &ver, &trusted)?;
            println!(
                "M5DR|switch|status=ok|active={ver}|config={}|apg_v={}|apg_blake3={}",
                v.manifest.config, v.apg.container_version, v.apg.blake3
            );
        }
        "rollback" => {
            let mut m = parse_flags(rest, &["--install-root", "--version", "--trusted"])?;
            let root = PathBuf::from(req(&mut m, "--install-root")?);
            let ver = req(&mut m, "--version")?;
            let trusted = PathBuf::from(req(&mut m, "--trusted")?);
            let v = rollback_active_plugin(&root, &ver, &trusted)?;
            println!(
                "M5DR|rollback|status=ok|active={ver}|config={}|apg_v={}|apg_blake3={}",
                v.manifest.config, v.apg.container_version, v.apg.blake3
            );
        }
        "parse" => {
            let mut m = parse_flags(
                rest,
                &["--install-root", "--trusted", "--source", "--cache"],
            )?;
            let root = PathBuf::from(req(&mut m, "--install-root")?);
            let trusted = PathBuf::from(req(&mut m, "--trusted")?);
            let src = PathBuf::from(req(&mut m, "--source")?);
            let cache = m.remove("--cache").map(PathBuf::from);
            let (v, parsed, cache_out) =
                parse_active_plugin(&root, &trusted, &src, cache.as_deref())?;
            println!(
                "M5DR|loaded|gen={}|config={}|apg_v={}|apg_blake3={}|closure={}",
                v.gen_dir.display(),
                v.manifest.config,
                v.apg.container_version,
                v.apg.blake3,
                v.closure_dir.display()
            );
            if let Some(co) = cache_out {
                println!("{}", co.line);
            }
            print!("{parsed}");
            println!("M5DR|parse|status=ok|config={}", v.manifest.config);
        }
        "read-overlay" => {
            let mut m = parse_flags(rest, &["--reader", "--overlay"])?;
            let reader_path = PathBuf::from(req(&mut m, "--reader")?);
            let ov_path = PathBuf::from(req(&mut m, "--overlay")?);
            let r_src = read_regular_utf8(&reader_path, "overlay_reader.at")?;
            let ov_src = read_regular_utf8(&ov_path, "overlay")?;
            let (loaded, ab) = compile_overlay_reader_cached(&r_src)?;
            match run_overlay_reader_on_av(&loaded, &ov_src)? {
                OverlayReaderOutcome::Ok(facts) => {
                    println!(
                        "M5DR|read-overlay|status=OK|facts={}|analysis_bytes={ab}",
                        facts.len()
                    );
                    for f in facts {
                        println!("{} {}..{} {}", f.key, f.start, f.end, f.value);
                    }
                }
                OverlayReaderOutcome::Err(err) => {
                    println!(
                        "M5DR|read-overlay|status={}|span={}..{}|detail={}|analysis_bytes={ab}",
                        err.category, err.start, err.end, err.detail
                    );
                }
            }
        }
        other => return Err(format!("unknown command `{other}`; {USAGE}").into()),
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// PLAN-1461 V-01..V-04 Verification Suite (`cargo test --example m5-dialect-rebuild`)
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;
    use ace_aac_syntax_conformance::m4_profiles::{
        locked_profile, AUTO_PARSER_COMMIT, GRAMMAR_SOURCE_SHA256,
    };
    use std::time::Instant;

    fn repo_root() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .expect("tests/")
            .parent()
            .expect("auto-lang root")
            .to_path_buf()
    }

    fn fixtures_dir() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("fixtures/m5-dialect-rebuild")
    }

    fn resolve_overlay_reader_path() -> PathBuf {
        if let Some(p) = std::env::var_os("M5_OVERLAY_READER_PATH") {
            let p = PathBuf::from(p);
            assert!(
                p.is_file(),
                "M5DIALECT-PREPARE-MISSING: M5_OVERLAY_READER_PATH not a file: {}",
                p.display()
            );
            return p;
        }
        fixtures_dir().join("overlay_reader.at")
    }

    fn resolve_prepared_binary(env_var: &str, names: &[&str]) -> PathBuf {
        if let Some(p) = std::env::var_os(env_var) {
            let p = PathBuf::from(p);
            if p.is_file() {
                return p;
            }
            panic!(
                "M5DIALECT-PREPARE-MISSING: {env_var} is not a regular file: {}",
                p.display()
            );
        }
        let exe = std::env::current_exe().expect("current exe");
        let mut dirs = Vec::new();
        if let Some(parent) = exe.parent() {
            dirs.push(parent.to_path_buf());
            if let Some(profile_dir) = exe.ancestors().find(|p| {
                p.file_name()
                    .is_some_and(|n| n == "debug" || n == "release")
            }) {
                dirs.push(profile_dir.join("examples"));
            }
        }
        for d in &dirs {
            for name in names {
                let cand = d.join(format!("{name}{}", std::env::consts::EXE_SUFFIX));
                if cand.is_file() {
                    return cand;
                }
            }
        }
        panic!(
            "M5DIALECT-PREPARE-MISSING: prepared binary `{}` not found in {:?}; run `cargo build --offline --locked -j 4 --profile test -p ace-aac-syntax-conformance --example m5-frontend-sdk --example m5-dialect-rebuild` before tests",
            names[0], dirs
        );
    }

    fn stage_test_inputs(tag: &str) -> (ScratchDir, PathBuf) {
        let scratch = ScratchDir::new(tag).expect("scratch");
        let inputs = scratch.path.join("inputs");
        let reader = resolve_overlay_reader_path();
        stage_clean_inputs(&repo_root(), &inputs, Some(&reader)).expect("stage clean inputs");
        (scratch, inputs)
    }

    fn cache_field(line: &str, key: &str) -> String {
        line.split('|')
            .find_map(|p| p.strip_prefix(&format!("{key}=")))
            .unwrap_or("")
            .to_string()
    }

    #[test]
    fn v01_parser028_auto_overlay_reader_three_way_and_unsupported_subset() {
        let t0 = Instant::now();
        let reader_path = resolve_overlay_reader_path();
        let reader_src = read_regular_utf8(&reader_path, "overlay_reader.at").unwrap();
        assert_eq!(
            sha256_hex(reader_src.as_bytes()),
            OVERLAY_READER_SHA256,
            "overlay_reader.at SHA-256 drifted from Parser-028 commit 939d0eb2"
        );
        // Cold compile on AV verifies zero std.* and analysis_bytes <= 16 MiB.
        let (loaded, analysis_bytes) = compile_overlay_reader_cold(&reader_src).unwrap();
        assert!(
            analysis_bytes <= AACE_MAX_VERIFY_ANALYSIS_BYTES,
            "analysis_bytes={analysis_bytes}"
        );

        let base_src =
            read_regular_utf8(&repo_root().join("grammars/auto-source.at"), "base").unwrap();
        assert_eq!(sha256_hex(base_src.as_bytes()), GRAMMAR_SOURCE_SHA256);

        // 1. Supported real overlays: `auto-age.at` and `auto-ui-component.at`.
        let cases = [
            (
                "grammars/overlays/auto-age.at",
                "age-h0",
                "auto-age",
                "age-overlay-marker",
                "age_overlay",
                "age overlay marker",
                "age-overlay-meta",
                "15b9c30ebc84dbdd495912b9388cac6d4376d358ed83360e5886b1ccb9f604c8",
            ),
            (
                "grammars/overlays/auto-ui-component.at",
                "age-component",
                "auto-ui-component",
                "ui-overlay-marker",
                "ui_overlay",
                "ui component overlay marker",
                "ui-component-overlay-meta",
                "e7c37b715a4950595266612d94f0ba0f442004a1f8c7a388587fd7ef58cc38c7",
            ),
        ];
        for (rel, profile, name, ctx_id, spelling, role, rule, want_gid) in cases {
            let ov_src = read_regular_utf8(&repo_root().join(rel), rel).unwrap();
            let outcome = run_overlay_reader_on_av(&loaded, &ov_src).unwrap();
            let OverlayReaderOutcome::Ok(facts) = outcome else {
                panic!("expected OK for `{rel}`, got {outcome:?}");
            };
            assert_eq!(fact_value(&facts, "grammar.name"), name);
            assert_eq!(fact_value(&facts, "grammar.revision"), "1");
            assert_eq!(fact_value(&facts, "grammar.extends"), "auto-source");
            assert_eq!(fact_value(&facts, "contextual.id"), ctx_id);
            assert_eq!(fact_value(&facts, "contextual.spelling"), spelling);
            assert_eq!(fact_value(&facts, "contextual.token"), "ident");
            assert_eq!(fact_value(&facts, "contextual.role"), role);
            assert_eq!(fact_value(&facts, "rule.name"), rule);
            assert_eq!(fact_value(&facts, "rule.step.of"), ctx_id);
            assert_eq!(fact_value(&facts, "rule.step.resolved"), ctx_id);
            assert_eq!(fact_value(&facts, "rule.step.field"), "marker");

            // Independent Rust oracle comparison.
            let rust_hdr = inspect_overlay_header(&ov_src).unwrap();
            assert_eq!(rust_hdr.name, name);
            assert_eq!(rust_hdr.revision, 1);
            assert_eq!(rust_hdr.extends, "auto-source");
            let prog = compile_profile_overlay(&base_src, Some(profile), &[&ov_src]).unwrap();
            assert_eq!(prog.grammar_id().as_str(), want_gid);
        }

        // 2. Real overlays outside Parser-028 first-edition subset -> named ERR_UNSUPPORTED.
        let file_mode_src = read_regular_utf8(
            &repo_root().join("grammars/overlays/auto-file-mode.at"),
            "auto-file-mode.at",
        )
        .unwrap();
        let fm_out = run_overlay_reader_on_av(&loaded, &file_mode_src).unwrap();
        match fm_out {
            OverlayReaderOutcome::Err(e) => {
                assert_eq!(e.category, "ERR_UNSUPPORTED");
                assert_eq!(e.detail, "multi-contextual-name");
            }
            other => panic!("expected ERR_UNSUPPORTED for auto-file-mode.at, got {other:?}"),
        }
        let cfg_src = read_regular_utf8(
            &repo_root().join("grammars/overlays/auto-config.at"),
            "auto-config.at",
        )
        .unwrap();
        let cfg_out = run_overlay_reader_on_av(&loaded, &cfg_src).unwrap();
        match cfg_out {
            OverlayReaderOutcome::Err(e) => {
                assert!(
                    e.category == "ERR_UNSUPPORTED" || e.category == "ERR_MISSING_SECTION",
                    "unexpected auto-config reader error: {e:?}"
                );
            }
            other => panic!("expected explicit rejection for auto-config.at, got {other:?}"),
        }

        // 3. Intentional conflict overlays -> rejected by BOTH pure Auto reader AND Rust compiler.
        let dangling_src = read_regular_utf8(
            &fixtures_dir().join("samples/conflict-dangling-overlay.at"),
            "conflict-dangling",
        )
        .unwrap();
        match run_overlay_reader_on_av(&loaded, &dangling_src).unwrap() {
            OverlayReaderOutcome::Err(e) => {
                assert_eq!(e.category, "ERR_DANGLING_REF");
                assert_eq!(&dangling_src[e.start..e.end], "missing-marker");
            }
            other => panic!("expected ERR_DANGLING_REF, got {other:?}"),
        }
        assert!(
            compile_profile_overlay(&base_src, Some("age-h0"), &[&dangling_src]).is_err(),
            "Rust compiler must also reject dangling contextual ref"
        );

        let wrong_base_src = read_regular_utf8(
            &fixtures_dir().join("samples/conflict-wrong-base-overlay.at"),
            "conflict-wrong-base",
        )
        .unwrap();
        match run_overlay_reader_on_av(&loaded, &wrong_base_src).unwrap() {
            OverlayReaderOutcome::Err(e) => {
                assert_eq!(e.category, "ERR_WRONG_BASE");
                assert_eq!(&wrong_base_src[e.start..e.end], "other-base");
            }
            other => panic!("expected ERR_WRONG_BASE, got {other:?}"),
        }
        assert!(
            compile_profile_overlay(&base_src, Some("age-h0"), &[&wrong_base_src]).is_err(),
            "Rust compiler must also reject wrong extends base"
        );

        // 4. Clean recovery after errors: re-reading `auto-age.at` stays exact.
        let age_src = read_regular_utf8(
            &repo_root().join("grammars/overlays/auto-age.at"),
            "auto-age",
        )
        .unwrap();
        let rec = run_overlay_reader_on_av(&loaded, &age_src).unwrap();
        assert!(matches!(rec, OverlayReaderOutcome::Ok(ref f) if f.len() == 11));

        println!(
            "V-01 overlay_reader PASS in {:.3}s (analysis_bytes={analysis_bytes})",
            t0.elapsed().as_secs_f64()
        );
    }

    #[test]
    fn v01_clean_dir_declarative_rebuild_two_trusted_input_sets() {
        let t0 = Instant::now();
        let (scratch, inputs) = stage_test_inputs("v01-rebuild");
        let gen_bin = std::env::var_os("M5_AUTO_PARSER_BIN").map(PathBuf::from);

        let manifests = [
            ("group1-base-auto-plain.json", 1i32, 29814usize),
            ("group1-ext-auto.json", 2i32, 30295usize),
            ("group2-age-h0.json", 2i32, 8623usize),
            ("group2-age-component.json", 2i32, 27583usize),
        ];
        let mut apg1_bytes = Vec::new();
        let mut apg2_bytes = Vec::new();
        let mut first_closure = Vec::new();

        for (mname, want_rc, want_bytes) in manifests {
            let out = scratch.path.join(format!("out-{mname}"));
            let rep = rebuild_from_manifest(
                &inputs,
                &inputs.join("manifests").join(mname),
                &out,
                gen_bin.as_deref(),
                None,
            )
            .unwrap_or_else(|e| panic!("rebuild {mname} failed: {e}"));
            assert_eq!(rep.apg_av_rc, want_rc);
            assert_eq!(rep.apg_bytes_len, want_bytes);
            assert!(rep.receipt_json.contains("m5-dialect-rebuild-receipt/1"));
            assert!(out.join("rebuild-receipt.json").is_file());
            if mname == "group1-base-auto-plain.json" {
                apg1_bytes = read_regular_file(&rep.apg_path, "apg1").unwrap();
                let (_, cl) = reopen_assembled_profile("auto-plain", &rep.closure_dir).unwrap();
                first_closure = cl;
            }
            if mname == "group1-ext-auto.json" {
                apg2_bytes = read_regular_file(&rep.apg_path, "apg2").unwrap();
            }
        }

        // Refusing non-empty output directory before any overwrite.
        let occupied = scratch.path.join("out-group1-base-auto-plain.json");
        let err = rebuild_from_manifest(
            &inputs,
            &inputs.join("manifests/group1-base-auto-plain.json"),
            &occupied,
            None,
            None,
        )
        .unwrap_err();
        assert!(err.contains("ERR_NONEMPTY_OUT"), "{err}");

        // Generated `rt_validate_apg_header` negative controls on AV:
        assert_eq!(
            run_av_apg_header_check(&first_closure, &apg1_bytes).unwrap(),
            1
        );
        assert_eq!(
            run_av_apg_header_check(&first_closure, &apg2_bytes).unwrap(),
            2
        );
        assert_eq!(
            run_av_apg_header_check(&first_closure, &[65u8]).unwrap(),
            -1
        );
        let mut bad_magic = apg1_bytes[..48].to_vec();
        bad_magic[0] = b'X';
        assert_eq!(
            run_av_apg_header_check(&first_closure, &bad_magic).unwrap(),
            -2
        );
        let mut bad_ver = apg1_bytes[..48].to_vec();
        bad_ver[4] = 9;
        assert_eq!(
            run_av_apg_header_check(&first_closure, &bad_ver).unwrap(),
            -3
        );
        let mut bad_flags = apg1_bytes[..48].to_vec();
        bad_flags[6] = 0xff;
        assert_eq!(
            run_av_apg_header_check(&first_closure, &bad_flags).unwrap(),
            -4
        );

        println!(
            "V-01 clean declarative rebuild (2 input sets / 4 manifests) PASS in {:.3}s",
            t0.elapsed().as_secs_f64()
        );
    }

    #[test]
    fn v02_apg1_to_apg2_auto_file_mode_observable_diff_and_rust_parity() {
        let t0 = Instant::now();
        let (scratch, inputs) = stage_test_inputs("v02-auto");
        let out1 = scratch.path.join("rebuilt-apg1");
        let out2 = scratch.path.join("rebuilt-apg2");
        let m1 = inputs.join("manifests/group1-base-auto-plain.json");
        let m2 = inputs.join("manifests/group1-ext-auto.json");
        rebuild_from_manifest(&inputs, &m1, &out1, None, None).unwrap();
        rebuild_from_manifest(&inputs, &m2, &out2, None, None).unwrap();

        let install_root = scratch.path.join("installed");
        install_rebuilt_generation(&out1, &install_root, "apg1").unwrap();
        install_rebuilt_generation(&out2, &install_root, "apg2").unwrap();

        let legal = inputs.join("samples/legal.at");
        let script = inputs.join("samples/script.at");
        let bad = inputs.join("samples/bad.at");

        // Active = APG1 (`auto-plain`, 263 rules, no overlay).
        switch_active_plugin(&install_root, "apg1", &m1).unwrap();
        let (_, apg1_legal, _) = parse_active_plugin(&install_root, &m1, &legal, None).unwrap();
        let (_, apg1_script, _) = parse_active_plugin(&install_root, &m1, &script, None).unwrap();
        let (_, apg1_bad, _) = parse_active_plugin(&install_root, &m1, &bad, None).unwrap();
        assert!(apg1_legal.contains("APG_HDR|rc=1"), "{apg1_legal}");
        assert!(apg1_legal.contains("QUERY|n_rules=263"), "{apg1_legal}");
        assert!(!apg1_script.contains("file-mode-item"), "{apg1_script}");
        assert!(apg1_bad.contains("STRICT|rc=-"), "{apg1_bad}");
        assert!(apg1_bad.contains("0..25 "), "{apg1_bad}");

        // Upgrade active -> APG2 (`auto` + `auto-file-mode`, 266 rules).
        switch_active_plugin(&install_root, "apg2", &m2).unwrap();
        let (_, apg2_legal, _) = parse_active_plugin(&install_root, &m2, &legal, None).unwrap();
        let (_, apg2_script, _) = parse_active_plugin(&install_root, &m2, &script, None).unwrap();
        let (_, apg2_bad, _) = parse_active_plugin(&install_root, &m2, &bad, None).unwrap();
        assert!(apg2_legal.contains("APG_HDR|rc=2"), "{apg2_legal}");
        assert!(apg2_legal.contains("QUERY|n_rules=266"), "{apg2_legal}");
        assert!(apg2_script.contains("file-mode-item"), "{apg2_script}");
        assert!(apg2_script.contains("0..9"), "{apg2_script}");
        assert!(apg2_script.contains("STRICT|rc=") && !apg2_script.contains("STRICT|rc=-"));
        assert!(apg2_bad.contains("STRICT|rc=-"), "{apg2_bad}");
        assert!(apg2_bad.contains("0..25 "), "{apg2_bad}");
        assert_ne!(apg1_script, apg2_script);

        println!(
            "V-02 APG1->APG2 auto-file-mode diff + Rust parity PASS in {:.3}s",
            t0.elapsed().as_secs_f64()
        );
    }

    #[test]
    fn v02_real_overlay_age_h0_vs_age_component_diff_and_rust_parity() {
        let t0 = Instant::now();
        let (scratch, inputs) = stage_test_inputs("v02-age");
        let out_h0 = scratch.path.join("rebuilt-h0");
        let out_comp = scratch.path.join("rebuilt-comp");
        let m_h0 = inputs.join("manifests/group2-age-h0.json");
        let m_comp = inputs.join("manifests/group2-age-component.json");
        rebuild_from_manifest(&inputs, &m_h0, &out_h0, None, None).unwrap();
        rebuild_from_manifest(&inputs, &m_comp, &out_comp, None, None).unwrap();

        let install_root = scratch.path.join("installed");
        install_rebuilt_generation(&out_h0, &install_root, "age-h0").unwrap();
        install_rebuilt_generation(&out_comp, &install_root, "age-comp").unwrap();

        let smp_h0 = inputs.join("samples/age-h0.at");
        let smp_comp = inputs.join("samples/age-component.at");

        // Active = `age-h0` (+ `auto-age`): accepts `age-h0.at`, strictly rejects `age-component.at`.
        switch_active_plugin(&install_root, "age-h0", &m_h0).unwrap();
        let (_, h0_on_h0, _) = parse_active_plugin(&install_root, &m_h0, &smp_h0, None).unwrap();
        let (_, h0_on_comp, _) =
            parse_active_plugin_with_mode(&install_root, &m_h0, &smp_comp, None, true).unwrap();
        assert!(h0_on_h0.contains("QUERY|n_rules=62"), "{h0_on_h0}");
        assert!(h0_on_h0.contains("STRICT|rc=") && !h0_on_h0.contains("STRICT|rc=-"));
        assert!(
            h0_on_comp.contains("STRICT|rc=-7"),
            "age-h0 must strictly reject age-component sample:\n{h0_on_comp}"
        );
        assert!(
            h0_on_comp.contains("19..22 "),
            "age-h0 rejection must pinpoint byte range 19..22:\n{h0_on_comp}"
        );

        // Upgrade -> `age-component` (+ `auto-ui-component`): accepts BOTH cleanly!
        switch_active_plugin(&install_root, "age-comp", &m_comp).unwrap();
        let (_, comp_on_h0, _) =
            parse_active_plugin(&install_root, &m_comp, &smp_h0, None).unwrap();
        let (_, comp_on_comp, _) =
            parse_active_plugin(&install_root, &m_comp, &smp_comp, None).unwrap();
        assert!(comp_on_h0.contains("QUERY|n_rules=235"), "{comp_on_h0}");
        assert!(
            comp_on_comp.contains("STRICT|rc=") && !comp_on_comp.contains("STRICT|rc=-"),
            "age-component must accept age-component sample cleanly:\n{comp_on_comp}"
        );
        assert_ne!(h0_on_comp, comp_on_comp);

        println!(
            "V-02 real overlay age-h0 vs age-component diff + Rust parity PASS in {:.3}s",
            t0.elapsed().as_secs_f64()
        );
    }

    #[test]
    fn v03_cache_generation_uses_native_path_components() {
        assert_eq!(cache_generation_name("cache/gen0/store"), "gen0");
        assert_eq!(cache_generation_name("cache/gen0/not-store"), "none");
        #[cfg(windows)]
        assert_eq!(cache_generation_name(r"C:\cache\gen2\store"), "gen2");
    }

    #[test]
    fn v03_bad_plugin_rejections_preserve_active_generation() {
        let t0 = Instant::now();
        let (scratch, inputs) = stage_test_inputs("v03-bad");
        let out1 = scratch.path.join("rebuilt-apg1");
        let out2 = scratch.path.join("rebuilt-apg2");
        let m1 = inputs.join("manifests/group1-base-auto-plain.json");
        let m2 = inputs.join("manifests/group1-ext-auto.json");
        rebuild_from_manifest(&inputs, &m1, &out1, None, None).unwrap();
        rebuild_from_manifest(&inputs, &m2, &out2, None, None).unwrap();

        let install_root = scratch.path.join("installed");
        install_rebuilt_generation(&out1, &install_root, "v1").unwrap();
        switch_active_plugin(&install_root, "v1", &m1).unwrap();
        let legal = inputs.join("samples/legal.at");
        let (_, baseline_out, _) = parse_active_plugin(&install_root, &m1, &legal, None).unwrap();

        // (a) Bad APG container version (v99 with recomputed checksum).
        let bad_ver_dir = install_rebuilt_generation(&out2, &install_root, "bad-ver").unwrap();
        let mut apg_v99 = read_regular_file(&bad_ver_dir.join("plugin.apg"), "apg").unwrap();
        let payload_len = apg_v99.len() - APG_CHECKSUM_LEN;
        apg_v99[4] = 99;
        apg_v99[5] = 0;
        let new_hash = blake3::hash(&apg_v99[..payload_len]);
        apg_v99[payload_len..].copy_from_slice(new_hash.as_bytes());
        write_atomic_file(&bad_ver_dir.join("plugin.apg"), &apg_v99).unwrap();
        let err = switch_active_plugin(&install_root, "bad-ver", &m2).unwrap_err();
        assert!(err.contains("ERR_BAD_CONTAINER_VERSION"), "{err}");

        // (b) 1-byte APG payload corruption -> ERR_BAD_APG_CHECKSUM.
        let bad_chk_dir = install_rebuilt_generation(&out2, &install_root, "bad-chk").unwrap();
        let mut apg_corrupt = read_regular_file(&bad_chk_dir.join("plugin.apg"), "apg").unwrap();
        apg_corrupt[20] ^= 0x55;
        write_atomic_file(&bad_chk_dir.join("plugin.apg"), &apg_corrupt).unwrap();
        let err = switch_active_plugin(&install_root, "bad-chk", &m2).unwrap_err();
        assert!(err.contains("ERR_BAD_APG_CHECKSUM"), "{err}");

        // (c) Mismatched domain mapping hash in trusted+pkg manifest -> ERR_MAPPING_MISMATCH.
        let bad_map_dir = install_rebuilt_generation(&out2, &install_root, "bad-map").unwrap();
        let bad_map_trusted = scratch.path.join("trusted-bad-map.json");
        let mut m2_json: JsonValue =
            serde_json::from_str(&read_regular_utf8(&m2, "m2").unwrap()).unwrap();
        m2_json["domain_mapping"]["hash"] =
            json!("0000000000000000000000000000000000000000000000000000000000000000");
        let bad_map_str = serde_json::to_string_pretty(&m2_json).unwrap() + "\n";
        write_atomic_file(&bad_map_trusted, bad_map_str.as_bytes()).unwrap();
        write_atomic_file(&bad_map_dir.join("manifest.json"), bad_map_str.as_bytes()).unwrap();
        let err = switch_active_plugin(&install_root, "bad-map", &bad_map_trusted).unwrap_err();
        assert!(err.contains("ERR_MAPPING_MISMATCH"), "{err}");

        // (d) Mismatched target triple -> ERR_TARGET_MISMATCH.
        let bad_tgt_dir = install_rebuilt_generation(&out2, &install_root, "bad-tgt").unwrap();
        let bad_tgt_trusted = scratch.path.join("trusted-bad-tgt.json");
        let mut m2_tgt: JsonValue =
            serde_json::from_str(&read_regular_utf8(&m2, "m2").unwrap()).unwrap();
        m2_tgt["target"]["triple"] = json!("x86_64-unknown-linux-gnu");
        let bad_tgt_str = serde_json::to_string_pretty(&m2_tgt).unwrap() + "\n";
        write_atomic_file(&bad_tgt_trusted, bad_tgt_str.as_bytes()).unwrap();
        write_atomic_file(&bad_tgt_dir.join("manifest.json"), bad_tgt_str.as_bytes()).unwrap();
        let err = switch_active_plugin(&install_root, "bad-tgt", &bad_tgt_trusted).unwrap_err();
        assert!(err.contains("ERR_TARGET_MISMATCH"), "{err}");

        // (e) Mismatched overlay (APG1 container placed inside APG2 candidate) -> ERR_BAD_CONTAINER_VERSION / ERR_OVERLAY_MISMATCH.
        let bad_ov_dir = install_rebuilt_generation(&out2, &install_root, "bad-ov").unwrap();
        let mut m2_ov: JsonValue =
            serde_json::from_str(&read_regular_utf8(&m2, "m2").unwrap()).unwrap();
        m2_ov["overlays"][0]["name"] = json!("wrong-overlay-name");
        let bad_ov_str = serde_json::to_string_pretty(&m2_ov).unwrap() + "\n";
        let bad_ov_trusted = scratch.path.join("trusted-bad-ov.json");
        write_atomic_file(&bad_ov_trusted, bad_ov_str.as_bytes()).unwrap();
        write_atomic_file(&bad_ov_dir.join("manifest.json"), bad_ov_str.as_bytes()).unwrap();
        let err = switch_active_plugin(&install_root, "bad-ov", &bad_ov_trusted).unwrap_err();
        assert!(err.contains("ERR_OVERLAY_MISMATCH"), "{err}");

        // (f) Tampered closure module -> ERR_CLOSURE_DRIFT.
        let bad_cl_dir = install_rebuilt_generation(&out2, &install_root, "bad-cl").unwrap();
        let ast_file = bad_cl_dir.join("closure/aace_gen_ast.at");
        let mut ast_bytes = read_regular_file(&ast_file, "ast").unwrap();
        ast_bytes.extend_from_slice(b"\n// tamper\n");
        write_atomic_file(&ast_file, &ast_bytes).unwrap();
        let err = switch_active_plugin(&install_root, "bad-cl", &m2).unwrap_err();
        assert!(err.contains("ERR_CLOSURE_DRIFT"), "{err}");

        // Active generation MUST still be `v1` and parse identically!
        assert_eq!(read_active_version(&install_root).unwrap(), "v1");
        let (_, after_out, _) = parse_active_plugin(&install_root, &m1, &legal, None).unwrap();
        assert_eq!(after_out, baseline_out);

        println!(
            "V-03 bad plugin rejections (6 axes) + active preservation PASS in {:.3}s",
            t0.elapsed().as_secs_f64()
        );
    }

    #[test]
    fn v03_apg1_to_apg2_cache_isolation_and_rollback() {
        let t0 = Instant::now();
        let (scratch, inputs) = stage_test_inputs("v03-rb");
        let out1 = scratch.path.join("rebuilt-apg1-scalar");
        let out2 = scratch.path.join("rebuilt-apg2-auto");
        let m1 = inputs.join("manifests/group1-base-scalar.json");
        let m2 = inputs.join("manifests/group1-ext-auto.json");
        rebuild_from_manifest(&inputs, &m1, &out1, None, None).unwrap();
        rebuild_from_manifest(&inputs, &m2, &out2, None, None).unwrap();

        let install_root = scratch.path.join("installed");
        install_rebuilt_generation(&out1, &install_root, "v1").unwrap();
        install_rebuilt_generation(&out2, &install_root, "v2").unwrap();
        let cache_dir = scratch.path.join("cache");
        let legal = inputs.join("samples/legal.at");

        // 1. Install v1 (APG1 `scalar`) -> cold build (gen0) -> cache hit (producer_calls=0).
        switch_active_plugin(&install_root, "v1", &m1).unwrap();
        let (_, _, c1_cold) =
            parse_active_plugin(&install_root, &m1, &legal, Some(&cache_dir)).unwrap();
        let c1_cold = c1_cold.unwrap();
        assert_eq!(c1_cold.use_kind, CacheUse::Cold);
        assert_eq!(cache_field(&c1_cold.line, "gen"), "gen0");
        assert_eq!(cache_field(&c1_cold.line, "producer_calls"), "1");

        let (_, _, c1_hit) =
            parse_active_plugin(&install_root, &m1, &legal, Some(&cache_dir)).unwrap();
        let c1_hit = c1_hit.unwrap();
        assert_eq!(c1_hit.use_kind, CacheUse::Hit);
        assert_eq!(cache_field(&c1_hit.line, "producer_calls"), "0");
        assert_eq!(cache_field(&c1_hit.line, "admit_code"), "0");
        assert_eq!(c1_hit.nodes, c1_cold.nodes);

        // 2. Upgrade active -> v2 (APG2 `auto` + `auto-file-mode`): v1's cache entry MUST be
        //    refused (admit_code=8) and rebuilt into isolated `gen1` (v1 preserved on disk).
        switch_active_plugin(&install_root, "v2", &m2).unwrap();
        let (_, _, c2_cold) =
            parse_active_plugin(&install_root, &m2, &legal, Some(&cache_dir)).unwrap();
        let c2_cold = c2_cold.unwrap();
        assert_eq!(c2_cold.use_kind, CacheUse::Cold);
        assert_eq!(cache_field(&c2_cold.line, "hit"), "0");
        assert_eq!(cache_field(&c2_cold.line, "admit_code"), "8");
        assert_eq!(cache_field(&c2_cold.line, "gen"), "gen1");
        assert_ne!(
            cache_field(&c2_cold.line, "frontend_key"),
            cache_field(&c1_cold.line, "frontend_key")
        );
        assert_ne!(c2_cold.nodes, c1_cold.nodes);

        // 3. Explicit rollback v2 -> v1: v2's cache entry MUST be refused (admit_code=8),
        //    rebuilt in `gen2` restoring v1's exact original keys & node rows.
        rollback_active_plugin(&install_root, "v1", &m1).unwrap();
        assert_eq!(read_active_version(&install_root).unwrap(), "v1");
        let (_, _, c1_rb) =
            parse_active_plugin(&install_root, &m1, &legal, Some(&cache_dir)).unwrap();
        let c1_rb = c1_rb.unwrap();
        assert_eq!(c1_rb.use_kind, CacheUse::Cold);
        assert_eq!(cache_field(&c1_rb.line, "hit"), "0");
        assert_eq!(cache_field(&c1_rb.line, "admit_code"), "8");
        assert_eq!(cache_field(&c1_rb.line, "gen"), "gen2");
        assert_eq!(
            cache_field(&c1_rb.line, "record_key"),
            cache_field(&c1_cold.line, "record_key")
        );
        assert_eq!(
            cache_field(&c1_rb.line, "frontend_key"),
            cache_field(&c1_cold.line, "frontend_key")
        );
        assert_eq!(c1_rb.nodes, c1_cold.nodes);

        println!(
            "V-03 APG1->APG2 cache isolation + rollback PASS in {:.3}s",
            t0.elapsed().as_secs_f64()
        );
    }

    #[test]
    fn v03_cross_process_reopen_hits_cache_and_rejects_wrong_generation() {
        let t0 = Instant::now();
        let (scratch, inputs) = stage_test_inputs("v03-xproc");
        let out_h0 = scratch.path.join("rebuilt-h0");
        let m_h0 = inputs.join("manifests/group2-age-h0.json");
        rebuild_from_manifest(&inputs, &m_h0, &out_h0, None, None).unwrap();

        let install_root = scratch.path.join("installed");
        install_rebuilt_generation(&out_h0, &install_root, "h0").unwrap();
        switch_active_plugin(&install_root, "h0", &m_h0).unwrap();
        let cache_dir = scratch.path.join("cache");
        let smp_h0 = inputs.join("samples/age-h0.at");

        // Populate cache cold in-process (`gen0`).
        let (_, _, cold) =
            parse_active_plugin(&install_root, &m_h0, &smp_h0, Some(&cache_dir)).unwrap();
        let cold = cold.unwrap();
        assert_eq!(cold.use_kind, CacheUse::Cold);
        assert_eq!(cache_field(&cold.line, "gen"), "gen0");

        // Fresh child process reopens purely from disk and MUST hit `gen0` (`producer_calls=0`).
        let cli_bin = resolve_prepared_binary(
            "M5_DIALECT_REBUILD_BIN",
            &["m5-dialect-rebuild", "m5_dialect_rebuild"],
        );
        let pout = Command::new(&cli_bin)
            .args([
                "parse",
                "--install-root",
                &install_root.display().to_string(),
                "--trusted",
                &m_h0.display().to_string(),
                "--source",
                &smp_h0.display().to_string(),
                "--cache",
                &cache_dir.display().to_string(),
            ])
            .output()
            .expect("spawn prepared m5-dialect-rebuild");
        assert!(
            pout.status.success(),
            "cross-process reopen failed:\nstdout={}\nstderr={}",
            String::from_utf8_lossy(&pout.stdout),
            String::from_utf8_lossy(&pout.stderr)
        );
        let stdout = String::from_utf8_lossy(&pout.stdout);
        assert!(
            stdout.contains("CACHE|status=ok|hit=1|admit_code=0|")
                && stdout.contains("|producer_calls=0|")
                && stdout.contains("|gen=gen0|"),
            "cross-process reopen did not hit gen0:\n{stdout}"
        );
        assert!(stdout.contains("M5DR|parse|status=ok|config=age-h0"));

        // Passing mismatched trusted manifest to child process MUST be rejected before parse!
        let m_other = inputs.join("manifests/group2-age-component.json");
        let bad_out = Command::new(&cli_bin)
            .args([
                "parse",
                "--install-root",
                &install_root.display().to_string(),
                "--trusted",
                &m_other.display().to_string(),
                "--source",
                &smp_h0.display().to_string(),
            ])
            .output()
            .expect("spawn mismatched manifest check");
        assert!(
            !bad_out.status.success(),
            "child process must reject mismatched trusted manifest"
        );
        assert!(
            String::from_utf8_lossy(&bad_out.stderr).contains("ERR_MANIFEST_MISMATCH"),
            "stderr={}",
            String::from_utf8_lossy(&bad_out.stderr)
        );

        println!(
            "V-03 cross-process reopen cache hit + wrong-manifest refusal PASS in {:.3}s",
            t0.elapsed().as_secs_f64()
        );
    }

    #[test]
    fn v04_second_clean_dir_offline_rebuild_determinism_and_1459_sdk() {
        let t0 = Instant::now();
        let scratch = ScratchDir::new("v04-clean2").expect("scratch");
        let cli_bin = resolve_prepared_binary(
            "M5_DIALECT_REBUILD_BIN",
            &["m5-dialect-rebuild", "m5_dialect_rebuild"],
        );
        let sdk_bin =
            resolve_prepared_binary("M5_SDK_TOOL_BIN", &["m5-frontend-sdk", "m5_frontend_sdk"]);
        let reader_path = resolve_overlay_reader_path();

        // Two completely separate clean directories with isolated staged inputs.
        let clean1 = scratch.path.join("clean-dir-1");
        let clean2 = scratch.path.join("clean-dir-2");
        let in1 = clean1.join("inputs");
        let in2 = clean2.join("inputs");
        stage_clean_inputs(&repo_root(), &in1, Some(&reader_path)).unwrap();
        stage_clean_inputs(&repo_root(), &in2, Some(&reader_path)).unwrap();

        let out1 = clean1.join("rebuilt-age-h0");
        let out2 = clean2.join("rebuilt-age-h0");
        let m1 = in1.join("manifests/group2-age-h0.json");
        let m2 = in2.join("manifests/group2-age-h0.json");

        // Run offline rebuild in BOTH clean directories via fresh child processes
        // with scrubbed environment (`env_clear` + minimal PATH/TMPDIR) so no workspace
        // or old tools are visible.
        let path_env = std::env::var_os("PATH").unwrap_or_default();
        for (cwd, inputs, manifest, out, include_sdk) in [
            (&clean1, &in1, &m1, &out1, false),
            (&clean2, &in2, &m2, &out2, true),
        ] {
            let mut cmd = Command::new(&cli_bin);
            cmd.current_dir(cwd)
                .env_clear()
                .env("PATH", &path_env)
                .env("TMPDIR", cwd)
                .env("TMP", cwd)
                .env("TEMP", cwd)
                .args([
                    "rebuild",
                    "--inputs",
                    &inputs.display().to_string(),
                    "--manifest",
                    &manifest.display().to_string(),
                    "--out",
                    &out.display().to_string(),
                ]);
            if let Some(ap_bin) = std::env::var_os("M5_AUTO_PARSER_BIN") {
                cmd.arg("--generator-bin").arg(ap_bin);
            }
            if include_sdk {
                cmd.arg("--sdk-tool").arg(&sdk_bin);
            }
            let res = cmd.output().expect("spawn clean rebuild");
            assert!(
                res.status.success(),
                "clean rebuild in {} failed:\nstdout={}\nstderr={}",
                cwd.display(),
                String::from_utf8_lossy(&res.stdout),
                String::from_utf8_lossy(&res.stderr)
            );
        }

        // Compare normalized receipts (ignoring optional sdk_trusted_manifest_sha256 field),
        // APG2 binary container bytes, and all 10 closure files byte-for-byte!
        let r1: JsonValue = serde_json::from_str(
            &read_regular_utf8(&out1.join("rebuild-receipt.json"), "r1").unwrap(),
        )
        .unwrap();
        let mut r2: JsonValue = serde_json::from_str(
            &read_regular_utf8(&out2.join("rebuild-receipt.json"), "r2").unwrap(),
        )
        .unwrap();
        assert!(
            r2["sdk_trusted_manifest_sha256"].is_string(),
            "clean-dir-2 must have packaged & verified 1459 .m5sdk"
        );
        r2["sdk_trusted_manifest_sha256"] = JsonValue::Null;
        assert_eq!(
            r1, r2,
            "normalized receipts differ between clean-dir-1 and clean-dir-2"
        );
        assert_eq!(
            read_regular_file(&out1.join("plugin.apg"), "apg1").unwrap(),
            read_regular_file(&out2.join("plugin.apg"), "apg2").unwrap(),
            "APG2 binary container bytes differ between clean-dir-1 and clean-dir-2"
        );
        for name in AACE_FRONTEND_FILES {
            assert_eq!(
                read_regular_file(&out1.join("closure").join(name), name).unwrap(),
                read_regular_file(&out2.join("closure").join(name), name).unwrap(),
                "closure module `{name}` differs between clean-dir-1 and clean-dir-2"
            );
        }

        // Verify 1459 SDK negative rejection on clean-dir-2's packaged SDK:
        // tampering 1 module in closure MUST cause installed `ace-aac-frontend-sdk verify` to fail.
        let sdk_pkg = out2.join("sdk-package");
        let sdk_trusted = out2.join("trusted.m5sdk");
        let bad_sdk = clean2.join("sdk-tampered");
        copy_dir_recursive(&sdk_pkg, &bad_sdk).unwrap();
        let ast = bad_sdk.join("closure/aace_gen_ast.at");
        let mut bytes = read_regular_file(&ast, "ast").unwrap();
        bytes.extend_from_slice(b"\n// tamper\n");
        write_atomic_file(&ast, &bytes).unwrap();
        let bad_v = Command::new(sdk_pkg.join(TOOL_REL))
            .args([
                "verify",
                "--sdk",
                &bad_sdk.display().to_string(),
                "--trusted",
                &sdk_trusted.display().to_string(),
            ])
            .output()
            .expect("spawn tampered sdk verify");
        assert!(
            !bad_v.status.success(),
            "1459 SDK verify must reject tampered rebuilt closure"
        );

        // And the original untouched SDK in clean-dir-2 still verifies cleanly!
        let ok_v = Command::new(sdk_pkg.join(TOOL_REL))
            .args([
                "verify",
                "--sdk",
                &sdk_pkg.display().to_string(),
                "--trusted",
                &sdk_trusted.display().to_string(),
            ])
            .output()
            .expect("spawn untouched sdk verify");
        assert!(
            ok_v.status.success(),
            "untouched 1459 SDK verify failed: {}",
            String::from_utf8_lossy(&ok_v.stderr)
        );
        assert_eq!(
            AUTO_PARSER_COMMIT,
            "ff72b3c7535c8af1a329e06fcd7d10a488792e84"
        );
        assert!(locked_profile("age-h0").is_some());

        println!(
            "V-04 second clean dir offline rebuild + 1459 SDK verify/reject PASS in {:.3}s",
            t0.elapsed().as_secs_f64()
        );
    }
}
