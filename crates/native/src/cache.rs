//! A09'/A10' unit cache over the 783 ManagedStore (contract-decision §9):
//! independent producer namespace, LayoutData carrier only, payloads ≤
//! 256 KiB per store put (paged), envelope admission on restore — the
//! claimed identity must match the recomputed one, the content hash must
//! bind the exact bytes, and the bytes must BE a relocatable COFF. A hit
//! never re-trusts a stored "verified" flag; it re-admits from the bytes.

use crate::config::*;
use crate::fingerprint;
use crate::mn_target::TargetDesc;
use crate::symbols;
use crate::MnError;
use ace_artifacts::codec::ChunkKind;
use ace_artifacts::identity::QueryKey;
use ace_artifacts::store::{ManagedStore, PutRequest};
use ace_av_core::mir::{MirModule, OwnerScope};

/// Content hash used for artifact byte binding (blake3, hex — same
/// primitive family the 798 native admission uses).
pub fn content_hash(bytes: &[u8]) -> String {
    blake3::hash(bytes).to_hex().to_string()
}

/// The identity a COFF unit artifact claims (and restore re-checks).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CoffMeta {
    pub owner: OwnerScope,
    pub unit: String,
    pub symbol: String,
    pub fp: String,
    pub abi: String,
    pub target: String,
    pub flags: String,
    pub backend: String,
    pub runtime: String,
    pub mir_schema: String,
    pub mir_semantics: String,
}

impl CoffMeta {
    pub fn for_collections_unit(
        unit: &MirModule,
        fp: String,
        runtime: &crate::collections_runtime::Identity,
    ) -> Result<Self, MnError> {
        let layouts = crate::collections_lower::admit_layouts(unit)?;
        Self::collections_meta(unit, fp, runtime, &layouts)
    }
    pub(crate) fn for_checked_collections(
        checked: &crate::collections_lower::CheckedCollectionUnit,
        runtime: &crate::collections_runtime::Identity,
    ) -> Result<Self, MnError> {
        Self::collections_meta(
            checked.module(),
            crate::fingerprint::checked_collection_fp(checked)?,
            runtime,
            checked.layouts(),
        )
    }
    fn collections_meta(
        unit: &MirModule,
        fp: String,
        runtime: &crate::collections_runtime::Identity,
        layouts: &[crate::collections_layout::Descriptor],
    ) -> Result<Self, MnError> {
        if runtime.abi != crate::collections_runtime::ABI {
            return Err(MnError::Admit(
                "runtime-abi",
                "collections runtime ABI mismatch".into(),
            ));
        }
        let mut meta = Self::base(unit, fp)?;
        meta.abi = crate::collections_lower::ABI.into();
        meta.backend = format!(
            "{};{};build={}",
            MN_BACKEND_TAG,
            crate::collections_layout::CODEGEN,
            crate::collections_layout::codegen_build()
        );
        meta.runtime = runtime.tag(&crate::collections_layout::closure_fingerprint(layouts));
        meta.mir_schema = ace_av_core::contract::MIR_COLLECTIONS_SCHEMA.into();
        Ok(meta)
    }
    /// PLAN-891: a typed unit's meta — the TYPED ABI/runtime tags and the
    /// typed symbol domain isolate cache keys and restore admission from
    /// the scalar generation completely.
    pub fn for_typed_unit(
        unit: &MirModule,
        fp: String,
        runtime: &crate::typed_runtime::Identity,
    ) -> Result<Self, MnError> {
        if runtime.abi != crate::typed_runtime::ABI {
            return Err(MnError::Admit(
                "runtime-abi",
                "typed runtime ABI mismatch".into(),
            ));
        }
        let f = unit.funcs.first().ok_or_else(|| {
            MnError::Unsupported("unit-shape", "typed unit has no function".into())
        })?;
        Ok(CoffMeta {
            owner: unit.owner.clone(),
            unit: f.name.clone(),
            symbol: symbols::typed_function_symbol(&unit.owner, &f.name),
            fp,
            abi: crate::config::TYPED_ABI.to_string(),
            target: MN_TARGET.to_string(),
            flags: MN_FLAGS.to_string(),
            backend: MN_BACKEND_TAG.to_string(),
            runtime: format!(
                "{};transport=mn891.typed.frames/v1;library={}",
                crate::config::TYPED_RUNTIME_TAG,
                runtime.content_hash
            ),
            mir_schema: MIR_SCHEMA_AXIS.to_string(),
            mir_semantics: MIR_SEMANTICS_AXIS.to_string(),
        })
    }

    /// PLAN-924: a closures unit's meta — the SEPARATE closure-family
    /// cell/codegen identities over the shared runtime library identity
    /// (mn.collections.runtime/4, whose content hash covers the embedded
    /// closure-environment surface). Cache keys and restore admission are
    /// isolated from both the collections and typed generations.
    pub fn for_closures_unit(
        unit: &MirModule,
        fp: String,
        runtime: &crate::collections_runtime::Identity,
    ) -> Result<Self, MnError> {
        Self::for_closures_unit_with(unit, fp, runtime, false)
    }

    /// PLAN-1170 (T-04): `language` admits the ordinary-language route's
    /// widened closures domain (container cells next to closures).
    pub fn for_closures_unit_with(
        unit: &MirModule,
        fp: String,
        runtime: &crate::collections_runtime::Identity,
        language: bool,
    ) -> Result<Self, MnError> {
        Self::for_closures_unit_with_platform(unit, fp, runtime, language, false)
    }

    /// PLAN-1147 T-02b (ruling 6a): `platform` admits the explicit
    /// authorized platform-call route on the ordinary package lane. The
    /// cache identity then carries the platform axis (see the driver), so a
    /// unit emitted with the shim calls never aliases the frozen object.
    pub fn for_closures_unit_with_platform(
        unit: &MirModule,
        fp: String,
        runtime: &crate::collections_runtime::Identity,
        language: bool,
        platform: bool,
    ) -> Result<Self, MnError> {
        if runtime.abi != crate::collections_runtime::ABI {
            return Err(MnError::Admit(
                "runtime-abi",
                "closures runtime ABI mismatch".into(),
            ));
        }
        let layouts = crate::closures_lower::admit_layouts_platform(unit, language, platform)?;
        let mut meta = Self::base(unit, fp)?;
        meta.abi = crate::closures_lower::ABI.into();
        meta.backend = format!(
            "{};{};build={}",
            MN_BACKEND_TAG,
            crate::closures_layout::CODEGEN,
            crate::closures_layout::codegen_build()
        );
        meta.runtime = runtime.tag(&crate::closures_layout::closure_fingerprint(&layouts));
        meta.mir_schema = ace_av_core::contract::MIR_CLOSURES_SCHEMA.into();
        Ok(meta)
    }

