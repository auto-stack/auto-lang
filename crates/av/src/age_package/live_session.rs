//! Reusable AV entries for the root of a checked widget package.
//!
//! The entire authored model stays in a verified, generation-local cell. Only
//! scalar event payloads cross the AV entry boundary. The compiler's existing
//! model initializer, transitions, view and timer predicates are called by
//! checked MIR adapters, so events never become source or replay instructions.

use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

use ace_av_core::contract::{ExecOutcome, StrHandle, Value, TEXT_RUNTIME_CAPABILITY};
use ace_av_core::function_code::FunctionCode;
use ace_av_core::http_client::HttpProvider;
pub use ace_av_core::widget_host::WidgetHostProvider;
use ace_av_core::mir::{
    CalleeRef, FnSig, MirBlock, MirFunction, MirGlobal, MirInstr, MirModule, MirSlot, MirType,
    SlotKind, Terminator,
};
use ace_av_core::mir_verify::MirVerifyError;
pub use ace_av_core::program_snapshot::HostInput;
use ace_av_core::program_snapshot::{PreparedGlobalUpdate, ProgramSnapshot, StoreLayout};
use ace_av_core::span_map::SpanSegments;
use ace_av_core::{
    execute_program_entry_args_with_hosts, execute_program_http_resumable_with_widget_host,
    EntryArg, HttpEntryOutcome, SuspendedHttp,
};
use ace_core::source::age_package::{
    AgePackageCompilation, AgePackageDescription, AgeWidgetProperty, AgeWidgetRefs,
    AGE_PACKAGE_HIDDEN_PREFIX, FILE_LIST_BINDING, TODO_SERVICE_BINDING, WIDGET_NAVIGATION_FIELD,
};
use ace_core::source::age_component::ImportedStore;

use super::{live_view, CancelFlag, ComponentFieldValue, ExecLimits, WidgetViewItem};
use crate::component_event_sessions::field_value_to_arg;

mod cache;
mod children;
mod lazy;
mod store;
mod watch;
pub use cache::{
    compute_widget_package_cache_key, WidgetCacheStats, WidgetCacheStore,
    WIDGET_PROGRAM_CACHE_VERSION,
};
use children::{Children, ChildrenProgram};
pub use children::ChildInstance;
pub use lazy::{LazyHandlerSpec, WidgetLazyConfig, WidgetLazyStats};
pub use store::{WidgetStoreLease, WidgetStoreOwner};

/// Verified code is shared by all mounts. Each session owns its model and other cells.
type BtreePayload = BTreeMap<String, (String, Vec<String>)>;

pub struct WidgetProgram {
    mir: MirModule,
    codes: Vec<Arc<FunctionCode>>,
    init_names: Vec<String>,
    init: String,
    view: String,
    timers: Vec<Option<String>>,
    handlers: BTreeMap<String, String>,
    context_handler: Option<String>,
    host_replies: BTreeMap<&'static str, HostEntry>,
    child_views: BTreeMap<(String, String), String>,
    children: Option<ChildrenProgram>,
    /// PLAN-110：`input (value: .field)` 的受检回写入口，按（模型单元, 字段）索引。
    input_setters: BTreeMap<(u32, String), String>,
    /// PLAN-110（Q8）：记录载荷的根消息 → （构造入口, 记录字段名，按声明序）。
    payload_ctors: BtreePayload,
    uses_http: bool,
    fields: Vec<(String, String)>,
    model_cell: usize,
    outbound: bool,
    focus_field: Option<usize>,
    navigation_field: Option<usize>,
    store: Vec<ImportedStore>,
    lazy_entries: Vec<String>,
    lazy_backend: Option<Arc<lazy::WidgetLazyBackend>>,
}

pub struct WidgetSession {
    program: Arc<WidgetProgram>,
    snapshot: ProgramSnapshot,
    children: RefCell<Children>,
    context_token: Option<String>,
    viewport_width: Cell<i32>,
    http_worker: RefCell<Option<WidgetHttpWorker>>,
    widget_host: RefCell<Option<Arc<Mutex<dyn WidgetHostProvider>>>>,
    /// PLAN-1134（T-02）：owner 模式下最近一次挂起的帧（`execute` 单步写出）。
    parked_out: RefCell<Option<SuspendedHttp>>,
    /// PLAN-1134（T-02）：owner 在续跑段之前放入的挂起帧（`execute` 取走）。
    resume_in: RefCell<Option<SuspendedHttp>>,
    /// One lease per Store the root binds, in `use` order.
    store: Vec<(StoreLayout, Arc<WidgetStoreLease>)>,
    store_version: RefCell<Option<Vec<u64>>>,
    /// Tests force the queued root-forward path of an HTTP package on a plain fixture.
    queue_root_forwards: Cell<bool>,
}

struct WidgetHttpWorker {
    provider: Arc<Mutex<dyn HttpProvider>>,
    cancel: Arc<CancelFlag>,
    started: Instant,
    timeout: Duration,
    /// PLAN-1134（T-02）：true = 每次 `execute` 只跑一段，挂起即交还 owner
    /// 循环（实例 owner 线程在段之间处理同实例的其它事件）。
    owner_step: bool,
}

struct HttpWorkerScope<'a> {
    slot: &'a RefCell<Option<WidgetHttpWorker>>,
    previous: Option<WidgetHttpWorker>,
}

impl Drop for HttpWorkerScope<'_> {
    fn drop(&mut self) {
        self.slot.replace(self.previous.take());
    }
}

fn fresh_context_token() -> String {
    static NEXT_MOUNT: AtomicU64 = AtomicU64::new(1);
    format!("av-{}", NEXT_MOUNT.fetch_add(1, Ordering::Relaxed))
}

/// A focus request from the current mounted component, relative to its view.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WidgetFocusRequest {
    pub component: Vec<usize>,
    pub target: String,
}

/// A navigation intent emitted by a successfully committed widget transition.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum WidgetNavigationRequest {
    Push(String),
    Back,
}

/// An enabled timer belonging to a child in the current composed package view.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WidgetChildTimer {
    pub component: Vec<usize>,
    pub node: usize,
    pub mount: u64,
    pub message: String,
    pub every_ms: u32,
}

/// PLAN-1134（T-02）：`execute` 在 owner 模式下挂起时返回的哨兵错误——调用方
/// （实例 owner 循环）据此知道"本段停在 HTTP 上、事务已回滚、帧在 `take_parked`"。
pub const PARKED: &str = "ace.desktop.widget-parked";

/// PLAN-1134（T-02）：一个在 HTTP 上挂起、等待 owner 续跑的 widget 事件。
pub struct ParkedWidgetEvent {
    pub message: String,
    susp: Option<SuspendedHttp>,
    park_model: Option<std::rc::Rc<ace_av_core::contract::RecordValue>>,
    pub started: Instant,
}

/// PLAN-1134（T-02）：推进一个挂起事件一段的结果。
pub enum ParkedStep {
    /// handler 完成；`conflicts` = 挂起期间被并发改写、本事件零提交的字段名。
    Done { conflicts: Vec<String> },
    /// handler 再次挂起。
    Parked,
}

pub struct PreparedWidgetUpdate<'a, T> {
    global: PreparedGlobalUpdate<'a, T>,
    children: &'a RefCell<Children>,
    candidate: Children,
}

impl<T> PreparedWidgetUpdate<'_, T> {
    pub fn commit(self) -> T {
        self.children.replace(self.candidate);
        self.global.commit()
    }
}

struct HostEntry {
    message: String,
    entry: String,
    cell: u32,
}

impl WidgetProgram {
    /// Compile a second-stage AV program from the checked interactive package.
    /// The entry widget must own a model and have no required host inputs.
    pub fn prepare(compiled: &AgePackageCompilation, entry: &str) -> Result<Arc<Self>, String> {
        Self::prepare_with(compiled, entry, None)
    }

    /// Phase 2 (`SP2-C`): Prepare a `WidgetProgram` with on-demand lazy handler compilation
    /// and Phase 1 `ManagedStore` integration.
    pub fn prepare_lazy(
        compiled: &AgePackageCompilation,
        entry: &str,
        config: WidgetLazyConfig,
    ) -> Result<Arc<Self>, String> {
        Self::prepare_with(compiled, entry, Some(config))
    }

    fn prepare_with(
        compiled: &AgePackageCompilation,
        entry: &str,
        lazy_config: Option<WidgetLazyConfig>,
    ) -> Result<Arc<Self>, String> {
        let (index, root) = compiled
            .description
            .components
            .iter()
            .enumerate()
            .find(|(_, node)| node.module == entry)
            .ok_or("checked package entry has no widget")?;
        let runtime = compiled
            .widget_runtime
            .iter()
            .find(|item| item.node == index)
            .ok_or("entry has no checked widget runtime")?;
        let resolve = |name: &str| {
            compiled
                .symbol_of_in(entry, name)
                .map(|symbol| format!("d_{symbol}"))
                .ok_or_else(|| format!("missing checked widget runtime entry {name:?}"))
        };
        let init_def = resolve(
            runtime
                .initialize
                .as_deref()
                .ok_or("entry widget has no model")?,
        )?;
        let t_lower = std::time::Instant::now();
        let mut mir = ace_lowering::lower_checked_age_package(&compiled.checked, &init_def, 0x981)
            .map_err(|error| format!("lower widget runtime: {error:?}"))?;
        let lower_ms = t_lower.elapsed().as_millis();
        let init_target = find_function(&mir, &init_def)?;
        let init_signature = mir
            .sig_of(mir.funcs[init_target as usize].sig)
            .ok_or("the checked widget initializer has no signature")?;
        if !init_signature.params.is_empty() {
            return Err(
                "ace.desktop.widget-runtime-inputs: widget initializer requires arguments".into(),
            );
        }
        let model = init_signature.result;
        if !matches!(mir.types.get(model as usize), Some(MirType::Record(_))) {
            return Err("the checked widget initializer does not return a model record".into());
        }
        let model_cell = mir.globals.len();
        mir.globals.push(MirGlobal {
            name: format!("{AGE_PACKAGE_HIDDEN_PREFIX}session_model"),
            ty: model,
            mutable: true,
        });
        if !mir.has_text_entry_capability() {
            mir.capabilities.push(TEXT_RUNTIME_CAPABILITY.into());
        }
        let init = add_entry(&mut mir, init_target, model_cell as u32, Entry::Initialize)?;
        mir.entry = find_function(&mir, &init)?;
        let view_target = find_function(&mir, &resolve(&runtime.view)?)?;
        let view = add_entry(&mut mir, view_target, model_cell as u32, Entry::Observe)?;
        let mut child_views = BTreeMap::new();
        for child in compiled
            .widget_runtime
            .iter()
            .filter(|child| child.node != index && child.initialize.is_none())
        {
            let node = &compiled.description.components[child.node];
            let symbol = compiled
                .symbol_of_in(&node.module, &child.view)
                .ok_or_else(|| format!("missing checked view for {}", node.name))?;
            let entry = format!("d_{symbol}");
            let target = find_function(&mir, &entry)?;
            if mir
                .sig_of(mir.funcs[target as usize].sig)
                .is_some_and(|sig| sig.params.is_empty())
            {
                child_views.insert((node.module.clone(), node.name.clone()), entry);
            }
        }
        let mut timers = Vec::new();
        for timer in &runtime.timers {
            timers.push(
                timer
                    .condition
                    .as_deref()
                    .map(|condition| {
                        let target = find_function(&mir, &resolve(condition)?)?;
                        add_entry(&mut mir, target, model_cell as u32, Entry::Observe)
                    })
                    .transpose()?,
            );
        }
        let mut handlers = BTreeMap::new();
        let mut host_messages = BTreeMap::new();
        for binding in [FILE_LIST_BINDING, TODO_SERVICE_BINDING] {
            let mut rows = root.members.iter().filter(|row| row.role == "bind" && row.name == binding);
            let Some(row) = rows.next() else { continue };
            let message = row.text.as_deref().ok_or_else(|| format!("{binding} needs a reply handler"))?;
            if rows.next().is_some() || host_messages.insert(message, binding).is_some() {
                return Err(format!("duplicate host reply binding {binding}"));
            }
        }
        let mut host_replies = BTreeMap::new();
        for handler in &runtime.handlers {
            let target = find_function(&mir, &resolve(&handler.function)?)?;
            let binding = host_messages.get(handler.message.as_str()).copied();
            let host_cell = binding.map(|_| add_host_reply_cell(&mut mir, target)).transpose()?;
            let name = add_entry(
                &mut mir,
                target,
                model_cell as u32,
                Entry::Transition(host_cell),
            )?;
            if let (Some(binding), Some(cell)) = (binding, host_cell) {
                host_replies.insert(binding, HostEntry {
                    message: handler.message.clone(),
                    entry: name,
                    cell,
                });
            } else {
                handlers.insert(handler.message.clone(), name);
            }
        }
        if host_replies.len() != host_messages.len() {
            return Err("a host reply binding has no checked handler".into());
        }
        let lazy_closure_hashes: BTreeMap<(usize, String), String> = if let Some(cfg) = &lazy_config {
            use ace_core::source::item_tree::{
                compute_handler_store_closure, scan_module_item_tree, ModuleItemTree,
            };
            use std::collections::BTreeSet;
            let mut trees: BTreeMap<String, ModuleItemTree> = BTreeMap::new();
            let mut sources: BTreeMap<String, &str> = BTreeMap::new();
            for unit in &cfg.inputs {
                let k = format!("{}::{}", unit.package, unit.id);
                sources.insert(k.clone(), unit.source.as_str());
                if let Ok(t) = scan_module_item_tree(&k, &unit.source) {
                    trees.insert(k, t);
                }
            }
            let mut hashes = BTreeMap::new();
            for rt in &compiled.widget_runtime {
                if rt.lazy_handlers.is_empty() {
                    continue;
                }
                let Some(comp_desc) = compiled.description.components.get(rt.node) else {
                    continue;
                };
                for lh in &rt.lazy_handlers {
                    let mut seeds = BTreeSet::new();
                    seeds.insert(lh.message.clone());
                    let (_, chash) = compute_handler_store_closure(
                        &trees,
                        &sources,
                        &comp_desc.module,
                        &comp_desc.name,
                        &seeds,
                    );
                    hashes.insert((rt.node, lh.message.clone()), chash);
                }
            }
            hashes
        } else {
            BTreeMap::new()
        };
        let mut lazy_specs: BTreeMap<String, LazyHandlerSpec> = BTreeMap::new();
        if lazy_config.is_some() {
            for lh in &runtime.lazy_handlers {
                if host_messages.contains_key(lh.message.as_str()) {
                    return Err(format!(
                        "host reply binding handler `{}` cannot be lazy",
                        lh.message
                    ));
                }
                let entry_name = format!(
                    "d_{AGE_PACKAGE_HIDDEN_PREFIX}lazy_root_handler_{}",
                    lh.message
                );
                handlers.insert(lh.message.clone(), entry_name.clone());
                let closure_hash = lazy_closure_hashes
                    .get(&(index, lh.message.clone()))
                    .cloned()
                    .unwrap_or_else(|| lh.message.clone());
                lazy_specs.insert(
                    entry_name.clone(),
                    LazyHandlerSpec {
                        node: index,
                        component_module: entry.to_owned(),
                        component_name: root.name.clone(),
                        message: lh.message.clone(),
                        entry_name,
                        input_cells: vec![model_cell as u32],
                        model_cell: model_cell as u32,
                        closure_hash,
                    },
                );
            }
        }
        let requires_child_state = compiled.widget_refs.values().flatten().any(|site| {
            site.properties
                .iter()
                .any(|property| !matches!(property, AgeWidgetProperty::Message { .. }))
                || compiled
                    .description
                    .components
                    .iter()
                    .find(|node| node.module == site.module && node.name == site.node)
                    .is_some_and(|child| {
                        !child.fields.is_empty()
                            || child.handler_msgs.len() != child.handler_forwards.len()
                    })
        });
        let children = (requires_child_state
            || !root.imported_stores.is_empty()
            || compiled.widget_runtime.iter().any(|runtime| {
                runtime.outbound
                    || runtime.focus
                    || runtime.navigation
                    || runtime.context_handler.is_some()
                    || runtime.viewport_handler.is_some()
                    || !runtime.watches.is_empty()
                    || (runtime.node != index && !runtime.timers.is_empty())
            }))
            .then(|| {
                let mut specs_opt = lazy_config.as_ref().map(|_| &mut lazy_specs);
                ChildrenProgram::prepare_with(
                    compiled,
                    &mut mir,
                    index,
                    model_cell as u32,
                    lazy_config.as_ref().map(|_| &lazy_closure_hashes),
                    &mut specs_opt,
                )
            })
            .transpose()?;
        // PLAN-110：宿主键入经 `value: .field` 回写模型（与旧车道「先写绑定字段、
        // 再跑 handler 体」同语义）。入口是合成并受检的 MIR 函数，不是宿主直写单元。
        let mut program_input_setters = BTreeMap::new();
        // A shared store can add hundreds of readable strings to every child.
        // Only direct input bindings need a checked write-back entry.
        for component in &compiled.widget_runtime {
            if component.input_fields.is_empty() {
                continue;
            }
            let cell = if component.node == index {
                model_cell as u32
            } else if let Some(cell) = children.as_ref()
                .and_then(|c| c.components.get(&component.node))
                .and_then(|child| child.model)
            {
                cell
            } else {
                continue;
            };
            for (field, field_index) in model_text_fields(&mir, cell) {
                if !component.input_fields.contains(&field) {
                    continue;
                }
                let setter = add_model_text_setter(&mut mir, cell, field_index)?;
                program_input_setters.insert((cell, field), setter);
            }
        }
        let mut entries = handlers
            .values()
            .filter(|name| !lazy_specs.contains_key(*name))
            .chain(timers.iter().flatten())
            .chain(std::iter::once(&view))
            .chain(child_views.values())
            .chain(host_replies.values().map(|reply| &reply.entry))
            .map(|name| find_function(&mir, name))
            .collect::<Result<Vec<_>, _>>()?;
        if let Some(children) = &children {
            entries.extend_from_slice(children.entries());
        }
        entries.extend(
            program_input_setters
                .values()
                .map(|name| find_function(&mir, name))
                .collect::<Result<Vec<_>, _>>()?,
        );
        // PLAN-110（Q8）：恰有一个标量字段记录作为载荷的根 handler。
        let mut payload_ctors = BTreeMap::new();
        let text_view = mir.intern_type(MirType::StrView);
        let str_ty = mir.intern_type(MirType::Str);
        for (message, entry) in &handlers {
            let Some(index) = mir.funcs.iter().position(|function| &function.name == entry) else {
                continue;
            };
            // 先把形状取成自有数据，再动 `mir`。
            let shape = mir.sig_of(mir.funcs[index].sig).and_then(|signature| {
                let [record] = signature.params.as_slice() else { return None };
                let MirType::Record(layout) = &mir.types[*record as usize] else { return None };
                let fields: Option<Vec<(&str, u32)>> = layout
                    .fields
                    .iter()
                    .map(|field| match mir.types[field.ty as usize] {
                        MirType::Str => Some((field.name.as_str(), text_view)),
                        MirType::I32 | MirType::Bool | MirType::F32 => Some((field.name.as_str(), field.ty)),
                        _ => None,
                    })
                    .collect();
                Some((*record, signature.result, fields?))
            });
            let Some((record, result, fields)) = shape else { continue };
            let names: Vec<String> = fields.iter().map(|(name, _)| (*name).to_owned()).collect();
            let params: Vec<u32> = fields.iter().map(|(_, ty)| *ty).collect();
            let owned_text: Vec<bool> = fields
                .iter()
                .map(|(_, ty)| mir.types[*ty as usize] == MirType::StrView)
                .collect();
            let ctor = add_payload_ctor(&mut mir, index, record, &params, &owned_text, str_ty, result)?;
            payload_ctors.insert(message.clone(), (ctor, names));
        }
        entries.extend(
            payload_ctors
                .values()
                .map(|(ctor, _)| find_function(&mir, ctor))
                .collect::<Result<Vec<_>, _>>()?,
        );
        live_view::retain_closures(&mut mir, &entries)?;
        let mir_uses_http = mir.funcs.iter().flat_map(|function| &function.blocks)
            .flat_map(|block| &block.instrs)
            .any(|instruction| matches!(instruction, MirInstr::HttpCall { .. }));
        let uses_http = mir_uses_http
            || compiled.lazy_hints.as_ref().is_some_and(|h| h.uses_http);
        let t_admit = std::time::Instant::now();
        ace_av_core::mir_verify::validate_mir(&mir).map_err(|error| {
            if let MirVerifyError::Invalid { span: Some(span), .. } = &error {
                // Spans keep their original function coordinates when the
                // runtime's reachable function table is compacted.
                if let Some(function) = mir.funcs.iter().find(|function| {
                    function.spans.iter().any(|(_, candidate)| candidate == span)
                }) {
                    return format!("verify widget runtime MIR in `{}`: {error:?}", function.name);
                }
            }
            format!("verify widget runtime MIR: {error:?}")
        })?;
        let verify_mir_ms = t_admit.elapsed().as_millis();
        let t_split = std::time::Instant::now();
        let init_names = mir
            .init
            .iter()
            .map(|&index| mir.funcs[index as usize].name.clone())
            .collect::<Vec<_>>();
        let codes = crate::cache::split_widget_units(&mir)?
            .into_iter()
            .map(|unit| {
                let name = unit.funcs[0].name.clone();
                let owner = unit.owner.clone();
                let loaded = ace_av_core::admit_unit_mir(unit, &owner)
                    .map_err(|error| format!("admit `{name}`: {error:?}"))?;
                FunctionCode::admit_unit(loaded, 0).map(Arc::new)
            })
            .collect::<Result<Vec<_>, _>>()?;
        if std::env::var_os("AUTO_AV_CACHE_DIAG").is_some() {
            eprintln!(
                "[ace-phase-av] lower_ms={} verify_mir_ms={} admit_ms={} units={} input_setters={}",
                lower_ms,
                verify_mir_ms,
                t_split.elapsed().as_millis(),
                codes.len(),
                program_input_setters.len(),
            );
        }
        let lazy_entries: Vec<String> = lazy_specs.keys().cloned().collect();
        let lazy_backend = if let (Some(config), false) = (lazy_config, lazy_specs.is_empty()) {
            let hints = compiled.lazy_hints.clone().unwrap_or_default();
            Some(Arc::new(lazy::WidgetLazyBackend {
                config,
                hints,
                startup_owner: mir.owner.clone(),
                startup_capabilities: mir.capabilities.clone(),
                startup_types: mir.types.clone(),
                startup_globals: mir.globals.clone(),
                specs: lazy_specs,
                compiled_cache: Mutex::new(BTreeMap::new()),
                appended_globals: Mutex::new(Vec::new()),
                metrics: Arc::new(lazy::WidgetLazyMetrics::new(
                    compiled.eager_emitted_handlers,
                    lazy_entries.len(),
                )),
            }))
        } else {
            None
        };
        Ok(Arc::new(Self {
            mir,
            codes,
            init_names,
            init,
            view,
            timers,
            handlers,
            context_handler: runtime.context_handler.clone(),
            host_replies,
            child_views,
            children,
            input_setters: program_input_setters,
            payload_ctors,
            uses_http,
            fields: root.fields.clone(),
            model_cell,
            outbound: runtime.outbound,
            focus_field: runtime.focus.then_some(root.fields.len() + usize::from(runtime.outbound)),
            navigation_field: runtime.navigation.then_some(
                root.fields.len() + usize::from(runtime.outbound) + usize::from(runtime.focus),
            ),
            store: root.imported_stores.clone(),
            lazy_entries,
            lazy_backend,
        }))
    }

