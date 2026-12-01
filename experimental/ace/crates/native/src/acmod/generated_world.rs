//! Prebuild the generated mixed-regions behavior using its checked Auto
//! package and the ordinary AC state-root, link and receipt machinery.

use super::{front_door_error, publish_root, sha256_hex, ACMOD_ABI};
use crate::{acmod_state as state, emit, link_driver::ObjectInput, symbols, MnError};
use ace_av_core::mir::{CalleeRef, MirInstr, MirModule, MirType};
use ace_core::source::{
    adapter::{emit_resolved_packages_parts_profile, resolve_auto_package},
    cst::FrontBudget,
    packages::{
        bind_packages_auto, fn_symbol, PackageModuleInput, GENERATED_WORLD_CAPABILITY,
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

/// The original host uses integer arguments for instance and text indices.
/// Update takes a single f32's exact bits on the i32 native carrier.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Frame {
    Call,
    CallInt,
    CallFloat,
    Read(usize),
}

impl Frame {
    pub fn carriers(self) -> Vec<&'static str> {
        match self {
            Self::Call => vec!["i64"],
            Self::CallInt | Self::CallFloat => vec!["i64", "i32"],
            Self::Read(count) => std::iter::once("i64")
                .chain(std::iter::repeat_n("i32", count))
                .chain(["i64", "i32"])
                .collect(),
        }
    }

    pub fn contract_name(self) -> String {
        match self {
            Self::Call => "call".into(),
            Self::CallInt => "call.int".into(),
            Self::CallFloat => "call.float".into(),
            Self::Read(count) => format!("read.{count}"),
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
    let bound = bind_packages_auto(
        &[PackageModuleInput {
            package: "world".into(),
            version: "1.0.0".into(),
            id: "generated".into(),
            source: world.into(),
            provider: None,
        }],
        WORLD_ENTRY,
        &caps,
        FrontBudget::WORK_OWNED_64MIB,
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
        bytes: state::emit_state_support_coff_with_lists(&module, true)?,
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
        let bytes = match frame {
            Frame::Read(arity) => {
                verify_read_only(&module, index, name)?;
                state::emit_scalar_read_coff(&module, &target, function.sig, &symbol, arity)?
            }
            _ => state::emit_entry_wrapper_coff(
                &module,
                &target,
                &symbol,
                function.sig,
                is_init,
                &state::EntryHost {
                    lists: true,
                    ..Default::default()
                },
            )?,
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
    let size = state::layout_with_lists(&module, true)?.total;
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
    let (result, params) = match frame {
        Frame::Call => (MirType::Unit, vec![]),
        Frame::CallInt => (MirType::Unit, vec![MirType::I32]),
        Frame::CallFloat => (MirType::Unit, vec![MirType::F32]),
        Frame::Read(count @ 0..=3) => (MirType::I32, vec![MirType::I32; count]),
        Frame::Read(_) => return Err(unsupported("too many inputs for scalar getter")),
    };
    if module.types.get(signature.result as usize) != Some(&result)
        || !signature
            .params
            .iter()
            .map(|id| &module.types[*id as usize])
            .eq(params.iter())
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
            if matches!(frame, Frame::Read(4..))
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
        let is_init = name == "main";
        if is_init == self.initialized {
            return Err(unsupported("generated world requires main exactly once"));
        }
        let (frame, symbol) = self
            .calls
            .get(name)
            .ok_or_else(|| unsupported(format!("unknown generated callback {name:?}")))?;
        let symbol = self.loaded.symbol(symbol)?;
        // The checked frame matches the receipt and the borrowed loaded image.
        let address = unsafe { symbol.address() };
        let root = self.root.as_mut_ptr() as i64;
        let status = match (frame, arg) {
            (Frame::Call, None) => {
                let call: extern "C" fn(i64) -> i32 = unsafe { std::mem::transmute(address) };
                call(root)
            }
            (Frame::CallInt, Some(Argument::Int(value))) => {
                let call: extern "C" fn(i64, i32) -> i32 = unsafe { std::mem::transmute(address) };
                call(root, value)
            }
            (Frame::CallFloat, Some(Argument::Float(value))) => {
                let call: extern "C" fn(i64, u32) -> i32 = unsafe { std::mem::transmute(address) };
                call(root, value.to_bits())
            }
            _ => return Err(unsupported(format!("incorrect arguments for {name:?}"))),
        };
        if status != 0 {
            return Err(unsupported(format!(
                "generated callback {name:?} returned {status}"
            )));
        }
        self.initialized = true;
        Ok(())
    }

    pub fn read(&mut self, name: &str, args: &[i32]) -> Result<i32, MnError> {
        if !self.initialized {
            return Err(unsupported("generated world is not initialized"));
        }
        let (frame, symbol) = self
            .calls
            .get(name)
            .ok_or_else(|| unsupported(format!("unknown generated getter {name:?}")))?;
        if *frame != Frame::Read(args.len()) {
            return Err(unsupported(format!("incorrect indices for {name:?}")));
        }
        let symbol = self.loaded.symbol(symbol)?;
        let address = unsafe { symbol.address() };
        let root = self.root.as_mut_ptr() as i64;
        let mut result = 0i32;
        let out = (&raw mut result) as i64;
        let status = match args {
            [] => {
                let read: extern "C" fn(i64, i64, i32) -> i32 =
                    unsafe { std::mem::transmute(address) };
                read(root, out, 4)
            }
            [a] => {
                let read: extern "C" fn(i64, i32, i64, i32) -> i32 =
                    unsafe { std::mem::transmute(address) };
                read(root, *a, out, 4)
            }
            [a, b] => {
                let read: extern "C" fn(i64, i32, i32, i64, i32) -> i32 =
                    unsafe { std::mem::transmute(address) };
                read(root, *a, *b, out, 4)
            }
            [a, b, c] => {
                let read: extern "C" fn(i64, i32, i32, i32, i64, i32) -> i32 =
                    unsafe { std::mem::transmute(address) };
                read(root, *a, *b, *c, out, 4)
            }
            _ => return Err(unsupported("too many inputs for scalar getter")),
        };
        if status != 4 {
            return Err(unsupported(format!(
                "generated getter {name:?} returned {status}"
            )));
        }
        Ok(result)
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
