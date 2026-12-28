//! Checked model initialization and transitions for an interactive widget closure.

use std::collections::{BTreeMap, BTreeSet};

use super::{
    computed_fn, is_model_record_list, live_view, text_diag, widget_input_params,
    widget_prop_evaluator, widget_prop_type, widget_value_params, AgeWidgetProperty, AgeWidgetRef, AgeWidgetRefs,
    PackagedAgeComponent, ViewScope, AGE_PACKAGE_HIDDEN_PREFIX, WIDGET_CONTEXT_BINDING, WIDGET_VIEWPORT_BINDING,
};
use crate::atom_text::{Diagnostic, Span};
use crate::source::age_component::{
    handler_check_fn, instance_stmts, local_name, model_type, outbound, rename_expr, watch_check_fn,
    widget_model_field, ComponentEntryValue, ComponentHandler, ComponentMemberRow, ComponentNode,
    ComponentScenario, ComponentStmt, ComponentViewElement, ComponentViewItem, FieldBinding,
    STORE_CALL_MARKER,
};
use crate::source::ast::{
    Arg, AssignTarget, Block, Expr, ExprKind, FieldDecl, FnItem, Ident, Item, NamedCtorField,
    Param, ParamMode, Receiver, Stmt, TypeAnn, TypeItem, TypeRef, TypeWord,
};
use crate::source::item_tree::{FrozenListElementHint, ModelDataLazyHint};
use crate::source::packages::{PackageDiagnostic, PackageSyntax};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AgeWidgetRuntimeLazyHandler {
    pub message: String,
    pub target_message: String,
}

#[derive(Clone, Debug, Default)]
pub enum WidgetRuntimeFilter {
    #[default]
    EagerAll,
    LazyStartup {
        /// Per `(module_key, component_name)`: handler messages (`msg` or `"St_*"`) to emit eagerly.
        eager_handlers: BTreeMap<(String, String), BTreeSet<String>>,
        /// Per `(module_key, component_name)`: `(outbound, focus, navigation)` from unstubbed sources.
        queue_overrides: BTreeMap<(String, String), (bool, bool, bool)>,
        /// Per `(module_key, component_name)`: `(mutated_fields, used_fields)` from unstubbed handlers + stores.
        view_data_overrides: BTreeMap<(String, String), (BTreeSet<String>, BTreeSet<String>)>,
        /// Per `(module_key, component_name)`: unstubbed `admit_typed_model_data` hints.
        model_data_hints: BTreeMap<(String, String), ModelDataLazyHint>,
    },
    SingleHandler {
        target_component: (String, String),
        keep_handlers: BTreeSet<String>,
        queue_overrides: BTreeMap<(String, String), (bool, bool, bool)>,
        view_data_overrides: BTreeMap<(String, String), (BTreeSet<String>, BTreeSet<String>)>,
        model_data_hints: BTreeMap<(String, String), ModelDataLazyHint>,
        frozen_built_lists: BTreeMap<(String, String), BTreeMap<String, FrozenListElementHint>>,
    },
}

impl WidgetRuntimeFilter {
    pub(crate) fn view_data_overrides(
        &self,
    ) -> Option<&BTreeMap<(String, String), (BTreeSet<String>, BTreeSet<String>)>> {
        match self {
            Self::EagerAll => None,
            Self::LazyStartup { view_data_overrides, .. }
            | Self::SingleHandler { view_data_overrides, .. } => Some(view_data_overrides),
        }
    }

    pub(crate) fn model_data_hints(
        &self,
    ) -> Option<&BTreeMap<(String, String), ModelDataLazyHint>> {
        match self {
            Self::EagerAll => None,
            Self::LazyStartup { model_data_hints, .. }
            | Self::SingleHandler { model_data_hints, .. } => Some(model_data_hints),
        }
    }

    pub(crate) fn frozen_built_lists(
        &self,
    ) -> Option<&BTreeMap<(String, String), BTreeMap<String, FrozenListElementHint>>> {
        match self {
            Self::SingleHandler { frozen_built_lists, .. } => Some(frozen_built_lists),
            Self::EagerAll | Self::LazyStartup { .. } => None,
        }
    }
}

#[derive(Clone, Debug)]
pub struct AgeWidgetRuntimeComponent {
    /// Index in the checked package's component description.
    pub node: usize,
    /// Source name of the initializer. It accepts widget value inputs in declaration order.
    pub initialize: Option<String>,
    /// Source name of the view that accepts widget value inputs and the current model, if any.
    pub view: String,
    /// Fields for which this component's view emits an input write-back binding.
    pub input_fields: BTreeSet<String>,
    pub handlers: Vec<AgeWidgetRuntimeHandler>,
    /// Phase 2 (`SP2-C`): component handlers deferred for on-demand compilation.
    pub lazy_handlers: Vec<AgeWidgetRuntimeLazyHandler>,
    pub timers: Vec<AgeWidgetRuntimeTimer>,
    pub watches: Vec<AgeWidgetRuntimeWatch>,
    /// The model returned by a transition includes an ordered outbound queue.
    pub outbound: bool,
    pub focus: bool,
    pub navigation: bool,
    /// Host-only transition for a mount token and logical viewport width.
    pub context_handler: Option<String>,
    /// PLAN-1135: handler the host tells the visible item range to, as one str.
    pub viewport_handler: Option<String>,
}

#[derive(Clone, Debug)]
pub struct AgeWidgetRuntimeHandler {
    pub message: String,
    /// Source name of the function accepting widget inputs, previous state, then payload.
    pub function: String,
}

#[derive(Clone, Debug)]
pub struct AgeWidgetRuntimeWatch {
    pub sources: Vec<AgeWidgetWatchSource>,
    pub immediate: bool,
    pub function: String,
}

#[derive(Clone, Copy, Debug)]
pub enum AgeWidgetWatchSource {
    Property(usize),
    Model(usize),
}

#[derive(Clone, Debug)]
pub struct AgeWidgetRuntimeTimer {
    pub interval_ms: u32,
    pub message: String,
    /// Checked predicate accepting the same inputs and model as the view.
    pub condition: Option<String>,
}

pub(super) fn timer_guard(
    node: &ComponentNode,
    name: &str,
    value: &Expr,
    binding: FieldBinding<'_>,
    params: &[Param],
) -> Result<Item, Vec<Diagnostic>> {
    let scope = ViewScope::with_binding(name, node, binding, &[])?;
    let Item::Fn(mut guard) = computed_fn(name.to_owned(), scope.rename(value)?) else {
        unreachable!("a timer guard is a function");
    };
    guard.params = params.to_vec();
    guard.ret = TypeAnn {
        kind: TypeRef::Builtin(TypeWord::Bool),
        span: value.span,
    };
    Ok(Item::Fn(guard))
}

pub(super) fn timer_declarations(
    node: &ComponentNode,
) -> Result<Vec<(&ComponentMemberRow, u32)>, Vec<Diagnostic>> {
    node.members.iter().filter(|entry| entry.role == "timer").map(|entry| {
        let interval_ms = entry.num
            .and_then(widget_timer_interval_ms)
            .ok_or_else(|| vec![text_diag(
                "source.age.timer-interval", "every_ms must be between 1 and 2147483647", entry.span,
            )])?;
        if !node.messages.iter().any(|msg| msg.name == entry.name && msg.payload.is_empty())
            || !node.handlers.iter().any(|handler| handler.msg == entry.name)
        {
            return Err(vec![text_diag(
                "source.age.timer-message",
                format!("timer requires a declared message without payload and a handler: `{}`", entry.name),
                entry.span,
            )]);
        }
        Ok((entry, interval_ms))
    }).collect()
}

