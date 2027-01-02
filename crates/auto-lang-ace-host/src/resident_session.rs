//! PLAN-1586: Resident editing session state machine (aligned with
//! `aac/driver/check_session.at` & `project_session.at`), unified four-level
//! cache lease protection, watermark GC, and incremental L4 object staging.
//!
//! Zero RACE dependencies — pure AACE host orchestration.

use serde::{Deserialize, Serialize};
use std::collections::{BTreeSet, HashMap};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

// Refusal codes aligned with `aac/driver/check_session.at`.
pub const RC_OK: i32 = 0;
pub const RC_REFUSED_CANCELLED: i32 = 5;
pub const RC_REFUSED_UNKNOWN_SESSION: i32 = 10;
pub const RC_REFUSED_CLOSED: i32 = 11;
pub const RC_REFUSED_WRONG_IMPL: i32 = 12;
pub const RC_REFUSED_STALE_REQUEST: i32 = 13;
pub const RC_REFUSED_NO_PENDING: i32 = 14;
pub const RC_REFUSED_TOOL_FAILED: i32 = 15;
pub const RC_REFUSED_UNKNOWN_HOLD: i32 = 20;
pub const RC_REFUSED_CROSS_SESSION: i32 = 21;
pub const RC_REFUSED_DUPLICATE_RELEASE: i32 = 22;
pub const RC_REFUSED_NO_RESULT: i32 = 24;

pub const DEFAULT_GC_HIGH_WATER_BYTES: u64 = 512 * 1024 * 1024; // 512 MiB
pub const DEFAULT_GC_LOW_WATER_BYTES: u64 = 384 * 1024 * 1024; // 384 MiB

/// Set of cache entry keys across L1/L2/L3 protected by a live session
/// publication, explicit hold credential, or active in-flight build.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct StoreLeaseSet {
    #[serde(default)]
    pub l1_keys: BTreeSet<String>,
    #[serde(default)]
    pub l2_iface_keys: BTreeSet<String>,
    #[serde(default)]
    pub l2_frag_keys: BTreeSet<String>,
    #[serde(default)]
    pub l3_keys: BTreeSet<String>,
}

impl StoreLeaseSet {
    pub fn merge_from(&mut self, other: &StoreLeaseSet) {
        self.l1_keys.extend(other.l1_keys.iter().cloned());
        self.l2_iface_keys.extend(other.l2_iface_keys.iter().cloned());
        self.l2_frag_keys.extend(other.l2_frag_keys.iter().cloned());
        self.l3_keys.extend(other.l3_keys.iter().cloned());
    }

    pub fn total_keys(&self) -> usize {
        self.l1_keys.len()
            + self.l2_iface_keys.len()
            + self.l2_frag_keys.len()
            + self.l3_keys.len()
    }
}

/// Snapshot-bound published build artifact owned by a session or hold.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PublishedArtifact {
    pub generation: u64,
    pub request_seq: u64,
    pub snapshot_digest: String,
    pub abc_sha256: String,
    pub elf_sha256: String,
    pub elf_path: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub verify_run_result: Option<i64>,
    #[serde(default, skip_serializing_if = "is_empty_lease_set")]
    pub leases: StoreLeaseSet,
}

fn is_empty_lease_set(l: &StoreLeaseSet) -> bool {
    l.total_keys() == 0
}

#[derive(Debug, Clone)]
struct PendingRequest {
    seq: u64,
    snapshot_digest: String,
    cancelled: bool,
}

#[derive(Debug, Clone)]
struct SessionSlot {
    _token: u64,
    _key: String,
    impl_id: String,
    closed: bool,
    last_seq: u64,
    pending: Option<PendingRequest>,
    current: Option<PublishedArtifact>,
}

#[derive(Debug, Clone)]
struct HoldSlot {
    _token: u64,
    session_token: u64,
    released: bool,
    artifact: PublishedArtifact,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SessionStats {
    pub open_sessions: usize,
    pub closed_sessions: usize,
    pub active_holds: usize,
    pub released_holds: usize,
    pub next_session_token: u64,
    pub next_hold_token: u64,
    pub next_generation: u64,
    pub leased_keys: usize,
}

/// Host-side monotonic session world matching `aac/driver/check_session.at`.
pub struct SessionWorld {
    next_session_token: u64,
    next_hold_token: u64,
    next_generation: u64,
    sessions: HashMap<u64, SessionSlot>,
    key_to_token: HashMap<String, u64>,
    holds: HashMap<u64, HoldSlot>,
}

impl Default for SessionWorld {
    fn default() -> Self {
        Self::new()
    }
}

impl SessionWorld {
    pub fn new() -> Self {
        Self {
            next_session_token: 1,
            next_hold_token: 1,
            next_generation: 1,
            sessions: HashMap::new(),
            key_to_token: HashMap::new(),
            holds: HashMap::new(),
        }
    }

