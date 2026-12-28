//! Explicit collections requests share the driver's A09 machinery and native
//! linker. Persisted MIR is data, never a restored verification credential.
use super::*;
use crate::collections_incremental::{
    CollectionRun, CollectionWork, CollectionsIncrementalSession,
};
use crate::{collections_artifacts as art, collections_layout as layout};
use crate::{collections_lower as lower, collections_runtime as runtime};
use ace_av_core::mir::MirModule;
use ace_core::source as ac;
use std::collections::HashMap;
use std::rc::Rc;

fn bad(message: impl Into<String>) -> MnError {
    MnError::Admit("collections-closure", message.into())
}
pub(crate) struct Entry {
    pub(crate) owner: ace_av_core::mir::OwnerScope,
    pub(crate) unit: String,
    pub(crate) symbol: String,
    /// PLAN-1163 (T-03): the language lane's script entry returns `Dyn`;
    /// the wrapper unboxes an i32 payload for the process exit.
    pub(crate) dyn_entry: bool,
}
/// Immutable declaration projection of an admitted unit. A resident link only
/// reads these interfaces; it never walks an unchanged unit's MIR body again.
#[derive(Clone)]
pub(crate) struct CollectionInterface {
    owner: ace_av_core::mir::OwnerScope,
    name: String,
    signature: layout::Descriptor,
    imports: Vec<(String, layout::Descriptor)>,
    entry_eligible: bool,
    /// PLAN-1163 (T-03): the language lane's script `fn main()` entry —
    /// zero params, `Unit` result. Only admitted when the caller says the
    /// language lane owns the request (`unit_entry`); the frozen
    /// collections/closure lanes keep their i32/bool-only entry.
    unit_result: bool,
    /// PLAN-1163 (T-03): the language lane's script `fn main()` entry with
    /// a `Dyn` result — the wrapper unboxes the tail value's i32 payload.
    dyn_result: bool,
}
pub(crate) fn module_has_collections_instructions(module: &MirModule) -> bool {
    use ace_av_core::mir::{MirInstr, Terminator};
    module.types.iter().any(|t| {
        matches!(
            t,
            MirType::List(_) | MirType::Array(_) | MirType::Variant(_) | MirType::Place(_)
        )
    }) || module.funcs.iter().any(|f| {
        f.blocks.iter().any(|b| {
            matches!(b.term, Terminator::LangFail { .. })
                || b.instrs.iter().any(|i| {
                    matches!(
                        i,
                        MirInstr::FieldSet { .. }
                            | MirInstr::ListNew { .. }
                            | MirInstr::ListLen { .. }
                            | MirInstr::ListPush { .. }
                            | MirInstr::ListInsert { .. }
                            | MirInstr::ListGet { .. }
                            | MirInstr::ListSet { .. }
                            | MirInstr::ListRemove { .. }
                            | MirInstr::ListFieldGet { .. }
                            | MirInstr::ListPlace { .. }
                            | MirInstr::PlaceGet { .. }
                            | MirInstr::PlaceSet { .. }
                            | MirInstr::VariantPack { .. }
                            | MirInstr::VariantSwitch { .. }
                            | MirInstr::VariantGuard { .. }
                            | MirInstr::VariantProject { .. }
                    )
                })
        })
    })
}

/// PLAN-1163 (T-03): the ordinary-language dynamic/object value face —
/// `Dyn`/`Nil`/`Object` slots and the object opcodes. The generic lane's
/// slot plan has no cell for these; the collections emitter (dynamic
/// capability) owns them.
pub(crate) fn module_has_dynamic_value_face(module: &MirModule) -> bool {
    use ace_av_core::mir::MirInstr;
    module
        .types
        .iter()
        .any(|t| matches!(t, MirType::Dyn | MirType::Nil | MirType::Object { .. }))
        || module.funcs.iter().any(|f| {
            f.blocks.iter().any(|b| {
                b.instrs.iter().any(|i| {
                    matches!(
                        i,
                        MirInstr::DynPack { .. }
                            | MirInstr::DynIs { .. }
                            | MirInstr::DynTake { .. }
                            | MirInstr::ObjectNew { .. }
                            | MirInstr::ObjectGet { .. }
                            | MirInstr::ObjectSet { .. }
                    )
                })
            })
        })
}

pub(crate) fn collection_interface(unit: &MirModule) -> Result<CollectionInterface, MnError> {
    let shapes = lower::admit_layouts(unit)?;
    collection_interface_parts(unit, &shapes)
}
pub(crate) fn checked_collection_interface(
    checked: &lower::CheckedCollectionUnit,
) -> Result<CollectionInterface, MnError> {
    collection_interface_parts(checked.module(), checked.layouts())
}
fn collection_interface_parts(
    unit: &MirModule,
    shapes: &[layout::Descriptor],
) -> Result<CollectionInterface, MnError> {
    let function = &unit.funcs[0];
    let mut imports = Vec::with_capacity(unit.imports.len());
    for import in &unit.imports {
        // PLAN-972 (T-03): a capture-free closure body carries an EMPTY
        // env decl — allowed (the callee binds as a plain unit import);
        // a NON-empty env is the capturing-closure boundary (named).
        if import.env.as_ref().is_some_and(|e| !e.is_empty()) {
            return Err(bad(
                "collection function imports cannot carry closure environments",
            ));
        }
        let name = import
            .symbol
            .strip_prefix("fn:")
            .ok_or_else(|| bad("non-function import"))?;
        imports.push((name.into(), shapes[import.sig as usize].clone()));
    }
    let entry_eligible = matches!(&unit.types[function.sig as usize],MirType::Fn(sig)
        if sig.params.is_empty() && matches!(unit.types[sig.result as usize],MirType::I32|MirType::Bool));
    let unit_result = matches!(&unit.types[function.sig as usize], MirType::Fn(sig)
        if sig.params.is_empty() && matches!(unit.types[sig.result as usize], MirType::Unit));
    let dyn_result = matches!(&unit.types[function.sig as usize], MirType::Fn(sig)
        if sig.params.is_empty() && matches!(unit.types[sig.result as usize], MirType::Dyn));
    Ok(CollectionInterface {
        owner: unit.owner.clone(),
        name: function.name.clone(),
        signature: shapes[function.sig as usize].clone(),
        imports,
        entry_eligible,
        unit_result,
        dyn_result,
    })
}
fn check_interfaces<'a>(
    interfaces: impl IntoIterator<Item = &'a CollectionInterface>,
    entry: &str,
    unit_entry: bool,
) -> Result<Entry, MnError> {
    let mut functions = HashMap::new();
    let mut owner = None;
    for interface in interfaces {
        if owner.as_ref().is_some_and(|o| o != &interface.owner)
            || functions
                .insert(interface.name.as_str(), interface)
                .is_some()
        {
            return Err(bad("mixed owner or duplicate function"));
        }
        owner = Some(interface.owner.clone());
    }
    for interface in functions.values() {
        for (name, signature) in &interface.imports {
            let target = functions
                .get(name.as_str())
                .ok_or_else(|| bad(format!("missing callee {name}")))?;
            if &target.signature != signature {
                return Err(bad(format!("callee signature mismatch: {name}")));
            }
        }
    }
    let by_name = format!("d_{entry}");
    let hits: Vec<_> = functions
        .values()
        .filter(|i| i.name == entry || i.name == by_name)
        .collect();
    if hits.len() != 1 {
        return Err(bad("entry is missing or ambiguous"));
    }
    let entry = hits[0];
    // PLAN-1163 (T-03): the language lane additionally admits the script
    // `fn main()` Unit entry; every frozen caller passes `unit_entry = false`
    // and keeps the i32/bool-only rule.
    if !(entry.entry_eligible || (unit_entry && (entry.unit_result || entry.dyn_result))) {
        return Err(bad("entry must take no arguments and return int or bool"));
    }
    Ok(Entry {
        owner: entry.owner.clone(),
        unit: entry.name.clone(),
        symbol: crate::symbols::function_symbol(&entry.owner, &entry.name),
        dyn_entry: entry.dyn_result,
    })
}
fn check_closure(units: &[MirModule], entry: &str, unit_entry: bool) -> Result<Entry, MnError> {
    let interfaces: Vec<_> = units
        .iter()
        .map(collection_interface)
        .collect::<Result<_, _>>()?;
    check_interfaces(&interfaces, entry, unit_entry)
}