    pub fn for_unit(unit: &MirModule, fp: String) -> Result<Self, MnError> {
        if unit.profile == ace_av_core::contract::AV_COLLECTIONS_PROFILE {
            return Err(MnError::Unsupported(
                "runtime-identity",
                "collections cache requires source/build/content-bound runtime identity".into(),
            ));
        }
        Self::base(unit, fp)
    }
    fn base(unit: &MirModule, fp: String) -> Result<Self, MnError> {
        let f = &unit.funcs[0];
        Ok(CoffMeta {
            owner: unit.owner.clone(),
            unit: f.name.clone(),
            symbol: symbols::function_symbol(&unit.owner, &f.name),
            fp,
            abi: MN_ABI.to_string(),
            target: MN_TARGET.to_string(),
            flags: MN_FLAGS.to_string(),
            backend: MN_BACKEND_TAG.to_string(),
            runtime: MN_RUNTIME_TAG.to_string(),
            mir_schema: MIR_SCHEMA_AXIS.to_string(),
            mir_semantics: MIR_SEMANTICS_AXIS.to_string(),
        })
    }
}

/// PLAN-1040: which object format a unit artifact carries — the Windows
/// lane stays exactly the frozen `mn-coff 1` carrier; the Linux lane is
/// a separate `mn-elf 1` carrier with its own layer, schema and
/// structural admission (a COFF payload offered to an ELF slot fails on
/// magic and the reverse).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UnitFormat {
    Coff,
    Elf,
}

impl UnitFormat {
    fn layer(self) -> &'static ace_artifacts::schema::LayerSpec {
        match self {
            UnitFormat::Coff => &COFF_LAYER,
            UnitFormat::Elf => &crate::config::ELF_UNIT_LAYER,
        }
    }
    fn schema(self) -> &'static str {
        match self {
            UnitFormat::Coff => COFF_SCHEMA,
            UnitFormat::Elf => crate::config::ELF_UNIT_SCHEMA,
        }
    }
    fn carrier(self) -> &'static str {
        match self {
            UnitFormat::Coff => "mn-coff 1",
            UnitFormat::Elf => "mn-elf 1",
        }
    }
}

impl CoffMeta {
    /// PLAN-1040: the Linux-target twin of [`CoffMeta::for_unit`] — the
    /// same axes with the Linux target/ABI/runtime identity (never the
    /// Windows constants), so cache keys can never collide across targets.
    pub fn for_unit_elf(unit: &MirModule, fp: String) -> Result<Self, MnError> {
        Self::for_unit_elf_target(unit, fp, crate::mn_target::TargetDesc::LINUX_X86_64)
    }

    /// PLAN-1385: the A09-ELF unit meta of one unit under an explicit ELF
    /// target — the three target axes come from the description, so two
    /// targets' metas (and keys) differ even for the same unit and `fp`.
    /// A COFF target has no ELF lane. An identified-only target gets its
    /// meta (its identity exists) but neither stores nor restores: see
    /// [`admit_elf_unit_meta`].
    pub fn for_unit_elf_target(
        unit: &MirModule,
        fp: String,
        target: crate::mn_target::TargetDesc,
    ) -> Result<Self, MnError> {
        if target.object_format() != crate::mn_target::ObjectFormat::Elf {
            return Err(MnError::Unsupported(
                "target",
                format!(
                    "`{}` is a COFF target: it has no ELF unit meta",
                    target.triple()
                ),
            ));
        }
        let f = &unit.funcs[0];
        Ok(CoffMeta {
            owner: unit.owner.clone(),
            unit: f.name.clone(),
            symbol: symbols::function_symbol(&unit.owner, &f.name),
            fp,
            abi: target.abi_tag().to_string(),
            target: target.triple().to_string(),
            flags: MN_FLAGS.to_string(),
            backend: MN_BACKEND_TAG.to_string(),
            runtime: target.runtime_tag().to_string(),
            mir_schema: MIR_SCHEMA_AXIS.to_string(),
            mir_semantics: MIR_SEMANTICS_AXIS.to_string(),
        })
    }
}

/// PLAN-1385: settle a meta's three target axes against the ELF unit lane
/// BEFORE the store is read or written. The meta must name one admitted ELF
/// target exactly — triple, private ABI and runtime tag together (an
/// x86-64 triple carrying another target's tag is not a meta the lane
/// knows) — and that target's object emission must be delivered. The
/// expected machine is derived from this identity, never the payload.
pub fn admit_elf_unit_meta(meta: &CoffMeta) -> Result<(), MnError> {
    elf_unit_target(meta).map(|_| ())
}

fn elf_unit_target(meta: &CoffMeta) -> Result<TargetDesc, MnError> {
    use crate::mn_target::{ObjectFormat, TargetStage};
    let Some(target) = TargetDesc::ALL
        .into_iter()
        .find(|t| t.object_format() == ObjectFormat::Elf && meta.target == t.triple())
    else {
        return Err(MnError::Admit(
            "target",
            "elf unit cache accepts only the frozen Linux target meta".to_string(),
        ));
    };
    if meta.abi != target.abi_tag() || meta.runtime != target.runtime_tag() {
        return Err(MnError::Admit(
            "target",
            format!(
                "ELF unit meta axes do not name one admitted target: target `{}`, abi `{}`, \
                 runtime `{}`",
                meta.target, meta.abi, meta.runtime
            ),
        ));
    }
    match target.require(TargetStage::Objects) {
        Ok(()) => Ok(target),
        Err(MnError::Unsupported("target", why)) => {
            Err(MnError::Admit("target", format!("ELF unit cache: {why}")))
        }
        Err(other) => Err(other),
    }
}

