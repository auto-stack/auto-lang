//! Executable widget view output. The authored control flow runs in the checked
//! package; renderers consume the resulting element, property and message rows.

use std::collections::{BTreeMap, BTreeSet};

use super::{
    resolve_tick_spelling, text_diag, widget_input_params, widget_runtime, AgeWidgetProperty,
    AgeWidgetRef, AgeWidgetRefs, Arg, BinOp,
    Block, ComponentNode, ComponentViewEntry, ComponentViewFor, ComponentViewItem, Diagnostic,
    Expr, ExprKind, FnItem, Ident, Item, PackagedAgeComponent, Receiver, Span, Stmt, TypeAnn,
    TypeRef, TypeWord, UnaryOp, ViewScope, AGE_PACKAGE_HIDDEN_PREFIX, FILE_LIST_BINDING,
    FILE_MUTATE_BINDING, FILE_OPEN_BINDING, TODO_SERVICE_BINDING, WIDGET_CONTEXT_BINDING, WIDGET_VIEWPORT_BINDING,
};
use crate::source::{
    age_component::{
        instance_stmts, payload_type, ComponentClassPart, ComponentEntryValue, ComponentScenario,
        FieldBinding,
    },
    ast::{AssignTarget, Param, ParamMode},
    packages::{PackageDiagnostic, PackageSyntax},
};

pub fn widget_view_fn_name_at(node: usize, instance: usize) -> String {
    format!("{AGE_PACKAGE_HIDDEN_PREFIX}widget_view_{node}_{instance}")
}

/// Recognize the binder-qualified helper that projects a live widget view.
pub fn is_widget_view_fn_symbol(symbol: &str) -> bool {
    let Some(name) = crate::source::packages::unqualified_fn_symbol(symbol) else {
        return false;
    };
    let Some((node, instance)) = name
        .strip_prefix(AGE_PACKAGE_HIDDEN_PREFIX)
        .and_then(|name| name.strip_prefix("widget_view_"))
        .and_then(|indices| indices.split_once('_'))
    else {
        return false;
    };
    let (Ok(node), Ok(instance)) = (node.parse::<usize>(), instance.parse::<usize>()) else {
        return false;
    };
    name == widget_view_fn_name_at(node, instance)
}

pub fn widget_timer_fn_name_at(node: usize, instance: usize, timer: usize) -> String {
    format!("{AGE_PACKAGE_HIDDEN_PREFIX}widget_timer_{node}_{instance}_{timer}")
}

pub(super) fn is_input_text_argument(expr: &Expr) -> bool {
    matches!(&expr.kind, ExprKind::Var(id) if id.name == "$event")
        || matches!(
            &expr.kind,
            ExprKind::Field { base, name }
                if name.name == "value"
                    && matches!(
                        &base.kind,
                        ExprKind::Field { base: root, name: mid }
                            if mid.name == "target"
                                && matches!(
                                    &root.kind,
                                    ExprKind::Var(id)
                                        if id.name == "nevent" || id.name == "$event"
                                )
                    )
        )
}

/// PLAN-1190（020/030 真语料）：原生媒体/进度条视图事件位置实参 `$0`
/// （CST 投影为 `n0`）——`video.onmediaobserved` 携带 JSON 文本，`progress.onseek`
/// 携带浮点比例。
pub(super) fn is_positional_event_arg(element_tag: &str, key: &str, expr: &Expr) -> bool {
    matches!(&expr.kind, ExprKind::Var(id) if id.name == "n0")
        && ((element_tag == "video" && key == "onmediaobserved")
            || (element_tag == "progress" && key == "onseek"))
}

/// Input supplied by the native image surface when the event fires.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ImageSurfaceEventPayload {
    Wheel,
    Pan,
}

impl ImageSurfaceEventPayload {
    pub fn from_binding(tag: &str, key: &str) -> Option<Self> {
        if !matches!(tag, "image_surface" | "image-surface" | "imagesurface") {
            return None;
        }
        match key {
            "onwheel" => Some(Self::Wheel),
            "onpan" => Some(Self::Pan),
            _ => None,
        }
    }

    pub(super) fn matches_arguments(self, args: &[Arg]) -> bool {
        match (self, args) {
            (Self::Wheel, [Arg::Pos(value)]) => {
                matches!(&value.kind, ExprKind::Field { base, name }
                    if name.name == "deltaY"
                        && matches!(&base.kind, ExprKind::Var(name) if name.name == "nevent"))
            }
            (Self::Pan, [Arg::Pos(dx), Arg::Pos(dy), Arg::Pos(phase)]) => {
                [dx, dy, phase].into_iter().zip(["n0", "n1", "n2"]).all(|(value, slot)|
                    matches!(&value.kind, ExprKind::Var(name) if name.name == slot))
            }
            _ => false,
        }
    }