    pub fn open(&mut self, session_key: &str, impl_id: &str) -> Result<u64, (i32, String)> {
        if session_key.is_empty() || impl_id.is_empty() {
            return Err((
                RC_REFUSED_WRONG_IMPL,
                "session_key and impl_id must be non-empty".to_string(),
            ));
        }
        if let Some(&existing_tok) = self.key_to_token.get(session_key) {
            if let Some(slot) = self.sessions.get(&existing_tok) {
                if !slot.closed {
                    if slot.impl_id != impl_id {
                        return Err((
                            RC_REFUSED_WRONG_IMPL,
                            format!(
                                "session `{session_key}` is already bound to impl `{}`",
                                slot.impl_id
                            ),
                        ));
                    }
                    return Ok(existing_tok);
                }
            }
        }
        let tok = self.next_session_token;
        self.next_session_token += 1;
        self.sessions.insert(
            tok,
            SessionSlot {
                _token: tok,
                _key: session_key.to_string(),
                impl_id: impl_id.to_string(),
                closed: false,
                last_seq: 0,
                pending: None,
                current: None,
            },
        );
        self.key_to_token.insert(session_key.to_string(), tok);
        Ok(tok)
    }

    pub fn submit(
        &mut self,
        session_token: u64,
        impl_id: &str,
        snapshot_digest: &str,
    ) -> Result<u64, (i32, String)> {
        let slot = self.sessions.get_mut(&session_token).ok_or_else(|| {
            (
                RC_REFUSED_UNKNOWN_SESSION,
                format!("unknown session token {session_token}"),
            )
        })?;
        if slot.closed {
            return Err((
                RC_REFUSED_CLOSED,
                format!("session {session_token} is closed"),
            ));
        }
        if slot.impl_id != impl_id {
            return Err((
                RC_REFUSED_WRONG_IMPL,
                format!("wrong impl `{impl_id}` for session {session_token}"),
            ));
        }
        slot.last_seq += 1;
        let seq = slot.last_seq;
        slot.pending = Some(PendingRequest {
            seq,
            snapshot_digest: snapshot_digest.to_string(),
            cancelled: false,
        });
        Ok(seq)
    }

    pub fn cancel(&mut self, session_token: u64, impl_id: &str) -> Result<u64, (i32, String)> {
        let slot = self.sessions.get_mut(&session_token).ok_or_else(|| {
            (
                RC_REFUSED_UNKNOWN_SESSION,
                format!("unknown session token {session_token}"),
            )
        })?;
        if slot.closed {
            return Err((
                RC_REFUSED_CLOSED,
                format!("session {session_token} is closed"),
            ));
        }
        if slot.impl_id != impl_id {
            return Err((
                RC_REFUSED_WRONG_IMPL,
                format!("wrong impl `{impl_id}` for session {session_token}"),
            ));
        }
        let Some(ref mut pending) = slot.pending else {
            return Err((
                RC_REFUSED_NO_PENDING,
                format!("session {session_token} has no pending request"),
            ));
        };
        pending.cancelled = true;
        Ok(pending.seq)
    }

    /// Complete a submitted request. Refuses stale sequences, cancelled requests,
    /// snapshot drift, or failed builds WITHOUT touching `slot.current`.
    pub fn complete(
        &mut self,
        session_token: u64,
        impl_id: &str,
        request_seq: u64,
        current_snapshot_digest: &str,
        cancel_flag: bool,
        candidate: Option<(String, String, String, Option<i64>, StoreLeaseSet)>,
    ) -> Result<PublishedArtifact, (i32, String)> {
        let slot = self.sessions.get_mut(&session_token).ok_or_else(|| {
            (
                RC_REFUSED_UNKNOWN_SESSION,
                format!("unknown session token {session_token}"),
            )
        })?;
        if slot.closed {
            return Err((
                RC_REFUSED_CLOSED,
                format!("session {session_token} is closed"),
            ));
        }
        if slot.impl_id != impl_id {
            return Err((
                RC_REFUSED_WRONG_IMPL,
                format!("wrong impl `{impl_id}` for session {session_token}"),
            ));
        }
        let Some(pending) = slot.pending.as_ref() else {
            return Err((
                RC_REFUSED_NO_PENDING,
                format!("session {session_token} has no pending request"),
            ));
        };
        if pending.seq != request_seq {
            return Err((
                RC_REFUSED_STALE_REQUEST,
                format!(
                    "stale request seq {request_seq} (expected current pending {})",
                    pending.seq
                ),
            ));
        }
        if pending.cancelled || cancel_flag {
            slot.pending = None;
            return Err((
                RC_REFUSED_CANCELLED,
                format!("request seq {request_seq} was cancelled; last publication preserved"),
            ));
        }
        if pending.snapshot_digest != current_snapshot_digest {
            slot.pending = None;
            return Err((
                RC_REFUSED_STALE_REQUEST,
                "snapshot changed during compilation; last publication preserved".to_string(),
            ));
        }
        let Some((abc_sha256, elf_sha256, elf_path, verify_run_result, leases)) = candidate else {
            slot.pending = None;
            return Err((
                RC_REFUSED_TOOL_FAILED,
                "build did not produce a verified artifact; last publication preserved".to_string(),
            ));
        };
        let gen = self.next_generation;
        self.next_generation += 1;
        let published = PublishedArtifact {
            generation: gen,
            request_seq,
            snapshot_digest: current_snapshot_digest.to_string(),
            abc_sha256,
            elf_sha256,
            elf_path,
            verify_run_result,
            leases,
        };
        slot.pending = None;
        slot.current = Some(published.clone());
        Ok(published)
    }

