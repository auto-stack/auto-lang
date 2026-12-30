//! PLAN-1097 T-02: an AutoUI/`node` component program as a LOADABLE native
//! module.
//!
//! The shared front door already admits the component source
//! (`compile_component_event_program`) and the shared lowering already
//! produces the program MIR (field cells as scalars, one function per
//! handler / text leaf / init / seed). What was missing is a product path:
//! this module lowers ONCE with the init function as the root, splits the
//! usual way, emits every unit through the scalar-global `Program` lane,
//! adds the standalone data object that DEFINES the cell symbols, and links
//! the closure as a `/DLL` whose export table carries exactly the entries
//! the receipt names.
//!
//! Nothing here re-implements component semantics: the value surface, the
//! cell table, the handler set and the text leaves are the shared ones the
//! AV lane executes. The difference is only the product shape — machine
//! code plus an export table instead of ABC plus an interpreter.

use crate::emit;
use crate::link_driver::{self, ObjectInput};
use crate::symbols;
use crate::MnError;
use ace_av_core::mir::MirModule;
use ace_core::source::age_component::{
    compile_component_event_program_allow_stateless, compile_component_event_program_root,
};
use ace_core::source::age_h0::LegacyWidgetAlias;
use ace_lowering::{
    lower_checked_ac_auto_package_with_init, lower_checked_ac_package_with_init,
    lower_checked_auto_language_with_init,
    lower_checked_owned_with_init,
};
use std::path::Path;

pub mod generated_world;
pub mod release;
mod static_link;
mod static_units;

/// Numbers the scratch dirs of one process so two concurrent builds
/// never share one.
static SCRATCH_SEQ: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// Held while a pair is swapped into place: one publish at a time per
/// process.
static PUBLISH_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

/// ABI tag of the loadable module transport.
pub const ACMOD_ABI: &str = "ac.mod/1";

/// One callable entry of the module (init / seed / one handler / one text
/// leaf). `symbol` is the export the host resolves; `def_id` is the shared
/// front door's def identity, so a receipt can be diffed against the AV
/// lane's handler table without guessing.
#[derive(Clone, Debug)]
pub struct AcmodEntry {
    pub ordinal: u32,
    pub symbol: String,
    pub def_id: String,
    pub kind: AcmodEntryKind,
    pub msg: Option<String>,
    pub payload: Vec<String>,
    /// Machine carriers of the entry's parameters, in order (the frozen
    /// private ABI: `i32`/`i64` words). Arity is `params.len()`; a host
    /// checks it BEFORE building the call frame.
    pub params: Vec<String>,
    /// Machine carriers of the entry's result (empty = returns nothing).
    pub result: Vec<String>,
    /// A text leaf's host-callable thunk (`(out: i64, cap: i32) -> i32`, see
    /// `acmod_thunk`); `None` for every other kind.
    pub thunk: Option<String>,
    /// Asset-root handler with a host validation callback before commit.
    pub candidate: Option<String>,
    /// State-root mode: the MIR function the exported `symbol` wraps (the
    /// wrapper opens and closes the call epoch). `None` in module mode.
    pub target: Option<String>,
    /// PLAN-1190: when a root-mode handler takes a single `MirType::Record`
    /// parameter, the wrapper accepts `(root, wire_ptr, wire_len)` using this
    /// binary wire schema.
    pub record_param: Option<crate::acmod_state::RecordParamSpec>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AcmodEntryKind {
    Init,
    Seed,
    Handler,
    Text,
}

impl AcmodEntryKind {
    pub fn as_str(self) -> &'static str {
        match self {
            AcmodEntryKind::Init => "init",
            AcmodEntryKind::Seed => "seed",
            AcmodEntryKind::Handler => "handler",
            AcmodEntryKind::Text => "text",
        }
    }
}

/// One model field's state cell: where the host reads the current value.
#[derive(Clone, Debug)]
pub struct AcmodCell {
    pub name: String,
    pub spelling: String,
    /// Export symbol of the cell's storage (a data export).
    pub symbol: String,
    /// Width in bytes of the scalar carrier.
    pub width: u32,
    /// Index of the cell's global in the lowered module — the state-root
    /// layout order the per-cell frames are emitted in (never the program
    /// field index; the two differ when the module has extra globals).
    pub ordinal: usize,
}

/// The product of one build.
#[derive(Clone, Debug)]
pub struct AcmodProduct {
    pub module_path: std::path::PathBuf,
    pub receipt_path: std::path::PathBuf,
    pub receipt_json: String,
    pub entries: Vec<AcmodEntry>,
    pub cells: Vec<AcmodCell>,
    pub owner_axis: String,
    pub hir_profile: String,
    pub mir_profile: String,
    pub unit_count: usize,
}

fn front_door_error(ds: &[ace_core::atom_text::Diagnostic]) -> MnError {
    let joined = ds
        .iter()
        .map(|d| format!("{} {}: {} [bytes {}..{}]", d.stage.as_str(), d.code, d.message, d.span.start, d.span.end))
        .collect::<Vec<_>>()
        .join("; ");
    MnError::Unsupported("component-frontdoor", joined)
}

