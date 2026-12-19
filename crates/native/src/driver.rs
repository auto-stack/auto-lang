//! Request driver: source → (798 front door) Checked HIR → MIR →
//! per-function units → A09' cache (miss = NEW codegen, hit = bytes only,
//! `codegen_emit_units` stays 0) → A10' manifest → real multi-object
//! link → real PE run. Every request links and runs — a cached PASS is
//! never a substitute for execution (contract-decision §9.4).

use crate::cache::{self, CoffMeta, LinkManifest, LinkUnitEntry};
use crate::config::*;
use crate::link_driver::{self, ObjectInput};
use crate::observe::Obs;
use crate::resources::Partition;
use crate::source_diagnostics as sd;
use crate::{emit, sched, MnError};
use ace_artifacts::store::ManagedStore;
use ace_av_core::mir::{MirInstr, MirModule, MirType};
use ace_av_core::mir_verify::{verify_mir, MirVerifyError};
use ace_core::link::CaptureCaps;
use std::path::{Path, PathBuf};

#[path = "closures_driver.rs"]
pub(crate) mod closures;
#[path = "collections_driver.rs"]
pub(crate) mod collections;

/// The narrowest source domain that admits a request (PLAN-870 freeze §4):
/// scalar → record → text-record escalation picks the narrowest compiling
/// profile, so B* sources keep their `av.core-i32/1` unit identity while
/// T*/R* sources reach `av.owned/1`/`av.data/1` through the SAME shared
/// frontend stack AV uses (diagnostics included).
pub(crate) enum Domain {
    Scalar(ace_core::source::CompiledSource),
    /// PLAN-999 (T-03): the core-i32 fact-lane compile (`while`/`loop`
    /// sources); its Core-domain bundle lowers through the scalar arm.
    Core(ace_core::source::CompiledSource),
    Data(ace_core::source::CompiledSource),
    Owned(ace_core::source::CompiledSource),
    /// PLAN-961: the numeric source surface (closures-family lowering).
    Numeric(ace_core::source::CompiledSource),
    /// PLAN-962: the aggregates surface (numeric superset + composites;
    // rides the same closures-family arm — the plan added ZERO new MIR
    // instructions).
    Aggregates(ace_core::source::CompiledSource),
    /// PLAN-1163: the ordinary LANGUAGE surface — the AV language frontend
    /// (`compile_language_source_with_metadata`) and the shared
    /// `lower_checked_auto_language` lowering. Same MIR type as every other
    /// domain; the closures/collections native arms consume it.
    LanguageAuto(ace_core::source::CompiledSource),
}

/// A profile-surface rejection (`source.unsupported` out of the Text
/// stage) — the only failure class that escalates to the next wider
/// domain; every other diagnostic (parse, bind, verify) is terminal and
/// reports from the domain that produced it, exactly like AV's explicit
/// per-domain drivers.
fn is_surface_rejection(ds: &[ace_core::atom_text::Diagnostic]) -> bool {
    // PLAN-969 (AUDIT-03 / 1024 F03): escalation routes on the STRUCTURED
    // surface fact the producer attached at emission — never on message
    // text. The producer (the fact-lane projector/lexer) tags exactly the
    // classes that used to be recognized by substring:
    // ProfileSurface (961/962-era `source.unsupported`@Text),
    // OwnedCharacter (numeric `&`/`|`/`^`), OwnedToken (aggregates `[`,
    // `..`, `..=`), OwnedShape (tuple comma / named-ctor `{`). Rewording
    // any message can no longer change profile routing; a same-code
    // different-reason diagnostic without a tag stays terminal.
    ds.iter().all(|d| {
        d.surface.is_some()
            || (d.code == "source.unsupported" && d.stage == ace_core::atom_text::Stage::Text)
    })
}

/// The escalating source front door, PLAN-911 shape: a failure names the
/// profile that TERMINATED the chain, the profiles actually attempted and
/// the surface rejections consumed only to escalate — the terminal
/// diagnostics are never a surface rejection re-read from an earlier
/// domain, and nothing here re-runs a compile to learn "where it failed".
pub(crate) fn compile_escalating(
    src: &str,
    caps: &[String],
) -> std::result::Result<Domain, sd::CompileFailure> {
    let mut attempted = Vec::with_capacity(4);
    let mut surface = Vec::new();
    attempted.push(sd::SourceProfile::Scalar);
    match ace_av::query_entry::compile_scalar_source_via_facts(src, "mn.at", caps) {
        Ok(c) => return Ok(Domain::Scalar(c)),
        Err(ds) if is_surface_rejection(&ds) => surface.push(sd::SurfaceRejection {
            profile: sd::SourceProfile::Scalar,
            codes: ds.iter().map(|d| d.code.clone()).collect(),
        }),
        Err(ds) => {
            return Err(sd::CompileFailure {
                profile: sd::SourceProfile::Scalar,
                attempted,
                surface_rejections: surface,
                diagnostics: ds,
            });
        }
    }
    // PLAN-999 (T-03, T-09 repair): the CORE fact lane answers the
    // constructs the scalar face surface-rejects (`while`/`loop`); the SAME
    // shared fact producer and the Core-domain verifier. Core is a SIDE
    // face, not a monotone rung: it owns `while`/`loop` but is NARROWER
    // than scalar in operators — constructs that are syntax errors to Core
    // (numeric literals/operators) can be legal surface in the wider faces.
    // A Core failure therefore NEVER terminates this ladder: only success
    // returns here; every failure keeps climbing to the unchanged
    // record/text-record/numeric rungs (their terminal rules are intact).
    attempted.push(sd::SourceProfile::Core);
    if let Ok(c) = ace_av::query_entry::compile_core_source_via_facts(src, "mn.at", caps) {
        return Ok(Domain::Core(c));
    }
    attempted.push(sd::SourceProfile::Record);
    match ace_core::source::compile_record_source(src, "mn.at", caps) {
        Ok(c) => return Ok(Domain::Data(c)),
        Err(ds) if is_surface_rejection(&ds) => surface.push(sd::SurfaceRejection {
            profile: sd::SourceProfile::Record,
            codes: ds.iter().map(|d| d.code.clone()).collect(),
        }),
        Err(ds) => {
            return Err(sd::CompileFailure {
                profile: sd::SourceProfile::Record,
                attempted,
                surface_rejections: surface,
                diagnostics: ds,
            });
        }
    }
    attempted.push(sd::SourceProfile::TextRecord);
    let owned = match ace_core::source::compile_text_record_source(src, "mn.at", caps) {
        Ok(c) => return Ok(Domain::Owned(c)),
        Err(ds) if is_surface_rejection(&ds) => surface.push(sd::SurfaceRejection {
            profile: sd::SourceProfile::TextRecord,
            codes: ds.iter().map(|d| d.code.clone()).collect(),
        }),
        Err(ds) => {
            return Err(sd::CompileFailure {
                profile: sd::SourceProfile::TextRecord,
                attempted,
                surface_rejections: surface,
                diagnostics: ds,
            });
        }
    };
    let _ = owned;
    // PLAN-961: the numeric surface attempts LAST (a strict superset of the
    // closures vocabulary; earlier profiles keep their frozen precedence).
    attempted.push(sd::SourceProfile::Numeric);
    match ace_core::source::compile_numeric_source(src, "mn.at", caps) {
        Ok(c) => return Ok(Domain::Numeric(c)),
        Err(ds) if is_surface_rejection(&ds) => surface.push(sd::SurfaceRejection {
            profile: sd::SourceProfile::Numeric,
            codes: ds.iter().map(|d| d.code.clone()).collect(),
        }),
        Err(ds) => {
            return Err(sd::CompileFailure {
                profile: sd::SourceProfile::Numeric,
                attempted,
                surface_rejections: surface,
                diagnostics: ds,
            });
        }
    }
    // PLAN-962: the aggregates surface attempts truly LAST (numeric
    // superset + composites; the escalation ladder keeps every frozen
    // profile's precedence).
    attempted.push(sd::SourceProfile::Aggregates);
    ace_core::source::compile_aggregates_source(src, "mn.at", caps)
        .map(Domain::Aggregates)
        .map_err(|ds| sd::CompileFailure {
            profile: sd::SourceProfile::Aggregates,
            attempted,
            surface_rejections: surface,
            diagnostics: ds,
        })
}

/// PLAN-1163: the ordinary language front door. The AV language lane compiles
/// the very same shared sources through this frontend; the native consumer
/// reuses it (never a second parser) and lowers with the shared
/// `lower_checked_auto_language`. The prepare hook mirrors the AV caller:
/// generic instances are materialised by the shared source-query pass.
/// PLAN-1164 (T-04): prepared foreign provider link closure passed into a
/// single `request_language_with` call (never compiled in the driver).
#[derive(Clone, Debug)]
pub struct LanguageForeignLink {
    pub environment: ace_foreign_contract::manual::AdmittedForeign,
    pub import_lib: std::path::PathBuf,
    pub runtime_dll: std::path::PathBuf,
    pub runtime_dll_name: String,
}

pub(crate) fn compile_language_foreign(
    src: &str,
    module_path: &str,
    caps: &[String],
    foreign: &ace_foreign_contract::manual::AdmittedForeign,
) -> Result<Domain, sd::CompileFailure> {
    let profile = sd::SourceProfile::Language;
    match ace_core::source::adapter::compile_language_source_with_foreign(
        src,
        module_path,
        caps,
        foreign,
    ) {
        Ok(compiled) => Ok(Domain::LanguageAuto(compiled)),
        Err(diagnostics) => Err(sd::CompileFailure {
            profile,
            attempted: vec![profile],
            surface_rejections: Vec::new(),
            diagnostics,
        }),
    }
}

pub(crate) fn prepare_ct_language(
    program: &mut ace_core::source::ast::Program,
    source: &str,
    path: &str,
    caps: &[String],
) -> Result<(), Vec<ace_core::atom_text::Diagnostic>> {
    use sha2::{Digest, Sha256};
    let sites = ace_source_cte::schedule::all_hash_sites(program);
    let Some((_, span)) = sites.first() else {
        return Ok(());
    };
    if !caps
        .iter()
        .any(|cap| cap == ace_core::source::cst::CT_CAPABILITY)
    {
        return Err(vec![ace_core::atom_text::Diagnostic::new(
            ace_core::atom_text::Stage::Bind,
            "source.cte.capability",
            "a compile-time expression requires ac.source.cte.scalar/v1",
            *span,
        )]);
    }
    let mut axes = caps.to_vec();
    let context = ace_core::source::packages::PackageAssemblyContext::local_av();
    axes.push(context.identity());
    axes.push(format!("{:?}", context.sys_facts()));
    axes.push(ace_lowering::AUTO_LANGUAGE_MIR_LOWERING_VERSION.into());
    let mut hasher = Sha256::new();
    hasher.update(source.as_bytes());
    let identity: String = hasher
        .finalize()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    let mut service =
        ace_source_cte::CtService::for_auto(ace_source_cte::MemoryEnvelopeSink::new(), axes);
    service.bind_source_closure(identity);
    ace_source_cte::product::prepare_auto_ct(&mut service, program, source, path, caps)
}

fn project_module_input(
    path: &str,
    source: String,
) -> Option<ace_core::source::packages::PackageModuleInput> {
    let (package, file) = path.split_once('/').unwrap_or(("auto", path));
    let id = file.strip_suffix(".at").or_else(|| file.strip_suffix(".as"))?;
    let valid_segment = |part: &str| {
        part.bytes()
            .next()
            .is_some_and(|b| b.is_ascii_alphabetic() || b == b'_')
            && part.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
    };
    if !valid_segment(package) || !valid_segment(id) {
        return None;
    }
    Some(ace_core::source::packages::PackageModuleInput {
        package: package.into(),
        version: "0".into(),
        id: id.into(),
        source,
        provider: None,
    })
}