/// Match the host timer contract's minimum polling interval and the web host's upper bound.
pub fn widget_timer_interval_ms(value: i64) -> Option<u32> {
    let interval = u32::try_from(value).ok()?;
    (1..=i32::MAX as u32).contains(&interval).then_some(interval.max(16))
}

fn runtime_timers(
    node: &ComponentNode,
    index: usize,
    binding: FieldBinding<'_>,
    params: &[Param],
    items: &mut Vec<Item>,
) -> Result<Vec<AgeWidgetRuntimeTimer>, Vec<Diagnostic>> {
    let mut timers = Vec::new();
    for (entry, interval_ms) in timer_declarations(node)? {
        let condition = if let Some(value) = &entry.value {
            let name = format!("{AGE_PACKAGE_HIDDEN_PREFIX}runtime_timer_{index}_{}", timers.len());
            items.push(timer_guard(node, &name, value, binding, params)?);
            Some(name)
        } else {
            None
        };
        timers.push(AgeWidgetRuntimeTimer { interval_ms, message: entry.name.clone(), condition });
    }
    Ok(timers)
}

pub(crate) fn add_widget_runtime_state(
    components: &[PackagedAgeComponent],
    units: &mut BTreeMap<String, PackageSyntax>,
    refs: &mut AgeWidgetRefs,
    entry: &str,
    filter: &WidgetRuntimeFilter,
) -> Result<Vec<AgeWidgetRuntimeComponent>, PackageDiagnostic> {
    let Some(root) = components
        .iter()
        .position(|component| component.module == entry)
    else {
        return Ok(Vec::new());
    };
    let mut pending = Vec::new();
    let mut active = BTreeSet::new();
    if let WidgetRuntimeFilter::SingleHandler { target_component, .. } = filter {
        if let Some(pos) = components.iter().position(|c| {
            c.module == target_component.0 && c.node.name.name == target_component.1
        }) {
            active.insert(pos);
        }
    } else {
        pending.push(root);
        while let Some(index) = pending.pop() {
            if !active.insert(index) {
                continue;
            }
            let component = &components[index];
            let key = (component.module.clone(), component.node.name.name.clone());
            for site in refs.get(&key).into_iter().flatten() {
                if let Some(child) = components.iter().position(|candidate| {
                    candidate.module == site.module && candidate.node.name.name == site.node
                }) {
                    pending.push(child);
                }
            }
        }
    }
    active
        .into_iter()
        .map(|index| {
            let component = &components[index];
            let key = (component.module.clone(), component.node.name.name.clone());
            if let WidgetRuntimeFilter::SingleHandler { target_component, .. } = filter {
                if &key != target_component {
                    return Ok(AgeWidgetRuntimeComponent {
                        node: index,
                        initialize: None,
                        view: format!("{AGE_PACKAGE_HIDDEN_PREFIX}runtime_view_{index}"),
                        input_fields: BTreeSet::new(),
                        handlers: Vec::new(),
                        lazy_handlers: Vec::new(),
                        timers: Vec::new(),
                        watches: Vec::new(),
                        outbound: false,
                        focus: false,
                        navigation: false,
                        context_handler: None,
                        viewport_handler: None,
                    });
                }
            }
            let program = &mut units
                .get_mut(&component.module)
                .expect("bound widget module")
                .program;
            let locate = |mut diagnostics: Vec<Diagnostic>| PackageDiagnostic {
                module: component.module.clone(),
                function: None,
                diagnostic: diagnostics.remove(0),
            };
            let sites = refs.get(&key).map_or(&[][..], Vec::as_slice);
            let result = add_model(
                index,
                &key,
                &component.node,
                sites,
                filter,
                &mut program.items,
            )
            .map_err(locate)?;
            if !matches!(filter, WidgetRuntimeFilter::SingleHandler { .. }) {
                if let Some(sites) = refs.get_mut(&key) {
                    add_runtime_properties(
                        index,
                        &component.node,
                        result.navigation,
                        sites,
                        components,
                        &mut program.items,
                    )
                    .map_err(locate)?;
                }
            }
            Ok(result)
        })
        .collect()
}

fn add_runtime_properties(
    index: usize,
    node: &ComponentNode,
    has_navigation: bool,
    sites: &mut [AgeWidgetRef],
    components: &[PackagedAgeComponent],
    items: &mut Vec<Item>,
) -> Result<(), Vec<Diagnostic>> {
    let Some(model) = runtime_model_param(node, index, has_navigation) else {
        return Ok(());
    };
    let mut elements = BTreeMap::new();
    record_elements(&node.view.tree, &mut elements);
    for (_, tree) in &node.view.named_trees {
        record_elements(tree, &mut elements);
    }
    for site in sites {
        let element = elements[&site.span.start];
        let target = components
            .iter()
            .find(|component| {
                component.module == site.module && component.node.name.name == site.node
            })
            .expect("widget site has a bound declaration");
        for property in &mut site.properties {
            let AgeWidgetProperty::Value {
                name,
                evaluators,
                authored_default: false,
                runtime_evaluator,
                ..
            } = property
            else {
                continue;
            };
            let param = target
                .node
                .params
                .iter()
                .find(|param| param.name == *name)
                .expect("property has a declaration");
            let ty = widget_prop_type(param).expect("property type already checked");
            let expression = element
                .items
                .iter()
                .find_map(|item| match item {
                    ComponentViewItem::Entry(entry) if entry.key == *name => match &entry.value {
                        ComponentEntryValue::Expr(value) => Some(value.clone()),
                        // PLAN-1156: a conditional property evaluates its arms live too.
                        other => super::conditional_entry_expr(other),
                    },
                    _ => None,
                })
                .expect("provided property has an authored expression");
            let symbol = format!("{}_runtime", evaluators[0]);
            let binding = FieldBinding::runtime_at(index, node, &model.name);
            let scope = ViewScope::with_binding(&symbol, node, binding, &[])?;
            let value = if is_model_record_list(&ty, &expression) {
                expression
            } else {
                scope.rename(&expression)?
            };
            let mut function = widget_prop_evaluator(symbol.clone(), value, &ty, false);
            function.params = widget_input_params(node);
            function.params.push(model.clone());
            items.push(Item::Fn(function));
            *runtime_evaluator = Some(symbol);
        }
    }
    Ok(())
}

fn record_elements<'a>(
    items: &'a [ComponentViewItem],
    found: &mut BTreeMap<usize, &'a ComponentViewElement>,
) {
    for item in items {
        match item {
            ComponentViewItem::Element(element) => {
                found.insert(element.span.start, element);
                record_elements(&element.items, found);
            }
            ComponentViewItem::Cond(branch) => {
                record_elements(&branch.then_items, found);
                record_elements(&branch.else_items, found);
            }
            ComponentViewItem::For(iteration) => record_elements(&iteration.items, found),
            _ => {}
        }
    }
}