/// Build the loadable module for `source`.
///
/// `out_dir` receives `<stem>.acmod.dll` and `<stem>.acmod.json`; `stem` is
/// derived from `module_path` so a page keeps one identity across rebuilds.
pub fn build(
    source: &str,
    module_path: &str,
    alias: LegacyWidgetAlias,
    capabilities: &[String],
    out_dir: &Path,
    support_libs: &[std::path::PathBuf],
) -> Result<AcmodProduct, MnError> {
    // The same source cap the exe lane enforces (`config::MAX_INPUT_BYTES`):
    // the component front door reads the whole source before any bound.
    if source.len() > crate::config::MAX_INPUT_BYTES {
        return Err(MnError::Unsupported(
            "input-size",
            format!(
                "source is {} bytes, above the frozen input cap",
                source.len()
            ),
        ));
    }
    // The stateless admission: a component with no `model` field still has
    // text leaves, and machine code can evaluate them (`init` returns 0,
    // `seed` takes no parameters).
    let program = compile_component_event_program_allow_stateless(
        source,
        module_path,
        alias,
        capabilities,
        None,
        true,
    )
    .map_err(|ds| front_door_error(&ds))?;

    // One lowering, init as the root: the init function references every
    // cell, so the whole event-program closure lands in one module — the
    // same shape the AV session lowers (see `component_event_sessions`).
    let init_names = [program.init_def_id.clone()];
    let mut module = if program.hir_profile == ace_core::source::SourceProfile::Auto {
        lower_checked_auto_language_with_init(
            &program.checked,
            &program.init_def_id,
            0,
            &init_names,
        )
    } else {
        lower_checked_owned_with_init(&program.checked, &program.init_def_id, 0, &init_names)
    }
    .map_err(|e| MnError::Unsupported("component-lowering", format!("{e:?}")))?;
    if !module
        .capabilities
        .iter()
        .any(|c| c == ace_av_core::contract::AGE_ELEM_VIEW_CAPABILITY)
    {
        module
            .capabilities
            .push(ace_av_core::contract::AGE_ELEM_VIEW_CAPABILITY.to_string());
    }
    ace_av_core::mir_verify::verify_mir(&module)
        .map_err(|e| MnError::Unsupported("component-mir", format!("{e:?}")))?;
    // The text leaf (and every owned value) lowers to text-runtime calls
    // (`ac_rt_own_from_lit`/`ac_rt_own_free`), so a module carrying the text
    // capability links the landed `ac.runtime.text.v1` library — the same
    // split the exe lane uses (driver `build_arm`): a caller-supplied
    // support lib is linked as given (never silently dropped), otherwise the
    // runtime is auto-located when the module needs it. The library's
    // identity joins the receipt: the module's code is only meaningful
    // against the runtime it was linked with.
    let needs_text_runtime = module
        .capabilities
        .iter()
        .any(|c| c == ace_av_core::contract::TEXT_RUNTIME_CAPABILITY);
    let text_lib: Option<std::path::PathBuf> = match support_libs.first() {
        Some(p) => Some(p.clone()),
        None if needs_text_runtime => {
            Some(ace_av::text_runtime::text_runtime_lib().map_err(MnError::Infra)?)
        }
        None => None,
    };
    // PLAN-1167 T-01b1: a list-cell program links the collections runtime,
    // which embeds its own text runtime copy — linking the standalone text
    // lib too would define every `ac_rt_*` twice. A text-only module keeps the text lib alone.
    let libs = support_lib_plan(&program, &module, text_lib.as_ref(), support_libs, false)?;
    let text_lib_id = match libs.first() {
        Some(p) => Some(link_driver::file_identity(p)?),
        None => None,
    };

    let entry_defs = entry_defs(&program);
    let mut entries = Vec::with_capacity(entry_defs.len());
    for (ordinal, (kind, def_id, msg, payload)) in entry_defs.into_iter().enumerate() {
        // Every entry must exist as a real function in the lowered closure —
        // otherwise the receipt would name an export the link cannot resolve.
        let func = module
            .funcs
            .iter()
            .find(|f| f.name == def_id)
            .ok_or_else(|| {
                MnError::Unsupported(
                    "component-entry",
                    format!(
                        "entry `{def_id}` ({}) is absent from the lowered closure",
                        kind.as_str()
                    ),
                )
            })?;
        // The machine carriers the host builds its call frame from — the
        // frozen private ABI (`cranelift_sig_of_for`), not the MIR names: a
        // Str crosses as (i64 ptr, i32 len), a record as one i64 address.
        let machine = emit::cranelift_sig_of(&module, func.sig)?;
        let symbol = symbols::function_symbol(&module.owner, &def_id);
        entries.push(AcmodEntry {
            ordinal: ordinal as u32,
            symbol,
            target: None,
            params: machine
                .params
                .iter()
                .map(|p| carrier_name(p.value_type))
                .collect(),
            result: machine
                .returns
                .iter()
                .map(|r| carrier_name(r.value_type))
                .collect(),
            def_id,
            kind,
            msg,
            payload,
            thunk: None,
            candidate: None,
            record_param: None,
        });
    }

    // A model field without a scalar carrier is a named build rejection
    // that names the field, never a silent skip (`Str`/record fields stay
    // outside the scalar lane — Design 63 §6).
    let cells = cell_table(&program, &module)?;
    // The scalar-global lane's own admission: every initializer is a
    // zero-argument I32 function and no owned global moves.
    emit::admit_program_startup(&module)?;

    if std::env::var("ACE_DUMP_MIR").is_ok() {
        eprintln!("ZZMIR ENTER funcs={}", module.funcs.len());
        for f in &module.funcs {
            eprintln!("ZZMIR fn {} slots:", f.name);
            for (i, sl) in f.slots.iter().enumerate() {
                eprintln!("  s{i} ty={} kind={:?}", sl.ty, sl.kind);
            }
            for b in &f.blocks {
                for ins in &b.instrs {
                    eprintln!("  {ins:?}");
                }
            }
        }
    }
    let units = ace_av::cache::split_units(&module)
        .map_err(|e| MnError::Unsupported("component-units", e))?;
    let mut objects: Vec<ObjectInput> = Vec::with_capacity(units.len() + 1);
    // Only the units an entry names are needed; the closure's remaining
    // helpers ride along when a handler calls them, which the unit split
    // already guarantees (a callee is its own unit and is linked too).
    for unit in &units {
        let emitted = emit::emit_program_unit_coff(unit)?;
        objects.push(ObjectInput {
            name: emitted.symbol.clone(),
            bytes: emitted.bytes,
        });
    }
    objects.push(ObjectInput {
        name: "acmod-data".to_string(),
        bytes: emit::emit_program_data_coff(&module)?,
    });

    // Every text leaf gets a host-callable thunk: the leaf's own
    // `(ptr, len)` result is not a frame a host can call (`acmod_thunk`).
    for entry in entries
        .iter_mut()
        .filter(|entry| entry.kind == AcmodEntryKind::Text)
    {
        let thunk = crate::acmod_thunk::text_thunk_symbol(entry.ordinal);
        let bytes = crate::acmod_thunk::emit_text_thunk_coff(
            &module,
            &entry.def_id,
            &entry.symbol,
            &thunk,
        )?;
        objects.push(ObjectInput {
            name: thunk.clone(),
            bytes,
        });
        entry.thunk = Some(thunk);
    }

    let mut exports: Vec<String> = entries.iter().map(|e| e.symbol.clone()).collect();
    exports.extend(cells.iter().map(|c| c.symbol.clone()));
    // PLAN-1167 D-1167-03: the element frame is emitted per GLOBAL ordinal
    // (the state-root layout order), so the export names that ordinal.
    exports.extend(
        cells
            .iter()
            .enumerate()
            .filter(|(index, _)| program.list_fields.get(*index).copied().unwrap_or(false))
            .map(|(_, cell)| crate::acmod_state::list_elem_symbol(cell.ordinal as u32)),
    );
    exports.extend(entries.iter().filter_map(|e| e.thunk.clone()));

    let stem = Path::new(module_path)
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| "module".to_string());
    std::fs::create_dir_all(out_dir)
        .map_err(|e| MnError::Infra(format!("create {}: {e}", out_dir.display())))?;
    // Two sources with one file stem in one directory name one product;
    // the later build replaces the earlier one whole.
    let dll_path = out_dir.join(format!("{stem}.acmod.dll"));
    let receipt_path = out_dir.join(format!("{stem}.acmod.json"));
    // A private scratch dir per call (pid + an in-process sequence number):
    // concurrent builds into one output directory never share a staged
    // object. Scratch left by a crashed process is not reclaimed here.
    let workdir = out_dir.join(format!(
        ".link-{}-{}",
        std::process::id(),
        SCRATCH_SEQ.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
    ));
    let _ = std::fs::remove_dir_all(&workdir);
    let scratch = |error| {
        let _ = std::fs::remove_dir_all(&workdir);
        Err(error)
    };
    // The module is linked into scratch first: the published pair exists
    // only after it verified against its own receipt.
    let staged_dll = workdir.join(format!("{stem}.acmod.dll"));
    if let Err(error) = link_driver::link_dll(&objects, &exports, &staged_dll, &workdir, &libs) {
        return scratch(error);
    }
    let staged_bytes = match std::fs::read(&staged_dll) {
        Ok(bytes) => bytes,
        Err(e) => {
            let _ = std::fs::remove_dir_all(&workdir);
            return Err(MnError::Infra(format!(
                "read {}: {e}",
                staged_dll.display()
            )));
        }
    };
    let receipt = receipt_json(&ReceiptInput {
        program: &program,
        module: &module,
        entries: &entries,
        cells: &cells,
        dll_file_name: &format!("{stem}.acmod.dll"),
        dll_sha256: &sha256_hex(&staged_bytes),
        unit_count: units.len(),
        text_lib_id: text_lib_id.as_deref(),
        source_sha256: &sha256_hex(source.as_bytes()),
    });
    // The build is only done when the LOADER would accept the pair: the
    // receipt is re-parsed and checked against the staged module exactly as
    // `LoadedModule::load` will. A refused pair is never published.
    let verified = crate::acmod_load::parse_receipt(&receipt)
        .and_then(|parsed| crate::acmod_load::verify(&parsed, &staged_bytes));
    if let Err(error) = verified {
        return scratch(error);
    }
    let staged_receipt = workdir.join(format!("{stem}.acmod.json"));
    if let Err(e) = std::fs::write(&staged_receipt, &receipt) {
        let _ = std::fs::remove_dir_all(&workdir);
        return Err(MnError::Infra(format!(
            "write {}: {e}",
            staged_receipt.display()
        )));
    }
    // Receipt first, then module: between the two renames the directory
    // holds the NEW receipt beside the OLD module, which the loader refuses
    // by fingerprint — never an old receipt beside a new module. Every
    // failure branch restores the previous pair or names exactly what is
    // left (`acmod_publish`).
    let previous = workdir.join(format!("{stem}.acmod.json.previous"));
    // One publish at a time per process: two builds of one stem into one
    // directory would otherwise interleave their backup and rollback.
    // Builds in other processes are not serialized.
    let _publishing = PUBLISH_LOCK
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let published = crate::acmod_publish::publish_pair(
        &crate::acmod_publish::RealFs,
        &staged_receipt,
        &staged_dll,
        &receipt_path,
        &dll_path,
        &previous,
    );
    drop(_publishing);
    // link_dll reclaimed its staged objects; the scratch dir now holds
    // only the leftovers. A failure that kept the previous receipt there
    // needs it to stay.
    let keep_scratch = matches!(&published, Err(failure) if !failure.keep.is_empty());
    if !keep_scratch {
        let _ = std::fs::remove_dir_all(&workdir);
    }
    published.map_err(|failure| MnError::Infra(failure.message))?;

    Ok(AcmodProduct {
        module_path: dll_path,
        receipt_path,
        receipt_json: receipt,
        entries,
        cells,
        owner_axis: symbols::owner_axis(&module.owner),
        hir_profile: format!("{:?}", program.hir_profile),
        mir_profile: module.profile.clone(),
        unit_count: units.len(),
    })
}

/// PLAN-1165 T-01: build the module in **state-root mode**.
///
/// Same front door and the same lowering as `build`; the difference is the
/// product shape: the units are emitted on the stateful lane (every
/// function's machine frame leads with a `state: i64`), the cells live in
/// the caller's root instead of a module data object, and the receipt
/// publishes the root size, one read entry per field and the release entry
/// instead of cell symbols. `build` (module mode) is untouched.
pub fn build_root(
    source: &str,
    module_path: &str,
    alias: LegacyWidgetAlias,
    capabilities: &[String],
    out_dir: &Path,
    support_libs: &[std::path::PathBuf],
) -> Result<AcmodProduct, MnError> {
    if source.len() > crate::config::MAX_INPUT_BYTES {
        return Err(MnError::Unsupported(
            "input-size",
            format!(
                "source is {} bytes, above the frozen input cap",
                source.len()
            ),
        ));
    }
    let program =
        compile_component_event_program_root(source, module_path, alias, capabilities, None, true)
            .map_err(|ds| front_door_error(&ds))?;
    let source_sha256 = sha256_hex(source.as_bytes());
    build_root_from_program(
        program,
        &source_sha256,
        module_path,
        out_dir,
        support_libs,
        None,
        None,
        None,
        ace_core::source::age_package::w2::supports_wave2(capabilities),
        None,
        &[],
    )
}

