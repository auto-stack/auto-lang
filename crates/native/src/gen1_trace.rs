//! Optional observation of a single synchronous Spark Gen1 native build.
//! The outer experiment owns the sidecar and validates its identity. It is
//! never read back by the compiler, published, or used to authorize a hit.

use crate::link_driver::ObjectInput;
use ace_av_core::mir::MirModule;
use cranelift_codegen::{isa::TargetIsa, timing};
use serde::Serialize;
use sha2::{Digest, Sha256};
use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;
use std::fs::File;
use std::time::{Duration, Instant};

#[derive(Default, Serialize)]
struct Stage {
    calls: u64,
    total_ns: u64,
    self_ns: u64,
    parents_ns: BTreeMap<&'static str, u64>,
}

#[derive(Default, Serialize)]
struct Run {
    stages: BTreeMap<&'static str, Stage>,
    counts: BTreeMap<&'static str, u64>,
    isa: Option<serde_json::Value>,
    radix_digit_mir: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    mir_error: Option<String>,
    functions: Vec<Function>,
    #[serde(skip_serializing_if = "Option::is_none")]
    link_graph: Option<LinkGraph>,
    #[serde(skip_serializing_if = "Option::is_none")]
    link_graph_error: Option<String>,
    #[serde(skip)]
    stack: Vec<(&'static str, u64)>,
}

#[derive(Default, Serialize)]
struct Function {
    index: usize,
    name: String,
    symbol: String,
    object_bytes: usize,
    object_blake3: String,
    code_bytes: usize,
    mir_blake3: String,
    mir_estimate_bytes: usize,
    clif_ns: u64,
    define_function_ns: u64,
    compile_ns: u64,
}

impl Run {
    // Cross-check the complete ordered join in the external reader. ISA and
    // object bytes legitimately differ between trials of the same MIR.
    fn ordered_mir_sha256(&self) -> String {
        let mut h = Sha256::new();
        h.update(b"gen1-ordered-mir/1");
        for f in &self.functions {
            h.update((f.symbol.len() as u64).to_le_bytes());
            h.update(f.symbol.as_bytes());
            h.update(f.mir_blake3.as_bytes());
        }
        format!("{:x}", h.finalize())
    }

    fn add(&mut self, key: &'static str, n: usize) {
        *self.counts.entry(key).or_default() += n as u64;
    }

    fn peak(&mut self, key: &'static str, n: usize) {
        let high = self.counts.entry(key).or_default();
        *high = (*high).max(n as u64);
    }

