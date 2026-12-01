use ace_av_core::mir::MirModule;
use ace_core::source::age_package::{AgePackageCompilation, AgePackageComponent, AgeSceneRow};
use ace_lowering::lower_checked_age_package;

use super::{execute_value_module, ExecLimits, Value};

pub(super) fn has(row: &AgeSceneRow, key: &str) -> bool {
    row.attrs.iter().any(|(attr, _)| attr == key)
}

pub(super) struct SceneValues<'a> {
    compiled: &'a AgePackageCompilation,
    component: &'a AgePackageComponent,
    instance: usize,
    limits: &'a ExecLimits,
    mir: Option<MirModule>,
    profile: &'static str,
}

impl<'a> SceneValues<'a> {
    pub(super) fn new(
        compiled: &'a AgePackageCompilation,
        component: &'a AgePackageComponent,
        instance: usize,
        limits: &'a ExecLimits,
        profile: &'static str,
    ) -> Self {
        Self {
            compiled,
            component,
            instance,
            limits,
            mir: None,
            profile,
        }
    }

    pub(super) fn error(&self, row: &AgeSceneRow, key: &str, detail: &str) -> String {
        let span = row
            .attrs
            .iter()
            .find(|(attr, _)| attr == key)
            .map_or(row.span, |(_, expr)| expr.span);
        format!(
            "source.age.{}-binding {} @{}..{}: {}.{key}: {detail}",
            self.profile, self.component.module, span.start, span.end, row.name
        )
    }

    pub(super) fn read(
        &mut self,
        row: &AgeSceneRow,
        key: &str,
        axis: Option<usize>,
    ) -> Result<Value, String> {
        let value_fn = self
            .component
            .scene_values
            .iter()
            .find(|value| {
                value.pbr_instance == Some(self.instance)
                    && value.row == row.name
                    && value.attr == key
                    && value.component == axis
            })
            .ok_or_else(|| self.error(row, key, "missing checked AV evaluator"))?;
        let symbol = self
            .compiled
            .symbol_of_in(&self.component.module, &value_fn.fn_name)
            .ok_or_else(|| self.error(row, key, "missing module-local AV symbol"))?;
        let definition = format!("d_{symbol}");
        if self.mir.is_none() {
            self.mir = Some(
                lower_checked_age_package(&self.compiled.checked, &definition, 0x981)
                    .map_err(|error| self.error(row, key, &format!("lower: {error:?}")))?,
            );
        }
        let result = self
            .mir
            .as_mut()
            .and_then(|mir| {
                mir.funcs
                    .iter()
                    .position(|function| function.name == definition)
                    .map(|entry| {
                        mir.entry = entry as u32;
                        execute_value_module(mir, &definition, self.limits)
                    })
            })
            .ok_or_else(|| self.error(row, key, "missing lowered AV evaluator"))?;
        result.map_err(|error| self.error(row, key, &error))
    }

    pub(super) fn float(
        &mut self,
        row: &AgeSceneRow,
        key: &str,
        axis: Option<usize>,
    ) -> Result<f32, String> {
        match self.read(row, key, axis)? {
            Value::F32(value) if value.is_finite() => Ok(value),
            Value::F32(_) => Err(self.error(row, key, "non-finite AV Float")),
            _ => Err(self.error(row, key, "expected AV Float")),
        }
    }

    pub(super) fn vector(&mut self, row: &AgeSceneRow, key: &str) -> Result<[f32; 3], String> {
        Ok([
            self.float(row, key, Some(0))?,
            self.float(row, key, Some(1))?,
            self.float(row, key, Some(2))?,
        ])
    }
}