/// PLAN-1166 T-03: the shared state-root build tail — everything after a
/// `ComponentEventProgram` exists (single source or package).
#[allow(clippy::too_many_arguments)]
/// PLAN-1167 T-01b1: which support libraries a state-root module links.
///
/// The caller passes the text runtime first and (for collection users) the
/// collections runtime second. The collections staticlib embeds the text
/// runtime, so exactly one of them is linked.
fn support_lib_plan(
    program: &ace_core::source::age_component::ComponentEventProgram,
    module: &MirModule,
    text_lib: Option<&std::path::PathBuf>,
    support_libs: &[std::path::PathBuf],
    record_input: bool,
) -> Result<Vec<std::path::PathBuf>, MnError> {
    // Keep the selected runtime in lockstep with state.open, including
    // JSON host results that need an arena even without any list cells.
    let needs_collections = record_input
        || crate::acmod_state::needs_collections(module)
        || program.list_fields.iter().any(|&is_list| is_list);
    if needs_collections {
        let collections = support_libs.get(1).cloned().ok_or_else(|| {
            MnError::Infra(
                "a collections module needs the collections runtime lib as the second support lib"
                    .to_string(),
            )
        })?;
        return Ok(vec![collections]);
    }
    Ok(text_lib.cloned().into_iter().collect())
}