#[derive(Clone)]
pub(crate) struct ResidentCollectionUnit {
    pub mir: Rc<MirModule>,
    pub coff: Rc<Vec<u8>>,
    pub meta: CoffMeta,
    pub record: art::Unit,
    pub interface: CollectionInterface,
    pub mir_bytes: usize,
    pending_mir: Option<usize>,
}
pub(crate) fn check_resident_interfaces<'a>(
    interfaces: impl IntoIterator<Item = &'a CollectionInterface>,
    entry: &str,
) -> Result<(), MnError> {
    check_interfaces(interfaces, entry, false).map(|_| ())
}

/// PLAN-923 V-08: the shared restore verification chain's output — the
/// frozen manifest plus the re-admitted units/COFF objects, ready either to
/// finish a restore run or to assemble the restore->session continuation.
struct RestoredCollections {
    manifest: art::Manifest,
    source: String,
    units: Vec<MirModule>,
    objects: Vec<ObjectInput>,
    metas: Vec<CoffMeta>,
    mir_bytes: Vec<usize>,
    runtime_identity: runtime::Identity,
    runtime_library: PathBuf,
    runtime_blob: art::Blob,
    link_identity: [String; 3],
    entry_symbol: String,
}

impl MnDriver {
    /// A failed runtime candidate still has real raw evidence. Moving it out
    /// does not reclassify a failed request as a successful language trap.
    pub fn take_collections_run(&mut self) -> Option<link_driver::PeRun> {
        self.last_collections_run.take()
    }
    pub(crate) fn prepare_collection_unit(
        &mut self,
        checked: lower::CheckedCollectionUnit,
        identity: &runtime::Identity,
        obs: &mut Obs,
    ) -> Result<ResidentCollectionUnit, MnError> {
        self.prepare_collection_unit_inner(checked, identity, obs, None)
    }
    pub(crate) fn prepare_packed_collection_unit(
        &mut self,
        checked: lower::CheckedCollectionUnit,
        identity: &runtime::Identity,
        obs: &mut Obs,
        packer: &mut art::MirPagePacker,
    ) -> Result<ResidentCollectionUnit, MnError> {
        self.prepare_collection_unit_inner(checked, identity, obs, Some(packer))
    }
    pub(crate) fn finish_collection_pack(
        &self,
        packer: art::MirPagePacker,
        units: &mut [Rc<ResidentCollectionUnit>],
        obs: &mut Obs,
    ) -> Result<(), MnError> {
        if self.cache_mode == CacheMode::ReadOnly || self.store.is_none() {
            return Ok(());
        }
        let blobs = obs.span("mir_persist", |_| {
            packer.finish(self.store.as_ref().unwrap())
        })?;
        for unit in units {
            let unit =
                Rc::get_mut(unit).ok_or_else(|| bad("packed units escaped before persistence"))?;
            if let Some(ticket) = unit.pending_mir.take() {
                unit.record.mir = blobs
                    .get(ticket)
                    .ok_or_else(|| bad("missing packed MIR ticket"))?
                    .clone();
            }
        }
        Ok(())
    }
    fn prepare_collection_unit_inner(
        &mut self,
        checked: lower::CheckedCollectionUnit,
        identity: &runtime::Identity,
        obs: &mut Obs,
        packer: Option<&mut art::MirPagePacker>,
    ) -> Result<ResidentCollectionUnit, MnError> {
        let mir = checked.module_rc();
        let interface = obs.span("resident_admit", |_| checked_collection_interface(&checked))?;
        let mir_bytes = mir.heap_estimate();
        let before_hit = obs.counters.get("cache_hit_coff").copied().unwrap_or(0);
        let meta = obs.span("resident_meta", |_| {
            CoffMeta::for_checked_collections(&checked, identity)
        })?;
        let (mut objects, mut rows) = self.collect_objects(
            std::slice::from_ref(mir.as_ref()),
            &|_, _| Ok(meta.clone()),
            &|unit| {
                if !std::ptr::eq(unit, checked.module()) {
                    return Err(bad("live admission belongs to a different unit"));
                }
                lower::emit_checked(&checked)
            },
            obs,
            Some(&meta.fp),
        )?;
        let object = objects
            .pop()
            .ok_or_else(|| bad("single-unit producer omitted object"))?;
        if obs.counters.get("cache_hit_coff").copied().unwrap_or(0) > before_hit {
            obs.ledger
                .discharge(Partition::Io, object.bytes.len() as u64);
            obs.ledger
                .charge(Partition::Staging, object.bytes.len() as u64);
        }
        let mut record = art::Unit {
            meta: (&meta).into(),
            mir: art::Blob {
                kind: "mir".into(),
                hash: meta.fp.clone(),
                len: 0,
                pages: vec![],
                slice_offset: None,
            },
            coff_id: String::new(),
            coff_hash: cache::content_hash(&object.bytes),
            coff_len: object.bytes.len(),
            extra_coff_pages: vec![],
        };
        let mut pending_mir = None;
        if self.cache_mode != CacheMode::ReadOnly {
            if let Some(store) = &self.store {
                let row = rows
                    .pop()
                    .ok_or_else(|| bad("single-unit producer omitted persisted row"))?;
                let wire = obs.span("mir_encode", |_| {
                    ace_av_core::encode_abc(&mir)
                        .map(|wire| wire.to_flat())
                        .map_err(|e| bad(format!("MIR encode: {e:?}")))
                })?;
                obs.counter("mir_units_encoded", 1);
                obs.ledger.charge(Partition::Staging, wire.len() as u64);
                if let Some(packer) = packer {
                    pending_mir = Some(obs.span("mir_persist", |_| packer.push(store, &wire))?);
                } else {
                    record.mir = obs.span("mir_persist", |_| art::put_blob(store, "mir", &wire))?;
                }
                obs.ledger.discharge(Partition::Staging, wire.len() as u64);
                record.coff_id = row.artifact_id;
                record.extra_coff_pages = row.extra_page_ids;
            }
        }
        Ok(ResidentCollectionUnit {
            mir,
            coff: Rc::new(object.bytes),
            meta,
            record,
            interface,
            mir_bytes,
            pending_mir,
        })
    }