    /// Return current lazy compilation statistics if this program was prepared lazily.
    pub fn lazy_stats(&self) -> Option<WidgetLazyStats> {
        self.lazy_backend.as_ref().map(|b| b.stats())
    }

    /// PLAN-110（Q8）：带记录载荷入口的根消息 → 字段名（声明序）。
    pub fn payload_messages(&self) -> Vec<(String, Vec<String>)> {
        self.payload_ctors
            .iter()
            .map(|(message, (_, names))| (message.clone(), names.clone()))
            .collect()
    }

    pub fn has_live_children(&self) -> bool {
        self.children.is_some()
    }

    pub fn uses_http(&self) -> bool {
        self.uses_http
    }

    pub fn open(
        self: &Arc<Self>,
        generation: u64,
        limits: &ExecLimits,
    ) -> Result<WidgetSession, String> {
        self.open_with_viewport(generation, 0, limits)
    }

    pub fn open_with_viewport(
        self: &Arc<Self>,
        generation: u64,
        viewport_width: i32,
        limits: &ExecLimits,
    ) -> Result<WidgetSession, String> {
        let session = self.link(generation, viewport_width)?;
        session.start(limits)?;
        Ok(session)
    }

    /// PLAN-120（T-14）：带**已挂宿主通道**的打开。入口/初始化处理器在
    /// `start` 里就执行，`Env.get` 这类控件内建若在那里被调用，必须先挂好
    /// provider——先 open 后 `set_widget_host` 会得到
    /// `widget.host: no host provider attached`。
    pub fn open_with_viewport_host(
        self: &Arc<Self>,
        generation: u64,
        viewport_width: i32,
        limits: &ExecLimits,
        host: Arc<Mutex<dyn WidgetHostProvider>>,
    ) -> Result<WidgetSession, String> {
        let session = self.link(generation, viewport_width)?;
        session.set_widget_host(host);
        session.start(limits)?;
        Ok(session)
    }

    /// Open with a host HTTP provider in scope. The initializer and `Init` run
    /// inside the worker scope, so a start-up handler may wait for a reply. This
    /// call can block for the reply and must stay off the UI thread.
    pub fn open_with_http_worker(
        self: &Arc<Self>,
        generation: u64,
        viewport_width: i32,
        limits: &ExecLimits,
        provider: Arc<Mutex<dyn HttpProvider>>,
        timeout: Duration,
    ) -> Result<WidgetSession, String> {
        let session = self.link(generation, viewport_width)?;
        session.with_http_worker(provider, Arc::new(CancelFlag::new(false)), timeout, || {
            session.start(limits)
        })?;
        Ok(session)
    }

    /// PLAN-984 B-EDIT：带 HTTP 后端且 `.Init` 阶段就调 widget host 内建
    /// （如 `console_log`、`frame.begin_ms`）的应用必须在 `start` 之前挂好
    /// `WidgetHostProvider`，再在 HTTP worker 作用域里执行初始化。
    pub fn open_with_http_worker_and_host(
        self: &Arc<Self>,
        generation: u64,
        viewport_width: i32,
        limits: &ExecLimits,
        provider: Arc<Mutex<dyn HttpProvider>>,
        host: Arc<Mutex<dyn WidgetHostProvider>>,
        timeout: Duration,
    ) -> Result<WidgetSession, String> {
        let session = self.link(generation, viewport_width)?;
        session.set_widget_host(host);
        session.with_http_worker(provider, Arc::new(CancelFlag::new(false)), timeout, || {
            session.start(limits)
        })?;
        Ok(session)
    }

    /// Link a routed mount, so its Store can be installed before the Init message.
    pub fn link_routed(
        self: &Arc<Self>,
        generation: u64,
        viewport_width: i32,
        owner: &WidgetStoreOwner,
        instance: &str,
    ) -> Result<WidgetSession, String> {
        let mut session = self.link(generation, viewport_width)?;
        for store in &self.store {
            let layout = StoreLayout::new(&self.mir, self.model_cell as u32, &store.fields)?;
            session.store.push((layout, owner.borrow(instance, store)?));
        }
        Ok(session)
    }

    /// Link a generation-local session without running any entry.
    fn link(self: &Arc<Self>, generation: u64, viewport_width: i32) -> Result<WidgetSession, String> {
        let host_inputs = self
            .host_replies
            .values()
            .map(|reply| reply.cell)
            .collect::<Vec<_>>();
        let snapshot = if let Some(backend) = &self.lazy_backend {
            ProgramSnapshot::link_lazy(
                self.codes.clone(),
                &self.init,
                generation,
                vec![SpanSegments::default(); self.codes.len()],
                &self.mir.globals,
                Some(&self.mir),
                &self.init_names,
                &host_inputs,
                &self.lazy_entries,
                Arc::new(lazy::WidgetSessionLazyHook(Arc::clone(backend))),
            )?
        } else {
            ProgramSnapshot::link_with_host_inputs(
                self.codes.clone(),
                &self.init,
                generation,
                vec![SpanSegments::default(); self.codes.len()],
                &self.mir,
                &self.init_names,
                &host_inputs,
            )?
        };
        Ok(WidgetSession {
            program: Arc::clone(self),
            snapshot,
            children: RefCell::new(Children::default()),
            context_token: self.context_handler.as_ref().map(|_| fresh_context_token()),
            viewport_width: Cell::new(viewport_width.max(0)),
            http_worker: RefCell::new(None),
            widget_host: RefCell::new(None),
            parked_out: RefCell::new(None),
            resume_in: RefCell::new(None),
            store: Vec::new(),
            store_version: RefCell::new(None),
            queue_root_forwards: Cell::new(false),
        })
    }
}

impl WidgetSession {
    /// Number of on-demand compilations performed by this session's snapshot.
    pub fn lazy_compile_count(&self) -> u64 {
        self.snapshot.lazy_compile_count()
    }

    /// Returns `true` if root handler `message` has been compiled & materialized in this session.
    pub fn is_handler_compiled(&self, message: &str) -> bool {
        self.program
            .handlers
            .get(message)
            .is_some_and(|entry| self.snapshot.is_materialized(entry))
    }

    /// Returns `true` if child component `node`'s handler `message` has been compiled & materialized.
    pub fn is_child_handler_compiled(&self, node: usize, message: &str) -> bool {
        self.program
            .children
            .as_ref()
            .and_then(|c| c.components.get(&node))
            .and_then(|child| child.handlers.get(message))
            .is_some_and(|entry| self.snapshot.is_materialized(entry))
    }

    /// Run the initializer, then `Init` when the package declares it.
    fn start(&self, limits: &ExecLimits) -> Result<(), String> {
        self.execute(&self.program.init, &[], limits)?;
        self.start_ready(limits)
    }

    /// Initialize a routed view and commit its first accepted frame with its Store.
    pub fn start_routed<T>(
        &self,
        limits: &ExecLimits,
        frame: impl FnOnce() -> Result<T, String>,
    ) -> Result<T, String> {
        self.execute(&self.program.init, &[], limits)?;
        self.routed_transaction(limits, || {
            self.start_ready(limits)?;
            frame()
        })
    }

    fn start_ready(&self, limits: &ExecLimits) -> Result<(), String> {
        if self.program.handlers.contains_key("Init") {
            self.dispatch("Init", &[], limits)?;
        } else {
            self.apply_root_context(limits)?;
        }
        Ok(())
    }

    /// Run a package operation on a host worker with a generation-scoped HTTP provider.
    /// This call can wait for an HTTP reply and must stay off the UI thread.
    pub fn with_http_worker<T>(
        &self,
        provider: Arc<Mutex<dyn HttpProvider>>,
        cancel: Arc<CancelFlag>,
        timeout: Duration,
        operation: impl FnOnce() -> T,
    ) -> T {
        self.with_http_worker_mode(provider, cancel, timeout, false, operation)
    }

    /// PLAN-1134（T-02）：同 [`Self::with_http_worker`]，但 `execute` **单步**——
    /// handler 在 HTTP 上挂起时立刻把帧交还调用方（[`WidgetSession::take_parked`]），
    /// 由实例 owner 循环决定何时续跑（见 [`WidgetSession::resume_parked_event`]）。
    pub fn with_http_worker_owner<T>(
        &self,
        provider: Arc<Mutex<dyn HttpProvider>>,
        cancel: Arc<CancelFlag>,
        timeout: Duration,
        operation: impl FnOnce() -> T,
    ) -> T {
        self.with_http_worker_mode(provider, cancel, timeout, true, operation)
    }

    fn with_http_worker_mode<T>(
        &self,
        provider: Arc<Mutex<dyn HttpProvider>>,
        cancel: Arc<CancelFlag>,
        timeout: Duration,
        owner_step: bool,
        operation: impl FnOnce() -> T,
    ) -> T {
        let previous = self.http_worker.replace(Some(WidgetHttpWorker {
            provider,
            cancel,
            started: Instant::now(),
            timeout,
            owner_step,
        }));
        let _scope = HttpWorkerScope { slot: &self.http_worker, previous };
        operation()
    }

    pub fn set_viewport_width(&self, width: i32) {
        self.viewport_width.set(width.max(0));
    }