pub(super) fn unit_callback<'a>(node: &ComponentNode, handler: &'a ComponentHandler) -> Option<&'a str> {
    let [call] = handler.channel_calls.as_slice() else {
        return None;
    };
    (!handler.body_foreign
        && handler.stmts.is_empty()
        && handler.params.is_empty()
        && handler.msg != "Init"
        && call.args.is_empty()
        && node.messages.iter().any(|msg| msg.name == handler.msg && msg.payload.is_empty())
        && node.params.iter().any(|param| param.name == call.channel && param.ty == "msg"))
        .then_some(call.channel.as_str())
}

/// PLAN-110：无状态子组件的常量载荷通道（`.RequestBotReply -> { on_trigger_bot("…") }`）——
/// 与 `unit_callback` 同一准入，额外接受字面量实参并把它们作为常量载荷交给父消息。
/// 实参保留字面量种类（`ForwardLiteral`），不按文本回推。
pub(super) fn unit_callback_literal<'a>(
    node: &ComponentNode,
    handler: &'a ComponentHandler,
) -> Option<(String, Vec<super::ForwardLiteral>)> {
    if handler.body_foreign
        || !handler.stmts.is_empty()
        || !handler.params.is_empty()
        || handler.msg == "Init"
        || !node.messages.iter().any(|msg| msg.name == handler.msg && msg.payload.is_empty())
    {
        return None;
    }
    let [call] = handler.channel_calls.as_slice() else { return None };
    if !node.params.iter().any(|param| param.name == call.channel && param.ty == "msg") {
        return None;
    }
    let mut args = Vec::new();
    for arg in &call.args {
        match &arg.kind {
            crate::source::ast::ExprKind::StrLit(text) => {
                args.push(super::ForwardLiteral::Str(text.clone()))
            }
            crate::source::ast::ExprKind::IntLit(value) => {
                args.push(super::ForwardLiteral::Int(*value))
            }
            crate::source::ast::ExprKind::BoolLit(value) => {
                args.push(super::ForwardLiteral::Bool(*value))
            }
            _ => return None,
        }
    }
    Some((call.channel.clone(), args))
}

/// PLAN-1216 Wave 4j: pure identity-passthrough callback handler on a child widget
/// (e.g. `.RetryTap(cid) -> { on_retry(cid) }`) — forwards incoming event payload
/// arguments verbatim to a declared `msg` channel without touching model state.
pub(super) fn passthrough_callback<'a>(
    node: &ComponentNode,
    handler: &'a ComponentHandler,
) -> Option<&'a str> {
    let [call] = handler.channel_calls.as_slice() else {
        return None;
    };
    if handler.body_foreign
        || handler.unprojected_body
        || !handler.stmts.is_empty()
        || handler.params.is_empty()
        || handler.msg == "Init"
        || call.args.len() != handler.params.len()
        || !node
            .messages
            .iter()
            .any(|msg| msg.name == handler.msg && msg.payload.len() == handler.params.len())
        || !node
            .params
            .iter()
            .any(|param| param.name == call.channel && param.ty == "msg")
    {
        return None;
    }
    let all_identity = handler.params.iter().zip(&call.args).all(|((param, _), arg)| {
        matches!(&arg.kind, crate::source::ast::ExprKind::Var(id) if id.name == *param)
    });
    all_identity.then_some(call.channel.as_str())
}

/// PLAN-1216 Wave 5j: pure no-op handler on a stateless child widget
/// (e.g. `.DraftEdit(v) -> {}`, `.Close -> {}`) — performs no state mutation
/// and no channel call, so no model record is required.
pub(super) fn noop_handler(handler: &ComponentHandler) -> bool {
    !handler.body_foreign
        && !handler.unprojected_body
        && handler.stmts.is_empty()
        && handler.channel_calls.is_empty()
}