    /// Link resident immutable code objects. Only declaration summaries and
    /// already-produced page references are visited for unchanged functions.
    pub(crate) fn run_resident_collections(
        &mut self,
        units: &[Rc<ResidentCollectionUnit>],
        source: &str,
        entry: &str,
        runtime: &runtime::Prepared,
        runtime_blob: Option<&art::Blob>,
        coordinates: &[art::Coordinate],
        workdir: &Path,
        obs: &mut Obs,
    ) -> Result<(MnBuild, link_driver::PeRun, Option<art::Blob>, [String; 3]), MnError> {
        let entry = check_interfaces(units.iter().map(|unit| &unit.interface), entry, false)?;
        let (lld, sdk, kernel32) = obs.span("link_identity", |_| {
            link_driver::collections_link_identities()
        })?;
        let persist = self.store.is_some() && self.cache_mode != CacheMode::ReadOnly;
        let blob = if persist {
            if let Some(blob) = runtime_blob {
                if blob.hash != runtime.identity.content_hash {
                    return Err(bad("resident runtime identity drift"));
                }
                blob.clone()
            } else {
                let blob = art::put_blob_from_file(
                    self.store.as_ref().unwrap(),
                    "runtime",
                    &runtime.library,
                    &mut obs.ledger,
                )?;
                if blob.hash != runtime.identity.content_hash {
                    return Err(bad("runtime changed after preparation"));
                }
                blob
            }
        } else {
            art::Blob {
                kind: "runtime".into(),
                hash: runtime.identity.content_hash.clone(),
                len: 0,
                pages: vec![],
                slice_offset: None,
            }
        };
        let mut rows = Vec::with_capacity(units.len());
        let mut objects = Vec::with_capacity(units.len());
        for unit in units {
            if persist && (unit.record.coff_id.is_empty() || unit.record.mir.pages.is_empty()) {
                return Err(bad(
                    "resident unit has no persistent closure; cold rebuild required",
                ));
            }
            rows.push(unit.record.clone());
            // Link input buffers are transport copies, never new producer/code
            // objects. Resident Rc identities remain unchanged across requests.
            obs.ledger.charge(Partition::Io, unit.coff.len() as u64);
            objects.push(ObjectInput {
                name: unit.meta.unit.clone(),
                bytes: crate::collections_memory::scoped(Partition::Io, || {
                    unit.coff.as_ref().clone()
                }),
            });
        }
        rows.sort_by(|a, b| a.meta.unit.cmp(&b.meta.unit));
        let source_blob = if persist {
            obs.span("source_persist", |_| {
                art::put_blob(self.store.as_ref().unwrap(), "source", source.as_bytes())
            })?
        } else {
            art::Blob {
                kind: "source".into(),
                hash: cache::content_hash(source.as_bytes()),
                len: source.len(),
                pages: vec![],
                slice_offset: None,
            }
        };
        let manifest = art::Manifest {
            schema: art::MANIFEST_LAYER.schema_id.into(),
            profile: layout::PROFILE.into(),
            abi: lower::ABI.into(),
            target: MN_TARGET.into(),
            codegen_build: layout::codegen_build().into(),
            owner_module: entry.owner.module.clone(),
            entry: entry.unit.clone(),
            entry_symbol: entry.symbol.clone(),
            source_hash: cache::content_hash(source.as_bytes()),
            source: source_blob,
            coordinates: coordinates.to_vec(),
            runtime: runtime.identity.clone(),
            runtime_blob: blob.clone(),
            units: rows,
            lld,
            sdk,
            kernel32,
        };
        let id = if persist {
            obs.counter("link_manifests_persisted", 1);
            Some(obs.span("manifest_persist", |_| {
                art::put_manifest(self.store.as_ref().unwrap(), &manifest)
            })?)
        } else {
            None
        };
        let fp = manifest.fingerprint()?;
        let (build, run) = self.finish_collections(
            objects,
            &entry.symbol,
            &entry.owner.module,
            &entry.unit,
            &runtime.library,
            workdir,
            fp,
            id,
            obs,
            true,
            None,
        )?;
        Ok((
            build,
            run.ok_or_else(|| bad("missing resident execution"))?,
            if persist { Some(blob) } else { None },
            [manifest.lld, manifest.sdk, manifest.kernel32],
        ))
    }

    /// Source-only explicit profile. Preparation, shared frontend, cache and
    /// linking all belong to this call's measured request window.
    pub fn build_collections(
        &mut self,
        source: &str,
        entry: &str,
        workdir: &Path,
        support: Option<&Path>,
    ) -> Result<MnBuild, MnError> {
        self.last_collections_run = None;
        let mut obs = Obs::default();
        let cold = obs.span("frontend", |o| {
            let cold = crate::collections_frontend::cold(source, "mn.at")
                .map_err(|ds| MnError::Unsupported("frontend", format!("{ds:?}")))?;
            o.counter("frontend_real_body_plans", cold.real_body_plans as u64);
            o.counter(
                "frontend_scaffold_declarations",
                cold.scaffold_declarations as u64,
            );
            Ok::<_, MnError>(cold)
        })?;
        let units = cold.units;
        drop(cold.env);
        self.collections_units(&units, source, entry, workdir, support, &mut obs, false)
    }

    /// Run candidates before publishing either their manifest root or PE. An
    /// allocation/cancellation/runtime invariant failure retains the old product.
    /// PLAN-919: the lifecycle request — the SAME collections pipeline
    /// with the observation switch on and the R06 exit knobs installed by
    /// the entry wrapper (budget bytes / cancel-after-work / fail-Nth).
    /// Operations and budgets only; the parent judges the stderr facts.
    pub fn request_resource_events(
        &mut self,
        source: &str,
        entry: &str,
        workdir: &Path,
        support: Option<&Path>,
        knobs: crate::collections_lower::WrapperKnobs,
    ) -> MnRequest {
        self.resource_knobs = knobs;
        let r = self.request_collections(source, entry, workdir, support);
        self.resource_knobs = Default::default();
        r
    }