    pub fn set_widget_host(&self, provider: Arc<Mutex<dyn WidgetHostProvider>>) {
        self.widget_host.replace(Some(provider));
    }

    fn apply_context(&self, entry: &str, token: &str, limits: &ExecLimits) -> Result<(), String> {
        let args = [
            ComponentFieldValue::Str(token.to_owned()),
            ComponentFieldValue::Int(self.viewport_width.get()),
        ].iter().map(field_value_to_arg).collect::<Vec<_>>();
        self.execute(entry, &args, limits)?;
        Ok(())
    }

    fn apply_root_context(&self, limits: &ExecLimits) -> Result<(), String> {
        if let Some((handler, token)) = self.program.context_handler.as_ref().zip(self.context_token.as_deref()) {
            self.apply_context(&self.program.handlers[handler], token, limits)?;
        }
        Ok(())
    }

    /// Commit an event and its host replies only if the host accepts the outcome.
    pub fn transaction<T>(
        &self,
        operation: impl FnOnce() -> Result<T, String>,
    ) -> Result<T, String> {
        let previous = self.children.borrow().clone();
        let result = self.snapshot.with_global_transaction(operation);
        if result.is_err() {
            self.children.replace(previous);
        }
        result
    }

    /// Evaluate a host reply and capture the candidate state before a file write.
    pub fn preview_update<T>(
        &self,
        operation: impl FnOnce() -> Result<T, String>,
    ) -> Result<PreparedWidgetUpdate<'_, T>, String> {
        let previous = self.children.borrow().clone();
        let global = self.snapshot.preview_global_update(operation);
        let candidate = self.children.replace(previous);
        global.map(|global| PreparedWidgetUpdate { global, children: &self.children, candidate })
    }

    fn execute(
        &self,
        name: &str,
        args: &[EntryArg<'_>],
        limits: &ExecLimits,
    ) -> Result<Value, String> {
        let widget_host = self.widget_host.borrow().clone();
        let worker = self.http_worker.borrow();
        let outcome = if let Some(worker) = worker.as_ref() {
            // PLAN-1134（T-02）：owner 模式下由外部传入上一次挂起的帧。
            let mut resume = self.resume_in.borrow_mut().take();
            loop {
                if worker.cancel.load(Ordering::Relaxed) {
                    break ExecOutcome::Cancelled;
                }
                if worker.started.elapsed() >= worker.timeout {
                    break ExecOutcome::Error {
                        message: "http.client: checked widget operation timed out".into(),
                        span: None,
                    };
                }
                match execute_program_http_resumable_with_widget_host(
                    &self.snapshot, name, limits, &worker.cancel, args,
                    Some(Arc::clone(&worker.provider)), widget_host.clone(), resume, None,
                ) {
                    HttpEntryOutcome::Completed(outcome, _) => break outcome,
                    // 分片/挂起同一处置：帧保留、短睡眠后继续。
                    HttpEntryOutcome::Suspended(pending) | HttpEntryOutcome::Sliced(pending) => {
                        if worker.owner_step {
                            // 单步：帧交还 owner 循环（事务按失败回滚——本事件尚未提交）。
                            *self.parked_out.borrow_mut() = Some(pending);
                            return Err(PARKED.into());
                        }
                        resume = Some(pending);
                        std::thread::sleep(Duration::from_millis(5));
                    }
                }
            }
        } else {
            execute_program_entry_args_with_hosts(
                &self.snapshot, name, limits, &CancelFlag::new(false), args, None, widget_host,
            ).0
        };
        match outcome {
            ExecOutcome::Success { value, .. } => Ok(value),
            ExecOutcome::Infra(error) if error.starts_with("entry expects ")
                || error.starts_with("entry argument #") =>
            {
                Err(format!("source.age.component-event: {error}"))
            }
            other => Err(format!("widget entry `{name}` did not succeed: {other:?}")),
        }
    }

    /// Dispatch a single event. A trap, payload mismatch or limit refusal keeps the prior model.
    pub fn dispatch(
        &self,
        message: &str,
        payload: &[ComponentFieldValue],
        limits: &ExecLimits,
    ) -> Result<(), String> {
        self.transaction(|| {
            self.transition_root(message, payload, limits)?;
            self.children.borrow_mut().collect_root_effects(self)?;
            Ok(())
        })
    }

    fn transition_root(
        &self,
        message: &str,
        payload: &[ComponentFieldValue],
        limits: &ExecLimits,
    ) -> Result<(), String> {
        if self.program.context_handler.as_deref() == Some(message) {
            return Err("ace.desktop.widget-context: only the host can deliver widget context".into());
        }
        let name = self
            .program
            .handlers
            .get(message)
            .ok_or_else(|| format!("source.age.component-event: unknown widget message {message:?}"))?;
        let args = payload.iter().map(field_value_to_arg).collect::<Vec<_>>();
        self.apply_root_context(limits)?;
        self.execute(name, &args, limits).map(|_| ())
    }

    fn text_queue(
        &self, model: u32, field: Option<usize>, name: &str, code: &str,
    ) -> Result<Vec<String>, String> {
        let Some(field) = field else { return Ok(Vec::new()) };
        let cells = self.snapshot.global_cells();
        let Some(Value::Record(record)) = cells.get(model as usize) else {
            return Err(format!("{code}: missing checked model"));
        };
        let Some(Value::List(queue)) = record.fields.get(field) else {
            return Err(format!("{code}: invalid {name}"));
        };
        let values = queue.rc.borrow().elems.iter()
            .map(|value| live_view::text(value).map(str::to_owned)).collect();
        values
    }

    fn navigation_requests(&self, model: u32, field: Option<usize>) -> Result<Vec<WidgetNavigationRequest>, String> {
        let mut queue = self.text_queue(model, field, WIDGET_NAVIGATION_FIELD, "ace.desktop.widget-navigation")?.into_iter();
        let mut requests = Vec::new();
        while let Some(kind) = queue.next() {
            let request = match kind.as_str() {
                "push" => WidgetNavigationRequest::Push(
                    queue.next().ok_or("ace.desktop.widget-navigation: missing destination")?,
                ),
                "back" => WidgetNavigationRequest::Back,
                _ => return Err(format!("ace.desktop.widget-navigation: unknown request {kind:?}")),
            };
            requests.push(request);
        }
        Ok(requests)
    }

    pub fn take_navigation_requests(&self) -> Vec<WidgetNavigationRequest> {
        std::mem::take(&mut self.children.borrow_mut().navigation)
    }

    /// Take the focus requests resolved against the latest composed package view.
    pub fn take_focus_requests(&self) -> Vec<WidgetFocusRequest> {
        self.children.borrow_mut().take_focus_requests()
    }

    /// PLAN-110：宿主键入先写 `value: .field` 绑定的模型字段（限定在该实例路径
    /// 归属的模型上），随后照常派发。没有文本 setter 的字段不写（保持原行为）。
    pub fn dispatch_input(
        &self,
        position: &[usize],
        message: &str,
        payload: &[ComponentFieldValue],
        input: Option<(&str, &str)>,
        limits: &ExecLimits,
    ) -> Result<(), String> {
        self.transaction(|| {
            let model = if position.is_empty() {
                self.program.model_cell as u32
            } else {
                self.program
                    .children
                    .as_ref()
                    .ok_or("widget has no live child transitions")?
                    .model_at(position, &self.children.borrow())?
            };
            let setter = self.input_setter(model, input);
            if position.is_empty() {
                if let Some((setter, text)) = setter.as_ref().map(|(name, text)| (name.as_str(), *text)) {
                    self.write_input(setter, text, limits)?;
                }
                self.transition_root(message, payload, limits)?;
                return self.children.borrow_mut().collect_root_effects(self);
            }
            self.program
                .children
                .as_ref()
                .ok_or("widget has no live child transitions")?
                .dispatch(
                    self, position, message, payload, &mut self.children.borrow_mut(), limits,
                    setter.as_ref().map(|(name, text)| (name.as_str(), *text)),
                )
        })
    }

    /// The verified text setter for a bound field, when the model owns one.
    fn input_setter<'a>(&self, model: u32, input: Option<(&str, &'a str)>) -> Option<(String, &'a str)> {
        let (field, text) = input?;
        let setter = self.program.input_setters.get(&(model, field.to_owned()))?;
        Some((setter.clone(), text))
    }

    fn write_input(&self, setter: &str, text: &str, limits: &ExecLimits) -> Result<(), String> {
        self.execute(
            setter,
            &[field_value_to_arg(&ComponentFieldValue::Str(text.to_owned()))],
            limits,
        )
        .map(|_| ())
    }

    /// A root forward needs the bridge and its HTTP worker only when the package
    /// calls HTTP; otherwise it runs inside the child's transaction.
    fn queues_root_forwards(&self) -> bool {
        self.program.uses_http || self.queue_root_forwards.get()
    }

    /// PLAN-110 测试口：让不调用 HTTP 的夹具走「根转发队列 + 桥重放」。
    #[cfg(test)]
    pub(crate) fn force_root_forward_queue(&self) {
        self.queue_root_forwards.set(true);
    }

    /// PLAN-110（Q8）：所有带记录载荷入口的根消息 → 字段名（声明序）。
    pub fn payload_messages(&self) -> Vec<(String, Vec<String>)> {
        self.program.payload_ctors
            .iter()
            .map(|(message, (_, names))| (message.clone(), names.clone()))
            .collect()
    }

    /// PLAN-110（Q8）：该根消息的记录载荷字段名（声明序）；无记录载荷入口时为 None。
    pub fn payload_fields(&self, message: &str) -> Option<&[String]> {
        self.program.payload_ctors.get(message).map(|(_, names)| names.as_slice())
    }

    /// PLAN-110（Q8）：以记录载荷派发根消息——字段值按 [`Self::payload_fields`] 的顺序。
    pub fn dispatch_fields(
        &self,
        message: &str,
        fields: &[ComponentFieldValue],
        limits: &ExecLimits,
    ) -> Result<(), String> {
        self.transaction(|| {
            let (ctor, names) = self
                .program
                .payload_ctors
                .get(message)
                .ok_or_else(|| format!("ace.desktop.widget-payload: `{message}` takes no record payload"))?;
            if names.len() != fields.len() {
                return Err(format!(
                    "ace.desktop.widget-payload: `{message}` needs {} fields, got {}",
                    names.len(),
                    fields.len()
                ));
            }
            self.apply_root_context(limits)?;
            let args: Vec<_> = fields.iter().map(field_value_to_arg).collect();
            self.execute(ctor, &args, limits).map(|_| ())
        })
    }

    /// PLAN-110：取走子→父转发进来的根消息（桥统一重放，HTTP 过渡走 worker）。
    pub fn take_root_forwards(&self) -> Vec<(String, Vec<ComponentFieldValue>)> {
        self.children.borrow_mut().take_root_forwards()
    }

    /// Return enabled timers and their routes from the latest composed view.
    pub fn child_timers(&self) -> Vec<WidgetChildTimer> {
        self.children.borrow().timers.clone()
    }

    /// PLAN-120：当前组合视图里已挂载的子件实例（按渲染位置排序）。宿主
    /// 按 `instance` 代号维持每实例会话，重挂后代号变化即丢弃旧状态。
    pub fn child_instances(&self) -> Vec<ChildInstance> {
        match &self.program.children {
            Some(program) => program.instances(&self.children.borrow()),
            None => Vec::new(),
        }
    }

    /// PLAN-120：读一个已挂载子件 model 的标量字段（宿主读回面）。
    pub fn child_scalars(
        &self,
        position: &[usize],
    ) -> Result<Vec<(String, ComponentFieldValue)>, String> {
        let program = self
            .program
            .children
            .as_ref()
            .ok_or("widget has no live child instances")?;
        program.child_scalars(&self.children.borrow(), position)
    }

    /// PLAN-120：写一个已挂载子件 model 的标量字段（宿主回写面）。与一次
    /// 事件派发同样在全局事务里提交：失败不留下半写状态。
    pub fn set_child_scalar(
        &self,
        position: &[usize],
        name: &str,
        value: ComponentFieldValue,
    ) -> Result<(), String> {
        self.transaction(|| {
            let program = self
                .program
                .children
                .as_ref()
                .ok_or("widget has no live child instances")?;
            program.set_child_scalar(
                self,
                &mut self.children.borrow_mut(),
                position,
                name,
                value,
            )
        })
    }

    /// Deliver a child event from the current rendered widget path.
    pub fn dispatch_child(
        &self,
        position: &[usize],
        message: &str,
        payload: &[ComponentFieldValue],
        limits: &ExecLimits,
    ) -> Result<(), String> {
        let program = self.program.children.as_ref().ok_or("widget has no live child transitions")?;
        self.transaction(|| program.dispatch(self, position, message, payload, &mut self.children.borrow_mut(), limits, None))
    }

    /// Evaluate the authored root tree against the current model. Child sites remain in the tree.
    pub fn view(&self, limits: &ExecLimits) -> Result<Vec<WidgetViewItem>, String> {
        self.snapshot.with_global_transaction(|| {
            live_view::decode_view(self.execute(&self.program.view, &[], limits)?)
        })
    }

    /// Compose the current root view with checked input-free child views.
    pub fn package_view(
        &self,
        description: &AgePackageDescription,
        widget_refs: &AgeWidgetRefs,
        limits: &ExecLimits,
    ) -> Result<Vec<WidgetViewItem>, String> {
        self.transaction(|| {
            if let Some(program) = &self.program.children {
                let (view, next) = program.compose(self, &self.children.borrow(), limits)?;
                self.children.replace(next);
                return Ok(view);
            }
            live_view::compose_with(description, widget_refs, self.view(limits)?, |site, _| {
                let entry = self
                    .program
                    .child_views
                    .get(&(site.module.clone(), site.node.clone()))
                    .ok_or_else(|| format!("missing checked live view for {}", site.node))?;
                live_view::decode_view(self.execute(entry, &[], limits)?)
            })
        })
    }

    /// PLAN-1134（T-02）：取走本线程刚挂起的 handler 帧，登记为一个**挂起事件**。
    ///
    /// `park_model` 记下首次挂起时已提交的模型——续跑完成时据此识别"挂起期间被
    /// 同实例其它事件改过的字段"。
    pub fn take_parked(&self, message: &str) -> Option<ParkedWidgetEvent> {
        let susp = self.parked_out.borrow_mut().take()?;
        Some(ParkedWidgetEvent {
            message: message.to_owned(),
            susp: Some(susp),
            park_model: self.owned_model(),
            started: Instant::now(),
        })
    }

    /// 模型的**深拷贝**（`global_cells()` 里的 `Rc<RecordValue>` 与活模型别名共享，
    /// 留作对照的快照必须自己持有字段）。
    fn owned_model(&self) -> Option<std::rc::Rc<ace_av_core::contract::RecordValue>> {
        match self.snapshot.global_cells().get(self.program.model_cell) {
            Some(Value::Record(record)) => Some(std::rc::Rc::new(ace_av_core::contract::RecordValue {
                ty: record.ty.clone(),
                fields: record.fields.clone(),
            })),
            _ => None,
        }
    }

    /// PLAN-1134（T-02）：推进一个挂起事件**一段**（在它自己的 Store 事务里）。
    ///
    /// - handler 再次挂起 → [`ParkedStep::Parked`]（帧放回 `parked`，事务未提交）；
    /// - handler 完成 → 只提交**本事件自己的字段增量**：挂起期间被其它事件改过、且
    ///   本事件也写了的模型字段保留并发者的值（并发者胜出），字段名经
    ///   [`ParkedStep::Done::conflicts`] 交给调用方结算终态。
    ///
    /// "本事件也写了"的判据是运行时的：续跑后的值 ≠ 挂起前的值（挂起时事务已回滚，
    /// `park_model` 即本事件开始前的模型）。
    ///
    /// 局限（具名）：写入值与挂起前相同的写入按零变更处理（并发者保留、不报
    /// `Conflict`——结果状态与冲突路径一致）；不区分"读依赖被改"的 `stale`；子实例
    /// 模型不参与合并。
    pub fn resume_parked_event(
        &self,
        parked: &mut ParkedWidgetEvent,
        limits: &ExecLimits,
        dispatch: impl FnOnce() -> Result<(), String>,
    ) -> Result<ParkedStep, String> {
        let susp = parked
            .susp
            .take()
            .ok_or_else(|| "ace.desktop.widget-parked: event is not parked".to_string())?;
        let before = self.owned_model();
        // 挂起期间被同实例其它事件改过的字段（并发者）。
        let concurrent: Vec<usize> = match (&parked.park_model, &before) {
            (Some(then), Some(now)) => (0..self.program.fields.len())
                .filter(|&i| i < then.fields.len() && i < now.fields.len())
                .filter(|&i| then.fields[i] != now.fields[i])
                .collect(),
            _ => Vec::new(),
        };
        *self.resume_in.borrow_mut() = Some(susp);
        self.parked_out.borrow_mut().take();
        let park_model = parked.park_model.clone();
        let mut conflicts: Vec<usize> = Vec::new();
        let result = self.routed_transaction(limits, || {
            // 重走该事件原本的派发入口（根/子实例）：`execute` 取到 `resume_in` 后从帧
            // 续跑，入口参数不再使用；派发自己的事务收集根效应。
            dispatch()?;
            let (Some(then), Some(now)) = (park_model.as_ref(), before.as_ref()) else {
                return Ok(());
            };
            let cells = self.snapshot.global_cells();
            let Some(Value::Record(post)) = cells.get(self.program.model_cell) else {
                return Err("ace.desktop.widget-parked: model cell is not a record".into());
            };
            // 本事件自己的写入 = 续跑后值 ≠ 挂起前值（挂起时事务已回滚，`park_model`
            // 就是本事件开始前的模型）。handler 尾声整体回写的其余字段不算写入。
            let own_write = |i: usize| i < then.fields.len() && post.fields[i] != then.fields[i];
            let mut merged = ace_av_core::contract::RecordValue {
                ty: post.ty,
                fields: post.fields.clone(),
            };
            for &index in &concurrent {
                if let Some(kept) = now.fields.get(index) {
                    if own_write(index) {
                        conflicts.push(index);
                    }
                    // 并发者胜出：本事件对这些字段零提交。
                    merged.fields[index] = kept.clone();
                }
            }
            self.snapshot.replace_global_cell(
                self.program.model_cell,
                Value::Record(std::rc::Rc::new(merged)),
            )?;
            Ok(())
        });
        match result {
            Ok(()) => Ok(ParkedStep::Done {
                conflicts: conflicts
                    .iter()
                    .map(|&index| self.program.fields[index].0.clone())
                    .collect(),
            }),
            Err(error) if error == PARKED => {
                let susp = self
                    .parked_out
                    .borrow_mut()
                    .take()
                    .ok_or_else(|| "ace.desktop.widget-parked: missing parked frame".to_string())?;
                parked.susp = Some(susp);
                Ok(ParkedStep::Parked)
            }
            Err(error) => {
                Err(error)
            }
        }
    }

    pub fn directory_reply(
        &self,
        message: &str,
        value: HostInput,
        limits: &ExecLimits,
    ) -> Result<(), String> {
        self.host_reply(FILE_LIST_BINDING, message, value, limits)
    }

    /// Deliver a typed completion from the native Todo service binding.
    pub fn todo_service_reply(
        &self,
        message: &str,
        value: HostInput,
        limits: &ExecLimits,
    ) -> Result<(), String> {
        self.host_reply(TODO_SERVICE_BINDING, message, value, limits)
    }

    fn host_reply(
        &self,
        binding: &str,
        message: &str,
        value: HostInput,
        limits: &ExecLimits,
    ) -> Result<(), String> {
        let reply = self
            .program
            .host_replies
            .get(binding)
            .filter(|reply| reply.message == message)
            .ok_or_else(|| format!("widget has no matching checked reply for {binding}"))?;
        self.transaction(|| {
            self.snapshot
                .with_host_input(&reply.entry, reply.cell, value, limits, || {
                    self.execute(&reply.entry, &[], limits)?;
                    self.children.borrow_mut().collect_root_effects(self)
                })
        })
    }

    pub fn timer_enabled(&self, index: usize, limits: &ExecLimits) -> Result<bool, String> {
        let condition = self
            .program
            .timers
            .get(index)
            .ok_or("unknown widget runtime timer")?;
        match condition {
            None => Ok(true),
            Some(name) => {
                self.snapshot
                    .with_global_transaction(|| match self.execute(name, &[], limits)? {
                        Value::Bool(enabled) => Ok(enabled),
                        _ => Err("widget timer did not return bool".into()),
                    })
            }
        }
    }

    /// PLAN-118（T-03）：模型列表字段的文本元素读面——画布场景五平行列表
    /// （`<scene>_pts/_meta/_nodes/_edges/_labels`）由宿主读回、解析成场景。
    pub fn list_field(&self, name: &str) -> Result<Option<Vec<String>>, String> {
        let cells = self.snapshot.global_cells();
        let Some(Value::Record(model)) = cells.get(self.program.model_cell) else {
            return Err("widget model cell is not initialized".into());
        };
        let Some(index) = self
            .program
            .fields
            .iter()
            .position(|(field, _)| field == name)
        else {
            return Ok(None);
        };
        let Some(Value::List(list)) = model.fields.get(index) else {
            return Ok(None);
        };
        let items = list
            .rc
            .borrow()
            .elems
            .iter()
            .map(|value| {
                live_view::text(value)
                    .map(str::to_owned)
                    .map_err(|_| format!("widget model `{name}` holds a non-text element"))
            })
            .collect::<Result<Vec<_>, _>>()?;
        Ok(Some(items))
    }

    pub fn scalar_states(&self) -> Result<Vec<(String, ComponentFieldValue)>, String> {
        let cells = self.snapshot.global_cells();
        let Some(Value::Record(model)) = cells.get(self.program.model_cell) else {
            return Err("widget model cell is not initialized".into());
        };
        if self.program.fields.len() + usize::from(self.program.outbound)
            + usize::from(self.program.focus_field.is_some())
            + usize::from(self.program.navigation_field.is_some()) != model.fields.len()
        {
            return Err("widget model cell does not match its checked field layout".into());
        }
        self.program
            .fields
            .iter()
            .zip(&model.fields)
            .filter_map(|((name, ty), value)| {
                let value = match (ty.as_str(), value) {
                    ("int" | "i32", Value::I32(value)) => ComponentFieldValue::Int(*value),
                    ("bool", Value::Bool(value)) => ComponentFieldValue::Bool(*value),
                    ("f32" | "float", Value::F32(value)) => ComponentFieldValue::F32(*value),
                    ("f64" | "double", Value::F64(value)) => ComponentFieldValue::F64(*value),
                    ("str" | "Str", Value::Str(value)) => {
                        match std::str::from_utf8(value.bytes()) {
                            Ok(text) => ComponentFieldValue::Str(text.to_owned()),
                            Err(error) => {
                                return Some(Err(format!(
                                    "widget model `{name}` is not UTF-8: {error}"
                                )))
                            }
                        }
                    }
                    ("int" | "i32" | "bool" | "f32" | "float" | "f64" | "double" | "str" | "Str", _) => {
                        return Some(Err(format!(
                            "widget model `{name}` does not have its checked scalar type"
                        )));
                    }
                    _ => return None,
                };
                Some(Ok((name.clone(), value)))
            })
            .collect()
    }

    pub fn set_root_scalars(
        &self,
        patches: &[(String, ComponentFieldValue)],
    ) -> Result<Vec<String>, String> {
        if patches.is_empty() {
            return Ok(Vec::new());
        }
        self.transaction(|| {
            let mut changed = Vec::with_capacity(patches.len());
            for (name, field_val) in patches {
                let st_name = format!("st_{name}");
                let index = self
                    .program
                    .fields
                    .iter()
                    .position(|(field, _)| field == name || field == &st_name)
                    .ok_or_else(|| format!("state field '{name}' is not available"))?;
                let value = match field_val {
                    ComponentFieldValue::Int(v) => Value::I32(*v),
                    ComponentFieldValue::Bool(v) => Value::Bool(*v),
                    ComponentFieldValue::F32(v) => Value::F32(*v),
                    ComponentFieldValue::F64(v) => Value::F64(*v),
                    ComponentFieldValue::Str(text) => {
                        Value::Str(StrHandle::detached(text.as_bytes().to_vec().into_boxed_slice()))
                    }
                };
                self.snapshot.set_record_field(
                    &self.program.mir,
                    self.program.model_cell as u32,
                    index,
                    value,
                )?;
                changed.push(name.clone());
            }
            Ok(changed)
        })
    }
}