pub(crate) fn compile_language_project(
    entry_path: &str,
    files: std::collections::BTreeMap<String, String>,
    caps: &[String],
) -> Result<Domain, (String, String, sd::CompileFailure)> {
    use ace_core::atom_text::{Diagnostic, Stage};
    let profile = sd::SourceProfile::Language;
    let make_fail = |path: String, src: String, diagnostics: Vec<Diagnostic>| {
        (
            path,
            src,
            sd::CompileFailure {
                profile,
                attempted: vec![profile],
                surface_rejections: Vec::new(),
                diagnostics,
            },
        )
    };
    let mut paths = std::collections::BTreeMap::new();
    let mut inputs = Vec::with_capacity(files.len());
    let mut entry = None;
    for (path, source) in &files {
        let Some(module) = project_module_input(path, source.clone()) else {
            return Err(make_fail(
                path.clone(),
                source.clone(),
                vec![Diagnostic::new(
                    Stage::Bind,
                    "source.module-path",
                    "project files must use module.at or package/module.at",
                    ace_core::atom_text::Span { start: 0, end: 0 },
                )],
            ));
        };
        let key = format!("{}::{}", module.package, module.id);
        if path == entry_path {
            entry = Some(key.clone());
        }
        if paths.insert(key.clone(), path.clone()).is_some() {
            return Err(make_fail(
                path.clone(),
                source.clone(),
                vec![Diagnostic::new(
                    Stage::Bind,
                    "source.module-identity",
                    format!("duplicate package module {key}"),
                    ace_core::atom_text::Span { start: 0, end: 0 },
                )],
            ));
        }
        inputs.push(module);
    }
    let Some(entry) = entry else {
        let src = files.get(entry_path).cloned().unwrap_or_default();
        return Err(make_fail(
            entry_path.to_string(),
            src,
            vec![Diagnostic::new(
                Stage::Bind,
                "source.module-path",
                "project files must use module.at or package/module.at",
                ace_core::atom_text::Span { start: 0, end: 0 },
            )],
        ));
    };
    match ace_source_query::modules::packages::compile_package_product_auto_prepared(
        &inputs,
        &entry,
        caps,
        ace_core::source::cst::FrontBudget::WORK_OWNED_64MIB,
        |bound| {
            if !bound
                .segments
                .iter()
                .any(|segment| segment.source.contains('#'))
            {
                return Ok(());
            }
            let mut source = String::with_capacity(bound.source_len());
            for segment in &bound.segments {
                while source.len() < segment.start {
                    source.push('\n');
                }
                source.push_str(&segment.source);
            }
            prepare_ct_language(&mut bound.program, &source, &entry, &bound.capabilities)
        },
    ) {
        Ok(product) => Ok(Domain::LanguageAuto(product.compiled)),
        Err(ds) => {
            let d = &ds[0];
            let failing_path = paths
                .get(&d.module)
                .map(String::as_str)
                .unwrap_or(entry_path)
                .to_string();
            let failing_source = files.get(&failing_path).cloned().unwrap_or_default();
            Err(make_fail(
                failing_path,
                failing_source,
                vec![d.diagnostic.clone()],
            ))
        }
    }
}

pub(crate) fn compile_language(
    src: &str,
    module_path: &str,
    caps: &[String],
) -> Result<Domain, sd::CompileFailure> {
    let profile = sd::SourceProfile::Language;
    match ace_core::source::adapter::compile_language_source_with_metadata(
        src,
        module_path,
        caps,
        |program, projected, has_instances| {
            if has_instances {
                ace_source_query::instantiate_auto_program(program, module_path, caps)?;
            }
            if src.contains('#') {
                prepare_ct_language(program, projected, module_path, caps)?;
            }
            Ok(())
        },
    ) {
        Ok((compiled, _metadata)) => Ok(Domain::LanguageAuto(compiled)),
        Err(diagnostics) => Err(sd::CompileFailure {
            profile,
            attempted: vec![profile],
            surface_rejections: Vec::new(),
            diagnostics,
        }),
    }
}

impl Domain {
    pub(crate) fn arm(&self) -> Arm {
        match self {
            Domain::Scalar(_) => Arm::Scalar,
            // PLAN-999 (T-03): Core-domain bundles lower through the scalar
            // arm (`arm_of_domain` already maps `HirDomain::Core` there).
            Domain::Core(_) => Arm::Scalar,
            Domain::Data(_) => Arm::Data,
            Domain::Owned(_) => Arm::Owned,
            // PLAN-961: numeric compiles ride the closures-family arm
            // regardless of the binder-stamped domain.
            Domain::Numeric(_) => Arm::Numeric,
            // PLAN-962: aggregates likewise (zero new MIR instructions).
            Domain::Aggregates(_) => Arm::Numeric,
            // PLAN-1163: the language surface rides the same closures-family
            // backend lane with its own lowering entry.
            Domain::LanguageAuto(_) => Arm::Language,
        }
    }
    pub(crate) fn checked(&self) -> &ace_core::verify::CheckedModule {
        match self {
            Domain::Scalar(c)
            | Domain::Core(c)
            | Domain::Data(c)
            | Domain::Owned(c)
            | Domain::Numeric(c)
            | Domain::Aggregates(c)
            | Domain::LanguageAuto(c) => &c.checked,
        }
    }
}

/// Which shared-lowering arm a module's HIR domain selects (PLAN-871): the
/// backend entry reuses the same arm the escalating source front door
/// picked — Core/Scalar ride `lower_checked`, Record `lower_checked_data`,
/// Text/TextRecord `lower_checked_owned`.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Arm {
    Scalar,
    Data,
    Owned,
    /// PLAN-961: the numeric surface (collections/closures family lowering).
    Numeric,
    /// PLAN-1163: the ordinary language surface — the auto-language lowering
    /// (`lower_checked_auto_language`), routed like the numeric arm.
    Language,
}

pub(crate) fn arm_of_domain(d: ace_core::hir::HirDomain) -> Option<Arm> {
    use ace_core::hir::HirDomain;
    Some(match d {
        HirDomain::Core | HirDomain::Scalar => Arm::Scalar,
        HirDomain::Record => Arm::Data,
        HirDomain::Text | HirDomain::TextRecord => Arm::Owned,
        // PLAN-961: the numeric source surface rides the closures-family
        // shared lowering arm.
        HirDomain::Collections | HirDomain::Closures => Arm::Numeric,
        _ => return None,
    })
}

/// PLAN-1362: ordinary Auto callers spell the logical language entry
/// `d_main`. When a top-level script coexists with a declared `fn main`, the
/// front door gives the script the separate `d___script__` id and keeps the
/// declaration callable as `d_main`. Select by role before any language
/// lowering; declaration-only modules and explicit non-`d_main` entries keep
/// their original spelling.
pub(crate) fn effective_language_entry<'a>(
    arm: Arm,
    checked: &'a ace_core::verify::CheckedModule,
    entry: &'a str,
) -> &'a str {
    if arm == Arm::Language && entry == "d_main" {
        ace_core::source::adapter::auto_language_entry_def_id(checked)
    } else {
        entry
    }
}

/// How a request may use the A09'/A10' store (PLAN-871 T-05, mirroring the
/// ac-case contract's cache modes).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CacheMode {
    /// Read hits, recompute misses, publish both (the default).
    Reuse,
    /// Never read old results (forced recompute); publishing stays allowed.
    Fresh,
    /// Read hits, NEVER publish; a miss is recomputed and linked for real
    /// but leaves the store untouched (a later reuse still misses).
    ReadOnly,
}

pub struct MnDriver {
    store: Option<ManagedStore>,
    project: Option<String>,
    /// PLAN-919: the R06 exit knobs + observation switch for the NEXT
    /// collections wrapper emission (resource-events requests only; the
    /// default is the historical all-off wrapper).
    pub resource_knobs: crate::collections_lower::WrapperKnobs,
    /// Fault seam for the hit-path counter control: when set, ANY attempt
    /// to lower a unit aborts — a "hit" that secretly recompiled cannot
    /// pass as a hit.
    pub forbid_codegen: bool,
    /// Negative control: perform a real link without its required collections
    /// runtime. Never set by the source language or ordinary request protocol.
    pub test_omit_collections_runtime: bool,
    last_collections_run: Option<link_driver::PeRun>,
    /// PLAN-924: the retained failed-run evidence for the closures family
    /// (same contract as `last_collections_run`).
    pub(crate) last_closures_run: Option<link_driver::PeRun>,
    /// Read/publish discipline of the store for this request (T-05).
    pub cache_mode: CacheMode,
    /// Current publication per (project, owner, entry): publishing a new
    /// manifest revision auto-roots it (783 soft root on a project-tagged
    /// put) and the SUPERSEDED revision's soft root is dropped right after
    /// (ordered publication, PLAN-787 R3-03) — the store's live set is the
    /// current publications, not every historical revision. Unit COFFs are
    /// cache entries (put WITHOUT a project tag): they stay live through
    /// the manifest `required` edges, so watermark GC can reclaim stale
    /// revisions without touching the current closure.
    last_publication: std::collections::HashMap<(String, String, String), String>,
    /// PLAN-1017: the pending A17 memo context for the request currently
    /// in flight (src sha256 + caps) — set by `request()`, consumed by
    /// `build_arm` at the manifest-persist site, cleared on every exit.
    pending_source_memo: Option<(String, Vec<String>)>,
    /// PLAN-1017: ordered publication for memos — the previous memo of the
    /// same (project, module, entry) axis loses its soft root the moment
    /// the new one is registered, so superseded memo→manifest→unit chains
    /// stay GC-collectable exactly like bare manifests.
    last_source_memo: std::collections::HashMap<(String, String, String), String>,
    /// PLAN-1163 (T-03): the NEXT collections wrapper's exit derivation —
    /// `DynI32` unboxes the language lane's script tail value. Reset to
    /// `Cell` when consumed by `finish_collections`.
    pub(crate) collections_exit_mode: crate::collections_lower::ExitMode,
    /// PLAN-1170 T-03: the NEXT cell-lane request's program carries
    /// language-error edges — its wrapper reports an uncaught failure
    /// (consumed by `finish_collections` / `finish_closures`, like the exit
    /// mode).
    pub(crate) collections_lang_error: bool,
    /// PLAN-1164: per-request nonce consumed by the cell-lane wrappers
    /// (`finish_collections` / `finish_closures`) when admitted.
    pub(crate) collections_lang_nonce: u64,
    /// PLAN-1164 (T-04): prepared foreign provider link artifacts active for
    /// the current `request_language_with` call only.
    foreign_language: Option<LanguageForeignLink>,
    /// PLAN-1170 (round-2 review): the language-error nonce of the NEXT
    /// language-route request(s) — the worker generates one per request and
    /// hands it over through `set_lang_nonce`; 0 (the default) means "no
    /// nonce" and the worker then classifies nothing as `lang.error`. Every
    /// emitter of a language-error exit path embeds it: the shim object's
    /// trailer data (generic / collections / closures lanes) and, through
    /// `mn_sched_lang_nonce_set`, the scheduler language route's wrapper.
    pub lang_nonce: u64,
}

impl MnDriver {
    /// PLAN-1170 (round-2 review): set the per-request language-error nonce
    /// (see the field; the worker calls this before `request_language`).
    pub fn set_lang_nonce(&mut self, nonce: u64) {
        self.lang_nonce = nonce;
    }
}

pub struct MnRequest {
    pub ok: bool,
    pub error: Option<MnError>,
    pub exit_code: Option<i32>,
    pub stdout: Vec<u8>,
    pub stderr: Vec<u8>,
    pub obs: Obs,
    pub manifest_fp: Option<String>,
    /// A10' artifact id when a store was attached (worker handoff).
    pub manifest_artifact_id: Option<String>,
    pub workdir: Option<PathBuf>,
}

impl MnRequest {
    fn of(
        result: Result<(Option<i32>, Vec<u8>, Vec<u8>, String, Option<String>), MnError>,
        obs: Obs,
        workdir: &Path,
    ) -> MnRequest {
        match result {
            Ok((exit, stdout, stderr, fp, art_id)) => MnRequest {
                ok: true,
                error: None,
                exit_code: exit,
                stdout,
                stderr,
                obs,
                manifest_fp: Some(fp),
                manifest_artifact_id: art_id,
                workdir: Some(workdir.to_path_buf()),
            },
            Err(e) => MnRequest {
                ok: false,
                error: Some(e),
                exit_code: None,
                stdout: vec![],
                stderr: vec![],
                obs,
                manifest_fp: None,
                manifest_artifact_id: None,
                workdir: Some(workdir.to_path_buf()),
            },
        }
    }
}

impl MnDriver {
    pub fn ephemeral() -> Self {
        MnDriver {
            store: None,
            project: None,
            forbid_codegen: false,
            test_omit_collections_runtime: false,
            resource_knobs: Default::default(),
            last_collections_run: None,
            last_closures_run: None,
            cache_mode: CacheMode::Reuse,
            last_publication: std::collections::HashMap::new(),
            pending_source_memo: None,
            collections_exit_mode: crate::collections_lower::ExitMode::Cell,
            collections_lang_error: false,
            collections_lang_nonce: 0,
            foreign_language: None,
            lang_nonce: 0,
            last_source_memo: std::collections::HashMap::new(),
        }
    }