fn build_root_from_program(
    program: ace_core::source::age_component::ComponentEventProgram,
    source_sha256: &str,
    module_path: &str,
    out_dir: &Path,
    support_libs: &[std::path::PathBuf],
    package: Option<(&str, &[(String, String)])>,
    graphics_hook: Option<(&str, String)>,
    root_component: Option<&ace_core::source::age_component::RootComponentLocation>,
    wave2: bool,
    release: Option<&release::BuildInfo>,
    seed_pages: &[String],
) -> Result<AcmodProduct, MnError> {
    if std::env::var("ACE_DUMP_MIR").is_ok() {
        eprintln!("BUILD_ROOT_ENTER funcs_hint={}", program.cell_names.len());
    }
    let init_names = [program.init_def_id.clone()];
    let mut module = if program.hir_profile == ace_core::source::SourceProfile::Auto
        && wave2 && package.is_some()
    {
        lower_checked_ac_auto_package_with_init(&program.checked, &program.init_def_id, 0, &init_names)
    } else if program.hir_profile == ace_core::source::SourceProfile::Auto {
        lower_checked_auto_language_with_init(
            &program.checked,
            &program.init_def_id,
            0,
            &init_names,
        )
    } else if package.is_some() {
        lower_checked_ac_package_with_init(&program.checked, &program.init_def_id, 0, &init_names)
    } else {
        lower_checked_owned_with_init(&program.checked, &program.init_def_id, 0, &init_names)
    }
    .map_err(|e| MnError::Unsupported("component-lowering", format!("{e:?}")))?;
    if !module
        .capabilities
        .iter()
        .any(|c| c == ace_av_core::contract::AGE_ELEM_VIEW_CAPABILITY)
    {
        module
            .capabilities
            .push(ace_av_core::contract::AGE_ELEM_VIEW_CAPABILITY.to_string());
    }
    if std::env::var("ACE_DUMP_MIR").is_ok() {
        eprintln!("ZZMIR ENTER funcs={}", module.funcs.len());
        for f in &module.funcs {
            eprintln!("ZZMIR fn {} blocks={}", f.name, f.blocks.len());
            for (si, sl) in f.slots.iter().enumerate() {
                eprintln!("ZZMIR  s{si} ty={} kind={:?}", sl.ty, sl.kind);
            }
            for b in &f.blocks {
                eprintln!("ZZMIR  block insns={}", b.instrs.len());
                for ins in &b.instrs {
                    eprintln!("ZZMIR   {ins:?}");
                }
            }
        }
    }
    let host = crate::acmod_host::profile(&module);
    let reads_materials = program
        .scene_values
        .iter()
        .any(|read| read.attr == ace_core::source::age_resources::MATERIAL2D_SCENE_RGBA);
    let reads_scene_or_batch = !program.scene_values.is_empty() || !program.batch_values.is_empty();
    let has_pkg_init = program
        .checked
        .module_globals()
        .is_some_and(|g| !g.init_fns.is_empty());
    if host.uses_assets()
        || host.uses_graphics()
        || reads_materials
        || (reads_scene_or_batch && has_pkg_init)
    {
        let globals = program.checked.module_globals().ok_or_else(|| {
            MnError::Unsupported(
                "acmod.state.asset-initializer",
                "AGE resources require a checked package initialization order".into(),
            )
        })?;
        let mut package_init = Vec::with_capacity(globals.init_fns.len());
        for name in &globals.init_fns {
            let name = format!("d_{name}");
            let index = module
                .funcs
                .iter()
                .position(|function| function.name == name)
                .ok_or_else(|| {
                    MnError::Unsupported(
                        "acmod.state.asset-initializer",
                        format!("missing checked package initializer `{name}`"),
                    )
                })?;
            package_init.push(index as u32);
        }
        module.init.splice(..0, package_init);
    }
    // The static package path lowers checked source above and retains the
    // immutable graph. It accepts no bytecode or cached MIR.
    let static_link = release.is_some_and(|info| info.static_link);
    let stats = if static_link && package.is_some() {
        ace_av_core::mir_verify::validate_static_age_source(&module)
    } else {
        ace_av_core::mir_verify::validate_mir(&module)
    }
    .map_err(|e| MnError::Unsupported("component-mir", format!("{e:?}")))?;
    if static_link && std::env::var_os("ACE_STATIC_VERIFY_STATS").is_some() {
        eprintln!(
            "static AGE MIR: {} functions, {} blocks, {} graph bytes, {} work steps, {} analysis bytes",
            module.funcs.len(), stats.total_blocks, module.heap_estimate(), stats.work_steps,
            stats.analysis_bytes,
        );
    }
    // The state-root admission (scalar carriers in this step, MIR zero-arg
    // initializers, no closure surface).
    emit::admit_stateful_module(&module)?;
    if static_link {
        let missing = crate::acmod_host::unsupported_widget_calls(&module);
        if !missing.is_empty() {
            return Err(MnError::Unsupported(
                "widget-host",
                format!("unavailable static widget services: {}", missing.into_iter().collect::<Vec<_>>().join(", ")),
            ));
        }
    }

    // The root lane's entry wrappers and state support import the call epoch
    // (`ac_rt_epoch_*`) and the owned-value release, both of which live in
    // the text runtime — every root module links it.
    let needs_text_runtime = true;
    let text_lib: Option<std::path::PathBuf> = match support_libs.first() {
        Some(p) => Some(p.clone()),
        None if needs_text_runtime => {
            Some(ace_av::text_runtime::text_runtime_lib().map_err(MnError::Infra)?)
        }
        None => None,
    };
    // PLAN-1167 T-01b1: a list-cell program links the collections runtime,
    // which embeds its own text runtime copy — linking the standalone text
    // lib too would define every `ac_rt_*` twice. A text-only module keeps the text lib alone.
    // The record transaction ABI imports collection helpers even for
    // scalar-only arguments. Match the handler signatures used for the
    // receipt; a text-only archive cannot resolve those imports.
    let mut record_input = false;
    if !crate::acmod_state::needs_collections(&module) {
        let handlers: std::collections::BTreeSet<_> =
            program.handlers.iter().map(|h| h.def_id.as_str()).collect();
        for f in &module.funcs {
            if handlers.contains(f.name.as_str())
                && crate::acmod_state::record_param_spec(&module, f.sig)?.is_some()
            {
                record_input = true;
                break;
            }
        }
    }
    let libs = support_lib_plan(&program, &module, text_lib.as_ref(), support_libs, record_input)?;
    let text_lib_id = match libs.first() {
        Some(p) => Some(link_driver::file_identity(p)?),
        None => None,
    };

    // Entries: the same defs, with the state word leading every frame.
    let mut entry_defs = entry_defs(&program);
    // Static callers may seed an oversized root by visiting the complete
    // sequence of scalar writers in receipt order, immediately after init.
    entry_defs.splice(
        2..2,
        seed_pages.iter().map(|id| (AcmodEntryKind::Seed, id.clone(), None, Vec::new())),
    );
    // An assets-only host lends read-only input. The validation wrapper
    // need not coordinate irreversible effects from unrelated services.
    let age_services = host.services.iter().all(|&id| {
        let service = &crate::acmod_host::SERVICES[id as usize];
        crate::acmod_host::age_service_id(service.symbol).is_some()
    });
    let age_only = !host.services.is_empty() && age_services;
    let mut entries = Vec::with_capacity(entry_defs.len());
    for (ordinal, (kind, def_id, msg, payload)) in entry_defs.into_iter().enumerate() {
        let func = module
            .funcs
            .iter()
            .find(|f| f.name == def_id)
            .ok_or_else(|| {
                MnError::Unsupported(
                    "component-entry",
                    format!(
                        "entry `{def_id}` ({}) is absent from the lowered closure",
                        kind.as_str()
                    ),
                )
            })?;
        let machine = emit::cranelift_sig_of(&module, func.sig)?;
        let record_param = if kind == AcmodEntryKind::Handler {
            crate::acmod_state::record_param_spec(&module, func.sig)?
        } else {
            None
        };
        let packed_scene = wave2
            && kind == AcmodEntryKind::Handler
            && !payload.is_empty()
            && msg
                .as_deref()
                .is_some_and(ace_core::source::age_package::w2::is_scene_event);
        if packed_scene
            && (!msg.as_deref().is_some_and(|name| {
                ace_core::source::age_package::w2::matches_event_payload(name, &payload)
            }) || !age_services)
        {
            return Err(MnError::Unsupported(
                "acmod.w2.payload",
                format!("incompatible Wave 2 event or host service for {def_id}"),
            ));
        }
        let mut params = vec!["i64".to_string()];
        if record_param.is_some() || packed_scene {
            params.push("i64".to_string());
            params.push("i32".to_string());
        } else {
            params.extend(machine.params.iter().map(|p| carrier_name(p.value_type)));
        }
        let target = symbols::function_symbol(&module.owner, &def_id);
        let symbol = if kind == AcmodEntryKind::Text {
            // A text leaf reaches the host through its thunk (whose own
            // frame carries the state word and the out buffer).
            target.clone()
        } else if packed_scene {
            crate::acmod_state::wave2_call_symbol(ordinal as u32)
        } else {
            crate::acmod_state::call_entry_symbol(ordinal as u32)
        };
        entries.push(AcmodEntry {
            ordinal: ordinal as u32,
            symbol,
            target: Some(target),
            params,
            // The host-visible entry is the transaction wrapper: it
            // always answers with the status word (B-3).
            result: if kind == AcmodEntryKind::Text {
                machine
                    .returns
                    .iter()
                    .map(|r| carrier_name(r.value_type))
                    .collect()
            } else {
                vec!["i32".to_string()]
            },
            def_id,
            kind,
            msg,
            payload,
            thunk: None,
            candidate: if packed_scene {
                Some(crate::acmod_state::wave2_candidate_symbol(ordinal as u32))
            } else {
                (kind == AcmodEntryKind::Handler && age_only)
                    .then(|| crate::acmod_state::candidate_entry_symbol(ordinal as u32))
            },
            record_param,
        });
    }

    // Cells: read back through one entry each; no module data object. The
    // root layout (cell offsets, str pairs, epoch region) is the module's.
    let root_layout = if static_link {
        crate::acmod_state::static_layout(&module)?
    } else {
        crate::acmod_state::layout(&module)?
    };
    let mut cells = Vec::with_capacity(program.cell_names.len());
    for (index, cell_name) in program.cell_names.iter().enumerate() {
        let ordinal = module
            .globals
            .iter()
            .position(|g| &g.name == cell_name)
            .ok_or_else(|| {
                MnError::Unsupported(
                    "component-cell",
                    format!("event cell `{cell_name}` missing from the lowered globals"),
                )
            })?;
        let slot = root_layout.cells.get(ordinal).cloned().ok_or_else(|| {
            MnError::Unsupported(
                "acmod.state.unsupported-carrier",
                format!("model field `{cell_name}` has no state-root slot"),
            )
        })?;
        let (name, spelling) = program
            .fields
            .get(index)
            .cloned()
            .unwrap_or_else(|| (cell_name.clone(), String::new()));
        cells.push(AcmodCell {
            name,
            spelling,
            symbol: crate::acmod_state::field_entry_symbol(ordinal as u32),
            width: slot.width,
            ordinal,
        });
    }

    let units = ace_av::cache::split_units(&module)
        .map_err(|e| MnError::Unsupported("component-units", e))?;
    let (units, list_users) = if static_link {
        let mut roots = entries.iter().map(|e| e.def_id.as_str()).collect::<Vec<_>>();
        roots.extend(program.scene_values.iter().map(|r| r.def_id.as_str()));
        roots.extend(program.batch_values.iter().map(|r| r.def_id.as_str()));
        roots.extend(graphics_hook.iter().map(|(_, id)| id.as_str()));
        roots.extend(module.init.iter().map(|&i| module.funcs[i as usize].name.as_str()));
        if let Some(entry) = module.funcs.get(module.entry as usize) {
            roots.push(&entry.name);
        }
        static_units::reachable(units, &roots, &root_layout)
    } else {
        (units, Default::default())
    };
    let mut objects: Vec<ObjectInput> = Vec::with_capacity(units.len() + 3);
    let console = static_link && module.host_imports.iter()
        .any(|import| import.symbol.starts_with("auto.console."));
    if console {
        objects.push(ObjectInput {
            name: crate::config::CONSOLE_WRITE_SYMBOL.into(),
            bytes: crate::console::emit_console_shim_coff()?,
        });
    }
    // PLAN-1172: the units share one host context while they lower.
    let emitted_units = crate::acmod_host::with_snapshot_context(
        &host,
        root_layout.host_off,
        static_link && root_layout.list_count != 0,
        || {
            units
                .iter()
                // PLAN-1190: a unit with error edges catches its guarded
                // failures; every other unit keeps its frozen emission.
                .map(|unit| {
                    emit::emit_stateful_unit_with_console(
                        unit,
                        crate::collections_lower::module_has_error_edges(unit),
                        console,
                    )
                })
                .collect::<Result<Vec<_>, MnError>>()
        },
    )?;
    for emitted in emitted_units {
        objects.push(ObjectInput {
            name: emitted.symbol.clone(),
            bytes: emitted.bytes,
        });
    }
    // One transaction wrapper per non-text entry (a text leaf is already
    // wrapped by its thunk).
    for entry in entries
        .iter()
        .filter(|entry| entry.kind != AcmodEntryKind::Text)
    {
        let target = entry
            .target
            .clone()
            .expect("root-mode non-text entries carry their target");
        let func = module
            .funcs
            .iter()
            .find(|f| symbols::function_symbol(&module.owner, &f.name) == target)
            .ok_or_else(|| {
                MnError::Unsupported(
                    "component-entry",
                    format!("entry target `{target}` is absent from the lowered closure"),
                )
            })?;
        let mut transaction = entry_host(&module, &host, &root_layout, &entry.def_id, entry.kind)?;
        transaction.observe = static_link;
        if static_link && entry.kind == AcmodEntryKind::Handler && list_users.contains(&entry.def_id) {
            transaction.lists = true;
        }
        let bytes = crate::acmod_state::emit_entry_wrapper_coff(
            &module,
            &target,
            &entry.symbol,
            func.sig,
            entry.kind == AcmodEntryKind::Init,
            &transaction,
        )?;
        objects.push(ObjectInput {
            name: entry.symbol.clone(),
            bytes,
        });
        if let Some(candidate) = &entry.candidate {
            let bytes = crate::acmod_state::emit_entry_wrapper_coff(
                &module,
                &target,
                candidate,
                func.sig,
                false,
                &crate::acmod_state::EntryHost {
                    candidate: true,
                    lists: root_layout.cells.iter().any(|cell| cell.is_list),
                    ..transaction
                },
            )?;
            objects.push(ObjectInput {
                name: candidate.clone(),
                bytes,
            });
        }
    }
    for entry in entries
        .iter_mut()
        .filter(|entry| entry.kind == AcmodEntryKind::Text)
    {
        let thunk = crate::acmod_thunk::text_thunk_symbol(entry.ordinal);
        // Nothing replays a text leaf: it may not suspend.
        entry_host(&module, &host, &root_layout, &entry.def_id, entry.kind)?;
        let bytes = crate::acmod_host::with_context(&host, root_layout.host_off, || {
            crate::acmod_thunk::emit_text_thunk_coff_stateful(
                &module,
                &entry.def_id,
                &entry.symbol,
                &thunk,
            )
        })?;
        objects.push(ObjectInput {
            name: thunk.clone(),
            bytes,
        });
        entry.thunk = Some(thunk);
    }
    for (ordinal, read) in program.scene_values.iter().enumerate() {
        let function = module
            .funcs
            .iter()
            .find(|f| f.name == read.def_id)
            .ok_or_else(|| {
                MnError::Unsupported(
                    "acmod.scene.frame",
                    format!(
                        "scene evaluator {} is absent from the lowered closure",
                        read.def_id
                    ),
                )
            })?;
        entry_host(
            &module,
            &host,
            &root_layout,
            &read.def_id,
            AcmodEntryKind::Text,
        )?;
        let target = symbols::function_symbol(&module.owner, &read.def_id);
        let symbol = crate::acmod_state::scene_read_symbol(ordinal);
        let bytes = match scene_read_kind(read.ty) {
            crate::acmod_load::SceneReadKind::Text => {
                crate::acmod_thunk::emit_text_thunk_coff_stateful(
                    &module,
                    &read.def_id,
                    &target,
                    &symbol,
                )?
            }
            _ => {
                crate::acmod_state::emit_scene_scalar_coff(&module, &target, function.sig, &symbol)?
            }
        };
        objects.push(ObjectInput {
            name: symbol,
            bytes,
        });
    }
    for (ordinal, batch) in program.batch_values.iter().enumerate() {
        let function = module
            .funcs
            .iter()
            .find(|f| f.name == batch.def_id)
            .ok_or_else(|| {
                MnError::Unsupported(
                    "acmod.scene.batch",
                    format!(
                        "batch evaluator {} is absent from the lowered closure",
                        batch.def_id
                    ),
                )
            })?;
        entry_host(
            &module,
            &host,
            &root_layout,
            &batch.def_id,
            AcmodEntryKind::Text,
        )?;
        let target = symbols::function_symbol(&module.owner, &batch.def_id);
        let symbol = crate::acmod_state::batch_read_symbol(ordinal);
        let bytes = crate::acmod_state::emit_scene_batch_record_coff(
            &module,
            &target,
            function.sig,
            &symbol,
            batch.width,
        )?;
        objects.push(ObjectInput {
            name: symbol,
            bytes,
        });
    }
    if let Some((name, def)) = &graphics_hook {
        let function = module
            .funcs
            .iter()
            .find(|function| function.name == *def)
            .ok_or_else(|| {
                MnError::Unsupported(
                    "acmod.graphics-hook",
                    format!("missing checked entry hook {name:?}"),
                )
            })?;
        entry_host(&module, &host, &root_layout, def, AcmodEntryKind::Text)?;
        let target = symbols::function_symbol(&module.owner, def);
        let symbol = crate::acmod_state::GRAPHICS_HOOK_SYMBOL;
        let bytes =
            crate::acmod_state::emit_scene_scalar_coff(&module, &target, function.sig, symbol)?;
        objects.push(ObjectInput {
            name: symbol.into(),
            bytes,
        });
        let symbol = crate::acmod_state::GRAPHICS_CANDIDATE_SYMBOL;
        let bytes = crate::acmod_state::emit_entry_wrapper_coff(
            &module,
            &target,
            symbol,
            function.sig,
            false,
            &crate::acmod_state::EntryHost {
                candidate: true,
                candidate_only: true,
                lists: root_layout.cells.iter().any(|cell| cell.is_list),
                ..Default::default()
            },
        )?;
        objects.push(ObjectInput {
            name: symbol.into(),
            bytes,
        });
    }
    objects.push(ObjectInput {
        name: "acmod-state".to_string(),
        bytes: crate::acmod_state::emit_state_support_with_dirty(
            &module,
            &root_layout,
            wave2,
            static_link.then_some(cells.as_slice()),
        )?,
    });

    let mut exports: Vec<String> = entries.iter().map(|e| e.symbol.clone()).collect();
    exports.extend(entries.iter().filter_map(|e| e.thunk.clone()));
    exports.extend(entries.iter().filter_map(|e| e.candidate.clone()));
    exports.extend((0..program.scene_values.len()).map(crate::acmod_state::scene_read_symbol));
    exports.extend((0..program.batch_values.len()).map(crate::acmod_state::batch_read_symbol));
    if graphics_hook.is_some() {
        exports.push(crate::acmod_state::GRAPHICS_HOOK_SYMBOL.into());
        exports.push(crate::acmod_state::GRAPHICS_CANDIDATE_SYMBOL.into());
    }
    exports.extend(cells.iter().map(|c| c.symbol.clone()));
    // PLAN-1167 D-1167-03: the element frame is emitted per GLOBAL ordinal
    // (the state-root layout order), so the export names that ordinal.
    exports.extend(
        cells
            .iter()
            .enumerate()
            .filter(|(index, _)| program.list_fields.get(*index).copied().unwrap_or(false))
            .map(|(_, cell)| crate::acmod_state::list_elem_symbol(cell.ordinal as u32)),
    );
    // PLAN-1190: serialized host read-back export for record state cells.
    exports.extend(
        cells
            .iter()
            .filter(|cell| {
                root_layout
                    .cells
                    .get(cell.ordinal)
                    .is_some_and(|slot| slot.record.is_some())
            })
            .map(|cell| crate::acmod_state::record_entry_symbol(cell.ordinal as u32)),
    );
    exports.push(crate::acmod_state::STATE_SIZE_SYMBOL.to_string());
    exports.push(crate::acmod_state::STATE_OPEN_SYMBOL.to_string());
    exports.push(crate::acmod_state::STATE_RELEASE_SYMBOL.to_string());
    if wave2 {
        exports.push(crate::acmod_state::WAVE2_CHECKPOINT_SYMBOL.to_string());
    }
    if host.uses_host() {
        exports.push(crate::acmod_host::BIND_SYMBOL.to_string());
    }

    let stem = Path::new(module_path)
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| "module".to_string());
    let storage = release.is_some()
        && module
            .host_imports
            .iter()
            .any(|import| import.symbol.starts_with("auto.widget.storage."));
    if storage {
        exports.extend(release::STORAGE.iter().map(|name| name.to_string()));
    }
    let size = crate::acmod_state::total_with_dirty(
        &root_layout,
        if static_link { cells.len() } else { 0 },
    )?;
    let make_receipt = |filename: &str, sha: &str| {
        let mut json = receipt_json_root(
            &program,
            &module,
            &entries,
            &cells,
            filename,
            sha,
            units.len(),
            text_lib_id.as_deref(),
            source_sha256,
            size,
            package,
            graphics_hook.as_ref().map(|(name, _)| *name),
            root_component,
            wave2,
        );
        if let Some(info) = release {
            info.add_to_receipt(&mut json, storage);
        }
        json
    };
    let (module_path, receipt_path, receipt) = if static_link {
        static_link::publish(out_dir, &stem, &objects, &libs, &make_receipt("", ""))?
    } else {
        publish_root(out_dir, &stem, &objects, &exports, &libs, make_receipt)?
    };

    Ok(AcmodProduct {
        module_path,
        receipt_path,
        receipt_json: receipt,
        entries,
        cells,
        owner_axis: symbols::owner_axis(&module.owner),
        hir_profile: format!("{:?}", program.hir_profile),
        mir_profile: module.profile.clone(),
        unit_count: units.len(),
    })
}