    pub fn request_collections(
        &mut self,
        source: &str,
        entry: &str,
        workdir: &Path,
        support: Option<&Path>,
    ) -> MnRequest {
        self.last_collections_run = None;
        let mut obs = Obs::default();
        let result = (|| {
            let cold = obs.span("frontend", |o| {
                let cold = crate::collections_frontend::cold(source, "mn.at")
                    .map_err(|ds| MnError::Unsupported("frontend", format!("{ds:?}")))?;
                o.counter("frontend_real_body_plans", cold.real_body_plans as u64);
                Ok::<_, MnError>(cold)
            })?;
            let units = cold.units;
            drop(cold.env);
            let (build, run) = self.collections_units_inner(
                &units, source, entry, workdir, support, &mut obs, true, false,
            )?;
            let run = run.ok_or_else(|| bad("missing candidate execution"))?;
            Ok((
                run.exit_code,
                run.stdout,
                run.stderr,
                build.manifest_fp,
                build.manifest_artifact_id,
            ))
        })();
        let mut response = MnRequest::of(result, obs, workdir);
        if !response.ok {
            if let Some(run) = self.take_collections_run() {
                response.exit_code = run.exit_code;
                response.stdout = run.stdout;
                response.stderr = run.stderr;
            }
        }
        response
    }

    pub(crate) fn collections_units(
        &mut self,
        units: &[MirModule],
        source: &str,
        entry: &str,
        workdir: &Path,
        support: Option<&Path>,
        obs: &mut Obs,
        execute: bool,
    ) -> Result<MnBuild, MnError> {
        self.collections_units_inner(units, source, entry, workdir, support, obs, execute, false)
            .map(|r| r.0)
    }

    pub(crate) fn collections_units_inner(
        &mut self,
        units: &[MirModule],
        source: &str,
        entry: &str,
        workdir: &Path,
        support: Option<&Path>,
        obs: &mut Obs,
        execute: bool,
        unit_entry: bool,
    ) -> Result<(MnBuild, Option<link_driver::PeRun>), MnError> {
        let entry_meta = check_closure(units, entry, unit_entry)?;
        // PLAN-1163 (T-03) / PLAN-1164 (T-03): a Dyn-result language entry
        // dispatches scalar exits and Str/List/Object result frames through
        // `DynAuto` when a language nonce is active; non-nonce callers keep
        // `DynI32`; every other entry keeps the frozen cell ABI.
        let use_lang_nonce = unit_entry
            && self.lang_nonce != 0
            && crate::console::admit_lang_error_channel(
                units
                    .iter()
                    .flat_map(|u| u.host_imports.iter().map(|h| h.symbol.as_str())),
            )
            .is_ok();
        self.collections_lang_nonce = if use_lang_nonce { self.lang_nonce } else { 0 };
        self.collections_exit_mode = if entry_meta.dyn_entry {
            if use_lang_nonce {
                crate::collections_lower::ExitMode::DynAuto
            } else {
                let entry_unit = units
                    .iter()
                    .find(|u| u.funcs[0].name == entry_meta.unit)
                    .ok_or_else(|| bad("entry unit is missing from the split set"))?;
                let layouts = crate::collections_layout::descriptors(entry_unit)?;
                let idx = entry_unit
                    .types
                    .iter()
                    .position(|t| matches!(t, MirType::I32))
                    .ok_or_else(|| bad("Dyn entry has no i32 descriptor"))?;
                crate::collections_lower::ExitMode::DynI32(layouts[idx].words())
            }
        } else {
            crate::collections_lower::ExitMode::Cell
        };
        let mir_bytes: u64 = units.iter().map(|u| u.heap_estimate() as u64).sum();
        if mir_bytes > crate::resources::PARTITION_CAPS[0] {
            return Err(MnError::Resource(
                "mir-symbol",
                format!("closure uses {mir_bytes} bytes"),
            ));
        }
        obs.ledger.charge(Partition::MirSymbol, mir_bytes);
        let runtime = obs.span("runtime_prepare", |_| runtime::prepare(support))?;
        obs.counter("runtime_cargo_invocations", runtime.cargo_invocations);
        let identity = runtime.identity.clone();
        // PLAN-1170 T-03 (D-1170-04): an ordinary-language program with
        // error edges propagates failures through the link's language-error
        // record. The axis rides the unit cache identity (the same unit emits
        // differently), the shim object carries the record, and the
        // request's wrapper reports an uncaught failure.
        let lang_err = unit_entry && units.iter().any(|u| lower::module_has_error_edges(u));
        self.collections_lang_error = lang_err;
        let (mut objects, entries) = self.collect_objects(
            units,
            &|u, fp| {
                let mut meta = CoffMeta::for_collections_unit(u, fp, &identity)?;
                if lang_err {
                    meta.flags.push(';');
                    meta.flags.push_str(crate::console::LANG_ERROR_CACHE_AXIS);
                }
                Ok(meta)
            },
            &|u| lower::emit_unit_coff_language(u, lang_err),
            obs,
            None,
        )?;
        if lang_err {
            crate::console::admit_lang_error_channel(
                units
                    .iter()
                    .flat_map(|u| u.host_imports.iter().map(|h| h.symbol.as_str())),
            )?;
            objects.push(ObjectInput {
                name: "mn-lang-error-shim".into(),
                bytes: crate::console::emit_lang_error_shim_coff(false, self.lang_nonce)?,
            });
        }
        let (lld, sdk, kernel32) = obs.span("link_identity", |_| {
            link_driver::collections_link_identities()
        })?;
        let persist = self.store.is_some() && self.cache_mode != CacheMode::ReadOnly;
        let mut manifest_id = None;
        let mut manifest = art::Manifest {
            schema: art::MANIFEST_LAYER.schema_id.into(),
            profile: layout::PROFILE.into(),
            abi: lower::ABI.into(),
            target: MN_TARGET.into(),
            codegen_build: layout::codegen_build().into(),
            owner_module: entry_meta.owner.module.clone(),
            entry: entry_meta.unit.clone(),
            entry_symbol: entry_meta.symbol.clone(),
            source_hash: cache::content_hash(source.as_bytes()),
            source: art::Blob {
                kind: "source".into(),
                hash: cache::content_hash(source.as_bytes()),
                len: source.len(),
                pages: vec![],
                slice_offset: None,
            },
            coordinates: units
                .iter()
                .map(|unit| art::Coordinate::identity(unit, source))
                .collect(),
            runtime: identity,
            runtime_blob: art::Blob {
                kind: "runtime".into(),
                hash: String::new(),
                len: 0,
                pages: vec![],
                slice_offset: None,
            },
            units: vec![],
            lld,
            sdk,
            kernel32,
        };
        if persist {
            let store = self.store.as_ref().unwrap();
            manifest.runtime_blob =
                art::put_blob_from_file(store, "runtime", &runtime.library, &mut obs.ledger)?;
            if manifest.runtime_blob.hash != manifest.runtime.content_hash {
                return Err(bad("runtime library changed after preparation"));
            }
            manifest.source = art::put_blob(store, "source", source.as_bytes())?;
            if entries.len() != units.len() {
                return Err(bad("missing persisted COFF row"));
            }
            for (unit, row) in units.iter().zip(entries) {
                let bytes = ace_av_core::encode_abc(unit)
                    .map_err(|e| bad(format!("encode MIR: {e:?}")))?
                    .to_flat();
                obs.ledger.charge(Partition::Staging, bytes.len() as u64);
                let mir = art::put_blob(store, "mir", &bytes)?;
                obs.ledger.discharge(Partition::Staging, bytes.len() as u64);
                manifest.units.push(art::Unit {
                    meta: (&row.meta).into(),
                    mir,
                    coff_id: row.artifact_id,
                    coff_hash: row.sha256,
                    coff_len: row.len,
                    extra_coff_pages: row.extra_page_ids,
                });
            }
            manifest.units.sort_by(|a, b| a.meta.unit.cmp(&b.meta.unit));
            manifest_id = Some(art::put_manifest(store, &manifest)?);
            obs.counter("link_manifests_persisted", 1);
        } else {
            // The in-memory identity still describes every admitted unit. It
            // cannot be restored: no store id is emitted for an ephemeral build.
            for (unit, object) in units.iter().zip(&objects) {
                let fp = cache::unit_fp_for(unit);
                let meta = CoffMeta::for_collections_unit(unit, fp.clone(), &manifest.runtime)?;
                manifest.units.push(art::Unit {
                    meta: (&meta).into(),
                    mir: art::Blob {
                        kind: "mir".into(),
                        hash: fp,
                        len: 0,
                        pages: vec![],
                        slice_offset: None,
                    },
                    coff_id: String::new(),
                    coff_hash: cache::content_hash(&object.bytes),
                    coff_len: object.bytes.len(),
                    extra_coff_pages: vec![],
                });
            }
            manifest.runtime_blob.hash = manifest.runtime.content_hash.clone();
        }
        let fp = manifest.fingerprint()?;
        self.finish_collections(
            objects,
            &entry_meta.symbol,
            &manifest.owner_module,
            &entry_meta.unit,
            &runtime.library,
            workdir,
            fp,
            manifest_id,
            obs,
            execute,
            None,
        )
    }