    pub fn hold(&mut self, session_token: u64, impl_id: &str) -> Result<u64, (i32, String)> {
        let slot = self.sessions.get(&session_token).ok_or_else(|| {
            (
                RC_REFUSED_UNKNOWN_SESSION,
                format!("unknown session token {session_token}"),
            )
        })?;
        if slot.closed {
            return Err((
                RC_REFUSED_CLOSED,
                format!("session {session_token} is closed"),
            ));
        }
        if slot.impl_id != impl_id {
            return Err((
                RC_REFUSED_WRONG_IMPL,
                format!("wrong impl `{impl_id}` for session {session_token}"),
            ));
        }
        let Some(ref cur) = slot.current else {
            return Err((
                RC_REFUSED_NO_RESULT,
                format!("session {session_token} has no published artifact to hold"),
            ));
        };
        let htok = self.next_hold_token;
        self.next_hold_token += 1;
        self.holds.insert(
            htok,
            HoldSlot {
                _token: htok,
                session_token,
                released: false,
                artifact: cur.clone(),
            },
        );
        Ok(htok)
    }

    pub fn read_current(
        &self,
        session_token: u64,
        impl_id: &str,
    ) -> Result<PublishedArtifact, (i32, String)> {
        let slot = self.sessions.get(&session_token).ok_or_else(|| {
            (
                RC_REFUSED_UNKNOWN_SESSION,
                format!("unknown session token {session_token}"),
            )
        })?;
        if slot.closed {
            return Err((
                RC_REFUSED_CLOSED,
                format!("session {session_token} is closed"),
            ));
        }
        if slot.impl_id != impl_id {
            return Err((
                RC_REFUSED_WRONG_IMPL,
                format!("wrong impl `{impl_id}` for session {session_token}"),
            ));
        }
        slot.current.clone().ok_or_else(|| {
            (
                RC_REFUSED_NO_RESULT,
                format!("session {session_token} has no published artifact"),
            )
        })
    }

    pub fn read_hold(&self, hold_token: u64) -> Result<PublishedArtifact, (i32, String)> {
        let h = self.holds.get(&hold_token).ok_or_else(|| {
            (
                RC_REFUSED_UNKNOWN_HOLD,
                format!("unknown hold token {hold_token}"),
            )
        })?;
        if h.released {
            return Err((
                RC_REFUSED_DUPLICATE_RELEASE,
                format!("hold token {hold_token} has been released"),
            ));
        }
        Ok(h.artifact.clone())
    }

    pub fn release(&mut self, session_token: u64, hold_token: u64) -> Result<(), (i32, String)> {
        let h = self.holds.get_mut(&hold_token).ok_or_else(|| {
            (
                RC_REFUSED_UNKNOWN_HOLD,
                format!("unknown hold token {hold_token}"),
            )
        })?;
        if h.session_token != session_token {
            return Err((
                RC_REFUSED_CROSS_SESSION,
                format!(
                    "hold {hold_token} belongs to session {}, not {session_token}",
                    h.session_token
                ),
            ));
        }
        if h.released {
            return Err((
                RC_REFUSED_DUPLICATE_RELEASE,
                format!("hold {hold_token} already released"),
            ));
        }
        h.released = true;
        Ok(())
    }

    pub fn reset(&mut self, session_token: u64, impl_id: &str) -> Result<(), (i32, String)> {
        let slot = self.sessions.get_mut(&session_token).ok_or_else(|| {
            (
                RC_REFUSED_UNKNOWN_SESSION,
                format!("unknown session token {session_token}"),
            )
        })?;
        if slot.closed {
            return Err((
                RC_REFUSED_CLOSED,
                format!("session {session_token} is closed"),
            ));
        }
        if slot.impl_id != impl_id {
            return Err((
                RC_REFUSED_WRONG_IMPL,
                format!("wrong impl `{impl_id}` for session {session_token}"),
            ));
        }
        slot.pending = None;
        slot.current = None;
        Ok(())
    }

    pub fn close(&mut self, session_token: u64, impl_id: &str) -> Result<(), (i32, String)> {
        let slot = self.sessions.get_mut(&session_token).ok_or_else(|| {
            (
                RC_REFUSED_UNKNOWN_SESSION,
                format!("unknown session token {session_token}"),
            )
        })?;
        if slot.closed {
            return Err((
                RC_REFUSED_CLOSED,
                format!("session {session_token} is already closed"),
            ));
        }
        if slot.impl_id != impl_id {
            return Err((
                RC_REFUSED_WRONG_IMPL,
                format!("wrong impl `{impl_id}` for session {session_token}"),
            ));
        }
        slot.pending = None;
        slot.current = None;
        slot.closed = true;
        Ok(())
    }

    /// Collect all cache keys protected by currently open sessions' published
    /// artifacts and all active (unreleased) explicit hold credentials.
    pub fn active_leases(&self) -> StoreLeaseSet {
        let mut out = StoreLeaseSet::default();
        for s in self.sessions.values() {
            if !s.closed {
                if let Some(ref cur) = s.current {
                    out.merge_from(&cur.leases);
                }
            }
        }
        for h in self.holds.values() {
            if !h.released {
                out.merge_from(&h.artifact.leases);
            }
        }
        out
    }