fn publish_root(
    out_dir: &Path,
    stem: &str,
    objects: &[ObjectInput],
    exports: &[String],
    libs: &[std::path::PathBuf],
    make_receipt: impl FnOnce(&str, &str) -> String,
) -> Result<(std::path::PathBuf, std::path::PathBuf, String), MnError> {
    std::fs::create_dir_all(out_dir)
        .map_err(|e| MnError::Infra(format!("create {}: {e}", out_dir.display())))?;
    let dll_path = out_dir.join(format!("{stem}.acmod.dll"));
    let receipt_path = out_dir.join(format!("{stem}.acmod.json"));
    // A per-call scratch dir: concurrent builders into ONE out dir (the
    // host's page-adoption tests, parallel cases) must never share it — a
    // shared name let one build's cleanup delete another's staged objects.
    let workdir = out_dir.join(format!(
        ".root-{}-{}",
        std::process::id(),
        SCRATCH_SEQ.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
    ));
    let _ = std::fs::remove_dir_all(&workdir);
    let staged_dll = workdir.join(format!("{stem}.acmod.dll"));
    if let Err(error) = link_driver::link_dll(objects, exports, &staged_dll, &workdir, libs) {
        let _ = std::fs::remove_dir_all(&workdir);
        return Err(error);
    }
    let staged_bytes = match std::fs::read(&staged_dll) {
        Ok(bytes) => bytes,
        Err(e) => {
            let _ = std::fs::remove_dir_all(&workdir);
            return Err(MnError::Infra(format!(
                "read {}: {e}",
                staged_dll.display()
            )));
        }
    };
    let dll_sha = sha256_hex(&staged_bytes);
    let receipt = make_receipt(&format!("{stem}.acmod.dll"), &dll_sha);
    let verified = crate::acmod_load::parse_receipt(&receipt)
        .and_then(|parsed| crate::acmod_load::verify(&parsed, &staged_bytes));
    if let Err(error) = verified {
        let _ = std::fs::remove_dir_all(&workdir);
        return Err(error);
    }
    let staged_receipt = workdir.join(format!("{stem}.acmod.json"));
    if let Err(e) = std::fs::write(&staged_receipt, &receipt) {
        let _ = std::fs::remove_dir_all(&workdir);
        return Err(MnError::Infra(format!(
            "write {}: {e}",
            staged_receipt.display()
        )));
    }
    let _publishing = PUBLISH_LOCK
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let published = crate::acmod_publish::publish_pair(
        &crate::acmod_publish::RealFs,
        &staged_receipt,
        &staged_dll,
        &receipt_path,
        &dll_path,
        &workdir.join(format!("{stem}.acmod.json.previous")),
    );
    drop(_publishing);
    let keep_scratch = matches!(&published, Err(failure) if !failure.keep.is_empty());
    if !keep_scratch {
        let _ = std::fs::remove_dir_all(&workdir);
    }
    published.map_err(|failure| MnError::Infra(failure.message))?;

    Ok((dll_path, receipt_path, receipt))
}

/// PLAN-1166 T-03: build the state-root module of a **package** entry.
///
/// `units` are the host-resolved module inputs (the entry included, keyed
/// `package::module`); the package lane binds them, the event derivation runs
/// over the bound entry component, and the same state-root tail emits the
/// module. The receipt's `source_sha256` is the **entry** module's source; the
/// package graph identity is published beside it (`entry`, `units[]`).
pub fn build_root_package(
    units: &[ace_core::source::packages::PackageModuleInput],
    entry: &str,
    alias: LegacyWidgetAlias,
    capabilities: &[String],
    out_dir: &Path,
    support_libs: &[std::path::PathBuf],
) -> Result<AcmodProduct, MnError> {
    build_root_package_with_hook(
        units,
        entry,
        alias,
        capabilities,
        out_dir,
        support_libs,
        None,
    )
}