    /// Independent restart entry. All claimed schemas/producer/runtime/layout
    /// axes are compared with the current producer, then MIR and COFF bytes are
    /// decoded and admitted again before any wrapper or link is produced.
    pub fn restore_collections(
        &mut self,
        id: &str,
        workdir: &Path,
        support: Option<&Path>,
    ) -> Result<MnBuild, MnError> {
        self.last_collections_run = None;
        let mut obs = Obs::default();
        self.restore_collections_inner(id, workdir, support, &mut obs, false)
            .map(|r| r.0)
    }
    pub fn request_restored_collections(
        &mut self,
        id: &str,
        workdir: &Path,
        support: Option<&Path>,
    ) -> MnRequest {
        self.last_collections_run = None;
        let mut obs = Obs::default();
        let result = self
            .restore_collections_inner(id, workdir, support, &mut obs, true)
            .and_then(|(build, run)| {
                let run = run.ok_or_else(|| bad("missing restored execution"))?;
                Ok((
                    run.exit_code,
                    run.stdout,
                    run.stderr,
                    build.manifest_fp,
                    build.manifest_artifact_id,
                ))
            });
        let mut response = MnRequest::of(result, obs, workdir);
        if !response.ok {
            if let Some(run) = self.take_collections_run() {
                response.exit_code = run.exit_code;
                response.stdout = run.stdout;
                response.stderr = run.stderr;
            }
        }
        response
    }
    /// PLAN-923 V-08: the restore -> next-body-edit session. The SAME
    /// manifest/source/runtime/link/per-unit MIR+COFF verification chain as
    /// `restore_collections_inner` runs; the restored source then rebuilds the
    /// retained CheckedEnv/regions through the bounded cold frontend (never a
    /// whole-tree key hunt), and the verified units assemble a
    /// `CollectionsIncrementalSession` whose `prepare_source` can take the
    /// NEXT body edit with real incremental differential work. The returned
    /// `CollectionRun` is the restored program's own execution (frozen
    /// manifest identity chain; no live place/guest value is ever restored).
    pub fn restore_collections_session(
        &mut self,
        id: &str,
        workdir: &Path,
        support: Option<&Path>,
    ) -> Result<(CollectionsIncrementalSession, CollectionRun), MnError> {
        self.last_collections_run = None;
        let mut obs = Obs::default();
        let material = self.restore_collections_material(id, support, &mut obs)?;
        let cold = obs.span("frontend_restore", |_| {
            crate::collections_frontend::cold(&material.source, "mn.at")
                .map_err(|e| MnError::Unsupported("frontend", format!("{e:?}")))
        })?;
        let regions = ac::env_fn_regions(&cold.env);
        if regions.len() != material.units.len() {
            return Err(bad("restored units do not match the rebuilt function set"));
        }
        let mut resident = Vec::with_capacity(material.units.len());
        for (i, unit) in material.units.into_iter().enumerate() {
            let interface = collection_interface(&unit)?;
            let meta = material.metas[i].clone();
            resident.push(std::rc::Rc::new(ResidentCollectionUnit {
                mir: std::rc::Rc::new(unit),
                coff: std::rc::Rc::new(material.objects[i].bytes.clone()),
                meta,
                record: material.manifest.units[i].clone(),
                interface,
                mir_bytes: material.mir_bytes[i],
                pending_mir: None,
            }));
        }
        let manifest_id = if self.cache_mode == CacheMode::ReadOnly {
            None
        } else {
            Some(id.to_string())
        };
        let (build, run) = self.finish_collections(
            material.objects,
            &material.entry_symbol,
            &material.manifest.owner_module,
            &material.manifest.entry,
            &material.runtime_library,
            workdir,
            material.manifest.fingerprint()?,
            manifest_id.clone(),
            &mut obs,
            true,
            None,
        )?;
        let run = run.ok_or_else(|| bad("missing restored execution"))?;
        let mint_origins: Vec<_> = regions.iter().map(|region| region.item.start).collect();
        let entry = material.manifest.entry.clone();
        let mut session_driver = match &self.store {
            Some(store) => MnDriver::with_store(&store.root, "mn-collections-case")
                .map_err(|e| MnError::Infra(format!("store reopen: {e}")))?,
            None => MnDriver::ephemeral(),
        };
        session_driver.cache_mode = self.cache_mode;
        let session = CollectionsIncrementalSession::from_restored(
            cold.env,
            material.source.clone(),
            regions,
            mint_origins,
            resident,
            session_driver,
            material.runtime_identity,
            Some(material.runtime_blob),
            material.link_identity,
            entry,
            workdir.to_path_buf(),
            support.map(Path::to_path_buf),
            manifest_id,
            build.manifest_fp.clone(),
            obs,
        );
        Ok((
            session,
            CollectionRun {
                build,
                exit_code: run.exit_code,
                stdout: run.stdout,
                stderr: run.stderr,
                work: CollectionWork::default(),
            },
        ))
    }
    fn restore_collections_inner(
        &mut self,
        id: &str,
        workdir: &Path,
        support: Option<&Path>,
        obs: &mut Obs,
        execute: bool,
    ) -> Result<(MnBuild, Option<link_driver::PeRun>), MnError> {
        let material = self.restore_collections_material(id, support, obs)?;
        let manifest_id = if self.cache_mode == CacheMode::ReadOnly {
            None
        } else {
            Some(id.to_string())
        };
        self.finish_collections(
            material.objects,
            &material.entry_symbol,
            &material.manifest.owner_module,
            &material.manifest.entry,
            &material.runtime_library,
            workdir,
            material.manifest.fingerprint()?,
            manifest_id,
            obs,
            execute,
            None,
        )
    }
    /// The shared restore verification chain: manifest identity, runtime
    /// build/content, source blob + coordinates, link tools, and per-unit
    /// MIR deep re-verification + COFF hash/length/page identity. Returns the
    /// material needed to either finish a restore run or assemble the
    /// restore->session continuation.
    fn restore_collections_material(
        &mut self,
        id: &str,
        support: Option<&Path>,
        obs: &mut Obs,
    ) -> Result<RestoredCollections, MnError> {
        let store = self
            .store
            .as_ref()
            .ok_or_else(|| bad("restore requires an existing store"))?;
        let manifest = obs.span("manifest_restore", |_| art::get_manifest(store, id))?;
        if manifest.schema != art::MANIFEST_LAYER.schema_id
            || manifest.profile != layout::PROFILE
            || manifest.abi != lower::ABI
            || manifest.target != MN_TARGET
            || manifest.codegen_build != layout::codegen_build()
            || manifest.units.is_empty()
            || manifest.source_hash.len() != 64
            || !manifest.source_hash.bytes().all(|b| b.is_ascii_hexdigit())
        {
            return Err(bad(
                "manifest schema/profile/ABI/target/producer/source identity",
            ));
        }
        let runtime = obs.span("runtime_prepare", |_| runtime::prepare(support))?;
        obs.counter("runtime_cargo_invocations", runtime.cargo_invocations);
        if runtime.identity != manifest.runtime
            || manifest.runtime_blob.hash != runtime.identity.content_hash
        {
            return Err(bad("runtime build/content identity changed"));
        }
        if manifest.source.hash != manifest.source_hash
            || manifest.coordinates.len() != manifest.units.len()
        {
            return Err(bad("source/coordinate closure mismatch"));
        }
        let source = obs.span("source_restore", |_| {
            art::get_blob(store, &manifest.source, "source")
        })?;
        let source = String::from_utf8(source).map_err(|_| bad("source artifact is not UTF8"))?;
        obs.ledger.charge(Partition::Io, source.capacity() as u64);
        let mut coordinates = HashMap::new();
        for coordinate in &manifest.coordinates {
            if coordinates
                .insert(coordinate.unit.as_str(), coordinate)
                .is_some()
            {
                return Err(bad("duplicate source coordinate unit"));
            }
        }
        obs.span("runtime_restore", |_| {
            art::verify_runtime_blob(store, &manifest.runtime_blob)
        })?;
        let current_tools = obs.span("link_identity", |_| {
            link_driver::collections_link_identities()
        })?;
        if current_tools
            != (
                manifest.lld.clone(),
                manifest.sdk.clone(),
                manifest.kernel32.clone(),
            )
        {
            return Err(bad("linker/SDK identity changed"));
        }
        let mut units = Vec::with_capacity(manifest.units.len());
        let mut objects = Vec::with_capacity(manifest.units.len());
        let mut metas = Vec::with_capacity(manifest.units.len());
        let mut mir_bytes = Vec::with_capacity(manifest.units.len());
        for row in &manifest.units {
            let wire = obs.span("mir_restore", |_| art::get_blob(store, &row.mir, "mir"))?;
            obs.ledger.charge(Partition::Io, wire.len() as u64);
            if row.meta.owner_schema != ace_av_core::contract::MIR_COLLECTIONS_SCHEMA {
                return Err(bad("unexpected MIR owner schema"));
            }
            let unit = crate::collections_memory::scoped(Partition::MirSymbol, || {
                ace_av_core::verify_abc_bytes(&wire, &row.meta.to_meta().owner)
                    .map(|checked| checked.module().clone())
                    .map_err(|e| bad(format!("MIR wire admission: {e:?}")))
            })?;
            coordinates
                .get(unit.funcs[0].name.as_str())
                .ok_or_else(|| bad("missing unit source coordinates"))?
                .validate_and_map(&unit, &source)?;
            obs.counter("restored_source_coordinates", 1);
            obs.ledger.discharge(Partition::Io, wire.len() as u64);
            drop(wire);
            lower::admit_unit(&unit)?;
            obs.counter("restored_mir_units_readmitted", 1);
            let meta =
                CoffMeta::for_collections_unit(&unit, cache::unit_fp(&unit), &runtime.identity)?;
            if meta != row.meta.to_meta() || meta.owner.module != manifest.owner_module {
                return Err(bad(
                    "restored MIR does not match full claimed COFF identity",
                ));
            }
            let bytes = obs.span("coff_restore", |_| {
                cache::get_unit_coff_by_id(store, &meta, &row.coff_id)
            })?;
            if bytes.len() != row.coff_len
                || cache::content_hash(&bytes) != row.coff_hash
                || cache::unit_coff_page_ids(store, &meta, bytes.len())? != row.extra_coff_pages
            {
                return Err(bad("COFF hash/length/required page mismatch"));
            }
            obs.counter("cache_hit_coff", 1);
            obs.ledger.charge(Partition::Io, bytes.len() as u64);
            obs.ledger
                .charge(Partition::MirSymbol, unit.heap_estimate() as u64);
            if !obs.ledger.violations().is_empty() {
                return Err(MnError::Resource(
                    "managed-memory",
                    obs.ledger.violations().join("; "),
                ));
            }
            let name = meta.unit.clone();
            objects.push(ObjectInput {
                name,
                bytes: bytes.clone(),
            });
            metas.push(meta);
            mir_bytes.push(unit.heap_estimate());
            units.push(unit);
        }
        let entry = check_closure(&units, &manifest.entry, false)?;
        if entry.symbol != manifest.entry_symbol || entry.unit != manifest.entry {
            return Err(bad("entry identity/symbol mismatch"));
        }
        let runtime_blob = manifest.runtime_blob.clone();
        let link_identity = [
            current_tools.0.clone(),
            current_tools.1.clone(),
            current_tools.2.clone(),
        ];
        Ok(RestoredCollections {
            manifest,
            source,
            units,
            objects,
            metas,
            mir_bytes,
            runtime_identity: runtime.identity,
            runtime_library: runtime.library,
            runtime_blob,
            link_identity,
            entry_symbol: entry.symbol,
        })
    }

