//! PLAN-960 packages A2X target: the same session/provider/cache machinery
//! as the 950 module lane, in the record-text family (the packages surface
//! compiles in the TextRecord domain). Cold emits fragments and assembles a
//! fileset; restore re-reads the persisted fragments (no re-emission) and
//! re-assembles. No warm body-edit path in this first cut — declaration or
//! body changes recompile through the packages lane.
//!
//! Boundary: fragment names are free functions; type-bound methods are
//! owner-qualified in the semantic view and close with the A2X follow-up
//! (named rejection, never silently dropped).
use super::*;
use ace_core::source::packages::BoundPackages;
use ace_source_query::modules::packages::PackageProduct;

pub const PKG_A2X_SCHEMA: &str = "a2x-source-packages/1";

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct PkgRoot {
    schema: String,
    source: String,
    owner: String,
    backend: String,
    caps: Vec<String>,
    runtime: String,
    target_inputs: Vec<(String, String)>,
    fragments: Vec<Fragment>,
    files: Vec<(String, String)>,
    manifest: String,
    /// PLAN-946 (T-03): the Collections-family channel (the aggregates
    /// packages lane). Defaults false — pre-946 persisted roots keep the
    /// frozen record-text face on restore.
    #[serde(default)]
    collections: bool,
}

pub struct PackageA2xTarget {
    pub inner: A2xSession,
    root: PkgRoot,
    pub current: Assembly,
}

fn pkg_mapped_origins(
    bound: &BoundPackages,
    fragments: &[Fragment],
) -> Result<Vec<(usize, (u32, u32))>, String> {
    let mut fn_spans: std::collections::HashMap<&str, (u32, u32)> =
        std::collections::HashMap::with_capacity(bound.program.items.len());
    for i in &bound.program.items {
        if let ace_core::source::ast::Item::Fn(f) = i {
            fn_spans
                .entry(f.name.name.as_str())
                .or_insert((f.span.start as u32, f.span.end as u32));
        }
    }
    fragments
        .iter()
        .map(|r| {
            // PLAN-972 (T-03): synthetic closure-body fns have no AST item
            // of their own — their source-map origin rides the CreateClosure
            // site (a named source-map follow-up); (0,0) here keeps the
            // fragment mapping honest without blocking the cold target.
            if let Some(&span) = fn_spans.get(r.name.as_str()) {
                Ok((r.index, span))
            } else if r.name.starts_with("__closure") {
                Ok((r.index, (0, 0)))
            } else {
                Err(format!(
                    "A2X packages fragment `{}` is not a free function (type-bound methods close with the A2X follow-up)",
                    r.name
                ))
            }
        })
        .collect()
}

