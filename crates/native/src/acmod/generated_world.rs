//! Prebuild the generated mixed-regions behavior using its checked Auto
//! package and the ordinary AC state-root, link and receipt machinery.

use super::{front_door_error, publish_root, sha256_hex, ACMOD_ABI};
use crate::{acmod_state as state, emit, link_driver::ObjectInput, symbols, MnError};
use ace_av_core::mir::{CalleeRef, MirInstr, MirModule, MirType};
use ace_core::source::{
    adapter::{emit_resolved_packages_parts_profile, resolve_auto_package},
    ast::TypeWord,
    cst::FrontBudget,
    packages::{
        bind_generated_world_with_locals, fn_symbol, PackageModuleInput, GENERATED_WORLD_CAPABILITY,
        PACKAGES_CAPABILITY,
    },
    typecheck_with, SourceProfile,
};
use serde_json::json;
use std::{
    collections::{BTreeMap, BTreeSet},
    path::Path,
};

pub const WORLD_ENTRY: &str = "world::generated";
pub const WORLD_ABI: &str = "ac.generated-world/1";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ScalarKind {
    Int,
    Float,
}

impl ScalarKind {
    fn name(self) -> &'static str {
        match self {
            Self::Int => "int",
            Self::Float => "float",
        }
    }

    fn mir(self) -> MirType {
        match self {
            Self::Int => MirType::I32,
            Self::Float => MirType::F32,
        }
    }

    fn source(self) -> TypeWord {
        match self {
            Self::Int => TypeWord::Int,
            Self::Float => TypeWord::Float,
        }
    }
}

/// The original host uses integer arguments for instance and text indices.
/// Update takes a single f32's exact bits on the i32 native carrier.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Frame {
    Call,
    CallInt,
    CallFloat,
    Read(usize),
    Scalar {
        args: &'static [ScalarKind],
        result: Option<ScalarKind>,
    },
    Transaction {
        args: &'static [ScalarKind],
        result: ScalarKind,
    },
}

impl Frame {
    fn args(self) -> Option<&'static [ScalarKind]> {
        const INT_ARGS: [ScalarKind; 3] = [ScalarKind::Int; 3];
        match self {
            Self::Call => Some(&[]),
            Self::CallInt => Some(&[ScalarKind::Int]),
            Self::CallFloat => Some(&[ScalarKind::Float]),
            Self::Read(count) => INT_ARGS.get(..count),
            Self::Scalar { args, result } if args.len() <= if result.is_some() { 3 } else { 4 } => {
                Some(args)
            }
            Self::Transaction { args, .. } if args.len() <= 3 => Some(args),
            Self::Scalar { .. } | Self::Transaction { .. } => None,
        }
    }

    fn result(self) -> Option<ScalarKind> {
        match self {
            Self::Read(_) => Some(ScalarKind::Int),
            Self::Scalar { result, .. } => result,
            Self::Transaction { result, .. } => Some(result),
            _ => None,
        }
    }

    pub fn carriers(self) -> Vec<&'static str> {
        let mut params = vec!["i64"];
        if let Some(args) = self.args() {
            params.extend(std::iter::repeat_n("i32", args.len()));
        }
        if self.result().is_some() {
            params.extend(["i64", "i32"]);
        }
        params
    }

    pub fn contract_name(self) -> String {
        match self {
            Self::Call => "call".into(),
            Self::CallInt => "call.int".into(),
            Self::CallFloat => "call.float".into(),
            Self::Read(count) => format!("read.{count}"),
            Self::Scalar { args, result } => format!(
                "scalar({})->{}",
                args.iter()
                    .map(|kind| kind.name())
                    .collect::<Vec<_>>()
                    .join(","),
                result.map_or("unit", ScalarKind::name),
            ),
            Self::Transaction { args, result } => format!(
                "transaction({})->{}",
                args.iter()
                    .map(|kind| kind.name())
                    .collect::<Vec<_>>()
                    .join(","),
                result.name(),
            ),
        }
    }
}