    pub(super) fn matches_types(self, payload: &[String]) -> bool {
        let expected: &[TypeWord] = match self {
            Self::Wheel => &[TypeWord::Float],
            Self::Pan => &[TypeWord::Float, TypeWord::Float, TypeWord::StrOwned],
        };
        payload.iter().map(|ty| payload_type(ty)).eq(expected.iter().copied().map(Some))
    }
}

pub(super) fn add_widget_views(
    components: &[PackagedAgeComponent],
    units: &mut BTreeMap<String, PackageSyntax>,
    refs: &AgeWidgetRefs,
    entry: &str,
    scenario: &ComponentScenario,
) -> Result<(), PackageDiagnostic> {
    let targets: BTreeSet<_> = refs
        .values()
        .flatten()
        .map(|widget| (widget.module.as_str(), widget.node.as_str()))
        .collect();
    let instances = scenario.instances;
    let entry_node = components.iter().position(|component| component.module == entry);
    for (index, component) in components.iter().enumerate() {
        let node = &component.node;
        let sites = refs.get(&(component.module.clone(), node.name.name.clone()));
        let is_live_root = instances != 0 && Some(index) == entry_node;
        let handles_root_timers = is_live_root && node.members.iter().any(|row| row.role == "timer");
        let has_host_bindings = is_live_root && node.members.iter().any(|row| {
            row.role == "bind" && (matches!(row.name.as_str(), FILE_LIST_BINDING | FILE_MUTATE_BINDING | FILE_OPEN_BINDING | TODO_SERVICE_BINDING | WIDGET_CONTEXT_BINDING | WIDGET_VIEWPORT_BINDING)
                || row.name.trim_matches('"').starts_with("storage:"))
        });
        if node.view.exit != "view"
            // PLAN-118（T-03 真窗）：**widget live 根组件恒发视图**——它是宿主
            // 实际渲染的入口，不靠子站点/定时器/宿主绑定来「证明被使用」。
            // 此前只按 sites/targets/timers/bindings 选发，031-paint（storage
            // 已被 prep 改写为状态字段、无 timer、无人引用）的入口视图整体
            // 缺席，真窗装载报 "entry component has no checked view"。惰性
            // view-data 字段在属性值位已按只读内联，根部同样放行。
            || (!node.view_data.is_empty() && !(is_live_root && node.legacy_widget))
            || (!is_live_root
                && !handles_root_timers
                && !has_host_bindings
                && sites.is_none()
                && !targets.contains(&(component.module.as_str(), node.name.name.as_str())))
        {
            continue;
        }
        let sites = sites.map_or(&[][..], Vec::as_slice);
        let program = &mut units
            .get_mut(&component.module)
            .expect("widget module")
            .program;
        add_component_views(node, index, sites, scenario, handles_root_timers, &mut program.items)
            .map_err(|mut diagnostics| PackageDiagnostic {
                module: component.module.clone(),
                function: None,
                diagnostic: diagnostics.remove(0),
            })?;
    }
    Ok(())
}

fn add_component_views(
    node: &ComponentNode,
    index: usize,
    sites: &[AgeWidgetRef],
    scenario: &ComponentScenario,
    handles_root_timers: bool,
    items: &mut Vec<Item>,
) -> Result<(), Vec<Diagnostic>> {
    let span = node.head_span;
    let model = ident(&format!("{AGE_PACKAGE_HIDDEN_PREFIX}view_model"), span);
    let record = ident(&format!("{AGE_PACKAGE_HIDDEN_PREFIX}view_model_{index}"), span);
    let snapshot = node.legacy_widget
        && !node.fields.is_empty()
        && !node.members.iter().any(|member| member.role == "computed");
    let scenario = resolve_tick_spelling(scenario, node);
    if snapshot {
        items.push(Item::Type(widget_runtime::model_record(node, &record, &[])?));
    }
    let timers = if handles_root_timers {
        widget_runtime::timer_declarations(node)?
    } else {
        Vec::new()
    };
    for instance in 0..scenario.instances.max(1) {
        let symbol = widget_view_fn_name_at(index, instance);
        let params = widget_input_params(node);
        let state = FieldBinding::state_at(index, instance, node);
        let binding = if snapshot { FieldBinding::runtime_at(index, node, &model) } else { state };
        let mut view_params = params.clone();
        if snapshot {
            view_params.push(Param {
                name: model.clone(),
                ty: TypeAnn { kind: TypeRef::Record(record.clone()), span },
                mode: ParamMode::Default,
                default: None,
                span,
            });
        }
        let (mut views, _) = build_view(node, &symbol, sites, binding, view_params)?;
        let Some(Item::Fn(mut view)) = views.pop() else {
            unreachable!("checked view builder ends with the entry function");
        };
        items.extend(views);
        for (timer, (row, _)) in timers.iter().enumerate() {
            if let Some(value) = &row.value {
                let name = widget_timer_fn_name_at(index, instance, timer);
                items.push(widget_runtime::timer_guard(node, &name, value, state, &params)?);
            }
        }
        if snapshot {
            // Replay the checked model once per view call. The view reads the
            // resulting fields, so adding a read does not duplicate the handlers.
            let replay = ident(&format!("{symbol}_replay"), span);
            let ty = TypeAnn { kind: TypeRef::Record(record.clone()), span };
            let mut stmts = instance_stmts(instance, index, node, &scenario, &Default::default(), true)?;
            stmts.push(widget_runtime::return_model(node, &record, instance, &[]));
            items.push(Item::Fn(FnItem {
                name: replay.clone(),
                type_params: Vec::new(),
                params,
                ret: ty.clone(),
                body: Block { stmts, span },
                span,
                receiver: Receiver::Free,
                owner: None,
                script: false,
                proto: false,
                test_attribute: None,
            }));
            view.params.pop();
            view.body.stmts.insert(0, Stmt::Let {
                kw: span,
                span,
                name: model.clone(),
                ann: Some(ty),
                mutable: false,
                value: Expr { span, kind: ExprKind::Call { callee: replay, args: state.widget_args(span) } },
            });
        }
        items.push(Item::Fn(view));
    }
    Ok(())
}