/// A09' lookup key of one unit (all contract §9.2 axes).
pub fn coff_unit_key(meta: &CoffMeta) -> QueryKey {
    unit_key(meta, UnitFormat::Coff)
}

/// PLAN-1040: the A09-ELF lookup key (same axes, its own layer).
pub fn elf_unit_key(meta: &CoffMeta) -> QueryKey {
    unit_key(meta, UnitFormat::Elf)
}

fn unit_key(meta: &CoffMeta, format: UnitFormat) -> QueryKey {
    QueryKey::new(
        format.layer(),
        vec![
            ("producer".into(), PRODUCER_ID.into()),
            (
                "owner".into(),
                format!("{}|{}", meta.owner.schema, meta.owner.module),
            ),
            ("unit".into(), meta.unit.clone()),
            ("fp".into(), meta.fp.clone()),
            ("abi".into(), meta.abi.clone()),
            ("target".into(), meta.target.clone()),
            ("flags".into(), meta.flags.clone()),
            ("backend".into(), meta.backend.clone()),
            ("runtime".into(), meta.runtime.clone()),
            ("mir-schema".into(), meta.mir_schema.clone()),
            ("mir-semantics".into(), meta.mir_semantics.clone()),
        ],
    )
}

fn page_key(base: &QueryKey, page: u32) -> QueryKey {
    let mut comps = base.components.clone();
    comps.push(("page".into(), page.to_string()));
    QueryKey::new(&COFF_LAYER, comps)
}

fn page_key_in(base: &QueryKey, page: u32, format: UnitFormat) -> QueryKey {
    let mut comps = base.components.clone();
    comps.push(("page".into(), page.to_string()));
    QueryKey::new(format.layer(), comps)
}

fn collections_meta(meta: &CoffMeta) -> bool {
    meta.abi == crate::collections_lower::ABI
}
fn page_bytes(meta: &CoffMeta) -> usize {
    if collections_meta(meta) {
        PAGE_BYTES - 4096
    } else {
        PAGE_BYTES
    }
}

fn esc(s: &str) -> String {
    s.replace('\\', "\\\\")
        .replace('\n', "\\n")
        .replace('|', "\\p")
}