    pub fn with_store(root: &Path, project: &str) -> Result<Self, MnError> {
        Ok(MnDriver {
            store: Some(
                ManagedStore::open(root).map_err(|e| MnError::Infra(format!("store open: {e}")))?,
            ),
            project: Some(project.to_string()),
            forbid_codegen: false,
            test_omit_collections_runtime: false,
            resource_knobs: Default::default(),
            last_collections_run: None,
            last_closures_run: None,
            cache_mode: CacheMode::Reuse,
            last_publication: std::collections::HashMap::new(),
            pending_source_memo: None,
            collections_exit_mode: crate::collections_lower::ExitMode::Cell,
            collections_lang_error: false,
            collections_lang_nonce: 0,
            foreign_language: None,
            lang_nonce: 0,
            last_source_memo: std::collections::HashMap::new(),
        })
    }

    /// Attach an ALREADY-OPENED store (the caller owns the open policy —
    /// e.g. `read-only` requires `open_existing` semantics so a missing
    /// root is a typed refusal, never a fresh store).
    pub fn with_managed_store(store: ManagedStore, project: &str) -> Self {
        MnDriver {
            store: Some(store),
            project: Some(project.to_string()),
            forbid_codegen: false,
            test_omit_collections_runtime: false,
            resource_knobs: Default::default(),
            last_collections_run: None,
            last_closures_run: None,
            cache_mode: CacheMode::Reuse,
            last_publication: std::collections::HashMap::new(),
            pending_source_memo: None,
            collections_exit_mode: crate::collections_lower::ExitMode::Cell,
            collections_lang_error: false,
            collections_lang_nonce: 0,
            foreign_language: None,
            lang_nonce: 0,
            last_source_memo: std::collections::HashMap::new(),
        }
    }

    /// One full request. `entry` is the HIR def id of the entry function
    /// (e.g. `d_main`); `workdir` receives the staged build products.
    pub fn request(
        &mut self,
        src: &str,
        entry: &str,
        caps: &[String],
        workdir: &Path,
        trace_lib: Option<&Path>,
    ) -> MnRequest {
        let mut obs = Obs::default();
        let result = if src.len() > MAX_INPUT_BYTES {
            Err(MnError::Unsupported(
                "input-size",
                format!("source is {} bytes, above the frozen input cap", src.len()),
            ))
        } else {
            // PLAN-1017: the A17 source memo first — a fully-hot request
            // (identical source/entry/caps under the current pipeline axes)
            // rebuilds from the recorded manifest instead of re-running the
            // whole-source frontend. `None` is a clean miss: the full
            // pipeline below is the only authority on a miss.
            match self.try_source_memo(src, entry, caps, workdir, trace_lib, &mut obs) {
                Ok(Some(hit)) => Ok(hit),
                Ok(None) => {
                    let compiled = obs.span("frontend", |o| {
                        compile_escalating(src, caps).map_err(|failure| {
                            o.counter("frontend_reject", 1);
                            // PLAN-911: the operation's own typed snapshot
                            // rides the error; `code()`/`message()` stay the
                            // legacy projection.
                            sd::mn_error_from_compile_failure(
                                src,
                                "mn.at",
                                failure,
                                sd::Operation::cold(src),
                            )
                        })
                    });
                    // PLAN-1017: arm the A17 memo context — build_arm
                    // persists source→manifest at its manifest-publication
                    // site (with the same ordered-supersede discipline).
                    // Read-only stores nothing; the pending slot is always
                    // cleared afterwards so a failed build can never leak a
                    // stale context into the next request.
                    if let (Some(_), true) =
                        (self.store.as_ref(), self.cache_mode != CacheMode::ReadOnly)
                    {
                        self.pending_source_memo =
                            Some((sha256_hex(src.as_bytes()), caps.to_vec()));
                    }
                    let ran = compiled.and_then(|compiled| {
                        let snapshot = ace_av_core::contract::fnv1a64(src.as_bytes());
                        self.run_arm(
                            compiled.arm(),
                            compiled.checked(),
                            entry,
                            workdir,
                            trace_lib,
                            snapshot,
                            &mut obs,
                        )
                    });
                    self.pending_source_memo = None;
                    ran
                }
                Err(e) => Err(e),
            }
        };
        MnRequest::of(result, obs, workdir)
    }

    /// PLAN-1163: one language-lane request — compile the ordinary Auto source
    /// through the AV language frontend and run it through the language arm
    /// (auto-language lowering -> units -> COFF -> link -> real PE -> exit).
    /// No source memo: the lane's identity axes are still being established.
    pub fn request_language(
        &mut self,
        src: &str,
        entry: &str,
        caps: &[String],
        workdir: &Path,
        trace_lib: Option<&Path>,
    ) -> MnRequest {
        self.request_language_with(src, "mn.at", entry, caps, workdir, trace_lib, None)
    }

    /// PLAN-1164 (T-02 / T-04): language-lane request supporting explicit
    /// module path (`.at` vs `.as` auto-script dialect) and optional prepared
    /// foreign provider link closure (`use.rs` / `use.c`).
    #[allow(clippy::too_many_arguments)]
    pub fn request_language_with(
        &mut self,
        src: &str,
        module_path: &str,
        entry: &str,
        caps: &[String],
        workdir: &Path,
        trace_lib: Option<&Path>,
        foreign: Option<LanguageForeignLink>,
    ) -> MnRequest {
        let mut obs = Obs::default();
        self.foreign_language = None;
        let result = if src.len() > MAX_INPUT_BYTES {
            Err(MnError::Unsupported(
                "input-size",
                format!("source is {} bytes, above the frozen input cap", src.len()),
            ))
        } else {
            let compiled = match &foreign {
                Some(f) => compile_language_foreign(src, module_path, caps, &f.environment),
                None => compile_language(src, module_path, caps),
            };
            compiled
                .map_err(|failure| {
                    obs.counter("frontend_reject", 1);
                    sd::mn_error_from_compile_failure(
                        src,
                        module_path,
                        failure,
                        sd::Operation::cold(src),
                    )
                })
                .and_then(|compiled| {
                    self.foreign_language = foreign;
                    let snapshot = ace_av_core::contract::fnv1a64(src.as_bytes());
                    let r = self.run_arm(
                        compiled.arm(),
                        compiled.checked(),
                        entry,
                        workdir,
                        trace_lib,
                        snapshot,
                        &mut obs,
                    );
                    self.foreign_language = None;
                    r.map_err(|e| match e {
                        MnError::MirVerify {
                            code,
                            message,
                            span,
                        } => sd::mn_error_from_mir_verify(
                            src,
                            module_path,
                            &code,
                            message,
                            span,
                            sd::Operation::cold(src),
                        ),
                        other => other,
                    })
                })
        };
        self.foreign_language = None;
        MnRequest::of(result, obs, workdir)
    }

    /// PLAN-1171 (T-04): multi-file / package language-lane request using the
    /// shared `compile_package_product_auto_prepared` front door.
    #[allow(clippy::too_many_arguments)]
    pub fn request_language_project(
        &mut self,
        entry_path: &str,
        files: std::collections::BTreeMap<String, String>,
        entry: &str,
        caps: &[String],
        workdir: &Path,
        trace_lib: Option<&Path>,
    ) -> MnRequest {
        let mut obs = Obs::default();
        self.foreign_language = None;
        let total_bytes: usize = files.values().map(|s| s.len()).sum();
        let entry_src = files.get(entry_path).cloned().unwrap_or_default();
        let result = if total_bytes > MAX_INPUT_BYTES {
            Err(MnError::Unsupported(
                "input-size",
                format!("project source is {total_bytes} bytes, above the frozen input cap"),
            ))
        } else {
            compile_language_project(entry_path, files, caps)
                .map_err(|(failing_path, failing_src, failure)| {
                    obs.counter("frontend_reject", 1);
                    sd::mn_error_from_compile_failure(
                        &failing_src,
                        &failing_path,
                        failure,
                        sd::Operation::cold(&failing_src),
                    )
                })
                .and_then(|compiled| {
                    let snapshot = ace_av_core::contract::fnv1a64(entry_src.as_bytes());
                    self.run_arm(
                        compiled.arm(),
                        compiled.checked(),
                        entry,
                        workdir,
                        trace_lib,
                        snapshot,
                        &mut obs,
                    )
                    .map_err(|e| match e {
                        MnError::MirVerify {
                            code,
                            message,
                            span,
                        } => sd::mn_error_from_mir_verify(
                            &entry_src,
                            entry_path,
                            &code,
                            message,
                            span,
                            sd::Operation::cold(&entry_src),
                        ),
                        other => other,
                    })
                })
        };
        MnRequest::of(result, obs, workdir)
    }

    /// PLAN-1017: serve one request from the A17 source memo. On a hit the
    /// whole-source frontend (the measured dominant cost of fully-hot
    /// turnaround legs — ~1.9s of a ~3.6s hit request) is skipped; the
    /// recorded link manifest is restored and every unit re-admits from
    /// its bytes through the worker-restore discipline (symbol recompute,
    /// sha/len binding, envelope admission), then the wrapper is re-emitted
    /// and the closure really links and really runs. Any miss signal — no
    /// memo, foreign carrier, toolchain drift (manifest link axes vs the
    /// current identities), missing/foreign unit — returns `Ok(None)` and
    /// the caller runs the full pipeline, which is always correct.
    #[allow(clippy::too_many_arguments)]
    fn try_source_memo(
        &mut self,
        src: &str,
        entry: &str,
        caps: &[String],
        workdir: &Path,
        trace_lib: Option<&Path>,
        obs: &mut Obs,
    ) -> Result<Option<(Option<i32>, Vec<u8>, Vec<u8>, String, Option<String>)>, MnError> {
        let Some(store) = self.store.as_ref() else {
            return Ok(None);
        };
        if self.cache_mode == CacheMode::Fresh {
            // `fresh` never READS old state — the memo included.
            return Ok(None);
        }
        let src_sha = sha256_hex(src.as_bytes());
        let Some(manifest_id) = cache::get_source_memo(store, &src_sha, entry, caps)? else {
            return Ok(None);
        };
        let Some(art) = store
            .get_artifact_by_id(&manifest_id)
            .map_err(|e| MnError::Infra(format!("memo manifest get: {e}")))?
        else {
            return Ok(None);
        };
        let manifest = match cache::parse_link_manifest(&art.payload) {
            Ok(m) => m,
            Err(_) => return Ok(None),
        };
        if manifest.abi != MN_ABI || manifest.target != MN_TARGET {
            return Ok(None);
        }
        // Toolchain drift: the manifest's link axes must equal the CURRENT
        // identities — a memo from another toolchain is a miss, not a serve.
        let (lld_sha, sdk_tag, k32_sha) =
            obs.span("link_identity", |_| link_driver::link_identities())?;
        if manifest.lld_sha != lld_sha
            || manifest.sdk_tag != sdk_tag
            || manifest.kernel32_sha != k32_sha
        {
            obs.counter("source_memo_drift", 1);
            return Ok(None);
        }
        let trace_lib_sha = match trace_lib {
            Some(p) => Some(link_driver::file_identity(p)?),
            None => None,
        };
        if manifest.trace_lib_sha != trace_lib_sha {
            return Ok(None);
        }
        let needs_text_runtime = manifest.text_lib_sha.is_some();
        let text_lib: Option<std::path::PathBuf> = if needs_text_runtime {
            Some(ace_av::text_runtime::text_runtime_lib().map_err(MnError::Infra)?)
        } else {
            None
        };
        let text_lib_sha = match &text_lib {
            Some(p) => Some(link_driver::file_identity(p)?),
            None => None,
        };
        if manifest.text_lib_sha != text_lib_sha {
            return Ok(None);
        }

        // Re-admit every unit from its bytes (the worker-restore
        // discipline). Any admission failure is a miss back to the full
        // pipeline — a memo hit never bypasses admission.
        let mut objects: Vec<ObjectInput> = Vec::with_capacity(manifest.units.len());
        for u in &manifest.units {
            let want = crate::symbols::function_symbol(&u.meta.owner, &u.meta.unit);
            if want != u.meta.symbol {
                return Ok(None);
            }
            let bytes = match cache::get_unit_coff_by_id(store, &u.meta, &u.artifact_id) {
                Ok(b) => b,
                Err(_) => return Ok(None),
            };
            if cache::content_hash(&bytes) != u.sha256 || bytes.len() != u.len {
                return Ok(None);
            }
            obs.counter("cache_hit_coff", 1);
            obs.ledger.charge(Partition::Io, bytes.len() as u64);
            objects.push(ObjectInput {
                name: u.meta.unit.clone(),
                bytes,
            });
        }

        // Re-publish the manifest idempotently + the ordered-publication
        // bookkeeping, mirroring build_arm exactly (same key → same
        // artifact id; a repeat request keeps the same publication state).
        let persist = self.cache_mode != CacheMode::ReadOnly;
        let mut manifest_artifact_id = None;
        if persist {
            obs.ledger
                .charge(Partition::Staging, manifest.render().len() as u64);
            let id = obs.span("manifest_persist", |o| {
                o.counter("link_manifests_persisted", 1);
                o.counter("store_puts", 1);
                cache::put_link_manifest(store, self.project.as_deref(), &manifest)
            })?;
            if let Some(project) = self.project.as_deref() {
                let key = (
                    project.to_string(),
                    manifest.owner.module.clone(),
                    manifest.entry.clone(),
                );
                if let Some(prev) = self.last_publication.insert(key.clone(), id.clone()) {
                    let _ = store.remove_root(project, "soft", &prev);
                }
            }
            manifest_artifact_id = Some(id);
        }
        let fp = manifest.fingerprint();

        // Wrapper + real link (every memo hit really links and really runs —
        // a cached PASS is never a substitute for execution, §9.4).
        let wrapper = obs.span("codegen", |o| {
            o.counter("codegen_emit_wrappers", 1);
            emit::emit_wrapper_coff(&manifest.entry_symbol)
        })?;
        obs.ledger.charge(Partition::Staging, wrapper.len() as u64);
        let mut support_libs: Vec<std::path::PathBuf> = Vec::new();
        if let Some(t) = trace_lib {
            support_libs.push(t.to_path_buf());
        }
        if let Some(t) = &text_lib {
            support_libs.push(t.clone());
        }
        let linked = obs.span("link", |o| {
            o.counter("link_invocations", 1);
            link_driver::link_only(
                &objects,
                &wrapper,
                START_SYMBOL,
                workdir,
                &support_libs,
                &format!("manifest-fp {fp}\nunits {}\n", manifest.units.len()),
            )
        })?;
        // Ledger peaks enter the observable trace (mirrors build_arm).
        let peaks = obs.ledger.peaks();
        let peak_total = obs.ledger.peak_total();
        for (i, name) in crate::resources::PARTITION_NAMES.iter().enumerate() {
            obs.counter(&format!("ledger_peak_{name}"), peaks[i] as u64);
        }
        obs.counter("ledger_peak_total", peak_total as u64);
        let run = obs.span("run", |o| {
            o.counter("run_invocations", 1);
            link_driver::run_pe(
                &linked.exe_path,
                RUN_BUDGET,
                CaptureCaps {
                    stdout_max: STREAM_CAP,
                    stderr_max: STREAM_CAP,
                },
            )
        })?;
        obs.counter("mn_runs", 1);
        obs.counter("source_memo_hits", 1);
        Ok(Some((
            run.exit_code,
            run.stdout,
            run.stderr,
            fp,
            manifest_artifact_id,
        )))
    }