#[derive(Clone, Copy, Debug)]
enum Entry {
    Initialize,
    Transition(Option<u32>),
    Observe,
}

fn add_host_reply_cell(mir: &mut MirModule, target: u32) -> Result<u32, String> {
    let sig = mir
        .sig_of(mir.funcs[target as usize].sig)
        .ok_or("missing host reply signature")?;
    let [_, payload] = sig.params.as_slice() else {
        return Err("widget host reply must receive exactly one record".into());
    };
    let ty = match mir.types.get(*payload as usize) {
        Some(MirType::Record(_)) => *payload,
        Some(MirType::RecordView(layout)) => mir.intern_type(MirType::Record(layout.clone())),
        _ => return Err("widget host reply must receive a record".into()),
    };
    let cell = mir.globals.len() as u32;
    mir.globals.push(MirGlobal {
        name: format!("{AGE_PACKAGE_HIDDEN_PREFIX}host_reply_{cell}"),
        ty,
        mutable: false,
    });
    Ok(cell)
}

fn find_function(mir: &MirModule, name: &str) -> Result<u32, String> {
    mir.funcs
        .iter()
        .position(|function| function.name == name)
        .map(|index| index as u32)
        .ok_or_else(|| format!("missing lowered widget entry {name:?}"))
}

fn add_entry(mir: &mut MirModule, target: u32, cell: u32, kind: Entry) -> Result<String, String> {
    let function = &mir.funcs[target as usize];
    let signature = mir
        .sig_of(function.sig)
        .ok_or("missing checked widget signature")?
        .clone();
    let model = mir.globals[cell as usize].ty;
    let receives_model = signature.params.first().is_some_and(|&ty| {
        ty == model
            || matches!(
                (mir.types.get(model as usize), mir.types.get(ty as usize)),
                (Some(MirType::Record(owned)), Some(MirType::RecordView(view))) if owned == view
            )
    });
    let (inputs, output) = match kind {
        Entry::Initialize if signature.params.is_empty() && signature.result == model => (vec![], Some(cell)),
        Entry::Transition(None) if receives_model && signature.result == model => {
            (vec![cell], Some(cell))
        }
        Entry::Transition(Some(input))
            if receives_model && signature.result == model && signature.params.len() == 2 =>
        {
            (vec![cell, input], Some(cell))
        }
        Entry::Observe if receives_model && signature.params.len() == 1 => (vec![cell], None),
        _ => {
            return Err(format!(
                "invalid checked widget {kind:?} signature in {}",
                function.name
            ))
        }
    };
    add_cell_call(mir, target, &inputs, output)
}

fn add_cell_call(
    mir: &mut MirModule,
    target: u32,
    inputs: &[u32],
    output: Option<u32>,
) -> Result<String, String> {
    let name = format!(
        "d_{AGE_PACKAGE_HIDDEN_PREFIX}session_entry_{}",
        mir.funcs.len()
    );
    add_cell_call_named(mir, target, inputs, output, name)
}

pub(super) fn add_cell_call_named(
    mir: &mut MirModule,
    target: u32,
    inputs: &[u32],
    output: Option<u32>,
    name: String,
) -> Result<String, String> {
    let function = &mir.funcs[target as usize];
    let signature = mir.sig_of(function.sig).ok_or("missing checked widget signature")?.clone();
    let args = signature.params.get(inputs.len()..).ok_or("missing checked widget inputs")?;
    let owner = function.owner.clone();
    let source_snapshot = function.source_snapshot;
    if let Some(cell) = output {
        let cell_ty = mir.globals[cell as usize].ty;
        if cell_ty != signature.result {
            return Err(format!(
                "checked widget result does not match its cell in {} (cell={:?}, result={:?})",
                function.name,
                mir.types.get(cell_ty as usize),
                mir.types.get(signature.result as usize),
            ));
        }
    }
    let params = args
        .iter()
        .map(|&ty| {
            if matches!(mir.types.get(ty as usize), Some(MirType::Str)) {
                mir.intern_type(MirType::StrView)
            } else {
                ty
            }
        })
        .collect::<Vec<_>>();
    let mut slots = params
        .iter()
        .map(|ty| MirSlot {
            kind: SlotKind::Param,
            ty: *ty,
            name: None,
        })
        .collect::<Vec<_>>();
    let mut instrs = Vec::new();
    let mut operands = Vec::new();
    for &global in inputs {
        let dst = slots.len() as u32;
        slots.push(MirSlot {
            kind: SlotKind::Temp,
            ty: mir.globals[global as usize].ty,
            name: None,
        });
        instrs.push(MirInstr::GlobalGet { dst, global });
        operands.push(dst);
    }
    for (slot, (&external, &internal)) in params.iter().zip(args).enumerate() {
        if internal == external {
            operands.push(slot as u32);
        } else {
            let dst = slots.len() as u32;
            slots.push(MirSlot {
                kind: SlotKind::Temp,
                ty: internal,
                name: None,
            });
            instrs.push(MirInstr::StrToOwned {
                dst,
                view: slot as u32,
            });
            operands.push(dst);
        }
    }
    let dst = slots.len() as u32;
    slots.push(MirSlot {
        kind: SlotKind::Temp,
        ty: signature.result,
        name: None,
    });
    instrs.push(MirInstr::Call {
        dst,
        callee: CalleeRef::Func(target),
        args: operands,
    });
    let (result, returned) = if let Some(global) = output {
        let result = mir.intern_type(MirType::I32);
        let ack = slots.len() as u32;
        slots.push(MirSlot {
            kind: SlotKind::Temp,
            ty: result,
            name: None,
        });
        instrs.push(MirInstr::GlobalSet {
            dst: ack,
            global,
            src: dst,
        });
        (result, ack)
    } else {
        (signature.result, dst)
    };
    let sig = mir.intern_type(MirType::Fn(FnSig { params, result }));
    mir.funcs.push(MirFunction {
        owner,
        name: name.clone(),
        sig,
        slots,
        entry: 0,
        source_snapshot,
        spans: Vec::new(),
        env: None,
        blocks: vec![MirBlock {
            instrs,
            term: Terminator::Return { value: returned },
        }],
    });
    Ok(name)
}

/// PLAN-110（Q8）：合成「记录载荷入口」——字段按声明序以入口合法形参
/// （文本=借用 `str` 视图、其余标量）传入，在受检代码里构造记录并调用该
/// handler 的会话入口。宿主因此能以记录载荷派发消息（SSE 事件的
/// `NewMessage(Message)`、`Typing(TypingEvent)`）。
fn add_payload_ctor(
    mir: &mut MirModule,
    entry: usize,
    record_ty: u32,
    params: &[u32],
    owned_text: &[bool],
    str_ty: u32,
    result: u32,
) -> Result<String, String> {
    let name = format!("d_{AGE_PACKAGE_HIDDEN_PREFIX}session_payload_{}", mir.funcs.len());
    let mut slots: Vec<MirSlot> = params
        .iter()
        .map(|&ty| MirSlot { kind: SlotKind::Param, ty, name: None })
        .collect();
    let mut operands = Vec::with_capacity(params.len());
    let mut instrs = Vec::new();
    for (index, (&ty, &owned)) in params.iter().zip(owned_text).enumerate() {
        let source = index as u32;
        if owned {
            let dst = slots.len() as u32;
            slots.push(MirSlot { kind: SlotKind::Temp, ty: str_ty, name: None });
            instrs.push(MirInstr::StrToOwned { dst, view: source });
            operands.push(dst);
        } else {
            operands.push(source);
        }
    }
    let record = slots.len() as u32;
    slots.push(MirSlot { kind: SlotKind::Temp, ty: record_ty, name: None });
    instrs.push(MirInstr::Aggregate { dst: record, record_ty, operands });
    let output = slots.len() as u32;
    slots.push(MirSlot { kind: SlotKind::Temp, ty: result, name: None });
    instrs.push(MirInstr::Call {
        callee: CalleeRef::Func(entry as u32),
        dst: output,
        args: vec![record],
    });
    let sig = mir.intern_type(MirType::Fn(FnSig { params: params.to_vec(), result }));
    mir.funcs.push(MirFunction {
        owner: mir.owner.clone(),
        name: name.clone(),
        sig,
        slots,
        entry: 0,
        source_snapshot: 0,
        spans: Vec::new(),
        env: None,
        blocks: vec![MirBlock { instrs, term: Terminator::Return { value: output } }],
    });
    Ok(name)
}

