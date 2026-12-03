use crate::Error;
use ace_av_core::abc::{decode_abc, encode_abc};
use ace_av_core::abc_verify::verify_abc;
use ace_av_core::av::{
    execute_program_steps, resume_program, resume_program_at_call_boundary,
    resume_program_with_resolution, CancelFlag, ExecLimits, PausedRun, SteppedOutcome,
};
use ace_av_core::contract::{ExecOutcome, Value, MIR_CLOSURES_SCHEMA};
use ace_av_core::function_code::FunctionCode;
use ace_av_core::mir::{CalleeRef, Effect, MirImport, MirInstr, MirModule, OwnerScope};
use ace_av_core::program_snapshot::ProgramSnapshot;
use std::collections::BTreeMap;
use std::sync::atomic::Ordering;
use std::sync::{Arc, Weak};

pub const RESIDENT_SLICE_STEPS: u64 = 4_096;
pub const MAX_RESIDENT_OLD_GENERATIONS: usize = 32;

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ResidentState {
    Running,
    Finished,
    Faulted,
    Stopped,
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize)]
pub struct ResidentMetrics {
    pub plugin_id: String,
    pub generation: u64,
    pub slice_count: u64,
    pub total_fuel: u64,
    pub state: ResidentState,
    pub last_fault: Option<String>,
}

#[derive(Clone, Debug)]
pub struct SafepointSwapReport {
    pub reached_boundary: bool,
    pub generation: u64,
    pub retired_weak: Weak<ProgramSnapshot>,
}

pub fn compile_resident_units(source: &str, entry: &str) -> Result<Vec<Vec<u8>>, Error> {
    if source.len() > 32768 {
        return Err(Error::Budget("source bytes"));
    }
    let capabilities = [ace_core::source::AUTO_SOURCE_ADMISSION_CAP.to_string()];
    use ace_core::source::{cst::FrontBudget, packages::PackageModuleInput};
    let inputs = [PackageModuleInput {
        package: "ape-resident".into(),
        version: "1".into(),
        id: "plugin".into(),
        source: source.into(),
        provider: None,
    }];
    let product = ace_source_query::modules::packages::compile_package_product_auto(
        &inputs,
        "ape-resident::plugin",
        &capabilities,
        FrontBudget::WORK_OWNED_64MIB,
    )
    .map_err(|errors| Error::Code(format!("{errors:?}")))?;
    let mir = ace_lowering::lower_checked_auto_language(&product.compiled.checked, entry, 0)
        .map_err(|err| Error::Code(format!("{err:?}")))?;
    split_mir_to_unit_wires(&mir)
}

pub fn split_mir_to_unit_wires(mir: &MirModule) -> Result<Vec<Vec<u8>>, Error> {
    let mut out = Vec::with_capacity(mir.funcs.len());
    for orig_func in &mir.funcs {
        let mut unit_func = orig_func.clone();
        let mut imports = mir.imports.clone();
        let mut fn_to_import: BTreeMap<String, u32> = BTreeMap::new();
        for block in &mut unit_func.blocks {
            for instr in &mut block.instrs {
                if let MirInstr::Call {
                    callee: CalleeRef::Func(target_idx),
                    ..
                } = instr
                {
                    let target = mir.funcs.get(*target_idx as usize).ok_or_else(|| {
                        Error::Code(format!("missing callee index {target_idx}"))
                    })?;
                    let sym = format!("fn:{}", target.name);
                    let imp_idx = if let Some(&existing) = fn_to_import.get(&sym) {
                        existing
                    } else {
                        let idx = imports.len() as u32;
                        imports.push(MirImport {
                            symbol: sym.clone(),
                            effect: Effect::Observable,
                            sig: target.sig,
                            env: None,
                        });
                        fn_to_import.insert(sym, idx);
                        idx
                    };
                    *target_idx = imp_idx;
                    if let MirInstr::Call { callee, .. } = instr {
                        *callee = CalleeRef::Import(imp_idx);
                    }
                }
            }
        }
        let unit_mod = MirModule {
            profile: mir.profile.clone(),
            owner: mir.owner.clone(),
            is_unit: true,
            entry_kind: mir.entry_kind,
            types: mir.types.clone(),
            consts: mir.consts.clone(),
            imports,
            host_imports: mir.host_imports.clone(),
            funcs: vec![unit_func],
            entry: 0,
            capabilities: mir.capabilities.clone(),
            globals: mir.globals.clone(),
            init: Vec::new(),
        };
        let wire = encode_abc(&unit_mod)
            .map_err(|err| Error::Code(err.code()))?
            .to_flat();
        out.push(wire);
    }
    Ok(out)
}