fn unesc(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut chars = s.chars();
    while let Some(c) = chars.next() {
        if c == '\\' {
            match chars.next() {
                Some('n') => out.push('\n'),
                Some('p') => out.push('|'),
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

fn header_lines(meta: &CoffMeta, sha: &str, len: usize, pages: usize) -> String {
    header_lines_for(meta, sha, len, pages, UnitFormat::Coff)
}

fn header_lines_for(
    meta: &CoffMeta,
    sha: &str,
    len: usize,
    pages: usize,
    format: UnitFormat,
) -> String {
    format!(
        "{}\nschema {}\nproducer {}\nowner {}|{}\nunit {}\nsymbol {}\nfp {}\nabi {}\ntarget {}\nflags {}\nbackend {}\nruntime {}\nmir-schema {}\nmir-semantics {}\nsha256 {}\nlen {}\npages {}\n",
        format.carrier(),
        format.schema(),
        PRODUCER_ID,
        esc(&meta.owner.schema),
        esc(&meta.owner.module),
        esc(&meta.unit),
        esc(&meta.symbol),
        meta.fp,
        meta.abi,
        meta.target,
        meta.flags,
        meta.backend,
        meta.runtime,
        meta.mir_schema,
        meta.mir_semantics,
        sha,
        len,
        pages,
    )
}

fn parse_header(bytes: &[u8]) -> Result<(Vec<(String, String)>, usize), MnError> {
    parse_header_for(bytes, UnitFormat::Coff)
}

fn parse_header_for(
    bytes: &[u8],
    format: UnitFormat,
) -> Result<(Vec<(String, String)>, usize), MnError> {
    let tag: &[u8] = match format {
        UnitFormat::Coff => b"mn-coff 1\n",
        UnitFormat::Elf => b"mn-elf 1\n",
    };
    let Some(rest) = bytes.strip_prefix(tag) else {
        return Err(MnError::Admit(
            "envelope",
            format!(
                "payload is not an {} envelope",
                String::from_utf8_lossy(tag).trim()
            ),
        ));
    };
    // The header block ends at the first empty line ("\n\n").
    let mut header_end = None;
    for i in 0..rest.len().saturating_sub(1) {
        if rest[i] == b'\n' && rest[i + 1] == b'\n' {
            header_end = Some(i + 2);
            break;
        }
    }
    let header_end = header_end
        .ok_or_else(|| MnError::Admit("envelope", "mn-coff header is unterminated".to_string()))?;
    let text = std::str::from_utf8(&rest[..header_end])
        .map_err(|_| MnError::Admit("envelope", "mn-coff header is not UTF-8".to_string()))?;
    let mut fields = Vec::new();
    for line in text.lines() {
        if line.is_empty() {
            continue;
        }
        let Some((k, v)) = line.split_once(' ') else {
            return Err(MnError::Admit(
                "envelope",
                format!("malformed mn-coff header line `{line}`"),
            ));
        };
        fields.push((k.to_string(), v.to_string()));
    }
    Ok((fields, header_end + tag.len()))
}

fn field<'a>(fields: &'a [(String, String)], k: &str) -> Result<&'a str, MnError> {
    fields
        .iter()
        .find(|(fk, _)| fk == k)
        .map(|(_, v)| v.as_str())
        .ok_or_else(|| MnError::Admit("envelope", format!("missing `{k}`")))
}

/// Persist one unit's COFF (paged: every store put carries ≤ `PAGE_BYTES`
/// of payload). Returns `(page-0 artifact id, extra page ids)` — the
/// manifest references page 0 and carries the extras for restore.
pub fn put_unit_coff(
    store: &ManagedStore,
    project: Option<&str>,
    meta: &CoffMeta,
    coff: &[u8],
) -> Result<(String, Vec<String>), MnError> {
    if coff.len() > MAX_COFF_BYTES {
        return Err(MnError::Resource(
            "object-size",
            format!("COFF for `{}` exceeds the frozen cap", meta.unit),
        ));
    }
    let sha = content_hash(coff);
    let page_bytes = page_bytes(meta);
    let pages = coff.len().div_ceil(page_bytes).max(1);
    let key = coff_unit_key(meta);
    let header = header_lines(meta, &sha, coff.len(), pages);
    if collections_meta(meta) && header.len() + 1 > 4096 {
        return Err(MnError::Resource(
            "coff-header",
            "collections COFF header exceeds reserved page space".into(),
        ));
    }
    let mut first_id = None;
    let mut extra_ids = Vec::new();
    for i in 0..pages {
        let chunk = &coff[i * page_bytes..((i + 1) * page_bytes).min(coff.len())];
        let payload = if i == 0 {
            let mut p = header.clone().into_bytes();
            p.push(b'\n'); // empty line: header/body separator
            p.extend_from_slice(chunk);
            p
        } else {
            chunk.to_vec()
        };
        // Page 0 lives under the base key; further pages under derived
        // keys — the restore path recomputes both from the meta.
        let k = if i == 0 {
            key.clone()
        } else {
            page_key(&key, i as u32)
        };
        let art = store
            .put_artifact(PutRequest {
                layer: COFF_LAYER.id,
                key: k,
                kind: ChunkKind::LayoutData,
                payload,
                edges: vec![],
                project: project.map(|s| s.to_string()),
            })
            .map_err(|e| MnError::Infra(format!("store put: {e}")))?;
        if i == 0 {
            first_id = Some(art);
        } else {
            extra_ids.push(art);
        }
    }
    Ok((first_id.expect("pages >= 1"), extra_ids))
}

/// Restore one unit's COFF by its base key. `None` on a clean miss; a
/// present-but-wrong artifact is a controlled admission rejection.
pub fn get_unit_coff(store: &ManagedStore, meta: &CoffMeta) -> Result<Option<Vec<u8>>, MnError> {
    Ok(get_unit_coff_with_id(store, meta)?.map(|(_, bytes)| bytes))
}

/// Return the identity from the same admitted read as the bytes. Consumers
/// must not reopen a hit merely to recover its identity (and risk binding a
/// different concurrent lookup to these bytes).
pub fn get_unit_coff_with_id(
    store: &ManagedStore,
    meta: &CoffMeta,
) -> Result<Option<(String, Vec<u8>)>, MnError> {
    let key = coff_unit_key(meta);
    let Some(first) = (if collections_meta(meta) {
        store.get_artifact_bounded(
            COFF_LAYER.id,
            &key,
            (PAGE_BYTES + ace_artifacts::codec::CHUNK_HEADER_LEN) as u64,
        )
    } else {
        store.get_artifact(COFF_LAYER.id, &key)
    })
    .map_err(|e| MnError::Infra(format!("store get: {e}")))?
    else {
        return Ok(None);
    };
    let bytes = admit_payload(meta, &first.payload, &key, store)?;
    Ok(Some((first.artifact_id, bytes)))
}

/// Restore by artifact id (manifest path) with the same admission.
pub fn get_unit_coff_by_id(
    store: &ManagedStore,
    meta: &CoffMeta,
    artifact_id: &str,
) -> Result<Vec<u8>, MnError> {
    if collections_meta(meta) {
        let art = crate::collections_artifacts::read_page(store, artifact_id, PAGE_BYTES)?;
        return admit_payload(meta, &art.payload, &coff_unit_key(meta), store);
    }
    let Some(art) = store
        .get_artifact_by_id(artifact_id)
        .map_err(|e| MnError::Infra(format!("store get-by-id: {e}")))?
    else {
        return Err(MnError::Admit(
            "address",
            format!("manifest references missing artifact {artifact_id}"),
        ));
    };
    let key = coff_unit_key(meta);
    admit_payload(meta, &art.payload, &key, store)
}

/// PLAN-1040: store one unit's ELF64 object under the A09-ELF layer
/// (`mn-elf 1` carrier; same paging discipline as the COFF lane).
pub fn put_unit_elf(
    store: &ManagedStore,
    project: Option<&str>,
    meta: &CoffMeta,
    elf: &[u8],
) -> Result<(String, Vec<String>), MnError> {
    if elf.len() > MAX_COFF_BYTES {
        return Err(MnError::Resource(
            "object-size",
            format!("ELF for `{}` exceeds the frozen cap", meta.unit),
        ));
    }
    let target = elf_unit_target(meta)?;
    // Keep the original x86 pollution-control contract (store now,
    // reject on restore). The new ARM lane also checks before publication.
    if target == TargetDesc::LINUX_AARCH64 {
        ace_av::elf_admission::check_elf_unit(elf, target.elf_machine(), Some(&meta.symbol))
            .map_err(|e| MnError::Admit("elf", e.to_string()))?;
    }
    let sha = content_hash(elf);
    let pages = elf.len().div_ceil(PAGE_BYTES).max(1);
    let key = elf_unit_key(meta);
    let header = header_lines_for(meta, &sha, elf.len(), pages, UnitFormat::Elf);
    let mut first_id = None;
    let mut extra_ids = Vec::new();
    for i in 0..pages {
        let chunk = &elf[i * PAGE_BYTES..((i + 1) * PAGE_BYTES).min(elf.len())];
        let payload = if i == 0 {
            let mut p = header.clone().into_bytes();
            p.push(b'\n');
            p.extend_from_slice(chunk);
            p
        } else {
            chunk.to_vec()
        };
        let k = if i == 0 {
            key.clone()
        } else {
            page_key_in(&key, i as u32, UnitFormat::Elf)
        };
        let art = store
            .put_artifact(PutRequest {
                layer: UnitFormat::Elf.layer().id,
                key: k,
                kind: ChunkKind::LayoutData,
                payload,
                edges: vec![],
                project: project.map(|s| s.to_string()),
            })
            .map_err(|e| MnError::Infra(format!("store put: {e}")))?;
        if i == 0 {
            first_id = Some(art);
        } else {
            extra_ids.push(art);
        }
    }
    Ok((first_id.expect("pages >= 1"), extra_ids))
}

/// PLAN-1040: restore one unit's ELF64 object by its base key — `None` on
/// a clean miss; a present-but-wrong artifact is a controlled rejection
/// (identity axes + sha/len bind + structural ELF admission).
pub fn get_unit_elf(store: &ManagedStore, meta: &CoffMeta) -> Result<Option<Vec<u8>>, MnError> {
    admit_elf_unit_meta(meta)?;
    let key = elf_unit_key(meta);
    let Some(first) = store
        .get_artifact(UnitFormat::Elf.layer().id, &key)
        .map_err(|e| MnError::Infra(format!("store get: {e}")))?
    else {
        return Ok(None);
    };
    Ok(Some(admit_payload_for(
        meta,
        &first.payload,
        &key,
        store,
        UnitFormat::Elf,
    )?))
}

/// Required continuation pages for a re-admitted collections COFF. The old
/// manifest format is untouched; new closures pin the entire paged payload on
/// hits as well as misses, so GC cannot collect a live continuation page.
pub fn unit_coff_page_ids(
    store: &ManagedStore,
    meta: &CoffMeta,
    len: usize,
) -> Result<Vec<String>, MnError> {
    if len == 0 || len > MAX_COFF_BYTES {
        return Err(MnError::Admit(
            "coff-size",
            "invalid COFF page length".into(),
        ));
    }
    let key = coff_unit_key(meta);
    let mut ids = Vec::new();
    for page in 1..len.div_ceil(page_bytes(meta)) {
        let art = store
            .get_artifact_bounded(
                COFF_LAYER.id,
                &page_key(&key, page as u32),
                (PAGE_BYTES + ace_artifacts::codec::CHUNK_HEADER_LEN) as u64,
            )
            .map_err(|e| MnError::Infra(format!("COFF page index: {e}")))?
            .ok_or_else(|| MnError::Admit("coff-page", "required COFF page missing".into()))?;
        ids.push(art.artifact_id);
    }
    Ok(ids)
}

fn admit_payload(
    meta: &CoffMeta,
    payload: &[u8],
    key: &QueryKey,
    store: &ManagedStore,
) -> Result<Vec<u8>, MnError> {
    admit_payload_for(meta, payload, key, store, UnitFormat::Coff)
}

fn admit_payload_for(
    meta: &CoffMeta,
    payload: &[u8],
    key: &QueryKey,
    store: &ManagedStore,
    format: UnitFormat,
) -> Result<Vec<u8>, MnError> {
    let (fields, body_start) = parse_header_for(payload, format)?;
    let expect = |k: &'static str, want: &str| -> Result<(), MnError> {
        let got = field(&fields, k)?;
        if got != want {
            return Err(MnError::Admit(
                k,
                format!("artifact claims `{k}={got}`, expected `{want}`"),
            ));
        }
        Ok(())
    };
    expect("schema", format.schema())?;
    expect("producer", PRODUCER_ID)?;
    expect(
        "owner",
        &format!("{}|{}", esc(&meta.owner.schema), esc(&meta.owner.module)),
    )?;
    expect("unit", &esc(&meta.unit))?;
    expect("symbol", &esc(&meta.symbol))?;
    expect("fp", &meta.fp)?;
    expect("abi", &meta.abi)?;
    expect("target", &meta.target)?;
    expect("flags", &meta.flags)?;
    expect("backend", &meta.backend)?;
    expect("runtime", &meta.runtime)?;
    expect("mir-schema", &meta.mir_schema)?;
    expect("mir-semantics", &meta.mir_semantics)?;
    // The symbol claim must equal the recomputed logical symbol — a
    // self-consistent wrong-address artifact still fails here. PLAN-891:
    // typed units live in the isolated `ac9.` domain.
    let recomputed = if meta.abi == crate::config::TYPED_ABI {
        symbols::typed_function_symbol(&meta.owner, &meta.unit)
    } else {
        symbols::function_symbol(&meta.owner, &meta.unit)
    };
    if recomputed != meta.symbol {
        return Err(MnError::Admit(
            "address",
            format!(
                "meta symbol `{}` is not the logical symbol `{recomputed}`",
                meta.symbol
            ),
        ));
    }
    let pages: usize = field(&fields, "pages")?
        .parse()
        .map_err(|_| MnError::Admit("envelope", "bad pages count".into()))?;
    let len: usize = field(&fields, "len")?
        .parse()
        .map_err(|_| MnError::Admit("envelope", "bad len".into()))?;
    let sha = field(&fields, "sha256")?.to_string();
    let bounded = collections_meta(meta);
    let page_bytes = page_bytes(meta);
    if bounded
        && (len == 0
            || len > MAX_COFF_BYTES
            || pages != len.div_ceil(page_bytes)
            || payload.len() - body_start != len.min(page_bytes))
    {
        return Err(MnError::Admit(
            "coff-pages",
            "invalid bounded COFF length/page count".into(),
        ));
    }
    let mut body = payload[body_start..].to_vec();
    for i in 1..pages {
        let pk = page_key_in(key, i as u32, format);
        let Some(page) = (if bounded {
            store.get_artifact_bounded(
                format.layer().id,
                &pk,
                (PAGE_BYTES + ace_artifacts::codec::CHUNK_HEADER_LEN) as u64,
            )
        } else {
            store.get_artifact(format.layer().id, &pk)
        })
        .map_err(|e| MnError::Infra(format!("store get page {i}: {e}")))?
        else {
            return Err(MnError::Admit(
                "address",
                format!("page {i} of `{}` is missing", meta.unit),
            ));
        };
        if bounded
            && (page.kind != ChunkKind::LayoutData
                || page.payload.len() != (len - i * page_bytes).min(page_bytes))
        {
            return Err(MnError::Admit(
                "coff-pages",
                "continuation carrier/length mismatch".into(),
            ));
        }
        body.extend_from_slice(&page.payload);
    }
    if body.len() != len {
        return Err(MnError::Admit(
            "len",
            format!(
                "restored object is {} bytes, header claims {len}",
                body.len()
            ),
        ));
    }
    let actual = content_hash(&body);
    if actual != sha {
        return Err(MnError::Admit(
            "sha256",
            format!("restored object hashes to {actual}, header claims {sha}"),
        ));
    }
    // Structural relocatable admission: the delivered COFF checker for
    // the Windows carrier, the PLAN-1040 ELF checker for the Linux one
    // (a COFF payload offered to an ELF slot fails on magic, and the
    // reverse).
    match format {
        UnitFormat::Coff => {
            ace_av::coff_admission::check_coff_relocatable(&body)
                .map_err(|e| MnError::Admit("coff", e.to_string()))?;
        }
        UnitFormat::Elf => {
            let target = elf_unit_target(meta)?;
            ace_av::elf_admission::check_elf_unit(&body, target.elf_machine(), Some(&meta.symbol))
                .map_err(|e| MnError::Admit("elf", e.to_string()))?;
        }
    }
    Ok(body)
}

// ---- A10' link manifest ---------------------------------------------------

#[derive(Clone, Debug)]
pub struct LinkUnitEntry {
    pub meta: CoffMeta,
    pub sha256: String,
    pub len: usize,
    pub artifact_id: String,
    pub extra_page_ids: Vec<String>,
}

#[derive(Clone, Debug)]
pub struct LinkManifest {
    pub owner: OwnerScope,
    pub entry: String,
    pub entry_symbol: String,
    pub abi: String,
    pub target: String,
    pub units: Vec<LinkUnitEntry>,
    pub lld_sha: String,
    pub sdk_tag: String,
    pub kernel32_sha: String,
    pub trace_lib_sha: Option<String>,
    /// PLAN-870: the text runtime library's file identity — present ONLY
    /// when the link carried it (conditional axis: scalar/data manifests
    /// render and key byte-identically to the pre-870 surface).
    pub text_lib_sha: Option<String>,
}

impl LinkManifest {
    pub fn render(&self) -> String {
        let mut s = format!(
            "mn-link 1\nschema {}\nproducer {}\nowner {}|{}\nentry {}\nentry-symbol {}\nabi {}\ntarget {}\nunits {}\n",
            LINK_SCHEMA,
            PRODUCER_ID,
            esc(&self.owner.schema),
            esc(&self.owner.module),
            esc(&self.entry),
            esc(&self.entry_symbol),
            self.abi,
            self.target,
            self.units.len(),
        );
        let mut units = self.units.clone();
        units.sort_by(|a, b| a.meta.unit.cmp(&b.meta.unit));
        for u in &units {
            s.push_str(&format!(
                "unit {} {} {} {} {} {}\n",
                esc(&u.meta.unit),
                esc(&u.meta.symbol),
                u.meta.fp,
                u.sha256,
                u.len,
                u.artifact_id
            ));
            for (i, pid) in u.extra_page_ids.iter().enumerate() {
                s.push_str(&format!("upage {} {} {}\n", esc(&u.meta.unit), i + 1, pid));
            }
        }
        s.push_str(&format!(
            "link lld {}\nlink sdk {}\nlink kernel32 {}\nlink tracelib {}\n",
            self.lld_sha,
            esc(&self.sdk_tag),
            self.kernel32_sha,
            self.trace_lib_sha.clone().unwrap_or_else(|| "none".into())
        ));
        s
    }

    pub fn fingerprint(&self) -> String {
        format!(
            "{:016x}",
            ace_av_core::contract::fnv1a64(self.render().as_bytes())
        )
    }

    pub fn key(&self) -> QueryKey {
        let mut units = self.units.clone();
        units.sort_by(|a, b| a.meta.unit.cmp(&b.meta.unit));
        let mut key = QueryKey::new(
            &LINK_LAYER,
            vec![
                ("producer".into(), PRODUCER_ID.into()),
                (
                    "owner".into(),
                    format!("{}|{}", self.owner.schema, self.owner.module),
                ),
                ("entry".into(), self.entry.clone()),
                (
                    "unit-fps".into(),
                    units
                        .iter()
                        .map(|u| format!("{}:{}", u.meta.unit, u.meta.fp))
                        .collect::<Vec<_>>()
                        .join(","),
                ),
                (
                    "link-inputs".into(),
                    format!(
                        "{},{},{},{}",
                        self.lld_sha,
                        self.sdk_tag,
                        self.kernel32_sha,
                        self.trace_lib_sha.clone().unwrap_or_else(|| "none".into())
                    ),
                ),
                ("abi".into(), self.abi.clone()),
                ("entry-symbol".into(), self.entry_symbol.clone()),
            ],
        );
        if let Some(t) = &self.text_lib_sha {
            key.components.push(("textlib".into(), t.clone()));
        }
        key
    }
}

/// Persist a link manifest; returns its artifact id.
pub fn put_link_manifest(
    store: &ManagedStore,
    project: Option<&str>,
    man: &LinkManifest,
) -> Result<String, MnError> {
    if man.render().len() > METADATA_CAP {
        return Err(MnError::Resource(
            "metadata-size",
            format!("link manifest render is {} bytes", man.render().len()),
        ));
    }
    let edges: Vec<(String, ace_artifacts::identity::RefKind)> = man
        .units
        .iter()
        .flat_map(|u| {
            std::iter::once(u.artifact_id.clone())
                .chain(u.extra_page_ids.iter().cloned())
                .map(|id| (id, ace_artifacts::identity::RefKind::RequiredData))
        })
        .collect();
    store
        .put_artifact(PutRequest {
            layer: LINK_LAYER.id,
            key: man.key(),
            kind: ChunkKind::LayoutData,
            payload: man.render().into_bytes(),
            edges,
            project: project.map(|s| s.to_string()),
        })
        .map_err(|e| MnError::Infra(format!("store put manifest: {e}")))
}

/// Fetch a link manifest by its key; `None` on a clean miss.
pub fn get_link_manifest(
    store: &ManagedStore,
    key: &QueryKey,
) -> Result<Option<LinkManifest>, MnError> {
    let Some(art) = store
        .get_artifact(LINK_LAYER.id, key)
        .map_err(|e| MnError::Infra(format!("store get manifest: {e}")))?
    else {
        return Ok(None);
    };
    parse_link_manifest(&art.payload).map(Some)
}

/// Fetch + admit by key using the recomputed identity axes.
pub fn get_link_manifest_for(
    store: &ManagedStore,
    owner: &OwnerScope,
    entry: &str,
    unit_fps: &[(String, String)],
    link_inputs: &str,
    text_lib_sha: Option<&str>,
) -> Result<Option<LinkManifest>, MnError> {
    let mut sorted: Vec<_> = unit_fps.to_vec();
    sorted.sort_by(|a, b| a.0.cmp(&b.0));
    let mut key = QueryKey::new(
        &LINK_LAYER,
        vec![
            ("producer".into(), PRODUCER_ID.into()),
            ("owner".into(), format!("{}|{}", owner.schema, owner.module)),
            ("entry".into(), entry.to_string()),
            (
                "unit-fps".into(),
                sorted
                    .iter()
                    .map(|(u, f)| format!("{u}:{f}"))
                    .collect::<Vec<_>>()
                    .join(","),
            ),
            ("link-inputs".into(), link_inputs.to_string()),
            ("abi".into(), MN_ABI.into()),
            ("entry-symbol".into(), START_SYMBOL.into()),
        ],
    );
    if let Some(t) = text_lib_sha {
        key.components.push(("textlib".into(), t.to_string()));
    }
    let Some(man) = get_link_manifest(store, &key)? else {
        return Ok(None);
    };
    // Admission: the stored render must bind to the recomputed axes.
    if man.owner != *owner || man.entry != entry || man.abi != MN_ABI || man.target != MN_TARGET {
        return Err(MnError::Admit(
            "manifest",
            "stored manifest identity does not match the recomputed axes".to_string(),
        ));
    }
    Ok(Some(man))
}

pub fn parse_link_manifest(bytes: &[u8]) -> Result<LinkManifest, MnError> {
    let text = std::str::from_utf8(bytes)
        .map_err(|_| MnError::Admit("manifest", "manifest is not UTF-8".to_string()))?;
    let mut lines = text.lines();
    let first = lines
        .next()
        .ok_or_else(|| MnError::Admit("manifest", "empty manifest".into()))?;
    if first != "mn-link 1" {
        return Err(MnError::Admit(
            "manifest",
            format!("unknown manifest version line `{first}`"),
        ));
    }
    let mut owner_schema = String::new();
    let mut owner_module = String::new();
    let mut entry = String::new();
    let mut entry_symbol = String::new();
    let mut abi = String::new();
    let mut target = String::new();
    let mut n_units = 0usize;
    let mut lld_sha = String::new();
    let mut sdk_tag = String::new();
    let mut kernel32_sha = String::new();
    let mut trace_lib_sha = None;
    let mut text_lib_sha = None;
    let mut units: Vec<LinkUnitEntry> = Vec::new();
    let mut cur: Option<LinkUnitEntry> = None;
    for line in lines {
        let Some((k, v)) = line.split_once(' ') else {
            return Err(MnError::Admit(
                "manifest",
                format!("malformed line `{line}`"),
            ));
        };
        match k {
            "schema" => {
                if v != LINK_SCHEMA {
                    return Err(MnError::Admit("manifest", format!("schema `{v}`")));
                }
            }
            "producer" => {
                if v != PRODUCER_ID {
                    return Err(MnError::Admit("manifest", format!("producer `{v}`")));
                }
            }
            "owner" => {
                let Some((s, m)) = v.split_once('|') else {
                    return Err(MnError::Admit("manifest", "bad owner".into()));
                };
                owner_schema = unesc(s);
                owner_module = unesc(m);
            }
            "entry" => entry = unesc(v),
            "entry-symbol" => entry_symbol = unesc(v),
            "abi" => abi = v.to_string(),
            "target" => target = v.to_string(),
            "units" => {
                n_units = v
                    .parse()
                    .map_err(|_| MnError::Admit("manifest", "bad units count".into()))?
            }
            "unit" => {
                let parts: Vec<&str> = v.split(' ').collect();
                if parts.len() != 6 {
                    return Err(MnError::Admit("manifest", format!("bad unit line `{v}`")));
                }
                if let Some(prev) = cur.take() {
                    units.push(prev);
                }
                cur = Some(LinkUnitEntry {
                    meta: CoffMeta {
                        owner: OwnerScope {
                            schema: owner_schema.clone(),
                            module: owner_module.clone(),
                        },
                        unit: unesc(parts[0]),
                        symbol: unesc(parts[1]),
                        fp: parts[2].to_string(),
                        abi: abi.clone(),
                        target: target.clone(),
                        flags: MN_FLAGS.to_string(),
                        backend: MN_BACKEND_TAG.to_string(),
                        runtime: MN_RUNTIME_TAG.to_string(),
                        mir_schema: MIR_SCHEMA_AXIS.to_string(),
                        mir_semantics: MIR_SEMANTICS_AXIS.to_string(),
                    },
                    sha256: parts[3].to_string(),
                    len: parts[4]
                        .parse()
                        .map_err(|_| MnError::Admit("manifest", "bad unit len".into()))?,
                    artifact_id: parts[5].to_string(),
                    extra_page_ids: Vec::new(),
                });
            }
            "upage" => {
                let parts: Vec<&str> = v.split(' ').collect();
                if parts.len() != 3 {
                    return Err(MnError::Admit("manifest", format!("bad upage line `{v}`")));
                }
                let Some(u) = cur.as_mut() else {
                    return Err(MnError::Admit("manifest", "upage before unit".into()));
                };
                if u.meta.unit != unesc(parts[0]) {
                    return Err(MnError::Admit("manifest", "upage unit mismatch".into()));
                }
                u.extra_page_ids.push(parts[2].to_string());
            }
            "link" => {
                let Some((lk, lv)) = v.split_once(' ') else {
                    return Err(MnError::Admit("manifest", format!("bad link line `{v}`")));
                };
                match lk {
                    "lld" => lld_sha = lv.to_string(),
                    "sdk" => sdk_tag = unesc(lv),
                    "kernel32" => kernel32_sha = lv.to_string(),
                    "tracelib" => trace_lib_sha = (lv != "none").then(|| lv.to_string()),
                    "textlib" => text_lib_sha = Some(lv.to_string()),
                    other => {
                        return Err(MnError::Admit(
                            "manifest",
                            format!("unknown link input `{other}`"),
                        ))
                    }
                }
            }
            other => {
                return Err(MnError::Admit(
                    "manifest",
                    format!("unknown manifest key `{other}`"),
                ))
            }
        }
    }
    if let Some(prev) = cur.take() {
        units.push(prev);
    }
    if units.len() != n_units {
        return Err(MnError::Admit(
            "manifest",
            format!("manifest lists {n_units} units but carries {}", units.len()),
        ));
    }
    Ok(LinkManifest {
        owner: OwnerScope {
            schema: owner_schema,
            module: owner_module,
        },
        entry,
        entry_symbol,
        abi,
        target,
        units,
        lld_sha,
        sdk_tag,
        kernel32_sha,
        trace_lib_sha,
        text_lib_sha,
    })
}

/// Fingerprint helper for driver-side unit collection.
pub fn unit_fp(unit: &MirModule) -> String {
    fingerprint::unit_fingerprint(unit).expect("verified unit renders")
}

/// PLAN-1163 (T-03): the profile-aware unit fingerprint. Closures-family
/// units (the ordinary-language lane's modules and the numeric source
/// surface) identity on their ABC wire bytes — the same rule
/// `collect_objects` applies — because the generic render rejects the
/// console host declarations the language lane now carries. Every other
/// profile keeps the frozen render.
pub fn unit_fp_for(unit: &MirModule) -> String {
    if unit.profile == ace_av_core::contract::AV_CLOSURES_PROFILE {
        crate::closures_layout::unit_fp(unit).expect("verified closures unit encodes")
    } else {
        unit_fp(unit)
    }
}

// ---------------------------------------------------------------------------
// PLAN-1017 A17: the source→manifest memo
// ---------------------------------------------------------------------------

/// The pipeline identity the memo keys on: every axis that can change
/// what a source compiles to (or lowers/emits to) without changing the
/// source bytes themselves. A semantic pipeline change bumps one of these
/// constants and re-keys the memo layer wholesale (the CTE engine
/// identity's re-keying discipline).
pub fn source_memo_pipeline_id() -> String {
    format!(
        "{MN_ABI}|{MN_TARGET}|{MN_FLAGS}|{MN_BACKEND_TAG}|{MIR_SCHEMA_AXIS}|{MIR_SEMANTICS_AXIS}"
    )
}

/// Unambiguous caps join (length-prefixed) — a capability name can never
/// inject a separator collision.
fn caps_key(caps: &[String]) -> String {
    caps.iter()
        .map(|c| format!("{}:{}", c.len(), c))
        .collect::<Vec<_>>()
        .join(",")
}

pub fn source_memo_key(src_sha: &str, entry: &str, caps: &[String]) -> QueryKey {
    QueryKey::new(
        &SOURCE_MEMO_LAYER,
        vec![
            ("producer".into(), PRODUCER_ID.into()),
            ("schema".into(), SOURCE_MEMO_SCHEMA.into()),
            ("src-sha256".into(), src_sha.to_string()),
            ("entry".into(), esc(entry)),
            ("caps".into(), esc(&caps_key(caps))),
            ("pipeline".into(), esc(&source_memo_pipeline_id())),
        ],
    )
}

/// Persist one memo. The required edge keeps the pointed manifest (and,
/// transitively, its units) live under the memo — GC cannot collect the
/// memo's target out from under it.
pub fn put_source_memo(
    store: &ManagedStore,
    project: Option<&str>,
    src_sha: &str,
    entry: &str,
    caps: &[String],
    manifest_artifact_id: &str,
) -> Result<String, MnError> {
    let payload = format!(
        "mn-source-memo 1\nschema {}\nproducer {}\nsrc-sha256 {}\nentry {}\ncaps {}\npipeline {}\nmanifest {}\n",
        SOURCE_MEMO_SCHEMA,
        PRODUCER_ID,
        src_sha,
        esc(entry),
        esc(&caps_key(caps)),
        esc(&source_memo_pipeline_id()),
        esc(manifest_artifact_id),
    );
    if payload.len() > METADATA_CAP {
        return Err(MnError::Resource(
            "metadata-size",
            format!("source memo render is {} bytes", payload.len()),
        ));
    }
    store
        .put_artifact(PutRequest {
            layer: SOURCE_MEMO_LAYER.id,
            key: source_memo_key(src_sha, entry, caps),
            kind: ChunkKind::LayoutData,
            payload: payload.into_bytes(),
            edges: vec![(
                manifest_artifact_id.to_string(),
                ace_artifacts::identity::RefKind::RequiredData,
            )],
            project: project.map(|s| s.to_string()),
        })
        .map_err(|e| MnError::Infra(format!("store put source memo: {e}")))
}

/// Fetch the memo for this exact compile-request identity. `None` on a
/// clean miss; a present-but-foreign/corrupt carrier (wrong axes, bad
/// shape) is also reported as `None` — the caller falls back to the full
/// pipeline, which is always correct on its own.
pub fn get_source_memo(
    store: &ManagedStore,
    src_sha: &str,
    entry: &str,
    caps: &[String],
) -> Result<Option<String>, MnError> {
    let Some(art) = store
        .get_artifact(SOURCE_MEMO_LAYER.id, &source_memo_key(src_sha, entry, caps))
        .map_err(|e| MnError::Infra(format!("store get source memo: {e}")))?
    else {
        return Ok(None);
    };
    let text = match std::str::from_utf8(&art.payload) {
        Ok(t) => t,
        Err(_) => return Ok(None),
    };
    let mut lines = text.lines();
    if lines.next() != Some("mn-source-memo 1") {
        return Ok(None);
    }
    let mut manifest = None;
    for line in lines {
        let Some((k, v)) = line.split_once(' ') else {
            return Ok(None);
        };
        let matches = |want: &str| unesc(v) == want;
        match k {
            "schema" => {
                if !matches(SOURCE_MEMO_SCHEMA) {
                    return Ok(None);
                }
            }
            "producer" => {
                if !matches(PRODUCER_ID) {
                    return Ok(None);
                }
            }
            "src-sha256" => {
                if !matches(src_sha) {
                    return Ok(None);
                }
            }
            "entry" => {
                if !matches(entry) {
                    return Ok(None);
                }
            }
            "caps" => {
                if !matches(&caps_key(caps)) {
                    return Ok(None);
                }
            }
            "pipeline" => {
                if !matches(&source_memo_pipeline_id()) {
                    return Ok(None);
                }
            }
            "manifest" => manifest = Some(unesc(v)),
            _ => return Ok(None),
        }
    }
    Ok(manifest)
}