fn add_model(
    index: usize,
    comp_key: &(String, String),
    node: &ComponentNode,
    sites: &[AgeWidgetRef],
    filter: &WidgetRuntimeFilter,
    items: &mut Vec<Item>,
) -> Result<AgeWidgetRuntimeComponent, Vec<Diagnostic>> {
    // PLAN-118（T-03）：惰性 view-data 字段（VM 轨 `var px = []` 一类）不再
    // 判死 live 视图——`live_view::build_view` 的 ViewScope 已按只读字面量
    // 内联 bare view-data 名（`px42=${.px[42]}` 真语料形）；仍要求普通 view 出口。
    if node.view.exit != "view" {
        return Err(vec![text_diag(
            "source.age.widget-runtime-view",
            "a checked widget runtime requires an ordinary widget view",
            node.view.span,
        )]);
    }
    let view = format!("{AGE_PACKAGE_HIDDEN_PREFIX}runtime_view_{index}");
    let single_mode = matches!(filter, WidgetRuntimeFilter::SingleHandler { .. });
    let queue_override = match filter {
        WidgetRuntimeFilter::EagerAll => None,
        WidgetRuntimeFilter::LazyStartup { queue_overrides, .. }
        | WidgetRuntimeFilter::SingleHandler { queue_overrides, .. } => {
            queue_overrides.get(comp_key).copied()
        }
    };
    let mut output = AgeWidgetRuntimeComponent {
        node: index,
        initialize: None,
        view,
        input_fields: BTreeSet::new(),
        handlers: Vec::new(),
        lazy_handlers: Vec::new(),
        timers: Vec::new(),
        watches: Vec::new(),
        outbound: outbound::has_messages(node) || queue_override.is_some_and(|q| q.0),
        focus: outbound::has_focus(node) || queue_override.is_some_and(|q| q.1),
        navigation: outbound::has_navigation(node) || queue_override.is_some_and(|q| q.2),
        context_handler: context_handler(node)?,
        viewport_handler: viewport_handler(node)?,
    };
    let model_param = runtime_model_param(node, index, output.navigation);
    let binding = model_param.as_ref().map_or_else(
        || FieldBinding::state_at(index, 0, node),
        |model| FieldBinding::runtime_at(index, node, &model.name),
    );
    let mut view_params = widget_input_params(node);
    view_params.extend(model_param.iter().cloned());
    if !single_mode {
        let (views, input_fields) = live_view::build_view(
            node,
            &output.view,
            sites,
            binding,
            view_params.clone(),
        )?;
        output.input_fields = input_fields;
        items.extend(views);
        output.timers = runtime_timers(node, index, binding, &view_params, items)?;
        if model_param.is_some() {
            for member in &node.members {
                if member.role == "computed" {
                    if let Some(value) = &member.value {
                        // PLAN-1153（026）：实参里的 view-data 读按原字面量内联。
                        let inlined = super::inline_view_data_reads(node, value);
                        let value = inlined.as_ref().unwrap_or(value);
                        let value = rename_expr(value, binding, &node.fields)?;
                        let Item::Fn(mut function) =
                            computed_fn(runtime_computed_name(index, &member.name), value)
                        else {
                            unreachable!("computed projection emits a function");
                        };
                        function.params = view_params.clone();
                        items.push(Item::Fn(function));
                    }
                }
            }
        }
    }
    if node.fields.is_empty()
        && !output.navigation
        && node.handlers.iter().all(|handler| {
            unit_callback(node, handler).is_some()
                || unit_callback_literal(node, handler).is_some()
                || passthrough_callback(node, handler).is_some()
                || noop_handler(handler)
        })
    {
        return Ok(output);
    }
    let prefix = format!("{AGE_PACKAGE_HIDDEN_PREFIX}runtime_");
    let span = node.head_span;
    let Some(model_param) = model_param else {
        return Err(vec![text_diag(
            "source.age.widget-runtime-handler",
            "a widget with handlers must declare a model",
            span,
        )]);
    };
    let model_type_ann = model_param.ty.clone();
    let TypeRef::Record(model) = &model_type_ann.kind else {
        unreachable!("widget model is a record")
    };
    let queues = [
        (output.outbound, outbound::FIELD),
        (output.focus, outbound::FOCUS_FIELD),
        (output.navigation, outbound::NAVIGATION_FIELD),
    ]
        .into_iter().filter_map(|(used, field)| used.then_some(field)).collect::<Vec<_>>();
    items.push(Item::Type(model_record(node, model, &queues)?));

    if !single_mode {
        let scenario = ComponentScenario {
            instances: 1,
            ops: Vec::new(),
        };
        let mut initial = instance_stmts(0, index, node, &scenario, &Default::default(), true)?;
        for &field in &queues {
            initial.push(outbound::empty_queue(field, span));
        }
        initial.push(return_model(node, model, 0, &queues));
        let initialize = format!("{prefix}init_{index}");
        items.push(Item::Fn(FnItem {
            name: ident(&initialize, span),
            type_params: Vec::new(),
            params: widget_input_params(node),
            ret: model_type_ann.clone(),
            body: Block {
                stmts: initial,
                span,
            },
            span,
            receiver: Receiver::Free,
            owner: None,
            script: false,
            proto: false,
            test_attribute: None,
        }));
        output.initialize = Some(initialize);
    }

    let handler_prefix = format!("{prefix}handler_");
    let input_names: Vec<String> = widget_input_params(node)
        .into_iter()
        .map(|p| p.name.name)
        .collect();
    // PLAN-984 B-EDIT: a child component (`index > 0`) importing a large shared
    // Store (>24 `St_*` handlers) only needs the transitive closure of `St_*`
    // handlers called by its own handlers — omitting dead `St_*` duplicates
    // across sibling panels cuts MirModule size ~4x while keeping the root
    // component's full `St_*` surface intact.
    let child_store_keep: Option<BTreeSet<String>> = if matches!(filter, WidgetRuntimeFilter::EagerAll)
        && index > 0
        && !node.imported_stores.is_empty()
        && node.handlers.iter().filter(|h| h.msg.starts_with("St_")).count() > 24
    {
        Some(reachable_child_store_handlers(node))
    } else {
        None
    };
    let mut emitted_handlers: Vec<(String, FnItem, Vec<bool>)> = Vec::new();
    let mut thin_aliases: Vec<(String, String)> = Vec::new();
    let mut store_targets: BTreeMap<String, (String, Vec<TypeAnn>)> = BTreeMap::new();
    for (ordinal, handler) in node.handlers.iter().enumerate() {
        if unit_callback(node, handler).is_some()
            || unit_callback_literal(node, handler).is_some()
            || passthrough_callback(node, handler).is_some()
        {
            continue;
        }
        match filter {
            WidgetRuntimeFilter::EagerAll => {}
            WidgetRuntimeFilter::LazyStartup { eager_handlers, .. } => {
                let keep = handler.msg.starts_with("__")
                    || eager_handlers
                        .get(comp_key)
                        .is_some_and(|set| set.contains(&handler.msg));
                if !keep {
                    // Root store messages are also directly dispatchable by the
                    // package host. Publish lazy entries without compiling their bodies.
                    if index == 0 || !handler.msg.starts_with("St_") {
                        let target_message = thin_store_delegation(handler)
                            .map(str::to_owned)
                            .unwrap_or_else(|| handler.msg.clone());
                        output.lazy_handlers.push(AgeWidgetRuntimeLazyHandler {
                            message: handler.msg.clone(),
                            target_message,
                        });
                    }
                    continue;
                }
            }
            WidgetRuntimeFilter::SingleHandler { keep_handlers, .. } => {
                if !keep_handlers.contains(&handler.msg) {
                    continue;
                }
            }
        }
        if let Some(keep) = &child_store_keep {
            if handler.msg.starts_with("St_") && !keep.contains(&handler.msg) {
                continue;
            }
        }
        // PLAN-984 B-EDIT: pure 1-line thin delegation `.Foo(a) -> { store.Bar(a) }`
        // aliases directly to `St_Bar`'s emitted transition function (zero duplicate MIR).
        if let Some(target_msg) = thin_store_delegation(handler) {
            let target_allowed = match filter {
                WidgetRuntimeFilter::EagerAll => true,
                WidgetRuntimeFilter::LazyStartup { eager_handlers, .. } => {
                    target_msg.starts_with("__")
                        || eager_handlers
                            .get(comp_key)
                            .is_some_and(|set| set.contains(target_msg))
                }
                WidgetRuntimeFilter::SingleHandler { keep_handlers, .. } => {
                    keep_handlers.contains(target_msg)
                }
            };
            if target_allowed
                && node.handlers.iter().any(|h| h.msg == target_msg && h.params.len() == handler.params.len())
            {
                thin_aliases.push((handler.msg.clone(), target_msg.to_string()));
                continue;
            }
        }
        let unsupported = |stage: &str| {
            vec![text_diag(
                "source.age.widget-runtime-handler",
                format!(
                    "cannot emit a checked widget transition for handler `{}` ({stage})",
                    handler.msg
                ),
                handler.span,
            )]
        };
        // PLAN-110：带载荷的通道调用（子组件 → 父消息）不再是不可发射——
        // 过渡体末尾把「通道名 + 文本化实参」压进出站 tape，运行期
        // `children.rs::outgoing` 解出 (name, payload) 后按 site.channels 投递。

        let Some(Item::Fn(function)) =
            handler_check_fn(node, index, ordinal, &handler_prefix, true).transpose()?
        else {
            if let Some(diag) = fixed_array_resize_diag(node, handler) {
                return Err(vec![diag]);
            }
            return Err(unsupported("check function"));
        };
        let str_owned_fields: Vec<bool> = function
            .body
            .stmts
            .iter()
            .take(node.fields.len())
            .map(|stmt| match stmt {
                Stmt::Let { ann: Some(ty), .. } => ty.kind == TypeRef::Builtin(TypeWord::StrOwned),
                _ => false,
            })
            .collect();
        let Some(mut function) = model_transition(node, &model_param, model, &queues, function) else {
            return Err(unsupported("model transition"));
        };
        // PLAN-110：通道调用 → 出站 tape（消息名 = 通道参数名，实参按 str 文本化）。
        if !handler.channel_calls.is_empty() {
            // 作者形参名 → 过渡函数的卫生形参名（`{prefix}{node}_{ordinal}_{i}`）。
            let param_subs: Vec<(String, String)> = handler
                .params
                .iter()
                .enumerate()
                .map(|(i, (name, _))| {
                    (name.clone(), format!("{handler_prefix}{index}_{ordinal}_{i}"))
                })
                .collect();
            // PLAN-110: a call nested in a branch/loop is queued where the author wrote
            // it, so its guard binds it; only unconditional calls go to the end.
            let model = model_param.name.name.as_str();
            let nested = expand_nested_channel_tape(&mut function.body.stmts, &handler.channel_calls, &param_subs, model);
            let tape: Vec<Stmt> = handler
                .channel_calls
                .iter()
                .filter(|call| !nested.contains(&call.span.start))
                .flat_map(|call| channel_tape_stmts_typed(call, &param_subs, model))
                .collect();
            let at = function.body.stmts.len().saturating_sub(1);
            for (offset, stmt) in tape.into_iter().enumerate() {
                function.body.stmts.insert(at + offset, stmt);
            }
        }
        let payload_tys: Vec<TypeAnn> = function
            .params
            .iter()
            .skip(input_names.len() + 1)
            .map(|p| p.ty.clone())
            .collect();
        store_targets.insert(
            handler.msg.clone(),
            (function.name.name.clone(), payload_tys),
        );
        emitted_handlers.push((handler.msg.clone(), function, str_owned_fields));
    }
    // PLAN-984 B-EDIT: resolve multi-hop thin alias chains (e.g.
    // `ActQuit -> St_ActQuit -> St_CloseRequest`) transitively and populate
    // `store_targets` BEFORE expanding `__age_store_call_*` markers so both
    // external dispatches and internal store self-calls reach the real fn.
    let alias_map: BTreeMap<String, String> = thin_aliases.iter().cloned().collect();
    let mut resolved_aliases: Vec<(String, String)> = Vec::with_capacity(thin_aliases.len());
    for (msg, target_msg) in thin_aliases {
        let mut cur = target_msg.as_str();
        for _ in 0..16 {
            if let Some(next) = alias_map.get(cur) {
                cur = next.as_str();
            } else {
                break;
            }
        }
        if let Some((target_fn, payload_tys)) = store_targets.get(cur).cloned() {
            store_targets.insert(msg.clone(), (target_fn.clone(), payload_tys));
            resolved_aliases.push((msg, target_fn));
        }
    }
    for (msg, mut function, str_owned_fields) in emitted_handlers {
        let mut seq = 0usize;
        expand_store_call_markers(
            &mut function.body.stmts,
            node,
            model,
            &queues,
            &input_names,
            &str_owned_fields,
            &store_targets,
            false,
            &mut seq,
        );
        output.handlers.push(AgeWidgetRuntimeHandler {
            message: msg,
            function: function.name.name.clone(),
        });
        items.push(Item::Fn(function));
    }
    for (msg, target_fn) in resolved_aliases {
        output.handlers.push(AgeWidgetRuntimeHandler {
            message: msg,
            function: target_fn,
        });
    }
    if !single_mode {
        for (ordinal, row) in node.members.iter().enumerate().filter(|(_, row)| row.watch_body.is_some()) {
            let (sources, immediate) = watch_sources(node, row)?;
            let Item::Fn(function) = watch_check_fn(node, index, ordinal, "__age_p_hidden_runtime_watch_", row)? else {
                unreachable!("watch projection emits a function");
            };
            let function = model_transition(node, &model_param, model, &queues, function)
                .ok_or_else(|| vec![text_diag("source.age.watch-model", "invalid checked watch transition", row.span)])?;
            output.watches.push(AgeWidgetRuntimeWatch { sources, immediate, function: function.name.name.clone() });
            items.push(Item::Fn(function));
        }
    }
    Ok(output)
}