impl PackageA2xTarget {
    pub fn cold<P: TargetProvider + 'static>(
        path: &Path,
        project: &str,
        owner: &str,
        quota: u64,
        provider: P,
        product: &PackageProduct,
    ) -> Result<Self, String> {
        Self::cold_family(
            path,
            project,
            owner,
            quota,
            provider,
            product,
            Family::RecordText,
            false,
        )
    }

    /// PLAN-946 (T-03): the aggregates packages lane — the same target
    /// machinery with the Collections family (AXS3/AXR3 namespaces, the
    /// collections runtime) and the Aggregates source profile. The
    /// plain/record-text lane keeps its frozen face via [`Self::cold`].
    pub fn cold_aggregates<P: TargetProvider + 'static>(
        path: &Path,
        project: &str,
        owner: &str,
        quota: u64,
        provider: P,
        product: &PackageProduct,
    ) -> Result<Self, String> {
        Self::cold_family(
            path,
            project,
            owner,
            quota,
            provider,
            product,
            Family::Collections,
            false,
        )
    }

    /// Cold backend parity on a private, single-case store. AXS3 may be
    /// shared across targets. Each backend must produce its own fragments.
    pub fn cold_parity<P: TargetProvider + 'static>(
        path: &Path,
        project: &str,
        owner: &str,
        quota: u64,
        provider: P,
        product: &PackageProduct,
    ) -> Result<Self, String> {
        let target = Self::cold_family(
            path,
            project,
            owner,
            quota,
            provider,
            product,
            Family::Collections,
            true,
        )?;
        if target.stats().store_hit_fragment != 0 {
            return Err("cold parity unexpectedly reused target fragments".into());
        }
        Ok(target)
    }

    fn cold_family<P: TargetProvider + 'static>(
        path: &Path,
        project: &str,
        owner: &str,
        quota: u64,
        provider: P,
        product: &PackageProduct,
        family: Family,
        share_semantics: bool,
    ) -> Result<Self, String> {
        let mut stages = ace_artifacts::stages::Stages::new("package.cold");
        let mut inner = A2xSession::open(path, project, owner, quota, provider)?;
        stages.mark("open");
        inner.profile = if family == Family::Collections {
            SourceProfile::Aggregates
        } else {
            SourceProfile::TextRecord
        };
        inner.caps = product.bound.capabilities.clone();
        inner.source_sha256 = Some(product.bound.input_hash.clone());
        inner
            .ensure_target_supports()
            .map_err(|e| format!("{e:?}"))?;
        let view =
            SemanticView::from_checked(&product.compiled.checked).map_err(|e| format!("{e:?}"))?;
        stages.mark("view");
        let staged = inner
            .stage_view(&view, false, &BTreeMap::new(), share_semantics)
            .map_err(|e| format!("{e:?}"))?;
        stages.mark("stage");
        let runtime_sha = staged.runtime_sha;
        let mut root = PkgRoot {
            schema: PKG_A2X_SCHEMA.into(),
            source: product.bound.input_hash.clone(),
            owner: owner.into(),
            backend: inner.current_backend().into(),
            caps: product.bound.capabilities.clone(),
            target_inputs: inner.provider.fragment_key_inputs(&runtime_sha),
            runtime: staged.runtime,
            fragments: Vec::new(),
            files: Vec::new(),
            manifest: String::new(),
            collections: family == Family::Collections,
        };
        let residents: BTreeMap<_, _> = staged
            .fragments
            .into_iter()
            .map(|(_, fragment)| {
                (
                    (root.backend.clone(), fragment.source_name.clone()),
                    fragment,
                )
            })
            .collect();
        let mut indexed_texts: Vec<(usize, String)> =
            Vec::with_capacity(view.functions().len());
        for f in view.functions() {
            let r = residents
                .get(&(root.backend.clone(), f.source_name.into()))
                .ok_or("new A2X packages resident absent")?;
            let key = inner.fragment_key_with_context(f, &r.sem_fp, &runtime_sha, None);
            let a = inner
                .store
                .get_artifact(inner.layer_fragment().id, &key)
                .map_err(|e| format!("{e:?}"))?
                .ok_or("new A2X packages fragment absent")?;
            let digest = sha256_hex(&a.payload);
            let text = String::from_utf8(a.payload).map_err(|e| format!("{e:?}"))?;
            root.fragments.push(Fragment {
                name: r.source_name.clone(),
                index: r.def_index,
                sem_fp: r.sem_fp.clone(),
                artifact: a.artifact_id,
                digest,
                context: String::new(),
            });
            indexed_texts.push((r.def_index, text));
        }
        root.fragments.sort_by_key(|r| r.index);
        indexed_texts.sort_by_key(|(idx, _)| *idx);
        let texts: Vec<String> = indexed_texts.into_iter().map(|(_, t)| t).collect();
        stages.mark("readback");
        let current = Self::assemble_with_texts(&inner, &mut root, &product.bound, &view, Some(texts))?;
        stages.mark("assemble");
        inner.resident = residents;
        inner.resident_ids = staged.ids;
        Ok(Self {
            inner,
            root,
            current,
        })
    }

    fn assemble(
        inner: &A2xSession,
        root: &mut PkgRoot,
        bound: &BoundPackages,
        view: &SemanticView,
    ) -> Result<Assembly, String> {
        Self::assemble_with_texts(inner, root, bound, view, None)
    }

    fn assemble_with_texts(
        inner: &A2xSession,
        root: &mut PkgRoot,
        bound: &BoundPackages,
        view: &SemanticView,
        prefetched_texts: Option<Vec<String>>,
    ) -> Result<Assembly, String> {
        let text = match prefetched_texts {
            Some(t) => t,
            None => read_pkg_fragments(inner, root)?,
        };
        let origins = pkg_mapped_origins(bound, &root.fragments)?;
        let fragments = root
            .fragments
            .iter()
            .zip(&text)
            .map(|(r, t)| FragmentText {
                def_index: r.index,
                source_name: &r.name,
                sem_fp: &r.sem_fp,
                text: t,
            })
            .collect::<Vec<_>>();
        // record-text filesets carry the record table seed (captured from
        // the live view; the warm path cannot re-derive it later); the
        // collections channel (PLAN-946) selects its own family throughout.
        let family = if root.collections {
            Family::Collections
        } else {
            Family::RecordText
        };
        let seed = inner
            .provider
            .capture_prelude_seed(view, family)
            .map_err(|e| format!("{e:?}"))?;
        let fs = inner
            .provider
            .assemble_fileset(FilesetRequest {
                entry: "main",
                input_hash: &root.source,
                family,
                fragments: &fragments,
                view: Some(view),
                runtime: &root.runtime,
                prelude_seed: seed.as_deref(),
                origins: Some(&origins),
                source_sha256: Some(&root.source),
            })
            .map_err(|e| format!("{e:?}"))?;
        let current = Assembly {
            files: fs.files,
            manifest: fs.manifest,
        };
        root.files = current
            .files
            .iter()
            .map(|(p, c)| (p.clone(), sha256_hex(c.as_bytes())))
            .collect();
        root.manifest = sha256_hex(current.manifest.as_bytes());
        Ok(current)
    }

    pub fn receipt(&mut self) -> Result<ModuleReceipt, String> {
        let payload = serde_json::to_vec(&self.root).map_err(|e| format!("{e:?}"))?;
        if payload.len() > 512 * 1024 {
            return Err("A2X packages root resource budget".into());
        }
        self.inner
            .quota_guard(payload.len() as u64)
            .map_err(|e| format!("{e:?}"))?;
        let digest = sha256_hex(&payload);
        let key = QueryKey {
            layer: "AXM960",
            components: vec![
                ("schema".into(), PKG_A2X_SCHEMA.into()),
                ("digest".into(), digest.clone()),
            ],
        };
        if let Some(a) = self
            .inner
            .store
            .get_artifact("AXM960", &key)
            .map_err(|e| format!("{e:?}"))?
        {
            return Ok(ModuleReceipt {
                artifact: a.artifact_id,
                digest,
            });
        }
        self.inner.stats.persist += 1;
        self.inner.stats.bytes_persisted += payload.len() as u64;
        let artifact = self
            .inner
            .store
            .put_artifact(PutRequest {
                layer: "AXM960",
                key,
                kind: ChunkKind::SnapshotRecord,
                payload,
                edges: self
                    .root
                    .fragments
                    .iter()
                    .map(|r| (r.artifact.clone(), RefKind::RequiredData))
                    .collect(),
                project: None,
            })
            .map_err(|e| format!("{e:?}"))?;
        Ok(ModuleReceipt { artifact, digest })
    }

    pub fn restore<P: TargetProvider + 'static>(
        path: &Path,
        project: &str,
        owner: &str,
        quota: u64,
        provider: P,
        receipt: &ModuleReceipt,
        product: &PackageProduct,
    ) -> Result<Self, String> {
        let mut inner = A2xSession::open(path, project, owner, quota, provider)?;
        inner.profile = SourceProfile::TextRecord;
        inner.caps = product.bound.capabilities.clone();
        inner.source_sha256 = Some(product.bound.input_hash.clone());
        inner
            .ensure_target_supports()
            .map_err(|e| format!("{e:?}"))?;
        let a = inner
            .store
            .get_artifact_by_id_bounded(&receipt.artifact, 512 * 1024)
            .map_err(|e| format!("{e:?}"))?
            .ok_or("A2X packages root absent")?;
        if a.kind != ChunkKind::SnapshotRecord || sha256_hex(&a.payload) != receipt.digest {
            return Err("A2X packages root receipt mismatch".into());
        }
        let root: PkgRoot = serde_json::from_slice(&a.payload).map_err(|e| format!("{e:?}"))?;
        // PLAN-946 (T-03): a persisted collections-channel root restores in
        // the Aggregates profile (pre-946 roots default to record-text).
        if root.collections {
            inner.profile = SourceProfile::Aggregates;
        }
        if root.schema != PKG_A2X_SCHEMA
            || root.source != product.bound.input_hash
            || root.owner != owner
            || root.backend != inner.current_backend()
            || root.caps != product.bound.capabilities
            || root.target_inputs
                != inner
                    .provider
                    .fragment_key_inputs(&sha256_hex(root.runtime.as_bytes()))
        {
            return Err("A2X packages producer/source/runtime identity mismatch".into());
        }
        let names: std::collections::BTreeSet<_> =
            root.fragments.iter().map(|f| f.name.clone()).collect();
        if names.len() != root.fragments.len()
            || names
                != product
                    .bound
                    .origins
                    .keys()
                    .filter(|k| !k.contains('.'))
                    .cloned()
                    .collect()
        {
            return Err("A2X packages declaration set mismatch".into());
        }
        let required: std::collections::BTreeSet<_> =
            root.fragments.iter().map(|r| r.artifact.clone()).collect();
        if inner
            .store
            .required_targets(&receipt.artifact)
            .map_err(|e| format!("{e:?}"))?
            .into_iter()
            .collect::<std::collections::BTreeSet<_>>()
            != required
        {
            return Err("A2X packages required fragment closure mismatch".into());
        }
        let mut root = root;
        let view =
            SemanticView::from_checked(&product.compiled.checked).map_err(|e| format!("{e:?}"))?;
        let current = Self::assemble(&inner, &mut root, &product.bound, &view)?;
        Ok(Self {
            inner,
            root,
            current,
        })
    }

    pub fn stats(&self) -> &ProducerStats {
        self.inner.stats()
    }
}

fn read_pkg_fragments(inner: &A2xSession, root: &PkgRoot) -> Result<Vec<String>, String> {
    let mut text = Vec::new();
    let runtime_sha = sha256_hex(root.runtime.as_bytes());
    for r in &root.fragments {
        let mut inputs = vec![
            ("owner".into(), root.owner.clone()),
            ("decl".into(), r.name.clone()),
            ("sem_fp".into(), r.sem_fp.clone()),
        ];
        inputs.extend(inner.provider.fragment_key_inputs(&runtime_sha));
        let key = QueryKey::new(inner.layer_fragment(), inputs);
        let a = inner
            .store
            .get_artifact(inner.layer_fragment().id, &key)
            .map_err(|e| format!("{e:?}"))?
            .ok_or("required A2X packages fragment absent")?;
        if a.artifact_id != r.artifact
            || a.kind != ChunkKind::Object
            || sha256_hex(&a.payload) != r.digest
        {
            return Err("A2X packages fragment identity mismatch".into());
        }
        text.push(String::from_utf8(a.payload).map_err(|e| format!("{e:?}"))?);
    }
    Ok(text)
}
