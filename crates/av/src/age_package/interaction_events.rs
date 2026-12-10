//! Resident event state and checked scene reads for the W2-1 AV profile.

use std::borrow::Cow;
use std::sync::Arc;

use ace_av_core::av::{CancelFlag, ExecLimits};
use ace_av_core::contract::{
    ExecOutcome, Value, AGE_ELEM_VIEW_CAPABILITY, TEXT_RUNTIME_CAPABILITY,
};
use ace_av_core::function_code::FunctionCode;
use ace_av_core::program_snapshot::ProgramSnapshot;
use ace_av_core::span_map::SpanSegments;
use ace_av_core::{execute_program_entry_args, EntryArg};
use ace_core::source::age_component::ComponentEventHandlerOut;
use ace_core::source::age_h0::LegacyWidgetAlias;
use ace_core::source::age_package::{
    compile_age_resident_scene_events, AgePackageDescription, EventBatchValue,
    EventSceneValue,
};
use ace_core::source::packages::PackageModuleInput;

use super::{project_lighting_env, EffectsCommand, ObservedLightingEnvScene, PhysicsBodyRef, PhysicsMessage};

pub struct InteractionEventSession {
    snapshot: ProgramSnapshot,
    handlers: std::collections::BTreeMap<String, ComponentEventHandlerOut>,
    reads: Vec<EventSceneValue>,
    batches: Vec<EventBatchValue>,
}

impl InteractionEventSession {
    pub fn open(
        inputs: &[PackageModuleInput],
        entry: &str,
        node: &str,
        capabilities: &[String],
    ) -> Result<Self, String> {
        let checked = compile_age_resident_scene_events(
            inputs,
            entry,
            LegacyWidgetAlias::Reject,
            capabilities,
            node,
        )
        .map_err(|diagnostics| format!("{diagnostics:?}"))?;
        let init = "d___age_ev_init";
        let mut mir = ace_lowering::lower_checked_age_package(&checked.checked, init, 0)
            .map_err(|error| format!("interaction-camera.event-lower: {error:?}"))?;
        let event_init = mir
            .funcs
            .iter()
            .position(|function| function.name == init)
            .ok_or("interaction-camera.event-lower: missing scene initializer")?;
        mir.init.push(event_init as u32);
        for cap in [AGE_ELEM_VIEW_CAPABILITY, TEXT_RUNTIME_CAPABILITY] {
            if !mir.capabilities.iter().any(|present| present == cap) {
                mir.capabilities.push(cap.to_owned());
            }
        }
        ace_av_core::mir_verify::verify_mir(&mir)
            .map_err(|error| format!("interaction-camera.event-verify: {error:?}"))?;
        let codes = crate::cache::split_units(&mir)?
            .into_iter()
            .map(|unit| {
                let owner = unit.owner.clone();
                let admitted = ace_av_core::admit_unit_mir(unit, &owner)
                    .map_err(|error| format!("interaction-camera.event-admit: {error:?}"))?;
                FunctionCode::admit_unit(admitted, 0).map(Arc::new)
            })
            .collect::<Result<Vec<_>, _>>()?;
        let init_names: Vec<_> = mir
            .init
            .iter()
            .map(|index| mir.funcs[*index as usize].name.clone())
            .collect();
        let maps = vec![SpanSegments::default(); codes.len()];
        let snapshot =
            ProgramSnapshot::link_with_checked_globals(codes, init, 0, maps, &mir, &init_names)?;
        Ok(Self {
            snapshot,
            handlers: checked
                .handlers
                .into_iter()
                .map(|handler| (handler.msg.clone(), handler))
                .collect(),
            reads: checked.scene_values,
            batches: checked.batch_values,
        })
    }

    pub fn transaction<T>(
        &self,
        limits: &ExecLimits,
        operation: impl FnOnce() -> Result<T, String>,
    ) -> Result<T, String> {
        self.snapshot
            .with_global_heap_transaction(limits, operation)
    }