/// PLAN-110：模型单元里的文本字段（字段名, 声明序号）。
fn model_text_fields(mir: &MirModule, cell: u32) -> Vec<(String, u16)> {
    let MirType::Record(layout) = &mir.types[mir.globals[cell as usize].ty as usize] else {
        return Vec::new();
    };
    layout
        .fields
        .iter()
        .enumerate()
        .filter(|(_, field)| mir.types[field.ty as usize] == MirType::Str)
        .filter_map(|(index, field)| Some((field.name.clone(), u16::try_from(index).ok()?)))
        .collect()
}

/// PLAN-110：合成「写模型文本字段」的受检入口，与 [`add_scalar_setter`] 同形。
fn add_model_text_setter(mir: &mut MirModule, cell: u32, field: u16) -> Result<String, String> {
    let name = format!("d_{AGE_PACKAGE_HIDDEN_PREFIX}session_input_{}", mir.funcs.len());
    let view = mir.intern_type(MirType::StrView);
    let result = mir.intern_type(MirType::I32);
    let mut slots = vec![
        MirSlot { kind: SlotKind::Param, ty: view, name: None },
        MirSlot { kind: SlotKind::Temp, ty: mir.intern_type(MirType::Str), name: None },
    ];
    let record = slots.len() as u32;
    slots.push(MirSlot { kind: SlotKind::Temp, ty: mir.globals[cell as usize].ty, name: None });
    let output = slots.len() as u32;
    slots.push(MirSlot { kind: SlotKind::Temp, ty: result, name: None });
    let instrs = vec![
        MirInstr::StrToOwned { dst: 1, view: 0 },
        MirInstr::GlobalGet { dst: record, global: cell },
        MirInstr::FieldSet { root: record, path: vec![field], value: 1 },
        MirInstr::GlobalSet { dst: output, global: cell, src: record },
    ];
    let sig = mir.intern_type(MirType::Fn(FnSig { params: vec![view], result }));
    mir.funcs.push(MirFunction {
        owner: mir.owner.clone(),
        name: name.clone(),
        sig,
        slots,
        entry: 0,
        source_snapshot: 0,
        spans: Vec::new(),
        env: None,
        blocks: vec![MirBlock { instrs, term: Terminator::Return { value: output } }],
    });
    Ok(name)
}

fn add_scalar_setter(mir: &mut MirModule, cell: u32) -> Result<(String, &'static str), String> {
    let ty = mir.globals[cell as usize].ty;
    let (param, spelling) = match mir.types[ty as usize] {
        MirType::Str => (mir.intern_type(MirType::StrView), "str"),
        MirType::I32 => (ty, "i32"),
        MirType::Bool => (ty, "bool"),
        _ => return Err("ace.desktop.widget-runtime-inputs: scoped property requires a scalar".into()),
    };
    let name = format!("d_{AGE_PACKAGE_HIDDEN_PREFIX}session_entry_{}", mir.funcs.len());
    let mut slots = vec![MirSlot { kind: SlotKind::Param, ty: param, name: None }];
    let mut instrs = Vec::new();
    let source = if ty == param {
        0
    } else {
        slots.push(MirSlot { kind: SlotKind::Temp, ty, name: None });
        instrs.push(MirInstr::StrToOwned { dst: 1, view: 0 });
        1
    };
    let result = mir.intern_type(MirType::I32);
    let output = slots.len() as u32;
    slots.push(MirSlot { kind: SlotKind::Temp, ty: result, name: None });
    instrs.push(MirInstr::GlobalSet { dst: output, global: cell, src: source });
    let sig = mir.intern_type(MirType::Fn(FnSig { params: vec![param], result }));
    mir.funcs.push(MirFunction {
        owner: mir.owner.clone(),
        name: name.clone(),
        sig,
        slots,
        entry: 0,
        source_snapshot: 0,
        spans: Vec::new(),
        env: None,
        blocks: vec![MirBlock { instrs, term: Terminator::Return { value: output } }],
    });
    Ok((name, spelling))
}

#[cfg(test)]
mod tests {
    use super::*;
    use ace_core::source::age_h0::LegacyWidgetAlias;
    use ace_core::source::age_package::compile_age_package_widget_runtime;
    use ace_core::source::packages::{PackageModuleInput, PACKAGES_CAPABILITY};