pub(super) fn build_view(
    node: &ComponentNode,
    symbol: &str,
    sites: &[AgeWidgetRef],
    binding: FieldBinding<'_>,
    params: Vec<Param>,
) -> Result<(Vec<Item>, BTreeSet<String>), Vec<Diagnostic>> {
    let span = node.head_span;
    let scope = ViewScope::with_binding(symbol, node, binding, &[])?;
    let out = ident(&format!("{symbol}_output"), span);
    let ret = TypeAnn {
        span,
        kind: TypeRef::Generic {
            name: ident("List", span),
            args: vec![TypeAnn {
                kind: TypeRef::Builtin(TypeWord::StrOwned),
                span,
            }],
        },
    };
    let mut stmts = vec![Stmt::Let {
        kw: span,
        span,
        name: out.clone(),
        ann: Some(ret.clone()),
        mutable: false,
        value: Expr {
            kind: ExprKind::ArrayLit(Vec::new()),
            span,
        },
    }];
    let mut build = ViewBody {
        symbol,
        out: &out,
        loops: 0,
        cells: 0,
        sites,
        params: &params,
        output_ty: &ret,
        emitted_cells: 0,
        fragments: Vec::new(),
        input_fields: BTreeSet::new(),
        option_guards: super::view_option_guards(node),
        in_option_branch: false,
    };
    build.items(&node.view.tree, &scope, &mut stmts, "", false, None, None)?;
    for timer in node.members.iter().filter(|member| member.role == "timer") {
        let period = timer.num.filter(|ms| (1..=i64::from(i32::MAX)).contains(ms))
            .ok_or_else(|| view_error("a timer outside the host interval range", timer.span))?;
        let mut enabled = Vec::new();
        build.emit(&mut enabled, "timer", [
            literal(&timer.name, timer.span),
            literal(&period.to_string(), timer.span),
        ]);
        if let Some(when) = &timer.value {
            stmts.push(if_stmt(scope.rename(when)?, enabled, Vec::new(), timer.span));
        } else {
            stmts.append(&mut enabled);
        }
    }
    stmts.push(Stmt::Return {
        value: read(&out),
        span,
    });
    let mut functions = build.fragments;
    let input_fields = build.input_fields;
    functions.push(Item::Fn(FnItem {
        name: ident(symbol, span),
        type_params: Vec::new(),
        params,
        ret,
        body: Block {
            stmts,
            span: node.view.span,
        },
        span: node.span,
        receiver: Receiver::Free,
        owner: None,
        script: false,
        proto: false,
        test_attribute: None,
    }));
    Ok((functions, input_fields))
}

// Split ordered tape appends before large views accumulate a wide MIR frame.
// A fragment uses the same checked inputs and the same output list as its caller.
const VIEW_FRAGMENT_CELLS: usize = 96;

struct ViewBody<'a> {
    symbol: &'a str,
    out: &'a Ident,
    loops: usize,
    cells: usize,
    sites: &'a [AgeWidgetRef],
    params: &'a [Param],
    output_ty: &'a TypeAnn,
    emitted_cells: usize,
    fragments: Vec<Item>,
    input_fields: BTreeSet<String>,
    option_guards: Vec<super::ViewOptionGuard<'a>>,
    in_option_branch: bool,
}

struct ViewLoopKey {
    local: Ident,
    authored: bool,
}

fn has_sibling_loop_key(items: &[ComponentViewItem]) -> bool {
    items.iter().any(|item| match item {
        ComponentViewItem::For(loop_) => loop_.key.is_some() || has_sibling_loop_key(&loop_.items),
        ComponentViewItem::Cond(branch) => {
            has_sibling_loop_key(&branch.then_items) || has_sibling_loop_key(&branch.else_items)
        }
        ComponentViewItem::Element(element) if element.tag == "memo" => {
            has_sibling_loop_key(&element.items)
        }
        _ => false,
    })
}