fn unsupported(message: impl Into<String>) -> MnError {
    MnError::Unsupported(WORLD_ABI, message.into())
}

/// The sources include the original world, UI artifact, generation identity
/// and author closure. The host supplies the entries described by that
/// same UI artifact. Publish the machine image and receipt as one pair.
pub fn build(
    sources: &[(String, &str)],
    frames: &BTreeMap<String, Frame>,
    out: &Path,
    collections_lib: &Path,
) -> Result<(), MnError> {
    build_with_tables(sources, frames, out, collections_lib, &BTreeMap::new())
}

fn table_identity(tables: &BTreeMap<String, ScalarKind>) -> serde_json::Value {
    serde_json::to_value(
        tables
            .iter()
            .map(|(name, ty)| (name, ty.name()))
            .collect::<BTreeMap<_, _>>(),
    )
    .expect("table identity contains only strings")
}

pub fn build_with_tables(
    sources: &[(String, &str)],
    frames: &BTreeMap<String, Frame>,
    out: &Path,
    collections_lib: &Path,
    tables: &BTreeMap<String, ScalarKind>,
) -> Result<(), MnError> {
    build_with_layout(sources, frames, out, collections_lib, tables, &[])
}

pub fn build_with_layout(
    sources: &[(String, &str)],
    frames: &BTreeMap<String, Frame>,
    out: &Path,
    collections_lib: &Path,
    tables: &BTreeMap<String, ScalarKind>,
    float_locals: &[&str],
) -> Result<(), MnError> {
    let world = sources
        .iter()
        .find(|(key, _)| key == WORLD_ENTRY)
        .map(|(_, source)| *source)
        .ok_or_else(|| unsupported("missing original generated world"))?;
    if frames.get("app_start") != Some(&Frame::Call)
        || frames.get("app_update") != Some(&Frame::CallFloat)
        || frames.contains_key("main")
    {
        return Err(unsupported("invalid generated lifecycle contract"));
    }
    let caps = [
        PACKAGES_CAPABILITY,
        GENERATED_WORLD_CAPABILITY,
        "ac.runtime.text.v1",
    ]
    .map(str::to_owned);
    let table_types = tables
        .iter()
        .map(|(name, ty)| (name.clone(), ty.source()))
        .collect();
    let bound = bind_generated_world_with_locals(
        PackageModuleInput {
            package: "world".into(),
            version: "1.0.0".into(),
            id: "generated".into(),
            source: world.into(),
            provider: None,
        },
        WORLD_ENTRY,
        &caps,
        FrontBudget::WORK_OWNED_64MIB,
        &table_types,
        float_locals,
    )
    .map_err(|error| front_door_error(&[error.diagnostic]))?;
    let resolved =
        resolve_auto_package(&bound.program, &caps).map_err(|ds| front_door_error(&ds))?;
    typecheck_with(&resolved, SourceProfile::Auto).map_err(|ds| front_door_error(&ds))?;
    let parts =
        emit_resolved_packages_parts_profile(&resolved, &bound, "packages", SourceProfile::Auto)
            .map_err(|ds| front_door_error(&ds))?;
    let checked =
        ace_core::verify::verify_auto_language(parts.bundle).map_err(|ds| front_door_error(&ds))?;
    let entry = |name| format!("d_{}", fn_symbol("world", "generated", name, WORLD_ENTRY));
    let init = bound
        .module_init_fns
        .get(WORLD_ENTRY)
        .map(|name| format!("d_{name}"))
        .ok_or_else(|| unsupported("generated world has no module initializer"))?;
    let init_names = std::slice::from_ref(&init);
    let module = ace_lowering::lower_checked_auto_language_with_init(
        &checked,
        &entry("app_start"),
        0,
        init_names,
    )
    .map_err(|error| unsupported(format!("generated world lowering: {error:?}")))?;
    ace_av_core::mir_verify::verify_mir(&module)
        .map_err(|error| unsupported(format!("generated world MIR: {error:?}")))?;
    if !module.host_imports.is_empty()
        || module
            .funcs
            .iter()
            .flat_map(|f| &f.blocks)
            .flat_map(|block| &block.instrs)
            .any(|instr| {
                matches!(
                    instr,
                    MirInstr::ForeignCall { .. }
                        | MirInstr::PlatformCall { .. }
                        | MirInstr::HttpCall { .. }
                )
            })
    {
        return Err(unsupported("generated world cannot call external services"));
    }
    emit::admit_stateful_module(&module)?;
    let layout = state::generated_layout(&module, true)?;
    let units = ace_av::cache::split_units(&module).map_err(MnError::Infra)?;
    let mut objects = Vec::with_capacity(units.len() + frames.len() + 2);
    for unit in &units {
        let unit = emit::emit_program_unit_stateful(unit)?;
        objects.push(ObjectInput {
            name: unit.symbol,
            bytes: unit.bytes,
        });
    }
    objects.push(ObjectInput {
        name: "state-root".into(),
        bytes: state::emit_state_support(&module, &layout, false)?,
    });
    let mut exports = [
        state::STATE_SIZE_SYMBOL,
        state::STATE_OPEN_SYMBOL,
        state::STATE_RELEASE_SYMBOL,
    ]
    .map(str::to_owned)
    .to_vec();
    let callable = std::iter::once(("main", Frame::Call, init)).chain(
        frames
            .iter()
            .map(|(name, frame)| (name.as_str(), *frame, entry(name))),
    );
    let mut entries = Vec::new();
    for (ordinal, (name, frame, def)) in callable.enumerate() {
        let is_init = ordinal == 0;
        let (index, function) = module
            .funcs
            .iter()
            .enumerate()
            .find(|(_, f)| f.name == def)
            .ok_or_else(|| unsupported(format!("missing generated entry {name:?}")))?;
        if !is_init {
            verify_frame(&module, function.sig, name, frame)?;
        }
        let target = symbols::function_symbol(&module.owner, &def);
        let symbol = format!("acmod.world.{ordinal}");
        let bytes = if matches!(frame, Frame::Transaction { .. }) {
            state::emit_generated_entry_coff(
                &module,
                &target,
                &symbol,
                function.sig,
                false,
                true,
                &layout,
            )?
        } else if frame.result().is_some() {
            verify_read_only(&module, index, name)?;
            state::emit_scalar_read_coff(
                &module,
                &target,
                function.sig,
                &symbol,
                frame.args().expect("verified arity").len(),
            )?
        } else {
            state::emit_generated_entry_coff(
                &module,
                &target,
                &symbol,
                function.sig,
                is_init,
                false,
                &layout,
            )?
        };
        entries.push(json!({
            "ordinal": ordinal, "kind": if is_init { "init" } else { "handler" },
            "msg": name, "def_id": def, "symbol": symbol,
            "payload": [frame.contract_name()], "params": frame.carriers(), "result": ["i32"],
        }));
        exports.push(symbol.clone());
        objects.push(ObjectInput {
            name: symbol,
            bytes,
        });
    }
    let size = layout.total;
    let source_sha = sha256_hex(world.as_bytes());
    let manifest: Vec<_> = sources
        .iter()
        .map(|(key, source)| json!({"key": key, "source_sha256": sha256_hex(source.as_bytes())}))
        .collect();
    publish_root(
        out,
        "world",
        &objects,
        &exports,
        &[collections_lib.to_owned()],
        |file, sha| {
            json!({
                "abi": ACMOD_ABI, "world_abi": WORLD_ABI, "entry": WORLD_ENTRY,
                "managed_tables": table_identity(tables),
                "float_locals": float_locals,
                "source_sha256": source_sha, "modules": manifest,
                "module": {"file": file, "sha256": sha, "state_mode": "root"},
                "state": {
                    "abi": state::STATE_ABI, "size": size, "align": 8,
                    "size_entry": state::STATE_SIZE_SYMBOL, "open_entry": state::STATE_OPEN_SYMBOL,
                    "release_entry": state::STATE_RELEASE_SYMBOL,
                },
                "entries": entries, "cells": [],
            })
            .to_string()
        },
    )?;
    Ok(())
}