pub fn link_resident_snapshot(
    unit_wires: &[Vec<u8>],
    entry: &str,
    revision: u64,
) -> Result<Arc<ProgramSnapshot>, Error> {
    let mut codes = Vec::with_capacity(unit_wires.len());
    for wire in unit_wires {
        let decoded = decode_abc(wire).map_err(|err| Error::Code(err.code()))?;
        let owner = OwnerScope {
            schema: MIR_CLOSURES_SCHEMA.into(),
            module: decoded.module.owner.module.clone(),
        };
        let loaded = verify_abc(decoded, &owner)
            .map_err(|err| Error::Code(format!("unit verify failed: {err:?}")))?;
        let code = FunctionCode::admit_unit(loaded, revision).map_err(Error::Code)?;
        codes.push(Arc::new(code));
    }
    let snap = ProgramSnapshot::link(codes, entry, revision).map_err(Error::Code)?;
    Ok(Arc::new(snap))
}

pub struct ResidentPluginSession {
    plugin_id: String,
    current: Arc<ProgramSnapshot>,
    old_generations: Vec<Arc<ProgramSnapshot>>,
    old_weak: Vec<Weak<ProgramSnapshot>>,
    paused: Option<PausedRun>,
    cancel: Arc<CancelFlag>,
    limits: ExecLimits,
    slice_steps: u64,
    state: ResidentState,
    slice_count: u64,
    total_fuel: u64,
    last_fault: Option<String>,
    outcome: Option<ExecOutcome>,
}

impl ResidentPluginSession {
    pub fn start(
        plugin_id: impl Into<String>,
        snapshot: Arc<ProgramSnapshot>,
        limits: ExecLimits,
        slice_steps: u64,
    ) -> Self {
        Self {
            plugin_id: plugin_id.into(),
            current: snapshot,
            old_generations: Vec::new(),
            old_weak: Vec::new(),
            paused: None,
            cancel: Arc::new(CancelFlag::default()),
            limits,
            slice_steps: slice_steps.max(1),
            state: ResidentState::Running,
            slice_count: 0,
            total_fuel: 0,
            last_fault: None,
            outcome: None,
        }
    }

    pub fn start_bounded(
        plugin_id: impl Into<String>,
        snapshot: Arc<ProgramSnapshot>,
        max_steps: u64,
        slice_steps: u64,
    ) -> Self {
        Self::start(
            plugin_id,
            snapshot,
            ExecLimits {
                max_steps,
                ..ExecLimits::default()
            },
            slice_steps,
        )
    }

    pub fn step_slice(&mut self) -> ResidentMetrics {
        if self.state != ResidentState::Running {
            return self.metrics();
        }
        if self.cancel.load(Ordering::Acquire) {
            self.paused = None;
            self.state = ResidentState::Stopped;
            self.last_fault = Some("ape.cancelled".into());
            return self.metrics();
        }
        let stepped = match self.paused.take() {
            None => execute_program_steps(
                &self.current,
                &self.limits,
                &self.cancel,
                self.slice_steps,
            ),
            Some(paused) => resume_program(paused, &self.cancel, Some(self.slice_steps)),
        };
        self.slice_count += 1;
        self.apply_stepped_outcome(stepped);
        self.metrics()
    }