/// PLAN-110: tape helpers (nested channel calls stay where the author wrote them).
fn channel_tape_stmts_typed(
    call: &crate::source::age_component::ComponentChannelCall,
    param_subs: &[(String, String)],
    model: &str,
) -> Vec<crate::source::ast::Stmt> {
    use crate::source::ast::{Arg, Expr, ExprKind, Stmt};
    let queue = crate::source::age_component::outbound::FIELD;
    let push = |value: Expr, span| Stmt::ExprStmt {
        span,
        value: Expr {
            span,
            kind: ExprKind::MethodCall {
                recv: Box::new(Expr { span, kind: ExprKind::Var(ident(queue, span)) }),
                name: ident("push", span),
                args: vec![Arg::Pos(value)],
                instance: None,
            },
        },
    };
    let mut tape = Vec::new();
    let span = call.span;
    tape.push(push(Expr { span, kind: ExprKind::StrLit(call.channel.clone()) }, span));
    for arg in &call.args {
        let mut value = arg.clone();
        subst_tape_params(&mut value, param_subs, Some(model));
        let text = Expr {
            span: value.span,
            kind: ExprKind::Call { callee: ident("__fstr", value.span), args: vec![Arg::Pos(value)] },
        };
        tape.push(push(text, arg.span));
    }
    tape
}

/// PLAN-110: expand the placeholders of branch/loop-nested channel calls (an empty
/// string literal statement sharing the call span) into outbound tape at that position.
/// Returns the span starts of the calls it expanded; those are not appended to the end.
fn expand_nested_channel_tape(
    stmts: &mut Vec<crate::source::ast::Stmt>,
    calls: &[crate::source::age_component::ComponentChannelCall],
    param_subs: &[(String, String)],
    model: &str,
) -> Vec<usize> {
    use crate::source::ast::{ExprKind, Stmt};
    type Calls<'a> = &'a [crate::source::age_component::ComponentChannelCall];
    fn expand(stmts: &mut Vec<Stmt>, calls: Calls<'_>, param_subs: &[(String, String)], model: &str) -> Vec<usize> {
        let mut nested = Vec::new();
        let mut out = Vec::with_capacity(stmts.len());
        for mut stmt in stmts.drain(..) {
            match &mut stmt {
                Stmt::If { then, els, .. } => {
                    nested.extend(expand(&mut then.stmts, calls, param_subs, model));
                    if let Some(els) = els {
                        nested.extend(expand(&mut els.stmts, calls, param_subs, model));
                    }
                }
                Stmt::While { body, .. } | Stmt::Loop { body, .. } | Stmt::ForIn { body, .. } => {
                    nested.extend(expand(&mut body.stmts, calls, param_subs, model));
                }
                Stmt::Try { body, finally, .. } => {
                    nested.extend(expand(&mut body.stmts, calls, param_subs, model));
                    if let Some(finally) = finally {
                        nested.extend(expand(&mut finally.stmts, calls, param_subs, model));
                    }
                }
                _ => {}
            }
            let placeholder = match &stmt {
                Stmt::ExprStmt { value, span } => {
                    matches!(value.kind, ExprKind::StrLit(ref text) if text.is_empty()).then_some(*span)
                }
                _ => None,
            };
            if let Some(call) = placeholder.and_then(|span| {
                calls.iter().find(|call| call.span.start == span.start && call.span.end == span.end)
            }) {
                out.extend(channel_tape_stmts_typed(call, param_subs, model));
                nested.push(call.span.start);
                continue;
            }
            out.push(stmt);
        }
        *stmts = out;
        nested
    }
    expand(stmts, calls, param_subs, model)
}