    /// PLAN-911: the frontend gate of a whole-request candidate — the SAME
    /// escalating source compile `request()` runs, and NOTHING else (zero
    /// codegen/link/run, zero guest production). Used by the worker's
    /// strict-mode per-candidate fallback gate so a materialized edit's
    /// real semantic failure stops the sequence at ITS candidate instead
    /// of being discovered after the whole tail was applied. This is not
    /// a second compile to "recover" a cause: each candidate is compiled
    /// exactly once, here or by the request that runs it.
    pub fn check_source(&mut self, src: &str, caps: &[String]) -> Result<(), MnError> {
        if src.len() > MAX_INPUT_BYTES {
            return Err(MnError::Unsupported(
                "input-size",
                format!("source is {} bytes, above the frozen input cap", src.len()),
            ));
        }
        compile_escalating(src, caps)
            .map(|_| ())
            .map_err(|failure| {
                sd::mn_error_from_compile_failure(src, "mn.at", failure, sd::Operation::cold(src))
            })
    }

    /// PLAN-1000 F-1000-01 (owner option a): a response-side NAMED trap
    /// observation for a production run that ended in the frozen
    /// unlabelled exit 70 with empty streams. The SAME source re-runs the
    /// identical escalating frontend / MIR verify / unit-split pipeline,
    /// then lowers in `LowerMode::TrapProbe` (the production `Numeric`
    /// value surface with reason-carrying trap branches into the typed
    /// runtime's `mn_typed_trap`) and links + runs ONCE in `workdir`
    /// against the typed-entry runtime. The probe build is a distinct
    /// observation object: it never enters the A09'/A10' caches or any
    /// manifest, and the production objects keep their frozen bytes. Only
    /// the pure-value arms (Scalar/Core via `Arm::Scalar`, Numeric) are
    /// probeable; data/owned arms honestly return no observation.
    pub fn trap_probe(
        &mut self,
        src: &str,
        entry: &str,
        caps: &[String],
        workdir: &Path,
        trace_lib: Option<&Path>,
    ) -> Result<Option<u32>, MnError> {
        let compiled = compile_escalating(src, caps).map_err(|failure| {
            sd::mn_error_from_compile_failure(src, "mn.at", failure, sd::Operation::cold(src))
        })?;
        let arm = compiled.arm();
        if !matches!(arm, Arm::Scalar | Arm::Numeric) {
            return Ok(None);
        }
        let checked = compiled.checked();
        let snapshot = ace_av_core::contract::fnv1a64(src.as_bytes());
        let module = match arm {
            Arm::Scalar => ace_lowering::lower_checked(checked, entry, snapshot),
            Arm::Numeric => ace_lowering::lower_checked_closures(checked, entry, snapshot),
            _ => unreachable!("checked above"),
        }
        .map_err(|e| match e {
            ace_lowering::AdapterError::Unsupported { message, .. }
            | ace_lowering::AdapterError::Invalid { message, .. } => {
                MnError::Unsupported("trap-probe", message)
            }
            ace_lowering::AdapterError::Resource { message, .. } => {
                MnError::Resource("trap-probe", message)
            }
        })?;
        let checked_mir = verify_mir(&module)
            .map_err(|e| MnError::Unsupported("trap-probe", format!("mir: {e:?}")))?;
        let units = ace_av::cache::split_units(checked_mir.module())
            .map_err(|e| MnError::Backend(format!("trap-probe split: {e}")))?;
        let mut objects = Vec::with_capacity(units.len());
        for unit in &units {
            let object = emit::emit_unit_coff_trap_probe(unit)?;
            objects.push(ObjectInput {
                name: object.symbol,
                bytes: object.bytes,
            });
        }
        let entry_unit = units
            .iter()
            .find(|u| u.funcs[0].name == entry)
            .ok_or_else(|| {
                MnError::Unsupported("trap-probe", format!("entry unit `{entry}` absent"))
            })?;
        let entry_meta = cache::CoffMeta::for_unit(entry_unit, cache::unit_fp(entry_unit))?;
        let entry_symbol = entry_meta.symbol;
        let wrapper = emit::emit_wrapper_coff(&entry_symbol)?;
        let runtime = crate::typed_runtime::prepare(None)?;
        let mut support = vec![runtime.library];
        if let Some(t) = trace_lib {
            support.push(t.to_path_buf());
        }
        let linked = link_driver::link_only(
            &objects,
            &wrapper,
            START_SYMBOL,
            workdir,
            &support,
            "plan1000-trap-probe/1",
        )?;
        let run = link_driver::run_pe(
            &linked.exe_path,
            RUN_BUDGET,
            CaptureCaps {
                stdout_max: STREAM_CAP,
                stderr_max: STREAM_CAP,
            },
        )?;
        // The probe PE never read a request frame, so the response frame
        // echoes zero sig/nonce; only STATUS+reason matter here. Any other
        // outcome (value frame, resource/error frame, bad exit) is the
        // honest absence of a named trap.
        match crate::typed_entry::admit_frame_and_exit(&run.stdout, run.exit_code) {
            Ok((_, _, crate::typed_entry::TypedOutcome::Trap { reason }))
                if crate::typed_entry::trap_label(reason).is_some() =>
            {
                Ok(Some(reason))
            }
            _ => Ok(None),
        }
    }

    /// PLAN-871 backend entry: run the SAME mn pipeline from a
    /// pre-checked module (the caller owns the frontend — the ac-case
    /// worker's direct/backend arms, the ac-native CLI and the shadow gate
    /// all arrive here with their own Checked HIR). `snapshot` is the
    /// caller's content identity (source bytes or canonical atom text).
    pub fn request_checked(
        &mut self,
        checked: &ace_core::verify::CheckedModule,
        entry: &str,
        workdir: &Path,
        trace_lib: Option<&Path>,
        snapshot: u64,
    ) -> MnRequest {
        let mut obs = Obs::default();
        let arm = arm_of_domain(checked.bundle().domain);
        let result = match arm {
            Some(arm) => self.run_arm(arm, checked, entry, workdir, trace_lib, snapshot, &mut obs),
            None => Err(MnError::Unsupported(
                "domain",
                format!(
                    "HIR domain `{}` is outside the mn lowering arms",
                    checked.bundle().domain.as_str()
                ),
            )),
        };
        MnRequest::of(result, obs, workdir)
    }

    /// Build + contained run (the source front door and the shadow gate):
    /// [`MnDriver::build_arm`] then the same contained executor the link
    /// driver uses — a run failure is INFRA, the published evidence stays.
    #[allow(clippy::too_many_arguments)]
    fn run_arm(
        &mut self,
        arm: Arm,
        checked: &ace_core::verify::CheckedModule,
        entry: &str,
        workdir: &Path,
        trace_lib: Option<&Path>,
        snapshot: u64,
        obs: &mut Obs,
    ) -> Result<(Option<i32>, Vec<u8>, Vec<u8>, String, Option<String>), MnError> {
        let entry = effective_language_entry(arm, checked, entry);
        // PLAN-964: closures-family Numeric modules run through the closures
        // lane (build + execute in one transaction — the run/observe half
        // differs from the generic lane's bare ExitProcess wrapper).
        if matches!(arm, Arm::Numeric | Arm::Language) {
            let lowered = match arm {
                Arm::Language => {
                    ace_lowering::lower_checked_auto_language(checked, entry, snapshot)
                }
                _ => ace_lowering::lower_checked_closures(checked, entry, snapshot),
            };
            let module = lowered.map_err(|e| match e {
                ace_lowering::AdapterError::Unsupported { message, .. }
                | ace_lowering::AdapterError::Invalid { message, .. } => {
                    MnError::Unsupported("adapter", message)
                }
                ace_lowering::AdapterError::Resource { message, .. } => {
                    MnError::Resource("adapter", message)
                }
            })?;
            if arm == Arm::Language {
                if let Err(MirVerifyError::Invalid {
                    code,
                    message,
                    span,
                }) = verify_mir(&module)
                {
                    return Err(MnError::MirVerify {
                        code,
                        message,
                        span: span.map(|s| (s.start as usize, s.end as usize)),
                    });
                }
            }
            if closures::module_has_closure_instructions(&module) {
                let units = if arm == Arm::Language {
                    let caps = ace_lowering::hir_adapter::base_capabilities(checked);
                    closures::units_from_checked_with_platform(
                        checked, snapshot, &caps, true, false, entry,
                    )?
                } else {
                    closures::units_from_checked(checked, snapshot)?
                };
                let (build, run) = self.closures_units_inner(
                    &units,
                    "",
                    entry,
                    workdir,
                    trace_lib,
                    obs,
                    true,
                    arm == Arm::Language,
                    false,
                )?;
                let run = run.ok_or_else(|| {
                    MnError::Infra("closures candidate did not execute".to_string())
                })?;
                return Ok((
                    run.exit_code,
                    run.stdout,
                    run.stderr,
                    build.manifest_fp,
                    build.manifest_artifact_id,
                ));
            }
            // PLAN-1170 T-03: an ordinary-language module that carries
            // scheduler operations AND language-error edges takes the
            // scheduler route (the cell lanes admit no SCHED_*
            // instruction): a `fail` in a task body used to be classified
            // "collections" by the LangFail predicate and die on the SCHED_*
            // rejection. Every other scheduler module keeps its lane.
            let sched_lane_module = arm == Arm::Language
                && sched::module_has_sched_instructions(&module)
                && crate::collections_lower::module_has_error_edges(&module);
            if !sched_lane_module
                && (collections::module_has_collections_instructions(&module)
                    || (arm == Arm::Language
                        && collections::module_has_dynamic_value_face(&module)))
            {
                let units = ace_av::cache::split_units(&module)
                    .map_err(|e| MnError::Backend(format!("unit split: {e}")))?;
                let (build, run) = self.collections_units_inner(
                    &units,
                    "",
                    entry,
                    workdir,
                    None,
                    obs,
                    true,
                    arm == Arm::Language,
                )?;
                let run = run.ok_or_else(|| {
                    MnError::Infra("collections candidate did not execute".to_string())
                })?;
                return Ok((
                    run.exit_code,
                    run.stdout,
                    run.stderr,
                    build.manifest_fp,
                    build.manifest_artifact_id,
                ));
            }
        }
        let build = self.build_arm(
            arm,
            checked,
            entry,
            workdir,
            trace_lib,
            None,
            snapshot,
            &[],
            obs,
        )?;
        let run = obs.span("run", |o| {
            o.counter("run_invocations", 1);
            link_driver::run_pe(
                &build.exe_path,
                RUN_BUDGET,
                CaptureCaps {
                    stdout_max: STREAM_CAP,
                    stderr_max: STREAM_CAP,
                },
            )
        })?;
        obs.counter("mn_runs", 1);
        Ok((
            run.exit_code,
            run.stdout,
            run.stderr,
            build.manifest_fp,
            build.manifest_artifact_id,
        ))
    }