pub fn build_root_package_with_hook(
    units: &[ace_core::source::packages::PackageModuleInput],
    entry: &str,
    alias: LegacyWidgetAlias,
    capabilities: &[String],
    out_dir: &Path,
    support_libs: &[std::path::PathBuf],
    hook: Option<&str>,
) -> Result<AcmodProduct, MnError> {
    build_root_package_with_node(
        units,
        entry,
        None,
        alias,
        capabilities,
        out_dir,
        support_libs,
        hook,
    )
}

/// PLAN-1105 T-06: build the state-root module of a package entry whose entry
/// module declares several components. `entry_node` names the component the
/// module serves; `None` keeps the single-component behaviour and turns an
/// ambiguous entry module into a named refusal.
pub fn build_root_package_with_node(
    units: &[ace_core::source::packages::PackageModuleInput],
    entry: &str,
    entry_node: Option<&str>,
    alias: LegacyWidgetAlias,
    capabilities: &[String],
    out_dir: &Path,
    support_libs: &[std::path::PathBuf],
    hook: Option<&str>,
) -> Result<AcmodProduct, MnError> {
    build_package_inner(
        units, entry, entry_node, alias, capabilities, out_dir, support_libs, hook, None,
    )
}

#[allow(clippy::too_many_arguments)]
fn build_package_inner(
    units: &[ace_core::source::packages::PackageModuleInput],
    entry: &str,
    entry_node: Option<&str>,
    alias: LegacyWidgetAlias,
    capabilities: &[String],
    out_dir: &Path,
    support_libs: &[std::path::PathBuf],
    hook: Option<&str>,
    release: Option<&release::BuildInfo>,
) -> Result<AcmodProduct, MnError> {
    if std::env::var("ACE_DUMP_MIR").is_ok() {
        eprintln!(
            "BUILD_ROOT_PACKAGE_ENTER entry={entry} node={entry_node:?} units={}",
            units.len()
        );
    }
    let (checked, seed_pages) = if release.is_some_and(|info| info.static_link) {
        ace_core::source::age_package::compile_static_age_package_events(
            units, entry, alias, capabilities, entry_node,
        )
    } else {
        ace_core::source::age_package::compile_age_package_event_program_with_node(
            units, entry, alias, capabilities, None, true, entry_node,
        )
        .map(|checked| (checked, Vec::new()))
    }
    .map_err(|ds| front_door_error(&ds))?;
    // Authored hashes and component location are the loader's binding.
    // The receipt also binds the adapted source and any generated overlay.
    let units = release.map_or(units, |info| info.authored.as_slice());
    let entry_src = units
        .iter()
        .find(|unit| format!("{}::{}", unit.package, unit.id) == entry)
        .map(|unit| unit.source.clone())
        .unwrap_or_default();
    let source_sha256 = sha256_hex(entry_src.as_bytes());
    let manifest: Vec<(String, String)> = units
        .iter()
        .map(|unit| {
            (
                format!("{}::{}", unit.package, unit.id),
                sha256_hex(unit.source.as_bytes()),
            )
        })
        .collect();
    let mut root_component = checked.root_component;
    if release.is_some() {
        release::restore_root(&entry_src, &mut root_component)?;
    }
    let program = ace_core::source::age_component::ComponentEventProgram {
        checked: checked.checked,
        fields: checked.fields,
        handlers: checked.handlers,
        text_def_ids: checked.text_def_ids,
        scene_values: checked.scene_values,
        batch_values: checked.batch_values,
        init_def_id: "d___age_ev_init".to_string(),
        seed_def_id: "d___age_ev_seed".to_string(),
        cell_names: checked.cell_names,
        text_leaf_count: checked.text_leaf_count,
        list_fields: checked.list_fields,
        absent_handlers: checked.absent_handlers,
        hir_profile: checked.hir_profile,
    };
    // The product's own file stem cannot carry the `::` of a module key.
    let stem_path = entry.rsplit("::").next().unwrap_or(entry);
    let graphics_hook = hook.map(|name| {
        let (package, module) = entry.split_once("::").unwrap_or((entry, entry));
        let symbol = ace_core::source::packages::fn_symbol(package, module, name, entry);
        (name, format!("d_{symbol}"))
    });
    build_root_from_program(
        program,
        &source_sha256,
        stem_path,
        out_dir,
        support_libs,
        Some((entry, &manifest)),
        graphics_hook,
        Some(&root_component),
        ace_core::source::age_package::w2::supports_wave2(capabilities),
        release,
        &seed_pages,
    )
}