fn verify_frame(module: &MirModule, id: u32, name: &str, frame: Frame) -> Result<(), MnError> {
    let signature = module
        .sig_of(id)
        .ok_or_else(|| unsupported("missing function type"))?;
    let params = frame
        .args()
        .ok_or_else(|| unsupported("too many inputs for a generated scalar frame"))?;
    let result = frame.result().map_or(MirType::Unit, ScalarKind::mir);
    if module.types.get(signature.result as usize) != Some(&result)
        || !signature
            .params
            .iter()
            .map(|id| module.types[*id as usize].clone())
            .eq(params.iter().copied().map(ScalarKind::mir))
    {
        return Err(unsupported(format!(
            "incorrect generated signature for {name:?}"
        )));
    }
    Ok(())
}

fn verify_read_only(module: &MirModule, start: usize, name: &str) -> Result<(), MnError> {
    let mut pending = vec![start];
    let mut visited = BTreeSet::new();
    while let Some(index) = pending.pop() {
        if !visited.insert(index) {
            continue;
        }
        let function = &module.funcs[index];
        for instr in function.blocks.iter().flat_map(|block| &block.instrs) {
            match instr {
                MirInstr::Call {
                    callee: CalleeRef::Func(target),
                    ..
                } => {
                    pending.push(*target as usize);
                }
                MirInstr::GlobalSet { .. }
                | MirInstr::GlobalTake { .. }
                | MirInstr::ListPush { .. }
                | MirInstr::ListInsert { .. }
                | MirInstr::ListSet { .. }
                | MirInstr::ListRemove { .. }
                | MirInstr::ListFieldSet { .. }
                | MirInstr::PlaceSet { .. }
                | MirInstr::ObjectSet { .. }
                | MirInstr::Call {
                    callee: CalleeRef::Import(_),
                    ..
                }
                | MirInstr::CallClosure { .. }
                | MirInstr::ForeignCall { .. }
                | MirInstr::HostCall { .. }
                | MirInstr::PlatformCall { .. }
                | MirInstr::HttpCall { .. } => {
                    return Err(unsupported(format!(
                        "generated getter {name:?} has effects"
                    )));
                }
                _ => {}
            }
        }
    }
    Ok(())
}