    /// The backend pipeline shared by the source front door and
    /// [`MnDriver::request_checked`]: lower arm → MIR verify → split →
    /// A09' cache → A10' manifest → wrapper + real link (no run).
    #[allow(clippy::too_many_arguments)]
    fn build_arm(
        &mut self,
        arm: Arm,
        checked: &ace_core::verify::CheckedModule,
        entry: &str,
        workdir: &Path,
        trace_lib: Option<&Path>,
        support_override: Option<&Path>,
        snapshot: u64,
        grants: &[String],
        obs: &mut Obs,
    ) -> Result<MnBuild, MnError> {
        // PLAN-964: the Numeric lane also links the text runtime — FStr
        // (TextConcat/TextDisplay/StrCmp) lowers to the text-runtime calls
        // on this lane; closures-family modules route to the closures lane
        // before this point, so `arm == Arm::Numeric` here means the
        // generic lane.
        let needs_text_runtime =
            matches!(arm, Arm::Owned) || matches!(arm, Arm::Numeric | Arm::Language);
        // An explicit `--support-lib` means the DOMAIN runtime library on
        // owned (text/text-record) rows and the trace support library on
        // every other arm — the same split the retiring CLI had (PLAN-871
        // T-02 F4 item 4). Text runtime stays auto-located when absent.
        let (trace_lib, text_override) = if needs_text_runtime {
            (trace_lib, support_override)
        } else {
            (support_override.or(trace_lib), None)
        };

        // ---- HIR → MIR (798 public adapter) + verify ---------------------
        let mut module = obs.span("mir_lower", |o| {
            let r = match arm {
                Arm::Scalar => ace_lowering::lower_checked(checked, entry, snapshot),
                Arm::Data => ace_lowering::lower_checked_data(checked, entry, snapshot),
                Arm::Owned => ace_lowering::lower_checked_owned(checked, entry, snapshot),
                Arm::Numeric => ace_lowering::lower_checked_closures(checked, entry, snapshot),
                Arm::Language => {
                    ace_lowering::lower_checked_auto_language(checked, entry, snapshot)
                }
            };
            r.map_err(|e| {
                o.counter("mir_reject", 1);
                match e {
                    ace_lowering::AdapterError::Unsupported { message, .. }
                    | ace_lowering::AdapterError::Invalid { message, .. } => {
                        MnError::Unsupported("adapter", message)
                    }
                    ace_lowering::AdapterError::Resource { message, .. } => {
                        MnError::Resource("adapter", message)
                    }
                }
            })
        })?;
        // PLAN-1147 T-02: the AUTHORIZATION boundary of the ordinary native
        // lane (the closures-family arms — an ordinary package project lowers
        // through `Arm::Numeric`). Every platform import the checked program
        // lowers to must be covered by an explicit caller grant; a missing one
        // is the named `host.unauthorized` rejection BEFORE any unit is
        // lowered, admitted, emitted, linked or run (no PE exists, so no
        // file/memory/process side effect can). Only the GRANTED-AND-NEEDED
        // capabilities ride on (an unused grant never enters the MIR): they
        // join the module capability list here and the per-function units
        // below, so MIR admission (`platform_io::validate_import`) re-checks
        // every platform import against them. No grants = the default: the
        // check stays where it was (MIR admission, exact T-01 diagnostic).
        let capability_lane = matches!(arm, Arm::Numeric | Arm::Language) && !grants.is_empty();
        let closures_platform_candidate = matches!(arm, Arm::Numeric | Arm::Language)
            && (closures::module_has_closure_instructions(&module)
                || closures::module_has_container_instructions(&module)
                || (arm == Arm::Numeric && capability_lane && !module.host_imports.is_empty()));
        let granted_caps: Vec<String> = if capability_lane {
            if arm == Arm::Numeric && closures_platform_candidate {
                authorize_reachable_platform_imports(&module, entry, grants)?
            } else {
                authorize_platform_imports(&module, grants)?
            }
        } else {
            Vec::new()
        };
        for cap in &granted_caps {
            if !module.capabilities.iter().any(|c| c == cap) {
                module.capabilities.push(cap.clone());
            }
        }
        // PLAN-964: a Numeric module that exercises the CLOSURE surface
        // (create/indirect-call/env instructions) routes through the
        // closures lane — the collections runtime + closures emitter own
        // that vocabulary; the generic lane keeps its frozen
        // scalar/data/owned admission (a closure-source build otherwise
        // dies in the slot plan).
        if closures_platform_candidate {
            let units = if arm == Arm::Language {
                let mut caps = ace_lowering::hir_adapter::base_capabilities(checked);
                caps.extend(granted_caps.iter().cloned());
                closures::units_from_checked_with_platform(
                    checked, snapshot, &caps, true, false, entry,
                )?
            } else if capability_lane {
                // PLAN-1147 T-02: the ordinary project's per-function units
                // carry the whole module's base capabilities plus the
                // granted-and-needed platform capabilities, so MIR admission
                // (`platform_io::validate_import`) sees them on every unit.
                let mut caps = ace_lowering::hir_adapter::base_capabilities(checked);
                caps.extend(granted_caps.iter().cloned());
                closures::units_from_checked_with_platform(
                    checked, snapshot, &caps, false, true, entry,
                )?
            } else {
                closures::units_from_checked(checked, snapshot)?
            };
            // PLAN-1147 T-02b (ruling 6a): the ordinary package project takes
            // the checked platform-call route only when the caller supplied
            // capabilities AND the module actually carries platform imports;
            // the default entry (no grants) stays frozen byte-for-byte.
            let platform_route =
                capability_lane && !module.host_imports.is_empty();
            let (build, _) = self.closures_units_inner(
                &units,
                "",
                entry,
                workdir,
                trace_lib,
                obs,
                false,
                arm == Arm::Language,
                platform_route,
            )?;
            return Ok(build);
        }
        // PLAN-1170 T-03: see `request_language` — a scheduler module with
        // language-error edges takes the scheduler route below.
        let sched_lane_module = arm == Arm::Language
            && sched::module_has_sched_instructions(&module)
            && crate::collections_lower::module_has_error_edges(&module);
        if matches!(arm, Arm::Numeric | Arm::Language)
            && !sched_lane_module
            && (collections::module_has_collections_instructions(&module)
                || (arm == Arm::Language && collections::module_has_dynamic_value_face(&module)))
        {
            let units = ace_av::cache::split_units(&module)
                .map_err(|e| MnError::Backend(format!("unit split: {e}")))?;
            let (build, _) = self.collections_units_inner(
                &units,
                "",
                entry,
                workdir,
                None,
                obs,
                false,
                arm == Arm::Language,
            )?;
            return Ok(build);
        }
        let checked_mir = obs.span("mir_verify", |o| {
            verify_mir(&module).map_err(|e| {
                o.counter("mir_verify_reject", 1);
                let code = match &e {
                    MirVerifyError::Unsupported { code, .. } => format!("mir.{code}"),
                    MirVerifyError::Invalid { code, .. } => format!("mir.{code}"),
                    MirVerifyError::Resource { kind, .. } => kind.code().to_string(),
                };
                MnError::Unsupported("mir", format!("{code}: {e:?}"))
            })
        })?;

        // ---- split into per-function units (798 delivered helper) --------
        let units = obs.span("mir_split", |_| {
            ace_av::cache::split_units(checked_mir.module())
                .map_err(|e| MnError::Backend(format!("unit split: {e}")))
        })?;
        obs.counter("mir_units_split", units.len() as u64);
        // The units stay resident for the whole request: their structural
        // heap estimate is the MIR/symbol-hot partition charge (T-05 §11).
        for u in &units {
            obs.ledger
                .charge(Partition::MirSymbol, u.heap_estimate() as u64);
        }

        let persist = self.cache_mode != CacheMode::ReadOnly;
        // PLAN-1163 (T-03): the language arm's unit objects ride the
        // language emission door (Unit token value + console/1 host calls);
        // every other arm keeps the frozen source-lane emitter.
        // PLAN-1170 (T-02): an ordinary-language module that carries
        // scheduler operations emits through the PLAN-1067 lane table (the
        // Language value surface + the real `mn.sched.runtime/1` helpers).
        let sched_lane =
            arm == Arm::Language && sched::module_has_sched_instructions(checked_mir.module());
        let sched_ctx = if sched_lane {
            Some(
                sched::sched_callees_for(checked_mir.module(), true).map_err(|d| {
                    MnError::Unsupported("sched.value", format!("{}: {}", d.code, d.message))
                })?,
            )
        } else {
            None
        };
        // PLAN-1170 T-03 (D-1170-04): an ordinary-language program with
        // error edges propagates failures through the link's language-error
        // record (thread-local on the scheduler route). The axis rides the
        // unit cache identity (the same unit emits differently), the shim
        // object carries / forwards the record, and the wrapper reports an
        // uncaught failure.
        let lang_err = arm == Arm::Language
            && crate::collections_lower::module_has_error_edges(checked_mir.module());
        // PLAN-1170 (T-07): the nonce (error-edge shim, or always on the
        // scheduler language route) is a constant in the linked image — the
        // platform capabilities that could read it are refused by name.
        if lang_err || sched_lane {
            crate::console::admit_lang_error_channel(
                checked_mir
                    .module()
                    .host_imports
                    .iter()
                    .map(|h| h.symbol.as_str()),
            )?;
        }
        let foreign_env = if arm == Arm::Language {
            self.foreign_language
                .as_ref()
                .map(|f| f.environment.clone())
        } else {
            None
        };
        let emit_fn: &dyn Fn(&MirModule) -> Result<emit::UnitObject, MnError> =
            match (&sched_ctx, arm) {
                (Some(ctx), _) => {
                    &|unit| emit::emit_language_sched_unit_coff_with(unit, ctx, lang_err)
                }
                (None, Arm::Language) => &|unit| {
                    emit::emit_language_unit_coff_with_foreign(unit, lang_err, foreign_env.as_ref())
                },
                (None, _) => &emit::emit_unit_coff,
            };
        let meta_for = |unit: &MirModule, fp: String| {
            let mut meta = CoffMeta::for_unit(unit, fp)?;
            if lang_err {
                meta.flags.push(';');
                meta.flags.push_str(crate::console::LANG_ERROR_CACHE_AXIS);
            }
            Ok::<CoffMeta, MnError>(meta)
        };
        let (mut objects, mut entries) =
            self.collect_objects(&units, &meta_for, emit_fn, obs, None)?;
        // PLAN-1163: the console/1 host calls dispatch to the console shim
        // object (the same one the console lane links); the platform shim
        // joins when a platform call is live.
        if matches!(arm, Arm::Language) {
            let uses_host = checked_mir.module().funcs.iter().any(|f| {
                f.blocks.iter().any(|b| {
                    b.instrs
                        .iter()
                        .any(|i| matches!(i, MirInstr::HostCall { .. }))
                })
            });
            if uses_host {
                objects.push(ObjectInput {
                    name: "mn-console-shim".into(),
                    bytes: crate::console::emit_console_shim_coff()?,
                });
            }
            let uses_platform = checked_mir.module().funcs.iter().any(|f| {
                f.blocks.iter().any(|b| {
                    b.instrs
                        .iter()
                        .any(|i| matches!(i, MirInstr::PlatformCall { .. }))
                })
            });
            // PLAN-1170 (T-02): the scheduler library's platform state
            // symbols resolve through the same shim on every scheduler link.
            if uses_platform || sched_lane {
                objects.push(ObjectInput {
                    name: "mn-platform-shim".into(),
                    bytes: crate::platform_io::emit_platform_shim_with_net(sched_lane)?,
                });
            }
        }
        // PLAN-1170 T-03: the language-error record + report. The scheduler
        // route's record is the runtime's thread-local one — the shim only
        // forwards to it.
        if lang_err {
            objects.push(ObjectInput {
                name: "mn-lang-error-shim".into(),
                bytes: crate::console::emit_lang_error_shim_coff(sched_lane, self.lang_nonce)?,
            });
        }

        // ---- link identities + manifest -----------------------------------
        let entry_unit = units
            .iter()
            .find(|u| u.funcs[0].name == entry)
            .ok_or_else(|| {
                MnError::Unsupported(
                    "entry",
                    format!("entry unit `{entry}` not among the split units"),
                )
            })?;
        let entry_meta = CoffMeta::for_unit(entry_unit, cache::unit_fp_for(entry_unit))?;
        // The frozen wrapper contract: the entry function is zero-param
        // with an I32-family result (freeze §3). PLAN-1163: the language
        // arm additionally admits a Unit entry (the script `fn main()`
        // form) — the wrapper calls it and exits 0. Anything else rejects
        // by name before any object is emitted.
        let mut unit_entry = false;
        {
            let sig = entry_unit.sig_of(entry_unit.funcs[0].sig).ok_or_else(|| {
                MnError::Unsupported("entry", format!("entry `{entry}` has no signature"))
            })?;
            let result_ok = match entry_unit.types.get(sig.result as usize) {
                Some(MirType::I32) | Some(MirType::Bool) | Some(MirType::Char) => true,
                Some(MirType::Unit) if matches!(arm, Arm::Language) => {
                    unit_entry = true;
                    true
                }
                _ => false,
            };
            if !sig.params.is_empty() || !result_ok {
                return Err(MnError::Unsupported(
                    "entry",
                    "entry must be zero-param with an i32-family result (wrapper contract)"
                        .to_string(),
                ));
            }
        }
        let (lld_sha, sdk_tag, k32_sha) =
            obs.span("link_identity", |_| link_driver::link_identities())?;
        let trace_lib_sha = match trace_lib {
            Some(p) => Some(link_driver::file_identity(p)?),
            None => None,
        };
        // PLAN-870: the owned domain links the landed text runtime
        // (ac.runtime.text.v1) — located/built through the shared probe
        // seam, memoized per process; data/scalar domains never do.
        // PLAN-1170 (T-02): the scheduler static library embeds the owned-text
        // runtime, so the scheduler route links that one library instead.
        let text_lib: Option<std::path::PathBuf> = if needs_text_runtime && !sched_lane {
            match text_override {
                Some(p) => Some(p.to_path_buf()),
                None => Some(ace_av::text_runtime::text_runtime_lib().map_err(MnError::Infra)?),
            }
        } else {
            None
        };
        let text_lib_sha = match &text_lib {
            Some(p) => Some(link_driver::file_identity(p)?),
            None => None,
        };
        // Deterministic manifest unit order (declaration identity, not
        // link order — the symbol scheme is order-independent).
        entries.sort_by(|a, b| a.meta.unit.cmp(&b.meta.unit));
        let manifest = LinkManifest {
            owner: checked_mir.module().owner.clone(),
            entry: entry.to_string(),
            entry_symbol: entry_meta.symbol.clone(),
            abi: MN_ABI.to_string(),
            target: MN_TARGET.to_string(),
            units: entries,
            lld_sha,
            sdk_tag,
            kernel32_sha: k32_sha,
            trace_lib_sha,
            text_lib_sha,
        };
        // Manifest render: index/codec staging for the closure record.
        obs.ledger
            .charge(Partition::Staging, manifest.render().len() as u64);
        let fp = manifest.fingerprint();
        let mut manifest_artifact_id = None;
        // read-only: the closure is recomputed and linked, never published
        // (T-02 F5: read-only consumes hits, publishes nothing).
        if let (Some(store), true) = (&self.store, persist) {
            let id = obs.span("manifest_persist", |o| {
                o.counter("link_manifests_persisted", 1);
                o.counter("store_puts", 1);
                cache::put_link_manifest(store, self.project.as_deref(), &manifest)
            })?;
            // Ordered publication (787 R3-03): the new revision is rooted
            // by its put; the superseded revision's soft root drops now.
            // The current closure stays live via the manifest `required`
            // edges; stale revisions become GC-reclaimable.
            if let Some(project) = self.project.as_deref() {
                let key = (
                    project.to_string(),
                    manifest.owner.module.clone(),
                    manifest.entry.clone(),
                );
                if let Some(prev) = self.last_publication.insert(key, id.clone()) {
                    let _ = store.remove_root(project, "soft", &prev);
                }
            }
            manifest_artifact_id = Some(id.clone());
            // PLAN-1017 A17: remember source→manifest for future hot rounds
            // (content-addressed; a repeated request is byte-identical by
            // construction). The memo rides the manifest's ordered
            // publication: the previous memo of the same (project, module,
            // entry) axis drops its soft root now, so superseded
            // memo→manifest→unit chains stay GC-collectable exactly like
            // bare manifests. A persist failure is OBSERVED (counter) and
            // never fails the already-committed build.
            if let Some((src_sha, caps)) = self.pending_source_memo.take() {
                match obs.span("source_memo_persist", |_| {
                    cache::put_source_memo(
                        store,
                        self.project.as_deref(),
                        &src_sha,
                        entry,
                        &caps,
                        &id,
                    )
                }) {
                    Ok(memo_id) => {
                        obs.counter("store_puts", 1);
                        if let Some(project) = self.project.as_deref() {
                            let mkey = (
                                project.to_string(),
                                manifest.owner.module.clone(),
                                manifest.entry.clone(),
                            );
                            if let Some(prev) = self.last_source_memo.insert(mkey, memo_id) {
                                let _ = store.remove_root(project, "soft", &prev);
                            }
                        }
                    }
                    Err(_) => {
                        obs.counter("source_memo_persist_failures", 1);
                    }
                }
            }
        } else {
            // Nothing will be memoized for this build — drop any stale
            // context so it can never leak into a later one.
            self.pending_source_memo = None;
        }

        // PLAN-1170 (T-02): the scheduler static library embeds the owned-text
        // runtime, so the scheduler route links that one library instead.
        let uses_platform = sched_lane
            && checked_mir.module().funcs.iter().any(|f| {
                f.blocks.iter().any(|b| {
                    b.instrs
                        .iter()
                        .any(|i| matches!(i, MirInstr::PlatformCall { .. }))
                })
            });
        let sched_lib = if sched_lane {
            let prepared = obs.span("sched_runtime", |_| crate::sched_runtime::prepare())?;
            obs.counter(
                "sched_runtime_cargo_invocations",
                prepared.cargo_invocations,
            );
            Some(prepared.library.clone())
        } else {
            None
        };
        // ---- wrapper + real multi-object link -----------------------------
        let wrapper = obs.span("codegen", |o| {
            o.counter("codegen_emit_wrappers", 1);
            // PLAN-1170 (T-02): the scheduler route always exits through the
            // orderly drain (a non-zero residue is the named `sched.leak` 72).
            if sched_lane {
                return sched::emit_sched_language_wrapper_coff(
                    &entry_meta.symbol,
                    uses_platform,
                    unit_entry,
                    lang_err,
                    self.lang_nonce,
                );
            }
            // PLAN-1163: a Unit-entry language function is called and the
            // process exits 0 (the unit-body contract); the i32 wrapper is
            // unchanged for every other entry.
            // PLAN-1170 T-03: a language-error program reports an uncaught
            // failure right after the entry returned.
            if unit_entry {
                crate::console::emit_console_wrapper_coff_with(&entry_meta.symbol, false, lang_err)
            } else if lang_err {
                emit::emit_wrapper_coff_lang_error(&entry_meta.symbol)
            } else {
                emit::emit_wrapper_coff(&entry_meta.symbol)
            }
        })?;
        obs.ledger.charge(Partition::Staging, wrapper.len() as u64);
        let mut support_libs: Vec<std::path::PathBuf> = Vec::new();
        // the scheduler library replaces the trace/text pair (it embeds text)
        if let Some(t) = &sched_lib {
            support_libs.push(t.clone());
        } else {
            if let Some(t) = trace_lib {
                support_libs.push(t.to_path_buf());
            }
            if let Some(t) = &text_lib {
                support_libs.push(t.clone());
            }
        }
        if arm == Arm::Language {
            if let Some(f) = &self.foreign_language {
                support_libs.push(f.import_lib.clone());
            }
        }
        let linked = obs.span("link", |o| {
            o.counter("link_invocations", 1);
            link_driver::link_only(
                &objects,
                &wrapper,
                START_SYMBOL,
                workdir,
                &support_libs,
                &format!("manifest-fp {fp}\nunits {}\n", manifest.units.len()),
            )
        })?;
        // PLAN-1164 (T-04): stage the prepared provider DLL beside the linked
        // PE so Windows's loader resolves the import library's runtime module.
        if arm == Arm::Language {
            if let Some(f) = &self.foreign_language {
                if let Some(exe_dir) = linked.exe_path.parent() {
                    let dst = exe_dir.join(&f.runtime_dll_name);
                    std::fs::copy(&f.runtime_dll, &dst).map_err(|e| {
                        MnError::Infra(format!(
                            "stage prepared provider dll {} -> {}: {e}",
                            f.runtime_dll.display(),
                            dst.display()
                        ))
                    })?;
                }
            }
        }
        // Ledger peaks enter the observable trace (T-05 evidence).
        let peaks = obs.ledger.peaks();
        let peak_total = obs.ledger.peak_total();
        for (i, name) in crate::resources::PARTITION_NAMES.iter().enumerate() {
            obs.counter(&format!("ledger_peak_{name}"), peaks[i] as u64);
        }
        obs.counter("ledger_peak_total", peak_total as u64);
        Ok(MnBuild {
            exe_path: linked.exe_path,
            receipt_path: linked.receipt_path,
            manifest_fp: fp,
            manifest_artifact_id,
            // Linked units, not manifest entries: an ephemeral (no-store)
            // build has no A10 unit rows yet every unit was still linked.
            units: objects.len(),
            unit_sha256: objects
                .iter()
                .map(|o| (o.name.clone(), sha256_hex(&o.bytes)))
                .collect(),
            obs: obs.clone(),
        })
    }