impl ViewBody<'_> {
    fn items(
        &mut self,
        items: &[ComponentViewItem],
        scope: &ViewScope<'_>,
        stmts: &mut Vec<Stmt>,
        element_tag: &str,
        skip_entries: bool,
        skip_prop_keys: Option<&BTreeSet<&str>>,
        loop_key: Option<&ViewLoopKey>,
    ) -> Result<(), Vec<Diagnostic>> {
        let mut start = stmts.len();
        let mut cells_before = self.emitted_cells;
        for item in items {
            match item {
                ComponentViewItem::Text(text) => {
                    self.emit(stmts, "text", [display(scope.rename(&text.expr)?)])
                }
                ComponentViewItem::Element(element) => {
                    let span = element.span;
                    let site = self.sites.iter().find(|site| site.span == span);
                    if scope.node.legacy_widget && site.is_none() && element.tag == "memo" {
                        if element.label.is_some() {
                            return Err(view_error("a label on a memo block", span));
                        }
                        let mut deps = false;
                        for item in &element.items {
                            let ComponentViewItem::Entry(entry) = item else { continue };
                            let literal_list = matches!(
                                &entry.value,
                                ComponentEntryValue::Expr(Expr { kind: ExprKind::ArrayLit(items), .. })
                                    if items.iter().all(|item| matches!(item.kind, ExprKind::StrLit(_)))
                            );
                            if entry.key != "deps" || !literal_list || deps {
                                return Err(view_error("this memo block binding", entry.span));
                            }
                            deps = true;
                        }
                        // The checked view already reevaluates after model changes.
                        // Keep the children and ignore the legacy VM cache hint.
                        self.items(&element.items, scope, stmts, element_tag, true, None, loop_key)?;
                        continue;
                    }
                    let tag = site.map_or(element.tag.as_str(), |site| site.authored_node.as_str());
                    self.emit(
                        stmts,
                        &format!("\u{1f}E\u{1f}{tag}\u{1f}{}", span.start),
                        [],
                    );
                    if let Some(label) = &element.label {
                        self.emit(stmts, "label", [display(scope.rename(label)?)]);
                    }
                    // Closed child bindings use the package's typed property
                    // getters. Scoped scalar bindings are evaluated in place
                    // while the current row and index are live; non-scoped
                    // typed props (including List props like `pageSizes`) on a
                    // mixed child still use their typed getters (PLAN-1190).
                    let closed = site.is_some_and(|site| {
                        !site.properties.iter().any(|property| {
                            matches!(property, AgeWidgetProperty::ScopedValue { .. })
                        })
                    });
                    let typed_prop_keys: Option<BTreeSet<&str>> = if !closed {
                        site.map(|site| {
                            site.properties
                                .iter()
                                .filter_map(|property| match property {
                                    AgeWidgetProperty::Value { name, .. } => Some(name.as_str()),
                                    _ => None,
                                })
                                .collect()
                        })
                    } else {
                        None
                    };
                    if let Some(key) = loop_key.filter(|key| key.authored) {
                        self.emit(stmts, "loop-key", [display(read(&key.local))]);
                    }
                    self.items(
                        &element.items,
                        scope,
                        stmts,
                        &element.tag,
                        closed,
                        typed_prop_keys.as_ref(),
                        None,
                    )?;
                    self.emit(stmts, &format!("\u{1f}X\u{1f}{tag}"), []);
                }
                // A closed child evaluates its typed props separately, but
                // its host still needs the authored identity to mount it.
                ComponentViewItem::Entry(entry)
                    if (!skip_entries
                        && !skip_prop_keys.is_some_and(|keys| keys.contains(entry.key.as_str())))
                        || entry.key == "key" =>
                {
                    self.entry(entry, element_tag, scope, stmts)?
                }
                ComponentViewItem::Entry(_) => {}
                ComponentViewItem::Cond(branch) => {
                    let mut then = Vec::new();
                    let mut els = Vec::new();
                    let enclosing = self.in_option_branch;
                    self.in_option_branch |= self.option_guards.iter()
                        .any(|guard| guard.condition.span == branch.cond.span);
                    self.items(&branch.then_items, scope, &mut then, element_tag, false, None, loop_key)?;
                    self.items(&branch.else_items, scope, &mut els, element_tag, false, None, loop_key)?;
                    self.in_option_branch = enclosing;
                    stmts.push(if_stmt(scope.rename(&branch.cond)?, then, els, branch.span));
                }
                ComponentViewItem::For(iteration) => {
                    self.iteration(iteration, scope, stmts, element_tag, loop_key)?;
                }
            }
            // Loop bodies reference generated row/index locals. Keep those
            // scopes intact and split around the complete loop instead.
            // A fragment may carry a guarded branch as a unit. Splitting
            // inside the branch would separate its reads from their guard.
            if !self.in_option_branch && scope.visible.is_empty()
                && self.emitted_cells - cells_before >= VIEW_FRAGMENT_CELLS
            {
                let body = stmts.split_off(start);
                stmts.push(self.fragment(body));
                self.emitted_cells = cells_before + 1;
                cells_before = self.emitted_cells;
                start = stmts.len();
            }
        }
        Ok(())
    }

    fn fragment(&mut self, mut stmts: Vec<Stmt>) -> Stmt {
        let span = self.out.span;
        let name = ident(&format!("{}_fragment_{}", self.symbol, self.fragments.len()), span);
        let mut params = self.params.to_vec();
        params.push(Param {
            name: self.out.clone(), ty: self.output_ty.clone(), mode: ParamMode::Default,
            default: None, span,
        });
        let args = params.iter().map(|param| {
            let value = read(&param.name);
            if param.mode == ParamMode::Move {
                Arg::MovePos(Expr {
                    span,
                    kind: ExprKind::Method { recv: Box::new(value), name: ident("clone", span), args: Vec::new() },
                })
            } else {
                Arg::Pos(value)
            }
        }).collect();
        stmts.push(Stmt::Return { value: Expr { kind: ExprKind::IntLit(0), span }, span });
        self.fragments.push(Item::Fn(FnItem {
            name: name.clone(), type_params: Vec::new(), params,
            ret: TypeAnn { kind: TypeRef::Builtin(TypeWord::I32), span },
            body: Block { stmts, span }, span,
            receiver: Receiver::Free, owner: None, script: false, proto: false, test_attribute: None,
        }));
        Stmt::ExprStmt { value: Expr { kind: ExprKind::Call { callee: name, args }, span }, span }
    }

    fn iteration(
        &mut self,
        iteration: &ComponentViewFor,
        scope: &ViewScope<'_>,
        stmts: &mut Vec<Stmt>,
        element_tag: &str,
        parent_key: Option<&ViewLoopKey>,
    ) -> Result<(), Vec<Diagnostic>> {
        let span = iteration.span;
        let source = ident(&format!("{}_source_{}", self.symbol, self.loops), span);
        stmts.push(Stmt::Let {
            kw: span,
            name: source.clone(),
            ann: None,
            mutable: false,
            value: scope.rename(&iteration.iter)?,
            span,
        });
        let mut inside = scope.clone();
        let number = self.loops;
        let (value, mut index) = inside.bind_loop_names(self.symbol, iteration, number);
        self.loops += 1;
        let mut body = Vec::new();
        let key_value = if let Some(key) = &iteration.key {
            Some(inside.rename(key)?)
        } else if parent_key.is_some() || has_sibling_loop_key(&iteration.items) {
            let index = index.get_or_insert_with(|| ident(&format!("{}_ordinal_{number}", self.symbol), span));
            Some(read(index))
        } else {
            None
        };
        let key = key_value.map(|value| {
            let local = ident(&format!("{}_key_{number}", self.symbol), value.span);
            let value = if let Some(parent) = parent_key {
                // Length-prefix the enclosing identity to keep adjacent key parts distinct.
                let length = Expr {
                    kind: ExprKind::Method {
                        recv: Box::new(read(&parent.local)), name: ident("len", span), args: Vec::new(),
                    },
                    span,
                };
                Expr {
                    kind: ExprKind::Call {
                        callee: ident("__fstr", span),
                        args: vec![length, literal(":", span), read(&parent.local), value]
                            .into_iter().map(Arg::Pos).collect(),
                    },
                    span,
                }
            } else {
                display(value)
            };
            body.push(Stmt::Let {
                kw: span, name: local.clone(), ann: None, mutable: false, value, span,
            });
            ViewLoopKey {
                local,
                authored: iteration.key.is_some() || parent_key.is_some_and(|parent| parent.authored),
            }
        });
        self.items(&iteration.items, &inside, &mut body, element_tag, false, None, key.as_ref())?;
        if let Some(index) = index {
            stmts.push(Stmt::Let {
                kw: span,
                name: index.clone(),
                ann: None,
                mutable: true,
                value: Expr {
                    kind: ExprKind::IntLit(0),
                    span,
                },
                span,
            });
            body.push(Stmt::Assign {
                target: AssignTarget {
                    base: index.clone(),
                    path: Vec::new(),
                },
                value: Expr {
                    span,
                    kind: ExprKind::Binary {
                        op: BinOp::Add,
                        lhs: Box::new(read(&index)),
                        rhs: Box::new(Expr {
                            kind: ExprKind::IntLit(1),
                            span,
                        }),
                    },
                },
                span,
            });
        }
        stmts.push(Stmt::ForIn {
            var: value,
            value: None,
            iter: read(&source),
            body: Block { stmts: body, span },
            span,
        });
        Ok(())
    }

    fn entry(
        &mut self,
        entry: &ComponentViewEntry,
        element_tag: &str,
        scope: &ViewScope<'_>,
        stmts: &mut Vec<Stmt>,
    ) -> Result<(), Vec<Diagnostic>> {
        let span = entry.span;
        if entry.is_event && !matches!(entry.value, ComponentEntryValue::ChildEvent(_)) {
            return self.event(entry, element_tag, scope, stmts);
        }
        // PLAN-110：`input (value: .field)` 的绑定字段随视图带出，宿主键入先回写它
        //（求值后的 `value` 文本本身无法还原绑定了哪个模型字段）。
        if element_tag == "input" && entry.key == "value" {
            if let ComponentEntryValue::Expr(Expr {
                kind: ExprKind::Field { base, name }, ..
            }) = &entry.value
            {
                if matches!(&base.kind, ExprKind::Var(root) if root.name == "self") {
                    // Collect during lowering, including hidden branches, loops
                    // and split fragments. The first rendered frame is only a subset.
                    self.input_fields.insert(name.name.clone());
                    self.emit(stmts, "value-field", [literal(&name.name, span)]);
                }
            }
        }
        let boolean = matches!((element_tag, entry.key.as_str()),
            ("drawer" | "alert-dialog" | "dialog", "open") | ("dialog", "closeOnOutside") | ("button" | "input", "disabled")
            | ("sidebar_menu_button", "active") | (_, "checked"))
            || matches!(&entry.value,
                ComponentEntryValue::Expr(expr) if is_bool_value(expr, scope.node));
        match &entry.value {
            ComponentEntryValue::Expr(expr) => {
                self.value_property(entry, expr, scope, stmts, boolean)?;
            }
            ComponentEntryValue::If {
                cond,
                then_value,
                else_chain,
                else_value,
            } => {
                let mut then = Vec::new();
                let mut els = Vec::new();
                self.value_property(entry, then_value, scope, &mut then, boolean)?;
                self.value_property(entry, else_value, scope, &mut els, boolean)?;
                // PLAN-106：else-if 链臂——从后往前构建嵌套 if（末臂 else=
                // 主 else_value；链臂 else=下一臂整条 if），主 if 的 else 侧
                // 挂到首链臂，保持源序。
                let mut chain_tail = els;
                for (chain_cond, chain_value) in else_chain.iter().rev() {
                    let mut chain_then = Vec::new();
                    self.value_property(entry, chain_value, scope, &mut chain_then, boolean)?;
                    chain_tail = vec![if_stmt(
                        scope.rename(chain_cond)?,
                        chain_then,
                        chain_tail,
                        span,
                    )];
                }
                stmts.push(if_stmt(scope.rename(cond)?, then, chain_tail, span));
            }
            ComponentEntryValue::ClassList(parts) => {
                let classes = ident(&format!("{}_classes_{}", self.symbol, self.cells), span);
                self.cells += 1;
                stmts.push(Stmt::Let {
                    kw: span, name: classes.clone(), ann: None, mutable: true,
                    value: literal("", span), span,
                });
                let append = |value| Stmt::Assign {
                    target: AssignTarget { base: classes.clone(), path: Vec::new() },
                    value: Expr {
                        span,
                        kind: ExprKind::Binary {
                            op: BinOp::Add,
                            lhs: Box::new(read(&classes)),
                            rhs: Box::new(Expr {
                                span,
                                kind: ExprKind::Binary {
                                    op: BinOp::Add,
                                    lhs: Box::new(literal(" ", span)),
                                    rhs: Box::new(value),
                                },
                            }),
                        },
                    },
                    span,
                };
                for part in parts {
                    match part {
                        ComponentClassPart::Value(value) => stmts.push(append(scope.rename(value)?)),
                        ComponentClassPart::If { cond, then_value, else_value } => {
                            stmts.push(if_stmt(
                                scope.rename(cond)?,
                                vec![append(scope.rename(then_value)?)],
                                vec![append(scope.rename(else_value)?)],
                                span,
                            ));
                        }
                    }
                }
                // The view output owns its text beyond the scope of this local.
                let owned = Expr {
                    kind: ExprKind::Method {
                        recv: Box::new(read(&classes)),
                        name: ident("clone", span),
                        args: Vec::new(),
                    },
                    span,
                };
                self.emit(stmts, &format!("\u{1f}P\u{1f}{}", entry.key), [owned]);
            }
            ComponentEntryValue::Lambda { .. } => {
                return Err(view_error("an inline event lambda", span))
            }
            ComponentEntryValue::ChildEvent(_) => {}
        }
        Ok(())
    }

    fn value_property(
        &mut self,
        entry: &ComponentViewEntry,
        value: &Expr,
        scope: &ViewScope<'_>,
        stmts: &mut Vec<Stmt>,
        boolean: bool,
    ) -> Result<(), Vec<Diagnostic>> {
        let span = entry.span;
        let prop_op = format!("\u{1f}P\u{1f}{}", entry.key);
        if boolean {
            let mut then = Vec::new();
            let mut els = Vec::new();
            self.emit(&mut then, &prop_op, [literal("true", span)]);
            self.emit(&mut els, &prop_op, [literal("false", span)]);
            stmts.push(if_stmt(scope.rename(value)?, then, els, value.span));
        } else if is_list_value(value, scope.node) {
            // PLAN-1190 (026 `PaginationControl (pageSizes: .pageSizes)`):
            // a list-valued child prop cannot cross a text property frame; its
            // typed child-widget binding carries the list directly.
            return Ok(());
        } else {
            let value = match value.kind {
                ExprKind::BoolLit(value) => literal(if value { "true" } else { "false" }, span),
                ExprKind::StrLit(_) => value.clone(),
                _ => display(scope.rename(value)?),
            };
            self.emit(stmts, &prop_op, [value]);
        }
        Ok(())
    }

    fn event(
        &mut self,
        entry: &ComponentViewEntry,
        element_tag: &str,
        scope: &ViewScope<'_>,
        stmts: &mut Vec<Stmt>,
    ) -> Result<(), Vec<Diagnostic>> {
        let span = entry.span;
        // PLAN-1176: inline view event lambdas (`oninput: () => { ... }`,
        // `onclick: () => { ... }`) with a complete checked body (`foreign: false`)
        // bind to the deterministic synthesized message `__age_view_lambda_<index>`.
        // Foreign/unsupported lambda bodies (`foreign: true`) stay refused by name.
        if let ComponentEntryValue::Lambda { foreign: false, .. } = &entry.value {
            let entries = crate::source::age_component::view_lambda_entries(scope.node);
            if let Some(index) = entries.iter().position(|(s, _)| s.start == span.start) {
                let msg_name = crate::source::age_component::view_lambda_message(index);
                let takes_input_text = entry.key == "oninput"
                    && matches!(element_tag, "input" | "textarea");
                let arity = if takes_input_text { "1" } else { "0" };
                self.emit(
                    stmts,
                    "event",
                    [
                        literal(&entry.key, span),
                        literal(&msg_name, span),
                        literal(arity, span),
                    ],
                );
                if takes_input_text {
                    self.emit(stmts, "input-text", [literal("", span)]);
                }
                return Ok(());
            }
        }
        let (name, args) = match (entry.message_call(), &entry.value) {
            (Some(call), _) => call,
            (
                _,
                ComponentEntryValue::Expr(Expr {
                    kind: ExprKind::Field { base, name },
                    ..
                }),
            ) if matches!(&base.kind, ExprKind::Var(root) if root.name == "self") => {
                (name, [].as_slice())
            }
            _ => return Err(view_error("this event binding", span)),
        };
        if ImageSurfaceEventPayload::from_binding(element_tag, &entry.key)
            .is_some_and(|payload| payload.matches_arguments(args))
        {
            self.emit(stmts, "image-surface-event", [
                literal(&entry.key, span),
                literal(&name.name, span),
            ]);
            return Ok(());
        }
        // Bind arguments evaluated against the rendered model to its session.
        // Literal and host-supplied arguments do not capture view state.
        let captures_view = args.iter().any(|arg| {
            matches!(arg, Arg::Pos(value) if !matches!(value.kind,
                ExprKind::IntLit(_) | ExprKind::TypedLit { .. } | ExprKind::BoolLit(_)
                | ExprKind::StrLit(_) | ExprKind::CharLit(_))
                && !is_input_text_argument(value)
                && !is_positional_event_arg(element_tag, &entry.key, value))
        });
        self.emit(
            stmts,
            if captures_view { "view-event" } else { "event" },
            [
                literal(&entry.key, span),
                literal(&name.name, span),
                literal(&args.len().to_string(), span),
            ],
        );
        if !args.is_empty() {
            let message = scope
                .node
                .messages
                .iter()
                .find(|message| message.name == name.name)
                .ok_or_else(|| view_error("an undeclared event", span))?;
            for (arg, ty) in args.iter().zip(&message.payload) {
                let Arg::Pos(value) = arg else {
                    return Err(view_error("a named event argument", span));
                };
                if is_input_text_argument(value) {
                    self.emit(stmts, "input-text", [literal("", value.span)]);
                    continue;
                }
                if is_positional_event_arg(element_tag, &entry.key, value) {
                    self.emit(stmts, "event-arg-0", [literal(&entry.key, value.span)]);
                    continue;
                }
                let value = scope.rename(value)?;
                match payload_type(ty) {
                    Some(TypeWord::Bool) => {
                        let mut then = Vec::new();
                        let mut els = Vec::new();
                        self.emit(&mut then, "bool", [literal("true", span)]);
                        self.emit(&mut els, "bool", [literal("false", span)]);
                        stmts.push(if_stmt(value, then, els, span));
                    }
                    Some(TypeWord::StrOwned) => {
                        let arg_span = value.span;
                        let name = ident(&format!("{}_event_text_{}", self.symbol, self.cells), arg_span);
                        self.cells += 1;
                        stmts.push(Stmt::Let {
                            kw: arg_span,
                            name: name.clone(),
                            ann: Some(TypeAnn { kind: TypeRef::Builtin(TypeWord::StrOwned), span: arg_span }),
                            mutable: false,
                            value,
                            span: arg_span,
                        });
                        self.emit(stmts, ty, [display(read(&name))]);
                    }
                    Some(TypeWord::I32) => {
                        self.emit(stmts, ty, [display(value)]);
                    }
                    // PLAN-117（U05 031 真语料）：`OnWheel(float)` / `OnPan(float,…)`
                    // 事件载荷——float/f64 与 int 同列显示发射（AV cell 域有 F32）。
                    Some(TypeWord::Float | TypeWord::Double | TypeWord::F64) => {
                        self.emit(stmts, ty, [display(value)]);
                    }
                    _ => return Err(view_error("this event payload type", span)),
                }
            }
        }
        Ok(())
    }

    fn emit(&mut self, stmts: &mut Vec<Stmt>, op: &str, values: impl IntoIterator<Item = Expr>) {
        let span = self.out.span;
        for mut value in std::iter::once(literal(op, span)).chain(values) {
            self.emitted_cells += 1;
            if !matches!(value.kind, ExprKind::StrLit(_)) {
                let value_span = value.span;
                let cell = ident(&format!("{}_cell_{}", self.symbol, self.cells), value_span);
                self.cells += 1;
                stmts.push(Stmt::Let {
                    kw: value_span,
                    name: cell.clone(),
                    ann: Some(TypeAnn {
                        kind: TypeRef::Builtin(TypeWord::StrOwned),
                        span: value_span,
                    }),
                    mutable: false,
                    value,
                    span: value_span,
                });
                value = Expr {
                    span: value_span,
                    kind: ExprKind::Method {
                        recv: Box::new(read(&cell)),
                        name: ident("move", value_span),
                        args: Vec::new(),
                    },
                };
            }
            stmts.push(Stmt::ExprStmt {
                value: Expr {
                    span,
                    kind: ExprKind::Method {
                        recv: Box::new(read(self.out)),
                        name: ident("push", span),
                        args: vec![Arg::Pos(value)],
                    },
                },
                span,
            });
        }
    }
}

