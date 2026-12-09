//! PLAN-978 T-02/T-03 (AC-02/AC-03): the engineering build/run driver —
//! one project, five targets (av/native/a2r/a2c/a2py), precise
//! identity-keyed caching in the 783 store, CURRENT publication by CAS,
//! candidate-SDK packaging and relocated precompiled consumption.
//!
//! Incrementality contract (plan §5/V-01..04/V-10): a build whose
//! `ProjectBuildIdentity` already has a live receipt is a cache HIT (no
//! producer work, no tool spawn); an AUTO BODY edit flips the identity of
//! the affected node ONLY — unrelated targets' nodes and the 967 provider
//! build cache stay untouched (an ordinary Auto edit is not a provider
//! build input); real input changes (provider/shim/tool axes) MISS and
//! rebuild. Every observation rides real counters, never self-reported
//! booleans.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::Command;

use serde::{Deserialize, Serialize};

use crate::compat::{check_compatibility, ConsumerRequirements, ProviderOffer};
use crate::identity::{
    BuildReceipt, ProjectBuildIdentity, TargetKind, BUILD_RECEIPT_SCHEMA, M978B_LAYER,
};
use crate::probe;
use crate::recipe::{
    BuildToolDependency, RunDependency, SdkArtifact, SdkPayload, SdkRecipe, AV_RUST_PROGRAM_PATH,
    SDK_RECIPE_SCHEMA,
};
use crate::selection::{admit_selection, ProviderArtifact, ProviderSelection};
use crate::M2Reject;
use ace_a2x_core::target::TargetProvider as _;

/// Default namespace quota for a2x sessions opened by this driver.
pub const DEFAULT_A2X_QUOTA: u64 = 64 * 1024 * 1024;

/// One project's declared inputs.
#[derive(Clone, Debug)]
pub struct ProjectInputs {
    pub name: String,
    pub entry: String,
    pub caps: Vec<String>,
    /// Exactly one source (the public entry source). Suffix-provider
    /// layers are SDK-closure material (crate::load), never silently
    /// merged here.
    pub sources: Vec<(String, String)>,
    /// Declared stdlib closure members (path under `stdlib/auto`, text).
    pub stdlib: Vec<(String, String)>,
    /// An explicitly declared AV Rust provider.
    pub rust_provider: Option<RustProjectInputs>,
}

#[derive(Clone, Debug)]
pub struct RustProjectInputs {
    pub source: String,
    pub cargo_lock: Option<String>,
    /// PLAN-1123: a PREPARED provider closure directory (written by the
    /// explicit prepare step) to adopt instead of building the provider.
    /// It must match the source, shim, toolchain and declared lock exactly;
    /// the project lane never compiles a handed closure.
    pub prepared: Option<PathBuf>,
}

impl ProjectInputs {
    pub fn new(name: &str, entry: &str, source_path: &str, source_text: &str) -> Self {
        Self {
            name: name.into(),
            entry: entry.into(),
            caps: vec![],
            sources: vec![(source_path.into(), source_text.into())],
            stdlib: vec![],
            rust_provider: None,
        }
    }

    fn entry_source(&self) -> Result<&str, M2Reject> {
        if self.sources.len() != 1 {
            return Err(M2Reject::new(
                "m2build.project.multi-source",
                format!(
                    "expected exactly one public source, found {} (suffix-layer \
                     selection is the SDK closure ledger, not a silent merge)",
                    self.sources.len()
                ),
            ));
        }
        Ok(&self.sources[0].1)
    }
}

/// One observed execution (value channel or process exit).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RunObservation {
    /// The i32 result of the entry function (AV lane) or the child exit
    /// code (process lanes).
    pub exit_code: Option<i32>,
    pub stdout: String,
    /// How the value was observed: "av-value" | "process-exit" |
    /// "process-stdout" | "precompiled-provider".
    pub channel: String,
}

/// Real counters of one build (never self-reported booleans).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct BuildCounts {
    pub lane: String,
    pub fragments_produced: u64,
    pub store_hit_fragment: u64,
    pub store_hit_semantic: u64,
    /// Child processes THIS driver spawned, by seam name (the independent
    /// machine-level oracle is crate::probe).
    pub tool_spawns: BTreeMap<String, u64>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub rust_provider_rebuilt: bool,
}

#[derive(Clone, Debug)]
pub struct BuildOutcome {
    pub target: TargetKind,
    pub identity: ProjectBuildIdentity,
    pub rebuilt: bool,
    pub run: Option<RunObservation>,
    /// (SDK-relative path, bytes) products of the build node.
    pub products: Vec<(String, Vec<u8>)>,
    pub counts: BuildCounts,
}

/// An optional precompiled provider artifact packed into the SDK.
pub struct ProviderArtifactInput {
    pub provider_id: String,
    pub file_name: String,
    pub bytes: Vec<u8>,
    pub kind: String,
}

pub struct M2Build {
    store_root: PathBuf,
    scratch: PathBuf,
    spawns: BTreeMap<String, u64>,
}