    /// Shared A09 lookup/admit/emit discipline for every native source family.
    pub(crate) fn collect_objects(
        &mut self,
        units: &[ace_av_core::mir::MirModule],
        meta_for: &dyn Fn(&ace_av_core::mir::MirModule, String) -> Result<CoffMeta, MnError>,
        emit_for: &dyn Fn(&ace_av_core::mir::MirModule) -> Result<emit::UnitObject, MnError>,
        obs: &mut Obs,
        known_fp: Option<&str>,
    ) -> Result<(Vec<ObjectInput>, Vec<LinkUnitEntry>), MnError> {
        if self.store.is_some()
            && crate::collections_lower::test_frame_free_omitted()
            && units
                .iter()
                .any(|unit| unit.profile == ace_av_core::contract::AV_COLLECTIONS_PROFILE)
        {
            return Err(MnError::Admit(
                "test-control-persistence",
                "intentionally incorrect collections objects require an ephemeral driver".into(),
            ));
        }
        // ---- per-unit: A09' lookup → hit(admit) | miss(codegen+persist) --
        // PLAN-871 T-05 cache modes: `fresh` never READS old units (it may
        // still publish), `read-only` reads but never publishes — a miss is
        // recomputed for real and leaves the store untouched.
        let read_cache = self.cache_mode != CacheMode::Fresh;
        let persist = self.cache_mode != CacheMode::ReadOnly;
        let mut objects: Vec<ObjectInput> = Vec::with_capacity(units.len());
        let mut entries: Vec<LinkUnitEntry> = Vec::with_capacity(units.len());
        let mut emitted_total = 0usize;
        for unit in units {
            // The fingerprint render is transient codec staging.
            let fp = if let Some(fp) = known_fp {
                if units.len() != 1 {
                    return Err(MnError::Admit(
                        "live-unit-identity",
                        "a checked fingerprint belongs to one immutable unit".into(),
                    ));
                }
                fp.to_string()
            } else if unit.profile == ace_av_core::contract::AV_COLLECTIONS_PROFILE {
                obs.span("unit_fp_render", |o| {
                    o.ledger
                        .with_charge(Partition::Staging, 4096, |_| cache::unit_fp(unit))
                })
            } else if unit.profile == ace_av_core::contract::AV_CLOSURES_PROFILE {
                // PLAN-924: the closures family's unit identity is the
                // spans-cleared ABC wire bytes (the same identity the AV
                // closures sessions compare) — the scalar render never
                // widens to closure instructions.
                obs.span("unit_fp_render", |o| {
                    o.ledger.with_charge(Partition::Staging, 4096, |_| {
                        crate::closures_layout::unit_fp(unit)
                            .expect("verified closures unit encodes")
                    })
                })
            } else {
                obs.ledger
                    .with_charge(Partition::Staging, 4096, |_| cache::unit_fp(unit))
            };
            let meta = obs.span("unit_fp", |_| meta_for(unit, fp))?;
            let entry_row: Option<LinkUnitEntry>;
            let bytes: Vec<u8>;
            match self.store.as_ref() {
                Some(store) => {
                    let found = if read_cache {
                        obs.span("cache_lookup", |_| {
                            cache::get_unit_coff_with_id(store, &meta)
                        })?
                    } else {
                        None
                    };
                    match found {
                        Some((id, b)) => {
                            obs.counter("cache_hit_coff", 1);
                            // Restored object bytes: I/O read buffers held
                            // through the link (T-05 §11 partition).
                            obs.ledger.charge(Partition::Io, b.len() as u64);
                            // The manifest binds the concrete artifact id.
                            let extra_page_ids = if unit.profile
                                == ace_av_core::contract::AV_COLLECTIONS_PROFILE
                                || unit.profile == ace_av_core::contract::AV_CLOSURES_PROFILE
                            {
                                cache::unit_coff_page_ids(store, &meta, b.len())?
                            } else {
                                vec![]
                            };
                            entry_row = Some(LinkUnitEntry {
                                sha256: cache::content_hash(&b),
                                len: b.len(),
                                artifact_id: id,
                                extra_page_ids,
                                meta: meta.clone(),
                            });
                            bytes = b;
                        }
                        None => {
                            if self.forbid_codegen {
                                return Err(MnError::Admit(
                                    "forbidden-codegen",
                                    "hit path attempted to compile (forbid_codegen seam)".into(),
                                ));
                            }
                            let obj = obs.span("codegen", |o| {
                                o.counter("codegen_emit_units", 1);
                                emit_for(unit)
                            })?;
                            emitted_total += obj.bytes.len();
                            // Emitted object bytes held for the link:
                            // lowering/codec staging (T-05 §11).
                            obs.ledger
                                .charge(Partition::Staging, obj.bytes.len() as u64);
                            let persisted = if persist {
                                let (id, extra) = obs.span("coff_persist", |o| {
                                    o.ledger.with_charge(
                                        Partition::Io,
                                        obj.bytes.len() as u64 + 512,
                                        |_| {
                                            // Unit COFFs are CACHE entries, not
                                            // publications: no project tag (a
                                            // tagged put would auto-soft-root
                                            // them and pin every revision).
                                            cache::put_unit_coff(store, None, &meta, &obj.bytes)
                                        },
                                    )
                                })?;
                                obs.counter("coff_objects_persisted", 1);
                                obs.counter("store_puts", 1);
                                Some((id, extra))
                            } else {
                                // read-only miss: real recompute, no publish.
                                obs.counter("read_only_miss", 1);
                                None
                            };
                            entry_row = persisted.map(|(id, extra)| LinkUnitEntry {
                                sha256: cache::content_hash(&obj.bytes),
                                len: obj.bytes.len(),
                                artifact_id: id,
                                extra_page_ids: extra,
                                meta: meta.clone(),
                            });
                            bytes = obj.bytes;
                        }
                    }
                }
                None => {
                    // Ephemeral: no store — the pure new-codegen path.
                    if self.forbid_codegen {
                        return Err(MnError::Admit(
                            "forbidden-codegen",
                            "hit path attempted to compile (forbid_codegen seam)".into(),
                        ));
                    }
                    let obj = obs.span("codegen", |o| {
                        o.counter("codegen_emit_units", 1);
                        emit_for(unit)
                    })?;
                    emitted_total += obj.bytes.len();
                    obs.ledger
                        .charge(Partition::Staging, obj.bytes.len() as u64);
                    entry_row = None;
                    bytes = obj.bytes;
                }
            }
            objects.push(ObjectInput {
                name: unit.funcs[0].name.clone(),
                bytes,
            });
            if let Some(e) = entry_row {
                entries.push(e);
            }
        }
        if emitted_total > MAX_REQUEST_OBJECTS_BYTES {
            return Err(MnError::Resource(
                "request-objects",
                format!("emitted objects total {emitted_total} bytes"),
            ));
        }

        Ok((objects, entries))
    }