#[derive(Clone, Copy)]
pub enum Argument {
    Int(i32),
    Float(f32),
}

#[cfg(windows)]
impl Argument {
    fn kind(self) -> ScalarKind {
        match self {
            Self::Int(_) => ScalarKind::Int,
            Self::Float(_) => ScalarKind::Float,
        }
    }

    fn bits(self) -> u32 {
        match self {
            Self::Int(value) => value as u32,
            Self::Float(value) => value.to_bits(),
        }
    }
}

/// Loaded behavior and its one caller-owned root. The original presentation
/// host owns this on its dispatch thread and reads from it after each event.
#[cfg(windows)]
pub struct World {
    loaded: crate::acmod_load::LoadedModule,
    calls: BTreeMap<String, (Frame, String)>,
    root: Vec<u64>,
    initialized: bool,
}

#[cfg(windows)]
impl World {
    pub fn open(
        dir: &Path,
        sources: &[(String, &str)],
        frames: &BTreeMap<String, Frame>,
    ) -> Result<Self, MnError> {
        Self::open_with_tables(dir, sources, frames, &BTreeMap::new())
    }

    pub fn open_with_tables(
        dir: &Path,
        sources: &[(String, &str)],
        frames: &BTreeMap<String, Frame>,
        tables: &BTreeMap<String, ScalarKind>,
    ) -> Result<Self, MnError> {
        Self::open_with_layout(dir, sources, frames, tables, &[])
    }