/// The state-root receipt: `module.state_mode: "root"` plus a `state` block
/// (abi, size, align, the two state entries); `cells[]` name their read
/// entry and carry no offsets.
#[allow(clippy::too_many_arguments)]
fn receipt_json_root(
    program: &ace_core::source::age_component::ComponentEventProgram,
    module: &MirModule,
    entries: &[AcmodEntry],
    cells: &[AcmodCell],
    dll_file_name: &str,
    dll_sha256: &str,
    unit_count: usize,
    text_lib_id: Option<&str>,
    source_sha256: &str,
    size: u32,
    package: Option<(&str, &[(String, String)])>,
    graphics_hook: Option<&str>,
    root_component: Option<&ace_core::source::age_component::RootComponentLocation>,
    wave2: bool,
) -> String {
    let mut out = String::new();
    out.push_str("{\n");
    out.push_str(&format!("  \"abi\": \"{}\",\n", ACMOD_ABI));
    out.push_str(&format!(
        "  \"backend\": \"mn:{}+{}\",\n",
        ace_av_core::contract::AV_DATA_PROFILE,
        module.profile
    ));
    out.push_str(&format!(
        "  \"owner_axis\": \"{}\",\n",
        symbols::owner_axis(&module.owner)
    ));
    out.push_str(&format!(
        "  \"hir_profile\": \"{:?}\",\n",
        program.hir_profile
    ));
    out.push_str(&format!(
        "  \"mir_profile\": \"{}\",\n",
        json_escape(&module.profile)
    ));
    out.push_str(&format!("  \"source_sha256\": \"{source_sha256}\",\n"));
    if let Some(name) = graphics_hook {
        out.push_str(&format!(
            "  \"graphics_hook\": {{\"name\": \"{}\", \"body\": \"{}\", \"candidate\": \"{}\"}},\n",
            json_escape(name),
            crate::acmod_state::GRAPHICS_HOOK_SYMBOL,
            crate::acmod_state::GRAPHICS_CANDIDATE_SYMBOL,
        ));
    }
    if let Some((entry, manifest)) = package {
        out.push_str(&format!("  \"entry\": \"{}\",\n", json_escape(entry)));
        if let Some(root) = root_component {
            out.push_str(&format!(
                "  \"root_component\": {{\"name\": \"{}\", \"span\": {{\"start\": {}, \"end\": {}, \"line\": {}, \"col\": {}}}}},\n",
                json_escape(&root.name),
                root.span.start,
                root.span.end,
                root.line,
                root.col,
            ));
        }
        out.push_str("  \"modules\": [\n");
        for (index, (key, sha)) in manifest.iter().enumerate() {
            out.push_str(&format!(
                "    {{\"key\": \"{}\", \"source_sha256\": \"{}\"}}{}\n",
                json_escape(key),
                sha,
                if index + 1 == manifest.len() { "" } else { "," }
            ));
        }
        out.push_str("  ],\n");
    }
    if !program.scene_values.is_empty() {
        out.push_str("  \"scene_reads\": [\n");
        for (ordinal, read) in program.scene_values.iter().enumerate() {
            out.push_str(&format!(
                "    {{\"row\": \"{}\", \"attr\": \"{}\", \"axis\": {}, \"kind\": \"{}\", \"symbol\": \"{}\"}}{}\n",
                json_escape(&read.row),
                json_escape(&read.attr),
                read.axis.map_or_else(|| "null".to_string(), |axis| axis.to_string()),
                scene_read_kind(read.ty).as_str(),
                crate::acmod_state::scene_read_symbol(ordinal),
                if ordinal + 1 == program.scene_values.len() { "" } else { "," }
            ));
        }
        out.push_str("  ],\n");
    }
    if !program.batch_values.is_empty() {
        out.push_str("  \"batch_reads\": [\n");
        for (ordinal, batch) in program.batch_values.iter().enumerate() {
            out.push_str(&format!(
                "    {{\"row\": \"{}\", \"attr\": \"{}\", \"width\": {}, \"symbol\": \"{}\"}}{}\n",
                json_escape(&batch.row),
                json_escape(&batch.attr),
                batch.width,
                crate::acmod_state::batch_read_symbol(ordinal),
                if ordinal + 1 == program.batch_values.len() {
                    ""
                } else {
                    ","
                }
            ));
        }
        out.push_str("  ],\n");
    }
    out.push_str(&format!("  \"units\": {unit_count},\n"));
    out.push_str(&format!(
        "  \"capabilities\": [{}],\n",
        module
            .capabilities
            .iter()
            .map(|c| format!("\"{}\"", json_escape(c)))
            .collect::<Vec<_>>()
            .join(", ")
    ));
    out.push_str(&format!(
        "  \"text_lib_blake3\": {},\n",
        match text_lib_id {
            Some(id) => format!("\"{}\"", json_escape(id)),
            None => "null".to_string(),
        }
    ));
    out.push_str(&format!(
        "  \"module\": {{\"path\": \"{}\", \"sha256\": \"{}\", \"state_mode\": \"root\"}},\n",
        json_escape(dll_file_name),
        dll_sha256
    ));
    out.push_str(&format!(
        "  \"state\": {{\"abi\": \"{}\", \"size\": {}, \"align\": 8, \"size_entry\": \"{}\", \"open_entry\": \"{}\", \"release_entry\": \"{}\"}},\n",
        crate::acmod_state::STATE_ABI,
        size,
        crate::acmod_state::STATE_SIZE_SYMBOL,
        crate::acmod_state::STATE_OPEN_SYMBOL,
        crate::acmod_state::STATE_RELEASE_SYMBOL
    ));
    if wave2 {
        out.push_str(&format!(
            "  \"wave2_checkpoint\": \"{}\",\n",
            crate::acmod_state::WAVE2_CHECKPOINT_SYMBOL,
        ));
    }
    out.push_str("  \"cells\": [\n");
    let list_meta = crate::acmod_state::layout(module).ok();
    for (index, cell) in cells.iter().enumerate() {
        let is_list = program.list_fields.get(index).copied().unwrap_or(false);
        let slot = list_meta
            .as_ref()
            .and_then(|layout| layout.cells.get(cell.ordinal));
        let elements = if is_list {
            // Options share the list reader ABI (count 0 or 1). Preserve
            // the variant carrier in the receipt so the host publishes
            // null / Some(value) rather than a zero- or one-element array.
            let optional = if slot.is_some_and(|cell| cell.option_some_disc.is_some()) {
                ", \"optional\": true"
            } else {
                ""
            };
            slot.and_then(|slot| slot.element.as_ref())
                .map(|element| {
                    let kind = match element.kind {
                        crate::acmod_state::ListElemKind::Scalar => "scalar",
                        crate::acmod_state::ListElemKind::Str => "str",
                        crate::acmod_state::ListElemKind::Record => "record",
                        crate::acmod_state::ListElemKind::Dyn => "dyn",
                        crate::acmod_state::ListElemKind::Object => "object",
                        crate::acmod_state::ListElemKind::List => "list",
                    };
                    // PLAN-1167 T-02b: a record element publishes its field
                    // descriptors (name/kind/width/image offset, declaration
                    // order) so the host can build the record value.
                    let fields = element
                        .fields
                        .iter()
                        .map(|field| {
                            let kind = match field.kind {
                                crate::acmod_state::ListElemKind::Str => "str",
                                // PLAN-1190: a nested `List<T>` leaf answers
                                // (u32 LE length, JSON UTF-8) like a `str`.
                                crate::acmod_state::ListElemKind::List => "list",
                                _ => "scalar",
                            };
                            format!(
                                "{{\"name\": \"{}\", \"kind\": \"{kind}\", \"type\": \"{}\", \"width\": {}, \"offset\": {}}}",
                                json_escape(&field.name),
                                json_escape(field.type_name),
                                field.width,
                                field.offset
                            )
                        })
                        .collect::<Vec<_>>()
                        .join(", ");
                    format!(
                        "{optional}, \"elements\": {{\"kind\": \"{kind}\", \"type\": \"{}\", \"width\": {}, \"record_size\": {}, \"offsets\": [{}], \"fields\": [{}]}}, \"element_entry\": \"{}\"",
                        element.type_name,
                        element.width,
                        element.record_size,
                        element
                            .str_offsets
                            .iter()
                            .map(|offset| offset.to_string())
                            .collect::<Vec<_>>()
                            .join(", "),
                        fields,
                        json_escape(&crate::acmod_state::list_elem_symbol(cell.ordinal as u32))
                    )
                })
                .unwrap_or_default()
        } else {
            slot.and_then(|slot| slot.record.as_ref())
                .map(|record| {
                    let fields = record
                        .fields
                        .iter()
                        .map(|field| {
                            let kind = match field.kind {
                                crate::acmod_state::ListElemKind::Str => "str",
                                _ => "scalar",
                            };
                            format!(
                                "{{\"name\": \"{}\", \"kind\": \"{kind}\", \"type\": \"{}\", \"width\": {}, \"offset\": {}}}",
                                json_escape(&field.name),
                                json_escape(field.type_name),
                                field.width,
                                field.offset
                            )
                        })
                        .collect::<Vec<_>>()
                        .join(", ");
                    format!(
                        ", \"record\": {{\"type\": \"{}\", \"record_size\": {}, \"fields\": [{}]}}, \"record_entry\": \"{}\"",
                        json_escape(&cell.spelling),
                        record.record_size,
                        fields,
                        json_escape(&crate::acmod_state::record_entry_symbol(cell.ordinal as u32))
                    )
                })
                .unwrap_or_default()
        };
        out.push_str(&format!(
            "    {{\"name\": \"{}\", \"type\": \"{}\", \"field_entry\": \"{}\", \"width\": {}{}}}{}\n",
            json_escape(&cell.name),
            json_escape(&cell.spelling),
            json_escape(&cell.symbol),
            cell.width,
            elements,
            if index + 1 == cells.len() { "" } else { "," }
        ));
    }
    out.push_str("  ],\n");
    // PLAN-1172: only a module that touches a host service carries the
    // binding contract; every other receipt is byte-identical.
    {
        let host = crate::acmod_host::profile(module);
        if host.uses_host() {
            let rows: Vec<String> = host
                .receipt_services(module)
                .iter()
                .map(|s| {
                    format!(
                        "{{\"symbol\": \"{}\", \"sig\": \"{}\", \"capability\": \"{}\", \"suspend\": {}}}",
                        json_escape(&s.symbol),
                        json_escape(&s.sig),
                        json_escape(&s.capability),
                        s.suspend
                    )
                })
                .collect();
            out.push_str(&format!(
                "  \"host\": {{\"bind_entry\": \"{}\", \"table_abi\": \"{}\", \"suspend_status\": {}}},\n",
                crate::acmod_host::BIND_SYMBOL,
                host.table_contract().2,
                crate::acmod_host::SUSPENDED
            ));
            out.push_str(&format!("  \"host_services\": [{}],\n", rows.join(", ")));
        }
    }
    if !program.absent_handlers.is_empty() {
        out.push_str("  \"absent_handlers\": [\n");
        for (index, (msg, reason)) in program.absent_handlers.iter().enumerate() {
            out.push_str(&format!(
                "    {{\"msg\": \"{}\", \"reason\": \"{}\"}}{}\n",
                json_escape(msg),
                json_escape(reason),
                if index + 1 == program.absent_handlers.len() {
                    ""
                } else {
                    ","
                }
            ));
        }
        out.push_str("  ],\n");
    }
    out.push_str("  \"entries\": [\n");
    for (index, entry) in entries.iter().enumerate() {
        let candidate = entry
            .candidate
            .as_deref()
            .map(|symbol| format!(", \"candidate_entry\": \"{}\"", json_escape(symbol)))
            .unwrap_or_default();
        let record_param = entry
            .record_param
            .as_ref()
            .map(|spec| format!(", \"record_param\": {}", spec.receipt_json()))
            .unwrap_or_default();
        out.push_str(&format!(
            "    {{\"ordinal\": {}, \"kind\": \"{}\", \"def_id\": \"{}\", \"symbol\": \"{}\", \"msg\": {}, \"payload\": [{}], \"params\": [{}], \"result\": [{}], \"thunk\": {}{candidate}{record_param}}}{}\n",
            entry.ordinal,
            entry.kind.as_str(),
            json_escape(&entry.def_id),
            json_escape(&entry.symbol),
            match &entry.msg {
                Some(msg) => format!("\"{}\"", json_escape(msg)),
                None => "null".to_string(),
            },
            entry
                .payload
                .iter()
                .map(|p| format!("\"{}\"", json_escape(p)))
                .collect::<Vec<_>>()
                .join(", "),
            entry
                .params
                .iter()
                .map(|p| format!("\"{}\"", json_escape(p)))
                .collect::<Vec<_>>()
                .join(", "),
            entry
                .result
                .iter()
                .map(|p| format!("\"{}\"", json_escape(p)))
                .collect::<Vec<_>>()
                .join(", "),
            match &entry.thunk {
                Some(thunk) => format!("\"{}\"", json_escape(thunk)),
                None => "null".to_string(),
            },
            if index + 1 == entries.len() { "" } else { "," }
        ));
    }
    out.push_str("  ]\n");
    out.push_str("}\n");
    out
}

pub(crate) fn scene_read_kind(ty: ace_core::source::ast::TypeWord) -> crate::acmod_load::SceneReadKind {
    use crate::acmod_load::SceneReadKind;
    use ace_core::source::ast::TypeWord;
    match ty {
        TypeWord::I32 => SceneReadKind::Int,
        TypeWord::Float => SceneReadKind::Float,
        TypeWord::Bool => SceneReadKind::Bool,
        TypeWord::StrOwned => SceneReadKind::Text,
        _ => unreachable!("scene evaluator types are selected by the package front door"),
    }
}