    /// PLAN-946 (T-03): build a checked AGGREGATES-family packages product
    /// on the native collections lane — lower through the shared
    /// closures-family adapter (the 962 domain), split per-function units,
    /// and run the collections unit pipeline (the container vocabulary
    /// owner: the collections runtime + emitter). The product must carry
    /// the `av.aggregates/1` admission capability (mir_verify's precedent).
    pub fn build_collections_checked(
        &mut self,
        checked: &ace_core::verify::CheckedModule,
        entry: &str,
        workdir: &Path,
        source_identity: &str,
        snapshot: u64,
    ) -> Result<MnBuild, MnError> {
        let mut obs = Obs::default();
        let module = obs.span("adapter", |_| {
            ace_lowering::lower_checked_closures(checked, entry, snapshot)
                .map_err(|e| MnError::Unsupported("adapter", format!("{e:?}")))
        })?;
        let checked_mir = obs.span("mir_verify", |o| {
            verify_mir(&module).map_err(|e| {
                o.counter("mir_verify_reject", 1);
                MnError::Unsupported("mir", format!("{e:?}"))
            })
        })?;
        let units = obs.span("mir_split", |_| {
            ace_av::cache::split_units(checked_mir.module())
                .map_err(|e| MnError::Backend(format!("unit split: {e}")))
        })?;
        obs.counter("mir_units_split", units.len() as u64);
        let pruned = closures::prune_units(&units, entry);
        let active = if pruned.is_empty() {
            &units[..]
        } else {
            &pruned[..]
        };
        self.collections_units(
            active,
            source_identity,
            entry,
            workdir,
            None,
            &mut obs,
            false,
        )
    }

    /// Gen0 hosted packages use the collection ABI plus the Win32 platform
    /// shim. The caller prepares and pins the collection runtime separately.
    pub fn build_hosted_collections_checked(
        &mut self,
        checked: &ace_core::verify::CheckedModule,
        entry: &str,
        workdir: &Path,
        runtime_library: &Path,
        runtime_hash: &str,
        snapshot: u64,
    ) -> Result<MnBuild, MnError> {
        let mut obs = Obs::default();
        let module = obs.span("adapter", |_| {
            ace_lowering::lower_checked_closures(checked, entry, snapshot)
                .map_err(|error| MnError::Unsupported("adapter", format!("{error:?}")))
        })?;
        self.build_hosted_collections(&module, workdir, runtime_library, runtime_hash, &mut obs)
    }

    /// Build-only entry: lower through the shared MIR chain, emit per-unit
    /// COFFs, link for real, publish exe + link receipt — and STOP. The
    /// caller keeps execution (its budgets, caps and containment), which is
    /// why the worker's run leg and `ac-native build` can both use this.
    pub fn build_checked(
        &mut self,
        checked: &ace_core::verify::CheckedModule,
        entry: &str,
        workdir: &Path,
        trace_lib: Option<&Path>,
        support_override: Option<&Path>,
        snapshot: u64,
    ) -> Result<MnBuild, MnError> {
        self.build_checked_with_capabilities(
            checked,
            entry,
            workdir,
            trace_lib,
            support_override,
            snapshot,
            &[],
        )
    }

    /// PLAN-1147 T-02: [`Self::build_checked`] with the caller's EXPLICIT
    /// platform capabilities (`platform.file`, `platform.mem`, ... — the
    /// console lane's grant spelling). On the closures-family arms every
    /// platform import of the checked program lowers to must be covered by a
    /// grant or the build stops at `host.unauthorized` before anything is
    /// emitted; the granted-and-needed capabilities then ride the module and
    /// its units into MIR admission (`platform_io::validate_import`).
    /// Additive: with an empty list this IS `build_checked` (same rejection
    /// as before). Authorizing capabilities does not by itself make the
    /// closures native lane EMIT a `PlatformCall` (its instruction whitelist
    /// carries none) — see PLAN-1147 T-02.
    #[allow(clippy::too_many_arguments)]
    pub fn build_checked_with_capabilities(
        &mut self,
        checked: &ace_core::verify::CheckedModule,
        entry: &str,
        workdir: &Path,
        trace_lib: Option<&Path>,
        support_override: Option<&Path>,
        snapshot: u64,
        capabilities: &[String],
    ) -> Result<MnBuild, MnError> {
        let mut obs = Obs::default();
        let arm = arm_of_domain(checked.bundle().domain).ok_or_else(|| {
            MnError::Unsupported(
                "domain",
                format!(
                    "HIR domain `{}` is outside the mn lowering arms",
                    checked.bundle().domain.as_str()
                ),
            )
        })?;
        let entry = effective_language_entry(arm, checked, entry);
        self.build_arm(
            arm,
            checked,
            entry,
            workdir,
            trace_lib,
            support_override,
            snapshot,
            capabilities,
            &mut obs,
        )
    }
}

/// PLAN-1180 T-02 (D-1147-04 ruling (a)): authorize only the platform imports
/// actually reachable from `entry` (plus module initializers) via `Call` /
/// `CreateClosure`. Unused declarations (for example an uncalled network
/// helper or stdlib declaration) never force network capabilities or enlarge
/// the linked PE's import table; any reachable ungranted platform op is still
/// refused with `host.unauthorized` before codegen or linking.
pub(crate) fn authorize_reachable_platform_imports(
    module: &MirModule,
    entry: &str,
    grants: &[String],
) -> Result<Vec<String>, MnError> {
    use ace_av_core::mir::{CalleeRef, MirInstr};
    if module.funcs.is_empty() {
        return authorize_platform_imports(module, grants);
    }
    let grant_set: std::collections::BTreeSet<String> = grants.iter().cloned().collect();
    let mut stack: Vec<usize> = Vec::new();
    for (idx, func) in module.funcs.iter().enumerate() {
        let is_entry = func.name == entry
            || func.name.ends_with(&format!("_{entry}"))
            || func.name.ends_with(&format!(".{entry}"))
            || func.name.ends_with(&format!("::{entry}"));
        if is_entry {
            stack.push(idx);
        }
    }
    for &init_idx in &module.init {
        let i = init_idx as usize;
        if i < module.funcs.len() {
            stack.push(i);
        }
    }
    if stack.is_empty() {
        return authorize_platform_imports(module, grants);
    }
    let mut seen = vec![false; module.funcs.len()];
    let mut reachable_hosts: Vec<u32> = Vec::new();
    while let Some(idx) = stack.pop() {
        if seen[idx] {
            continue;
        }
        seen[idx] = true;
        for block in &module.funcs[idx].blocks {
            for instr in &block.instrs {
                match instr {
                    MirInstr::PlatformCall { host, .. } => {
                        if !reachable_hosts.contains(host) {
                            reachable_hosts.push(*host);
                        }
                    }
                    MirInstr::Call {
                        callee: CalleeRef::Func(target),
                        ..
                    }
                    | MirInstr::CreateClosure {
                        callee: CalleeRef::Func(target),
                        ..
                    } => {
                        let t = *target as usize;
                        if t < module.funcs.len() && !seen[t] {
                            stack.push(t);
                        }
                    }
                    MirInstr::Call {
                        callee: CalleeRef::Import(imp_idx),
                        ..
                    }
                    | MirInstr::CreateClosure {
                        callee: CalleeRef::Import(imp_idx),
                        ..
                    } => {
                        if let Some(imp) = module.imports.get(*imp_idx as usize) {
                            let bare = imp.symbol.strip_prefix("fn:").unwrap_or(&imp.symbol);
                            for (j, f) in module.funcs.iter().enumerate() {
                                if !seen[j]
                                    && !f.name.is_empty()
                                    && (bare == f.name
                                        || bare.ends_with(&format!("_{}", f.name))
                                        || bare.ends_with(&format!(".{}", f.name)))
                                {
                                    stack.push(j);
                                }
                            }
                        }
                    }
                    _ => {}
                }
            }
        }
    }
    let mut needed: Vec<String> = Vec::new();
    for host in reachable_hosts {
        let Some(h) = module.host_imports.get(host as usize) else {
            continue;
        };
        let Some(spec) = ace_av_core::platform_io::lookup_symbol(&h.symbol) else {
            continue;
        };
        if !ace_av_core::platform_io::capability_satisfied(&grant_set, spec.capability, &h.symbol) {
            return Err(MnError::Unsupported(
                "host.unauthorized",
                format!(
                    "platform capability `{}` (for `{}`) is not granted",
                    spec.capability, h.symbol
                ),
            ));
        }
        if !needed.iter().any(|c| c == spec.capability) {
            needed.push(spec.capability.to_string());
        }
    }
    Ok(needed)
}