    fn execute(
        &self,
        def: &str,
        args: &[EntryArg<'_>],
        limits: &ExecLimits,
    ) -> Result<Value, String> {
        let (result, _) =
            execute_program_entry_args(&self.snapshot, def, limits, &CancelFlag::new(false), args);
        match result {
            ExecOutcome::Success { value, .. } => Ok(value),
            other => Err(format!("interaction-camera.event-entry {def}: {other:?}")),
        }
    }

    pub fn send(&self, message: &str, limits: &ExecLimits) -> Result<(), String> {
        self.dispatch(message, &[], limits)
    }

    pub fn physics_event(
        &self,
        message: PhysicsMessage,
        first: &PhysicsBodyRef,
        second: &PhysicsBodyRef,
        limits: &ExecLimits,
    ) -> Result<(), String> {
        if !self.handlers.contains_key(message.name()) {
            return Ok(());
        }
        let index = |body: &PhysicsBodyRef| body.instance.map_or(Ok(-1), i32::try_from);
        let first_index = index(first).map_err(|_| "physics.event: instance index out of range")?;
        let second_index = index(second).map_err(|_| "physics.event: instance index out of range")?;
        let payload = [
            EntryArg::Text(Cow::Borrowed(first.name.as_bytes())),
            EntryArg::Value(Value::I32(first_index)),
            EntryArg::Text(Cow::Borrowed(second.name.as_bytes())),
            EntryArg::Value(Value::I32(second_index)),
        ];
        self.dispatch(message.name(), &payload, limits)
    }

    pub fn effects_event(&self, command: &EffectsCommand, limits: &ExecLimits) -> Result<(), String> {
        let (message, id, value) = match command {
            EffectsCommand::EmitBurst { id, count } => (
                "EmitBurst", id,
                Value::I32(i32::try_from(*count).map_err(|_| "particles.event: burst count out of range")?),
            ),
            EffectsCommand::SetEmitterPlaying { id, playing } => ("SetEmitterPlaying", id, Value::Bool(*playing)),
            EffectsCommand::SetModelPose { .. } => return Ok(()),
        };
        if !self.handlers.contains_key(message) {
            return Ok(());
        }
        let payload = [
            EntryArg::Text(Cow::Borrowed(id.as_bytes())),
            EntryArg::Value(value),
        ];
        self.dispatch(message, &payload, limits)
    }

    pub fn pick(
        &self,
        message: &str,
        hit: bool,
        node_id: &str,
        instance: i32,
        point: [f32; 3],
        normal: [f32; 3],
        distance: f32,
        limits: &ExecLimits,
    ) -> Result<(), String> {
        let mut args = vec![
            EntryArg::Value(Value::Bool(hit)),
            EntryArg::Text(Cow::Borrowed(node_id.as_bytes())),
            EntryArg::Value(Value::I32(instance)),
        ];
        args.extend(
            point
                .into_iter()
                .chain(normal)
                .chain([distance])
                .map(|value| EntryArg::Value(Value::F32(value))),
        );
        self.dispatch(message, &args, limits)
    }

    fn dispatch(
        &self,
        message: &str,
        args: &[EntryArg<'_>],
        limits: &ExecLimits,
    ) -> Result<(), String> {
        let handler = self.handlers.get(message).ok_or_else(|| {
            format!("source.age.component-event: missing resident handler {message:?}")
        })?;
        let args = if handler.payload.is_empty() {
            &[]
        } else {
            args
        };
        self.execute(&handler.def_id, args, limits).map(|_| ())
    }

    pub fn read(
        &self,
        row: &str,
        attr: &str,
        axis: Option<usize>,
        limits: &ExecLimits,
    ) -> Result<Value, String> {
        let entry = self
            .reads
            .iter()
            .find(|item| item.row == row && item.attr == attr && item.axis == axis)
            .ok_or_else(|| {
                format!("interaction-camera.event-read: missing {row}.{attr} {axis:?}")
            })?;
        self.execute(&entry.def_id, &[], limits)
    }

    pub fn project(
        &self,
        description: &AgePackageDescription,
        component: usize,
        time: Option<f32>,
        limits: &ExecLimits,
    ) -> Result<Option<ObservedLightingEnvScene>, String> {
        project_lighting_env(
            description,
            component,
            time,
            |row, attr, axis| self.read(row, attr, axis, limits),
            |row, attr, count, seconds, width| {
                let entry = self
                    .batches
                    .iter()
                    .find(|item| item.row == row && item.attr == attr && item.width == width)
                    .ok_or_else(|| {
                        format!("interaction-camera.event-batch: missing {row}.{attr}")
                    })?;
                let mut rows = Vec::with_capacity(count);
                for index in 0..count {
                    let payload = [
                        EntryArg::Value(Value::I32(index as i32)),
                        EntryArg::Value(Value::F32(seconds)),
                    ];
                    let Value::Record(value) = self.execute(&entry.def_id, &payload, limits)?
                    else {
                        return Err(format!(
                            "interaction-camera.event-batch: expected a record for {row}.{attr}"
                        ));
                    };
                    let fields = value.fields.iter().map(|field| match field {
                        Value::F32(value) if value.is_finite() => Ok(*value),
                        _ => Err(format!("interaction-camera.event-batch: expected a finite Float for {row}.{attr}")),
                    }).collect::<Result<Vec<_>, _>>()?;
                    if fields.len() != width {
                        return Err(format!(
                            "interaction-camera.event-batch: invalid width for {row}.{attr}"
                        ));
                    }
                    rows.push(fields);
                }
                Ok(rows)
            },
        )
    }
}