    fn record(&mut self, name: &'static str, elapsed: Duration, child_ns: u64) {
        let ns = elapsed.as_nanos() as u64;
        let stage = self.stages.entry(name).or_default();
        stage.calls += 1;
        stage.total_ns += ns;
        stage.self_ns += ns - child_ns;
        if let Some((parent, children)) = self.stack.last_mut() {
            *children += ns;
            *stage.parents_ns.entry(*parent).or_default() += ns;
        }
        if let Some(f) = self.functions.last_mut() {
            match name {
                "clif" => f.clif_ns += ns,
                "define_function" => f.define_function_ns += ns,
                "compile" => f.compile_ns += ns,
                _ => {}
            }
        }
    }
}

thread_local! {
    // Untraced calls do not allocate a report, take timestamps, or install
    // a profiler. The existing Cranelift profiler remains untouched.
    static ENABLED: Cell<bool> = const { Cell::new(false) };
    static RUN: RefCell<Option<Run>> = const { RefCell::new(None) };
}

#[inline]
fn record(f: impl FnOnce(&mut Run)) {
    if ENABLED.get() {
        RUN.with_borrow_mut(|r| f(r.as_mut().expect("active Gen1 observation")));
    }
}

pub(crate) struct Span(Instant);

impl Drop for Span {
    fn drop(&mut self) {
        let elapsed = self.0.elapsed();
        record(|r| {
            let (name, children) = r.stack.pop().expect("balanced native span");
            r.record(name, elapsed, children);
        });
    }
}

#[inline]
pub(crate) fn stage(name: &'static str) -> Option<Span> {
    ENABLED.get().then(|| {
        record(|r| r.stack.push((name, 0)));
        Span(Instant::now())
    })
}

fn scan(name: &'static str, elapsed: Duration, visited: usize, expressions: usize) {
    record(|r| {
        r.record(name, elapsed, 0);
        match name {
            "env_scan" => {
                r.add("env_bodies_visited", visited);
                r.add("env_exprs_visited", expressions);
            }
            "def_lookup" => r.add("lookup_defs_visited", visited),
            "def_scan" => r.add("kind_defs_visited", visited),
            _ => unreachable!(),
        }
    });
}

struct Active;

impl Drop for Active {
    fn drop(&mut self) {
        ENABLED.set(false);
        RUN.take();
    }
}

fn observe<T>(build: impl FnOnce() -> T) -> (T, Run) {
    assert!(!ENABLED.get());
    RUN.set(Some(Run::default()));
    ENABLED.set(true);
    let _reset = Active;
    let result = {
        let _span = stage("native");
        ace_lowering::hir_adapter::observe_closure_scans(scan, build)
    };
    (result, RUN.take().unwrap())
}

/// Open a separate output exclusively. The caller of the experiment checks
/// for a fresh, complete report, including when the compiler itself failed.
pub(crate) fn build<T>(
    arm: bool,
    build: impl FnOnce() -> Result<T, crate::MnError>,
) -> Result<T, crate::MnError> {
    if !arm {
        return build();
    }
    let Some(path) = std::env::var_os("ACE_GEN1_NATIVE_TRACE").map(std::path::PathBuf::from) else {
        return build();
    };
    if !path.is_absolute() {
        return Err(crate::MnError::Infra(
            "native trace requires an absolute path".into(),
        ));
    }
    let file = File::create_new(&path).map_err(|e| {
        crate::MnError::Infra(format!("create native trace {}: {e}", path.display()))
    })?;
    let (result, run) = observe(build);
    #[derive(Serialize)]
    struct Report {
        schema: &'static str,
        pid: u32,
        run_id: Option<String>,
        success: bool,
        ordered_mir_sha256: String,
        #[serde(flatten)]
        run: Run,
    }
    let report = Report {
        schema: "gen1-native-trace/1",
        pid: std::process::id(),
        run_id: std::env::var("ACE_GEN1_RUN_ID").ok(),
        success: result.is_ok(),
        ordered_mir_sha256: run.ordered_mir_sha256(),
        run,
    };
    // A sidecar write error cannot change a committed ELF or mask a
    // compiler diagnostic. Missing/truncated JSON invalidates the measurement.
    let mut writer = std::io::BufWriter::new(file);
    let _ = serde_json::to_writer(&mut writer, &report);
    result
}

// Install our profiler only around the actual ObjectModule::define_function.
// Support, shim, and wrapper definitions have separate enclosing counters.
struct PassProfiler;
impl timing::Profiler for PassProfiler {
    fn start_pass(&self, pass: timing::Pass) -> Box<dyn std::any::Any> {
        use timing::Pass;
        let name = match pass {
            Pass::compile => "compile",
            Pass::vcode_lower => "vcode_lower",
            Pass::regalloc => "regalloc",
            Pass::vcode_emit => "vcode_emit",
            Pass::vcode_emit_finish => "vcode_emit_finish",
            Pass::verifier => "verifier",
            _ => pass.description(),
        };
        Box::new(stage(name))
    }
}

struct Restore(Option<Box<dyn timing::Profiler>>);
impl Drop for Restore {
    fn drop(&mut self) {
        timing::set_thread_profiler(self.0.take().unwrap());
    }
}

#[inline]
pub(crate) fn define<T>(define: impl FnOnce() -> T) -> T {
    if !ENABLED.get() {
        return define();
    }
    let _restore = Restore(Some(timing::set_thread_profiler(Box::new(PassProfiler))));
    let _span = stage("define_function");
    define()
}

pub(crate) fn isa(isa: &dyn TargetIsa) {
    record(|r| {
        let current = serde_json::json!({
            "triple": isa.triple().to_string(),
            "opt_level": isa.flags().opt_level().to_string(),
            "regalloc_algorithm": isa.flags().regalloc_algorithm().to_string(),
            "is_pic": isa.flags().is_pic(),
            "flags": isa.flags().to_string(),
            "features": isa.isa_flags().iter().map(ToString::to_string).collect::<Vec<_>>(),
        });
        r.add("isa_reads", 1);
        let changed = r.isa.get_or_insert_with(|| current.clone()) != &current;
        r.add("isa_mismatches", usize::from(changed));
    });
}

#[inline]
pub(crate) fn count(key: &'static str, n: usize) {
    record(|r| r.add(key, n));
}

pub(crate) fn module(m: &MirModule) {
    record(|r| {
        r.add("module_functions", m.funcs.len());
        r.add("module_estimate_bytes", m.heap_estimate());
        r.add("module_host_imports", m.host_imports.len());
    });
}

/// prune_units retains both the input slice and selected clones until
/// return. MirModule::heap_estimate is structural, not allocator RSS.
pub(crate) fn pruned(input: &[MirModule], kept: &[MirModule]) {
    record(|r| {
        let source: usize = input.iter().map(MirModule::heap_estimate).sum();
        let copies: usize = kept.iter().map(MirModule::heap_estimate).sum();
        r.add("prune_inputs", input.len());
        r.add("prune_kept", kept.len());
        r.add("prune_clone_estimate_bytes", copies);
        r.peak("inflight_units", input.len() + kept.len());
        r.peak("inflight_unit_estimate_bytes", source + copies);
    });
}

// The closures path verifies this exact single-function unit during admission
// and again at emission. ABC includes the snapshot and source map, but leaves
// owner scopes, slot names and program globals/init outside its wire format.
// Bind those fields in order, independently of the ISA or the output object.
fn unit_mir_blake3(unit: &MirModule) -> Result<String, String> {
    let [f] = unit.funcs.as_slice() else {
        return Err("expected one MIR function".into());
    };
    let wire = ace_av_core::abc::encode_abc(unit).map_err(|e| format!("{e:?}"))?;
    let envelope = serde_json::to_vec(&(
        &unit.profile,
        unit.entry_kind.map(|k| k.as_str()),
        &unit.owner.schema,
        &unit.owner.module,
        &f.owner.schema,
        &f.owner.module,
        f.slots.iter().map(|s| &s.name).collect::<Vec<_>>(),
        unit.globals
            .iter()
            .map(|g| (&g.name, g.ty, g.mutable))
            .collect::<Vec<_>>(),
        &unit.init,
    ))
    .map_err(|e| e.to_string())?;
    let mut h = blake3::Hasher::new();
    h.update(b"gen1-unit-mir/1");
    h.update(&(envelope.len() as u64).to_le_bytes());
    h.update(&envelope);
    for page in &wire.pages {
        h.update(page);
    }
    Ok(h.finalize().to_hex().to_string())
}

pub(crate) fn begin_function(index: usize, unit: &MirModule) {
    record(|r| {
        let f = &unit.funcs[0];
        let start = Instant::now();
        let mir_blake3 = unit_mir_blake3(unit).unwrap_or_else(|error| {
            // Reject the observation without changing the compiler outcome.
            r.mir_error
                .get_or_insert_with(|| format!("unit {index} ({}): {error}", f.name));
            String::new()
        });
        r.record("mir_digest", start.elapsed(), 0);
        if f.name == "radix_digit" || f.name.ends_with("_radix_digit") {
            // A source snapshot or span change alone must not count as a
            // body edit. Hash a private, position-free copy of the unit.
            let mut copy = unit.clone();
            copy.funcs[0].source_snapshot = 0;
            copy.funcs[0].spans.clear();
            match ace_av_core::abc::encode_abc(&copy) {
                Ok(wire) => {
                    r.radix_digit_mir = Some(blake3::hash(&wire.to_flat()).to_hex().to_string())
                }
                Err(error) => {
                    r.mir_error
                        .get_or_insert_with(|| format!("unit {index} (radix_digit): {error:?}"));
                }
            }
            r.add("radix_digit_units", 1);
        }
        r.functions.push(Function {
            index,
            name: f.name.clone(),
            mir_blake3,
            mir_estimate_bytes: unit.heap_estimate(),
            ..Function::default()
        });
    });
}

pub(crate) fn end_function(obj: &crate::emit::UnitObject) {
    record(|r| {
        r.add("units", 1);
        r.add("function_object_bytes", obj.bytes.len());
        let f = r.functions.last_mut().unwrap();
        f.symbol = obj.symbol.clone();
        f.object_bytes = obj.bytes.len();
        f.object_blake3 = blake3::hash(&obj.bytes).to_hex().to_string();
    });
}

pub(crate) fn code(ctx: &cranelift_codegen::Context) {
    record(|r| {
        if let Some(code) = ctx.compiled_code() {
            let bytes = code.code_buffer().len();
            r.add("machine_code_bytes", bytes);
            r.functions.last_mut().unwrap().code_bytes = bytes;
        }
    });
}

// Each Gen1 object defines one ac8 function. Inspect the actual relocations
// passed to LLD, not the declarations (which may include unused imports).
#[derive(Serialize)]
struct LinkGraph {
    roots: Vec<String>,
    edges: Vec<Vec<String>>,
}

fn unit_refs(bytes: &[u8], unit: Option<&Function>) -> Result<Vec<String>, String> {
    use cranelift_object::object::{File, Object, ObjectSection, ObjectSymbol, RelocationTarget};
    let file = File::parse(bytes).map_err(|e| e.to_string())?;
    let mut expected = unit.map(|f| (f.symbol.as_str(), f.code_bytes as u64));
    for symbol in file.symbols().filter(|s| s.is_definition()) {
        let name = symbol.name().map_err(|e| e.to_string())?;
        if name.starts_with("ac8.") && expected.take() != Some((name, symbol.size())) {
            return Err(format!("unexpected unit definition: {name}"));
        }
    }
    if let Some((name, _)) = expected {
        return Err(format!("missing unit definition: {name}"));
    }
    let mut refs = Vec::new();
    for section in file.sections() {
        for (_, relocation) in section.relocations() {
            if let RelocationTarget::Symbol(idx) = relocation.target() {
                let symbol = file.symbol_by_index(idx).map_err(|e| e.to_string())?;
                let name = symbol.name().map_err(|e| e.to_string())?;
                if name.starts_with("ac8.") {
                    refs.push(name.to_owned());
                }
            }
        }
    }
    refs.sort_unstable();
    refs.dedup();
    Ok(refs)
}

fn link_graph(
    objects: &[ObjectInput],
    wrapper: &[u8],
    functions: &[Function],
) -> Result<LinkGraph, String> {
    let mut roots = unit_refs(wrapper, None)?;
    let mut edges = Vec::new();
    for (i, obj) in objects.iter().enumerate() {
        if let Some(f) = functions.get(i) {
            if blake3::hash(&obj.bytes).to_hex().as_str() != f.object_blake3 {
                return Err(format!("object mismatch at {i}"));
            }
            edges.push(unit_refs(&obj.bytes, Some(f))?);
        } else {
            roots.extend(unit_refs(&obj.bytes, None)?);
        }
    }
    Ok(LinkGraph { roots, edges })
}

pub(crate) fn objects(objects: &[ObjectInput], wrapper: &[u8], units: &[MirModule]) {
    record(|r| {
        match link_graph(objects, wrapper, &r.functions) {
            Ok(graph) => r.link_graph = Some(graph),
            Err(error) => r.link_graph_error = Some(error),
        }
        let bytes: usize = objects.iter().map(|o| o.bytes.len()).sum();
        let mir: usize = units.iter().map(MirModule::heap_estimate).sum();
        r.add("objects", objects.len());
        r.add("object_bytes", bytes);
        r.add("wrapper_bytes", wrapper.len());
        r.peak("inflight_units", units.len());
        r.peak("inflight_unit_estimate_bytes", mir);
        r.peak("inflight_object_bytes", bytes + wrapper.len());
        r.peak("inflight_objects", objects.len() + 1);
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(all(target_os = "linux", target_arch = "aarch64"))]
    #[test]
    fn real_passes_and_snapshot_independent_mir() {
        fn measure(value: i32, snapshot: u64) -> Run {
            let src = format!(
                "fn radix_digit() int {{ return {value} }}\nfn main() int {{ return radix_digit() }}"
            );
            let compiled = ace_core::source::compile_aggregates_source(&src, "mn.at", &[]).unwrap();
            let (_, report) = observe(|| {
                let units =
                    crate::driver::closures::units_from_checked(&compiled.checked, snapshot)
                        .unwrap();
                for (i, unit) in units.iter().enumerate() {
                    begin_function(i, unit);
                    let obj = crate::closures_lower::emit_unit_elf_for(
                        crate::mn_target::TargetDesc::LINUX_AARCH64,
                        unit,
                        false,
                        true,
                    )
                    .unwrap();
                    end_function(&obj);
                }
            });
            report
        }
        let original = measure(43, 7);
        let n = original.counts["units"];
        assert_eq!(n, 2);
        assert_eq!(original.mir_error, None);
        assert!(original.functions.iter().all(|f| f.mir_blake3.len() == 64));
        assert_eq!(original.counts["radix_digit_units"], 1);
        assert_eq!(original.counts["isa_mismatches"], 0);
        for name in [
            "def_scan",
            "unit_lower",
            "mir_digest",
            "define_function",
            "compile",
            "vcode_lower",
            "regalloc",
            "vcode_emit",
        ] {
            assert_eq!(original.stages[name].calls, n, "{name}");
        }
        let snapshot = measure(43, 8);
        let edit = measure(42, 7);
        let digest = original.ordered_mir_sha256();
        assert_eq!(digest, measure(43, 7).ordered_mir_sha256());
        assert_ne!(digest, snapshot.ordered_mir_sha256());
        assert_ne!(digest, edit.ordered_mir_sha256());
        assert!(original.radix_digit_mir.is_some());
        assert_eq!(original.radix_digit_mir, snapshot.radix_digit_mir);
        assert_ne!(original.radix_digit_mir, edit.radix_digit_mir);
    }

    #[test]
    fn nested_spans_count_children_once_and_restore_profiler() {
        use std::rc::Rc;
        struct Original(Rc<Cell<usize>>);
        impl timing::Profiler for Original {
            fn start_pass(&self, _: timing::Pass) -> Box<dyn std::any::Any> {
                self.0.set(self.0.get() + 1);
                Box::new(())
            }
        }
        let seen = Rc::new(Cell::new(0));
        let _old = Restore(Some(timing::set_thread_profiler(Box::new(Original(
            seen.clone(),
        )))));
        assert!(stage("off").is_none());
        let (result, report) = observe(|| {
            let _parent = stage("emit");
            define(|| {
                let _compile = timing::compile();
                let _alloc = timing::regalloc();
                Err::<(), _>("refused")
            })
        });
        assert_eq!(result, Err("refused"));
        assert!(stage("off").is_none());
        assert!(report.stack.is_empty());
        let stages = &report.stages;
        assert_eq!(stages["regalloc"].calls, 1);
        assert_eq!(
            stages["compile"].self_ns + stages["regalloc"].total_ns,
            stages["compile"].total_ns
        );
        assert_eq!(
            stages.values().map(|s| s.self_ns).sum::<u64>(),
            stages["native"].total_ns
        );
        assert_eq!(seen.get(), 0);
        drop(timing::compile());
        assert_eq!(seen.get(), 1);
    }
}