    /// PLAN-116（U05 020 真语料）：`Init` 里就读后端（`store.Load()` → `Http.get_json`）。
    /// 打开会话时 `Init` 在 `open` 内部派发，宿主无法在它之前装 worker——带 worker 的
    /// 打开入口让初始化与 `Init` 都在 worker 作用域内执行；没有 worker 时照旧 fail-closed。
    #[test]
    fn init_can_wait_for_an_http_reply_when_the_host_opens_with_a_worker() {
        use ace_av_core::http_client::{HttpFailure, HttpProvider};
        let input = PackageModuleInput {
            package: "app".into(),
            version: "1.0.0".into(),
            id: "main".into(),
            source: r#"
widget App {
    msg { Init }
    model {
        var rows []str = []
        var count int = -1
    }
    on {
        .Init -> {
            try {
                let data = Http.get_json("/api/scan")
                .rows = data.entries ?? []
                .count = .rows.len()
            } catch {
                .count = -2
            }
        }
    }
    view { text .count {} }
}
"#
            .into(),
            provider: None,
        };
        let compiled = compile_age_package_widget_runtime(
            std::slice::from_ref(&input),
            "app::main",
            LegacyWidgetAlias::Accept,
            &[PACKAGES_CAPABILITY.into()],
        )
        .unwrap();
        let program = WidgetProgram::prepare(&compiled, "app::main").unwrap();
        let limits = ExecLimits::default();
        // 没有 worker：照旧 fail-closed（不会把缺 provider 当成成功）。
        let error = program.open(1, &limits).err().expect("Init needs a provider");
        assert!(error.contains("no http provider installed"), "{error}");

        #[derive(Default)]
        struct Provider {
            polls: usize,
        }
        impl HttpProvider for Provider {
            fn http_start(&mut self, _: &str, _: &str, _: Option<&str>) -> u64 {
                self.polls = 0;
                1
            }
            fn http_poll(&mut self, _: u64) -> Option<Result<String, HttpFailure>> {
                self.polls += 1;
                (self.polls > 2).then(|| Ok(r#"{"entries":[1,2,3]}"#.into()))
            }
        }
        let provider = Arc::new(Mutex::new(Provider::default()));
        let session = program
            .open_with_http_worker(2, 0, &limits, provider.clone(), Duration::from_secs(1))
            .unwrap();
        let view = session.package_view(&compiled.description, &compiled.widget_refs, &limits).unwrap();
        let view = format!("{view:?}");
        assert!(view.contains("3"), "{view}");
        assert!(provider.lock().unwrap().polls > 2, "the Init call waited for the reply");
    }

    #[test]
    fn imported_store_is_shared_by_root_and_child_only_within_one_mount() {
        let unit = |id: &str, source: &str| PackageModuleInput {
            package: "app".into(),
            version: "1.0.0".into(),
            id: id.into(),
            source: source.into(),
            provider: None,
        };
        let inputs = [
            unit("app", r#"
use counter_store: CounterStore
use child: Child
widget App {
    msg { Increment }
    model { var draft int = 0 }
    on { .Increment -> { store.Increment() } }
    view {
        col {
            text f"root ${.store.count}" {}
            Child()
        }
    }
}
"#),
            unit("child", r#"
use counter_store: CounterStore
widget Child {
    msg { Increment }
    model { var draft int = 0 }
    on {
        .Increment -> {
            .draft += 1
            store.Increment()
        }
    }
    view { text f"child ${.store.count} draft ${.draft}" {} }
}
"#),
            unit("counter_store", r#"
store CounterStore {
    model { var count int = 0 }
    msg { Increment }
    on { .Increment -> { .count += 1 } }
}
"#),
        ];
        let compiled = compile_age_package_widget_runtime(
            &inputs, "app::app", LegacyWidgetAlias::Accept, &[PACKAGES_CAPABILITY.into()],
        ).unwrap();
        let program = WidgetProgram::prepare(&compiled, "app::app").unwrap();
        let limits = ExecLimits::default();
        let first = program.open(1, &limits).unwrap();
        let second = program.open(2, &limits).unwrap();
        let view = |session: &WidgetSession| {
            let view = session.package_view(&compiled.description, &compiled.widget_refs, &limits).unwrap();
            format!("{view:?}")
        };
        first.dispatch("Increment", &[], &limits).unwrap();
        let from_root = view(&first);
        assert!(from_root.contains("root 1") && from_root.contains("child 1 draft 0"), "{from_root}");
        first.dispatch_child(&[0, 1], "Increment", &[], &limits).unwrap();
        let from_child = view(&first);
        assert!(from_child.contains("root 2") && from_child.contains("child 2 draft 1"), "{from_child}");
        let separate = view(&second);
        assert!(separate.contains("root 0") && separate.contains("child 0 draft 0"), "{separate}");
    }

    /// PLAN-120（FileDialog 可行性探针）：宿主必须能对已挂载子件的 model
    /// 做"读命令 → 写回视图/事件"的回合。这里用与 FileDialog 同形的子件
    /// 夹具钉住四件事：`child_instances` 按渲染位置找到实例；`child_scalars`
    /// 读回子件 handler 写下的命令；`set_child_scalar` 写回的字段在下一次
    /// 子件 Tick 被消费；子件 outbound 事件到达父件 handler。
    #[test]
    fn a_host_can_read_and_write_a_mounted_child_model_field() {
        let input = |package: &str, id: &str, source: &str| PackageModuleInput {
            package: package.into(),
            version: "1.0.0".into(),
            id: id.into(),
            source: source.into(),
            provider: None,
        };
        let parent = r#"
widget App {
    use { package: picker from "./picker" }
    msg { Accepted(str) }
    model { var seen str = "" }
    on { .Accepted(payload) -> { .seen = payload } }
    view {
        col {
            file-picker () {}
            text f"seen ${.seen}" {}
        }
    }
}
"#;
        let child = r#"
widget FilePicker {
    model {
        var interval int = 50
        var command str = ""
        var active bool = false
    }
    msg { Tick, Arm }
    on {
        .Arm -> { .command = "open" }
        .Tick -> { .active = .command == "confirm" }
    }
    view { text f"cmd ${.command}" {} }
}
"#;
        let compiled = compile_age_package_widget_runtime(
            &[input("app", "app", parent), input("picker", "picker", child)],
            "app::app",
            LegacyWidgetAlias::Accept,
            &[PACKAGES_CAPABILITY.into()],
        )
        .unwrap_or_else(|diagnostics| panic!("the probe fixture must compile: {diagnostics:?}"));
        let program = WidgetProgram::prepare(&compiled, "app::app").unwrap();
        let limits = ExecLimits::default();
        let session = program.open(1, &limits).unwrap();
        session
            .package_view(&compiled.description, &compiled.widget_refs, &limits)
            .unwrap();
        let instances = session.child_instances();
        assert_eq!(instances.len(), 1, "{instances:?}");
        let picker = &instances[0];
        assert_eq!(picker.component, "FilePicker");
        let position = picker.position.clone();
        // 1) 子件自己的 handler 写下命令，宿主读回。
        session.dispatch_child(&position, "Arm", &[], &limits).unwrap();
        let command = session
            .child_scalars(&position)
            .unwrap()
            .into_iter()
            .find(|(name, _)| name == "command")
            .expect("the child model exposes its command");
        assert_eq!(command.1, ComponentFieldValue::Str("open".into()));
        // 2) 宿主写回与声明同型的字段；写回值可读回，并进入组合视图。
        session
            .set_child_scalar(&position, "command", ComponentFieldValue::Str("confirm".into()))
            .unwrap();
        let fields = session.child_scalars(&position).unwrap();
        assert_eq!(
            fields
                .iter()
                .find(|(name, _)| name == "command")
                .expect("the host-written field stays readable")
                .1,
            ComponentFieldValue::Str("confirm".into()),
        );
        let view = format!(
            "{:?}",
            session
                .package_view(&compiled.description, &compiled.widget_refs, &limits)
                .unwrap()
        );
        assert!(view.contains("cmd confirm"), "{view}");
        // 3) 子件下一次 Tick 消费宿主写回的字段。
        session.dispatch_child(&position, "Tick", &[], &limits).unwrap();
        let active = session
            .child_scalars(&position)
            .unwrap()
            .into_iter()
            .find(|(name, _)| name == "active")
            .expect("the child model exposes its active flag");
        assert_eq!(active.1, ComponentFieldValue::Bool(true));
        // 4) 未声明字段具名拒绝，不写坏模型。
        let refused = session
            .set_child_scalar(&position, "missing", ComponentFieldValue::Str("x".into()))
            .unwrap_err();
        assert!(refused.contains("unknown child field"), "{refused}");
        // 5) 错误类型具名拒绝（`command` 是 str，写 bool 不生效）。
        let refused = session
            .set_child_scalar(&position, "command", ComponentFieldValue::Bool(true))
            .unwrap_err();
        assert!(refused.contains("not the written scalar kind"), "{refused}");
        let command = session
            .child_scalars(&position)
            .unwrap()
            .into_iter()
            .find(|(name, _)| name == "command")
            .unwrap();
        assert_eq!(command.1, ComponentFieldValue::Str("confirm".into()));
    }

    /// PLAN-116（U05 020/030 真语料）：store 单元内的**限定自调用**
    /// `PlayerStore.SelectIndex(0)`，经消费方的 `store.Load()` 展开后必须真的执行。
    /// 此前只有 `store.<Msg>(…)` 一种拼写被识别：限定形原样留在调用方 handler 里，
    /// 该 handler 一直带 `body_foreign`，live 运行时因此拒为它铸过渡函数。
    #[test]
    fn qualified_store_self_call_runs_through_the_live_transition() {
        let store = r#"
store PlayerStore {
    model {
        var count int = 0
        var index int = -1
    }
    msg { SelectIndex(int) }
    on {
        .Load -> {
            .count = .count + 1
            if .count > 0 {
                PlayerStore.SelectIndex(.count - 1)
            }
        }
        .SelectIndex(i int) -> {
            .index = i
        }
    }
}
"#;
        for (name, call) in [
            ("store.Load()", "store.Load()"),
            ("PlayerStore.Load()", "PlayerStore.Load()"),
        ] {
            let input = |id: &str, source: &str| PackageModuleInput {
                package: "app".into(),
                version: "1.0.0".into(),
                id: id.into(),
                source: source.into(),
                provider: None,
            };
            let app = format!(
                "use player_store: PlayerStore\n\
                 widget App {{\n\
                 \x20   msg {{ Init }}\n\
                 \x20   model {{ var draft int = 0 }}\n\
                 \x20   on {{ .Init -> {{ {call} }} }}\n\
                 \x20   view {{ text f\"count ${{.store.count}} index ${{.store.index}}\" {{}} }}\n\
                 }}\n"
            );
            let compiled = compile_age_package_widget_runtime(
                &[input("main", &app), input("player_store", store)],
                "app::main",
                LegacyWidgetAlias::Accept,
                &[PACKAGES_CAPABILITY.into()],
            )
            .unwrap_or_else(|diagnostics| panic!("{name}: the live runtime must compile: {diagnostics:?}"));
            let program = WidgetProgram::prepare(&compiled, "app::main").unwrap();
            let limits = ExecLimits::default();
            // 打开即派发 `Init`；`Load` 体里的限定自调用必须随之执行，实参里的
            // store 字段引用（`.count`）也要落到内联后的字段上。
            let session = program.open(1, &limits).unwrap();
            let view = session.package_view(&compiled.description, &compiled.widget_refs, &limits).unwrap();
            let view = format!("{view:?}");
            assert!(view.contains("count 1 index 0"), "{name}: {view}");
        }
    }

    /// PLAN-116（R-03b 回归）：声明的子 widget 可以用**小写别名**引用
    /// （`collection-picker` → `widget CollectionPicker`）。别名元素上的 `$event` 是
    /// 子 widget 事件，载荷必须照常送到父消息。此前按"标签首字母小写"把宿主元素与
    /// 子 widget 分界，别名元素被误当成宿主元素，载荷被丢掉。
    #[test]
    fn a_kebab_alias_of_a_declared_child_still_passes_its_event_payload() {
        let input = |package: &str, id: &str, source: &str| PackageModuleInput {
            package: package.into(),
            version: "1.0.0".into(),
            id: id.into(),
            source: source.into(),
            provider: None,
        };
        let parent = r#"
widget App {
    use { package: official from "./official" }
    msg { Selected(str) }
    model { var selected str = "" }
    on { .Selected(payload) -> { .selected = payload } }
    view {
        col {
            collection-picker (onselectionRequested: .Selected($event)) {}
            text f"Selected: ${.selected}" {}
        }
    }
}
"#;
        let child = r#"
widget CollectionPicker {
    msg { "selectionRequested"(str) }
    view { button "Select" { onclick: .selectionRequested("docs/计划") } }
}
"#;
        let compiled = compile_age_package_widget_runtime(
            &[input("app", "main", parent), input("official", "collection", child)],
            "app::main",
            LegacyWidgetAlias::Accept,
            &[PACKAGES_CAPABILITY.into()],
        )
        .unwrap_or_else(|diagnostics| panic!("the live runtime must compile: {diagnostics:?}"));
        // 该别名元素是子 widget 站点：父视图引用了它，事件带着载荷接到父消息上。
        let site = compiled
            .widget_refs
            .values()
            .flatten()
            .find(|site| site.node == "CollectionPicker")
            .unwrap_or_else(|| panic!("the alias names the declared child: {:?}", compiled.widget_refs));
        assert!(
            site.events.iter().any(|event| event.name == "selectionRequested" && event.target == "Selected"),
            "the child event reaches the parent message: {:?}",
            site.events
        );
    }

    /// PLAN-116（U05 020 真语料 `ToggleLike`）：hook 局部量 `var kept []str = []` 与同拼写的
    /// model 字段必须同一种元素型。model 字段按既有规则是包面动态缺省（`List(Dyn)`）；
    /// 局部量此前却是 `List<Str>`——把循环变量 push 进去时 MIR 校验拒
    /// （`mir.list-type: list-push value != element type`），整个 live 包装载失败。
    #[test]
    fn a_hook_local_list_shares_the_dynamic_element_type_of_the_same_spelling() {
        let input = |id: &str, source: &str| PackageModuleInput {
            package: "app".into(),
            version: "1.0.0".into(),
            id: id.into(),
            source: source.into(),
            provider: None,
        };
        let app = r#"
widget App {
    msg { Init }
    model {
        var ids []str = []
        var count int = 0
    }
    on {
        .Init -> {
            .ids = []
            .ids.push("a")
            .ids.push("b")
            var kept []str = []
            for id in .ids {
                kept.push(id)
            }
            .count = kept.len()
        }
    }
    view { text .count {} }
}
"#;
        let compiled = compile_age_package_widget_runtime(
            &[input("main", app)],
            "app::main",
            LegacyWidgetAlias::Accept,
            &[PACKAGES_CAPABILITY.into()],
        )
        .unwrap_or_else(|diagnostics| panic!("the live runtime must compile: {diagnostics:?}"));
        let program = WidgetProgram::prepare(&compiled, "app::main")
            .unwrap_or_else(|error| panic!("the widget runtime MIR must verify: {error}"));
        let limits = ExecLimits::default();
        let session = program.open(1, &limits).unwrap();
        let view = session.package_view(&compiled.description, &compiled.widget_refs, &limits).unwrap();
        let view = format!("{view:?}");
        assert!(view.contains("2"), "{view}");
    }

    #[test]
    fn package_empty_integer_lists_retain_their_element_annotation() {
        let source = r#"
widget App {
    msg { Init }
    model {
        var numbers []int = []
        var total int = 0
    }
    on {
        .Init -> {
            .numbers.push(7)
            var kept []int = []
            kept.push(9)
            .total = .numbers.get(0) + kept.get(0)
        }
    }
    view { text .total {} }
}
"#;
        let prepare = |source: &str| {
            let compiled = compile_age_package_widget_runtime(
                &[PackageModuleInput {
                    package: "app".into(),
                    version: "1.0.0".into(),
                    id: "main".into(),
                    source: source.into(),
                    provider: None,
                }],
                "app::main",
                LegacyWidgetAlias::Accept,
                &[PACKAGES_CAPABILITY.into()],
            )
            .map_err(|diagnostics| format!("{diagnostics:?}"))?;
            WidgetProgram::prepare(&compiled, "app::main")
        };
        let limits = ExecLimits::default();
        let session = prepare(source).unwrap().open(1, &limits).unwrap();
        assert_eq!(
            session.view(&limits).unwrap(),
            [WidgetViewItem::Text("16".into())],
        );
        for value in ["push(7)", "push(9)"] {
            let invalid = source.replace(value, "push(\"not an integer\")");
            let diagnostic = prepare(&invalid).err().expect("a text element was accepted");
            assert!(diagnostic.contains("source.type-mismatch"), "{diagnostic}");
            assert!(diagnostic.contains("expected i32, found str"), "{diagnostic}");
        }
    }

    /// 负控：接收者不是本 store 的名字时，调用语句原样保留——handler 仍属域外体，
    /// live 运行时具名拒，不把未知调用静默吞掉。
    #[test]
    fn a_call_on_another_receiver_stays_outside_the_checked_domain() {
        let input = |id: &str, source: &str| PackageModuleInput {
            package: "app".into(),
            version: "1.0.0".into(),
            id: id.into(),
            source: source.into(),
            provider: None,
        };
        let app = r#"
use player_store: PlayerStore
widget App {
    msg { Init }
    model { var draft int = 0 }
    on { .Init -> { OtherStore.Load() } }
    view { text "x" {} }
}
"#;
        let refused = compile_age_package_widget_runtime(
            &[input("main", app), input("player_store", "store PlayerStore {\n    model { var count int = 0 }\n    msg { Load }\n    on { .Load -> { .count = .count + 1 } }\n}\n")],
            "app::main",
            LegacyWidgetAlias::Accept,
            &[PACKAGES_CAPABILITY.into()],
        )
        .err()
        .expect("a call on an unknown receiver must stay refused");
        assert!(
            refused.iter().any(|d| d.code == "source.age.widget-runtime-handler"
                && d.message.contains("handler `Init`")),
            "{refused:?}"
        );
    }

    #[test]
    fn todo_host_reply_matches_its_checked_channel_and_mount() {
        let input = PackageModuleInput {
            package: "app".into(),
            version: "1.0.0".into(),
            id: "app".into(),
            source: r#"
type TodoRow {
    id int
    text str
    done bool
}
type TodoCompletion { rows List<TodoRow> }
widget App {
    msg { TodoFinished(TodoCompletion) }
    bind { "service:todo" -> .TodoFinished }
    model { var count int = 0 }
    on { .TodoFinished(result TodoCompletion) -> { .count = result.rows.len() } }
    view { text .count {} }
}
"#.into(),
            provider: None,
        };
        let compiled = compile_age_package_widget_runtime(
            &[input],
            "app::app",
            LegacyWidgetAlias::Accept,
            &[PACKAGES_CAPABILITY.into()],
        )
        .unwrap();
        let program = WidgetProgram::prepare(&compiled, "app::app").unwrap();
        let limits = ExecLimits::default();
        let first = program.open(1, &limits).unwrap();
        let second = program.open(2, &limits).unwrap();
        let count = |session: &WidgetSession| session.scalar_states().unwrap()[0].1.clone();
        let reply = || HostInput::Record(vec![(
            "rows".into(),
            HostInput::List(vec![HostInput::Record(vec![
                ("id".into(), HostInput::I32(4)),
                ("text".into(), HostInput::Text("完成 🌱".into())),
                ("done".into(), HostInput::Bool(false)),
            ])]),
        )]);
        assert!(first.dispatch("TodoFinished", &[], &limits).is_err());
        assert!(first.directory_reply("TodoFinished", reply(), &limits).is_err());
        assert!(first.todo_service_reply("WrongHandler", reply(), &limits).is_err());
        assert!(first
            .todo_service_reply("TodoFinished", HostInput::Bool(true), &limits)
            .is_err());
        assert_eq!(count(&first), ComponentFieldValue::Int(0));
        first.todo_service_reply("TodoFinished", reply(), &limits).unwrap();
        assert_eq!(count(&first), ComponentFieldValue::Int(1));
        assert_eq!(count(&second), ComponentFieldValue::Int(0));
    }

    #[test]
    fn live_widget_sessions_keep_current_models_and_refuse_invalid_transitions() {
        let source = r#"type Row { name str }
type DirEntry {
    size u64
    mtime i64
}
type DirListing {
    ok bool
    entries List<DirEntry>
}
widget Browser {
    msg { Init, Tick, Pick(str), Divide(int), DirectoryListed(DirListing) }
    bind { "file:list" -> .DirectoryListed }
    model {
        var count int = 0
        var selected str = ""
        var items List<Row> = [Row { name: "资料" }]
    }
    on {
        .Init -> { .count += 1 }
        .Tick -> { .count += 1 }
        .Pick(name str) -> { .selected = name }
        .Divide(divisor int) -> { .count = .count / divisor }
        .DirectoryListed(listing DirListing) -> {
            if listing.ok && listing.entries.len() > 0 {
                if listing.entries[0].size == 18446744073709551615u64 && listing.entries[0].mtime == (-9223372036854775807i64 - 1i64) {
                    .selected = "wide fields retained"
                }
            }
        }
    }
    timer { Tick (every_ms: 250, when: .count < 2) }
    view {
        text f"count ${.count} ${.selected}" {}
        for row in .items { text row.name {} }
    }
}
"#;
        let input = PackageModuleInput {
            package: "app".into(),
            version: "1.0.0".into(),
            id: "app".into(),
            source: source.into(),
            provider: None,
        };
        let compiled = compile_age_package_widget_runtime(
            &[input],
            "app::app",
            LegacyWidgetAlias::Accept,
            &[PACKAGES_CAPABILITY.into()],
        )
        .expect("checked widget package");
        let program =
            WidgetProgram::prepare(&compiled, "app::app").expect("admit verified widget entries");
        let limits = ExecLimits::default();
        let first = program.open(1, &limits).expect("initialize first mount");
        let second = program.open(2, &limits).expect("initialize second mount");
        assert!(first.timer_enabled(0, &limits).unwrap());
        let states = first.scalar_states().unwrap();
        assert!(first
            .dispatch("Pick", &[ComponentFieldValue::Bool(true)], &limits)
            .is_err());
        assert!(first
            .dispatch("Divide", &[ComponentFieldValue::Int(0)], &limits)
            .is_err());
        assert_eq!(first.scalar_states().unwrap(), states);
        let reply = |size| {
            HostInput::Record(vec![
                (
                    "entries".into(),
                    HostInput::List(vec![HostInput::Record(vec![
                        ("size".into(), size),
                        ("mtime".into(), HostInput::I64(i64::MIN)),
                    ])]),
                ),
                ("ok".into(), HostInput::Bool(true)),
            ])
        };
        assert!(first.dispatch("DirectoryListed", &[], &limits).is_err());
        assert!(first
            .directory_reply("DirectoryListed", reply(HostInput::I64(-1)), &limits)
            .unwrap_err()
            .contains("checked field type"));
        let small = ExecLimits {
            max_slot_bytes: 1,
            ..Default::default()
        };
        assert!(first
            .directory_reply("DirectoryListed", reply(HostInput::U64(u64::MAX)), &small)
            .unwrap_err()
            .contains("size budget"));
        assert_eq!(first.scalar_states().unwrap(), states);
        first
            .directory_reply("DirectoryListed", reply(HostInput::U64(u64::MAX)), &limits)
            .unwrap();
        assert!(first.scalar_states().unwrap().contains(&(
            "selected".into(),
            ComponentFieldValue::Str("wide fields retained".into()),
        )));
        for _ in 0..128 {
            first.dispatch("Tick", &[], &limits).unwrap();
        }
        first
            .dispatch("Pick", &[ComponentFieldValue::Str("目录".into())], &limits)
            .unwrap();
        assert!(!first.timer_enabled(0, &limits).unwrap());
        assert!(second.timer_enabled(0, &limits).unwrap());
        assert_eq!(second.scalar_states().unwrap(), states);
        let view = format!("{:?}", first.view(&limits).unwrap());
        assert!(view.contains("count 129 目录"), "{view}");
        assert!(view.contains("资料"), "{view}");
    }

    #[test]
    fn plan1445_legacy_interval_tick_not_gated_by_running_when_booted_present() {
        let with_booted = r#"
widget ExplorerLike {
    model {
        var interval int = 250
        var running bool = false
        var booted bool = false
        var tick_count int = 0
    }
    msg {
        Tick
    }
    on {
        .Tick -> {
            .tick_count = .tick_count + 1
            if !.booted && .tick_count > 3 {
                .booted = true
            }
        }
    }
    view {
        text f"${.tick_count}" {}
    }
}
"#;
        let without_booted = r#"
widget PlainTick {
    model {
        var interval int = 250
        var running bool = false
        var tick_count int = 0
    }
    msg {
        Tick
    }
    on {
        .Tick -> {
            .tick_count = .tick_count + 1
        }
    }
    view {
        text f"${.tick_count}" {}
    }
}
"#;
        let limits = ExecLimits::default();
        let compile_open = |source: &str| {
            let input = PackageModuleInput {
                package: "app".into(),
                version: "1.0.0".into(),
                id: "app".into(),
                source: source.into(),
                provider: None,
            };
            let compiled = compile_age_package_widget_runtime(
                &[input],
                "app::app",
                LegacyWidgetAlias::Accept,
                &[PACKAGES_CAPABILITY.into()],
            )
            .expect("checked widget package");
            let program = WidgetProgram::prepare(&compiled, "app::app")
                .expect("admit verified widget entries");
            program.open(1, &limits).expect("initialize mount")
        };

        let booted_session = compile_open(with_booted);
        assert!(
            booted_session.timer_enabled(0, &limits).unwrap(),
            "legacy interval Tick must not be gated by `running` when `booted: bool` exists"
        );
        let plain_session = compile_open(without_booted);
        assert!(
            !plain_session.timer_enabled(0, &limits).unwrap(),
            "legacy interval Tick without `booted` must remain gated by `running`"
        );
    }

    /// PLAN-110（017 真窗反例）：`input (value: .field)` 的键入先回写绑定字段，
    /// 子→父的根转发跨 compose 存活；无绑定时字段保持原值（反例对照）。
    #[test]
    fn plan110_typed_input_writes_the_bound_field_and_forwards_survive_compose() {
        let unit = |id: &str, source: &str| PackageModuleInput {
            package: "app".into(),
            version: "1.0.0".into(),
            id: id.into(),
            source: source.into(),
            provider: None,
        };
        let inputs = [
            unit("app", r#"
use child: Child
widget App {
    msg { Sent(str) }
    model { var last str = "" }
    on { .Sent(text) -> { .last = text } }
    view {
        col {
            text f"last ${.last}" {}
            Child(on_send: .Sent)
        }
    }
}
"#),
            unit("child", r#"
widget Child (on_send: msg) {
    msg { Send }
    model { var draft str = "" }
    on { .Send -> { on_send(.draft) } }
    view {
        col {
            input { value: .draft, oninput: .Send }
            text f"draft ${.draft}" {}
        }
    }
}
"#),
        ];
        let compiled = compile_age_package_widget_runtime(
            &inputs, "app::app", LegacyWidgetAlias::Accept, &[PACKAGES_CAPABILITY.into()],
        ).unwrap();
        let program = WidgetProgram::prepare(&compiled, "app::app").unwrap();
        let limits = ExecLimits::default();
        let view = |session: &WidgetSession| {
            format!("{:?}", session.package_view(&compiled.description, &compiled.widget_refs, &limits).unwrap())
        };
        let bound = ComponentFieldValue::Str("hello".into());

        let typed = program.open(1, &limits).unwrap();
        typed.force_root_forward_queue();
        let _ = view(&typed);
        typed
            .dispatch_input(&[0, 1], "Send", &[], Some(("draft", "hello")), &limits)
            .unwrap();
        let composed = view(&typed);
        assert!(composed.contains("draft hello"), "the bound field holds the typed text: {composed}");
        assert!(composed.contains("last "), "the root runs the forward only once replayed: {composed}");
        let forwards = typed.take_root_forwards();
        assert!(
            matches!(forwards.as_slice(), [(message, args)] if message == "Sent" && args == &[bound]),
            "the forward survives the compose that followed the dispatch: {forwards:?}"
        );
        typed.dispatch("Sent", &[ComponentFieldValue::Str("hello".into())], &limits).unwrap();
        assert!(view(&typed).contains("last hello"));

        let unbound = program.open(2, &limits).unwrap();
        unbound.force_root_forward_queue();
        let _ = view(&unbound);
        unbound.dispatch_child(&[0, 1], "Send", &[], &limits).unwrap();
        assert!(
            matches!(unbound.take_root_forwards().as_slice(), [(message, args)]
                if message == "Sent" && matches!(args.as_slice(), [ComponentFieldValue::Str(text)] if text.is_empty())),
            "without a typed binding the field keeps its initial value"
        );
    }

    /// PLAN-110：入口组件自己的 `input (value: .field)` 同样先回写再跑 handler。
    #[test]
    fn plan110_root_typed_input_writes_the_bound_field() {
        let inputs = [PackageModuleInput {
            package: "app".into(),
            version: "1.0.0".into(),
            id: "app".into(),
            source: r#"
widget App {
    msg { Typed }
    model {
        var query str = ""
        var seen str = ""
    }
    on { .Typed -> { .seen = .query } }
    view {
        col {
            input { value: .query, oninput: .Typed }
            text f"seen ${.seen}" {}
        }
    }
}
"#
            .into(),
            provider: None,
        }];
        let compiled = compile_age_package_widget_runtime(
            &inputs, "app::app", LegacyWidgetAlias::Accept, &[PACKAGES_CAPABILITY.into()],
        ).unwrap();
        let program = WidgetProgram::prepare(&compiled, "app::app").unwrap();
        let limits = ExecLimits::default();
        let session = program.open(1, &limits).unwrap();
        session.dispatch_input(&[], "Typed", &[], Some(("query", "status?")), &limits).unwrap();
        let view = format!("{:?}", session.package_view(&compiled.description, &compiled.widget_refs, &limits).unwrap());
        assert!(view.contains("seen status?"), "{view}");
    }

    #[test]
    fn widget_inputs_keep_hidden_bindings_but_not_read_only_fields_or_global_copies() {
        let inputs = [PackageModuleInput {
            package: "app".into(),
            version: "1.0.0".into(),
            id: "app".into(),
            source: r#"
widget App {
    msg { Show, Typed }
    model {
        var show bool = false
        var query str = ""
        var seen str = ""
    }
    on {
        .Show -> { .show = true }
        .Typed -> { .seen = .query }
    }
    view {
        col {
            if .show {
                input { value: .query, oninput: .Typed }
                input { value: .query, oninput: .Typed }
            }
            text f"seen ${.seen}" {}
        }
    }
}
"#.into(),
            provider: None,
        }];
        let compiled = compile_age_package_widget_runtime(
            &inputs, "app::app", LegacyWidgetAlias::Accept, &[PACKAGES_CAPABILITY.into()],
        ).unwrap();
        let program = WidgetProgram::prepare(&compiled, "app::app").unwrap();
        assert_eq!(program.input_setters.len(), 1);
        assert!(!program.mir.globals.is_empty());
        assert!(program.codes.iter().all(|code| code.unit().module().globals.is_empty()));
        let limits = ExecLimits::default();
        let session = program.open(1, &limits).unwrap();
        session.dispatch_input(&[], "Show", &[], None, &limits).unwrap();
        session.dispatch_input(&[], "Typed", &[], Some(("query", "玉简")), &limits).unwrap();
        let view = session.package_view(&compiled.description, &compiled.widget_refs, &limits).unwrap();
        assert!(format!("{view:?}").contains("seen 玉简"));
    }

    /// PLAN-110（017 原验收 T4 反例）：子组件发送 handler 的守卫
    /// `if .draft.trim() != "" { on_send(.draft) .draft = "" }`——空草稿不发，
    /// 发过一次后草稿清空，再点发送不得再发。
    #[test]
    fn plan110_empty_draft_guard_blocks_the_child_channel_call() {
        let unit = |id: &str, source: &str| PackageModuleInput {
            package: "app".into(),
            version: "1.0.0".into(),
            id: id.into(),
            source: source.into(),
            provider: None,
        };
        let inputs = [
            unit("app", r#"
use child: Child
widget App {
    msg { Sent(str) }
    model { var last str = "" }
    on { .Sent(text) -> { .last = text } }
    view {
        col {
            text f"last ${.last}" {}
            Child(on_send: .Sent)
        }
    }
}
"#),
            unit("child", r#"
widget Child (on_send: msg) {
    msg { Send }
    model { var draft str = "" }
    on {
        .Send -> {
            if .draft.trim() != "" {
                on_send(.draft)
                .draft = ""
            }
        }
    }
    view {
        col {
            input { value: .draft, oninput: .Send }
            text f"draft ${.draft}" {}
        }
    }
}
"#),
        ];
        let compiled = compile_age_package_widget_runtime(
            &inputs, "app::app", LegacyWidgetAlias::Accept, &[PACKAGES_CAPABILITY.into()],
        ).unwrap();
        let program = WidgetProgram::prepare(&compiled, "app::app").unwrap();
        let limits = ExecLimits::default();
        let session = program.open(1, &limits).unwrap();
        session.force_root_forward_queue();
        let view = |session: &WidgetSession| {
            format!("{:?}", session.package_view(&compiled.description, &compiled.widget_refs, &limits).unwrap())
        };
        let click = |session: &WidgetSession| {
            session.dispatch_child(&[0, 1], "Send", &[], &limits).unwrap();
            session.take_root_forwards()
        };
        let _ = view(&session);
        // 空草稿直接点发送：不发。
        assert!(click(&session).is_empty(), "an empty draft sends nothing");
        // 纯空白草稿同样不发（源的守卫是 `if .draft.trim() != ""`）。
        session.dispatch_input(&[0, 1], "Send", &[], Some(("draft", "   ")), &limits).unwrap();
        assert!(click(&session).is_empty(), "a whitespace-only draft sends nothing");
        assert!(click(&session).is_empty(), "the whitespace-only draft was not sent or cleared");
        session.dispatch_input(&[0, 1], "Send", &[], Some(("draft", "hi")), &limits).unwrap();
        assert!(matches!(session.take_root_forwards().as_slice(),
            [(message, args)] if message == "Sent"
                && matches!(args.as_slice(), [ComponentFieldValue::Str(text)] if text == "hi")));
        let cleared = view(&session);
        assert!(cleared.contains("draft ") && !cleared.contains("draft hi"), "the draft clears after a send: {cleared}");
        // 再点发送：草稿已清空，不得再发。
        assert!(click(&session).is_empty(), "a cleared draft sends nothing");
    }

    /// PLAN-110：不调用 HTTP 的包里，子→父转发在同一事务内执行——父过渡拒绝时
    /// 子模型上的键入回写一并回滚，且没有任何东西留给桥重放。
    #[test]
    fn plan110_non_http_forward_runs_inline_and_rolls_back_with_the_root() {
        let unit = |id: &str, source: &str| PackageModuleInput {
            package: "app".into(),
            version: "1.0.0".into(),
            id: id.into(),
            source: source.into(),
            provider: None,
        };
        let inputs = [
            unit("app", r#"
use child: Child
widget App {
    msg { Sent(str) }
    model {
        var last str = ""
        var mark int = 0
    }
    on {
        .Sent(text) -> {
            .last = text
            .mark = 1 / .mark
        }
    }
    view {
        col {
            text f"last ${.last}" {}
            Child(on_send: .Sent)
        }
    }
}
"#),
            unit("child", r#"
widget Child (on_send: msg) {
    msg { Send }
    model { var draft str = "" }
    on { .Send -> { on_send(.draft) } }
    view {
        col {
            input { value: .draft, oninput: .Send }
            text f"draft ${.draft}" {}
        }
    }
}
"#),
        ];
        let compiled = compile_age_package_widget_runtime(
            &inputs, "app::app", LegacyWidgetAlias::Accept, &[PACKAGES_CAPABILITY.into()],
        ).unwrap();
        let program = WidgetProgram::prepare(&compiled, "app::app").unwrap();
        let limits = ExecLimits::default();
        let session = program.open(1, &limits).unwrap();
        let view = |session: &WidgetSession| {
            format!("{:?}", session.package_view(&compiled.description, &compiled.widget_refs, &limits).unwrap())
        };
        let _ = view(&session);
        let refused = session.dispatch_input(&[0, 1], "Send", &[], Some(("draft", "hi")), &limits);
        assert!(refused.as_ref().unwrap_err().contains("DivByZero"), "{refused:?}");
        let rolled_back = view(&session);
        assert!(rolled_back.contains("draft ") && !rolled_back.contains("draft hi"), "{rolled_back}");
        assert!(session.take_root_forwards().is_empty(), "an inline forward leaves nothing to replay");
    }
    /// PLAN-110（T-07 R-01）：无状态子组件的常量载荷通道保留**作者字面量种类**——
    /// `"42"` 仍是文本、`7` 是整数、`true` 是布尔。按文本回推类型会让合法源被入口
    /// 准入拒绝（或送入错误类型）。
    #[test]
    fn plan110_forwarded_constants_keep_the_authors_literal_kind() {
        let unit = |id: &str, source: &str| PackageModuleInput {
            package: "app".into(),
            version: "1.0.0".into(),
            id: id.into(),
            source: source.into(),
            provider: None,
        };
        let inputs = [
            unit("app", r#"
use child: Child
widget App {
    msg { Asked(str), Counted(int), Flagged(bool) }
    model {
        var last str = ""
        var num int = 0
        var flag bool = false
    }
    on {
        .Asked(text) -> { .last = text }
        .Counted(value) -> { .num = value }
        .Flagged(marked) -> { .flag = marked }
    }
    view {
        col {
            text f"last ${.last}" {}
            text f"num ${.num}" {}
            if .flag { text "flag yes" {} } else { text "flag no" {} }
            Child(on_ask: .Asked, on_count: .Counted, on_flag: .Flagged)
        }
    }
}
"#),
            unit("child", r#"
widget Child (on_ask: msg, on_count: msg, on_flag: msg) {
    msg { Ask, Count, Flag }
    on {
        .Ask -> { on_ask("42") }
        .Count -> { on_count(7) }
        .Flag -> { on_flag(true) }
    }
    view { text "child" {} }
}
"#),
        ];
        let compiled = compile_age_package_widget_runtime(
            &inputs, "app::app", LegacyWidgetAlias::Accept, &[PACKAGES_CAPABILITY.into()],
        ).unwrap();
        let program = WidgetProgram::prepare(&compiled, "app::app").unwrap();
        let limits = ExecLimits::default();
        let session = program.open(1, &limits).unwrap();
        let view = |session: &WidgetSession| {
            format!("{:?}", session.package_view(&compiled.description, &compiled.widget_refs, &limits).unwrap())
        };
        let _ = view(&session);
        session.dispatch_child(&[0, 3], "Ask", &[], &limits).unwrap();
        let after_text = view(&session);
        assert!(after_text.contains("last 42"), "a numeric-looking string stays a string: {after_text}");
        session.dispatch_child(&[0, 3], "Count", &[], &limits).unwrap();
        let after_int = view(&session);
        assert!(after_int.contains("num 7"), "an integer literal stays an integer: {after_int}");
        session.dispatch_child(&[0, 3], "Flag", &[], &limits).unwrap();
        let after_bool = view(&session);
        assert!(after_bool.contains("flag yes"), "a boolean literal stays a boolean: {after_bool}");
        assert!(session.take_root_forwards().is_empty(), "constant forwards run inline");
    }

    /// PLAN-110（Q8）：宿主以记录载荷派发根消息（SSE 的 `NewMessage(Message)`、
    /// `Typing(TypingEvent)` 形）；字段按声明序，文本字段经受检的 owned 转换。
    #[test]
    fn plan110_host_dispatches_a_root_message_with_a_record_payload() {
        let inputs = [PackageModuleInput {
            package: "app".into(),
            version: "1.0.0".into(),
            id: "app".into(),
            source: r#"
type Note {
    name str
    count int
    marked bool
}
widget App {
    msg { Note(Note), Ping }
    model {
        var last str = ""
        var hits int = 0
        var seen bool = false
    }
    on {
        .Note(evt) -> {
            .last = evt.name
            .hits = evt.count
            .seen = evt.marked
        }
        .Ping -> { .hits = .hits + 100 }
    }
    view {
        col {
            text f"last ${.last}" {}
            text f"hits ${.hits}" {}
            if .seen { text "seen yes" {} } else { text "seen no" {} }
        }
    }
}
"#
            .into(),
            provider: None,
        }];
        let compiled = compile_age_package_widget_runtime(
            &inputs, "app::app", LegacyWidgetAlias::Accept, &[PACKAGES_CAPABILITY.into()],
        ).unwrap();
        let program = WidgetProgram::prepare(&compiled, "app::app").unwrap();
        let limits = ExecLimits::default();
        let session = program.open(1, &limits).unwrap();
        let view = |session: &WidgetSession| {
            format!("{:?}", session.package_view(&compiled.description, &compiled.widget_refs, &limits).unwrap())
        };
        assert_eq!(session.payload_fields("Note"), Some(["name".to_string(), "count".to_string(), "marked".to_string()].as_slice()));
        assert_eq!(session.payload_fields("Ping"), None, "a unit message has no record payload entry");

        session
            .dispatch_fields(
                "Note",
                &[ComponentFieldValue::Str("ann".into()), ComponentFieldValue::Int(3), ComponentFieldValue::Bool(true)],
                &limits,
            )
            .unwrap();
        let first = view(&session);
        assert!(first.contains("last ann") && first.contains("hits 3") && first.contains("seen yes"), "{first}");

        let unit_fields = session.dispatch_fields("Ping", &[], &limits);
        assert!(unit_fields.as_ref().unwrap_err().contains("takes no record payload"), "{unit_fields:?}");
        let unknown = session.dispatch_fields("Missing", &[], &limits);
        assert!(unknown.as_ref().unwrap_err().contains("takes no record payload"), "{unknown:?}");
    }

    /// PLAN-984 B-EDIT: >24-handler Store real call lowering, multi-hop thin alias
    /// (`ActQuit -> St_ActQuit -> St_CloseRequest`), `try { store.Helper() } catch {}`
    /// move safety, `i64` model field, `print(...)` inside a widget session with a
    /// `WidgetHostProvider`, and O(N log K) `Str.replace` over 64KB / 1024 newlines.
    #[test]
    fn plan984_large_store_aliases_try_i64_console_and_large_replace() {
        use std::sync::{Arc, Mutex};
        use ace_av_core::widget_host::WidgetHostProvider;

        #[derive(Default)]
        struct NoopHost;
        impl WidgetHostProvider for NoopHost {
            fn editor_text(&mut self, _: &str) -> Result<String, ace_av_core::host::HostError> { Ok(String::new()) }
            fn editor_set_text(&mut self, _: &str, _: &str) -> Result<bool, ace_av_core::host::HostError> { Ok(false) }
            fn editor_cursor_line(&mut self, _: &str) -> Result<i32, ace_av_core::host::HostError> { Ok(0) }
            fn editor_cursor_col(&mut self, _: &str) -> Result<i32, ace_av_core::host::HostError> { Ok(0) }
            fn editor_selection_len(&mut self, _: &str) -> Result<i32, ace_av_core::host::HostError> { Ok(0) }
            fn editor_undo(&mut self, _: &str) -> Result<bool, ace_av_core::host::HostError> { Ok(false) }
            fn editor_redo(&mut self, _: &str) -> Result<bool, ace_av_core::host::HostError> { Ok(false) }
            fn editor_select_all(&mut self, _: &str) -> Result<bool, ace_av_core::host::HostError> { Ok(false) }
            fn editor_cut(&mut self, _: &str) -> Result<bool, ace_av_core::host::HostError> { Ok(false) }
            fn editor_copy(&mut self, _: &str) -> Result<bool, ace_av_core::host::HostError> { Ok(false) }
            fn editor_paste(&mut self, _: &str) -> Result<bool, ace_av_core::host::HostError> { Ok(false) }
            fn editor_fold_toggle(&mut self, _: &str, _: i32) -> Result<bool, ace_av_core::host::HostError> { Ok(false) }
            fn editor_fold_hidden_count(&mut self, _: &str) -> Result<i32, ace_av_core::host::HostError> { Ok(0) }
            fn console_log(&mut self, _: &str) -> Result<(), ace_av_core::host::HostError> { Ok(()) }
            fn console_lines(&mut self) -> Result<String, ace_av_core::host::HostError> { Ok(String::new()) }
            fn console_clear(&mut self) -> Result<(), ace_av_core::host::HostError> { Ok(()) }
            fn fs_tree(&mut self, _: &str, _: i32) -> Result<String, ace_av_core::host::HostError> { Ok("[]".into()) }
            fn fs_join(&mut self, a: &str, b: &str) -> Result<String, ace_av_core::host::HostError> { Ok(format!("{a}/{b}")) }
            fn file_exists(&mut self, _: &str) -> Result<bool, ace_av_core::host::HostError> { Ok(false) }
            fn file_read_text(&mut self, _: &str) -> Result<String, ace_av_core::host::HostError> { Ok(String::new()) }
            fn file_write_text(&mut self, _: &str, _: &str) -> Result<(), ace_av_core::host::HostError> { Ok(()) }
            fn env_get(&mut self, _: &str) -> Result<String, ace_av_core::host::HostError> { Ok(String::new()) }
            fn process_exit(&mut self, _: i32) -> Result<(), ace_av_core::host::HostError> { Ok(()) }
            fn storage_get(&mut self, _: &str) -> Result<String, ace_av_core::host::HostError> { Ok(String::new()) }
            fn storage_set(&mut self, _: &str, _: &str) -> Result<(), ace_av_core::host::HostError> { Ok(()) }
            fn time_now_sec(&mut self) -> Result<i32, ace_av_core::host::HostError> { Ok(0) }
            fn frame_begin_ms(&mut self) -> Result<i64, ace_av_core::host::HostError> { Ok(42) }
        }

        // Build a Store with 28 handlers (>24 threshold) including a 2-hop alias,
        // a try-wrapped store self-call, an i64 field, print(), and 64KB replace().
        let mut store_msgs = String::from("CloseRequest, ActQuit, Helper, BigReplace");
        let mut store_arms = String::from(
            r#"
        .Helper -> { .hits = .hits + 1 }
        .CloseRequest -> {
            try {
                store.Helper()
            } catch {
                store.Helper()
                .hits = -1
            }
            print("p984-widget-console-ok")
            .closed = true
        }
        .ActQuit -> { store.CloseRequest() }
        .BigReplace -> {
            // 1024 lines * 64 chars = 64KB (>1024 newlines; used to overflow
            // 1024 recursion frames and 60M O(N^2) byte-fuel).
            var line Str = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcde\n"
            var k int = 0
            while k < 10 {
                line = line + line
                k = k + 1
            }
            let l0 int = line.len()
            let stripped Str = line.replace("\n", "")
            .removed = l0 - stripped.len()
            .ts = frame.begin_ms()
        }
"#,
        );
        for i in 0..24 {
            store_msgs.push_str(&format!(", Pad{i}"));
            store_arms.push_str(&format!("        .Pad{i} -> {{ .hits = .hits + 1 }}\n"));
        }
        let store_src = format!(
            r#"store BigStore {{
    model {{
        var hits int = 0
        var closed bool = false
        var removed int = 0
        var ts i64 = 0
    }}
    msg {{ {store_msgs} }}
    on {{
{store_arms}    }}
}}
"#
        );
        let app_src = r#"use big_store: BigStore
widget App {
    msg { ActQuit, BigReplace }
    on {
        .ActQuit -> { store.ActQuit() }
        .BigReplace -> { store.BigReplace() }
    }
    view {
        col {
            text f"hits=${.store.hits} removed=${.store.removed}" {}
            if .store.closed { text "closed=yes" {} } else { text "closed=no" {} }
        }
    }
}
"#;
        let inputs = [
            PackageModuleInput {
                package: "app".into(),
                version: "1.0.0".into(),
                id: "app".into(),
                source: app_src.into(),
                provider: None,
            },
            PackageModuleInput {
                package: "app".into(),
                version: "1.0.0".into(),
                id: "big_store".into(),
                source: store_src,
                provider: None,
            },
        ];
        let compiled = compile_age_package_widget_runtime(
            &inputs,
            "app::app",
            LegacyWidgetAlias::Accept,
            &[PACKAGES_CAPABILITY.into()],
        )
        .expect("large store package must compile and pass MIR verification");
        let program = WidgetProgram::prepare(&compiled, "app::app").expect("prepare");
        let limits = ExecLimits {
            max_steps: 60_000_000,
            max_slot_bytes: 64 * 1024 * 1024,
            ..Default::default()
        };
        let host: Arc<Mutex<dyn WidgetHostProvider>> = Arc::new(Mutex::new(NoopHost));
        let session = program
            .open_with_viewport_host(1, 0, &limits, host)
            .expect("open with widget host");
        // Multi-hop thin alias: App::ActQuit -> St_ActQuit -> St_CloseRequest (with try + print)
        session.dispatch("ActQuit", &[], &limits).expect("ActQuit");
        // 64KB / 1024-newline iterative O(N log K) replace + i64 field update
        session
            .dispatch("BigReplace", &[], &limits)
            .expect("BigReplace");
        let rendered = format!(
            "{:?}",
            session
                .package_view(&compiled.description, &compiled.widget_refs, &limits)
                .unwrap()
        );
        assert!(
            rendered.contains("hits=1 removed=1024") && rendered.contains("closed=yes"),
            "unexpected rendered view: {rendered}"
        );
    }

    #[test]
    fn p1216_w5m_age_on_try_body_executes_try_catch_and_empty_catch() {
        use ace_av_core::http_client::{HttpFailure, HttpProvider};
        struct FailHttp;
        impl HttpProvider for FailHttp {
            fn http_start(&mut self, _: &str, _: &str, _: Option<&str>) -> u64 {
                1
            }
            fn http_poll(&mut self, _: u64) -> Option<Result<String, HttpFailure>> {
                Some(Err(HttpFailure::Request("boom".into())))
            }
        }
        let src = r#"
widget App {
    msg { RunOk, RunFailHttp, RunEmptyCatch }
    model {
        var x int = 0
    }
    on {
        .RunOk -> {
            try {
                .x = 42
            } catch {
                .x = -1
            }
        }
        .RunFailHttp -> {
            try {
                let _d = Http.get_json("http://127.0.0.1:1/fail")
                .x = 99
            } catch {
                .x = -1
            }
        }
        .RunEmptyCatch -> {
            try {
                .x = 7
            } catch { }
        }
    }
    view { text .x {} }
}
"#;
        let input = PackageModuleInput {
            package: "app".into(),
            version: "1.0.0".into(),
            id: "main".into(),
            source: src.into(),
            provider: None,
        };
        let compiled = compile_age_package_widget_runtime(
            std::slice::from_ref(&input),
            "app::main",
            LegacyWidgetAlias::Accept,
            &[PACKAGES_CAPABILITY.into()],
        )
        .expect("try/catch widget must compile");
        let program = WidgetProgram::prepare(&compiled, "app::main").expect("prepare");
        let limits = ExecLimits::default();
        let provider = Arc::new(Mutex::new(FailHttp));
        let cancel = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
        let session = program
            .open_with_http_worker(1, 0, &limits, provider.clone(), Duration::from_secs(1))
            .expect("open");

        session.dispatch("RunOk", &[], &limits).expect("RunOk");
        let v1 = format!(
            "{:?}",
            session
                .package_view(&compiled.description, &compiled.widget_refs, &limits)
                .unwrap()
        );
        assert!(v1.contains("42"), "try body must run: {v1}");

        session
            .with_http_worker(provider, cancel, Duration::from_secs(1), || {
                session.dispatch("RunFailHttp", &[], &limits)
            })
            .expect("RunFailHttp");
        let v2 = format!(
            "{:?}",
            session
                .package_view(&compiled.description, &compiled.widget_refs, &limits)
                .unwrap()
        );
        assert!(v2.contains("-1"), "catch body must run on http failure: {v2}");

        session
            .dispatch("RunEmptyCatch", &[], &limits)
            .expect("RunEmptyCatch");
        let v3 = format!(
            "{:?}",
            session
                .package_view(&compiled.description, &compiled.widget_refs, &limits)
                .unwrap()
        );
        assert!(v3.contains("7"), "try with empty catch must run: {v3}");
    }

    #[test]
    fn p1216_w5n_age_on_loop_break_and_continue_execute() {
        let src = r#"
widget App {
    msg { RunBreak, RunContinue }
    model {
        var out int = 0
    }
    on {
        .RunBreak -> {
            var i int = 0
            var sum int = 0
            loop {
                if i >= 3 {
                    break
                }
                sum = sum + 10
                i = i + 1
            }
            .out = sum
        }
        .RunContinue -> {
            var i int = 0
            var sum int = 0
            loop {
                if i >= 4 {
                    break
                }
                i = i + 1
                if i == 2 {
                    continue
                }
                sum = sum + i
            }
            .out = sum
        }
    }
    view { text .out {} }
}
"#;
        let input = PackageModuleInput {
            package: "app".into(),
            version: "1.0.0".into(),
            id: "main".into(),
            source: src.into(),
            provider: None,
        };
        let compiled = compile_age_package_widget_runtime(
            std::slice::from_ref(&input),
            "app::main",
            LegacyWidgetAlias::Accept,
            &[PACKAGES_CAPABILITY.into()],
        )
        .expect("loop break/continue widget must compile");
        let program = WidgetProgram::prepare(&compiled, "app::main").expect("prepare");
        let limits = ExecLimits::default();
        let session = program.open(1, &limits).expect("open");

        session
            .dispatch("RunBreak", &[], &limits)
            .expect("RunBreak");
        let v1 = format!(
            "{:?}",
            session
                .package_view(&compiled.description, &compiled.widget_refs, &limits)
                .unwrap()
        );
        assert!(v1.contains("30"), "break must exit loop at i==3: {v1}");

        session
            .dispatch("RunContinue", &[], &limits)
            .expect("RunContinue");
        let v2 = format!(
            "{:?}",
            session
                .package_view(&compiled.description, &compiled.widget_refs, &limits)
                .unwrap()
        );
        assert!(v2.contains("8"), "continue must skip i==2 (1+3+4=8): {v2}");
    }

    #[test]
    fn p1216_w5o_age_package_soft_keywords_catch_parens_and_trailing_comma() {
        let src = r#"
widget App {
    msg Msg {
        Run,
        TagToggle(str),
    }
    model {
        var out str = ""
    }
    on {
        .TagToggle(tag) -> {
            let ext str = "md"
            var has bool = false
            has = true
            var row = {
                tag: tag,
                ext: ext,
                has: has,
            }
            var r_list = []
            r_list.push({
                tag: row.tag,
                ext: row.ext,
                has: row.has,
            })
            var ok_val str = ""
            try {
                let parsed = json.parse("{\"k\":\"ok\"}")
                ok_val = parsed.k
            } catch (e) {
                ok_val = "err"
            }
            .out = r_list[0].tag + ":" + r_list[0].ext + ":" + ok_val
        }
        .Run -> {
            .TagToggle("notes")
        }
    }
    view { text .out {} }
}
"#;
        let input = PackageModuleInput {
            package: "app".into(),
            version: "1.0.0".into(),
            id: "main".into(),
            source: src.into(),
            provider: None,
        };
        let compiled = compile_age_package_widget_runtime(
            std::slice::from_ref(&input),
            "app::main",
            LegacyWidgetAlias::Accept,
            &[PACKAGES_CAPABILITY.into()],
        )
        .expect("wave 5o soft keywords / catch (e) / trailing comma must compile");
        let program = WidgetProgram::prepare(&compiled, "app::main").expect("prepare");
        let limits = ExecLimits::default();
        let session = program.open(1, &limits).expect("open");

        session
            .dispatch("Run", &[], &limits)
            .expect("Run");
        let v = format!(
            "{:?}",
            session
                .package_view(&compiled.description, &compiled.widget_refs, &limits)
                .unwrap()
        );
        assert!(
            v.contains("notes:md:ok"),
            "expected notes:md:ok in view, got: {v}"
        );
    }

    #[test]
    fn p1216_w5p_live_children_enabled_for_parameterized_child_widget() {
        let child_src = r#"
widget Badge (label: str = "init", count: int = 0) {
    view {
        text .label + ":" + .count.str() {}
    }
}
"#;
        let app_src = r#"
use comp.badge: Badge
widget App {
    use { package: comp from "./comp" }
    model {
        var title str = "alpha"
        var n int = 1
    }
    on {
        .Bump -> {
            .title = "beta"
            .n = 7
        }
    }
    view {
        col {
            Badge (label: .title, count: .n) {}
        }
    }
}
"#;
        let inputs = vec![
            PackageModuleInput {
                package: "comp".into(),
                version: "1.0.0".into(),
                id: "badge".into(),
                source: child_src.into(),
                provider: None,
            },
            PackageModuleInput {
                package: "app".into(),
                version: "1.0.0".into(),
                id: "main".into(),
                source: app_src.into(),
                provider: None,
            },
        ];
        let compiled = compile_age_package_widget_runtime(
            &inputs,
            "app::main",
            LegacyWidgetAlias::Accept,
            &[PACKAGES_CAPABILITY.into()],
        )
        .expect("parameterized child widget must compile");
        let program = WidgetProgram::prepare(&compiled, "app::main").expect("prepare");
        assert!(
            program.has_live_children(),
            "parameterized child widget must enable live_children"
        );
        let limits = ExecLimits::default();
        let session = program.open(1, &limits).expect("open");
        let v1 = format!(
            "{:?}",
            session
                .package_view(&compiled.description, &compiled.widget_refs, &limits)
                .unwrap()
        );
        assert!(v1.contains("alpha:1"), "expected alpha:1 in view, got: {v1}");

        session.dispatch("Bump", &[], &limits).expect("Bump");
        let v2 = format!(
            "{:?}",
            session
                .package_view(&compiled.description, &compiled.widget_refs, &limits)
                .unwrap()
        );
        assert!(v2.contains("beta:7"), "expected beta:7 in view, got: {v2}");
    }

    /// PLAN-038: sibling handler call after an outbound emit must preserve the
    /// earlier event in the caller's outbound queue (CommandPalette calls
    /// `.PublishQuery()` immediately followed by `.RefreshResults()`).
    #[test]
    fn plan038_sibling_handler_call_preserves_prior_outbound_event() {
        let unit = |id: &str, source: &str| PackageModuleInput {
            package: "app".into(),
            version: "1.0.0".into(),
            id: id.into(),
            source: source.into(),
            provider: None,
        };
        let inputs = [
            unit("app", r#"
use child: Child
widget App {
    msg { Query(str) }
    model {
        var got str = ""
        var count int = 0
    }
    on {
        .Query(payload) -> {
            .got = payload
            .count = .count + 1
        }
    }
    view {
        col {
            text f"got:${.got}:${.count}" {}
            Child(onqueryChanged: .Query($event)) {}
        }
    }
}
"#),
            unit("child", r#"
widget Child {
    msg { Open, Emit, Refresh, "queryChanged"(str) }
    model {
        var seq int = 0
        var refreshed bool = false
    }
    on {
        .Open -> {
            .Emit()
            .Refresh()
        }
        .Emit -> {
            .seq = .seq + 1
            ."queryChanged"("hello")
        }
        .Refresh -> {
            .refreshed = true
        }
    }
    view {
        if .refreshed { text f"child:${.seq}:ready" {} } else { text f"child:${.seq}:idle" {} }
    }
}
"#),
        ];
        let compiled = compile_age_package_widget_runtime(
            &inputs,
            "app::app",
            LegacyWidgetAlias::Accept,
            &[PACKAGES_CAPABILITY.into()],
        )
        .expect("widget pair must compile");
        let program = WidgetProgram::prepare(&compiled, "app::app").expect("prepare");
        let limits = ExecLimits::default();
        let session = program.open(1, &limits).expect("open");
        let view = |session: &WidgetSession| {
            format!(
                "{:?}",
                session
                    .package_view(&compiled.description, &compiled.widget_refs, &limits)
                    .unwrap()
            )
        };
        let _ = view(&session);
        session.dispatch_child(&[0, 1], "Open", &[], &limits).expect("Open");
        let rendered = view(&session);
        assert!(
            rendered.contains("got:hello:1"),
            "outbound event emitted before sibling call must reach parent: {rendered}"
        );
        assert!(
            rendered.contains("child:1:ready"),
            "sibling Refresh call must still run: {rendered}"
        );
    }
}