fn ident(name: &str, span: Span) -> Ident {
    Ident {
        name: name.to_owned(),
        span,
    }
}

/// Whether an authored property value is bool-typed by shape. The key table
/// above only names `open`/`disabled`/`active`/`checked`; a bool authored on
/// another key (`state: .store.show_playlist`, `paused: .is_playing == false`)
/// would otherwise be displayed, and display admits only text and numbers.
/// A call result or a loop row member has no decidable type here and keeps
/// the named display refusal.
fn is_bool_value(expr: &Expr, node: &ComponentNode) -> bool {
    match &expr.kind {
        ExprKind::BoolLit(_) => true,
        ExprKind::Binary { op, .. } => matches!(op,
            BinOp::Lt | BinOp::Le | BinOp::Gt | BinOp::Ge | BinOp::Eq | BinOp::Ne
            | BinOp::And | BinOp::Or),
        ExprKind::Unary { op: UnaryOp::Not, .. } => true,
        ExprKind::Field { base, name }
            if matches!(&base.kind, ExprKind::Var(v) if v.name == "self") =>
        {
            node.fields.iter().any(|field| field.name == name.name && field.ty == "bool")
        }
        _ => false,
    }
}

fn is_list_value(expr: &Expr, node: &ComponentNode) -> bool {
    match &expr.kind {
        ExprKind::ArrayLit(_) => true,
        ExprKind::Field { base, name }
            if matches!(&base.kind, ExprKind::Var(v) if v.name == "self") =>
        {
            node.fields.iter().any(|field| {
                field.name == name.name
                    && (field.ty == "List"
                        || field.ty == "list"
                        || field.ty.starts_with('[')
                        || field.collection_type.is_some())
            }) || node.params.iter().any(|param| {
                param.name == name.name
                    && (param.ty == "List"
                        || param.ty == "list"
                        || param.ty.starts_with('[')
                        || param.collection_type.is_some())
            })
        }
        _ => false,
    }
}

fn read(name: &Ident) -> Expr {
    Expr {
        kind: ExprKind::Var(name.clone()),
        span: name.span,
    }
}

fn literal(text: &str, span: Span) -> Expr {
    Expr {
        kind: ExprKind::StrLit(text.to_owned()),
        span,
    }
}

fn display(value: Expr) -> Expr {
    let span = value.span;
    Expr {
        kind: ExprKind::Call {
            callee: ident("__fstr", span),
            args: vec![Arg::Pos(value)],
        },
        span,
    }
}

fn if_stmt(cond: Expr, then: Vec<Stmt>, els: Vec<Stmt>, span: Span) -> Stmt {
    Stmt::If {
        cond,
        then: Block { stmts: then, span },
        els: (!els.is_empty()).then_some(Block { stmts: els, span }),
        span,
    }
}

fn view_error(what: &str, span: Span) -> Vec<Diagnostic> {
    vec![text_diag(
        "source.age.widget-view-unsupported",
        format!("cannot execute {what} in a widget view"),
        span,
    )]
}