    pub fn open_with_layout(
        dir: &Path,
        sources: &[(String, &str)],
        frames: &BTreeMap<String, Frame>,
        tables: &BTreeMap<String, ScalarKind>,
        float_locals: &[&str],
    ) -> Result<Self, MnError> {
        use crate::acmod_load::{mismatch, parse_receipt, LoadedModule};

        let read = |file: &str| {
            let path = dir.join(file);
            std::fs::read_to_string(&path)
                .map_err(|e| MnError::Infra(format!("read {}: {e}", path.display())))
        };
        let text = read("world.acmod.json")?;
        let value: serde_json::Value =
            serde_json::from_str(&text).map_err(|e| mismatch(e.to_string()))?;
        let receipt = parse_receipt(&text)?;
        let state = receipt
            .state
            .as_ref()
            .ok_or_else(|| mismatch("generated world receipt must own a state root"))?;
        if value["world_abi"] != WORLD_ABI
            || !(tables.is_empty() && value["managed_tables"].is_null()
                || value["managed_tables"] == table_identity(tables))
            || !(float_locals.is_empty() && value["float_locals"].is_null()
                || value["float_locals"] == json!(float_locals))
            || state.align != 8
            || state.size_entry != state::STATE_SIZE_SYMBOL
            || state.open_entry != state::STATE_OPEN_SYMBOL
            || state.release_entry != state::STATE_RELEASE_SYMBOL
            || receipt.host.is_some()
            || receipt.entries.len() != frames.len() + 1
        {
            return Err(mismatch("generated world receipt frame"));
        }
        receipt.verify_package_sources(WORLD_ENTRY, sources)?;
        let expected = std::iter::once(("main", Frame::Call))
            .chain(frames.iter().map(|(name, frame)| (name.as_str(), *frame)));
        let mut calls = BTreeMap::new();
        for (ordinal, ((name, frame), entry)) in expected.zip(&receipt.entries).enumerate() {
            let kind = if ordinal == 0 {
                super::AcmodEntryKind::Init
            } else {
                super::AcmodEntryKind::Handler
            };
            if frame.args().is_none()
                || entry.kind != kind
                || entry.message.as_deref() != Some(name)
                || entry.symbol != format!("acmod.world.{ordinal}")
                || entry.params != frame.carriers()
                || entry.result != ["i32"]
                || value["entries"][ordinal]["payload"] != json!([frame.contract_name()])
            {
                return Err(mismatch(format!(
                    "generated world frame differs for {name}"
                )));
            }
            calls.insert(name.to_owned(), (frame, entry.symbol.clone()));
        }
        let path = dir
            .join("world.acmod.dll")
            .canonicalize()
            .map_err(|e| MnError::Infra(format!("resolve world.acmod.dll: {e}")))?;
        let loaded = LoadedModule::load(&path, &receipt)?;
        let size_symbol = loaded.symbol(state::STATE_SIZE_SYMBOL)?;
        // The receipt and PE verification bind this address to the size frame.
        let size: extern "C" fn() -> u32 = unsafe { std::mem::transmute(size_symbol.address()) };
        if size() != state.size {
            return Err(mismatch("generated world state size differs"));
        }
        let root = vec![0u64; (state.size as usize).div_ceil(8)];
        Ok(Self {
            loaded,
            calls,
            root,
            initialized: false,
        })
    }

    pub fn command(&mut self, name: &str, arg: Option<Argument>) -> Result<(), MnError> {
        if self.result_kind(name)?.is_some() {
            return Err(unsupported(format!(
                "generated callback {name:?} returns a value"
            )));
        }
        self.invoke(name, arg.as_slice()).map(|_| ())
    }

    pub fn read(&mut self, name: &str, args: &[i32]) -> Result<i32, MnError> {
        if self.result_kind(name)? != Some(ScalarKind::Int) {
            return Err(unsupported(format!(
                "generated getter {name:?} does not return Int"
            )));
        }
        let args: Vec<_> = args.iter().copied().map(Argument::Int).collect();
        let Some(Argument::Int(value)) = self.invoke(name, &args)? else {
            unreachable!()
        };
        Ok(value)
    }

    pub fn result_kind(&self, name: &str) -> Result<Option<ScalarKind>, MnError> {
        self.calls
            .get(name)
            .map(|(frame, _)| frame.result())
            .ok_or_else(|| unsupported(format!("unknown generated entry {name:?}")))
    }