    /// Gen0 hosted source was already lowered from CheckedModule. Admit
    /// each unit's imports independently, as the AV package linker does:
    /// the number of distinct operations in a whole application is not a
    /// single unit's host declaration budget.
    pub(crate) fn build_hosted_collections(
        &mut self,
        module: &MirModule,
        workdir: &Path,
        runtime_library: &Path,
        runtime_hash: &str,
        obs: &mut Obs,
    ) -> Result<MnBuild, MnError> {
        if !module.globals.is_empty() || !module.init.is_empty() {
            return Err(MnError::Unsupported(
                "hosted-collections-state",
                "hosted collection module state requires a program-owned cell provider".into(),
            ));
        }
        let entry_name = &module.funcs[module.entry as usize].name;
        let units = obs.span("mir_split", |_| {
            ace_av::cache::split_units(module).map_err(bad)
        })?;
        // This executable has one entry. Each imported guest function
        // in its closure was turned into a named unit import by split_units.
        // The stdlib supplies other public entries for other targets too.
        let mut by_name = std::collections::BTreeMap::new();
        for unit in units {
            if by_name.insert(unit.funcs[0].name.clone(), unit).is_some() {
                return Err(bad("duplicate hosted collection unit name"));
            }
        }
        let mut pending = vec![entry_name.clone()];
        let mut needed = std::collections::BTreeSet::new();
        while let Some(name) = pending.pop() {
            if !needed.insert(name.clone()) {
                continue;
            }
            let unit = by_name
                .get(&name)
                .ok_or_else(|| bad(format!("missing hosted collection unit {name}")))?;
            for import in &unit.imports {
                let callee = import.symbol.strip_prefix("fn:").ok_or_else(|| {
                    bad(format!(
                        "unresolved hosted collection import {}",
                        import.symbol
                    ))
                })?;
                pending.push(callee.to_string());
            }
        }
        let units: Vec<_> = by_name
            .into_iter()
            .filter_map(|(name, unit)| needed.contains(&name).then_some(unit))
            .collect();
        let entry = check_closure(&units, entry_name, false)?;
        let observed_hash =
            obs.span("runtime_identity", |_| runtime::file_hash(runtime_library))?;
        if observed_hash != runtime_hash {
            return Err(MnError::Admit(
                "runtime-content",
                "prepared hosted collections runtime has changed".into(),
            ));
        }
        let mut identity = blake3::Hasher::new();
        identity.update(b"mn.hosted-collections/2");
        identity.update(&link_driver::COMPILER_STACK_RESERVE.to_le_bytes());
        identity.update(runtime_hash.as_bytes());
        let (lld, sdk, kernel32) = link_driver::collections_link_identities()?;
        for tool in [&lld, &sdk, &kernel32] {
            identity.update(tool.as_bytes());
            identity.update(&[0]);
        }

        let mut objects = Vec::with_capacity(units.len() + 1);
        let mut total: usize = 0;
        for unit in &units {
            let object = obs.span("codegen", |o| {
                let object = lower::emit_unit_coff(unit)?;
                o.counter("codegen_emit_units", 1);
                Ok::<_, MnError>(object)
            })?;
            total = total.checked_add(object.bytes.len()).ok_or_else(|| {
                MnError::Resource("request-objects", "native object total overflow".into())
            })?;
            if object.bytes.len() > crate::config::MAX_COFF_BYTES
                || total > crate::config::MAX_REQUEST_OBJECTS_BYTES
            {
                return Err(MnError::Resource(
                    "request-objects",
                    "hosted collection objects exceed the existing native budget".into(),
                ));
            }
            identity.update(blake3::hash(&object.bytes).as_bytes());
            objects.push(ObjectInput {
                name: object.symbol,
                bytes: object.bytes,
            });
        }
        let platform = crate::platform_io::emit_platform_shim_ordinary(false)?;
        identity.update(blake3::hash(&platform).as_bytes());
        objects.push(ObjectInput {
            name: "mn-platform-shim".into(),
            bytes: platform,
        });

        let (build, _) = self.finish_collections(
            objects,
            &entry.symbol,
            &module.owner.module,
            entry_name,
            runtime_library,
            workdir,
            identity.finalize().to_hex().to_string(),
            None,
            obs,
            false,
            Some(link_driver::COMPILER_STACK_RESERVE),
        )?;
        Ok(build)
    }