/// PLAN-1172: one entry's host transaction. An entry suspends when its body
/// reaches a pending call; every other entry kind (the root initializer,
/// seeds, text leaves) is refused by name — nothing replays them.
fn entry_host(
    module: &MirModule,
    host: &crate::acmod_host::Profile,
    layout: &crate::acmod_state::Layout,
    def_id: &str,
    kind: AcmodEntryKind,
) -> Result<crate::acmod_state::EntryHost, MnError> {
    let mut out = crate::acmod_state::EntryHost {
        bind_before_init: kind == AcmodEntryKind::Init
            && (host.uses_assets() || host.uses_graphics()),
        ..Default::default()
    };
    if !host
        .suspend_symbols
        .contains(&symbols::function_symbol(&module.owner, def_id))
    {
        return Ok(out);
    }
    // The generated root initializer and a text leaf have no replay path;
    // an `Init` *message* handler is an ordinary entry and may suspend.
    if kind != AcmodEntryKind::Handler {
        return Err(MnError::Unsupported(
            match kind {
                AcmodEntryKind::Init => "ac.host.suspend-in-init",
                AcmodEntryKind::Seed => "ac.host.suspend-in-seed",
                _ => "ac.host.suspend-in-text-leaf",
            },
            format!(
                "{def_id}: a {} entry cannot reach a pending host call (nothing replays it)",
                kind.as_str()
            ),
        ));
    }
    out.suspend = true;
    out.lists = layout.cells.iter().any(|c| c.is_list);
    // Any function of the entry's call closure may write storage; the
    // staging lives in the collections runtime, linked only when touched.
    out.storage = out.suspend && crate::acmod_state::needs_collections(module);
    Ok(out)
}

type EntrySpec = (AcmodEntryKind, String, Option<String>, Vec<String>);

fn entry_defs(program: &ace_core::source::age_component::ComponentEventProgram) -> Vec<EntrySpec> {
    let mut defs: Vec<EntrySpec> = Vec::new();
    defs.push((
        AcmodEntryKind::Init,
        program.init_def_id.clone(),
        None,
        Vec::new(),
    ));
    defs.push((
        AcmodEntryKind::Seed,
        program.seed_def_id.clone(),
        None,
        Vec::new(),
    ));
    for handler in &program.handlers {
        defs.push((
            AcmodEntryKind::Handler,
            handler.def_id.clone(),
            Some(handler.msg.clone()),
            handler.payload.clone(),
        ));
    }
    for def in &program.text_def_ids {
        defs.push((AcmodEntryKind::Text, def.clone(), None, Vec::new()));
    }
    defs
}

fn cell_table(
    program: &ace_core::source::age_component::ComponentEventProgram,
    module: &MirModule,
) -> Result<Vec<AcmodCell>, MnError> {
    let mut cells = Vec::with_capacity(program.cell_names.len());
    for (index, cell_name) in program.cell_names.iter().enumerate() {
        let ordinal = module
            .globals
            .iter()
            .position(|g| &g.name == cell_name)
            .ok_or_else(|| {
                MnError::Unsupported(
                    "component-cell",
                    format!("event cell `{cell_name}` missing from the lowered globals"),
                )
            })?;
        let global = &module.globals[ordinal];
        let carrier = emit::scalar_global_carrier(module.types.get(global.ty as usize))
            .ok_or_else(|| {
                MnError::Unsupported(
                    "acmod.state.unsupported-carrier",
                    format!(
                        "model field `{}` (`{}`) has no scalar state carrier",
                        program
                            .fields
                            .get(index)
                            .map(|(name, _)| name.as_str())
                            .unwrap_or(cell_name),
                        program
                            .fields
                            .get(index)
                            .map(|(_, spelling)| spelling.as_str())
                            .unwrap_or("")
                    ),
                )
            })?;
        let (name, spelling) = program
            .fields
            .get(index)
            .cloned()
            .unwrap_or_else(|| (cell_name.clone(), String::new()));
        cells.push(AcmodCell {
            name,
            spelling,
            symbol: symbols::global_symbol(&module.owner, ordinal as u32),
            width: carrier.bytes(),
            ordinal,
        });
    }
    Ok(cells)
}

fn carrier_name(ty: cranelift_codegen::ir::Type) -> String {
    match ty {
        cranelift_codegen::ir::types::I32 => "i32".to_string(),
        cranelift_codegen::ir::types::I64 => "i64".to_string(),
        other => format!("{other:?}"),
    }
}

fn sha256_hex(bytes: &[u8]) -> String {
    use sha2::{Digest, Sha256};
    let mut hasher = Sha256::new();
    hasher.update(bytes);
    hasher
        .finalize()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

fn json_escape(value: &str) -> String {
    let mut out = String::with_capacity(value.len() + 2);
    for ch in value.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out
}

/// Everything the receipt states, gathered so the renderer has one input.
struct ReceiptInput<'a> {
    program: &'a ace_core::source::age_component::ComponentEventProgram,
    module: &'a MirModule,
    entries: &'a [AcmodEntry],
    cells: &'a [AcmodCell],
    dll_file_name: &'a str,
    dll_sha256: &'a str,
    unit_count: usize,
    text_lib_id: Option<&'a str>,
    source_sha256: &'a str,
}

fn receipt_json(input: &ReceiptInput) -> String {
    let ReceiptInput {
        program,
        module,
        entries,
        cells,
        dll_file_name,
        dll_sha256,
        unit_count,
        text_lib_id,
        source_sha256,
    } = *input;
    let mut out = String::new();
    out.push_str("{\n");
    out.push_str(&format!("  \"abi\": \"{}\",\n", ACMOD_ABI));
    out.push_str(&format!(
        "  \"backend\": \"mn:{}+{}\",\n",
        ace_av_core::contract::AV_DATA_PROFILE,
        module.profile
    ));
    out.push_str(&format!(
        "  \"owner_axis\": \"{}\",\n",
        symbols::owner_axis(&module.owner)
    ));
    out.push_str(&format!(
        "  \"hir_profile\": \"{:?}\",\n",
        program.hir_profile
    ));
    out.push_str(&format!(
        "  \"mir_profile\": \"{}\",\n",
        json_escape(&module.profile)
    ));
    out.push_str(&format!("  \"source_sha256\": \"{source_sha256}\",\n"));
    out.push_str(&format!("  \"units\": {unit_count},\n"));
    out.push_str(&format!(
        "  \"capabilities\": [{}],\n",
        module
            .capabilities
            .iter()
            .map(|c| format!("\"{}\"", json_escape(c)))
            .collect::<Vec<_>>()
            .join(", ")
    ));
    out.push_str(&format!(
        "  \"text_lib_blake3\": {},\n",
        match text_lib_id {
            Some(id) => format!("\"{}\"", json_escape(id)),
            None => "null".to_string(),
        }
    ));
    out.push_str(&format!(
        "  \"module\": {{\"path\": \"{}\", \"sha256\": \"{}\", \"state_mode\": \"module\"}},\n",
        json_escape(dll_file_name),
        dll_sha256
    ));
    out.push_str("  \"cells\": [\n");
    for (index, cell) in cells.iter().enumerate() {
        out.push_str(&format!(
            "    {{\"name\": \"{}\", \"type\": \"{}\", \"symbol\": \"{}\", \"width\": {}}}{}\n",
            json_escape(&cell.name),
            json_escape(&cell.spelling),
            json_escape(&cell.symbol),
            cell.width,
            if index + 1 == cells.len() { "" } else { "," }
        ));
    }
    out.push_str("  ],\n");
    if !program.absent_handlers.is_empty() {
        out.push_str("  \"absent_handlers\": [\n");
        for (index, (msg, reason)) in program.absent_handlers.iter().enumerate() {
            out.push_str(&format!(
                "    {{\"msg\": \"{}\", \"reason\": \"{}\"}}{}\n",
                json_escape(msg),
                json_escape(reason),
                if index + 1 == program.absent_handlers.len() {
                    ""
                } else {
                    ","
                }
            ));
        }
        out.push_str("  ],\n");
    }
    out.push_str("  \"entries\": [\n");
    for (index, entry) in entries.iter().enumerate() {
        let record_param = entry
            .record_param
            .as_ref()
            .map(|spec| format!(", \"record_param\": {}", spec.receipt_json()))
            .unwrap_or_default();
        out.push_str(&format!(
            "    {{\"ordinal\": {}, \"kind\": \"{}\", \"def_id\": \"{}\", \"symbol\": \"{}\", \"msg\": {}, \"payload\": [{}], \"params\": [{}], \"result\": [{}], \"thunk\": {}{record_param}}}{}",
            entry.ordinal,
            entry.kind.as_str(),
            json_escape(&entry.def_id),
            json_escape(&entry.symbol),
            match &entry.msg {
                Some(msg) => format!("\"{}\"", json_escape(msg)),
                None => "null".to_string(),
            },
            entry
                .payload
                .iter()
                .map(|p| format!("\"{}\"", json_escape(p)))
                .collect::<Vec<_>>()
                .join(", "),
            entry
                .params
                .iter()
                .map(|p| format!("\"{}\"", json_escape(p)))
                .collect::<Vec<_>>()
                .join(", "),
            entry
                .result
                .iter()
                .map(|p| format!("\"{}\"", json_escape(p)))
                .collect::<Vec<_>>()
                .join(", "),
            match &entry.thunk {
                Some(thunk) => format!("\"{}\"", json_escape(thunk)),
                None => "null".to_string(),
            },
            if index + 1 == entries.len() { "" } else { "," }
        ));
    }
    out.push_str("  ]\n");
    out.push_str("}\n");
    out
}