    pub fn stats(&self) -> SessionStats {
        let open_sessions = self.sessions.values().filter(|s| !s.closed).count();
        let closed_sessions = self.sessions.values().filter(|s| s.closed).count();
        let active_holds = self.holds.values().filter(|h| !h.released).count();
        let released_holds = self.holds.values().filter(|h| h.released).count();
        let leased_keys = self.active_leases().total_keys();
        SessionStats {
            open_sessions,
            closed_sessions,
            active_holds,
            released_holds,
            next_session_token: self.next_session_token,
            next_hold_token: self.next_hold_token,
            next_generation: self.next_generation,
            leased_keys,
        }
    }
}

// ---------------------------------------------------------------------------
// Unified Watermark GC across L1 (`l1-parse`), L2 (`l2-query`), L3 (`l3-fn-cache`)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct StoreGcConfig {
    pub high_water_bytes: u64,
    pub low_water_bytes: u64,
}

impl Default for StoreGcConfig {
    fn default() -> Self {
        Self {
            high_water_bytes: DEFAULT_GC_HIGH_WATER_BYTES,
            low_water_bytes: DEFAULT_GC_LOW_WATER_BYTES,
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct StoreGcReport {
    pub triggered: bool,
    pub high_water_bytes: u64,
    pub low_water_bytes: u64,
    pub bytes_before: u64,
    pub bytes_after: u64,
    pub evicted_entries: usize,
    pub evicted_files: usize,
    pub reclaimed_bytes: u64,
    pub protected_entries: usize,
}

#[derive(Debug)]
struct GcCandidate {
    mtime_nanos: u128,
    layer: &'static str,
    key: String,
    bytes: u64,
    paths: Vec<PathBuf>,
}

fn file_mtime_nanos(meta: &fs::Metadata) -> u128 {
    meta.modified()
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map(|d| d.as_nanos())
        .unwrap_or(0)
}

fn collect_flat_files(dir: &Path, out: &mut Vec<(PathBuf, u64, u128)>) {
    let Ok(rd) = fs::read_dir(dir) else {
        return;
    };
    for ent in rd.flatten() {
        let p = ent.path();
        let Ok(meta) = fs::symlink_metadata(&p) else {
            continue;
        };
        if meta.file_type().is_symlink() {
            continue;
        }
        if meta.is_dir() {
            collect_flat_files(&p, out);
        } else if meta.is_file() {
            out.push((p, meta.len(), file_mtime_nanos(&meta)));
        }
    }
}

/// Run lease-aware high/low watermark garbage collection across the managed
/// AACE store (`<store_root>/{l1-parse,l2-query,l3-fn-cache}`).
///
/// Never deletes leased entries, `l2-query/last/` pointers, `l2-query/fid.txt`,
/// or user deliverables outside `store_root`.
pub fn run_watermark_gc(
    store_root: &Path,
    cfg: StoreGcConfig,
    leases: &StoreLeaseSet,
    force: bool,
) -> StoreGcReport {
    let low_water = cfg.low_water_bytes.min(cfg.high_water_bytes);
    let mut candidates: Vec<GcCandidate> = Vec::new();
    let mut bytes_before: u64 = 0;
    let mut protected_entries: usize = 0;

    // 1. L1 parse cache (`l1-parse/*.p1`)
    let l1_dir = store_root.join("l1-parse");
    let mut l1_files = Vec::new();
    collect_flat_files(&l1_dir, &mut l1_files);
    for (p, sz, mt) in l1_files {
        bytes_before += sz;
        let stem = p
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or_default()
            .to_string();
        if leases.l1_keys.contains(&stem) {
            protected_entries += 1;
        } else {
            candidates.push(GcCandidate {
                mtime_nanos: mt,
                layer: "l1",
                key: stem,
                bytes: sz,
                paths: vec![p],
            });
        }
    }

    // 2. L2 iface cache (`l2-query/iface/*.if1`)
    let l2_iface_dir = store_root.join("l2-query").join("iface");
    let mut l2_ifaces = Vec::new();
    collect_flat_files(&l2_iface_dir, &mut l2_ifaces);
    for (p, sz, mt) in l2_ifaces {
        bytes_before += sz;
        let stem = p
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or_default()
            .to_string();
        if leases.l2_iface_keys.contains(&stem) {
            protected_entries += 1;
        } else {
            candidates.push(GcCandidate {
                mtime_nanos: mt,
                layer: "l2-iface",
                key: stem,
                bytes: sz,
                paths: vec![p],
            });
        }
    }

    // 3. L2 fragment cache (`l2-query/frag/<key>.{abc,sym,meta}` grouped by stem)
    let l2_frag_dir = store_root.join("l2-query").join("frag");
    let mut frag_groups: HashMap<String, (u64, u128, Vec<PathBuf>)> = HashMap::new();
    let mut l2_frags = Vec::new();
    collect_flat_files(&l2_frag_dir, &mut l2_frags);
    for (p, sz, mt) in l2_frags {
        bytes_before += sz;
        let stem = p
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or_default()
            .to_string();
        let entry = frag_groups.entry(stem).or_insert_with(|| (0, u128::MAX, Vec::new()));
        entry.0 += sz;
        entry.1 = entry.1.min(mt);
        entry.2.push(p);
    }
    for (stem, (sz, mt, paths)) in frag_groups {
        if leases.l2_frag_keys.contains(&stem) {
            protected_entries += 1;
        } else {
            candidates.push(GcCandidate {
                mtime_nanos: mt,
                layer: "l2-frag",
                key: stem,
                bytes: sz,
                paths,
            });
        }
    }

    // 4. L3 Bridge fn_cache (`l3-fn-cache/{entries,ledger}/<shard>/<key>.{elf,json}`)
    let l3_root = store_root.join("l3-fn-cache");
    let mut l3_groups: HashMap<String, (u64, u128, Vec<PathBuf>, Option<String>)> = HashMap::new();
    for sub in ["entries", "ledger"] {
        let mut files = Vec::new();
        collect_flat_files(&l3_root.join(sub), &mut files);
        for (p, sz, mt) in files {
            bytes_before += sz;
            let stem = p
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or_default()
                .to_string();
            let entry = l3_groups
                .entry(stem)
                .or_insert_with(|| (0, u128::MAX, Vec::new(), None));
            entry.0 += sz;
            entry.1 = entry.1.min(mt);
            if sub == "ledger" && entry.3.is_none() {
                if let Ok(raw) = fs::read(&p) {
                    if let Ok(val) = serde_json::from_slice::<serde_json::Value>(&raw) {
                        if let Some(b3) = val.get("elf_blake3").and_then(|v| v.as_str()) {
                            entry.3 = Some(b3.to_string());
                        }
                    }
                }
            }
            entry.2.push(p);
        }
    }
    for (stem, (sz, mt, paths, elf_b3)) in l3_groups {
        let is_leased = leases.l3_keys.contains(&stem)
            || elf_b3.as_deref().is_some_and(|b| leases.l3_keys.contains(b));
        if is_leased {
            protected_entries += 1;
        } else {
            candidates.push(GcCandidate {
                mtime_nanos: mt,
                layer: "l3-fn",
                key: stem,
                bytes: sz,
                paths,
            });
        }
    }

    // 5. Reclaimable quarantine & temp directories (never leased).
    for stale_dir in [
        store_root.join("l2-query").join("tmp"),
        l3_root.join("quarantine"),
        l3_root.join("tmp"),
    ] {
        let mut files = Vec::new();
        collect_flat_files(&stale_dir, &mut files);
        for (p, sz, mt) in files {
            bytes_before += sz;
            candidates.push(GcCandidate {
                mtime_nanos: mt,
                layer: "stale",
                key: p.display().to_string(),
                bytes: sz,
                paths: vec![p],
            });
        }
    }

    if !force && bytes_before <= cfg.high_water_bytes {
        return StoreGcReport {
            triggered: false,
            high_water_bytes: cfg.high_water_bytes,
            low_water_bytes: low_water,
            bytes_before,
            bytes_after: bytes_before,
            evicted_entries: 0,
            evicted_files: 0,
            reclaimed_bytes: 0,
            protected_entries,
        };
    }

    // Oldest-first LRU eviction; stale quarantine/tmp prioritized ahead of cold pages.
    candidates.sort_by(|a, b| {
        let a_stale = a.layer == "stale";
        let b_stale = b.layer == "stale";
        b_stale
            .cmp(&a_stale)
            .then_with(|| a.mtime_nanos.cmp(&b.mtime_nanos))
            .then_with(|| a.layer.cmp(b.layer))
            .then_with(|| a.key.cmp(&b.key))
    });

    let mut cur_bytes = bytes_before;
    let mut evicted_entries = 0usize;
    let mut evicted_files = 0usize;
    let mut reclaimed_bytes = 0u64;

    for cand in candidates {
        if cur_bytes <= low_water {
            break;
        }
        let mut removed_any = false;
        for p in &cand.paths {
            if fs::remove_file(p).is_ok() {
                evicted_files += 1;
                removed_any = true;
            }
        }
        if removed_any {
            evicted_entries += 1;
            reclaimed_bytes += cand.bytes;
            cur_bytes = cur_bytes.saturating_sub(cand.bytes);
        }
    }

    StoreGcReport {
        triggered: true,
        high_water_bytes: cfg.high_water_bytes,
        low_water_bytes: low_water,
        bytes_before,
        bytes_after: cur_bytes,
        evicted_entries,
        evicted_files,
        reclaimed_bytes,
        protected_entries,
    }
}

// ---------------------------------------------------------------------------
// Incremental L4 Object Staging (eliminates redundant disk writes on 4k units)
// ---------------------------------------------------------------------------

/// Persistent L4 object staging directory tracking BLAKE3 digests of staged `.o`
/// files so single-function edits only rewrite changed object files.
#[derive(Debug, Default)]
pub struct L4ObjectStager {
    written: HashMap<PathBuf, [u8; 32]>,
}

impl L4ObjectStager {
    pub fn new() -> Self {
        Self::default()
    }

    /// Synchronize `wrapper` + `units` into `stage_dir`, rewriting only files
    /// whose content hash changed (or which are missing from disk), and removing
    /// any leftover `.o` files from previous builds with different unit sets.
    pub fn stage_objects(
        &mut self,
        stage_dir: &Path,
        wrapper: &[u8],
        units: &[(String, Vec<u8>)],
    ) -> Result<(Vec<PathBuf>, usize), String> {
        fs::create_dir_all(stage_dir).map_err(|e| format!("mkdir {}: {e}", stage_dir.display()))?;
        let mut obj_paths = Vec::with_capacity(units.len() + 1);
        let mut active_set: BTreeSet<PathBuf> = BTreeSet::new();
        let mut files_written = 0usize;

        let mut sync_one = |path: PathBuf, bytes: &[u8]| -> Result<PathBuf, String> {
            let h = auto_host_runtime::aace_cli::blake3_hash_bytes(bytes);
            let needs_write = match self.written.get(&path) {
                Some(prev) if *prev == h && path.is_file() => false,
                _ => true,
            };
            if needs_write {
                fs::write(&path, bytes)
                    .map_err(|e| format!("write {}: {e}", path.display()))?;
                self.written.insert(path.clone(), h);
                files_written += 1;
            }
            active_set.insert(path.clone());
            Ok(path)
        };

        obj_paths.push(sync_one(stage_dir.join("00-ac_start.o"), wrapper)?);
        for (idx, (sym, bytes)) in units.iter().enumerate() {
            let safe: String = sym
                .chars()
                .map(|c| {
                    if c.is_ascii_alphanumeric() || c == '_' {
                        c
                    } else {
                        '_'
                    }
                })
                .collect();
            let p = stage_dir.join(format!("{:04}-{safe}.o", idx + 1));
            obj_paths.push(sync_one(p, bytes)?);
        }

        // Prune stale `.o` files that are no longer part of this link closure.
        if let Ok(rd) = fs::read_dir(stage_dir) {
            for ent in rd.flatten() {
                let p = ent.path();
                if p.extension().and_then(|e| e.to_str()) == Some("o") && !active_set.contains(&p)
                {
                    let _ = fs::remove_file(&p);
                    self.written.remove(&p);
                }
            }
        }

        Ok((obj_paths, files_written))
    }

    pub fn clear(&mut self) {
        self.written.clear();
    }
}

// ---------------------------------------------------------------------------
// L1 Parse Page (`AC1584P1`) integrity verification (byte-aligned with
// `aac/store/parse_page_cache.at::fast_page_checksum_256`)
// ---------------------------------------------------------------------------

fn l1_fast_page_checksum_256(bytes: &[u8], start: usize, end: usize) -> String {
    if start > end || end > bytes.len() {
        return String::new();
    }
    let mut h: [u64; 8] = [
        0x6A09E667, 0xBB67AE85, 0x3C6EF372, 0xA54FF53A, 0x510E527F, 0x9B05688C, 0x1F83D9AB,
        0x5BE0CD19,
    ];
    let mask: u64 = 0xFFFF_FFFF;
    let mut pos = start;
    while pos < end {
        let poff = pos % 32768;
        let cnt = (32768 - poff).min(end - pos);
        let chunk = &bytes[pos..pos + cnt];
        let mut i = 0usize;
        while i + 32 <= chunk.len() {
            let w = |off: usize| -> u64 {
                u32::from_le_bytes([
                    chunk[i + off],
                    chunk[i + off + 1],
                    chunk[i + off + 2],
                    chunk[i + off + 3],
                ]) as u64
            };
            h[0] = (((h[0] ^ w(0)) + h[7]) & mask).wrapping_mul(1597334677) & mask;
            h[1] = (((h[1] ^ w(4)) + h[0]) & mask).wrapping_mul(1664525) & mask;
            h[2] = (((h[2] ^ w(8)) + h[1]) & mask).wrapping_mul(1103515245) & mask;
            h[3] = (((h[3] ^ w(12)) + h[2]) & mask).wrapping_mul(196314165) & mask;
            h[4] = (((h[4] ^ w(16)) + h[3]) & mask).wrapping_mul(1812433253) & mask;
            h[5] = (((h[5] ^ w(20)) + h[4]) & mask).wrapping_mul(1402946737) & mask;
            h[6] = (((h[6] ^ w(24)) + h[5]) & mask).wrapping_mul(1609587929) & mask;
            h[7] = (((h[7] ^ w(28)) + h[6]) & mask).wrapping_mul(20501397) & mask;
            i += 32;
        }
        while i < chunk.len() {
            let b = chunk[i] as u64;
            h[0] = (((h[0] ^ b) + h[7] + 1) & mask).wrapping_mul(1597334677) & mask;
            h[1] = (((h[1] ^ h[0]) + 3) & mask).wrapping_mul(1664525) & mask;
            h[2] = (((h[2] ^ h[1]) + 5) & mask).wrapping_mul(1103515245) & mask;
            h[3] = (((h[3] ^ h[2]) + 7) & mask).wrapping_mul(196314165) & mask;
            h[4] = (((h[4] ^ h[3]) + 11) & mask).wrapping_mul(1812433253) & mask;
            h[5] = (((h[5] ^ h[4]) + 13) & mask).wrapping_mul(1402946737) & mask;
            h[6] = (((h[6] ^ h[5]) + 17) & mask).wrapping_mul(1609587929) & mask;
            h[7] = (((h[7] ^ h[6]) + 19) & mask).wrapping_mul(20501397) & mask;
            i += 1;
        }
        pos += cnt;
    }
    let mut final_msg = [0u8; 40];
    for (idx, lane) in h.iter().enumerate() {
        final_msg[idx * 4..idx * 4 + 4].copy_from_slice(&(*lane as u32).to_le_bytes());
    }
    let n = (end - start) as u32;
    final_msg[32..36].copy_from_slice(&n.to_le_bytes());
    final_msg[36..40].copy_from_slice(&1584u32.to_le_bytes());
    let digest = auto_host_runtime::aace_cli::blake3_hash_bytes(&final_msg);
    let mut hex = String::with_capacity(64);
    for b in digest {
        use std::fmt::Write as _;
        let _ = write!(&mut hex, "{b:02x}");
    }
    hex
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum L1PageStatus {
    Valid,
    Missing,
    Corrupt,
}

/// Verify an on-disk `l1-parse/<l1_key>.ast1` page against magic `AC1584P1`,
/// key, source BLAKE3, raw length, stride=10, and exact 256-bit checksum.
pub fn verify_l1_parse_page(
    l1_dir: &Path,
    l1_key: &str,
    expected_src_b3: &str,
    expected_raw_len: usize,
) -> L1PageStatus {
    let p = l1_dir.join(format!("{l1_key}.ast1"));
    let Ok(meta) = fs::symlink_metadata(&p) else {
        return L1PageStatus::Missing;
    };
    if meta.file_type().is_symlink() || !meta.is_file() {
        return L1PageStatus::Corrupt;
    }
    let Ok(bytes) = fs::read(&p) else {
        return L1PageStatus::Corrupt;
    };
    if bytes.len() < 220 || &bytes[0..8] != b"AC1584P1" {
        return L1PageStatus::Corrupt;
    }
    let stored_chk = std::str::from_utf8(&bytes[8..72]).unwrap_or("");
    let stored_key = std::str::from_utf8(&bytes[72..136]).unwrap_or("");
    let stored_b3 = std::str::from_utf8(&bytes[136..200]).unwrap_or("");
    let raw_len = u32::from_le_bytes(bytes[200..204].try_into().unwrap()) as usize;
    let stride = u32::from_le_bytes(bytes[212..216].try_into().unwrap());
    if stored_key != l1_key
        || stored_b3 != expected_src_b3
        || raw_len != expected_raw_len
        || stride != 10
    {
        return L1PageStatus::Corrupt;
    }
    let actual_chk = l1_fast_page_checksum_256(&bytes, 72, bytes.len());
    if actual_chk != stored_chk {
        return L1PageStatus::Corrupt;
    }
    L1PageStatus::Valid
}

/// Touch a file's mtime (best-effort) or write bytes atomically via temp+rename.
pub fn atomic_write_artifact(dst: &Path, bytes: &[u8]) -> Result<(), String> {
    if let Some(parent) = dst.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("mkdir {}: {e}", parent.display()))?;
    }
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let tmp = dst.with_extension(format!("tmp-{}-{stamp}", std::process::id()));
    fs::write(&tmp, bytes).map_err(|e| format!("write {}: {e}", tmp.display()))?;
    fs::rename(&tmp, dst).map_err(|e| {
        let _ = fs::remove_file(&tmp);
        format!("rename {} -> {}: {e}", tmp.display(), dst.display())
    })?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn session_lifecycle_open_submit_complete_cancel_hold_release_close() {
        let mut w = SessionWorld::new();
        let s1 = w.open("proj-a", "aace").unwrap();
        assert_eq!(s1, 1);
        // Same impl idempotent; different impl refused.
        assert_eq!(w.open("proj-a", "aace").unwrap(), s1);
        assert_eq!(w.open("proj-a", "race").unwrap_err().0, RC_REFUSED_WRONG_IMPL);

        // Submit + complete publishes generation 1.
        let seq1 = w.submit(s1, "aace", "snap-1").unwrap();
        let mut lease1 = StoreLeaseSet::default();
        lease1.l1_keys.insert("k_l1_1".into());
        lease1.l3_keys.insert("k_l3_1".into());
        let pub1 = w
            .complete(
                s1,
                "aace",
                seq1,
                "snap-1",
                false,
                Some(("abc1".into(), "elf1".into(), "/out/1".into(), Some(42), lease1)),
            )
            .unwrap();
        assert_eq!(pub1.generation, 1);
        assert_eq!(w.active_leases().total_keys(), 2);

        // Take an independent hold on generation 1.
        let h1 = w.hold(s1, "aace").unwrap();
        assert_eq!(w.read_hold(h1).unwrap().generation, 1);

        // Submit seq2, cancel it -> completion refused with RC_REFUSED_CANCELLED,
        // and current publication remains generation 1.
        let seq2 = w.submit(s1, "aace", "snap-2").unwrap();
        assert_eq!(w.cancel(s1, "aace").unwrap(), seq2);
        let err = w
            .complete(
                s1,
                "aace",
                seq2,
                "snap-2",
                false,
                Some(("abc2".into(), "elf2".into(), "/out/2".into(), Some(43), StoreLeaseSet::default())),
            )
            .unwrap_err();
        assert_eq!(err.0, RC_REFUSED_CANCELLED);
        assert_eq!(w.read_current(s1, "aace").unwrap().generation, 1);

        // Submit seq3 then supersede with seq4 -> completing seq3 is stale!
        let seq3 = w.submit(s1, "aace", "snap-3").unwrap();
        let seq4 = w.submit(s1, "aace", "snap-4").unwrap();
        assert_eq!(
            w.complete(s1, "aace", seq3, "snap-3", false, None).unwrap_err().0,
            RC_REFUSED_STALE_REQUEST
        );
        // Failed build on seq4 preserves generation 1.
        assert_eq!(
            w.complete(s1, "aace", seq4, "snap-4", false, None).unwrap_err().0,
            RC_REFUSED_TOOL_FAILED
        );
        assert_eq!(w.read_current(s1, "aace").unwrap().generation, 1);

        // Close session: hold h1 STILL survives and keeps its leases alive!
        w.close(s1, "aace").unwrap();
        assert_eq!(w.read_current(s1, "aace").unwrap_err().0, RC_REFUSED_CLOSED);
        assert_eq!(w.read_hold(h1).unwrap().generation, 1);
        assert_eq!(w.active_leases().total_keys(), 2);

        // Cross-session release refused; owner release frees leases; duplicate refused.
        assert_eq!(w.release(999, h1).unwrap_err().0, RC_REFUSED_CROSS_SESSION);
        w.release(s1, h1).unwrap();
        assert_eq!(w.release(s1, h1).unwrap_err().0, RC_REFUSED_DUPLICATE_RELEASE);
        assert_eq!(w.active_leases().total_keys(), 0);
    }

    #[test]
    fn watermark_gc_512_round_churn_converges_and_protects_leases() {
        let dir = tempfile::tempdir().unwrap();
        let store = dir.path().join("store");
        let l1 = store.join("l1-parse");
        let l2i = store.join("l2-query").join("iface");
        let l2f = store.join("l2-query").join("frag");
        let l3e = store.join("l3-fn-cache").join("entries").join("aa");
        let l3l = store.join("l3-fn-cache").join("ledger").join("aa");
        for d in [&l1, &l2i, &l2f, &l3e, &l3l] {
            fs::create_dir_all(d).unwrap();
        }

        let cfg = StoreGcConfig {
            high_water_bytes: 256 * 1024, // 256 KiB
            low_water_bytes: 128 * 1024,  // 128 KiB
        };
        let mut live_leases = StoreLeaseSet::default();
        // Pin round-0 hot baseline entry under an active hold lease.
        fs::write(l1.join("pinned_l1.p1"), vec![1u8; 4096]).unwrap();
        fs::write(l2i.join("pinned_if.if1"), vec![2u8; 4096]).unwrap();
        fs::write(l2f.join("pinned_frag.abc"), vec![3u8; 4096]).unwrap();
        fs::write(l2f.join("pinned_frag.sym"), b"sym").unwrap();
        fs::write(l2f.join("pinned_frag.meta"), b"meta").unwrap();
        fs::write(l3e.join("aapinned_l3.elf"), vec![4u8; 4096]).unwrap();
        fs::write(l3l.join("aapinned_l3.json"), b"{}").unwrap();
        live_leases.l1_keys.insert("pinned_l1".into());
        live_leases.l2_iface_keys.insert("pinned_if".into());
        live_leases.l2_frag_keys.insert("pinned_frag".into());
        live_leases.l3_keys.insert("aapinned_l3".into());

        let mut total_triggered = 0usize;
        let mut total_evicted = 0usize;
        for r in 0..512u32 {
            let k = format!("aa_churn_{r:04}");
            fs::write(l1.join(format!("{k}.p1")), vec![0x55u8; 2048]).unwrap();
            fs::write(l2f.join(format!("{k}.abc")), vec![0x66u8; 2048]).unwrap();
            fs::write(l2f.join(format!("{k}.sym")), b"s").unwrap();
            fs::write(l2f.join(format!("{k}.meta")), b"m").unwrap();
            fs::write(l3e.join(format!("{k}.elf")), vec![0x77u8; 2048]).unwrap();
            fs::write(l3l.join(format!("{k}.json")), b"{}").unwrap();

            let rep = run_watermark_gc(&store, cfg, &live_leases, false);
            if rep.triggered {
                total_triggered += 1;
                total_evicted += rep.evicted_entries;
                assert!(
                    rep.bytes_after <= cfg.low_water_bytes,
                    "round {r}: bytes_after {} > low_water {}",
                    rep.bytes_after,
                    cfg.low_water_bytes
                );
            }
        }
        assert!(total_triggered >= 10, "expected multiple GC cycles over 512 rounds, got {total_triggered}");
        assert!(total_evicted >= 500, "expected unleased churn entries reclaimed, got {total_evicted}");
        // All 4 leased entries across L1/L2/L3 survived all 512 churn rounds intact!
        assert!(l1.join("pinned_l1.p1").is_file());
        assert!(l2i.join("pinned_if.if1").is_file());
        assert!(l2f.join("pinned_frag.abc").is_file());
        assert!(l3e.join("aapinned_l3.elf").is_file());
    }
}