    fn apply_stepped_outcome(&mut self, stepped: SteppedOutcome) {
        match stepped {
            SteppedOutcome::Paused(p) => {
                self.total_fuel = p.step_count();
                self.paused = Some(p);
            }
            SteppedOutcome::Finished(out, _) => {
                match &out {
                    ExecOutcome::Success { steps, .. } => {
                        self.total_fuel = *steps;
                        self.state = ResidentState::Finished;
                    }
                    ExecOutcome::Cancelled => {
                        self.state = ResidentState::Stopped;
                        self.last_fault = Some("ape.cancelled".into());
                    }
                    ExecOutcome::Resource { kind, .. } => {
                        self.state = ResidentState::Faulted;
                        self.last_fault = Some(format!("ape.budget: {kind:?}"));
                    }
                    other => {
                        self.state = ResidentState::Faulted;
                        self.last_fault = Some(format!("ape.code: {other:?}"));
                    }
                }
                self.outcome = Some(out);
            }
        }
    }

    pub fn hotswap_at_safepoint(
        &mut self,
        new_snapshot: Arc<ProgramSnapshot>,
    ) -> Result<SafepointSwapReport, Error> {
        let generation = new_snapshot.revision();
        let old_snap = Arc::clone(&self.current);
        let retired_weak = Arc::downgrade(&old_snap);

        if self.state != ResidentState::Running || self.paused.is_none() {
            self.retire_snapshot(old_snap, retired_weak.clone());
            self.current = new_snapshot;
            return Ok(SafepointSwapReport {
                reached_boundary: false,
                generation,
                retired_weak,
            });
        }

        let mut paused = self.paused.take().unwrap();
        let mut reached_boundary = paused.at_call_boundary();
        if !reached_boundary {
            for _ in 0..64 {
                match resume_program_at_call_boundary(paused, &self.cancel, Some(self.slice_steps))
                {
                    SteppedOutcome::Paused(p) => {
                        self.total_fuel = p.step_count();
                        reached_boundary = p.at_call_boundary();
                        paused = p;
                        if reached_boundary {
                            break;
                        }
                    }
                    finished => {
                        self.apply_stepped_outcome(finished);
                        self.retire_snapshot(old_snap, retired_weak.clone());
                        self.current = new_snapshot;
                        return Ok(SafepointSwapReport {
                            reached_boundary: false,
                            generation,
                            retired_weak,
                        });
                    }
                }
            }
        }

        self.retire_snapshot(old_snap, retired_weak.clone());
        self.current = new_snapshot;
        let stepped = resume_program_with_resolution(
            paused,
            &self.cancel,
            Some(self.slice_steps),
            &self.current,
        );
        self.slice_count += 1;
        self.apply_stepped_outcome(stepped);
        Ok(SafepointSwapReport {
            reached_boundary,
            generation,
            retired_weak,
        })
    }

    fn retire_snapshot(&mut self, old: Arc<ProgramSnapshot>, weak: Weak<ProgramSnapshot>) {
        self.old_weak.push(weak);
        self.old_generations.push(old);
        while self.old_generations.len() > MAX_RESIDENT_OLD_GENERATIONS {
            self.old_generations.remove(0);
        }
    }

    pub fn release_retired_generations(&mut self) {
        self.old_generations.clear();
    }

    pub fn cancel(&self) {
        self.cancel.store(true, Ordering::Release);
    }

    pub fn stop(&mut self) {
        self.cancel();
        self.paused = None;
        self.old_generations.clear();
        if self.state == ResidentState::Running {
            self.state = ResidentState::Stopped;
        }
    }

    pub fn outcome(&self) -> Option<&ExecOutcome> {
        self.outcome.as_ref()
    }

    pub fn outcome_i32(&self) -> Option<i32> {
        match self.outcome.as_ref() {
            Some(ExecOutcome::Success {
                value: Value::I32(v),
                ..
            }) => Some(*v),
            _ => None,
        }
    }

    pub fn current_generation(&self) -> u64 {
        self.current.revision()
    }

    pub fn live_old_weak_count(&self) -> usize {
        self.old_weak.iter().filter(|w| w.strong_count() > 0).count()
    }

    pub fn metrics(&self) -> ResidentMetrics {
        ResidentMetrics {
            plugin_id: self.plugin_id.clone(),
            generation: self.current.revision(),
            slice_count: self.slice_count,
            total_fuel: self.total_fuel,
            state: self.state,
            last_fault: self.last_fault.clone(),
        }
    }
}
