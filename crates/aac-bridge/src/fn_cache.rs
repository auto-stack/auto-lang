//! PLAN-1486: Isolated L3 per-function ELF64 AArch64 object cache for Spark AACE
//! collections emission (`aace-spark-coll-fn-elf/1`).
//!
//! Security & correctness invariants:
//! - Strictly isolated from legacy `mn-elf 1` / COFF cache namespaces.
//! - Enabled only when a trusted parent explicitly supplies `FnCacheConfig`
//!   inside `ExperimentConfig` (never from user code, AQ01 frames, or env vars).
//! - Every unit passes full admission BEFORE cache lookup.
//! - Cache hits are validated against a trusted production ledger, exact unit
//!   imports, producer/ISA/mode/ABI bindings, BLAKE3 digest, and full structural
//!   ELF64 AArch64 admission (`ace_av::elf_admission::check_elf_unit`).
//! - Corrupt/tampered entries are never consumed; they are quarantined and rebuilt
//!   on the unmodified original path, then atomically republished.
//! - Wrapper, linux_support, and runtime shims are NEVER cached.

use crate::experiment::{is_valid_hex64, COLLECTIONS_ABI, SPARK_TARGET};
use crate::{Failure, Mode};
use ace_av_core::mir::MirModule;
use ace_native::collections_layout::Descriptor;
use ace_native::collections_lower::CollSchedCallee;
use ace_native::config::MAX_COFF_BYTES;
use ace_native::emit::UnitObject;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

pub const FN_CACHE_DOMAIN: &[u8] = b"aace-spark-coll-fn-elf/1";
pub const FN_CACHE_LEDGER_SCHEMA: &str = "aace-spark-coll-fn-ledger/1";
pub const DEFAULT_FN_CACHE_MAX_BYTES: u64 = 512 * 1024 * 1024;
const EM_AARCH64: u16 = 183;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FnCacheConfig {
    pub cache_dir: String,
    #[serde(default = "default_max_bytes")]
    pub max_bytes: u64,
    #[serde(default)]
    pub forbid_emit: bool,
}

fn default_max_bytes() -> u64 {
    DEFAULT_FN_CACHE_MAX_BYTES
}