/// PLAN-1147 T-02: the ordinary native lane's authorization check. Returns
/// the granted capabilities the lowered module actually needs (its platform
/// imports' capability keys, in first-use order, deduplicated). A platform
/// import whose capability is not granted is `host.unauthorized` — the code
/// the MIR admission uses — naming the first unauthorized symbol.
fn authorize_platform_imports(
    module: &MirModule,
    grants: &[String],
) -> Result<Vec<String>, MnError> {
    let mut needed: Vec<String> = Vec::new();
    for h in &module.host_imports {
        let Some(spec) = ace_av_core::platform_io::lookup_symbol(&h.symbol) else {
            continue;
        };
        if needed.iter().any(|c| c == spec.capability) {
            continue;
        }
        if !grants.iter().any(|g| g == spec.capability) {
            return Err(MnError::Unsupported(
                "host.unauthorized",
                format!(
                    "platform capability `{}` (for `{}`) is not granted",
                    spec.capability, h.symbol
                ),
            ));
        }
        needed.push(spec.capability.to_string());
    }
    Ok(needed)
}

/// The committed products of one mn build: the exe, its link receipt and
/// the A10' manifest identity (fingerprint + optional store artifact id).
pub struct MnBuild {
    pub exe_path: std::path::PathBuf,
    pub receipt_path: std::path::PathBuf,
    pub manifest_fp: String,
    pub manifest_artifact_id: Option<String>,
    pub units: usize,
    /// (unit name, SHA-256 of its COFF bytes) — the receipt's per-unit
    /// identity needs (PLAN-871 T-02 F4 item 2). SHA-256 here, not the
    /// internal blake3 key: the receipt is an external document.
    pub unit_sha256: Vec<(String, String)>,
    /// The build's own observation (spans/counters/ledger peaks) so a
    /// driver-layer consumer (ac-case worker, CLI receipts) reports mn's
    /// real counters instead of inventing them.
    pub obs: Obs,
}

/// Content identity seed for a lowering request (FNV-1a 64), shared with
/// the source front door so callers that only hold canonical HIR bytes
/// derive the SAME kind of snapshot.
pub fn content_snapshot(bytes: &[u8]) -> u64 {
    ace_av_core::contract::fnv1a64(bytes)
}

fn sha256_hex(bytes: &[u8]) -> String {
    use sha2::{Digest, Sha256};
    let mut h = Sha256::new();
    h.update(bytes);
    format!("{:x}", h.finalize())
}

#[cfg(test)]
mod plan1147_capability_tests {
    use super::*;
    use ace_av_core::mir::OwnerScope;

    /// A module whose host imports are exactly the platform ops the T-02
    /// ordinary-project probe uses (file open/write, mem alloc) plus one
    /// non-platform console import that the authorization ignores.
    fn module() -> MirModule {
        let mut m = MirModule::new_collections(OwnerScope {
            schema: "test".into(),
            module: "p1147".into(),
        });
        for symbol in [
            "auto.platform.file.open_w16.v1",
            "auto.platform.file.write_some.v1",
            "auto.platform.file.open_w16.v1",
            "auto.platform.mem.alloc.v1",
        ] {
            let spec = ace_av_core::platform_io::lookup_symbol(symbol).expect("platform symbol");
            m.host_imports.push(ace_av_core::mir::MirHostImport {
                category: spec.category.to_string(),
                symbol: symbol.to_string(),
                sig: 0,
                capability: spec.capability.to_string(),
                max_call_bytes: spec.max_call_bytes,
            });
        }
        m
    }

    fn grants(list: &[&str]) -> Vec<String> {
        list.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn plan1147_authorize_returns_granted_and_needed_in_first_use_order() {
        let got = authorize_platform_imports(
            &module(),
            &grants(&["platform.clock", "platform.mem", "platform.file"]),
        )
        .expect("fully granted");
        // Deduplicated, first-use order, and the UNUSED `platform.clock`
        // grant never enters the MIR.
        assert_eq!(got, grants(&["platform.file", "platform.mem"]));
    }

    #[test]
    fn plan1147_authorize_partial_grant_is_unauthorized_naming_the_symbol() {
        // The file ops are granted; the later mem op is not -> refused.
        let err = authorize_platform_imports(&module(), &grants(&["platform.file"])).unwrap_err();
        assert!(
            matches!(&err, MnError::Unsupported(code, m)
                if *code == "host.unauthorized"
                    && m.contains("platform.mem") && m.contains("auto.platform.mem.alloc.v1")),
            "{err:?}"
        );
        // The first file op is not granted -> refused on the FIRST op.
        let err = authorize_platform_imports(&module(), &grants(&["platform.mem"])).unwrap_err();
        assert!(
            matches!(&err, MnError::Unsupported(code, m)
                if *code == "host.unauthorized"
                    && m.contains("platform.file") && m.contains("auto.platform.file.open_w16.v1")),
            "{err:?}"
        );
    }

    #[test]
    fn plan1147_authorize_grantless_platform_module_is_unauthorized() {
        let err = authorize_platform_imports(&module(), &[]).unwrap_err();
        assert!(matches!(&err, MnError::Unsupported(code, _) if *code == "host.unauthorized"));
    }

    #[test]
    fn plan1147_authorize_module_without_platform_imports_needs_nothing() {
        let m = MirModule::new_collections(OwnerScope {
            schema: "test".into(),
            module: "p1147".into(),
        });
        assert_eq!(
            authorize_platform_imports(&m, &[]).unwrap(),
            Vec::<String>::new()
        );
        assert_eq!(
            authorize_platform_imports(&m, &grants(&["platform.file"])).unwrap(),
            Vec::<String>::new()
        );
    }
}

#[cfg(test)]
mod p969_audit03_tests {
    use super::*;
    use ace_core::atom_text::{Diagnostic, Span, Stage, SurfaceFact};

    fn diag(code: &str, stage: Stage, message: &str, surface: Option<SurfaceFact>) -> Diagnostic {
        let d = Diagnostic::new(stage, code, message.to_string(), Span { start: 0, end: 1 });
        match surface {
            Some(fact) => d.tagged(fact),
            None => d,
        }
    }

    /// AUDIT-03 core property: routing reads the STRUCTURED fact, never
    /// the message. Arbitrary reworded text on a tagged diagnostic still
    /// climbs; the legacy substring-matching text WITHOUT a tag stays
    /// terminal (same code, different reason).
    #[test]
    fn audit03_routing_reads_structure_not_text() {
        // Tagged + completely rewritten messages → escalates.
        assert!(is_surface_rejection(&[diag(
            "source.lex",
            Stage::Text,
            "zzz completely reworded copy zzz",
            Some(SurfaceFact::OwnedCharacter),
        )]));
        assert!(is_surface_rejection(&[diag(
            "source.syntax",
            Stage::Text,
            "another rewritten text",
            Some(SurfaceFact::OwnedShape),
        )]));
        assert!(is_surface_rejection(&[diag(
            "source.unsupported",
            Stage::Text,
            "reworded profile refusal",
            Some(SurfaceFact::ProfileSurface),
        )]));
        // Untagged + the EXACT legacy substring-matching messages →
        // terminal for the lex/syntax classes (a message can no longer
        // force a climb; only the structured fact does).
        assert!(!is_surface_rejection(&[diag(
            "source.lex",
            Stage::Text,
            "unknown character `&`",
            None,
        )]));
        assert!(!is_surface_rejection(&[diag(
            "source.syntax",
            Stage::Text,
            "expected operator, found `,`",
            None,
        )]));
        // The projector-refusal arm keeps its ORIGINAL code+stage form
        // (stable identifiers, never message text): an untagged
        // `source.unsupported` at the Text stage still climbs, however
        // its message is worded.
        assert!(is_surface_rejection(&[diag(
            "source.unsupported",
            Stage::Text,
            "`x` is not part of this source profile",
            None,
        )]));
        assert!(is_surface_rejection(&[diag(
            "source.unsupported",
            Stage::Text,
            "completely reworded refusal copy",
            None,
        )]));
        // A Bind-stage unsupported was NEVER escalatable and still is not.
        assert!(!is_surface_rejection(&[diag(
            "source.unsupported",
            Stage::Bind,
            "record methods are not part of this source profile",
            None,
        )]));
        // Mixed: one terminal diagnostic holds the whole set terminal.
        assert!(!is_surface_rejection(&[
            diag(
                "source.lex",
                Stage::Text,
                "x",
                Some(SurfaceFact::OwnedCharacter)
            ),
            diag("source.syntax", Stage::Text, "y", None),
        ]));
    }

    #[test]
    fn compile_language_wires_cte_positive_and_capability_negatives() {
        let ok_src = "fn sum(a int, b int) int { return a + b }\nfn main() int { let n = #{ sum(20, 22) }; return n }";
        if let Err(e) = compile_language(
            ok_src,
            "cte.at",
            &[ace_core::source::cst::CT_CAPABILITY.to_string()],
        ) {
            panic!("expected CTE compile success, got {e:?}");
        }

        let err = match compile_language(ok_src, "cte.at", &[]) {
            Err(e) => e,
            Ok(_) => panic!("missing CTE capability must reject"),
        };
        assert_eq!(err.diagnostics[0].code, "source.cte.capability");

        let io_src = "fn helper() int { print(42); return 42 }\nfn main() int { return #{ helper() } }";
        let io_err = match compile_language(
            io_src,
            "cte_io.at",
            &[ace_core::source::cst::CT_CAPABILITY.to_string()],
        ) {
            Err(e) => e,
            Ok(_) => panic!("forbidden IO in CTE must reject"),
        };
        assert_eq!(io_err.diagnostics[0].code, "cte.capability/denied");
    }

    #[test]
    fn compile_language_project_resolves_multifile_and_rejects_missing_import() {
        let files = std::collections::BTreeMap::from([
            (
                "main.at".to_string(),
                "use lib.answer\nfn main() int { return answer() }".to_string(),
            ),
            (
                "lib.at".to_string(),
                "pub fn answer() int { return 42 }".to_string(),
            ),
        ]);
        if let Err((_, _, e)) = compile_language_project("main.at", files, &[]) {
            panic!("expected multifile compile success, got {e:?}");
        }

        let missing = std::collections::BTreeMap::from([(
            "main.at".to_string(),
            "use absent.answer\nfn main() int { return answer() }".to_string(),
        )]);
        let (_, _, err) = match compile_language_project("main.at", missing, &[]) {
            Err(e) => e,
            Ok(_) => panic!("missing import must reject"),
        };
        assert_eq!(err.diagnostics[0].code, "source.module-missing");
    }
}