    pub fn invoke(&mut self, name: &str, args: &[Argument]) -> Result<Option<Argument>, MnError> {
        let is_init = name == "main";
        if is_init == self.initialized {
            return Err(unsupported("generated world requires main exactly once"));
        }
        let (frame, symbol) = self
            .calls
            .get(name)
            .ok_or_else(|| unsupported(format!("unknown generated entry {name:?}")))?;
        let params = frame.args().expect("receipt checked frame arity");
        if !args.iter().map(|arg| arg.kind()).eq(params.iter().copied()) {
            return Err(unsupported(format!("incorrect arguments for {name:?}")));
        }
        let mut words = [0; 4];
        for (word, arg) in words.iter_mut().zip(args) {
            *word = arg.bits();
        }
        let words = &words[..args.len()];
        let symbol = self.loaded.symbol(symbol)?;
        // The declared scalar kinds differ only in bit interpretation. The
        // receipt and the checked signatures bind every argument to an i32 word.
        let address = unsafe { symbol.address() };
        let root = self.root.as_mut_ptr() as i64;
        let mut value = 0u32;
        let (status, expected) = if frame.result().is_some() {
            (unsafe { read_words(address, root, words, &mut value) }, 4)
        } else {
            (unsafe { call_words(address, root, words) }, 0)
        };
        if status != expected {
            return Err(unsupported(format!(
                "generated entry {name:?} returned {status}"
            )));
        }
        self.initialized = true;
        Ok(frame.result().map(|kind| match kind {
            ScalarKind::Int => Argument::Int(value as i32),
            ScalarKind::Float => Argument::Float(f32::from_bits(value)),
        }))
    }
}

#[cfg(windows)]
unsafe fn call_words(address: *const (), root: i64, args: &[u32]) -> i32 {
    match args {
        [] => unsafe { std::mem::transmute::<_, extern "C" fn(i64) -> i32>(address)(root) },
        [a] => unsafe {
            std::mem::transmute::<_, extern "C" fn(i64, u32) -> i32>(address)(root, *a)
        },
        [a, b] => unsafe {
            std::mem::transmute::<_, extern "C" fn(i64, u32, u32) -> i32>(address)(root, *a, *b)
        },
        [a, b, c] => unsafe {
            std::mem::transmute::<_, extern "C" fn(i64, u32, u32, u32) -> i32>(address)(
                root, *a, *b, *c,
            )
        },
        [a, b, c, d] => unsafe {
            std::mem::transmute::<_, extern "C" fn(i64, u32, u32, u32, u32) -> i32>(address)(
                root, *a, *b, *c, *d,
            )
        },
        _ => unreachable!(),
    }
}

#[cfg(windows)]
unsafe fn read_words(address: *const (), root: i64, args: &[u32], value: &mut u32) -> i32 {
    let out = (value as *mut u32) as i64;
    match args {
        [] => unsafe {
            std::mem::transmute::<_, extern "C" fn(i64, i64, i32) -> i32>(address)(root, out, 4)
        },
        [a] => unsafe {
            std::mem::transmute::<_, extern "C" fn(i64, u32, i64, i32) -> i32>(address)(
                root, *a, out, 4,
            )
        },
        [a, b] => unsafe {
            std::mem::transmute::<_, extern "C" fn(i64, u32, u32, i64, i32) -> i32>(address)(
                root, *a, *b, out, 4,
            )
        },
        [a, b, c] => unsafe {
            std::mem::transmute::<_, extern "C" fn(i64, u32, u32, u32, i64, i32) -> i32>(address)(
                root, *a, *b, *c, out, 4,
            )
        },
        _ => unreachable!(),
    }
}

#[cfg(windows)]
impl Drop for World {
    fn drop(&mut self) {
        if let Ok(symbol) = self.loaded.symbol(state::STATE_RELEASE_SYMBOL) {
            let release: extern "C" fn(i64) -> i32 =
                unsafe { std::mem::transmute(symbol.address()) };
            release(self.root.as_mut_ptr() as i64);
        }
    }
}