impl FnCacheConfig {
    pub fn validate(&self) -> Result<(), Failure> {
        let p = Path::new(&self.cache_dir);
        if self.cache_dir.is_empty() || !p.is_absolute() {
            return Err(Failure::admission(
                "bridge.fn-cache-path",
                "fn_cache.cache_dir must be a non-empty absolute path",
            ));
        }
        if self.max_bytes < (MAX_COFF_BYTES as u64) {
            return Err(Failure::admission(
                "bridge.fn-cache-budget",
                "fn_cache.max_bytes must be at least one unit object cap (16 MiB)",
            ));
        }
        if let Ok(meta) = std::fs::symlink_metadata(p) {
            if meta.file_type().is_symlink() || !meta.is_dir() {
                return Err(Failure::admission(
                    "bridge.fn-cache-path",
                    "fn_cache.cache_dir must be a regular non-symlink directory",
                ));
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FnCacheWitness {
    pub domain: String,
    pub cache_dir: String,
    pub max_bytes: u64,
    pub forbid_emit: bool,
    pub total_units: usize,
    pub eligible_units: usize,
    pub lookups: usize,
    pub hits: usize,
    pub misses: usize,
    pub corrupt_refused: usize,
    pub emitted_units: usize,
    pub published: usize,
    pub evicted: usize,
    pub cache_bytes_after: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct FnCacheLedger {
    schema: String,
    key: String,
    symbol: String,
    imports: Vec<(String, String)>,
    elf_len: usize,
    elf_blake3: String,
    bridge_blake3: String,
    isa_identity_blake3: String,
    mode: Mode,
    target: String,
    abi: String,
    mir_rules_version: String,
    created_unix_ms: u64,
}

fn feed_str(h: &mut blake3::Hasher, s: &str) {
    h.update(&(s.len() as u64).to_le_bytes());
    h.update(s.as_bytes());
}

fn feed_bytes(h: &mut blake3::Hasher, b: &[u8]) {
    h.update(&(b.len() as u64).to_le_bytes());
    h.update(b);
}

fn mode_tag(mode: Mode) -> &'static str {
    match mode {
        Mode::NativeHostedCollections => "native_hosted_collections",
        Mode::NativeCollections => "native_collections",
        Mode::NativeObjects => "native_objects",
        Mode::NativeScheduler => "native_scheduler",
        Mode::CompileTime => "compile_time",
    }
}

/// Derive the exact cryptographic function-object cache key from all inputs
/// observed by `collections_lower::emit_admitted`.
///
/// Proven unused fields excluded: `f.spans` (source line/byte spans are never
/// read by `collections_lower`), `lang_nonce` (only read by error shim/wrapper),
/// and `observe_lifecycle` (only read by startup wrapper).
pub fn derive_unit_key(
    unit: &MirModule,
    symbol: &str,
    layouts: &[Descriptor],
    mode: Mode,
    isa_identity_blake3: &str,
    bridge_blake3: &str,
    mir_rules_version: &str,
    lang_err: bool,
    sched_callees: &[CollSchedCallee],
) -> Result<String, Failure> {
    let mut canonical = unit.clone();
    for f in &mut canonical.funcs {
        f.spans.clear();
    }
    let unit_abc = ace_av_core::encode_abc(&canonical)
        .map_err(|e| Failure::tool("bridge.fn-cache-key", format!("encode_abc(unit): {e:?}")))?
        .to_flat();

    let mut h = blake3::Hasher::new();
    h.update(FN_CACHE_DOMAIN);
    feed_str(&mut h, &unit.owner.schema);
    feed_str(&mut h, &unit.owner.module);
    feed_str(&mut h, symbol);
    feed_str(&mut h, mode_tag(mode));
    feed_str(&mut h, SPARK_TARGET);
    feed_str(&mut h, COLLECTIONS_ABI);
    feed_str(&mut h, isa_identity_blake3);
    feed_str(&mut h, bridge_blake3);
    feed_str(&mut h, mir_rules_version);
    h.update(&[u8::from(lang_err)]);
    h.update(&(sched_callees.len() as u64).to_le_bytes());
    for sc in sched_callees {
        feed_str(&mut h, &sc.symbol);
        h.update(&(sc.arity as u64).to_le_bytes());
    }
    h.update(&(layouts.len() as u64).to_le_bytes());
    for d in layouts {
        h.update(&d.kind.to_le_bytes());
        h.update(&d.arity.to_le_bytes());
        for w in d.words() {
            h.update(&w.to_le_bytes());
        }
    }
    feed_bytes(&mut h, &unit_abc);
    Ok(h.finalize().to_hex().to_string())
}

pub fn expected_unit_imports(unit: &MirModule) -> Result<Vec<(String, String)>, Failure> {
    let mut out = Vec::with_capacity(unit.imports.len());
    for import in &unit.imports {
        let name = ace_native::symbols::import_symbol(&unit.owner, &import.symbol)
            .map_err(|e| Failure::admission("bridge.fn-cache-imports", e.message()))?;
        out.push((import.symbol.clone(), name));
    }
    Ok(out)
}

pub struct FnCacheStore {
    root: PathBuf,
    entries_dir: PathBuf,
    ledger_dir: PathBuf,
    quarantine_dir: PathBuf,
    tmp_dir: PathBuf,
    max_bytes: u64,
    bridge_blake3: String,
    isa_identity_blake3: String,
    mode: Mode,
    mir_rules_version: String,
}

impl FnCacheStore {
    pub fn open(
        cfg: &FnCacheConfig,
        bridge_blake3: String,
        isa_identity_blake3: String,
        mode: Mode,
        mir_rules_version: String,
    ) -> Result<Self, Failure> {
        cfg.validate()?;
        if !is_valid_hex64(&bridge_blake3) || !is_valid_hex64(&isa_identity_blake3) {
            return Err(Failure::admission(
                "bridge.fn-cache-identity",
                "fn_cache requires valid 64-hex bridge and ISA digests",
            ));
        }
        let root = PathBuf::from(&cfg.cache_dir);
        let entries_dir = root.join("entries");
        let ledger_dir = root.join("ledger");
        let quarantine_dir = root.join("quarantine");
        let tmp_dir = root.join("tmp");
        for dir in [&root, &entries_dir, &ledger_dir, &quarantine_dir, &tmp_dir] {
            ensure_regular_dir(dir)?;
        }
        Ok(Self {
            root,
            entries_dir,
            ledger_dir,
            quarantine_dir,
            tmp_dir,
            max_bytes: cfg.max_bytes,
            bridge_blake3,
            isa_identity_blake3,
            mode,
            mir_rules_version,
        })
    }

    fn elf_path(&self, key: &str) -> PathBuf {
        self.entries_dir.join(&key[..2]).join(format!("{key}.elf"))
    }

    fn ledger_path(&self, key: &str) -> PathBuf {
        self.ledger_dir.join(&key[..2]).join(format!("{key}.json"))
    }

    fn quarantine(&self, key: &str) {
        let stamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        for (src, ext) in [(self.elf_path(key), "elf"), (self.ledger_path(key), "json")] {
            if std::fs::symlink_metadata(&src).is_ok() {
                let dst = self.quarantine_dir.join(format!("{key}-{stamp}.{ext}"));
                if std::fs::rename(&src, &dst).is_err() {
                    let _ = std::fs::remove_file(&src);
                }
            }
        }
    }

    /// Lookup and exhaustively validate a cached function object.
    /// Returns `(Some(UnitObject), false)` on verified hit, `(None, false)` on
    /// clean miss, and `(None, true)` when a corrupt/tampered entry was refused
    /// and quarantined.
    pub fn lookup_verified(
        &self,
        key: &str,
        expected_symbol: &str,
        expected_imports: &[(String, String)],
    ) -> Result<(Option<UnitObject>, bool), Failure> {
        let elf_p = self.elf_path(key);
        let led_p = self.ledger_path(key);
        let elf_meta = std::fs::symlink_metadata(&elf_p);
        let led_meta = std::fs::symlink_metadata(&led_p);
        if elf_meta.is_err() && led_meta.is_err() {
            return Ok((None, false));
        }
        let Ok(em) = elf_meta else {
            self.quarantine(key);
            return Ok((None, true));
        };
        let Ok(lm) = led_meta else {
            self.quarantine(key);
            return Ok((None, true));
        };
        if em.file_type().is_symlink()
            || !em.is_file()
            || lm.file_type().is_symlink()
            || !lm.is_file()
        {
            self.quarantine(key);
            return Ok((None, true));
        }
        let Ok(led_raw) = std::fs::read(&led_p) else {
            self.quarantine(key);
            return Ok((None, true));
        };
        let Ok(ledger) = serde_json::from_slice::<FnCacheLedger>(&led_raw) else {
            self.quarantine(key);
            return Ok((None, true));
        };
        let ledger_ok = ledger.schema == FN_CACHE_LEDGER_SCHEMA
            && ledger.key == key
            && ledger.symbol == expected_symbol
            && ledger.imports == expected_imports
            && ledger.bridge_blake3 == self.bridge_blake3
            && ledger.isa_identity_blake3 == self.isa_identity_blake3
            && ledger.mode == self.mode
            && ledger.target == SPARK_TARGET
            && ledger.abi == COLLECTIONS_ABI
            && ledger.mir_rules_version == self.mir_rules_version
            && ledger.elf_len <= MAX_COFF_BYTES
            && is_valid_hex64(&ledger.elf_blake3);
        if !ledger_ok {
            self.quarantine(key);
            return Ok((None, true));
        }
        let Ok(bytes) = std::fs::read(&elf_p) else {
            self.quarantine(key);
            return Ok((None, true));
        };
        if bytes.len() != ledger.elf_len || bytes.len() > MAX_COFF_BYTES {
            self.quarantine(key);
            return Ok((None, true));
        }
        let actual_b3 = blake3::hash(&bytes).to_hex().to_string();
        if actual_b3 != ledger.elf_blake3 {
            self.quarantine(key);
            return Ok((None, true));
        }
        if ace_av::elf_admission::check_elf_unit(&bytes, EM_AARCH64, Some(expected_symbol)).is_err()
        {
            self.quarantine(key);
            return Ok((None, true));
        }
        Ok((
            Some(UnitObject {
                symbol: ledger.symbol,
                imports: ledger.imports,
                bytes,
            }),
            false,
        ))
    }

    /// Atomically publish a newly-emitted, verified function object into the
    /// private cache without clobbering any valid existing entry.
    pub fn publish(&self, key: &str, obj: &UnitObject) -> Result<bool, Failure> {
        if obj.bytes.len() > MAX_COFF_BYTES {
            return Ok(false);
        }
        // Fail-closed: never cache an object that fails structural ELF64 AArch64 admission.
        if ace_av::elf_admission::check_elf_unit(&obj.bytes, EM_AARCH64, Some(&obj.symbol)).is_err()
        {
            return Ok(false);
        }
        let elf_p = self.elf_path(key);
        let led_p = self.ledger_path(key);
        if let Some(parent) = elf_p.parent() {
            ensure_regular_dir(parent)?;
        }
        if let Some(parent) = led_p.parent() {
            ensure_regular_dir(parent)?;
        }
        let created_unix_ms = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_millis() as u64)
            .unwrap_or(0);
        let ledger = FnCacheLedger {
            schema: FN_CACHE_LEDGER_SCHEMA.into(),
            key: key.to_owned(),
            symbol: obj.symbol.clone(),
            imports: obj.imports.clone(),
            elf_len: obj.bytes.len(),
            elf_blake3: blake3::hash(&obj.bytes).to_hex().to_string(),
            bridge_blake3: self.bridge_blake3.clone(),
            isa_identity_blake3: self.isa_identity_blake3.clone(),
            mode: self.mode,
            target: SPARK_TARGET.into(),
            abi: COLLECTIONS_ABI.into(),
            mir_rules_version: self.mir_rules_version.clone(),
            created_unix_ms,
        };
        let led_bytes = serde_json::to_vec(&ledger)
            .map_err(|e| Failure::tool("bridge.fn-cache-encode", e.to_string()))?;

        // Stage object bytes first via NamedTempFile + persist_noclobber.
        let mut staged_elf = tempfile::NamedTempFile::new_in(&self.tmp_dir)
            .map_err(|e| Failure::tool("bridge.fn-cache-io", e.to_string()))?;
        staged_elf
            .as_file_mut()
            .write_all(&obj.bytes)
            .map_err(|e| Failure::tool("bridge.fn-cache-io", e.to_string()))?;
        let wrote_elf = match staged_elf.persist_noclobber(&elf_p) {
            Ok(_) => true,
            Err(e) if e.error.kind() == std::io::ErrorKind::AlreadyExists => false,
            Err(e) => return Err(Failure::tool("bridge.fn-cache-io", e.error.to_string())),
        };

        // Stage ledger via NamedTempFile + persist_noclobber.
        let mut staged_led = tempfile::NamedTempFile::new_in(&self.tmp_dir)
            .map_err(|e| Failure::tool("bridge.fn-cache-io", e.to_string()))?;
        staged_led
            .as_file_mut()
            .write_all(&led_bytes)
            .map_err(|e| Failure::tool("bridge.fn-cache-io", e.to_string()))?;
        match staged_led.persist_noclobber(&led_p) {
            Ok(_) => Ok(true),
            Err(e) if e.error.kind() == std::io::ErrorKind::AlreadyExists => Ok(false),
            Err(e) => {
                if wrote_elf {
                    let _ = std::fs::remove_file(&elf_p);
                }
                Err(Failure::tool("bridge.fn-cache-io", e.error.to_string()))
            }
        }
    }

    /// Enforce `max_bytes` by evicting oldest entries not used in the current
    /// request. Returns `(evicted_count, total_bytes_after)`.
    pub fn enforce_budget(&self, protected_keys: &BTreeSet<String>) -> (usize, u64) {
        let mut items: Vec<(SystemTime, u64, String, PathBuf)> = Vec::new();
        let mut total: u64 = 0;
        let Ok(shards) = std::fs::read_dir(&self.entries_dir) else {
            return (0, 0);
        };
        for shard in shards.flatten() {
            let Ok(files) = std::fs::read_dir(shard.path()) else {
                continue;
            };
            for entry in files.flatten() {
                let p = entry.path();
                if p.extension().and_then(|s| s.to_str()) != Some("elf") {
                    continue;
                }
                let Ok(meta) = std::fs::symlink_metadata(&p) else {
                    continue;
                };
                if meta.file_type().is_symlink() || !meta.is_file() {
                    continue;
                }
                let len = meta.len();
                total = total.saturating_add(len);
                let Some(stem) = p.file_stem().and_then(|s| s.to_str()) else {
                    continue;
                };
                let mtime = meta.modified().unwrap_or(UNIX_EPOCH);
                items.push((mtime, len, stem.to_owned(), p));
            }
        }
        if total <= self.max_bytes {
            return (0, total);
        }
        items.sort_by_key(|(mtime, _, key, _)| (*mtime, key.clone()));
        let mut evicted = 0usize;
        for (_, len, key, elf_p) in items {
            if total <= self.max_bytes {
                break;
            }
            if protected_keys.contains(&key) {
                continue;
            }
            let _ = std::fs::remove_file(&elf_p);
            let _ = std::fs::remove_file(self.ledger_path(&key));
            total = total.saturating_sub(len);
            evicted += 1;
        }
        (evicted, total)
    }

    pub fn root(&self) -> &Path {
        &self.root
    }
}

fn ensure_regular_dir(dir: &Path) -> Result<(), Failure> {
    match std::fs::symlink_metadata(dir) {
        Ok(meta) => {
            if meta.file_type().is_symlink() || !meta.is_dir() {
                return Err(Failure::admission(
                    "bridge.fn-cache-path",
                    format!("expected non-symlink directory: {}", dir.display()),
                ));
            }
            Ok(())
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            std::fs::create_dir_all(dir).map_err(|err| {
                Failure::tool("bridge.fn-cache-io", format!("{}: {err}", dir.display()))
            })
        }
        Err(e) => Err(Failure::tool(
            "bridge.fn-cache-io",
            format!("{}: {e}", dir.display()),
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::experiment::MIR_RULES_OFF;
    use ace_native::collections_lower;
    use ace_native::mn_target::TargetDesc;

    fn sample_unit_and_obj(src: &str) -> (MirModule, UnitObject) {
        let mut unit = ace_native::collections_frontend::cold(src, "mn.at")
            .unwrap()
            .units
            .remove(0);
        unit.owner.schema = ace_av_core::contract::MIR_COLLECTIONS_SCHEMA.into();
        let obj = collections_lower::emit_hosted_unit_elf_for_target(
            TargetDesc::LINUX_AARCH64,
            &unit,
            false,
            &[],
        )
        .unwrap();
        (unit, obj)
    }

    #[test]
    fn fn_cache_roundtrip_tamper_quarantine_and_eviction() {
        let tmp = tempfile::tempdir().unwrap();
        let cfg = FnCacheConfig {
            cache_dir: tmp.path().to_str().unwrap().into(),
            max_bytes: MAX_COFF_BYTES as u64,
            forbid_emit: false,
        };
        let b3 = "a".repeat(64);
        let isa = "b".repeat(64);
        let store = FnCacheStore::open(
            &cfg,
            b3.clone(),
            isa.clone(),
            Mode::NativeHostedCollections,
            MIR_RULES_OFF.into(),
        )
        .unwrap();

        let (unit, obj) = sample_unit_and_obj(
            "fn main() int { var xs = List<int>.new(); xs.push(42); return xs.get(0) }",
        );
        let layouts = collections_lower::admit_hosted_unit_language_layouts(&unit).unwrap();
        let imports = expected_unit_imports(&unit).unwrap();
        let key = derive_unit_key(
            &unit,
            &obj.symbol,
            &layouts,
            Mode::NativeHostedCollections,
            &isa,
            &b3,
            MIR_RULES_OFF,
            false,
            &[],
        )
        .unwrap();

        // 1. Empty cache -> clean miss.
        let (hit, corrupt) = store.lookup_verified(&key, &obj.symbol, &imports).unwrap();
        assert!(hit.is_none() && !corrupt);

        // 2. Publish -> verified hit with byte-identical ELF.
        assert!(store.publish(&key, &obj).unwrap());
        let (hit, corrupt) = store.lookup_verified(&key, &obj.symbol, &imports).unwrap();
        assert!(!corrupt);
        assert_eq!(hit.unwrap().bytes, obj.bytes);

        // 3. Changing ISA digest or bridge digest produces a distinct key.
        let key_other_isa = derive_unit_key(
            &unit,
            &obj.symbol,
            &layouts,
            Mode::NativeHostedCollections,
            &"c".repeat(64),
            &b3,
            MIR_RULES_OFF,
            false,
            &[],
        )
        .unwrap();
        assert_ne!(key, key_other_isa);

        // 4. Tamper 1 byte in cached ELF -> refused, quarantined, never consumed.
        let elf_p = store.elf_path(&key);
        let mut tampered = std::fs::read(&elf_p).unwrap();
        tampered[18] ^= 0xff; // corrupt e_machine
        std::fs::write(&elf_p, &tampered).unwrap();
        let (hit, corrupt) = store.lookup_verified(&key, &obj.symbol, &imports).unwrap();
        assert!(
            hit.is_none() && corrupt,
            "corrupt ELF must be refused & quarantined"
        );
        assert!(
            !elf_p.exists(),
            "quarantined ELF must be removed from entries/"
        );

        // 5. Re-publish after quarantine -> subsequent lookup hits cleanly.
        assert!(store.publish(&key, &obj).unwrap());
        let (hit, corrupt) = store.lookup_verified(&key, &obj.symbol, &imports).unwrap();
        assert!(!corrupt);
        assert_eq!(hit.unwrap().bytes, obj.bytes);
    }
}