    fn finish_collections(
        &mut self,
        objects: Vec<ObjectInput>,
        symbol: &str,
        owner: &str,
        entry: &str,
        library: &Path,
        workdir: &Path,
        fp: String,
        manifest_id: Option<String>,
        obs: &mut Obs,
        execute: bool,
        stack_reserve: Option<u64>,
    ) -> Result<(MnBuild, Option<link_driver::PeRun>), MnError> {
        self.last_collections_run = None;
        let mut knobs = self.resource_knobs;
        // PLAN-1163 (T-03): consume the request's exit derivation (the
        // language lane's Dyn entry); every other path keeps the cell ABI.
        let exit_mode = std::mem::take(&mut self.collections_exit_mode);
        // PLAN-1170 T-03: consume the request's language-error report flag.
        knobs.lang_error = std::mem::take(&mut self.collections_lang_error);
        // PLAN-1164: consume the request's language-lane nonce (0 outside language lane).
        knobs.lang_nonce = std::mem::take(&mut self.collections_lang_nonce);
        // PLAN-1068 T-17: when linking `mn-platform-shim` together with
        // `ace-collections-runtime`, bind the four ledger hooks before `entry`.
        if !self.test_omit_collections_runtime
            && objects.iter().any(|o| o.name == "mn-platform-shim")
        {
            knobs.bind_platform_ledger = true;
        }
        let wrapper = obs.span("codegen", |o| {
            o.counter("codegen_emit_wrappers", 1);
            match exit_mode {
                lower::ExitMode::Cell => lower::emit_wrapper_coff(symbol, &knobs),
                lower::ExitMode::DynI32(words) => {
                    lower::emit_wrapper_coff_dyn_entry(symbol, &knobs, words)
                }
                lower::ExitMode::DynAuto => lower::emit_wrapper_coff_dyn_auto(symbol, &knobs),
            }
        })?;
        obs.ledger.charge(Partition::Staging, wrapper.len() as u64);
        if !obs.ledger.violations().is_empty() {
            return Err(MnError::Resource(
                "managed-memory",
                obs.ledger.violations().join("; "),
            ));
        }
        std::fs::create_dir_all(workdir).map_err(|e| MnError::Infra(e.to_string()))?;
        let candidate_dir = workdir.join(format!(
            ".collections-candidate-{}-{}",
            std::process::id(),
            next_candidate()
        ));
        std::fs::create_dir(&candidate_dir).map_err(|e| MnError::Infra(e.to_string()))?;
        let mut created_products = None;
        let result = (|| {
            let linked = obs.span("link", |o| {
                o.counter("link_invocations", 1);
                let support = if self.test_omit_collections_runtime {
                    Vec::new()
                } else {
                    vec![library.to_path_buf()]
                };
                let receipt = format!("collections manifest {fp}\n");
                match stack_reserve {
                    Some(bytes) => link_driver::link_only_with_stack(
                        &objects,
                        &wrapper,
                        START_SYMBOL,
                        &candidate_dir,
                        &support,
                        &receipt,
                        bytes,
                    ),
                    None => link_driver::link_only(
                        &objects,
                        &wrapper,
                        START_SYMBOL,
                        &candidate_dir,
                        &support,
                        &receipt,
                    ),
                }
            })?;
            created_products = Some((linked.exe_path.clone(), linked.receipt_path.clone()));
            let run = if execute {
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
                let observed = match crate::collections_observe::decode(run.exit_code, &run.stderr)
                {
                    Ok(observed) => observed,
                    Err(error) => {
                        self.last_collections_run = Some(run);
                        return Err(error);
                    }
                };
                use crate::collections_observe::Outcome;
                let error = match observed.outcome {
                    Outcome::Trap(22) => Some(MnError::Resource(
                        "execution-budget",
                        "native collection allocation/budget refused".into(),
                    )),
                    Outcome::Trap(23) => Some(MnError::Admit(
                        "runtime-value",
                        "invalid native collection value/layout".into(),
                    )),
                    Outcome::Trap(25) => Some(MnError::Resource(
                        "allocation-injected",
                        "native allocation fault seam fired".into(),
                    )),
                    Outcome::Trap(26) => Some(MnError::Resource(
                        "cancelled",
                        "native collection operation cancelled before commit".into(),
                    )),
                    _ => None,
                };
                if let Some(error) = error {
                    self.last_collections_run = Some(run);
                    return Err(error);
                }
                Some(run)
            } else {
                None
            };
            crate::collections_memory::check()?;
            let mut already_rooted = false;
            let mut superseded = Vec::new();
            if let (Some(store), Some(project), Some(id)) =
                (&self.store, &self.project, &manifest_id)
            {
                let roots = store
                    .root_artifacts(project, "soft")
                    .map_err(|e| MnError::Infra(format!("read roots: {e}")))?;
                already_rooted = roots.contains(id);
                // Reconstruct this profile's publication set after a process
                // restart too. Old five-profile roots belong to their own
                // manifest schema and must never be consumed or removed here.
                for old in roots.into_iter().filter(|old| old != id) {
                    if let Ok(previous) = art::get_manifest(store, &old) {
                        if previous.schema == art::MANIFEST_LAYER.schema_id
                            && previous.profile == layout::PROFILE
                            && previous.owner_module == owner
                            && previous.entry == entry
                        {
                            superseded.push(old);
                        }
                    }
                }
                store
                    .register_root(project, id, "soft")
                    .map_err(|e| MnError::Infra(format!("publish root: {e}")))?;
            }
            let published = link_driver::publish_collections(&linked, workdir);
            if published.is_err() {
                if let (Some(store), Some(project), Some(id)) =
                    (&self.store, &self.project, &manifest_id)
                {
                    // Reused current roots must not disappear on failed publish.
                    if !already_rooted {
                        store
                            .remove_root(project, "soft", id)
                            .map_err(|e| MnError::Infra(format!("rollback new root: {e}")))?;
                    }
                }
            }
            let published = published?;
            if let (Some(store), Some(project)) = (&self.store, &self.project) {
                for old in superseded {
                    if store.remove_root(project, "soft", &old).is_err() {
                        // The committed closure is safe; retain and report a
                        // stale root rather than report a failed transaction.
                        obs.counter("stale_publication_root_retained", 1);
                    }
                }
            }
            for (i, name) in crate::resources::PARTITION_NAMES.iter().enumerate() {
                obs.counter(&format!("ledger_peak_{name}"), obs.ledger.peaks()[i]);
            }
            obs.counter("ledger_peak_total", obs.ledger.peak_total());
            let build = MnBuild {
                exe_path: published.exe_path,
                receipt_path: published.receipt_path,
                manifest_fp: fp,
                manifest_artifact_id: manifest_id,
                units: objects.len(),
                unit_sha256: objects
                    .iter()
                    .map(|o| (o.name.clone(), sha256_hex(&o.bytes)))
                    .collect(),
                obs: obs.clone(),
            };
            Ok((build, run))
        })();
        // Reclaim only this request's known product paths. No recursive removal
        // and no traversal through a worktree link is involved.
        if let Some((exe, receipt)) = created_products {
            for path in [exe, receipt] {
                if let Some(error) = reclaim_candidate(&path) {
                    eprintln!("collections candidate retained: {error}");
                }
            }
        }
        let _ = std::fs::remove_dir(candidate_dir);
        result
    }
}
pub(crate) fn reclaim_candidate(path: &Path) -> Option<String> {
    match std::fs::remove_file(path) {
        Ok(()) => None,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
        Err(e) => Some(format!("{}: {e}", path.display())),
    }
}
pub(crate) fn next_candidate() -> u64 {
    static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn closure_admission_checks_cross_unit_signatures_and_entry_ambiguity() {
        let first = crate::collections_frontend::cold(
            "fn value() int { return 42 }\nfn main() int { return value() }",
            "mn.at",
        )
        .unwrap();
        let second=crate::collections_frontend::cold("fn value() bool { return true }\nfn main() int { if value() { return 42 }\n return 0 }","mn.at").unwrap();
        let mut units = first.units;
        let foreign = second
            .units
            .into_iter()
            .find(|u| u.funcs[0].name == "d_value")
            .unwrap();
        let slot = units
            .iter()
            .position(|u| u.funcs[0].name == "d_value")
            .unwrap();
        units[slot] = foreign;
        assert!(check_closure(&units, "main", false)
            .err()
            .unwrap()
            .message()
            .contains("signature mismatch"));
        let ambiguous = crate::collections_frontend::cold(
            "fn main() int { return 42 }\nfn d_main() int { return 43 }",
            "mn.at",
        )
        .unwrap();
        assert!(check_closure(&ambiguous.units, "d_main", false).is_err());
    }
}