fn context_handler(node: &ComponentNode) -> Result<Option<String>, Vec<Diagnostic>> {
    let mut rows = node.members.iter()
        .filter(|row| row.role == "bind" && row.name == WIDGET_CONTEXT_BINDING);
    let Some(row) = rows.next() else { return Ok(None) };
    let fail = || vec![text_diag("source.age.widget-context",
        "widget:context must bind one handler that stores the str token and int width in model fields",
        row.span)];
    if rows.next().is_some() {
        return Err(fail());
    }
    let name = row.text.as_ref().ok_or_else(fail)?;
    let handler = node.handlers.iter().find(|handler| &handler.msg == name).ok_or_else(fail)?;
    let Some(message) = node.messages.iter().find(|message| &message.name == name) else {
        return Err(fail());
    };
    if handler.body_foreign || !handler.channel_calls.is_empty() || message.payload != ["str", "int"]
        || handler.stmts.len() != 2 || handler.params.len() != 2
    {
        return Err(fail());
    }
    for ((param, _), ty) in handler.params.iter().zip(["str", "int"]) {
        // PLAN-1135: a widget that keeps guards for the old VM lanes is
        // specialized for them, and its text fields are then spelled `Str`,
        // the old name of the same type.
        let same_type = |field: &str| field == ty || (ty == "str" && field == "Str");
        let stores = handler.stmts.iter().any(|stmt| {
            let ComponentStmt::Assign(assign) = stmt else { return false };
            matches!(&assign.rhs.kind, ExprKind::Var(value) if &value.name == param)
                && node.fields.iter().any(|field| field.name == assign.field && field.mutable && same_type(&field.ty))
        });
        if !stores {
            return Err(fail());
        }
    }
    Ok(Some(name.clone()))
}

/// PLAN-1135: `"widget:viewport"` names a handler taking one str. Unlike the context
/// binding the payload is not fixed by the compiler, so the handler body is the author's.
fn viewport_handler(node: &ComponentNode) -> Result<Option<String>, Vec<Diagnostic>> {
    let mut rows = node.members.iter()
        .filter(|row| row.role == "bind" && row.name == WIDGET_VIEWPORT_BINDING);
    let Some(row) = rows.next() else { return Ok(None) };
    let fail = || vec![text_diag("source.age.widget-viewport",
        "widget:viewport must bind one handler that takes a str payload",
        row.span)];
    if rows.next().is_some() {
        return Err(fail());
    }
    let name = row.text.as_ref().ok_or_else(fail)?;
    node.handlers.iter().find(|handler| &handler.msg == name).ok_or_else(fail)?;
    let message = node.messages.iter().find(|message| &message.name == name).ok_or_else(fail)?;
    if message.payload != ["str"] {
        return Err(fail());
    }
    Ok(Some(name.clone()))
}

fn watch_sources(
    node: &ComponentNode,
    row: &ComponentMemberRow,
) -> Result<(Vec<AgeWidgetWatchSource>, bool), Vec<Diagnostic>> {
    let mut immediate = false;
    let mut sources = Vec::new();
    for (source, &span) in row.sources.iter().zip(&row.source_spans) {
        let name = match source.split_once('.') {
            Some((name, "immediate")) => {
                immediate = true;
                name
            }
            // Typed widget values compare by content across frame publications.
            Some((name, "deep")) => name,
            Some((_, modifier)) => return Err(vec![text_diag(
                "source.age.watch-modifier", format!("unsupported watch modifier `{modifier}`"), span,
            )]),
            None => source,
        };
        if let Some(index) = node.fields.iter().position(|field| field.name == name) {
            sources.push(AgeWidgetWatchSource::Model(index));
        } else {
            let index = widget_value_params(node).iter()
                .filter(|param| widget_prop_type(param).is_some())
                .position(|param| param.name == name)
                .ok_or_else(|| vec![text_diag(
                    "source.age.member-field", format!("unknown watch source `{name}`"), span,
                )])?;
            sources.push(AgeWidgetWatchSource::Property(index));
        }
    }
    Ok((sources, immediate))
}

fn model_transition(
    node: &ComponentNode,
    model_param: &Param,
    model: &Ident,
    queues: &[&str],
    mut function: FnItem,
) -> Option<FnItem> {
    let mut args = widget_input_params(node);
    args.push(model_param.clone());
    function.params.splice(..0, args);
    // Keep the checked body between a snapshot of the prior model and a
    // whole-model return.
    for (stmt, field) in function.body.stmts.iter_mut().zip(&node.fields) {
        let Stmt::Let { name, ann: Some(ty), value, .. } = stmt else { return None };
        if name.name != local_name(0, &field.name) {
            return None;
        }
        *value = widget_model_field(
            &model_param.name, &field.name, field.span, field.span,
            ty.kind == TypeRef::Builtin(TypeWord::StrOwned),
        );
    }
    let missing_queues: Vec<Stmt> = queues
        .iter()
        .filter(|&&field| {
            !function
                .body
                .stmts
                .iter()
                .any(|stmt| matches!(stmt, Stmt::Let { name, .. } if name.name == field))
        })
        .map(|&field| outbound::empty_queue(field, model.span))
        .collect();
    if !missing_queues.is_empty() {
        let insert_at = node.fields.len().min(function.body.stmts.len().saturating_sub(1));
        function.body.stmts.splice(insert_at..insert_at, missing_queues);
    }
    let last @ Stmt::Return { .. } = function.body.stmts.last_mut()? else { return None };
    *last = return_model(node, model, 0, queues);
    function.ret = model_param.ty.clone();
    Some(function)
}

pub(super) fn runtime_model_param(node: &ComponentNode, index: usize, has_navigation: bool) -> Option<Param> {
    let span = node.head_span;
    (!node.fields.is_empty() || has_navigation).then(|| Param {
        name: ident(format!("{AGE_PACKAGE_HIDDEN_PREFIX}runtime_model"), span),
        ty: TypeAnn {
            kind: TypeRef::Record(ident(
                format!("{AGE_PACKAGE_HIDDEN_PREFIX}runtime_model_{index}"),
                span,
            )),
            span,
        },
        mode: ParamMode::Default,
        default: None,
        span,
    })
}

pub(crate) fn runtime_computed_name(index: usize, field: &str) -> String {
    format!("{AGE_PACKAGE_HIDDEN_PREFIX}runtime_computed_{index}_{field}")
}

pub(super) fn model_record(node: &ComponentNode, model: &Ident, queues: &[&str]) -> Result<TypeItem, Vec<Diagnostic>> {
    let mut fields = node.fields.iter().map(|field| {
        Ok(FieldDecl {
            name: ident(&field.name, field.span),
            ty: model_type(field, true)?,
            readonly: false,
            span: field.span,
        })
    }).collect::<Result<Vec<_>, Vec<Diagnostic>>>()?;
    for &field in queues {
        fields.push(FieldDecl { name: ident(field, model.span), ty: outbound::queue_type(model.span), readonly: false, span: model.span });
    }
    Ok(TypeItem {
        name: model.clone(),
        type_params: Vec::new(),
        instance: None,
        conforms: Vec::new(),
        spec_memberships: Vec::new(),
        fields,
        methods: Vec::new(),
        span: model.span,
    })
}

pub(super) fn return_model(node: &ComponentNode, model: &Ident, instance: usize, queues: &[&str]) -> Stmt {
    let mut fields: Vec<_> = node
        .fields
        .iter()
        .map(|field| NamedCtorField {
            name: ident(&field.name, field.span),
            value: variable(&ident(local_name(instance, &field.name), field.span)),
            span: field.span,
        })
        .collect();
    for &field in queues {
        let name = ident(field, model.span);
        fields.push(NamedCtorField {
            value: variable(&name),
            name,
            span: model.span,
        });
    }
    Stmt::Return {
        span: model.span,
        value: Expr {
            span: model.span,
            kind: ExprKind::CtorNamed {
                ty: model.clone(),
                args: Vec::new(),
                fields,
            },
        },
    }
}