fn hex_encode(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn hex_decode(s: &str) -> Result<Vec<u8>, M2Reject> {
    if s.len() % 2 != 0 {
        return Err(M2Reject::new("m2build.hex", "odd hex length"));
    }
    let mut out = Vec::with_capacity(s.len() / 2);
    for pair in s.as_bytes().chunks(2) {
        let hi = (pair[0] as char).to_digit(16);
        let lo = (pair[1] as char).to_digit(16);
        match (hi, lo) {
            (Some(h), Some(l)) => out.push(((h << 4) | l) as u8),
            _ => return Err(M2Reject::new("m2build.hex", "non-hex digit")),
        }
    }
    Ok(out)
}

pub(crate) fn av_grammar_identity() -> String {
    format!("av.core-i32/1 abc/{}", ace_av_core::abc::ABC_VERSION)
}

fn grammar_identity(target: TargetKind) -> String {
    match target {
        TargetKind::Av => av_grammar_identity(),
        TargetKind::Native => format!("mn/{}", ace_native::backend::Backend::Mn.tag()),
        TargetKind::A2r => {
            let d = ace_a2x_rust::RustTargetProvider::v1().descriptor();
            format!("a2x/{}/{}", d.backend, d.backend_version)
        }
        TargetKind::A2c => {
            let d = ace_a2x_c::CTargetProvider::v1().descriptor();
            format!("a2x/{}/{}", d.backend, d.backend_version)
        }
        TargetKind::A2py => {
            let d = ace_a2x_python::PythonTargetProvider.descriptor();
            format!("a2x/{}/{}", d.backend, d.backend_version)
        }
    }
}

fn tool_axes(target: TargetKind) -> Vec<(String, String)> {
    match target {
        // Provenance axes RECORDED from real reads (never runtime
        // admission): the generator identity of this crate and the lane
        // backend tag.
        TargetKind::Av => vec![("generator".into(), generator_identity())],
        TargetKind::Native => vec![
            ("generator".into(), generator_identity()),
            ("linker".into(), ace_core_linker_identity()),
        ],
        _ => vec![("generator".into(), generator_identity())],
    }
}

fn generator_identity() -> String {
    format!("ac-build/{}", env!("CARGO_PKG_VERSION"))
}

/// The declared entry NAME (`main`) maps to the lane def id (`d_main`) —
/// the same mapping `ace_native::entry::resolve` freezes (source mode
/// takes the declared name; the id is never the lookup key for
/// hand-authored HIR, so both spellings pass through).
pub(crate) fn lane_entry(entry: &str) -> String {
    if entry.starts_with("d_") || entry.starts_with("sf_") {
        entry.to_string()
    } else {
        format!("d_{entry}")
    }
}

/// The linker's content identity, read once per process (the binary is
/// ~100 MB and every native build asks for it, cache hits included).
/// Content, never the machine path: a pack must not carry where the
/// linker was installed.
fn ace_core_linker_identity() -> String {
    static IDENTITY: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    IDENTITY
        .get_or_init(|| match ace_core::link::find_rust_lld() {
            Ok(p) => match std::fs::read(&p) {
                Ok(bytes) => format!(
                    "rust-lld@sha256:{}",
                    ace_a2x_core::sha256::sha256_hex(&bytes)
                ),
                Err(_) => "rust-lld:unreadable".into(),
            },
            Err(_) => "rust-lld:unresolved".into(),
        })
        .clone()
}

impl M2Build {
    /// `root` receives `store/` (the 783 namespaces) and `scratch/`
    /// (native lane workdirs).
    pub fn new(root: &Path) -> Self {
        M2Build {
            store_root: root.join("store"),
            scratch: root.join("scratch"),
            spawns: BTreeMap::new(),
        }
    }

    pub fn spawn_counts(&self) -> &BTreeMap<String, u64> {
        &self.spawns
    }

    fn track_spawn(&mut self, name: &str) {
        *self.spawns.entry(name.to_string()).or_insert(0) += 1;
    }

    fn current_kind(target: TargetKind) -> String {
        format!("m2build/{}", target.name())
    }

    /// Build one (project, target) node with the precise identity cache.
    pub fn build(
        &mut self,
        target: TargetKind,
        inputs: &ProjectInputs,
    ) -> Result<BuildOutcome, M2Reject> {
        let src = inputs.entry_source()?;
        let mut tools = tool_axes(target);
        if target == TargetKind::A2py && src.contains("use.py") {
            let helpers = ace_a2x_python::runtime::py_object_helpers_source();
            tools.push((
                "python-object-runtime".into(),
                ace_a2x_core::sha256::sha256_hex(helpers.as_bytes()),
            ));
        }
        #[allow(unused_mut)]
        let mut identity =
            ProjectBuildIdentity::of(inputs, target, &grammar_identity(target), tools);
        let rust_inputs = inputs
            .rust_provider
            .as_ref()
            .filter(|_| target == TargetKind::Av);
        #[cfg(any(windows, all(target_os = "linux", not(target_env = "musl"))))]
        let provider = rust_inputs
            .map(|provider| crate::rust_project::prepare(&self.scratch, inputs, provider))
            .transpose()?;
        #[cfg(any(windows, all(target_os = "linux", not(target_env = "musl"))))]
        if let Some(provider) = &provider {
            identity.grammar_identity = format!(
                "av.closures/1 abc/{} foreign-project/1",
                ace_av_core::abc::ABC_VERSION
            );
            identity.provider_build = Some(provider.identity.clone());
            identity.provider_artifact_sha256 = Some(provider.artifact_sha256.clone());
        }
        #[cfg(not(any(windows, all(target_os = "linux", not(target_env = "musl")))))]
        if rust_inputs.is_some() {
            return Err(M2Reject::new(
                "m2build.rust-target",
                "this Rust shim ABI requires Windows/MSVC or Linux/glibc",
            ));
        }
        let key = ace_artifacts::identity::QueryKey {
            layer: M978B_LAYER,
            components: vec![("identity".into(), identity.key())],
        };
        let store = ace_artifacts::store::ManagedStore::open(&self.store_root.join("m2b"))
            .map_err(|e| M2Reject::new("m2build.store", format!("open: {e:?}")))?;
        // Precise-cache probe: a HIT needs a live receipt row.
        if let Ok(Some(loaded)) = store.get_artifact(M978B_LAYER, &key) {
            if let Ok(receipt) = serde_json::from_slice::<BuildReceipt>(&loaded.payload) {
                if receipt.schema == BUILD_RECEIPT_SCHEMA
                    && receipt.identity.key() == identity.key()
                {
                    let products = receipt
                        .products
                        .iter()
                        .map(|(p, h)| hex_decode(h).map(|b| (p.clone(), b)))
                        .collect::<Result<Vec<_>, _>>()?;
                    return Ok(BuildOutcome {
                        target,
                        identity,
                        rebuilt: false,
                        run: None,
                        products,
                        counts: BuildCounts {
                            lane: "cache-hit".into(),
                            ..Default::default()
                        },
                    });
                }
            }
        }
        // MISS: real producer work per lane.
        let (products, run, mut counts) = match target {
            #[cfg(any(windows, all(target_os = "linux", not(target_env = "musl"))))]
            TargetKind::Av if provider.is_some() => {
                let provider = provider.as_ref().expect("guarded provider");
                let (run, mut products) =
                    crate::rust_project::build_and_run(inputs, src, provider)?;
                let receipt = serde_json::json!({
                    "schema": BUILD_RECEIPT_SCHEMA,
                    "target": "av",
                    "observed": run.exit_code,
                    "channel": run.channel,
                    "provider_artifact_sha256": provider.artifact_sha256,
                });
                products.push((
                    "targets/av/build-receipt.json".into(),
                    serde_json::to_vec_pretty(&receipt).unwrap(),
                ));
                (
                    products,
                    Some(run),
                    BuildCounts {
                        lane: "av".into(),
                        rust_provider_rebuilt: provider.rebuilt,
                        ..Default::default()
                    },
                )
            }
            TargetKind::Av => self.lane_av(inputs, src)?,
            TargetKind::Native => self.lane_native(inputs, src)?,
            TargetKind::A2r => self.lane_a2x(inputs, src, "a2r")?,
            TargetKind::A2c => self.lane_a2x(inputs, src, "a2c")?,
            TargetKind::A2py => self.lane_a2x(inputs, src, "a2py")?,
        };
        counts.tool_spawns = self.spawns.clone();
        // Persist the receipt + CURRENT publication (CAS on the previous
        // root — a concurrent writer loses loudly, never silently).
        let receipt = BuildReceipt {
            schema: BUILD_RECEIPT_SCHEMA.into(),
            identity: identity.clone(),
            products: products
                .iter()
                .map(|(p, b)| (p.clone(), hex_encode(b)))
                .collect(),
        };
        let payload = serde_json::to_vec(&receipt)
            .map_err(|e| M2Reject::new("m2build.io", format!("encode receipt: {e}")))?;
        let put = store.put_artifact(ace_artifacts::store::PutRequest {
            layer: M978B_LAYER,
            key: key.clone(),
            kind: ace_artifacts::codec::ChunkKind::LayoutData,
            payload,
            edges: vec![],
            project: Some(inputs.name.clone()),
        });
        if let Err(e) = &put {
            if matches!(e, ace_artifacts::store::StoreError::Conflict { .. }) {
                // The store never overwrites: a row already lives under
                // this exact identity. A VALID receipt for this identity
                // keeps the cache authoritative (idempotent rebuild); a
                // foreign/corrupted row is a NAMED refusal — the unblock
                // is `restore`, which purges this cache-only layer.
                let existing = store
                    .get_artifact(M978B_LAYER, &key)
                    .map_err(|e| M2Reject::new("m2build.store", format!("re-read: {e:?}")))?;
                let valid = existing
                    .as_ref()
                    .and_then(|l| serde_json::from_slice::<BuildReceipt>(&l.payload).ok())
                    .is_some_and(|r| {
                        r.schema == BUILD_RECEIPT_SCHEMA && r.identity.key() == identity.key()
                    });
                if !valid {
                    return Err(M2Reject::new(
                        "m2build.store.poisoned-row",
                        format!(
                            "the receipt row under identity `{}` is foreign or corrupted; \
                             run `ac-build restore` (purges the regenerable M978B cache layer)",
                            identity.key()
                        ),
                    ));
                }
            } else {
                return Err(M2Reject::new("m2build.store", format!("put: {e:?}")));
            }
        }
        let artifact_id = {
            // re-read our row for its artifact id (put returns ())
            let re = store
                .get_artifact(
                    M978B_LAYER,
                    &ace_artifacts::identity::QueryKey {
                        layer: M978B_LAYER,
                        components: vec![("identity".into(), identity.key())],
                    },
                )
                .map_err(|e| M2Reject::new("m2build.store", format!("re-read: {e:?}")))?;
            match re {
                Some(loaded) => loaded.artifact_id,
                None => {
                    return Err(M2Reject::new(
                        "m2build.store",
                        "receipt row missing right after put",
                    ))
                }
            }
        };
        let kind = Self::current_kind(target);
        let prev = store
            .root_artifacts(&inputs.name, &kind)
            .map_err(|e| M2Reject::new("m2build.store", format!("roots: {e:?}")))?;
        store
            .replace_current_root(
                &inputs.name,
                &kind,
                prev.first().map(|s| s.as_str()),
                &artifact_id,
            )
            .map_err(|e| {
                M2Reject::new(
                    "m2build.current",
                    format!("CURRENT publication lost the race: {e:?}"),
                )
            })?;
        Ok(BuildOutcome {
            target,
            identity,
            rebuilt: true,
            run,
            products,
            counts,
        })
    }

    fn lane_av(
        &mut self,
        inputs: &ProjectInputs,
        src: &str,
    ) -> Result<(Vec<(String, Vec<u8>)>, Option<RunObservation>, BuildCounts), M2Reject> {
        let mut driver =
            ace_av::driver::Driver::with_store(&self.store_root.join("av"), &inputs.name)
                .map_err(|e| M2Reject::new("m2build.lane-av", e))?;
        let outcome = driver.request(src, &lane_entry(&inputs.entry), &inputs.caps);
        if let Some(d) = &outcome.diag {
            return Err(M2Reject::new(
                "m2build.lane-av",
                format!("[{}] {}: {}", d.stage, d.code, d.message),
            ));
        }
        let value = outcome.value_i32();
        let run = RunObservation {
            exit_code: value,
            stdout: String::new(),
            channel: "av-value".into(),
        };
        let receipt = serde_json::json!({
            "schema": BUILD_RECEIPT_SCHEMA,
            "target": "av",
            "observed": value,
            "channel": outcome.channel(),
        });
        Ok((
            vec![(
                "targets/av/build-receipt.json".into(),
                serde_json::to_vec_pretty(&receipt).unwrap(),
            )],
            Some(run),
            BuildCounts {
                lane: "av".into(),
                ..Default::default()
            },
        ))
    }

    fn lane_native(
        &mut self,
        inputs: &ProjectInputs,
        src: &str,
    ) -> Result<(Vec<(String, Vec<u8>)>, Option<RunObservation>, BuildCounts), M2Reject> {
        let workdir = self
            .scratch
            .join(format!("native-{}-{}", inputs.name, std::process::id()));
        let _ = std::fs::remove_dir_all(&workdir);
        std::fs::create_dir_all(&workdir).map_err(|e| {
            M2Reject::new("m2build.io", format!("create {}: {e}", workdir.display()))
        })?;
        let mut driver =
            ace_native::driver::MnDriver::with_store(&self.store_root.join("mn"), &inputs.name)
                .map_err(|e| M2Reject::new("m2build.lane-native", format!("{e:?}")))?;
        let req = driver.request(
            src,
            &lane_entry(&inputs.entry),
            &inputs.caps,
            &workdir,
            None,
        );
        if let Some(err) = &req.error {
            return Err(M2Reject::new(
                "m2build.lane-native",
                format!("[{}] {}", err.code(), err.message()),
            ));
        }
        let stdout = String::from_utf8_lossy(&req.stdout).to_string();
        // Collect the staged exe (the precompiled artifact of this node).
        let mut exe: Option<(String, Vec<u8>)> = None;
        if let Ok(rd) = std::fs::read_dir(&workdir) {
            for entry in rd.flatten() {
                if entry.path().extension().and_then(|e| e.to_str()) == Some("exe") {
                    let bytes = std::fs::read(entry.path()).map_err(|e| {
                        M2Reject::new(
                            "m2build.io",
                            format!("read {}: {e}", entry.path().display()),
                        )
                    })?;
                    exe = Some((format!("targets/native/{}.exe", inputs.name), bytes));
                    break;
                }
            }
        }
        let mut products = vec![
            // Receipt with the lane's real identity needles.
            (
                "targets/native/build-receipt.json".to_string(),
                serde_json::to_vec_pretty(&serde_json::json!({
                    "schema": BUILD_RECEIPT_SCHEMA,
                    "target": "native",
                    "manifest_fp": req.manifest_fp,
                    "exit_code": req.exit_code,
                }))
                .unwrap(),
            ),
        ];
        if let Some((p, b)) = exe {
            products.insert(0, (p, b));
        }
        let run = RunObservation {
            exit_code: req.exit_code,
            stdout,
            channel: "process-exit".into(),
        };
        let _ = std::fs::remove_dir_all(&workdir);
        Ok((
            products,
            Some(run),
            BuildCounts {
                lane: "native".into(),
                ..Default::default()
            },
        ))
    }

    fn lane_a2x(
        &mut self,
        inputs: &ProjectInputs,
        src: &str,
        lane: &str,
    ) -> Result<(Vec<(String, Vec<u8>)>, Option<RunObservation>, BuildCounts), M2Reject> {
        let target = TargetKind::parse(lane).unwrap();
        // PLAN-1117 T-02: the A2R lane rides the ORDINARY-LANGUAGE channel
        // (PLAN-1115/1116 — the v0.5 replacement surface), emitted by the
        // worker's exact pipeline and then compiled by the real-rustc build
        // leg below. The a2c/a2py lanes keep their frozen store cold paths.
        if target == TargetKind::A2r {
            return self.lane_a2r_language(inputs, src);
        }
        let mut session = match target {
            // (A2r early-returned above — the language lane owns it.)
            TargetKind::A2c => ace_a2x_store::A2xSession::open(
                &self.store_root.join("a2x"),
                &inputs.name,
                "m2build",
                DEFAULT_A2X_QUOTA,
                ace_a2x_c::CTargetProvider::v1(),
            ),
            _ => ace_a2x_store::A2xSession::open(
                &self.store_root.join("a2x"),
                &inputs.name,
                "m2build",
                DEFAULT_A2X_QUOTA,
                ace_a2x_python::PythonTargetProvider,
            ),
        }
        .map_err(|e| M2Reject::new("m2build.lane-a2x", e))?;
        // PLAN-1107 T-05: a `use.py` project on the A2PY target compiles through
        // the AGGREGATES surface with the neutral py declaration contract (the
        // shared front door); every other lane keeps its frozen cold path.
        let is_py_lane = matches!(target, TargetKind::A2py) && src.contains("use.py");
        let assembly = if is_py_lane {
            session.cold_assemble_py(src, &inputs.caps, &inputs.entry, false)
        } else {
            session.cold_assemble(src, true, &inputs.caps, &inputs.entry, false)
        }
        .map_err(|e| {
            M2Reject::new(
                "m2build.lane-a2x",
                match &e {
                    ace_a2x_store::A2xRejectOrResource::Reject(r) => r.to_string(),
                    ace_a2x_store::A2xRejectOrResource::Resource(r) => r.to_string(),
                },
            )
        })?;
        let stats = session.stats();
        let counts = BuildCounts {
            lane: lane.into(),
            fragments_produced: stats.fragments_produced,
            store_hit_fragment: stats.store_hit_fragment,
            store_hit_semantic: stats.store_hit_semantic,
            ..Default::default()
        };
        let mut products = Vec::new();
        for (name, text) in &assembly.files {
            products.push((format!("targets/{lane}/{name}"), text.clone().into_bytes()));
        }
        products.push((
            format!("targets/{lane}/assembly-manifest.json"),
            assembly.manifest.clone().into_bytes(),
        ));
        Ok((products, None, counts))
    }

    /// PLAN-1117 T-02: the A2R lane on the ORDINARY-LANGUAGE channel — the
    /// v0.5 replacement surface. Emit is the a2x-worker `language` lane's
    /// exact pipeline (admission cap `ac.source.language.av/v1` (+ the CT
    /// key when the source carries `#{...}`) + the shared
    /// instantiate/CT prepare hook → `SemanticView` →
    /// `lower_language_program` → the LANGUAGE fileset schema
    /// `auto.a2x.rust.language.fileset/1`), session-less: the a2x-store
    /// family lanes stay frozen on their own channels; their language
    /// upgrade rides the package seam. The PLAN-1116 build leg then takes
    /// the fileset through REAL rustc into the precompiled exe (the SDK's
    /// run closure; spawn counter `rustc-a2r`; no run observation — the
    /// run closure is `run_sdk` on the precompiled exe).
    fn lane_a2r_language(
        &mut self,
        inputs: &ProjectInputs,
        src: &str,
    ) -> Result<(Vec<(String, Vec<u8>)>, Option<RunObservation>, BuildCounts), M2Reject> {
        let mut caps = inputs.caps.clone();
        for cap in [ace_core::source::AUTO_SOURCE_ADMISSION_CAP] {
            if !caps.iter().any(|c| c == cap) {
                caps.push(cap.to_string());
            }
        }
        if src.contains('#')
            && !caps
                .iter()
                .any(|c| c == ace_core::source::cst::CT_CAPABILITY)
        {
            caps.push(ace_core::source::cst::CT_CAPABILITY.to_string());
        }
        let compiled =
            ace_core::source::adapter::compile_language_source_prepared(
                src,
                "m2build",
                &caps,
                |program, projected_source, has_instances| {
                    if has_instances {
                        ace_source_query::instantiate_auto_program(program, "m2build", &caps)?;
                    }
                    if src.contains('#') {
                        let mut service =
                            ace_source_cte::CtService::new(ace_source_cte::MemoryEnvelopeSink::new());
                        let _counters = service.counters();
                        ace_source_cte::product::prepare_auto_ct(
                            &mut service,
                            program,
                            projected_source,
                            "m2build",
                            &caps,
                        )?;
                    }
                    Ok(())
                },
            )
            .map_err(|ds| {
                M2Reject::new(
                    "m2build.lane-a2x",
                    ds.iter()
                        .map(|d| format!("{}: {}", d.code, d.message))
                        .collect::<Vec<_>>()
                        .join("; "),
                )
            })?;
        let view = ace_a2x_core::SemanticView::from_checked(&compiled.checked)
            .map_err(|r| M2Reject::new("m2build.lane-a2x", format!("{r:?}")))?;
        let program = ace_a2x_rust::lower_language_program(&view, &inputs.entry)
            .map_err(|r| M2Reject::new("m2build.lane-a2x", r.to_string()))?;
        let source_sha256 = ace_a2x_core::sha256::sha256_hex(src.as_bytes());
        let config =
            ace_a2x_rust::canonical_execution_config("transpile", u64::MAX, None, false, false);
        let set = ace_a2x_rust::assemble_language_file_set(
            &view,
            &program,
            &compiled.input_hash,
            &source_sha256,
            &config,
            &inputs.entry,
        );
        let mut products = Vec::new();
        for (name, text) in &set.files {
            products.push((format!("targets/a2r/{name}"), text.clone().into_bytes()));
        }
        products.push((
            "targets/a2r/assembly-manifest.json".to_string(),
            set.manifest.clone().into_bytes(),
        ));
        // The PLAN-1116 build leg: REAL rustc over the staged fileset → the
        // precompiled exe + build receipt (rustc identity / entry).
        let workdir = self
            .scratch
            .join(format!("a2r-{}-{}", inputs.name, std::process::id()));
        let _ = std::fs::remove_dir_all(&workdir);
        std::fs::create_dir_all(&workdir).map_err(|e| {
            M2Reject::new("m2build.io", format!("create {}: {e}", workdir.display()))
        })?;
        for (path, text) in &set.files {
            std::fs::write(workdir.join(path), text)
                .map_err(|e| M2Reject::new("m2build.io", format!("stage {path}: {e}")))?;
        }
        let rustc = std::env::var("RUSTC").unwrap_or_else(|_| "rustc".to_string());
        let exe = workdir.join(format!("{}.exe", inputs.name));
        let (code, _out, err) = self.spawn_capture_args_stderr(
            "rustc-a2r",
            &rustc,
            &[
                "--edition",
                "2021",
                "-o",
                &exe.to_string_lossy(),
                "main.rs",
            ],
            Some(&workdir),
        );
        if code != Some(0) {
            let _ = std::fs::remove_dir_all(&workdir);
            return Err(M2Reject::new(
                "m2build.lane-a2r-build",
                format!("rustc failed (exit {code:?}): {err}"),
            ));
        }
        let exe_bytes = std::fs::read(&exe).map_err(|e| {
            let _ = std::fs::remove_dir_all(&workdir);
            M2Reject::new("m2build.io", format!("read {}: {e}", exe.display()))
        })?;
        let rustc_identity = ace_abi::rust_provider::rustc_identity(&workdir).unwrap_or_default();
        products.push((
            "targets/a2r/build-receipt.json".to_string(),
            serde_json::to_vec_pretty(&serde_json::json!({
                "schema": BUILD_RECEIPT_SCHEMA,
                "target": "a2r",
                "rustc_identity": rustc_identity,
                "entry": inputs.entry,
            }))
            .unwrap(),
        ));
        products.insert(0, (format!("targets/a2r/{}.exe", inputs.name), exe_bytes));
        let _ = std::fs::remove_dir_all(&workdir);
        // No run observation: this lane BUILDS (the run closure is the
        // SDK's `run_sdk` on the precompiled exe).
        Ok((
            products,
            None,
            BuildCounts {
                lane: "a2r".into(),
                ..Default::default()
            },
        ))
    }

    /// Build every target and write one relocatable candidate SDK to
    /// `out_dir` (a plain in-place write; the managed transaction is
    /// [`M2Build::install_sdk`]).
    pub fn build_sdk(
        &mut self,
        inputs: &ProjectInputs,
        targets: &[TargetKind],
        out_dir: &Path,
        providers: Vec<ProviderArtifactInput>,
        grant: &str,
    ) -> Result<SdkRecipe, M2Reject> {
        let (recipe, payload) = self.pack_sdk(inputs, targets, providers, grant)?;
        if Self::packs_rust(inputs, targets) {
            #[cfg(any(windows, all(target_os = "linux", not(target_env = "musl"))))]
            crate::rust_project::publish_sdk(out_dir, &recipe, &payload)?;
            return Ok(recipe);
        }
        recipe.write_to_dir(out_dir, &payload)?;
        Ok(recipe)
    }

    fn packs_rust(inputs: &ProjectInputs, targets: &[TargetKind]) -> bool {
        targets.contains(&TargetKind::Av) && inputs.rust_provider.is_some()
    }

    /// PLAN-986: install the candidate SDK through the managed transaction
    /// (`crate::install`): the new closure is staged beside the root and
    /// verified BEFORE it replaces anything; a failure at any point keeps
    /// (or restores) the previous usable root, which is kept as the previous
    /// generation for [`crate::install::rollback`].
    pub fn install_sdk(
        &mut self,
        inputs: &ProjectInputs,
        targets: &[TargetKind],
        root: &Path,
        providers: Vec<ProviderArtifactInput>,
        grant: &str,
        fail_point: Option<crate::install::InstallFailPoint>,
    ) -> Result<crate::install::InstallReceipt, M2Reject> {
        if Self::packs_rust(inputs, targets) {
            return Err(M2Reject::new(
                "m2build.install.rust-lane",
                "an AV Rust-provider SDK publishes through its own closure swap; the                  generic install transaction does not apply",
            ));
        }
        let (recipe, payload) = self.pack_sdk(inputs, targets, providers, grant)?;
        crate::install::install(root, &recipe, &payload, fail_point)
    }

    /// Build every target and assemble the relocatable candidate SDK in
    /// memory (the recipe document plus every payload file).
    fn pack_sdk(
        &mut self,
        inputs: &ProjectInputs,
        targets: &[TargetKind],
        providers: Vec<ProviderArtifactInput>,
        grant: &str,
    ) -> Result<(SdkRecipe, SdkPayload), M2Reject> {
        let pack_rust = targets.contains(&TargetKind::Av) && inputs.rust_provider.is_some();
        if pack_rust && !providers.is_empty() {
            return Err(M2Reject::new(
                "m2build.rust-sdk",
                "the AV Rust provider comes from the project declaration; omit --provider",
            ));
        }
        let mut provenance = Vec::new();
        let mut artifacts = Vec::new();
        let mut payload_files: Vec<(String, Vec<u8>)> = Vec::new();
        let mut run_deps: Vec<RunDependency> = Vec::new();
        let mut build_inputs: Vec<BuildToolDependency> = Vec::new();
        let mut last_identity = None;
        for target in targets {
            let outcome = self.build(*target, inputs)?;
            provenance.push(outcome.identity.clone());
            if outcome.identity.target == TargetKind::Av || last_identity.is_none() {
                last_identity = Some(outcome.identity.clone());
            }
            for (path, bytes) in outcome.products {
                let sha = ace_a2x_core::sha256::sha256_hex(&bytes);
                artifacts.push(SdkArtifact {
                    path: path.clone(),
                    role: if path.starts_with("providers/") {
                        "provider".into()
                    } else if path.ends_with(".exe") {
                        "exe".into()
                    } else if path.ends_with("build-receipt.json") {
                        "receipt".into()
                    } else if path.ends_with("assembly-manifest.json") {
                        "manifest".into()
                    } else {
                        "fileset".into()
                    },
                    sha256: sha.clone(),
                    size: bytes.len() as u64,
                });
                payload_files.push((path, bytes));
            }
            match target {
                TargetKind::Av => run_deps.push(RunDependency {
                    name: "ace-av-core".into(),
                    kind: "av-host".into(),
                    detail: format!(
                        "in-process AV executor abc/{}",
                        ace_av_core::abc::ABC_VERSION
                    ),
                }),
                TargetKind::Native => {
                    run_deps.push(RunDependency {
                        name: "msvc-crt".into(),
                        kind: "crt".into(),
                        detail: "VCRUNTIME140+ucrt (dynamic CRT family the lane linked)".into(),
                    });
                    build_inputs.push(BuildToolDependency {
                        name: "linker".into(),
                        identity: ace_core_linker_identity(),
                        role: "native link".into(),
                    });
                }
                TargetKind::A2py => {
                    run_deps.push(RunDependency {
                        name: "cpython".into(),
                        kind: "interpreter".into(),
                        detail: "python3 (declared A2PY runtime interpreter)".into(),
                    });
                }
                TargetKind::A2r => {
                    // PLAN-1116 (T-04): the A2R build lane's real closure —
                    // the rustc that compiled the packed exe, and the
                    // dynamic CRT family that exe links at run time.
                    run_deps.push(RunDependency {
                        name: "msvc-crt".into(),
                        kind: "crt".into(),
                        detail: "VCRUNTIME140+ucrt (dynamic CRT family the rustc lane linked)"
                            .into(),
                    });
                    build_inputs.push(BuildToolDependency {
                        name: "rustc".into(),
                        identity: ace_abi::rust_provider::rustc_identity(&self.scratch)
                            .unwrap_or_default(),
                        role: "a2r compilation".into(),
                    });
                }
                _ => {}
            }
        }
        // Provider artifacts (precompiled consumption lanes).
        let mut selection: Option<ProviderSelection> = None;
        for p in &providers {
            let sha = ace_a2x_core::sha256::sha256_hex(&p.bytes);
            let path = format!("providers/{}", p.file_name);
            artifacts.push(SdkArtifact {
                path: path.clone(),
                role: "provider".into(),
                sha256: sha.clone(),
                size: p.bytes.len() as u64,
            });
            payload_files.push((path.clone(), p.bytes.clone()));
            selection = Some(ProviderSelection::new(
                &p.provider_id,
                1,
                vec![ProviderArtifact {
                    provider_id: p.provider_id.clone(),
                    path,
                    sha256: sha,
                    kind: p.kind.clone(),
                }],
                // pin the CURRENT bytes (an explicit update re-pins)
                &ace_a2x_core::sha256::sha256_hex(&p.bytes),
                grant,
            ));
        }
        // Source closure + stdlib closure.
        let mut sources = Vec::new();
        for (path, text) in &inputs.sources {
            sources.push(crate::identity::SourceFile {
                path: path.clone(),
                role: "public".into(),
                sha256: ace_a2x_core::sha256::sha256_hex(text.as_bytes()),
            });
            payload_files.push((
                format!("sources/{}/{}", inputs.name, path),
                text.clone().into_bytes(),
            ));
        }
        for (path, text) in &inputs.stdlib {
            payload_files.push((path.clone(), text.clone().into_bytes()));
        }
        let entry_symbol = format!("sf_{}", inputs.entry);
        #[allow(unused_mut)]
        let mut consumer = ConsumerRequirements::native_program(
            &entry_symbol,
            &ace_a2x_core::sha256::sha256_hex(format!("{entry_symbol}()->i32").as_bytes()),
        );
        #[cfg(any(windows, all(target_os = "linux", not(target_env = "musl"))))]
        if pack_rust {
            let (rust_selection, requirements) =
                crate::rust_project::selection(&payload_files, grant)?;
            let dep_detail = if cfg!(target_os = "linux") {
                "ELF DT_NEEDED of the selected Rust provider"
            } else {
                "PE import of the selected Rust provider"
            };
            for library in &requirements.runtime_dependencies {
                run_deps.push(RunDependency {
                    name: library.clone(),
                    kind: "system-lib".into(),
                    detail: dep_detail.into(),
                });
            }
            let provider_build = provenance
                .iter()
                .find(|identity| identity.target == TargetKind::Av)
                .and_then(|identity| identity.provider_build.as_ref())
                .ok_or_else(|| {
                    M2Reject::new("m2build.rust-sdk", "missing provider build provenance")
                })?;
            build_inputs.push(BuildToolDependency {
                name: "rustc".into(),
                identity: provider_build.rustc_identity.clone(),
                role: "provider compilation".into(),
            });
            selection = Some(rust_selection);
            consumer = requirements;
        }
        let recipe = SdkRecipe {
            schema: SDK_RECIPE_SCHEMA.into(),
            project: inputs.name.clone(),
            entry: inputs.entry.clone(),
            caps: inputs.caps.clone(),
            targets: targets.iter().map(|t| t.name().into()).collect(),
            sources,
            artifacts,
            build_inputs,
            run_dependencies: run_deps,
            consumer_requirements: consumer,
            provider_selection: selection,
            // An AV pack runs on the host executor that is packing it.
            host: targets
                .contains(&TargetKind::Av)
                .then(crate::recipe::host_identity),
            provenance,
        };
        let payload = SdkPayload {
            files: payload_files,
        };
        Ok((recipe, payload))
    }

    /// Run from a RELOCATED candidate SDK: verify the closure, admit the
    /// selection with the CURRENT grant, check compatibility, then
    /// dispatch — in that order. Never reads the development tree and
    /// never requires a Rust/C toolchain.
    pub fn run_sdk(
        &mut self,
        sdk_root: &Path,
        target: TargetKind,
        grant: &str,
    ) -> Result<RunObservation, M2Reject> {
        let (recipe, files) = SdkRecipe::load_verify(sdk_root)?;
        check_host(&recipe)?;
        if target == TargetKind::Av
            && (recipe
                .provenance
                .iter()
                .any(|id| id.target == TargetKind::Av && id.provider_build.is_some())
                || recipe
                    .artifacts
                    .iter()
                    .any(|artifact| artifact.path == AV_RUST_PROGRAM_PATH))
        {
            #[cfg(any(windows, all(target_os = "linux", not(target_env = "musl"))))]
            return crate::rust_project::run_sdk(sdk_root, &recipe, &files, grant);
            #[cfg(not(any(windows, all(target_os = "linux", not(target_env = "musl")))))]
            return Err(M2Reject::new(
                "m2build.rust-target",
                "this Rust shim ABI requires Windows/MSVC or Linux/glibc",
            ));
        }
        // Admission 1: the selection (per-run grant; precise pin).
        if let Some(selection) = &recipe.provider_selection {
            let primary = selection.artifacts.first().ok_or_else(|| {
                M2Reject::new(
                    "m2build.selection.artifact-missing",
                    "missing primary provider",
                )
            })?;
            let on_disk = files
                .iter()
                .find(|(p, _)| *p == primary.path)
                .map(|(_, b)| ace_a2x_core::sha256::sha256_hex(b))
                .unwrap_or_default();
            admit_selection(selection, &on_disk, true, selection.authorization == grant)
                .map_err(|r| M2Reject::new(r.code, r.detail))?;
        }
        // Admission 2: runtime compatibility on THIS host.
        let host_offer = ProviderOffer {
            target: crate::compat::TargetAxis::host(),
            abi_domain: recipe.consumer_requirements.abi_domain.clone(),
            interface_schema: recipe.consumer_requirements.interface_schema.clone(),
            offered_symbols: recipe.consumer_requirements.required_symbols.clone(),
            semantic_owner: recipe.consumer_requirements.semantic_owner.clone(),
            threading: recipe.consumer_requirements.threading.clone(),
            runtime_dependencies: recipe.consumer_requirements.runtime_dependencies.clone(),
        };
        check_compatibility(&recipe.consumer_requirements, &host_offer)
            .map_err(|r| M2Reject::new(r.code, r.detail))?;
        match target {
            TargetKind::Av => {
                let src = SdkRecipe::entry_source(&recipe, &files)?;
                let mut driver = ace_av::driver::Driver::ephemeral();
                let outcome = driver.request(&src, &lane_entry(&recipe.entry), &recipe.caps);
                if let Some(d) = &outcome.diag {
                    return Err(M2Reject::new(
                        "m2build.run",
                        format!("[{}] {}: {}", d.stage, d.code, d.message),
                    ));
                }
                Ok(RunObservation {
                    exit_code: outcome.value_i32(),
                    stdout: String::new(),
                    channel: "av-value".into(),
                })
            }
            TargetKind::Native | TargetKind::A2r | TargetKind::A2c => {
                // The requested backend's OWN product only: a native exe must
                // never answer for a2r/a2c (one exe elsewhere in the pack is
                // not this target's artifact).
                let lane_dir = format!("targets/{}/", target.name());
                let exe = files
                    .iter()
                    .find(|(p, _)| p.starts_with(&lane_dir) && p.ends_with(".exe"))
                    .ok_or_else(|| {
                        M2Reject::new(
                            "m2build.run.requires-build-lane",
                            format!(
                                "no precompiled exe in this SDK for target `{}` — the \
                                 source-build lane (rustc/clang) is a BUILD-time lane, not a \
                                 run requirement; build the artifact first and pack it",
                                target.name()
                            ),
                        )
                    })?;
                let full = sdk_root.join(exe.0.replace('/', "\\"));
                let run = self.spawn_capture("sdk-exe", &full);
                // PLAN-1116 (T-04): the A2R observation protocol prints
                // `value:<n>`/`trap:<Name>` and exits 0 — normalize the
                // observation to the VALUE (the lane's observable), like
                // the a2py lane, keeping the raw stdout.
                if target == TargetKind::A2r {
                    if let Some(v) = run.1.trim().strip_prefix("value:") {
                        if let Ok(n) = v.trim().parse::<i32>() {
                            return Ok(RunObservation {
                                exit_code: Some(n),
                                stdout: run.1,
                                channel: "process-stdout".into(),
                            });
                        }
                    }
                    if run.1.trim().starts_with("trap:") {
                        return Ok(RunObservation {
                            exit_code: None,
                            stdout: run.1,
                            channel: "process-stdout".into(),
                        });
                    }
                }
                Ok(RunObservation {
                    exit_code: run.0,
                    stdout: run.1,
                    channel: "process-exit".into(),
                })
            }
            TargetKind::A2py => {
                // The generated fileset ships its own runner
                // (`a2x_main.py`: sys.exit(a2x_run_main(generated.a2x_fn_*)))
                // — run it through the DECLARED interpreter with the
                // fileset directory as cwd.
                let has_runner = files.iter().any(|(p, _)| p == "targets/a2py/a2x_main.py");
                if !has_runner {
                    return Err(M2Reject::new(
                        "m2build.run.requires-build-lane",
                        "no a2py runner (a2x_main.py) in this SDK",
                    ));
                }
                let dir = sdk_root.join("targets").join("a2py");
                let run = self.spawn_capture_args_stderr(
                    "python-interpreter",
                    "python",
                    &["-B", "a2x_main.py"],
                    Some(&dir),
                );
                if run.0.is_none() {
                    return Err(M2Reject::new(
                        "m2build.run.interpreter-failed",
                        format!("python interpreter unavailable: {}", run.1),
                    ));
                }
                // V-07: the interpreter is present but the DECLARED package set
                // is not -> a named runtime-dependency rejection, never an
                // opaque traceback counted as a run.
                if run.0 != Some(0) {
                    if let Some(module) = missing_python_module(&run.2) {
                        return Err(M2Reject::new(
                            "m2build.run.runtime-dependency",
                            format!(
                                "the declared interpreter lacks python module `{module}`: {}",
                                run.2.lines().rev().take(3).collect::<Vec<_>>().join(" | ")
                            ),
                        ));
                    }
                }
                // The generated runner prints `value:<n>` and exits 0 —
                // normalize the observation to the VALUE (the lane's
                // observable), keeping the raw stdout.
                if let Some(v) = run.1.trim().strip_prefix("value:") {
                    if let Ok(n) = v.trim().parse::<i32>() {
                        return Ok(RunObservation {
                            exit_code: Some(n),
                            stdout: run.1,
                            channel: "process-stdout".into(),
                        });
                    }
                }
                Ok(RunObservation {
                    exit_code: run.0,
                    stdout: run.1,
                    channel: "process-exit".into(),
                })
            }
        }
    }

    /// Verify a candidate SDK directory WITHOUT running it (the negative
    /// controls' entry point: integrity, schema, extras, escapes).
    pub fn verify_sdk(sdk_root: &Path) -> Result<Vec<String>, M2Reject> {
        let (recipe, files) = SdkRecipe::load_verify(sdk_root)?;
        let host = check_host(&recipe)?;
        let mut checks = vec![
            format!("schema={}", recipe.schema),
            format!("project={}", recipe.project),
            format!("targets={}", recipe.targets.join("+")),
            format!("artifacts={}", recipe.artifacts.len()),
            format!("verified-files={}", files.len()),
        ];
        if let Some(required) = &recipe.host {
            checks.push(format!(
                "host:{} {} (this host: {})",
                required.executor, required.executor_abi, host.executor_abi
            ));
        }
        for dep in &recipe.run_dependencies {
            checks.push(format!("run-dep:{}:{}", dep.kind, dep.name));
        }
        for tool in &recipe.build_inputs {
            checks.push(format!("build-input:{}={}", tool.name, tool.identity));
        }
        Ok(checks)
    }
}

/// PLAN-986 (G-986-05): an AV pack names the host executor identity it was
/// packed for. A host whose linked executor differs refuses BEFORE any
/// dispatch — the loaded runtime is checked against the manifest, not
/// assumed. Returns this host's identity.
pub fn check_host(recipe: &SdkRecipe) -> Result<crate::recipe::HostRequirement, M2Reject> {
    let actual = crate::recipe::host_identity();
    if let Some(required) = &recipe.host {
        if required.executor != actual.executor || required.executor_abi != actual.executor_abi {
            return Err(M2Reject::new(
                "m2build.run.host-mismatch",
                format!(
                    "the pack requires host executor `{}/{}`; this host provides `{}/{}`",
                    required.executor, required.executor_abi, actual.executor, actual.executor_abi
                ),
            ));
        }
    }
    Ok(actual)
}

impl M2Build {
    /// Cold recovery: run the 783 recovery pass over the m2b namespace
    /// and re-verify every CURRENT root is readable (plan §5 ID-04: a
    /// restore re-checks selection/declaration/content/authorization —
    /// historical PASS never skips a step).
    pub fn restore(&mut self, project: &str) -> Result<Vec<String>, M2Reject> {
        let root = self.store_root.join("m2b");
        if !root.is_dir() {
            return Err(M2Reject::new(
                "m2build.restore.missing-store",
                format!("store root {} does not exist", root.display()),
            ));
        }
        let store = ace_artifacts::store::ManagedStore::open_existing(&root)
            .map_err(|e| M2Reject::new("m2build.restore", format!("open_existing: {e:?}")))?;
        let receipt = ace_artifacts::store::recover(&store, false)
            .map_err(|e| M2Reject::new("m2build.restore", format!("recover: {e:?}")))?;
        let mut out = vec![format!(
            "recovered: staging={} orphan-chunks={} orphan-rows={} stale={} txns={}",
            receipt.staging_dirs_removed,
            receipt.orphan_chunks_removed,
            receipt.orphan_rows_removed,
            receipt.stale_rows_removed,
            receipt.aborted_txn_rows
        )];
        // Re-verify every published CURRENT root BEFORE any purge (the
        // purge below retires the roots of the cache layer).
        for target in TargetKind::ALL {
            let kind = Self::current_kind(target);
            if let Ok(roots) = store.root_artifacts(project, &kind) {
                for id in roots {
                    let ok = store
                        .get_artifact_by_id(&id)
                        .map(|a| a.is_some())
                        .unwrap_or(false);
                    out.push(format!(
                        "current/{}/{id}: {}",
                        target.name(),
                        if ok { "live" } else { "DEAD" }
                    ));
                }
            }
        }
        // The M978B receipt layer is a REGENERABLE cache: purge it so a
        // poisoned row (foreign payload under a valid identity) cannot
        // outlive recovery — the next build re-produces and re-pins.
        let purged = store
            .purge_layer(M978B_LAYER)
            .map_err(|e| M2Reject::new("m2build.restore", format!("purge M978B: {e:?}")))?;
        out.push(format!("m978b-rows-purged={purged}"));
        Ok(out)
    }

    fn spawn_capture(&mut self, name: &str, exe: &Path) -> (Option<i32>, String) {
        let program = exe.to_string_lossy().to_string();
        let program = program.as_str();
        self.spawn_capture_args(name, program, &[], None)
    }

    /// Capture stdout AND stderr (the a2py lane names missing runtime
    /// dependencies instead of leaking a traceback).
    fn spawn_capture_args_stderr(
        &mut self,
        name: &str,
        program: &str,
        args: &[&str],
        cwd: Option<&Path>,
    ) -> (Option<i32>, String, String) {
        self.track_spawn(name);
        let mut cmd = Command::new(program);
        cmd.args(args);
        if let Some(cwd) = cwd {
            cmd.current_dir(cwd);
        }
        match ace_core::link::run_contained_output(&mut cmd) {
            Ok(out) => (
                out.status.code(),
                String::from_utf8_lossy(&out.stdout).to_string(),
                String::from_utf8_lossy(&out.stderr).to_string(),
            ),
            Err(e) => (None, String::new(), format!("spawn {program}: {e}")),
        }
    }

    fn spawn_capture_args(
        &mut self,
        name: &str,
        program: &str,
        args: &[&str],
        cwd: Option<&Path>,
    ) -> (Option<i32>, String) {
        self.track_spawn(name);
        let mut cmd = Command::new(program);
        cmd.args(args);
        if let Some(cwd) = cwd {
            cmd.current_dir(cwd);
        }
        match ace_core::link::run_contained_output(&mut cmd) {
            Ok(out) => {
                let stdout = String::from_utf8_lossy(&out.stdout).to_string();
                (out.status.code(), stdout)
            }
            Err(e) => (None, format!("spawn {program}: {e}")),
        }
    }
}

/// The first missing python module named on a traceback's stderr (the a2py
/// runtime-dependency probe).
fn missing_python_module(stderr: &str) -> Option<String> {
    const NEEDLE: &str = "ModuleNotFoundError: No module named ";
    for line in stderr.lines() {
        if let Some(rest) = line.split(NEEDLE).nth(1) {
            let name = rest.trim().trim_matches(|c| c == '\'' || c == '"');
            if !name.is_empty() {
                return Some(name.to_string());
            }
        }
    }
    None
}
/// One machine-level tool-process observation the tests drive directly.
pub fn tool_process_delta<F, T>(f: F) -> (T, Vec<String>)
where
    F: FnOnce() -> T,
{
    let before = probe::snapshot();
    let out = f();
    let after = probe::snapshot();
    (out, after.increases_since(&before))
}