fn fixed_array_resize_diag_walk(
    stmts: &[ComponentStmt],
    fields: &BTreeSet<&str>,
    mut shadowed: BTreeSet<String>,
) -> Option<Diagnostic> {
    for stmt in stmts {
        match stmt {
            ComponentStmt::Let { name, .. } => {
                shadowed.insert(name.name.clone());
            }
            ComponentStmt::Call { call, .. } | ComponentStmt::Effect { value: call, .. } => {
                if let ExprKind::MethodCall { recv, name, .. }
                | ExprKind::Method { recv, name, .. } = &call.kind
                {
                    if matches!(
                        name.name.as_str(),
                        "push" | "insert" | "pop" | "remove" | "clear"
                    ) {
                        let target = match &recv.kind {
                            ExprKind::Field { base, name: field }
                                if matches!(&base.kind, ExprKind::Var(id) if id.name == "self")
                                    && fields.contains(field.name.as_str()) =>
                            {
                                Some(field.name.as_str())
                            }
                            ExprKind::Var(id)
                                if !shadowed.contains(&id.name)
                                    && fields.contains(id.name.as_str()) =>
                            {
                                Some(id.name.as_str())
                            }
                            _ => None,
                        };
                        if let Some(field) = target {
                            return Some(text_diag(
                                "source.array-size",
                                format!(
                                    "fixed-length array field `{field}` cannot be resized with `{}`",
                                    name.name
                                ),
                                name.span,
                            ));
                        }
                    }
                }
            }
            ComponentStmt::If { then, els, .. } => {
                if let Some(d) = fixed_array_resize_diag_walk(then, fields, shadowed.clone()) {
                    return Some(d);
                }
                if let Some(els) = els {
                    if let Some(d) = fixed_array_resize_diag_walk(els, fields, shadowed.clone()) {
                        return Some(d);
                    }
                }
            }
            ComponentStmt::For { name, body, .. } => {
                let mut inner = shadowed.clone();
                inner.insert(name.name.clone());
                if let Some(d) = fixed_array_resize_diag_walk(body, fields, inner) {
                    return Some(d);
                }
            }
            ComponentStmt::While { body, .. } => {
                if let Some(d) = fixed_array_resize_diag_walk(body, fields, shadowed.clone()) {
                    return Some(d);
                }
            }
            ComponentStmt::Try { body, catch, .. } => {
                if let Some(d) = fixed_array_resize_diag_walk(body, fields, shadowed.clone()) {
                    return Some(d);
                }
                if let Some(d) = fixed_array_resize_diag_walk(catch, fields, shadowed.clone()) {
                    return Some(d);
                }
            }
            _ => {}
        }
    }
    None
}

fn fixed_array_resize_diag(node: &ComponentNode, handler: &ComponentHandler) -> Option<Diagnostic> {
    let fields: BTreeSet<&str> = node
        .fields
        .iter()
        .filter(|field| {
            matches!(
                model_type(field, true),
                Ok(TypeAnn {
                    kind: TypeRef::FixedArr { .. },
                    ..
                })
            )
        })
        .map(|field| field.name.as_str())
        .collect();
    if fields.is_empty() {
        return None;
    }
    let shadowed: BTreeSet<String> = handler.params.iter().map(|(name, _)| name.clone()).collect();
    fixed_array_resize_diag_walk(&handler.stmts, &fields, shadowed)
}

fn collect_store_call_targets(stmts: &[ComponentStmt], out: &mut BTreeSet<String>) {
    for stmt in stmts {
        match stmt {
            ComponentStmt::Effect { value, .. } | ComponentStmt::Call { call: value, .. } => {
                if let ExprKind::Call { callee, .. } = &value.kind {
                    if let Some(target) = callee.name.strip_prefix(STORE_CALL_MARKER) {
                        out.insert(target.to_string());
                    }
                }
            }
            ComponentStmt::If { then, els, .. } => {
                collect_store_call_targets(then, out);
                if let Some(els) = els {
                    collect_store_call_targets(els, out);
                }
            }
            ComponentStmt::While { body, .. } | ComponentStmt::For { body, .. } => {
                collect_store_call_targets(body, out);
            }
            ComponentStmt::Try { body, catch, .. } => {
                collect_store_call_targets(body, out);
                collect_store_call_targets(catch, out);
            }
            _ => {}
        }
    }
}

fn reachable_child_store_handlers(node: &ComponentNode) -> BTreeSet<String> {
    let mut keep = BTreeSet::new();
    for handler in &node.handlers {
        if !handler.msg.starts_with("St_") {
            collect_store_call_targets(&handler.stmts, &mut keep);
        }
    }
    loop {
        let before = keep.len();
        let current: Vec<String> = keep.iter().cloned().collect();
        for msg in current {
            if let Some(handler) = node.handlers.iter().find(|h| h.msg == msg) {
                collect_store_call_targets(&handler.stmts, &mut keep);
            }
        }
        if keep.len() == before {
            break;
        }
    }
    keep
}

fn thin_store_delegation(handler: &ComponentHandler) -> Option<&str> {
    if !handler.channel_calls.is_empty() || handler.stmts.len() != 1 {
        return None;
    }
    let ComponentStmt::Effect { value, .. } = &handler.stmts[0] else {
        return None;
    };
    let ExprKind::Call { callee, args } = &value.kind else {
        return None;
    };
    let target = callee.name.strip_prefix(STORE_CALL_MARKER)?;
    if args.len() != handler.params.len() {
        return None;
    }
    for (arg, (param, _)) in args.iter().zip(&handler.params) {
        match arg {
            Arg::Pos(Expr { kind: ExprKind::Var(v), .. }) if v.name == *param => {}
            _ => return None,
        }
    }
    Some(target)
}

#[allow(clippy::too_many_arguments)]
fn expand_store_call_markers(
    stmts: &mut Vec<Stmt>,
    node: &ComponentNode,
    model: &Ident,
    queues: &[&str],
    input_names: &[String],
    str_owned_fields: &[bool],
    targets: &BTreeMap<String, (String, Vec<TypeAnn>)>,
    preserve_on_unwind: bool,
    seq: &mut usize,
) {
    let mut out = Vec::with_capacity(stmts.len());
    for mut stmt in stmts.drain(..) {
        match &mut stmt {
            Stmt::If { then, els, .. } => {
                expand_store_call_markers(&mut then.stmts, node, model, queues, input_names, str_owned_fields, targets, preserve_on_unwind, seq);
                if let Some(els) = els {
                    expand_store_call_markers(&mut els.stmts, node, model, queues, input_names, str_owned_fields, targets, preserve_on_unwind, seq);
                }
            }
            Stmt::While { body, .. } | Stmt::Loop { body, .. } | Stmt::ForIn { body, .. } => {
                expand_store_call_markers(&mut body.stmts, node, model, queues, input_names, str_owned_fields, targets, preserve_on_unwind, seq);
            }
            Stmt::Try {
                body,
                catch,
                finally,
                ..
            } => {
                expand_store_call_markers(&mut body.stmts, node, model, queues, input_names, str_owned_fields, targets, true, seq);
                if let Some(catch) = catch {
                    expand_store_call_markers(&mut catch.body.stmts, node, model, queues, input_names, str_owned_fields, targets, preserve_on_unwind, seq);
                }
                if let Some(finally) = finally {
                    expand_store_call_markers(&mut finally.stmts, node, model, queues, input_names, str_owned_fields, targets, preserve_on_unwind, seq);
                }
            }
            _ => {}
        }
        let replacement = if let Stmt::ExprStmt { value, span } = &stmt {
            if let ExprKind::Call { callee, args } = &value.kind {
                callee
                    .name
                    .strip_prefix(STORE_CALL_MARKER)
                    .and_then(|target_msg| targets.get(target_msg))
                    .map(|(target_fn, param_tys)| (target_fn.clone(), param_tys.clone(), args.clone(), *span))
            } else {
                None
            }
        } else {
            None
        };
        let Some((target_fn, param_tys, args, span)) = replacement else {
            out.push(stmt);
            continue;
        };
        let call_id = *seq;
        *seq += 1;
        // 1) Evaluate call args into typed locals BEFORE moving model fields into Model { ... }.
        let mut arg_locals = Vec::with_capacity(args.len());
        for (ai, arg) in args.into_iter().enumerate() {
            let expr = match arg {
                Arg::Pos(e) | Arg::MovePos(e) | Arg::Named { value: e, .. } => e,
            };
            let local_ident = ident(format!("__age_sc_a_{call_id}_{ai}"), span);
            out.push(Stmt::Let {
                kw: span,
                name: local_ident.clone(),
                ann: param_tys.get(ai).cloned(),
                mutable: false,
                value: expr,
                span,
            });
            arg_locals.push(local_ident);
        }
        // 2) Pack current field locals + queues into Model { ... } and call target transition fn.
        // Inside `try { ... }`, a throw before Step 3 unpacks would leave moved
        // state slots dead on `catch` -> handler return; snapshot via `let` so
        // `resolve.rs::is_age_state_slot` clones owned slots while scalars copy.
        let mut fields: Vec<NamedCtorField> = node
            .fields
            .iter()
            .enumerate()
            .map(|(fi, field)| {
                let src_ident = ident(local_name(0, &field.name), field.span);
                let val_ident = if preserve_on_unwind {
                    let snap = ident(format!("__age_sc_f_{call_id}_{fi}"), field.span);
                    out.push(Stmt::Let {
                        kw: field.span,
                        name: snap.clone(),
                        ann: None,
                        mutable: false,
                        value: variable(&src_ident),
                        span: field.span,
                    });
                    snap
                } else {
                    src_ident
                };
                NamedCtorField {
                    name: ident(&field.name, field.span),
                    value: variable(&val_ident),
                    span: field.span,
                }
            })
            .collect();
        for &queue in queues.iter() {
            // Sibling handlers always initialize fresh empty outbound queues and never
            // read `model.<queue>`. Passing an empty queue keeps the caller's accumulated
            // queue intact and unmoved (even inside `try`).
            fields.push(NamedCtorField {
                value: Expr {
                    span,
                    kind: ExprKind::ArrayLit(Vec::new()),
                },
                name: ident(queue, span),
                span,
            });
        }
        let mut call_args: Vec<Arg> = input_names
            .iter()
            .map(|n| Arg::Pos(variable(&ident(n, span))))
            .collect();
        call_args.push(Arg::Pos(Expr {
            span,
            kind: ExprKind::CtorNamed {
                ty: model.clone(),
                args: Vec::new(),
                fields,
            },
        }));
        for (index, local) in arg_locals.into_iter().enumerate() {
            let value = variable(&local);
            let owns_text = param_tys
                .get(index)
                .is_some_and(|ty| ty.kind == TypeRef::Builtin(TypeWord::StrOwned));
            // A transition owns its text payload and releases it on return or
            // unwind. Pass an owned expression and keep the argument snapshot
            // available for the caller's own cleanup.
            let value = if owns_text {
                Expr {
                    span,
                    kind: ExprKind::Method {
                        recv: Box::new(value),
                        name: ident("clone", span),
                        args: Vec::new(),
                    },
                }
            } else {
                value
            };
            call_args.push(Arg::Pos(value));
        }
        let ret_ident = ident(format!("__age_sc_m_{call_id}"), span);
        out.push(Stmt::Let {
            kw: span,
            name: ret_ident.clone(),
            ann: None,
            mutable: false,
            value: Expr {
                span,
                kind: ExprKind::Call {
                    callee: ident(&target_fn, span),
                    args: call_args,
                },
            },
            span,
        });
        // 3) Unpack updated fields + queues back into the current handler's locals.
        for (fi, field) in node.fields.iter().enumerate() {
            let is_str = str_owned_fields.get(fi).copied().unwrap_or(false);
            out.push(Stmt::Assign {
                target: AssignTarget {
                    base: ident(local_name(0, &field.name), field.span),
                    path: Vec::new(),
                },
                value: widget_model_field(&ret_ident, &field.name, field.span, field.span, is_str),
                span,
            });
        }
        for (qi, &queue) in queues.iter().enumerate() {
            let item_ident = ident(format!("__age_sc_qi_{call_id}_{qi}"), span);
            out.push(Stmt::ForIn {
                var: item_ident.clone(),
                value: None,
                iter: Expr {
                    span,
                    kind: ExprKind::Field {
                        base: Box::new(variable(&ret_ident)),
                        name: ident(queue, span),
                    },
                },
                body: Block {
                    stmts: vec![Stmt::ExprStmt {
                        span,
                        value: Expr {
                            span,
                            kind: ExprKind::MethodCall {
                                recv: Box::new(variable(&ident(queue, span))),
                                name: ident("push", span),
                                args: vec![Arg::Pos(Expr {
                                    span,
                                    kind: ExprKind::Method {
                                        recv: Box::new(variable(&item_ident)),
                                        name: ident("clone", span),
                                        args: Vec::new(),
                                    },
                                })],
                                instance: None,
                            },
                        },
                    }],
                    span,
                },
                span,
            });
        }
    }
    *stmts = out;
}

fn ident(name: impl Into<String>, span: Span) -> Ident {
    Ident {
        name: name.into(),
        span,
    }
}

fn variable(name: &Ident) -> Expr {
    Expr {
        span: name.span,
        kind: ExprKind::Var(name.clone()),
    }
}

/// PLAN-110：把出站 tape 实参里的作者形参名替换为过渡函数的卫生形参名。
fn subst_tape_params(
    e: &mut crate::source::ast::Expr,
    subs: &[(String, String)],
    model: Option<&str>,
) {
    use crate::source::ast::{Arg, ExprKind};
    match &mut e.kind {
        ExprKind::Var(id) => {
            if let Some((_, local)) = subs.iter().find(|(name, _)| *name == id.name) {
                id.name = local.clone();
            }
        }
        ExprKind::Field { base, .. } => {
            // `.field`（self 基座）= 本 widget 的 model 字段 → 过渡函数的 model 形参。
            if let (ExprKind::Var(id), Some(model)) = (&mut base.kind, model) {
                if id.name == "self" {
                    id.name = model.to_string();
                    return;
                }
            }
            subst_tape_params(base, subs, model)
        }
        ExprKind::Index { base, index } => {
            subst_tape_params(base, subs, model);
            subst_tape_params(index, subs, model);
        }
        ExprKind::Call { args, .. } | ExprKind::MethodCall { args, .. } | ExprKind::Method { args, .. } => {
            for arg in args {
                match arg {
                    Arg::Pos(value) | Arg::MovePos(value) | Arg::Named { value, .. } => {
                        subst_tape_params(value, subs, model)
                    }
                }
            }
        }
        _ => {}
    }
}
