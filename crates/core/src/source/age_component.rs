//! PLAN-979 T-03：AGE **组件面**（`node { model … on … view … }`）的领域前门。
//!
//! 本步交付：profile `age-component` 的未受信投影（typed 候选 + 原 span）与共享
//! 唯一 verify 的消费。**语义边界（本步冻结）**：`view` 文本叶与 `model` 初值已投影；
//! `on` 处理器与实例推进（`Life.Tick`）尚未接线，出现时以
//! `source.age.component-unsupported` 在成员 span 处**具名拒绝**——不静默忽略、
//! 不以"能解析"冒充"可执行"。

use super::age_h0::{domain_profile_refusal, text_diag, AgeTextLeaf, LegacyWidgetAlias, TextKind};
use super::ast::{
    AggArmBody, AggMatchArm, Arg, Block, CatchClause, Expr, ExprKind, FnItem, Ident, Item,
    MatchPattern, Program, Receiver, Stmt, TypeAnn, TypeRef, TypeWord,
};
use super::cst::{parse_domain_whole_module, FrontBudget, FrontOutcome};
use super::SourceProfile;
use crate::atom_text::{Diagnostic, Span};
use crate::verify::CheckedModule;

pub(crate) mod outbound;

/// 组件面领域身份（进入描述；与 grammar id 一起构成证据身份）。
pub const AGE_COMPONENT_DOMAIN: &str = "ace.age.component/v1";
/// 隐藏求值函数前缀（用户顶层名含此前缀 = 具名冲突）。
pub const AGE_COMPONENT_HIDDEN_PREFIX: &str = "__age_c_text_";

/// 一个 `model` 字段（未受信候选）。
#[derive(Clone, Debug)]
pub struct ComponentField {
    pub name: String,
    pub ty: String,
    pub ty_span: Span,
    /// Explicit collection annotation on the package surface.
    pub collection_type: Option<TypeAnn>,
    pub init: Expr,
    /// PLAN-980：`var` 可变前缀（传统 widget 工程形）。
    pub mutable: bool,
    pub span: Span,
}

/// 一个 `on` 处理器的赋值语句（未受信候选）。
#[derive(Clone, Debug)]
pub struct ComponentAssign {
    pub field: String,
    /// Members of an explicitly named model field, in source order.
    pub path: Vec<Ident>,
    /// PLAN-105 T-02（U03 真语料 012）：源形是否为**裸名**赋值（无 `.`）。
    /// 裸名先查 handler 执行路径绑定表（hook-local/形参遮蔽同拼写 model 字段），
    /// 未命中才落模型字段；`.field =` 恒指实例字段。
    pub bare: bool,
    pub rhs: Expr,
    pub span: Span,
}

/// One statement in an AGE handler, in source order.
/// Consumers that only replay model assignments must reject richer bodies.
#[derive(Clone, Debug)]
pub enum ComponentStmt {
    Assign(ComponentAssign),
    /// hook-local 绑定：`let q = query2d.sweep(…)`——本执行路径求值一次、
    /// 结果随回调失效（021 token 语义由脱糖后的隐藏函数体承担）。
    /// 裸名引用遮蔽同拼写的 model 字段（同形参规则；`.field` 恒指字段）。
    Let {
        name: Ident,
        /// 可选类型注解（`let q Sweep2D = …`）；无注解由共享 resolver 按
        /// gfx 服务声明表定型。
        ann: Option<TypeAnn>,
        mutable: bool,
        value: Expr,
        span: Span,
    },
    /// Assignment to a parameter or an earlier handler-local binding.
    AssignLocal {
        name: Ident,
        value: Expr,
        span: Span,
    },
    /// Iterate a checked collection with a binding scoped to the loop body.
    For {
        name: Ident,
        iter: Expr,
        body: Vec<ComponentStmt>,
        span: Span,
    },
    While {
        cond: Expr,
        body: Vec<ComponentStmt>,
        span: Span,
    },
    /// A unit-valued expression executed in handler order.
    Effect {
        value: Expr,
        span: Span,
    },
    /// `if <cond> { … } else { … }`——分支各自拿当前作用域快照，分支内
    /// 绑定不外泄。
    If {
        cond: Expr,
        then: Vec<ComponentStmt>,
        els: Option<Vec<ComponentStmt>>,
        span: Span,
    },
    /// PLAN-105 T-02（U03 真语料 013/015/016）：handler 体里的**调用语句**
    /// （`store.NewNote()` / `channel(x)` / 外部函数调用）。结构入候选（不再
    /// 直接丢弃）；store 方法在 store 内联时**展开**成语句，其余调用仍是
    /// 域外体（派发具名拒，不跑半截 handler）。
    Call {
        call: Expr,
        span: Span,
    },
    /// A synchronous call to another message handler on this model.
    Send {
        message: String,
        args: Vec<Expr>,
        span: Span,
    },
    /// End the current handler and publish its effects up to this point.
    Return {
        value: Option<Expr>,
        span: Span,
    },
    Break {
        span: Span,
    },
    Continue {
        span: Span,
    },
    /// Request focus in this widget when the host publishes the frame.
    Focus {
        target: Expr,
        span: Span,
    },
    /// Request navigation after a checked transition commits.
    Navigate {
        destination: Option<Expr>,
        span: Span,
    },
    /// PLAN-117（U05 029 真语料）：`try { … } catch { … }`——宿主/解析类
    /// 失败恢复（json.parse 坏串、Http 未就绪）。try 体语句失败时执行
    /// catch 体；两体共用分支面（赋值/let/if/for/while/调用）。
    Try {
        body: Vec<ComponentStmt>,
        catch: Vec<ComponentStmt>,
        span: Span,
    },
}

/// PLAN-980 WEB #6p（调用表达式形）：**通道调用**语句行——callee ∈ widget
/// 头参数（宿主通道 prop，如 `widget Counter(on_select: msg)` 体里的
/// `on_select(next)`）。通道=宿主通知（#6m 事件绑定实参同族——不进受检
/// 值域）；实参经检查函数**死 let** 验证（名字/类型真核，原源 span 保留，
/// lane 按精确 span 经 a2x-ts 发射）。
#[derive(Clone, Debug)]
pub struct ComponentChannelCall {
    /// 通道名=头参数名（`on_select`）。
    pub channel: String,
    /// 位置实参（投影原样、原源 span；具名实参不收——fail-closed）。
    pub args: Vec<Expr>,
    pub span: Span,
}

/// 一个 `on <Msg>` 处理器。
#[derive(Clone, Debug)]
pub struct ComponentHandler {
    pub msg: String,
    /// PLAN-981（IF-981-EVENT-A）：作者写的 handler 参数名与 span（`.Add(t)`）。
    /// 空 = 零参 handler。参数**执行**在 A 切片未实现，派发时具名拒绝。
    pub params: Vec<(String, Span)>,
    /// An optional type assertion for each authored payload binder.
    pub param_annotations: Vec<Option<(String, Span)>>,
    /// PLAN-118：作者写了显式空参数表 `.Msg() ->`——绑定 0 参、消息 payload
    /// 不绑定（作者意图是丢弃载荷；与缺省 `.Msg ->` 的隐式零参区分，
    /// 见 [`check_handler_bindings`]）。
    pub empty_params: bool,
    /// R65-3：是否来自 `on { .Msg -> … }`（widget 形）——该形必须指向已声明消息。
    pub from_widget: bool,
    /// PLAN-980 WEB #6o（#6p 收窄）：体含**域外语句**（let/if、非头参数名
    /// 调用——`fs.read_dir(…)` 等 ④ 外部名面族）。此类 handler：检查函数
    /// 不铸（不做部分体 verify）、场景派发具名拒（零效果，fail-closed）、
    /// lane 缺席（旧道承载）。头参数通道调用语句**不再是** body_foreign
    /// （`channel_calls` 行承载）；外部调用进受检体=976 后继目标域决策
    ///（§13.16）。
    pub body_foreign: bool,
    /// Some authored statements could not be represented in `stmts`.
    pub(crate) unprojected_body: bool,
    /// PLAN-980 WEB #6p：通道调用行（源序）。
    pub channel_calls: Vec<ComponentChannelCall>,
    /// PLAN-981（G2）：`on` 体**完整语句面**（源序）。`assigns` 是其中的
    /// 赋值子集（兼容旧消费者，两者由同一次投影填充、不单独维护）。
    pub stmts: Vec<ComponentStmt>,
    pub assigns: Vec<ComponentAssign>,
    pub span: Span,
}

const CHECKED_TRACK: &str = "ace";

/// PLAN-110：受检 handler 里的**宿主 HTTP 调用**（`Http.get_json`/`Http.post` 族）
/// 不是域外体——checked widget runtime 的 live 道按 `uses_http` 承载（017 的
/// `try { Http.post(...) } catch { }`）。覆盖 `Http.verb(...)` 的两种 AST 形。
pub(crate) fn is_http_host_call(e: &Expr) -> bool {
    const VERBS: &[&str] = &[
        "get",
        "get_json",
        "get_msg",
        "post",
        "post_json",
        "put",
        "put_json",
        "patch",
        "patch_json",
        "delete",
    ];
    match &e.kind {
        ExprKind::MethodCall { recv, name, .. } | ExprKind::Method { recv, name, .. } => {
            matches!(&recv.kind, ExprKind::Var(v) if v.name == "Http")
                && VERBS.contains(&name.name.as_str())
        }
        ExprKind::Call { callee, .. } => {
            callee.name.starts_with("Http.") && VERBS.iter().any(|verb| callee.name.ends_with(verb))
        }
        _ => false,
    }
}

fn is_foreign_call_expr(call: &Expr) -> bool {
    is_foreign_call_expr_in(call, &[])
}

pub(super) fn wait_receiver(expr: &Expr) -> &Expr {
    match &expr.kind {
        ExprKind::Await(inner) => inner,
        ExprKind::Field { base, name } if name.name == "wait" => base,
        _ => expr,
    }
}

/// PLAN-1273：`declared` 是本单元声明的顶层 `fn` 名。调用已声明函数不是域外
/// 效果——函数体内的 `Http` 宿主调用由它在位挂起/恢复（PLAN-108）；未声明的
/// 裸名照旧是域外（handler 缺席）。`f(x).wait` 按对 `f` 的调用看。
fn is_foreign_call_expr_in(call: &Expr, declared: &[String]) -> bool {
    let awaited = wait_receiver(call);
    if let ExprKind::Call { callee, .. } = &awaited.kind {
        if declared.iter().any(|name| name == &callee.name) {
            return false;
        }
    }
    match &call.kind {
        ExprKind::MethodCall { recv, name, .. } => {
            let list_or_conv = matches!(
                name.name.as_str(),
                "push" | "get" | "len" | "pop" | "clear" | "set" | "remove" | "to" | "to_string" | "to_str"
            );
            let dotted_host = matches!(
                &recv.kind,
                ExprKind::Var(id) if super::widget_host_ops::is_callee(&super::widget_host_ops::dotted(&id.name, &name.name))
            );
            // PLAN-120（T-14）：`store.Msg(…)` / `.store.Msg(…)` 是受检的
            // store 消息调用（`inline_store_decl` 会展开成 store 体的语句），
            // 不是域外调用——否则每个委托 handler 都被记成 body_foreign，
            // live 车道拒铸转移（041 的 CloseTab 等）。
            let store_call = match &recv.kind {
                ExprKind::Var(id) => id.name == "store",
                ExprKind::Field { base, name } => {
                    name.name == "store"
                        && matches!(&base.kind, ExprKind::Var(id) if id.name == "self")
                }
                _ => false,
            };
            !(list_or_conv || dotted_host || store_call || is_http_host_call(call))
        }
        ExprKind::Call { callee, .. } => {
            !(super::widget_host_ops::is_bare_callee(&callee.name) || is_http_host_call(call))
        }
        _ => true,
    }
}

thread_local! {
    /// PLAN-1273：当前单源编译的本单元顶层 `fn` 名（`compile_component_event_program_inner`
    /// 进入时置、离开时清）。所有 `body_foreign` 判定点共用同一份，store 调用展开
    /// 前后口径一致；包面绑定入口不置表，行为不变。
    static DECLARED_FNS: std::cell::RefCell<Vec<String>> = std::cell::RefCell::new(Vec::new());
}

struct DeclaredFnsGuard;

impl DeclaredFnsGuard {
    fn set(names: Vec<String>) -> Self {
        DECLARED_FNS.with(|slot| *slot.borrow_mut() = names);
        Self
    }
}

impl Drop for DeclaredFnsGuard {
    fn drop(&mut self) {
        DECLARED_FNS.with(|slot| *slot.borrow_mut() = Vec::new());
    }
}

/// PLAN-1273：handler 作用域里绑定的名字（形参 / `let` 局部量 / 循环变量）。
/// `If` 两支各自以进入块时的表为底；`For` 的循环变量只在循环体内。
fn collect_bound_names(bound: &[String], stmts: &[ComponentStmt], out: &mut Vec<String>) {
    let mut bound = bound.to_vec();
    for stmt in stmts {
        match stmt {
            ComponentStmt::Let { name, .. } => {
                bound.push(name.name.clone());
                out.push(name.name.clone());
            }
            ComponentStmt::If { then, els, .. } => {
                collect_bound_names(&bound, then, out);
                if let Some(els) = els {
                    collect_bound_names(&bound, els, out);
                }
            }
            ComponentStmt::For { name, body, .. } => {
                bound.push(name.name.clone());
                out.push(name.name.clone());
                collect_bound_names(&bound, body, out);
            }
            ComponentStmt::While { body, .. } | ComponentStmt::Try { body, .. } => {
                collect_bound_names(&bound, body, out);
            }
            _ => {}
        }
    }
}

/// `text` 里是否有对 `name` 的裸调用（标识符边界；前面不是 `.`——那是对成员的调用）。
fn text_calls_bare(text: &str, name: &str) -> bool {
    let needle = format!("{name}(");
    let mut from = 0;
    while let Some(i) = text[from..].find(&needle) {
        let at = from + i;
        let is_ident = |c: char| c.is_alphanumeric() || c == '_' || c == '.';
        let before_ok = text[..at].chars().next_back().is_none_or(|c| !is_ident(c));
        if before_ok {
            return true;
        }
        from = at + needle.len();
    }
    false
}

pub(crate) fn has_foreign_handler_calls(stmts: &[ComponentStmt]) -> bool {
    DECLARED_FNS.with(|declared| has_foreign_handler_calls_in(stmts, &declared.borrow()))
}

fn has_foreign_handler_calls_in(stmts: &[ComponentStmt], declared: &[String]) -> bool {
    let foreign = |stmts: &[ComponentStmt]| has_foreign_handler_calls_in(stmts, declared);
    stmts.iter().any(|stmt| match stmt {
        ComponentStmt::Call { call, .. } => is_foreign_call_expr_in(call, declared),
        ComponentStmt::If { then, els, .. } => foreign(then) || els.as_deref().is_some_and(foreign),
        ComponentStmt::For { body, .. } | ComponentStmt::While { body, .. } => foreign(body),
        ComponentStmt::Try { body, catch, .. } => foreign(body) || foreign(catch),
        _ => false,
    })
}

/// PLAN-1097 T-03b P-04: the named host-effect builtins whose handlers the
/// AV/Vue contract records as not applicable (m2-autoui D-④-4). They are
/// projected as unit-valued effects, which `has_foreign_handler_calls`
/// deliberately leaves alone (an effect-position free call is still a checked
/// call, resolved at bind). The AC event lane marks only these names absent.
const FOREIGN_EFFECT_BUILTINS: &[&str] = &["print", "toast"];

pub(crate) fn has_foreign_effect_builtin(stmts: &[ComponentStmt]) -> bool {
    has_unavailable_effect(stmts, false)
}

// The Windows static lane can link the standard console writer. Other
// lanes retain their own effect contract, and toast still needs a host.
fn has_unavailable_effect(stmts: &[ComponentStmt], console: bool) -> bool {
    let nested = |stmts: &[ComponentStmt]| has_unavailable_effect(stmts, console);
    stmts.iter().any(|stmt| match stmt {
        ComponentStmt::Effect { value, .. } | ComponentStmt::Call { call: value, .. } => {
            matches!(&value.kind, ExprKind::Call { callee, .. }
                if FOREIGN_EFFECT_BUILTINS.contains(&callee.name.as_str())
                    && !(console && callee.name == "print"))
        }
        ComponentStmt::If { then, els, .. } => {
            nested(then) || els.as_deref().is_some_and(nested)
        }
        ComponentStmt::For { body, .. } | ComponentStmt::While { body, .. } => {
            nested(body)
        }
        ComponentStmt::Try { body, catch, .. } => {
            nested(body) || nested(catch)
        }
        _ => false,
    })
}

fn is_legacy_track(expr: &Expr) -> bool {
    match &expr.kind {
        ExprKind::Method { recv, name, args }
        | ExprKind::MethodCall {
            recv, name, args, ..
        } => {
            name.name == "track"
                && args.is_empty()
                && matches!(&recv.kind, ExprKind::Var(name) if name.name == "Env")
        }
        _ => false,
    }
}

fn checked_guard(expr: &Expr) -> Option<bool> {
    use super::ast::BinOp;
    let ExprKind::Binary { op, lhs, rhs } = &expr.kind else {
        return None;
    };
    if matches!(op, BinOp::And | BinOp::Or) {
        let left = checked_guard(lhs);
        let right = checked_guard(rhs);
        return match op {
            BinOp::And => {
                if left == Some(false) || right == Some(false) {
                    Some(false)
                } else if left == Some(true) && right == Some(true) {
                    Some(true)
                } else {
                    None
                }
            }
            BinOp::Or => {
                if left == Some(true) || right == Some(true) {
                    Some(true)
                } else if left == Some(false) && right == Some(false) {
                    Some(false)
                } else {
                    None
                }
            }
            _ => None,
        };
    }
    let ExprKind::StrLit(track) = &rhs.kind else {
        return None;
    };
    if !is_legacy_track(lhs) || !matches!(track.as_str(), "vm" | "vue" | CHECKED_TRACK) {
        return None;
    }
    match op {
        BinOp::Eq => Some(track == CHECKED_TRACK),
        BinOp::Ne => Some(track != CHECKED_TRACK),
        _ => None,
    }
}

fn specialize_legacy_vm_handlers(
    handlers: &mut [ComponentHandler],
    model_shadows: bool,
    inactive: &mut Vec<Span>,
) {
    fn span(stmt: &ComponentStmt) -> Span {
        match stmt {
            ComponentStmt::Assign(assign) => assign.span,
            ComponentStmt::Let { span, .. }
            | ComponentStmt::If { span, .. }
            | ComponentStmt::While { span, .. }
            | ComponentStmt::Send { span, .. }
            | ComponentStmt::Focus { span, .. }
            | ComponentStmt::Navigate { span, .. }
            | ComponentStmt::For { span, .. }
            | ComponentStmt::AssignLocal { span, .. }
            | ComponentStmt::Effect { span, .. }
            | ComponentStmt::Call { span, .. }
            | ComponentStmt::Try { span, .. }
            | ComponentStmt::Return { span, .. }
            | ComponentStmt::Break { span }
            | ComponentStmt::Continue { span } => *span,
        }
    }

    fn visit(stmts: &mut [ComponentStmt], mut shadowed: bool, inactive: &mut Vec<Span>) {
        for stmt in stmts {
            match stmt {
                ComponentStmt::Assign(assign) if !shadowed => {
                    if let Some(checked) = checked_guard(&assign.rhs) {
                        assign.rhs.kind = ExprKind::BoolLit(checked);
                    } else if is_legacy_track(&assign.rhs) {
                        assign.rhs.kind = ExprKind::StrLit(CHECKED_TRACK.into());
                    }
                }
                ComponentStmt::AssignLocal { value, .. } if !shadowed => {
                    if let Some(checked) = checked_guard(value) {
                        value.kind = ExprKind::BoolLit(checked);
                    } else if is_legacy_track(value) {
                        value.kind = ExprKind::StrLit(CHECKED_TRACK.into());
                    }
                }
                ComponentStmt::Let { name, value, .. } => {
                    if !shadowed {
                        if let Some(checked) = checked_guard(value) {
                            value.kind = ExprKind::BoolLit(checked);
                        } else if is_legacy_track(value) {
                            value.kind = ExprKind::StrLit(CHECKED_TRACK.into());
                        }
                    }
                    shadowed |= name.name == "Env";
                }
                ComponentStmt::While { body, .. } => visit(body, shadowed, inactive),
                ComponentStmt::For { name, body, .. } => {
                    visit(body, shadowed || name.name == "Env", inactive);
                }
                ComponentStmt::If {
                    cond, then, els, ..
                } => {
                    if let Some(checked) = (!shadowed).then(|| checked_guard(cond)).flatten() {
                        inactive.push(cond.span);
                        cond.kind = ExprKind::BoolLit(checked);
                        if checked {
                            if let Some(branch) = els.take() {
                                inactive.extend(branch.iter().map(span));
                            }
                        } else {
                            inactive.extend(then.drain(..).map(|stmt| span(&stmt)));
                        }
                    }
                    visit(then, shadowed, inactive);
                    if let Some(branch) = els {
                        visit(branch, shadowed, inactive);
                    }
                }
                ComponentStmt::Try { body, catch, .. } => {
                    visit(body, shadowed, inactive);
                    visit(catch, shadowed, inactive);
                }
                _ => {}
            }
        }
    }

    for handler in handlers {
        let shadowed = model_shadows || handler.params.iter().any(|(name, _)| name == "Env");
        let before = inactive.len();
        visit(&mut handler.stmts, shadowed, inactive);
        if inactive.len() != before {
            handler.body_foreign =
                handler.unprojected_body || has_foreign_handler_calls(&handler.stmts);
        }
    }
}

pub(crate) fn specialize_legacy_vm_store(store: &mut ComponentStore, inactive: &mut Vec<Span>) {
    let model_shadows = store.fields.iter().any(|field| field.name == "Env");
    specialize_legacy_vm_handlers(&mut store.handlers, model_shadows, inactive);
}

/// Keep compatibility-track branches out of checked packages, including
/// their imports. Retain the lexical scope of the active handler branch.
pub(crate) fn specialize_legacy_vm_guards(node: &mut ComponentNode, inactive: &mut Vec<Span>) {
    fn view_span(item: &ComponentViewItem) -> Span {
        match item {
            ComponentViewItem::Text(item) => item.span,
            ComponentViewItem::Element(item) => item.span,
            ComponentViewItem::Entry(item) => item.span,
            ComponentViewItem::Cond(item) => item.span,
            ComponentViewItem::For(item) => item.span,
        }
    }

    fn visit_view(items: &mut Vec<ComponentViewItem>, shadowed: bool, inactive: &mut Vec<Span>) {
        let mut active_items = Vec::with_capacity(items.len());
        for mut item in std::mem::take(items) {
            match &mut item {
                ComponentViewItem::Cond(branch) => {
                    if let Some(checked) =
                        (!shadowed).then(|| checked_guard(&branch.cond)).flatten()
                    {
                        inactive.push(branch.cond.span);
                        let (remaining, removed) = if checked {
                            (&mut branch.then_items, &branch.else_items)
                        } else {
                            (&mut branch.else_items, &branch.then_items)
                        };
                        inactive.extend(removed.iter().map(view_span));
                        visit_view(remaining, shadowed, inactive);
                        active_items.append(remaining);
                        continue;
                    }
                    visit_view(&mut branch.then_items, shadowed, inactive);
                    visit_view(&mut branch.else_items, shadowed, inactive);
                }
                ComponentViewItem::Element(element) => {
                    visit_view(&mut element.items, shadowed, inactive)
                }
                ComponentViewItem::For(row) => {
                    let shadowed =
                        shadowed || row.value == "Env" || row.index.as_deref() == Some("Env");
                    visit_view(&mut row.items, shadowed, inactive);
                }
                ComponentViewItem::Text(_) | ComponentViewItem::Entry(_) => {}
            }
            active_items.push(item);
        }
        *items = active_items;
    }

    let model_shadows = node.fields.iter().any(|field| field.name == "Env")
        || node.params.iter().any(|param| param.name == "Env");
    specialize_legacy_vm_handlers(&mut node.handlers, model_shadows, inactive);
    let view_start = inactive.len();
    visit_view(&mut node.view.tree, model_shadows, inactive);
    for (_, items) in &mut node.view.named_trees {
        visit_view(items, model_shadows, inactive);
    }
    if view_start != inactive.len() {
        let texts = std::mem::take(&mut node.view.texts);
        let exits = std::mem::take(&mut node.view.text_exits);
        for (text, exit) in texts.into_iter().zip(exits) {
            if !inactive[view_start..]
                .iter()
                .any(|span| span.start <= text.span.start && text.span.end <= span.end)
            {
                node.view.texts.push(text);
                node.view.text_exits.push(exit);
            }
        }
    }
}

/// B-LANGUAGE-I（AGE-L03）：一个**直属出口**事实（`view` / `view-2d` / `view-3d` /
/// `view-portrait` / `view-widget`）。
///
/// 计划要求"重复直属选择键拒绝，多同域内部区域合法"：不同键的直属出口可以并存
/// （`view` + `view-portrait` 等），同一键写两次仍拒绝；出口事实按**后缀字节**落定。
#[derive(Clone, Debug)]
pub struct ComponentExit {
    /// 出口键（`view` / `view-2d` / `view-3d` / `view-portrait` / `view-widget`）。
    pub kind: String,
    /// 该出口作者的 head/variant span。
    pub span: Span,
}

/// 组件 view（文本叶沿用 H0 形状；PLAN-980 增补完整树结构）。
#[derive(Clone, Debug)]
pub struct ComponentView {
    pub role: String,
    /// PLAN-981（轮 51）：作者的 **view 出口拼写**——`view` / `view-2d` / `view-3d`。
    ///
    /// 此前只有 `role`（恒为 `"view"`），于是"这个 node 是 UI、2D 还是 3D 出口"
    /// 在描述面完全丢失：纯场景 node 无法与 UI node 区分，3D 出口删掉也无人发现。
    /// 出口由**后缀 token 的字节**决定（`2d`/`3d`），不是由命中的 grammar alt 猜。
    pub exit: String,
    /// B-LANGUAGE-I（AGE-L03）：本 node 声明的全部直属出口（去重后按声明序）。
    pub exits: Vec<ComponentExit>,
    /// R60-8：逐文本叶的**出口归属**（与 `texts` 同序；普通 view 的叶记
    /// `view` / `view-2d` / …，命名 view 的叶记 `named-view:<name>` 或空）。
    pub text_exits: Vec<Option<String>>,
    /// R61-4/R62-5：命名 view 的**结构树**（`(name, items)`，按声明序）。
    /// 描述面暂不暴露（V 批次决定形状），但树里的属性/lambda 表达式现在
    /// 由前门送进唯一 verify——不能因为"未入描述"就不检查。
    pub named_trees: Vec<(String, Vec<ComponentViewItem>)>,
    pub span: Span,
    pub texts: Vec<AgeTextLeaf>,
    /// PLAN-981（IF-981-REF）：view 内的节点实例引用（`Meter m1 {}`）。
    /// 只在 age-package 面产出；解析/可见性由共享绑定器裁定。
    pub node_refs: Vec<ComponentNodeRef>,
    /// PLAN-981（IF-981-ORIGINAL）：2D/3D 场景出口里的组件实例行
    /// （`Disc red_disc { x: -20.0 … }`）。属性值是普通 Auto 表达式。
    pub scene_components: Vec<ComponentSceneInstance>,
    /// PLAN-980（B-DIALECT-I 完整批）：完整 view 树（元素/属性行/文本叶；
    /// texts 仍为叶子平铺——场景驱动消费）。
    pub tree: Vec<ComponentViewItem>,
}

impl ComponentView {
    /// PLAN-981（view-if 第二片）：主 view + 命名 view 内**全部**条件项的
    /// span（树序）。平铺 `texts` 不区分分支可见性，消费平铺文本的观察
    /// 入口以此事实 fail-closed；嵌套层数可判（else-if 链每层一个）。
    pub fn all_cond_spans(&self) -> Vec<Span> {
        let mut out = Vec::new();
        collect_view_cond_spans(&self.tree, &mut out);
        for (_, items) in &self.named_trees {
            collect_view_cond_spans(items, &mut out);
        }
        out
    }
}

/// PLAN-981（IF-981-REF）：一个节点实例引用（未受信候选）。
#[derive(Clone, Debug)]
pub struct ComponentNodeRef {
    /// 被引用类型的作者拼写（`Meter`）。
    pub ty: Ident,
    /// 实例名（`m1`）。
    pub name: Ident,
    /// 引用处 span（原模块内）。
    pub span: Span,
}

/// PLAN-980（B-DIALECT-I 完整批）：`msg` 变体（结构投影）。
#[derive(Clone, Debug)]
pub struct ComponentMsgVariant {
    pub name: String,
    /// A quoted name declares a message emitted to a parent component.
    pub outbound: bool,
    /// 载荷类型表（ident 拼写；空 = unit 变体）。
    pub payload: Vec<String>,
    pub span: Span,
}

/// PLAN-980：`design` 条目（`theme: <expr>` 等）。value 为 wide-ops 表达式；
/// if/else 形在本切片结构性保留（value=None，span 锚定原位），求值接线归
/// 后续批（design 行为 owner 见 980 清单）。
#[derive(Clone, Debug)]
pub struct ComponentDesignEntry {
    pub key: String,
    pub value: Option<Expr>,
    /// R60-4：`key: if <cond> { <then> } else { <else> }` 的三段表达式——
    /// 此前只保留 `value=None` + span，条件与分支从不进 verify。
    pub cond: Option<Expr>,
    pub then_value: Option<Expr>,
    pub else_value: Option<Expr>,
    pub span: Span,
}

/// PLAN-980：view 树成员——文本叶 / 组件元素 / 属性行（`key: value`）。
#[derive(Clone, Debug)]
pub enum ComponentViewItem {
    Text(AgeTextLeaf),
    Element(ComponentViewElement),
    Entry(ComponentViewEntry),
    /// PLAN-980 view-if 刀：view 级条件项（`if <cond> { … } [else …]`——
    /// else-if 链展开为 else_items 内的单一嵌套 Cond）。**结构承载**（条件
    /// 表达式+双子树+span；文本叶随 collect 平铺进 texts 供绑定验证）——
    /// 本投影不判真值；语义消费归各腿（渲染腿具名拒/模板腿 v-if）。
    Cond(ComponentViewCond),
    /// PLAN-1072 刀B：view 级循环项（`for [<i>,] <v> in <iter> { … }`——010
    /// faqs 族）。**结构承载、惰性语义**：子树文本叶**不**进 `texts`（循环
    /// 变量不在受检单位绑定域——入 hidden fn 即 verify 红）；模板腿按方言
    /// AST 的 v-for 承载渲染；渲染/观察腿未定循环语义=装载点具名拒
    /// （[`view_contains_for`]），不静默单帧渲染。
    For(ComponentViewFor),
}

/// view 级循环项的结构面（PLAN-1072 刀B）。
#[derive(Clone, Debug)]
pub struct ComponentViewFor {
    /// The index binding when an author declares one.
    pub index: Option<String>,
    /// 值名（`f`）。
    pub value: String,
    /// 迭代式（` .faqs`——视图数据字段的点引用；惰性不求值）。
    pub iter: Expr,
    /// The package view key, evaluated in the loop value and index scope.
    pub key: Option<Expr>,
    /// 循环体（view 项；文本叶不入 texts——见枚举注释）。
    pub items: Vec<ComponentViewItem>,
    pub span: Span,
}

/// view 级条件项的结构面（PLAN-980 view-if 刀）。
#[derive(Clone, Debug)]
pub struct ComponentViewCond {
    /// 条件表达式（原源 span）。
    pub cond: Expr,
    /// then 子树（view 项）。
    pub then_items: Vec<ComponentViewItem>,
    /// else 子树（else-if 链=单一嵌套 Cond 项）。
    pub else_items: Vec<ComponentViewItem>,
    pub span: Span,
}

/// PLAN-980 view-if 刀：view 树内是否含条件项（首个命中返 span）——渲染
/// 腿装载点的具名拒判据（未定条件语义的腿 fail-closed，不静默跳叶/双计）。
pub fn view_contains_cond(items: &[ComponentViewItem]) -> Option<Span> {
    for it in items {
        match it {
            ComponentViewItem::Cond(c) => return Some(c.span),
            ComponentViewItem::Element(e) => {
                if let Some(sp) = view_contains_cond(&e.items) {
                    return Some(sp);
                }
            }
            // PLAN-1072 刀B：循环体内的条件项同样是条件（不因嵌套而漏判）。
            ComponentViewItem::For(f) => {
                if let Some(sp) = view_contains_cond(&f.items) {
                    return Some(sp);
                }
            }
            _ => {}
        }
    }
    None
}

/// PLAN-1072 刀B：view 树内是否含循环项（首个命中返 span）——渲染腿装载点
/// 的具名拒判据（[`view_contains_cond`] 同分工：循环渲染语义未定的腿
/// fail-closed，不静默单帧/丢项渲染）。
pub fn view_contains_for(items: &[ComponentViewItem]) -> Option<Span> {
    for it in items {
        match it {
            ComponentViewItem::For(f) => return Some(f.span),
            ComponentViewItem::Element(e) => {
                if let Some(sp) = view_contains_for(&e.items) {
                    return Some(sp);
                }
            }
            ComponentViewItem::Cond(c) => {
                if let Some(sp) = view_contains_for(&c.then_items) {
                    return Some(sp);
                }
                if let Some(sp) = view_contains_for(&c.else_items) {
                    return Some(sp);
                }
            }
            _ => {}
        }
    }
    None
}

/// PLAN-981（view-if 第二片）：view 树内**全部**条件项的 span（树序，含
/// else-if 嵌套链的每一层与元素内嵌套）——描述面事实，供实际消费平铺文本
/// 的观察入口做具名拒（首个=作者最前 `if`，诊断锚定点）。
///
/// 与 [`view_contains_cond`] 的分工：后者是渲染腿装载点的"有无"判据；本函数
/// 是描述/观察面的完整事实（嵌套层数可判）。
pub fn collect_view_cond_spans(items: &[ComponentViewItem], out: &mut Vec<Span>) {
    for it in items {
        match it {
            ComponentViewItem::Cond(c) => {
                out.push(c.span);
                collect_view_cond_spans(&c.then_items, out);
                collect_view_cond_spans(&c.else_items, out);
            }
            ComponentViewItem::Element(e) => collect_view_cond_spans(&e.items, out),
            // PLAN-1072 刀B：循环子树的条件项同收（树序）。
            ComponentViewItem::For(f) => collect_view_cond_spans(&f.items, out),
            ComponentViewItem::Text(_) | ComponentViewItem::Entry(_) => {}
        }
    }
}

/// PLAN-981（view-if 第二片）：观察入口的具名拒诊断——主线把两支文本平铺进
/// `view.texts`（绑定验证同覆盖，编译保持通过）；**实际消费平铺文本的观察
/// 入口**（组件静态/场景观察、包观察）用它 fail-closed，避免两支被当作
/// 同时可见。states-only/SFC 车道不消费观察面，不受影响。
pub fn view_conditional_observation_diag(span: Span) -> Diagnostic {
    text_diag(
        "source.age.view-conditional",
        "an `if`/`else` view item is parsed and projected (both branch leaves flatten into \
         the leaf list for binding checks), but this observation entry does not carry \
         conditional visibility semantics yet; observing the flat leaves would present \
         both branches as simultaneously visible",
        span,
    )
}

/// 组件元素：`tag [label] { items }`（tag 为普通标识符——上下文保持）。
#[derive(Clone, Debug)]
pub struct ComponentViewElement {
    pub tag: String,
    pub label: Option<Expr>,
    pub items: Vec<ComponentViewItem>,
    pub span: Span,
}

/// 属性行。事件归类按 `key` 的 `on` 前缀（与 auto-ui 方言同规则：
/// key.starts_with("on")），在投影层完成。
#[derive(Clone, Debug)]
pub struct ComponentViewEntry {
    pub key: String,
    pub value: ComponentEntryValue,
    pub is_event: bool,
    pub span: Span,
}

impl ComponentViewEntry {
    /// An explicit message invocation, including its authored payload.
    /// Bare `.Msg` entries are references used by hosts and child components.
    pub fn message_call(&self) -> Option<(&Ident, &[Arg])> {
        let ComponentEntryValue::Expr(Expr {
            kind: ExprKind::MethodCall {
                recv, name, args, ..
            },
            ..
        }) = &self.value
        else {
            return None;
        };
        (self.is_event && matches!(&recv.kind, ExprKind::Var(id) if id.name == "self"))
            .then_some((name, args.as_slice()))
    }
}

#[derive(Clone, Debug)]
pub enum ComponentEntryValue {
    Expr(Expr),
    /// A parent message taking the payload of a declared child event.
    ChildEvent(Ident),
    /// 内联 lambda `() => { .field (=|+=|-=) expr … / if … }`——`stmts`=
    /// 结构化语句面（Assign/If 序保持；PLAN-980 lambda-if 刀，镜像
    /// `ComponentHandler.stmts` 先例），`assigns`=深平铺赋值兼容面；
    /// `foreign`（PLAN-980 WEB #6p）：体含调用形等——值函数**不铸造**
    /// （fail-closed 缺席；此前静默跳过非赋值语句=部分体拼接丢句，与
    /// handler 面 #6o 合同同族闭合）。lambda-if 刀起 if 形进 `stmts::If`
    /// 不再 foreign（on-if 刀文法臂共用 view-stmt）。
    Lambda {
        assigns: Vec<ComponentAssign>,
        stmts: Vec<ComponentStmt>,
        foreign: bool,
    },
    /// PLAN-1072 刀B（010 真语料）：条件样式值 `style: if <cond> { <then> }
    /// else { <else> }`——结构承载（design 三段同形；惰性不求值）。
    /// PLAN-106（014 真语料）：`else if` 链臂（`else_chain`，源序；
    /// 每臂 = (cond, value)；末臂由 `else_value` 承载）。
    If {
        cond: Expr,
        then_value: Expr,
        else_chain: Vec<(Expr, Expr)>,
        else_value: Expr,
    },
    ClassList(Vec<ComponentClassPart>),
}

#[derive(Clone, Debug)]
pub enum ComponentClassPart {
    Value(Expr),
    If {
        cond: Expr,
        then_value: Expr,
        else_value: Expr,
    },
}

/// PLAN-980：其余成员槽位（bind/route/expose/lifecycle/computed/watch/
/// timer/named-view）的通用结构行——逐槽位具名投影（不静默略过）。
#[derive(Clone, Debug)]
pub struct ComponentMemberRow {
    pub role: &'static str,
    pub name: String,
    pub value: Option<Expr>,
    pub text: Option<String>,
    pub num: Option<i64>,
    /// B-LANGUAGE-I（R59-3）：lifecycle/watch 体内语句（`.field = <rhs>`），按声明序；
    /// RHS 进唯一 verify，LHS 字段存在性由前门另查。
    pub stmts: Vec<(String, Expr)>,
    /// Package watch bodies use the same ordered statements as message handlers.
    pub watch_body: Option<Vec<ComponentStmt>>,
    /// R61-2/R62-2：`watch { .a, .b -> … }` 的全部源（按声明序；带修饰写
    /// `a.b`），与 `source_spans` 同序（span 指向源 token，不是整个成员）。
    pub sources: Vec<String>,
    pub source_spans: Vec<Span>,
    pub span: Span,
}

/// 一个组件 node 声明的未受信候选。
#[derive(Clone, Debug)]
pub struct ComponentNode {
    pub head_role: String,
    pub head_spelling: String,
    pub head_span: Span,
    pub legacy_widget: bool,
    /// PLAN-981（IF-981-REF）：`pub node` 声明的可见性位。
    pub public: bool,
    /// Widget component packages declared by the source. The project host
    /// resolves each directory before admitting the corresponding module units.
    pub package_imports: Vec<ComponentPackageImport>,
    /// PLAN-981（IF-981-ORIGINAL）：作者写的 typed 参数（`(x: float, tint: Material2D)`）。
    pub params: Vec<ComponentParam>,
    pub name: Ident,
    /// The declaration's spelling before call-site specialization.
    pub authored_name: String,
    pub fields: Vec<ComponentField>,
    pub handlers: Vec<ComponentHandler>,
    pub view: ComponentView,
    /// PLAN-980：widget 声明成员槽位（msg/design 等；见类型注释）。
    pub messages: Vec<ComponentMsgVariant>,
    /// Concrete record declarations in the same AGE package module.
    pub(crate) payload_records: Vec<String>,
    /// PLAN-980 WEB #6i：`msg Msg { … }` 的具名段（`None` = 匿名 `msg { … }`）。
    pub message_set_name: Option<String>,
    pub design: Vec<ComponentDesignEntry>,
    pub members: Vec<ComponentMemberRow>,
    /// PLAN-1072 刀B：**仅视图数据**字段（`var faqs = [ … ]` 无类型列表字面
    /// 量——1071 边界裁定：只读展示数据源，非可变 state 通道）。不进状态函
    /// 数/场景/scenario/AceStateValue；handler 写它=未声明字段具名拒（
    /// `check_handler_bindings` 既有面）；列表语义/绑定归 collections owner。
    pub view_data: Vec<ComponentViewDataField>,
    pub(crate) inferred_records: Vec<crate::source::ast::TypeItem>,
    /// PLAN-105 T-02（U03 真语料 013/016）：模块内 `store <Name> { … }` 声明
    /// （S1 结构候选；语义未接线时消费方必须具名拒）。
    pub stores: Vec<ComponentStore>,
    /// The imported Stores this unit binds, in `use` order. A unit may bind
    /// several (PLAN-111: 023 keeps auth and article state in two Stores);
    /// each entry lists the checked-model fields that mirror that Store.
    pub(crate) imported_stores: Vec<ImportedStore>,
    /// PLAN-1273：本单元声明的顶层 `fn` 名（单源编译入口填；包面绑定入口
    /// 留空=不认已声明函数）。调用它们的 handler 不算域外效果。
    pub declared_fns: Vec<String>,
    pub span: Span,
}

/// Field names in the checked widget model, in the declared Store order.
#[derive(Clone, Debug)]
pub struct ImportedStore {
    pub module: String,
    pub name: String,
    pub fields: Vec<String>,
}

/// PLAN-105 T-02（U03 真语料 013/016）：`store <Name> { … }` 共享 store 声明
/// ——S1 首刀的结构候选（字段/消息/处理器）。语义（共享实例、`.store.*`
/// 绑定、store 方法调度）在后续刀接线；消费方见非空 `stores` 必须具名拒，
/// 不得静默忽略。
#[derive(Clone, Debug)]
pub struct ComponentStore {
    pub name: Ident,
    pub fields: Vec<ComponentField>,
    pub messages: Vec<ComponentMsgVariant>,
    pub handlers: Vec<ComponentHandler>,
    /// PLAN-111: the Store unit's own `use <module>: <Store>` declarations,
    /// `(module, symbol)` in source order. A unit that binds this Store also
    /// binds these (023's ArticleStore handlers read `AuthStore.me.token`
    /// while the page only imports `article_store`); the consumer follows
    /// the recorded edges to a closure.
    pub imports: Vec<(String, String)>,
    pub span: Span,
}

/// PLAN-1072 刀B：仅视图数据字段（无类型列表字面量初值）。
#[derive(Clone, Debug)]
pub struct ComponentViewDataField {
    pub name: String,
    /// 列表字面量的**原始源文本**（age-view-data-lit 节点 span——惰性数据，
    /// 不经表达式投影/verify；消费腿按各自方言重析或原样发射）。
    pub literal: String,
    pub span: Span,
}

#[derive(Clone, Debug)]
pub struct ComponentPackageImport {
    pub package: Ident,
    pub directory: String,
    pub span: Span,
}

/// PLAN-981（IF-981-ORIGINAL）：一个 node 参数（未受信候选）。
#[derive(Clone, Debug)]
pub struct ComponentParam {
    pub name: String,
    /// 作者写的类型拼写（`float` / `Material2D` / ...）。
    pub ty: String,
    pub ty_span: Span,
    /// Explicit package collection annotation, including its element type.
    pub collection_type: Option<TypeAnn>,
    pub default: Option<Expr>,
    pub span: Span,
}

/// PLAN-981（IF-981-ORIGINAL）：场景组件实例的一行属性。
#[derive(Clone, Debug)]
pub struct ComponentSceneAttr {
    pub key: String,
    pub value: Expr,
    pub span: Span,
}

/// PLAN-981（IF-981-ORIGINAL）：场景出口里的一个组件实例。
#[derive(Clone, Debug)]
pub struct ComponentSceneInstance {
    /// 组件种类拼写（`Disc` / `shape2d`）。
    pub kind: String,
    /// 实例名（`red_disc`）。
    pub name: String,
    pub attrs: Vec<ComponentSceneAttr>,
    /// Index of the enclosing group in this component's scene rows.
    pub parent_row: Option<usize>,
    pub span: Span,
}

/// 受检组件描述的一个文本叶。
#[derive(Clone, Debug)]
pub struct ComponentText {
    pub role: String,
    pub component_span: Span,
    pub span: Span,
    pub kind: TextKind,
    pub fn_name: String,
    pub def_id: String,
    /// PLAN-981：该文本表达式**引用到的名字**（按出现序、去重）。
    ///
    /// 补这个是因为实测发现：`text label(c)` 的实参 `c` 完全没进描述——只有
    /// 函数名与 def_id。979 要核"文本是否由 model 字段驱动"时，拿不到这层关系，
    /// 只能自己去反查隐藏函数的 HIR 体，等于把工作推给消费者。
    pub references: Vec<String>,
}

/// 受检组件描述的一行。
#[derive(Clone, Debug)]
pub struct ComponentNodeOut {
    pub name: String,
    pub head_role: String,
    pub head_span: Span,
    pub legacy_widget: bool,
    pub fields: Vec<(String, String)>,
    pub handler_msgs: Vec<String>,
    /// PLAN-981：每个 `on` 处理器**做的事**（消息名 → 赋值列表）。
    ///
    /// 此前只透出 `handler_msgs`（名字），handler 体内的 `count = count + 1`
    /// 与 `count = count + 2` 的**区别完全丢失**。979 要核"2:1 事件、各 N 次 Tick
    /// 后两实例各自推进几次"就必须知道每个 handler 的行为，否则只能去反查 HIR 体。
    ///
    /// 赋值右手是**原始表达式**；需要已解码值时看 `handler_assigns`。
    pub handler_assigns: Vec<(String, Vec<(String, Expr)>)>,
    /// PLAN-980 WEB #6p：每 handler 的**通道调用行**与**域外体标记**
    ///（msg → (rows, body_foreign)；实参投影原样、原源 span——lane 按
    /// 精确 span 经 a2x-ts 发射，body_foreign → 缺席旧道）。
    pub handler_channel_calls: Vec<(String, Vec<ComponentChannelCall>, bool)>,
    /// PLAN-981（G2）：每 handler 的**完整语句面**（msg → 源序语句）。
    /// `handler_assigns` 只是其中赋值子集。TS/WEB 复放车道（980）只复放
    /// 赋值——消费方见本表含 [`ComponentStmt::Let`]/[`ComponentStmt::If`]
    /// 时必须具名拒（部分复放 = 错状态值，禁止）；本描述面给出事实，
    /// 拒的执行点在消费车道（981 侧：age-component 面文法不含这两臂）。
    pub handler_stmts: Vec<(String, Vec<ComponentStmt>)>,
    /// PLAN-981：模型字段的**初值表达式**（名字 → 初值）。
    ///
    /// `fields` 只有 `(name, ty)` 拼写；作者的 `count int = 3` 里的 `3` 原先不在
    /// 描述面，979 无法核对"helper 初值改了，两个后端结果应随之改变"。
    pub field_inits: Vec<(String, Expr)>,
    /// 场景模式下每个实例的文本叶值（实例序；非场景编译为空）。
    pub instance_texts: Vec<Vec<ComponentText>>,
    /// 场景模式下每个实例、每个 model 字段的状态函数出口（PLAN-980 STATE：
    /// 消费者按 def id 逐字段取真值；非场景编译为空）。
    pub instance_states: Vec<Vec<ComponentStateOut>>,
    pub view: ComponentViewOut,
    pub span: Span,
}

/// 单个 (实例, 字段) 的状态函数出口：`__age_state_<i>_<field>()`。
#[derive(Clone, Debug)]
pub struct ComponentStateOut {
    pub field: String,
    /// 源类型词（`int`/`i32`/`bool`/`str`/`Str`；消费侧按此映射观察值）。
    pub ty: String,
    pub fn_name: String,
    pub def_id: String,
}

#[derive(Clone, Debug)]
pub struct ComponentViewOut {
    pub role: String,
    pub span: Span,
    pub texts: Vec<ComponentText>,
    /// PLAN-981（view-if 第二片）：view 内**全部**条件项的原源 span（树序，
    /// 含 else-if 链每层与命名 view 内的条件）——观察入口具名拒的判据与
    /// 锚点（首个=作者最前 `if`）。平铺 `texts` 不承载条件可见性，消费平铺
    /// 文本的观察入口见此非空必须 fail-closed（诊断锚 `cond_spans[0]`）。
    pub cond_spans: Vec<Span>,
    /// PLAN-981：已解析的实例引用（类型名已按绑定器符号解析）。
    pub node_refs: Vec<ComponentNodeRef>,
}

/// 版本化描述（981 消费面）。
#[derive(Clone, Debug)]
pub struct ComponentDescription {
    pub domain: &'static str,
    pub grammar_id: String,
    pub alias: LegacyWidgetAlias,
    pub nodes: Vec<ComponentNodeOut>,
}

/// 一次组件前门编译结果。
#[derive(Debug)]
pub struct ComponentCompilation {
    pub description: ComponentDescription,
    pub checked: CheckedModule,
    pub input_hash: String,
    /// 脱糖后模块内容的身份：换场景/换模型映射即换它（源哈希不含脱糖）。
    pub desugar_hash: u64,
    pub atom_text: String,
}

/// 组件面覆盖核对（V-11 的通用机制）：必需"构造/角色"清单逐项检查。
///
/// 必需项：`node`/`view`/`text` 角色，`model`（存在字段）、`on`（存在处理器）。
/// 缺项返回清单（调用方判红）；多出项不影响。产品字段级清单由 980 owner 提供，
/// 本函数只提供通用判据，不含产品语义。
pub fn component_coverage(
    description: &ComponentDescription,
    required: &[&str],
) -> Result<(), Vec<String>> {
    let mut present: Vec<&str> = Vec::new();
    for n in &description.nodes {
        present.push("node");
        if !n.view.role.is_empty() {
            present.push("view");
        }
        for t in &n.view.texts {
            present.push(t.role.as_str());
        }
        for per in &n.instance_texts {
            for t in per {
                present.push(t.role.as_str());
            }
        }
        if !n.fields.is_empty() {
            present.push("model");
        }
        if !n.handler_msgs.is_empty() {
            present.push("on");
        }
    }
    let missing: Vec<String> = required
        .iter()
        .filter(|want| !present.iter().any(|p| *p == **want))
        .map(|w| w.to_string())
        .collect();
    if missing.is_empty() {
        Ok(())
    } else {
        Err(missing)
    }
}
impl ComponentCompilation {
    /// 组件面证据身份（与领域接面同元组：id/version/grammar/源/兼容配置）。
    pub fn identity(&self) -> super::domain::DomainIdentity {
        super::domain::DomainIdentity {
            id: AGE_COMPONENT_DOMAIN,
            version: super::domain::DomainVersion { major: 1, minor: 0 },
            grammar_id: self.description.grammar_id.clone(),
            input_hash: self.input_hash.clone(),
            compat: matches!(self.description.alias, LegacyWidgetAlias::Accept),
        }
    }
}
/// PLAN-980：widget 工程源的反引号 f-string desugar（`` `…${expr}…` `` →
/// `__fstr(...)`，与 `f"…"` 同一生成物）。AGE 组件面所有入口统一先过此步；
/// 幂等（生成物无反引号）。f-string 内部 span 移位边界沿 PLAN-964 记录。
fn desugar_widget_src(src: &str) -> Result<String, Vec<Diagnostic>> {
    crate::source::fstr::desugar_widget_source(src).map_err(|m| {
        vec![text_diag(
            "source.fstr-syntax",
            format!("widget f-string: {m}"),
            Span {
                start: 0,
                end: src.len(),
            },
        )]
    })
}

/// 未受信候选投影（可单独测试；不接触 verify/后端）。
// ───────────────────────── PLAN-105 T-02：store 声明内联 ─────────────────────
//
// 组件面（单源含 store 声明）与包面（store 单元）共用同一套「共享 store 状态」
// 语义落地方式：把 store 的 model 字段并入组件字段（前缀 `st_`），msg 并入
// 组件 msg（前缀 `St_`），handler 同前缀并重写体内 `.field` → `.st_field`；
// 组件侧 `.store.field` 读/写改写成 `.st_field`。
//
// 同名字段按 Store 类型限定。跨 Store 读写须有明确归属，不能默认选第一项。

fn store_field_prefixed(name: &str) -> String {
    format!("st_{name}")
}

pub(crate) const STORE_CALL_MARKER: &str = "__age_store_call_";

fn store_msg_prefixed(name: &str) -> String {
    format!("St_{name}")
}

fn store_name_of(base: &Expr) -> String {
    match &base.kind {
        ExprKind::Var(v) => v.name.clone(),
        ExprKind::Field { name, .. } => name.name.clone(),
        _ => String::new(),
    }
}

/// `.store.<x>` 链的两形：`self.store.x`（点前缀投影）与 `store.x`（裸名）。
fn is_store_base(base: &Expr) -> bool {
    match &base.kind {
        ExprKind::Var(v) => v.name == "store",
        ExprKind::Field { base, name } => {
            name.name == "store" && matches!(&base.kind, ExprKind::Var(v) if v.name == "self")
        }
        _ => false,
    }
}

struct StoreFieldMap<'a> {
    /// Fields of the Store whose body is being rewritten.
    names: &'a [(String, String)],
    local_names: &'a [String],
    /// Positional peers of store_names. A qualified read must check its owner.
    maps: &'a [Vec<(String, String)>],
    /// Names of the Stores bound by this unit, for `<Store>.<field>` reads.
    store_names: &'a [String],
}

impl StoreFieldMap<'_> {
    fn qualified(&self, name: &str) -> Option<&str> {
        self.names
            .iter()
            .find(|(field, _)| field == name)
            .map(|(_, field)| field.as_str())
    }

    /// The checked-model field behind `.store.<field>` / `<Store>.<field>`.
    fn owned(&self, name: &str) -> Option<&str> {
        let mut hits = self.maps.iter().flatten().filter(|(field, _)| field == name);
        let (_, field) = hits.next()?;
        hits.next().is_none().then_some(field.as_str())
    }

    fn named(&self, owner: &str, name: &str) -> Option<&str> {
        let index = self.store_names.iter().position(|store| store == owner)?;
        self.maps[index]
            .iter()
            .find(|(field, _)| field == name)
            .map(|(_, field)| field.as_str())
    }

    fn is_store_name(&self, name: &str) -> bool {
        self.store_names.iter().any(|store| store == name)
    }

    fn unqualified(&self, name: &str) -> Option<&str> {
        if self.local_names.iter().any(|local| local == name) {
            return None;
        }
        self.qualified(name)
    }
}

fn rewrite_store_expr(e: &mut Expr, map: &StoreFieldMap<'_>) -> Result<(), Vec<Diagnostic>> {
    match &mut e.kind {
        ExprKind::Field { base, name } => {
            // A widget's own field takes precedence over the implicit import.
            if matches!(&base.kind, ExprKind::Var(v) if v.name == "self") {
                if let Some(prefixed) = map.unqualified(&name.name) {
                    name.name = prefixed.to_owned();
                }
                return Ok(());
            }
            if matches!(&base.kind, ExprKind::Var(v) if map.is_store_name(&v.name))
                || matches!(&base.kind, ExprKind::Field { base: recv, name: store }
                    if map.is_store_name(&store.name) && matches!(&recv.kind, ExprKind::Var(v) if v.name == "self"))
            {
                let Some(prefixed) = map.named(&store_name_of(base), &name.name) else {
                    return Err(vec![text_diag(
                        "source.age.component-unsupported",
                        format!(
                            "`{}.{}` is not a field of a Store bound by this unit",
                            store_name_of(base),
                            name.name
                        ),
                        e.span,
                    )]);
                };
                let span = e.span;
                e.kind = ExprKind::Field {
                    base: Box::new(Expr {
                        span,
                        kind: ExprKind::Var(Ident {
                            name: "self".to_string(),
                            span,
                        }),
                    }),
                    name: Ident {
                        name: prefixed.to_owned(),
                        span,
                    },
                };
                return Ok(());
            }
            if is_store_base(base) {
                let Some(prefixed) = map.owned(&name.name) else {
                    return Err(vec![text_diag(
                        "source.age.component-unsupported",
                        format!(
                            "`.store.{}` is not a field of the store declaration (S1)",
                            name.name
                        ),
                        e.span,
                    )]);
                };
                let span = e.span;
                e.kind = ExprKind::Field {
                    base: Box::new(Expr {
                        span,
                        kind: ExprKind::Var(Ident {
                            name: "self".to_string(),
                            span,
                        }),
                    }),
                    name: Ident {
                        name: prefixed.to_owned(),
                        span,
                    },
                };
                return Ok(());
            }
            rewrite_store_expr(base, map)
        }
        ExprKind::Method { recv, args, .. } | ExprKind::MethodCall { recv, args, .. } => {
            if is_store_base(recv) {
                // `store.<Msg>(…)` 在 store 内联阶段**展开**成对应 handler 体
                // （见 expand_store_calls）；此处原样保留，不误判为未接线。
                return Ok(());
            }
            rewrite_store_expr(recv, map)?;
            for a in args {
                rewrite_store_arg(a, map)?;
            }
            Ok(())
        }
        ExprKind::TextDisplay(inner) | ExprKind::Await(inner) | ExprKind::Go(inner) => {
            rewrite_store_expr(inner, map)
        }
        ExprKind::Unary { operand, .. } => rewrite_store_expr(operand, map),
        ExprKind::Binary { lhs, rhs, .. } => {
            rewrite_store_expr(lhs, map)?;
            rewrite_store_expr(rhs, map)
        }
        // PLAN-110：`if` 表达式（computed 的常见形态）分支里的 `.store.*` 也要按 store 字段映射重写，
        // 否则原样留下最终落到隐藏函数的 `no local named self`。
        ExprKind::If {
            cond,
            then,
            else_chain,
            els,
            ..
        } => {
            rewrite_store_expr(cond, map)?;
            rewrite_store_expr(then, map)?;
            for (condition, value) in else_chain {
                rewrite_store_expr(condition, map)?;
                rewrite_store_expr(value, map)?;
            }
            if let Some(value) = els {
                rewrite_store_expr(value, map)?;
            }
            Ok(())
        }
        ExprKind::Index { base, index } => {
            rewrite_store_expr(base, map)?;
            rewrite_store_expr(index, map)
        }
        ExprKind::Call { args, .. } => {
            for a in args {
                rewrite_store_arg(a, map)?;
            }
            Ok(())
        }
        // 记录构造与对象字面量里的字段值同样要按 store 字段映射重写
        // （`Todo { id: .next_id, text: .input, … }` 内的 `.next_id`）。
        ExprKind::CtorNamed { fields, .. } => {
            for f in fields.iter_mut() {
                rewrite_store_expr(&mut f.value, map)?;
            }
            Ok(())
        }
        ExprKind::ObjectLit { fields } => {
            for f in fields.iter_mut() {
                rewrite_store_expr(&mut f.value, map)?;
            }
            Ok(())
        }
        _ => Ok(()),
    }
}

fn rewrite_store_arg(
    a: &mut crate::source::ast::Arg,
    map: &StoreFieldMap<'_>,
) -> Result<(), Vec<Diagnostic>> {
    match a {
        crate::source::ast::Arg::Pos(e) | crate::source::ast::Arg::MovePos(e) => {
            rewrite_store_expr(e, map)
        }
        crate::source::ast::Arg::Named { value, .. } => rewrite_store_expr(value, map),
    }
}

fn rewrite_store_stmts(
    stmts: &mut [ComponentStmt],
    map: &StoreFieldMap<'_>,
) -> Result<(), Vec<Diagnostic>> {
    for st in stmts {
        match st {
            ComponentStmt::Assign(a) => {
                if (a.field == "store" || map.is_store_name(&a.field)) && !a.path.is_empty() {
                    let target = &a.path[0];
                    let resolved = if a.field == "store" {
                        map.owned(&target.name)
                    } else {
                        map.named(&a.field, &target.name)
                    };
                    let Some(prefixed) = resolved else {
                        return Err(vec![text_diag(
                            "source.age.component-unsupported",
                            format!(
                                "`{}.{}` is not a field of a Store bound by this unit",
                                a.field, target.name
                            ),
                            a.span,
                        )]);
                    };
                    a.field = prefixed.to_owned();
                    a.path.remove(0);
                    a.bare = false;
                } else if let Some(prefixed) = map.unqualified(&a.field) {
                    a.field = prefixed.to_owned();
                }
                rewrite_store_expr(&mut a.rhs, map)?;
            }
            ComponentStmt::Call { call: value, .. }
            | ComponentStmt::Let { value, .. }
            | ComponentStmt::Effect { value, .. }
            | ComponentStmt::Focus { target: value, .. }
            | ComponentStmt::Navigate {
                destination: Some(value),
                ..
            }
            | ComponentStmt::AssignLocal { value, .. } => rewrite_store_expr(value, map)?,
            ComponentStmt::Send { args, .. } => {
                for arg in args {
                    rewrite_store_expr(arg, map)?;
                }
            }
            ComponentStmt::If {
                cond, then, els, ..
            } => {
                rewrite_store_expr(cond, map)?;
                rewrite_store_stmts(then, map)?;
                if let Some(e) = els {
                    rewrite_store_stmts(e, map)?;
                }
            }
            ComponentStmt::While { cond, body, .. } => {
                rewrite_store_expr(cond, map)?;
                rewrite_store_stmts(body, map)?;
            }
            ComponentStmt::For { iter, body, .. } => {
                rewrite_store_expr(iter, map)?;
                rewrite_store_stmts(body, map)?;
            }
            ComponentStmt::Try { body, catch, .. } => {
                rewrite_store_stmts(body, map)?;
                rewrite_store_stmts(catch, map)?;
            }
            ComponentStmt::Return {
                value: Some(value), ..
            } => rewrite_store_expr(value, map)?,
            ComponentStmt::Navigate {
                destination: None, ..
            }
            | ComponentStmt::Return { value: None, .. }
            | ComponentStmt::Break { .. }
            | ComponentStmt::Continue { .. } => {}
        }
    }
    Ok(())
}

/// `store.<Msg>(args)` 调用识别：返回 (Msg, args)。
fn store_call_parts(call: &Expr) -> Option<(String, Vec<Expr>)> {
    match &call.kind {
        ExprKind::MethodCall {
            recv, name, args, ..
        } => {
            if !is_store_base(recv) {
                return None;
            }
            let mut out = Vec::new();
            for a in args {
                match a {
                    crate::source::ast::Arg::Pos(e) | crate::source::ast::Arg::MovePos(e) => {
                        out.push(e.clone())
                    }
                    crate::source::ast::Arg::Named { value, .. } => out.push(value.clone()),
                }
            }
            Some((name.name.clone(), out))
        }
        _ => None,
    }
}

/// `<Store>.<Msg>(args)` 调用语句归一成 `store.<Msg>(args)`：只认接收者是**本 store
/// 名字**的裸标识符，其它接收者（局部量、别的 store、未知名字）原样保留。
/// 多 Store 单元传入 `tag` 时方法名一并改成 `<Store>_<Msg>`，让两个 Store 的
/// 同名消息（023 的 `Init`）各归各的 handler。
fn normalize_qualified_store_calls(stmts: &mut [ComponentStmt], store: &str) {
    tag_qualified_store_calls(stmts, store, None);
}

fn tag_qualified_store_calls(stmts: &mut [ComponentStmt], store: &str, tag: Option<&str>) {
    fn tag_call(call: &mut Expr, store: &str, tag: Option<&str>) {
        if let ExprKind::MethodCall { recv, name, .. } = &mut call.kind {
            if matches!(&recv.kind, ExprKind::Var(v) if v.name == store) {
                let span = recv.span;
                recv.kind = ExprKind::Var(Ident {
                    name: "store".to_string(),
                    span,
                });
                if let Some(tag) = tag {
                    name.name = format!("{tag}_{}", name.name);
                }
            }
        }
    }
    for stmt in stmts {
        match stmt {
            ComponentStmt::Call { call, .. } | ComponentStmt::Effect { value: call, .. } => {
                tag_call(call, store, tag)
            }
            ComponentStmt::If { then, els, .. } => {
                tag_qualified_store_calls(then, store, tag);
                if let Some(els) = els {
                    tag_qualified_store_calls(els, store, tag);
                }
            }
            ComponentStmt::For { body, .. } | ComponentStmt::While { body, .. } => {
                tag_qualified_store_calls(body, store, tag);
            }
            ComponentStmt::Try { body, catch, .. } => {
                tag_qualified_store_calls(body, store, tag);
                tag_qualified_store_calls(catch, store, tag);
            }
            _ => {}
        }
    }
}

/// PLAN-1254（墙③）：store handler 体里**不带限定**的自调用 `.Msg(…)` /
/// `Msg(…)`——`Msg` 是本 store 声明的消息（非 helper 函数）——归一成限定拼写
/// `<Store>.<Msg>(…)`，随后与作者手写的 `Store.<Msg>(…)`（PLAN-116）走同一条
/// 内联展开。只认本 store 的消息名；同名的局部绑定/形参遮蔽时不改写
///（那是作者在调局部量），其它名字原样留给各自的具名拒。
fn normalize_store_self_calls(
    stmts: &mut [ComponentStmt],
    store_name: &str,
    store_msgs: &std::collections::BTreeSet<String>,
    bound: &[String],
) {
    fn is_bound(name: &str, bound: &[String]) -> bool {
        bound.iter().any(|b| b == name)
    }
    let mut bound = bound.to_vec();
    for stmt in stmts.iter_mut() {
        match stmt {
            ComponentStmt::Call { call, .. } | ComponentStmt::Effect { value: call, .. } => {
                // 只认语句位的自由调用 `Msg(…)`（位置/具名实参原样保留）。
                if let ExprKind::Call { callee, .. } = &call.kind {
                    // 与宿主裸调用同名时宿主优先：`console_log(…)` 这类调用在施工前就按
                    // 宿主调用放行，不因 store 恰好有同名 handler 而被改写成自调用。
                    if store_msgs.contains(&callee.name)
                        && !is_bound(&callee.name, &bound)
                        && !super::widget_host_ops::is_bare_callee(&callee.name)
                    {
                        let span = call.span;
                        let ExprKind::Call { callee, args, .. } =
                            std::mem::replace(&mut call.kind, ExprKind::BoolLit(false))
                        else {
                            unreachable!("matched Call above")
                        };
                        call.kind = ExprKind::MethodCall {
                            // 接收者写成本 store 的名字：随后的限定自调用归一会按
                            // 单/多 Store 决定是否给方法名带 Store 名。
                            recv: Box::new(Expr {
                                span,
                                kind: ExprKind::Var(Ident { name: store_name.to_string(), span }),
                            }),
                            name: callee,
                            args,
                            instance: None,
                        };
                    }
                }
            }
            ComponentStmt::Let { name, .. } => bound.push(name.name.clone()),
            ComponentStmt::If { then, els, .. } => {
                normalize_store_self_calls(then, store_name, store_msgs, &bound);
                if let Some(els) = els {
                    normalize_store_self_calls(els, store_name, store_msgs, &bound);
                }
            }
            ComponentStmt::For { name, body, .. } => {
                let mut inner = bound.clone();
                inner.push(name.name.clone());
                normalize_store_self_calls(body, store_name, store_msgs, &inner);
            }
            ComponentStmt::While { body, .. } => {
                normalize_store_self_calls(body, store_name, store_msgs, &bound);
            }
            ComponentStmt::Try { body, catch, .. } => {
                normalize_store_self_calls(body, store_name, store_msgs, &bound);
                normalize_store_self_calls(catch, store_name, store_msgs, &bound);
            }
            _ => {}
        }
    }
}

fn qualify_store_messages(stmts: &mut [ComponentStmt]) {
    qualify_store_messages_with(stmts, &|_, msg: &str| msg.to_string(), "");
}

/// store handler 体里的 `Send <Msg>` 指向本 store 的消息：改成前缀后的消息名。
fn qualify_store_messages_with(
    stmts: &mut [ComponentStmt],
    key_of: &dyn Fn(&str, &str) -> String,
    store: &str,
) {
    for stmt in stmts {
        match stmt {
            ComponentStmt::Send { message, .. } => {
                *message = store_msg_prefixed(&key_of(store, message));
            }
            ComponentStmt::If { then, els, .. } => {
                qualify_store_messages_with(then, key_of, store);
                if let Some(els) = els {
                    qualify_store_messages_with(els, key_of, store);
                }
            }
            ComponentStmt::While { body, .. } | ComponentStmt::For { body, .. } => {
                qualify_store_messages_with(body, key_of, store);
            }
            ComponentStmt::Try { body, catch, .. } => {
                qualify_store_messages_with(body, key_of, store);
                qualify_store_messages_with(catch, key_of, store);
            }
            _ => {}
        }
    }
}

/// 把 store handler 的形参替换成调用实参（只换 `Var(param)`）。
fn subst_params_expr(e: &mut Expr, subs: &[(String, Expr)]) {
    match &mut e.kind {
        ExprKind::Var(v) => {
            if let Some((_, arg)) = subs.iter().find(|(n, _)| *n == v.name) {
                let span = e.span;
                let mut arg = arg.clone();
                arg.span = span;
                *e = arg;
            }
        }
        ExprKind::Field { base, .. } => subst_params_expr(base, subs),
        ExprKind::Method { recv, args, .. } | ExprKind::MethodCall { recv, args, .. } => {
            subst_params_expr(recv, subs);
            for a in args {
                match a {
                    crate::source::ast::Arg::Pos(x) | crate::source::ast::Arg::MovePos(x) => {
                        subst_params_expr(x, subs)
                    }
                    crate::source::ast::Arg::Named { value, .. } => subst_params_expr(value, subs),
                }
            }
        }
        ExprKind::TextDisplay(x) | ExprKind::Await(x) | ExprKind::Go(x) => {
            subst_params_expr(x, subs)
        }
        ExprKind::Unary { operand, .. } => subst_params_expr(operand, subs),
        ExprKind::Binary { lhs, rhs, .. } => {
            subst_params_expr(lhs, subs);
            subst_params_expr(rhs, subs);
        }
        ExprKind::If {
            cond,
            then,
            else_chain,
            els,
            ..
        } => {
            subst_params_expr(cond, subs);
            subst_params_expr(then, subs);
            for (condition, value) in else_chain {
                subst_params_expr(condition, subs);
                subst_params_expr(value, subs);
            }
            if let Some(value) = els {
                subst_params_expr(value, subs);
            }
        }
        ExprKind::Index { base, index } => {
            subst_params_expr(base, subs);
            subst_params_expr(index, subs);
        }
        ExprKind::Call { args, .. } => {
            for a in args {
                match a {
                    crate::source::ast::Arg::Pos(x) | crate::source::ast::Arg::MovePos(x) => {
                        subst_params_expr(x, subs)
                    }
                    crate::source::ast::Arg::Named { value, .. } => subst_params_expr(value, subs),
                }
            }
        }
        // PLAN-120（T-14）：集合/记录字面量里的形参引用必须一起替换——store
        // handler 体展开（`store.Mark(k)` → 体内 `.tabs.push(TabsRow { … k … })`）
        // 此前不下钻 `ArrayLit`/`ObjectLit`/`CtorNamed`，展开后的字面量仍带
        // 形参名，进 verify 报 `no local named k`（041 的元素字段写形态）。
        ExprKind::TupleLit(items) | ExprKind::ArrayLit(items) => {
            for item in items {
                subst_params_expr(item, subs);
            }
        }
        ExprKind::ObjectLit { fields } => {
            for field in fields {
                subst_params_expr(&mut field.value, subs);
            }
        }
        ExprKind::CtorNamed { fields, .. } => {
            for field in fields {
                subst_params_expr(&mut field.value, subs);
            }
        }
        _ => {}
    }
}

fn subst_params_stmts(stmts: &mut [ComponentStmt], subs: &[(String, Expr)]) {
    for st in stmts {
        match st {
            ComponentStmt::Assign(a) => subst_params_expr(&mut a.rhs, subs),
            ComponentStmt::Call { call: value, .. }
            | ComponentStmt::Let { value, .. }
            | ComponentStmt::Effect { value, .. }
            | ComponentStmt::Focus { target: value, .. }
            | ComponentStmt::Navigate {
                destination: Some(value),
                ..
            }
            | ComponentStmt::AssignLocal { value, .. } => subst_params_expr(value, subs),
            ComponentStmt::Send { args, .. } => {
                for arg in args {
                    subst_params_expr(arg, subs);
                }
            }
            ComponentStmt::If {
                cond, then, els, ..
            } => {
                subst_params_expr(cond, subs);
                subst_params_stmts(then, subs);
                if let Some(e) = els {
                    subst_params_stmts(e, subs);
                }
            }
            ComponentStmt::While { cond, body, .. } => {
                subst_params_expr(cond, subs);
                subst_params_stmts(body, subs);
            }
            ComponentStmt::For { iter, body, .. } => {
                subst_params_expr(iter, subs);
                subst_params_stmts(body, subs);
            }
            ComponentStmt::Try { body, catch, .. } => {
                subst_params_stmts(body, subs);
                subst_params_stmts(catch, subs);
            }
            ComponentStmt::Return {
                value: Some(value), ..
            } => subst_params_expr(value, subs),
            ComponentStmt::Navigate {
                destination: None, ..
            }
            | ComponentStmt::Return { value: None, .. }
            | ComponentStmt::Break { .. }
            | ComponentStmt::Continue { .. } => {}
        }
    }
}

/// 递归重写 view 树里的 store 引用（循环体/条件体/元素条目/文本叶——循环体文本
/// 叶不进 `texts`，必须单独走）。
fn rewrite_store_view_items(
    items: &mut [ComponentViewItem],
    map: &StoreFieldMap<'_>,
    widget_own_msgs: &[String],
    store_msgs: &[(String, String)],
) -> Result<(), Vec<Diagnostic>> {
    for item in items {
        match item {
            ComponentViewItem::Text(t) => rewrite_store_expr(&mut t.expr, map)?,
            ComponentViewItem::Element(e) => {
                if let Some(label) = &mut e.label {
                    rewrite_store_expr(label, map)?;
                }
                rewrite_store_view_items(&mut e.items, map, widget_own_msgs, store_msgs)?;
            }
            ComponentViewItem::Entry(en) => {
                if en.is_event {
                    let event_name = match &mut en.value {
                        ComponentEntryValue::Expr(Expr {
                            kind: ExprKind::Field { base, name },
                            ..
                        }) if matches!(&base.kind, ExprKind::Var(v) if v.name == "self") => {
                            Some(name)
                        }
                        ComponentEntryValue::Expr(Expr {
                            kind: ExprKind::MethodCall { recv, name, .. },
                            ..
                        }) if matches!(&recv.kind, ExprKind::Var(v) if v.name == "self") => {
                            Some(name)
                        }
                        _ => None,
                    };
                    if let Some(name) = event_name {
                        if !widget_own_msgs.iter().any(|m| m == &name.name) {
                            let mut matches = store_msgs
                                .iter()
                                .filter(|(orig, _)| orig == &name.name)
                                .map(|(_, prefixed)| prefixed.as_str());
                            if let Some(prefixed) = matches.next() {
                                if matches.next().is_some() {
                                    return Err(vec![text_diag(
                                        "source.age.component-unsupported",
                                        format!(
                                            "view event `.{}` is ambiguous across multiple bound Stores",
                                            name.name
                                        ),
                                        en.span,
                                    )]);
                                }
                                name.name = prefixed.to_owned();
                            }
                        }
                    }
                }
                match &mut en.value {
                    ComponentEntryValue::Expr(x) => rewrite_store_expr(x, map)?,
                    ComponentEntryValue::Lambda { stmts, .. } => {
                        rewrite_store_stmts(stmts, map)?;
                    }
                    // PLAN-116（U05 030 `playlist.at`）：**条件样式值**的分支与条件
                    // 同样要重写 `.store.*`；此前 Entry 只处理 Expr/Lambda，条件样式的
                    // `.store.current_id` 留在原样，最终落到隐藏函数的
                    // "no local named `self`"。
                    ComponentEntryValue::If {
                        cond,
                        then_value,
                        else_chain,
                        else_value,
                    } => {
                        rewrite_store_expr(cond, map)?;
                        rewrite_store_expr(then_value, map)?;
                        for (chain_cond, chain_value) in else_chain.iter_mut() {
                            rewrite_store_expr(chain_cond, map)?;
                            rewrite_store_expr(chain_value, map)?;
                        }
                        rewrite_store_expr(else_value, map)?;
                    }
                    // 类名列表里的条件样式同理（`[ "a", if c { "b" } else { "c" } ]`）。
                    ComponentEntryValue::ClassList(parts) => {
                        for part in parts.iter_mut() {
                            match part {
                                ComponentClassPart::Value(value) => rewrite_store_expr(value, map)?,
                                ComponentClassPart::If {
                                    cond,
                                    then_value,
                                    else_value,
                                } => {
                                    rewrite_store_expr(cond, map)?;
                                    rewrite_store_expr(then_value, map)?;
                                    rewrite_store_expr(else_value, map)?;
                                }
                            }
                        }
                    }
                    ComponentEntryValue::ChildEvent(_) => {}
                }
            }
            ComponentViewItem::Cond(c) => {
                rewrite_store_expr(&mut c.cond, map)?;
                rewrite_store_view_items(&mut c.then_items, map, widget_own_msgs, store_msgs)?;
                rewrite_store_view_items(&mut c.else_items, map, widget_own_msgs, store_msgs)?;
            }
            ComponentViewItem::For(f) => {
                rewrite_store_expr(&mut f.iter, map)?;
                if let Some(key) = &mut f.key {
                    rewrite_store_expr(key, map)?;
                }
                rewrite_store_view_items(&mut f.items, map, widget_own_msgs, store_msgs)?;
            }
        }
    }
    Ok(())
}

/// PLAN-105 T-02（U03 真语料 016）：`computed` 成员在文本叶里以 `.name` 引用，
/// 但 computed 不是模型字段（无 `self.name` 绑定）——把它**内联替换**成成员值
/// 表达式（原语义=每次渲染按当前状态求值；内联保持纯函数语义）。
fn inline_computed_expr(
    e: &mut Expr,
    computed: &[(String, Expr)],
    depth: usize,
) -> Result<(), Vec<Diagnostic>> {
    if depth > 8 {
        return Err(vec![text_diag(
            "source.age.component-unsupported",
            "computed member expansion exceeded the depth limit (cyclic computed)".to_string(),
            e.span,
        )]);
    }
    match &mut e.kind {
        ExprKind::Field { base, name } => {
            if matches!(&base.kind, ExprKind::Var(v) if v.name == "self") {
                if let Some((_, value)) = computed.iter().find(|(n, _)| *n == name.name) {
                    let mut value = value.clone();
                    inline_computed_expr(&mut value, computed, depth + 1)?;
                    let span = e.span;
                    value.span = span;
                    *e = value;
                    return Ok(());
                }
                return Ok(());
            }
            inline_computed_expr(base, computed, depth)
        }
        ExprKind::Method { recv, args, .. } | ExprKind::MethodCall { recv, args, .. } => {
            inline_computed_expr(recv, computed, depth)?;
            for a in args {
                match a {
                    crate::source::ast::Arg::Pos(x) | crate::source::ast::Arg::MovePos(x) => {
                        inline_computed_expr(x, computed, depth)?
                    }
                    crate::source::ast::Arg::Named { value, .. } => {
                        inline_computed_expr(value, computed, depth)?
                    }
                }
            }
            Ok(())
        }
        ExprKind::Call { args, .. } => {
            for a in args {
                match a {
                    crate::source::ast::Arg::Pos(x) | crate::source::ast::Arg::MovePos(x) => {
                        inline_computed_expr(x, computed, depth)?
                    }
                    crate::source::ast::Arg::Named { value, .. } => {
                        inline_computed_expr(value, computed, depth)?
                    }
                }
            }
            Ok(())
        }
        ExprKind::TextDisplay(x) | ExprKind::Await(x) | ExprKind::Go(x) => {
            inline_computed_expr(x, computed, depth)
        }
        ExprKind::Unary { operand, .. } => inline_computed_expr(operand, computed, depth),
        ExprKind::Binary { lhs, rhs, .. } => {
            inline_computed_expr(lhs, computed, depth)?;
            inline_computed_expr(rhs, computed, depth)
        }
        ExprKind::Index { base, index } => {
            inline_computed_expr(base, computed, depth)?;
            inline_computed_expr(index, computed, depth)
        }
        ExprKind::ObjectLit { fields } => {
            for field in fields {
                inline_computed_expr(&mut field.value, computed, depth)?;
            }
            Ok(())
        }
        ExprKind::If {
            cond,
            then,
            else_chain,
            els,
            ..
        } => {
            inline_computed_expr(cond, computed, depth)?;
            inline_computed_expr(then, computed, depth)?;
            for (condition, value) in else_chain {
                inline_computed_expr(condition, computed, depth)?;
                inline_computed_expr(value, computed, depth)?;
            }
            if let Some(value) = els {
                inline_computed_expr(value, computed, depth)?;
            }
            Ok(())
        }
        _ => Ok(()),
    }
}

fn inline_computed_stmts(
    stmts: &mut [ComponentStmt],
    computed: &[(String, Expr)],
) -> Result<(), Vec<Diagnostic>> {
    for st in stmts {
        match st {
            ComponentStmt::Assign(a) => inline_computed_expr(&mut a.rhs, computed, 0)?,
            ComponentStmt::Call { call: value, .. }
            | ComponentStmt::Let { value, .. }
            | ComponentStmt::Effect { value, .. }
            | ComponentStmt::Focus { target: value, .. }
            | ComponentStmt::Navigate {
                destination: Some(value),
                ..
            }
            | ComponentStmt::AssignLocal { value, .. } => inline_computed_expr(value, computed, 0)?,
            ComponentStmt::Send { args, .. } => {
                for arg in args {
                    inline_computed_expr(arg, computed, 0)?;
                }
            }
            ComponentStmt::If {
                cond, then, els, ..
            } => {
                inline_computed_expr(cond, computed, 0)?;
                inline_computed_stmts(then, computed)?;
                if let Some(e) = els {
                    inline_computed_stmts(e, computed)?;
                }
            }
            ComponentStmt::While { cond, body, .. } => {
                inline_computed_expr(cond, computed, 0)?;
                inline_computed_stmts(body, computed)?;
            }
            ComponentStmt::For { iter, body, .. } => {
                inline_computed_expr(iter, computed, 0)?;
                inline_computed_stmts(body, computed)?;
            }
            ComponentStmt::Try { body, catch, .. } => {
                inline_computed_stmts(body, computed)?;
                inline_computed_stmts(catch, computed)?;
            }
            ComponentStmt::Return {
                value: Some(value), ..
            } => inline_computed_expr(value, computed, 0)?,
            ComponentStmt::Navigate {
                destination: None, ..
            }
            | ComponentStmt::Return { value: None, .. }
            | ComponentStmt::Break { .. }
            | ComponentStmt::Continue { .. } => {}
        }
    }
    Ok(())
}

fn inline_computed_view_items(
    items: &mut [ComponentViewItem],
    computed: &[(String, Expr)],
) -> Result<(), Vec<Diagnostic>> {
    for item in items {
        match item {
            ComponentViewItem::Text(t) => inline_computed_expr(&mut t.expr, computed, 0)?,
            ComponentViewItem::Element(e) => {
                if let Some(label) = &mut e.label {
                    inline_computed_expr(label, computed, 0)?;
                }
                inline_computed_view_items(&mut e.items, computed)?;
            }
            ComponentViewItem::Entry(en) => match &mut en.value {
                ComponentEntryValue::Expr(x) => inline_computed_expr(x, computed, 0)?,
                ComponentEntryValue::Lambda { stmts, .. } => {
                    inline_computed_stmts(stmts, computed)?
                }
                _ => {}
            },
            ComponentViewItem::Cond(c) => {
                inline_computed_expr(&mut c.cond, computed, 0)?;
                inline_computed_view_items(&mut c.then_items, computed)?;
                inline_computed_view_items(&mut c.else_items, computed)?;
            }
            ComponentViewItem::For(f) => {
                inline_computed_expr(&mut f.iter, computed, 0)?;
                if let Some(key) = &mut f.key {
                    inline_computed_expr(key, computed, 0)?;
                }
                inline_computed_view_items(&mut f.items, computed)?;
            }
        }
    }
    Ok(())
}

fn computed_expressions(members: &[ComponentMemberRow]) -> Vec<(String, Expr)> {
    members
        .iter()
        .filter(|m| m.role == "computed")
        .filter_map(|m| m.value.clone().map(|v| (m.name.clone(), v)))
        .collect()
}

pub(super) fn inline_package_handler_computed_members(
    node: &mut ComponentNode,
) -> Result<(), Vec<Diagnostic>> {
    let computed = computed_expressions(&node.members);
    if !computed.is_empty() {
        for member in &mut node.members {
            if member.role == "computed" {
                if let Some(expr) = &mut member.value {
                    inline_computed_expr(expr, &computed, 0)?;
                }
            }
        }
        for handler in &mut node.handlers {
            inline_computed_stmts(&mut handler.stmts, &computed)?;
        }
    }
    Ok(())
}

/// 把 node 的 `computed` 成员内联进文本叶/树/处理器（computed 不是字段）。
pub(crate) fn inline_computed_members(node: &mut ComponentNode) -> Result<(), Vec<Diagnostic>> {
    let computed = computed_expressions(&node.members);
    if computed.is_empty() {
        return Ok(());
    }
    for member in &mut node.members {
        if member.role == "computed" {
            if let Some(expr) = &mut member.value {
                inline_computed_expr(expr, &computed, 0)?;
            }
        }
    }
    for t in &mut node.view.texts {
        inline_computed_expr(&mut t.expr, &computed, 0)?;
    }
    inline_computed_view_items(&mut node.view.tree, &computed)?;
    for (_, items) in &mut node.view.named_trees {
        inline_computed_view_items(items, &computed)?;
    }
    for h in &mut node.handlers {
        inline_computed_stmts(&mut h.stmts, &computed)?;
    }
    Ok(())
}

/// PLAN-120（T-14）：legacy widget 未写 `msg` 块时，`.Msg(i) -> { store.Msg(i) }`
/// 的载荷由投影期合成——非赋值体走缺省 `str`。导入 store 之后按 store 的
/// `msg` 声明（缺省退到 handler 形参注解）回填这些消息的载荷拼写，使展开后的
/// store 体（`.tabs[i]` 等）拿到声明的 `int`。作者显式注解优先，不改。
pub(crate) fn bind_store_delegation_payloads(widget: &mut ComponentNode, store: &ComponentStore) {
    let mut updates: Vec<(String, Vec<String>)> = Vec::new();
    for handler in &widget.handlers {
        if handler.msg == "Tick" || handler.empty_params || handler.params.is_empty() {
            continue;
        }
        if handler
            .param_annotations
            .iter()
            .any(|annotation| annotation.is_some())
        {
            continue;
        }
        let Some(target) = handler.stmts.iter().find_map(|statement| match statement {
            ComponentStmt::Call { call, .. } | ComponentStmt::Effect { value: call, .. } => {
                store_call_message(call)
            }
            _ => None,
        }) else {
            continue;
        };
        let payload = store
            .messages
            .iter()
            .find(|message| message.name == target)
            .map(|message| message.payload.clone())
            .or_else(|| {
                store
                    .handlers
                    .iter()
                    .find(|handler| handler.msg == target)
                    .map(|handler| {
                        handler
                            .param_annotations
                            .iter()
                            .map(|annotation| {
                                annotation
                                    .as_ref()
                                    .map(|(spelling, _)| spelling.clone())
                                    .unwrap_or_else(|| "str".to_string())
                            })
                            .collect()
                    })
            });
        let Some(payload) = payload else { continue };
        if payload.len() != handler.params.len() {
            continue;
        }
        updates.push((handler.msg.clone(), payload));
    }
    for (name, payload) in updates {
        if let Some(message) = widget
            .messages
            .iter_mut()
            .find(|message| message.name == name)
        {
            message.payload = payload;
        }
    }
}

/// `store.Msg(args)` / `.store.Msg(args)` 的 store 消息名。
fn store_call_message(call: &Expr) -> Option<String> {
    let (ExprKind::MethodCall { recv, name, .. } | ExprKind::Method { recv, name, .. }) =
        &call.kind
    else {
        return None;
    };
    let is_store = match &recv.kind {
        ExprKind::Var(id) => id.name == "store",
        ExprKind::Field { base, name } => {
            name.name == "store" && matches!(&base.kind, ExprKind::Var(id) if id.name == "self")
        }
        _ => false,
    };
    is_store.then(|| name.name.clone())
}

fn stmts_have_return_value(stmts: &[ComponentStmt]) -> bool {
    stmts.iter().any(|st| match st {
        ComponentStmt::Return { value: Some(_), .. } => true,
        ComponentStmt::If { then, els, .. } => {
            stmts_have_return_value(then) || els.as_deref().is_some_and(stmts_have_return_value)
        }
        ComponentStmt::While { body, .. } | ComponentStmt::For { body, .. } => {
            stmts_have_return_value(body)
        }
        ComponentStmt::Try { body, catch, .. } => {
            stmts_have_return_value(body) || stmts_have_return_value(catch)
        }
        _ => false,
    })
}

fn expr_touches_store_state(e: &Expr, store_name: &str) -> bool {
    match &e.kind {
        ExprKind::Field { base, .. } => {
            matches!(&base.kind, ExprKind::Var(v) if v.name == "self" || v.name == "store" || v.name == store_name)
                || expr_touches_store_state(base, store_name)
        }
        ExprKind::Method { recv, args, .. } | ExprKind::MethodCall { recv, args, .. } => {
            expr_touches_store_state(recv, store_name)
                || args.iter().any(|a| match a {
                    crate::source::ast::Arg::Pos(x)
                    | crate::source::ast::Arg::MovePos(x)
                    | crate::source::ast::Arg::Named { value: x, .. } => {
                        expr_touches_store_state(x, store_name)
                    }
                })
        }
        ExprKind::Call { args, .. } | ExprKind::ConstCall { args, .. } => args.iter().any(|a| match a {
            crate::source::ast::Arg::Pos(x)
            | crate::source::ast::Arg::MovePos(x)
            | crate::source::ast::Arg::Named { value: x, .. } => {
                expr_touches_store_state(x, store_name)
            }
        }),
        ExprKind::CallValue { callee, args } => {
            expr_touches_store_state(callee, store_name)
                || args.iter().any(|a| match a {
                    crate::source::ast::Arg::Pos(x)
                    | crate::source::ast::Arg::MovePos(x)
                    | crate::source::ast::Arg::Named { value: x, .. } => {
                        expr_touches_store_state(x, store_name)
                    }
                })
        }
        ExprKind::TextDisplay(inner) | ExprKind::Await(inner) | ExprKind::Go(inner) => {
            expr_touches_store_state(inner, store_name)
        }
        ExprKind::Unary { operand, .. } => expr_touches_store_state(operand, store_name),
        ExprKind::Binary { lhs, rhs, .. } => {
            expr_touches_store_state(lhs, store_name) || expr_touches_store_state(rhs, store_name)
        }
        ExprKind::Index { base, index } => {
            expr_touches_store_state(base, store_name) || expr_touches_store_state(index, store_name)
        }
        ExprKind::If {
            cond,
            then,
            else_chain,
            els,
            ..
        } => {
            expr_touches_store_state(cond, store_name)
                || expr_touches_store_state(then, store_name)
                || else_chain.iter().any(|(c, v)| {
                    expr_touches_store_state(c, store_name)
                        || expr_touches_store_state(v, store_name)
                })
                || els
                    .as_deref()
                    .is_some_and(|x| expr_touches_store_state(x, store_name))
        }
        ExprKind::ArrayLit(items) | ExprKind::TupleLit(items) => {
            items.iter().any(|x| expr_touches_store_state(x, store_name))
        }
        ExprKind::ArrayConditionalElem { cond, value } => {
            expr_touches_store_state(cond, store_name) || expr_touches_store_state(value, store_name)
        }
        ExprKind::ObjectLit { fields, .. } => fields
            .iter()
            .any(|f| expr_touches_store_state(&f.value, store_name)),
        ExprKind::CtorNamed { fields, .. } => fields
            .iter()
            .any(|f| expr_touches_store_state(&f.value, store_name)),
        _ => false,
    }
}

fn stmts_touch_store_state(stmts: &[ComponentStmt], store_name: &str) -> bool {
    stmts.iter().any(|st| match st {
        ComponentStmt::Assign(_)
        | ComponentStmt::Send { .. }
        | ComponentStmt::Focus { .. }
        | ComponentStmt::Navigate { .. } => true,
        ComponentStmt::Let { value, .. }
        | ComponentStmt::AssignLocal { value, .. }
        | ComponentStmt::Effect { value, .. }
        | ComponentStmt::Call { call: value, .. } => expr_touches_store_state(value, store_name),
        ComponentStmt::Return { value: Some(v), .. } => expr_touches_store_state(v, store_name),
        ComponentStmt::Return { value: None, .. }
        | ComponentStmt::Break { .. }
        | ComponentStmt::Continue { .. } => false,
        ComponentStmt::If { cond, then, els, .. } => {
            expr_touches_store_state(cond, store_name)
                || stmts_touch_store_state(then, store_name)
                || els
                    .as_deref()
                    .is_some_and(|e| stmts_touch_store_state(e, store_name))
        }
        ComponentStmt::While { cond, body, .. } => {
            expr_touches_store_state(cond, store_name) || stmts_touch_store_state(body, store_name)
        }
        ComponentStmt::For { iter, body, .. } => {
            expr_touches_store_state(iter, store_name) || stmts_touch_store_state(body, store_name)
        }
        ComponentStmt::Try { body, catch, .. } => {
            stmts_touch_store_state(body, store_name) || stmts_touch_store_state(catch, store_name)
        }
    })
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum InferredHelperRet {
    Str,
    Bool,
    Int,
    Unknown,
}

fn infer_helper_expr_kind(e: &Expr) -> InferredHelperRet {
    match &e.kind {
        ExprKind::StrLit(_) => InferredHelperRet::Str,
        ExprKind::BoolLit(_) => InferredHelperRet::Bool,
        ExprKind::IntLit(_) | ExprKind::Index { .. } => InferredHelperRet::Int,
        ExprKind::MethodCall { name, .. } | ExprKind::Method { name, .. }
            if name.name == "to_string" =>
        {
            InferredHelperRet::Str
        }
        ExprKind::Binary { op, lhs, rhs } => {
            use crate::source::ast::BinOp;
            match op {
                BinOp::Eq | BinOp::Ne | BinOp::Lt | BinOp::Le | BinOp::Gt | BinOp::Ge
                | BinOp::And | BinOp::Or => InferredHelperRet::Bool,
                BinOp::Add => {
                    if infer_helper_expr_kind(lhs) == InferredHelperRet::Str
                        || infer_helper_expr_kind(rhs) == InferredHelperRet::Str
                    {
                        InferredHelperRet::Str
                    } else if infer_helper_expr_kind(lhs) == InferredHelperRet::Int
                        && infer_helper_expr_kind(rhs) == InferredHelperRet::Int
                    {
                        InferredHelperRet::Int
                    } else {
                        InferredHelperRet::Unknown
                    }
                }
                BinOp::Sub | BinOp::Mul | BinOp::Div | BinOp::Rem => InferredHelperRet::Int,
                _ => InferredHelperRet::Unknown,
            }
        }
        ExprKind::If { then, else_chain, els, .. } => {
            let t = infer_helper_expr_kind(then);
            if t != InferredHelperRet::Unknown {
                t
            } else if let Some(found) = else_chain
                .iter()
                .map(|(_, v)| infer_helper_expr_kind(v))
                .find(|k| *k != InferredHelperRet::Unknown)
            {
                found
            } else {
                els.as_deref()
                    .map(infer_helper_expr_kind)
                    .unwrap_or(InferredHelperRet::Unknown)
            }
        }
        _ => InferredHelperRet::Unknown,
    }
}

fn infer_helper_return_type(stmts: &[ComponentStmt], span: Span) -> TypeAnn {
    fn walk(stmts: &[ComponentStmt]) -> InferredHelperRet {
        for st in stmts {
            match st {
                ComponentStmt::Return { value: Some(v), .. } => {
                    let k = infer_helper_expr_kind(v);
                    if k != InferredHelperRet::Unknown {
                        return k;
                    }
                }
                ComponentStmt::If { then, els, .. } => {
                    let k = walk(then);
                    if k != InferredHelperRet::Unknown {
                        return k;
                    }
                    if let Some(e) = els {
                        let k = walk(e);
                        if k != InferredHelperRet::Unknown {
                            return k;
                        }
                    }
                }
                ComponentStmt::While { body, .. } | ComponentStmt::For { body, .. } => {
                    let k = walk(body);
                    if k != InferredHelperRet::Unknown {
                        return k;
                    }
                }
                ComponentStmt::Try { body, catch, .. } => {
                    let k = walk(body);
                    if k != InferredHelperRet::Unknown {
                        return k;
                    }
                    let k = walk(catch);
                    if k != InferredHelperRet::Unknown {
                        return k;
                    }
                }
                _ => {}
            }
        }
        InferredHelperRet::Unknown
    }
    let kind = match walk(stmts) {
        InferredHelperRet::Str => TypeRef::Builtin(crate::source::ast::TypeWord::StrOwned),
        InferredHelperRet::Bool => TypeRef::Builtin(crate::source::ast::TypeWord::Bool),
        InferredHelperRet::Int => TypeRef::Builtin(crate::source::ast::TypeWord::I32),
        InferredHelperRet::Unknown => TypeRef::Generic {
            name: Ident {
                name: crate::source::sched_desugar::ACTOR_PAYLOAD_TYPE.to_string(),
                span,
            },
            args: Vec::new(),
        },
    };
    TypeAnn { kind, span }
}

fn rewrite_helper_calls_expr(
    e: &mut Expr,
    helpers: &[(String, String, String)],
    self_store: Option<&str>,
) {
    match &mut e.kind {
        ExprKind::Method { recv, name, args, .. }
        | ExprKind::MethodCall { recv, name, args, .. } => {
            for a in args.iter_mut() {
                match a {
                    crate::source::ast::Arg::Pos(x)
                    | crate::source::ast::Arg::MovePos(x)
                    | crate::source::ast::Arg::Named { value: x, .. } => {
                        rewrite_helper_calls_expr(x, helpers, self_store);
                    }
                }
            }
            let matched = match &recv.kind {
                ExprKind::Var(v) if v.name == "self" => self_store.and_then(|s| {
                    helpers
                        .iter()
                        .find(|(st, msg, _)| st == s && msg == &name.name)
                        .map(|(_, _, fn_name)| fn_name.clone())
                }),
                ExprKind::Var(v) if v.name == "store" => helpers
                    .iter()
                    .find(|(_, msg, _)| msg == &name.name)
                    .map(|(_, _, fn_name)| fn_name.clone()),
                ExprKind::Var(v) => helpers
                    .iter()
                    .find(|(st, msg, _)| st == &v.name && msg == &name.name)
                    .map(|(_, _, fn_name)| fn_name.clone()),
                ExprKind::Field { base, name: field_name }
                    if field_name.name == "store"
                        && matches!(&base.kind, ExprKind::Var(v) if v.name == "self") =>
                {
                    helpers
                        .iter()
                        .find(|(_, msg, _)| msg == &name.name)
                        .map(|(_, _, fn_name)| fn_name.clone())
                }
                _ => {
                    rewrite_helper_calls_expr(recv, helpers, self_store);
                    None
                }
            };
            if let Some(fn_name) = matched {
                let taken_args = std::mem::take(args);
                let span = e.span;
                e.kind = ExprKind::Call {
                    callee: Ident { name: fn_name, span },
                    args: taken_args,
                };
            }
        }
        ExprKind::Field { base, .. } => rewrite_helper_calls_expr(base, helpers, self_store),
        ExprKind::Call { callee, args } => {
            for a in args {
                match a {
                    crate::source::ast::Arg::Pos(x)
                    | crate::source::ast::Arg::MovePos(x)
                    | crate::source::ast::Arg::Named { value: x, .. } => {
                        rewrite_helper_calls_expr(x, helpers, self_store);
                    }
                }
            }
            if let Some(s) = self_store {
                if let Some((_, _, fn_name)) = helpers
                    .iter()
                    .find(|(st, msg, _)| st == s && msg == &callee.name)
                {
                    callee.name = fn_name.clone();
                }
            }
        }
        ExprKind::ConstCall { args, .. } => {
            for a in args {
                match a {
                    crate::source::ast::Arg::Pos(x)
                    | crate::source::ast::Arg::MovePos(x)
                    | crate::source::ast::Arg::Named { value: x, .. } => {
                        rewrite_helper_calls_expr(x, helpers, self_store);
                    }
                }
            }
        }
        ExprKind::CallValue { callee, args } => {
            rewrite_helper_calls_expr(callee, helpers, self_store);
            for a in args {
                match a {
                    crate::source::ast::Arg::Pos(x)
                    | crate::source::ast::Arg::MovePos(x)
                    | crate::source::ast::Arg::Named { value: x, .. } => {
                        rewrite_helper_calls_expr(x, helpers, self_store);
                    }
                }
            }
        }
        ExprKind::TextDisplay(inner) | ExprKind::Await(inner) | ExprKind::Go(inner) => {
            rewrite_helper_calls_expr(inner, helpers, self_store)
        }
        ExprKind::Unary { operand, .. } => rewrite_helper_calls_expr(operand, helpers, self_store),
        ExprKind::Binary { lhs, rhs, .. } => {
            rewrite_helper_calls_expr(lhs, helpers, self_store);
            rewrite_helper_calls_expr(rhs, helpers, self_store);
        }
        ExprKind::Index { base, index } => {
            rewrite_helper_calls_expr(base, helpers, self_store);
            rewrite_helper_calls_expr(index, helpers, self_store);
        }
        ExprKind::If {
            cond,
            then,
            else_chain,
            els,
            ..
        } => {
            rewrite_helper_calls_expr(cond, helpers, self_store);
            rewrite_helper_calls_expr(then, helpers, self_store);
            for (c, v) in else_chain {
                rewrite_helper_calls_expr(c, helpers, self_store);
                rewrite_helper_calls_expr(v, helpers, self_store);
            }
            if let Some(els_expr) = els.as_deref_mut() {
                rewrite_helper_calls_expr(els_expr, helpers, self_store);
            }
        }
        ExprKind::ArrayLit(items) | ExprKind::TupleLit(items) => {
            for item in items {
                rewrite_helper_calls_expr(item, helpers, self_store);
            }
        }
        ExprKind::ArrayConditionalElem { cond, value } => {
            rewrite_helper_calls_expr(cond, helpers, self_store);
            rewrite_helper_calls_expr(value, helpers, self_store);
        }
        ExprKind::ObjectLit { fields, .. } => {
            for f in fields {
                rewrite_helper_calls_expr(&mut f.value, helpers, self_store);
            }
        }
        ExprKind::CtorNamed { fields, .. } => {
            for f in fields {
                rewrite_helper_calls_expr(&mut f.value, helpers, self_store);
            }
        }
        _ => {}
    }
}

fn rewrite_helper_calls_stmts(
    stmts: &mut [ComponentStmt],
    helpers: &[(String, String, String)],
    self_store: Option<&str>,
) {
    for st in stmts {
        match st {
            ComponentStmt::Assign(a) => rewrite_helper_calls_expr(&mut a.rhs, helpers, self_store),
            ComponentStmt::Let { value, .. }
            | ComponentStmt::AssignLocal { value, .. }
            | ComponentStmt::Effect { value, .. }
            | ComponentStmt::Call { call: value, .. }
            | ComponentStmt::Focus { target: value, .. } => {
                rewrite_helper_calls_expr(value, helpers, self_store);
            }
            ComponentStmt::Return { value: Some(v), .. }
            | ComponentStmt::Navigate {
                destination: Some(v), ..
            } => rewrite_helper_calls_expr(v, helpers, self_store),
            ComponentStmt::Send { args, .. } => {
                for a in args {
                    rewrite_helper_calls_expr(a, helpers, self_store);
                }
            }
            ComponentStmt::If { cond, then, els, .. } => {
                rewrite_helper_calls_expr(cond, helpers, self_store);
                rewrite_helper_calls_stmts(then, helpers, self_store);
                if let Some(e) = els {
                    rewrite_helper_calls_stmts(e, helpers, self_store);
                }
            }
            ComponentStmt::While { cond, body, .. } => {
                rewrite_helper_calls_expr(cond, helpers, self_store);
                rewrite_helper_calls_stmts(body, helpers, self_store);
            }
            ComponentStmt::For { iter, body, .. } => {
                rewrite_helper_calls_expr(iter, helpers, self_store);
                rewrite_helper_calls_stmts(body, helpers, self_store);
            }
            ComponentStmt::Try { body, catch, .. } => {
                rewrite_helper_calls_stmts(body, helpers, self_store);
                rewrite_helper_calls_stmts(catch, helpers, self_store);
            }
            ComponentStmt::Return { value: None, .. }
            | ComponentStmt::Navigate {
                destination: None, ..
            }
            | ComponentStmt::Break { .. }
            | ComponentStmt::Continue { .. } => {}
        }
    }
}

fn lower_store_helper_stmts(
    stmts: Vec<ComponentStmt>,
    out: &mut Vec<Stmt>,
) -> Result<(), Vec<Diagnostic>> {
    for st in stmts {
        match st {
            ComponentStmt::Let {
                name,
                ann,
                mutable,
                value,
                span,
            } => {
                out.push(Stmt::Let {
                    kw: span,
                    name,
                    ann,
                    mutable,
                    value,
                    span,
                });
            }
            ComponentStmt::AssignLocal { name, value, span } => {
                out.push(Stmt::Assign {
                    target: crate::source::ast::AssignTarget {
                        base: name,
                        path: Vec::new(),
                    },
                    value,
                    span,
                });
            }
            ComponentStmt::If {
                cond,
                then,
                els,
                span,
            } => {
                let mut then_stmts = Vec::new();
                lower_store_helper_stmts(then, &mut then_stmts)?;
                let els_block = match els {
                    Some(e) => {
                        let mut els_stmts = Vec::new();
                        lower_store_helper_stmts(e, &mut els_stmts)?;
                        Some(Block {
                            stmts: els_stmts,
                            span,
                        })
                    }
                    None => None,
                };
                out.push(Stmt::If {
                    cond,
                    then: Block {
                        stmts: then_stmts,
                        span,
                    },
                    els: els_block,
                    span,
                });
            }
            ComponentStmt::While { cond, body, span } => {
                let mut body_stmts = Vec::new();
                lower_store_helper_stmts(body, &mut body_stmts)?;
                out.push(Stmt::While {
                    cond,
                    body: Block {
                        stmts: body_stmts,
                        span,
                    },
                    span,
                });
            }
            ComponentStmt::For {
                name,
                iter,
                body,
                span,
            } => {
                let mut body_stmts = Vec::new();
                lower_store_helper_stmts(body, &mut body_stmts)?;
                out.push(Stmt::ForIn {
                    var: name,
                    value: None,
                    iter,
                    body: Block {
                        stmts: body_stmts,
                        span,
                    },
                    span,
                });
            }
            ComponentStmt::Return {
                value: Some(value),
                span,
            } => {
                out.push(Stmt::Return { value, span });
            }
            ComponentStmt::Break { span } => out.push(Stmt::Break { span }),
            ComponentStmt::Continue { span } => out.push(Stmt::Continue { span }),
            ComponentStmt::Effect { value, span }
            | ComponentStmt::Call { call: value, span } => {
                out.push(Stmt::ExprStmt { value, span });
            }
            other => {
                let sp = match &other {
                    ComponentStmt::Assign(a) => a.span,
                    ComponentStmt::Let { span, .. }
                    | ComponentStmt::If { span, .. }
                    | ComponentStmt::While { span, .. }
                    | ComponentStmt::Send { span, .. }
                    | ComponentStmt::Focus { span, .. }
                    | ComponentStmt::Navigate { span, .. }
                    | ComponentStmt::For { span, .. }
                    | ComponentStmt::AssignLocal { span, .. }
                    | ComponentStmt::Effect { span, .. }
                    | ComponentStmt::Call { span, .. }
                    | ComponentStmt::Try { span, .. }
                    | ComponentStmt::Return { span, .. }
                    | ComponentStmt::Break { span }
                    | ComponentStmt::Continue { span } => *span,
                };
                return Err(vec![text_diag(
                    "source.age.handler-return-value",
                    "store helper contains unsupported statement for pure value-returning function"
                        .to_string(),
                    sp,
                )]);
            }
        }
    }
    Ok(())
}

fn collect_store_param_field_types(
    stmts: &[ComponentStmt],
    param: &str,
    fields: &[ComponentField],
    out: &mut Vec<String>,
) {
    for stmt in stmts {
        match stmt {
            ComponentStmt::Assign(a) if a.path.is_empty() && !a.bare => {
                if matches!(&a.rhs.kind, ExprKind::Var(id) if id.name == param) {
                    if let Some(f) = fields.iter().find(|f| f.name == a.field && !f.ty.is_empty()) {
                        out.push(f.ty.clone());
                    }
                }
            }
            ComponentStmt::If { then, els, .. } => {
                collect_store_param_field_types(then, param, fields, out);
                if let Some(e) = els {
                    collect_store_param_field_types(e, param, fields, out);
                }
            }
            ComponentStmt::While { body, .. } | ComponentStmt::For { body, .. } => {
                collect_store_param_field_types(body, param, fields, out);
            }
            ComponentStmt::Try { body, catch, .. } => {
                collect_store_param_field_types(body, param, fields, out);
                collect_store_param_field_types(catch, param, fields, out);
            }
            _ => {}
        }
    }
}

fn infer_store_handler_param_type(
    stmts: &[ComponentStmt],
    param: &str,
    fields: &[ComponentField],
) -> Option<String> {
    let mut found = Vec::new();
    collect_store_param_field_types(stmts, param, fields, &mut found);
    let first = found.first()?.clone();
    if found.iter().all(|ty| *ty == first) {
        Some(first)
    } else {
        None
    }
}

/// 把 node 内 `store` 声明内联成前缀字段/消息/处理器，并重写组件侧
/// `.store.field` 引用。返回具名诊断（未知字段 / store 方法 / 多 store）。
pub(crate) fn inline_store_decl(node: &mut ComponentNode) -> Result<(), Vec<Diagnostic>> {
    inline_store_decl_with_helpers(node, &mut Vec::new())
}

pub(crate) fn inline_store_decl_with_helpers(
    node: &mut ComponentNode,
    extra_items: &mut Vec<Item>,
) -> Result<(), Vec<Diagnostic>> {
    if node.stores.is_empty() {
        return Ok(());
    }
    let mut helper_fns: Vec<(String, String, String)> = Vec::new();
    let mut helper_names_by_store: Vec<(String, std::collections::BTreeSet<String>)> = Vec::new();
    for store in &node.stores {
        let mut names = std::collections::BTreeSet::new();
        for h in &store.handlers {
            if stmts_have_return_value(&h.stmts) {
                if stmts_touch_store_state(&h.stmts, &store.name.name) {
                    return Err(vec![text_diag(
                        "source.age.handler-return-value",
                        format!(
                            "store helper `{}.{}` accesses store state and cannot return a value",
                            store.name.name, h.msg
                        ),
                        h.span,
                    )]);
                }
                let fn_name = format!("__age_store_helper_{}_{}", store.name.name, h.msg);
                helper_fns.push((store.name.name.clone(), h.msg.clone(), fn_name));
                names.insert(h.msg.clone());
            }
        }
        helper_names_by_store.push((store.name.name.clone(), names));
    }
    if !helper_fns.is_empty() {
        for store in &node.stores {
            let store_name = &store.name.name;
            for h in &store.handlers {
                if !stmts_have_return_value(&h.stmts) {
                    continue;
                }
                let fn_name = format!("__age_store_helper_{}_{}", store_name, h.msg);
                if extra_items
                    .iter()
                    .any(|it| matches!(it, Item::Fn(f) if f.name.name == fn_name))
                {
                    continue;
                }
                let msg_payload = store
                    .messages
                    .iter()
                    .find(|m| m.name == h.msg)
                    .map(|m| &m.payload);
                let mut params = Vec::with_capacity(h.params.len());
                for (idx, (param_name, pspan)) in h.params.iter().enumerate() {
                    let ty_str = if let Some(payload) = msg_payload {
                        if payload.len() != h.params.len() {
                            return Err(vec![text_diag(
                                "source.age.component-unsupported",
                                format!(
                                    "store helper `{}.{}` parameter count does not match `msg` payload",
                                    store_name, h.msg
                                ),
                                *pspan,
                            )]);
                        }
                        payload[idx].as_str()
                    } else if let Some((ty, _)) = h
                        .param_annotations
                        .get(idx)
                        .and_then(|annotation| annotation.as_ref())
                    {
                        ty.as_str()
                    } else {
                        return Err(vec![text_diag(
                            "source.age.component-unsupported",
                            format!(
                                "store helper `{}.{}` parameter `{param_name}` has no type annotation",
                                store_name, h.msg
                            ),
                            *pspan,
                        )]);
                    };
                    let ty = handler_payload(node, ty_str, *pspan).unwrap_or_else(|| TypeAnn {
                        kind: TypeRef::Generic {
                            name: Ident {
                                name: crate::source::sched_desugar::ACTOR_PAYLOAD_TYPE.to_string(),
                                span: *pspan,
                            },
                            args: Vec::new(),
                        },
                        span: *pspan,
                    });
                    params.push(crate::source::ast::Param {
                        name: Ident {
                            name: param_name.clone(),
                            span: *pspan,
                        },
                        ty,
                        mode: crate::source::ast::ParamMode::Default,
                        default: None,
                        span: *pspan,
                    });
                }
                let ret = infer_helper_return_type(&h.stmts, h.span);
                let mut helper_stmts = h.stmts.clone();
                rewrite_helper_calls_stmts(&mut helper_stmts, &helper_fns, Some(store_name));
                let mut ast_stmts = Vec::new();
                lower_store_helper_stmts(helper_stmts, &mut ast_stmts)?;
                extra_items.push(Item::Fn(crate::source::ast::FnItem {
                    name: Ident {
                        name: fn_name,
                        span: h.span,
                    },
                    type_params: Vec::new(),
                    params,
                    ret,
                    body: Block {
                        stmts: ast_stmts,
                        span: h.span,
                    },
                    span: h.span,
                    receiver: crate::source::ast::Receiver::Free,
                    owner: None,
                    script: false,
                    proto: false,
                    test_attribute: None,
                }));
            }
        }
        for h in &mut node.handlers {
            rewrite_helper_calls_stmts(&mut h.stmts, &helper_fns, None);
            for a in &mut h.assigns {
                rewrite_helper_calls_expr(&mut a.rhs, &helper_fns, None);
            }
        }
        for body in node.members.iter_mut().filter_map(|m| m.watch_body.as_mut()) {
            rewrite_helper_calls_stmts(body, &helper_fns, None);
        }
        for store in &mut node.stores {
            let sname = store.name.name.clone();
            for h in &mut store.handlers {
                rewrite_helper_calls_stmts(&mut h.stmts, &helper_fns, Some(&sname));
                for a in &mut h.assigns {
                    rewrite_helper_calls_expr(&mut a.rhs, &helper_fns, Some(&sname));
                }
            }
        }
    }
    let imported = !node.imported_stores.is_empty();
    // With several Stores in one unit a message name alone does not identify
    // its Store (023: both Stores declare `Init`), so every Store message
    // carries its Store name. A single Store keeps the bare `St_<Msg>` name.
    let multi = node.stores.len() > 1;
    let key_of = |store: &str, msg: &str| -> String {
        if multi {
            format!("{store}_{msg}")
        } else {
            msg.to_string()
        }
    };
    let store_names: Vec<String> = node
        .stores
        .iter()
        .map(|store| store.name.name.clone())
        .collect();
    if std::collections::BTreeSet::from_iter(store_names.iter().cloned()).len() != store_names.len()
    {
        return Err(vec![text_diag(
            "source.age.component-unsupported",
            "a unit may bind each Store at most once (S1)".to_string(),
            node.stores[node.stores.len() - 1].span,
        )]);
    }
    // 字段映射：组件已有**同名字段** = 作者刻意镜像（016 App 的 dark_mode 镜像
    // store 同名状态）——直接复用该字段；否则加 `st_` 前缀新字段。前缀名相撞
    // 重名时按声明类型隔离，长度前缀消除 Store 名和字段名中下划线的歧义。
    // 无歧义字段保留旧 ABI，组件自身同名镜像只在唯一归属时复用。
    let mut owners = std::collections::BTreeMap::new();
    for store in &node.stores {
        for field in &store.fields {
            *owners.entry(field.name.as_str()).or_insert(0usize) += 1;
        }
    }
    let local_names: Vec<String> = if imported {
        node.fields.iter().map(|field| field.name.clone()).collect()
    } else {
        Vec::new()
    };
    let mut all: Vec<(String, String)> = Vec::new();
    let mut maps: Vec<Vec<(String, String)>> = Vec::new();
    for store in &node.stores {
        let mut map = Vec::new();
        for f in &store.fields {
            let shared = owners[f.name.as_str()] > 1;
            if !shared && !imported && node.fields.iter().any(|cf| cf.name == f.name) {
                map.push((f.name.clone(), f.name.clone()));
                all.push((f.name.clone(), f.name.clone()));
                continue;
            }
            let prefixed = if shared {
                let owner = &store.name.name;
                format!("st_{}_{owner}_{}", owner.len(), f.name)
            } else {
                store_field_prefixed(&f.name)
            };
            if node.fields.iter().any(|cf| cf.name == prefixed) {
                return Err(vec![text_diag(
                    "source.age.component-unsupported",
                    format!(
                        "store field `{}` collides with an existing component field `{prefixed}` (S1)",
                        f.name
                    ),
                    f.span,
                )]);
            }
            let mut nf = f.clone();
            nf.name = prefixed.clone();
            node.fields.push(nf);
            map.push((f.name.clone(), prefixed.clone()));
            if !shared {
                all.push((f.name.clone(), prefixed));
            }
        }
        if let Some(binding) = node
            .imported_stores
            .iter_mut()
            .find(|binding| binding.name == store.name.name)
        {
            binding.fields = map.iter().map(|(_, field)| field.clone()).collect();
        }
        maps.push(map);
    }
    drop(owners);
    let widget_own_msgs: Vec<String> = node.messages.iter().map(|m| m.name.clone()).collect();
    let mut store_msgs: Vec<(String, String)> = Vec::new();
    let mut store_bodies: Vec<(String, Vec<ComponentStmt>, Vec<(String, Span)>)> = Vec::new();
    let mut owners: Vec<(String, String)> = Vec::new();
    for (index, store) in node.stores.iter().enumerate() {
        // PLAN-116（U05 020/030 真语料）：store 单元内的**限定自调用**
        // `PlayerStore.SelectIndex(0)`（以及消费方直接写 store 名的 `AuthStore.Init()`）
        // 与 `store.<Msg>(…)` 是同一件事——先把接收者归一成 `store`，让下方的调用展开
        // 与 `body_foreign` 复位对两种拼写一致。多 Store 时方法名一并换成带 Store 名的键。
        let store_name = store.name.name.clone();
        for h in node.handlers.iter_mut() {
            tag_qualified_store_calls(&mut h.stmts, &store_name, multi.then_some(&store_name));
        }
        for body in node.members.iter_mut().filter_map(|m| m.watch_body.as_mut()) {
            tag_qualified_store_calls(body, &store_name, multi.then_some(&store_name));
        }
        let helper_names = &helper_names_by_store[index].1;
        let mut messages = store.messages.clone();
        // PLAN-116（U05 020 真语料）：store 可以**只写 `on` 而不写 `msg` 块**
        // （020 `PlayerStore` 的形态；030 有 `msg`）——`on` 处理器即该 store 的
        // API。缺的消息声明按 handler 的**参数注解**补出；参数无注解时不猜类型，
        // 具名拒（fail-closed）。
        if !store.handlers.is_empty() {
            let mut derived = Vec::new();
            for h in &store.handlers {
                if helper_names.contains(&h.msg) || messages.iter().any(|m| m.name == h.msg) {
                    continue;
                }
                let mut payload = Vec::with_capacity(h.params.len());
                for (idx, (param, span)) in h.params.iter().enumerate() {
                    let resolved_ty = h
                        .param_annotations
                        .get(idx)
                        .and_then(|annotation| annotation.as_ref())
                        .map(|(ty, _)| ty.clone())
                        .or_else(|| infer_store_handler_param_type(&h.stmts, param, &store.fields));
                    let Some(ty) = resolved_ty else {
                        return Err(vec![text_diag(
                            "source.age.component-unsupported",
                            format!(
                                "store `{}` handler `{}` parameter `{param}` has no type annotation \
                                 and the store declares no `msg` block to take the payload from",
                                store.name.name, h.msg
                            ),
                            *span,
                        )]);
                    };
                    payload.push(ty);
                }
                derived.push(ComponentMsgVariant {
                    name: h.msg.clone(),
                    outbound: false,
                    payload,
                    span: h.span,
                });
            }
            messages.extend(derived);
        }
        // 消息并入。
        for m in &messages {
            if helper_names.contains(&m.name) {
                continue;
            }
            let mut nm = m.clone();
            nm.name = store_msg_prefixed(&key_of(&store_name, &m.name));
            store_msgs.push((m.name.clone(), nm.name.clone()));
            node.messages.push(nm);
        }
        // store handler：改名 + 重写体内引用；同时保留一份**原始消息名**的体，
        // 供 `store.<Msg>()` 调用展开。
        let store_fields = StoreFieldMap {
            names: &maps[index],
            local_names: &[],
            maps: &maps,
            store_names: &store_names,
        };
        for h in &store.handlers {
            if helper_names.contains(&h.msg) {
                continue;
            }
            let mut nh = h.clone();
            // PLAN-1254（墙③）：先归一不带限定的自调用 `.Msg(…)`，再与限定拼写
            // 同走 PLAN-116 的接收者归一（多 Store 时方法名同样带上 Store 名）。
            let self_msgs: std::collections::BTreeSet<String> = store
                .handlers
                .iter()
                .filter(|sh| !helper_names.contains(&sh.msg))
                .map(|sh| sh.msg.clone())
                .collect();
            let bound: Vec<String> = h.params.iter().map(|(p, _)| p.clone()).collect();
            normalize_store_self_calls(&mut nh.stmts, &store_name, &self_msgs, &bound);
            // The Store's own qualified self-calls (`PlayerStore.SelectIndex(…)`).
            tag_qualified_store_calls(&mut nh.stmts, &store_name, multi.then_some(&store_name));
            let key = key_of(&store_name, &h.msg);
            nh.msg = store_msg_prefixed(&key);
            rewrite_store_stmts(&mut nh.stmts, &store_fields)?;
            qualify_store_messages_with(&mut nh.stmts, &key_of, &store_name);
            store_bodies.push((key.clone(), nh.stmts.clone(), h.params.clone()));
            owners.push((h.msg.clone(), key));
            for a in &mut nh.assigns {
                if let Some(prefixed) = store_fields.qualified(&a.field) {
                    a.field = prefixed.to_owned();
                }
                rewrite_store_expr(&mut a.rhs, &store_fields)?;
            }
            node.handlers.push(nh);
        }
    }
    // store 方法调用展开：`store.M(args)` → store handler `M` 的语句（形参替换
    // 实参），期间保持具名边界（未知方法/递归深度超限都拒）。

    /// `store.<Msg>(…)` 的目标：直接命中带键的体，否则按**唯一**声明该消息的
    /// Store 路由；没有 Store 声明它，或几个 Store 都声明它（调用方没写 Store 名），
    /// 具名拒。
    fn find_store_body<'b>(
        bodies: &'b [(String, Vec<ComponentStmt>, Vec<(String, Span)>)],
        owners: &[(String, String)],
        msg: &str,
    ) -> Option<(&'b str, &'b Vec<ComponentStmt>, &'b Vec<(String, Span)>)> {
        let at = match bodies.iter().position(|(m, _, _)| m == msg) {
            Some(at) => at,
            None => {
                let mut declared = owners.iter().filter(|(name, _)| name == msg);
                let (_, key) = declared.next()?;
                if declared.next().is_some() {
                    return None;
                }
                bodies.iter().position(|(m, _, _)| m == key)?
            }
        };
        let (m, body, params) = &bodies[at];
        Some((m.as_str(), body, params))
    }

    fn expand_store_calls(
        stmts: Vec<ComponentStmt>,
        bodies: &[(String, Vec<ComponentStmt>, Vec<(String, Span)>)],
        owners: &[(String, String)],
        depth: usize,
        as_call: bool,
    ) -> Result<Vec<ComponentStmt>, Vec<Diagnostic>> {
        if depth > 8 {
            return Err(vec![text_diag(
                "source.age.component-unsupported",
                "store method expansion exceeded the depth limit (recursive store calls)"
                    .to_string(),
                Span { start: 0, end: 0 },
            )]);
        }
        let mut out = Vec::new();
        for st in stmts {
            match st {
                ComponentStmt::Call { call, span } => {
                    if let Some((msg, args)) = store_call_parts(&call) {
                        let Some((resolved_key, body, params)) = find_store_body(bodies, owners, &msg) else {
                            return Err(vec![text_diag(
                                "source.age.component-unsupported",
                                format!("`store.{msg}(…)` has no store handler `{msg}` (S1)"),
                                span,
                            )]);
                        };
                        if params.len() != args.len() {
                            return Err(vec![text_diag(
                                "source.age.component-unsupported",
                                format!(
                                    "`store.{msg}(…)` passes {} arg(s) but the store handler takes {}",
                                    args.len(),
                                    params.len()
                                ),
                                span,
                            )]);
                        }
                        if as_call {
                            out.push(ComponentStmt::Effect {
                                value: Expr {
                                    span,
                                    kind: ExprKind::Call {
                                        callee: Ident {
                                            name: format!("{STORE_CALL_MARKER}{}", store_msg_prefixed(resolved_key)),
                                            span,
                                        },
                                        args: args.into_iter().map(crate::source::ast::Arg::Pos).collect(),
                                    },
                                },
                                span,
                            });
                            continue;
                        }
                        let subs: Vec<(String, Expr)> = params
                            .iter()
                            .zip(args.into_iter())
                            .map(|((p, _), a)| (p.clone(), a))
                            .collect();
                        let mut expanded = body.clone();
                        subst_params_stmts(&mut expanded, &subs);
                        let expanded = expand_store_calls(expanded, bodies, owners, depth + 1, as_call)?;
                        out.extend(expanded);
                    } else {
                        out.push(ComponentStmt::Call { call, span });
                    }
                }
                ComponentStmt::If {
                    cond,
                    then,
                    els,
                    span,
                } => {
                    out.push(ComponentStmt::If {
                        cond,
                        then: expand_store_calls(then, bodies, owners, depth, as_call)?,
                        els: match els {
                            Some(e) => Some(expand_store_calls(e, bodies, owners, depth, as_call)?),
                            None => None,
                        },
                        span,
                    });
                }
                ComponentStmt::For {
                    name,
                    iter,
                    body,
                    span,
                } => {
                    out.push(ComponentStmt::For {
                        name,
                        iter,
                        body: expand_store_calls(body, bodies, owners, depth, as_call)?,
                        span,
                    });
                }
                ComponentStmt::While { cond, body, span } => {
                    out.push(ComponentStmt::While {
                        cond,
                        body: expand_store_calls(body, bodies, owners, depth, as_call)?,
                        span,
                    });
                }
                ComponentStmt::Try { body, catch, span } => {
                    // Calls inside `try` carry an unwind edge to `catch` in MIR;
                    // moving non-Copy model fields into a call argument would
                    // leave them uninitialized along the unwind path, so inline
                    // store calls inside `try` bodies directly.
                    out.push(ComponentStmt::Try {
                        body: expand_store_calls(body, bodies, owners, depth, false)?,
                        catch: expand_store_calls(catch, bodies, owners, depth, as_call)?,
                        span,
                    });
                }
                // PLAN-119（用户 A 裁定）：带实参的 `store.X(args)` 独立语句在包面
                // 投影成 `Effect { value: MethodCall }`，此前只有 `Call` 参与展开，
                // 于是调用留在体里被记为域外（`body_foreign`）→ 无 transition。
                // 这里与 `Call` 走同一展开逻辑。
                ComponentStmt::Effect { value, span } => {
                    if let Some((msg, args)) = store_call_parts(&value) {
                        let Some((resolved_key, body, params)) = find_store_body(bodies, owners, &msg) else {
                            return Err(vec![text_diag(
                                "source.age.component-unsupported",
                                format!("`store.{msg}(…)` has no store handler `{msg}` (S1)"),
                                span,
                            )]);
                        };
                        if params.len() != args.len() {
                            return Err(vec![text_diag(
                                "source.age.component-unsupported",
                                format!(
                                    "`store.{msg}(…)` passes {} arg(s) but the store handler takes {}",
                                    args.len(),
                                    params.len()
                                ),
                                span,
                            )]);
                        }
                        if as_call {
                            out.push(ComponentStmt::Effect {
                                value: Expr {
                                    span,
                                    kind: ExprKind::Call {
                                        callee: Ident {
                                            name: format!("{STORE_CALL_MARKER}{}", store_msg_prefixed(resolved_key)),
                                            span,
                                        },
                                        args: args.into_iter().map(crate::source::ast::Arg::Pos).collect(),
                                    },
                                },
                                span,
                            });
                            continue;
                        }
                        let subs: Vec<(String, Expr)> = params
                            .iter()
                            .zip(args.into_iter())
                            .map(|((p, _), a)| (p.clone(), a))
                            .collect();
                        let mut expanded = body.clone();
                        subst_params_stmts(&mut expanded, &subs);
                        let expanded = expand_store_calls(expanded, bodies, owners, depth + 1, as_call)?;
                        out.extend(expanded);
                    } else {
                        out.push(ComponentStmt::Effect { value, span });
                    }
                }
                ComponentStmt::Send {
                    message,
                    args,
                    span,
                } => {
                    if as_call {
                        if let Some(key) = message.strip_prefix("St_") {
                            if let Some((resolved_key, _, params)) =
                                bodies.iter().find(|(m, _, _)| m == key)
                            {
                                if params.len() == args.len() {
                                    out.push(ComponentStmt::Effect {
                                        value: Expr {
                                            span,
                                            kind: ExprKind::Call {
                                                callee: Ident {
                                                    name: format!(
                                                        "{STORE_CALL_MARKER}{}",
                                                        store_msg_prefixed(resolved_key)
                                                    ),
                                                    span,
                                                },
                                                args: args
                                                    .into_iter()
                                                    .map(crate::source::ast::Arg::Pos)
                                                    .collect(),
                                            },
                                        },
                                        span,
                                    });
                                    continue;
                                }
                            }
                        }
                    }
                    out.push(ComponentStmt::Send {
                        message,
                        args,
                        span,
                    });
                }
                other => out.push(other),
            }
        }
        Ok(out)
    }

    fn contains_call(stmts: &[ComponentStmt]) -> bool {
        stmts.iter().any(|stmt| match stmt {
            // PLAN-119：只有**域外**调用才算「体不可执行」。列表方法与纯转换
            // （`push/get/len/pop/clear/set/to/to_string/to_str`）与
            // `stmts_have_foreign_call` 同一白名单——否则 store 展开后的体
            // 永远残留 Call，`body_foreign` 不被清除、transition 发不出来。
            ComponentStmt::Call { call, .. } => !is_emittable_call(call),
            ComponentStmt::If { then, els, .. } => {
                contains_call(then) || els.as_deref().is_some_and(contains_call)
            }
            ComponentStmt::For { body, .. } | ComponentStmt::While { body, .. } => {
                contains_call(body)
            }
            ComponentStmt::Try { body, catch, .. } => contains_call(body) || contains_call(catch),
            _ => false,
        })
    }

    /// 与投影器 `stmts_have_foreign_call` 同集合的可发射方法调用。
    fn is_emittable_call(call: &Expr) -> bool {
        if is_http_host_call(call) {
            return true;
        }
        match &call.kind {
            ExprKind::Call { callee, .. } if callee.name.starts_with(STORE_CALL_MARKER) => true,
            ExprKind::MethodCall { name, .. } => matches!(
                name.name.as_str(),
                "push" | "get" | "len" | "pop" | "clear" | "set" | "to" | "to_string" | "to_str"
            ),
            _ => false,
        }
    }

    // PLAN-984 B-EDIT: for large imported Stores (>24 handlers, e.g. standalone
    // auto-edit's 113-handler EditorStore) on the package `widget_runtime` lane
    // (`!node.imported_stores.is_empty()`), preserve `store.<Msg>(args)` as real
    // function-call markers lowered in `widget_runtime` instead of copy-pasting
    // bodies into every caller (avoids 470x MIR explosion). Single-component
    // event-lane widgets (empty `imported_stores`) and small stores keep the
    // exact prior inline path.
    let use_store_calls = !node.imported_stores.is_empty() && store_bodies.len() > 12;
    for h in &mut node.handlers {
        let stmts = std::mem::take(&mut h.stmts);
        h.stmts = expand_store_calls(stmts, &store_bodies, &owners, 0, use_store_calls)?;
        // 展开后若不再有调用语句，恢复可执行面（body_foreign 由投影器按调用判定）。
        if !contains_call(&h.stmts) {
            h.body_foreign = false;
        }
        let mut assigns = Vec::new();
        fn flat(stmts: &[ComponentStmt], out: &mut Vec<ComponentAssign>) {
            for s in stmts {
                match s {
                    ComponentStmt::Assign(a) if a.path.is_empty() => out.push(a.clone()),
                    ComponentStmt::If { then, els, .. } => {
                        flat(then, out);
                        if let Some(e) = els {
                            flat(e, out);
                        }
                    }
                    ComponentStmt::For { body, .. } | ComponentStmt::While { body, .. } => {
                        flat(body, out)
                    }
                    _ => {}
                }
            }
        }
        flat(&h.stmts, &mut assigns);
        h.assigns = assigns;
    }
    // 组件侧 handler 与文本叶。
    let widget_fields = StoreFieldMap {
        names: &all,
        local_names: &local_names,
        maps: &maps,
        store_names: &store_names,
    };
    for h in &mut node.handlers {
        rewrite_store_stmts(&mut h.stmts, &widget_fields)?;
        for a in &mut h.assigns {
            rewrite_store_expr(&mut a.rhs, &widget_fields)?;
        }
    }
    for t in &mut node.view.texts {
        rewrite_store_expr(&mut t.expr, &widget_fields)?;
    }
    rewrite_store_view_items(&mut node.view.tree, &widget_fields, &widget_own_msgs, &store_msgs)?;
    for (_, items) in &mut node.view.named_trees {
        rewrite_store_view_items(items, &widget_fields, &widget_own_msgs, &store_msgs)?;
    }
    // PLAN-110: computed/watch member values share the same `.store.*` rewrite.
    for member in &mut node.members {
        if let Some(value) = &mut member.value {
            rewrite_store_expr(value, &widget_fields)?;
        }
        if let Some(body) = &mut member.watch_body {
            // Static watch entries are derived from these rows after binding.
            // Resolve Store messages while the declarations are still available,
            // with the same arity checks and call-vs-inline choice as authored on.
            *body = expand_store_calls(
                std::mem::take(body), &store_bodies, &owners, 0, use_store_calls,
            )?;
            rewrite_store_stmts(body, &widget_fields)?;
        }
    }
    // PLAN-1216 Wave 5r: `design` entries may reference flattened Store fields
    // (e.g. `mode: if .dark_mode { "dark" } else { "light" }` reading `Theme.dark_mode`).
    for entry in &mut node.design {
        if let Some(value) = &mut entry.value {
            rewrite_store_expr(value, &widget_fields)?;
        }
        if let Some(cond) = &mut entry.cond {
            rewrite_store_expr(cond, &widget_fields)?;
        }
        if let Some(then_value) = &mut entry.then_value {
            rewrite_store_expr(then_value, &widget_fields)?;
        }
        if let Some(else_value) = &mut entry.else_value {
            rewrite_store_expr(else_value, &widget_fields)?;
        }
    }
    // The declarations are consumed: only the inlined fields/messages remain.
    node.stores.clear();
    Ok(())
}

/// PLAN-1216 Wave 4 (`A08`/`A09`): inline same-component self-handler calls
/// (`.Rebuild()`, `.Helper(x)`) into single-component handlers so event-lane
/// execution can run them without marking the caller `body_foreign`.
pub(crate) fn inline_self_handler_calls(node: &mut ComponentNode) -> Result<(), Vec<Diagnostic>> {
    if node.handlers.is_empty() {
        return Ok(());
    }
    let bodies: Vec<(String, Vec<ComponentStmt>, Vec<(String, Span)>)> = node
        .handlers
        .iter()
        .filter(|h| !h.unprojected_body)
        .map(|h| (h.msg.clone(), h.stmts.clone(), h.params.clone()))
        .collect();
    let known_msgs: std::collections::BTreeSet<&str> =
        bodies.iter().map(|(msg, _, _)| msg.as_str()).collect();
    if known_msgs.is_empty() {
        return Ok(());
    }

    fn self_handler_call_parts(
        call: &Expr,
        known_msgs: &std::collections::BTreeSet<&str>,
    ) -> Option<(String, Vec<Expr>)> {
        let (msg, args) = match &call.kind {
            ExprKind::MethodCall {
                recv, name, args, ..
            } if matches!(&recv.kind, ExprKind::Var(v) if v.name == "self") => {
                (name.name.clone(), args)
            }
            ExprKind::Call { callee, args } => (callee.name.clone(), args),
            _ => return None,
        };
        if !known_msgs.contains(msg.as_str()) {
            return None;
        }
        let mut out = Vec::with_capacity(args.len());
        for a in args {
            match a {
                crate::source::ast::Arg::Pos(e) | crate::source::ast::Arg::MovePos(e) => {
                    out.push(e.clone())
                }
                crate::source::ast::Arg::Named { value, .. } => out.push(value.clone()),
            }
        }
        Some((msg, out))
    }

    fn expand_self_calls(
        stmts: Vec<ComponentStmt>,
        bodies: &[(String, Vec<ComponentStmt>, Vec<(String, Span)>)],
        known_msgs: &std::collections::BTreeSet<&str>,
        depth: usize,
        expanded_any: &mut bool,
    ) -> Result<Vec<ComponentStmt>, Vec<Diagnostic>> {
        if depth > 8 {
            return Err(vec![text_diag(
                "source.age.component-unsupported",
                "self handler call expansion exceeded the depth limit (recursive handler calls)"
                    .to_string(),
                Span { start: 0, end: 0 },
            )]);
        }
        let mut out = Vec::with_capacity(stmts.len());
        for st in stmts {
            match st {
                ComponentStmt::Call { call, span } => {
                    if let Some((msg, args)) = self_handler_call_parts(&call, known_msgs) {
                        let Some((_, body, params)) = bodies.iter().find(|(m, _, _)| m == &msg)
                        else {
                            out.push(ComponentStmt::Call { call, span });
                            continue;
                        };
                        if params.len() != args.len() {
                            return Err(vec![text_diag(
                                "source.age.component-unsupported",
                                format!(
                                    "`.{msg}(…)` passes {} arg(s) but handler `{msg}` takes {}",
                                    args.len(),
                                    params.len()
                                ),
                                span,
                            )]);
                        }
                        *expanded_any = true;
                        let mut expanded = Vec::with_capacity(params.len() + body.len());
                        for ((p, p_span), a) in params.iter().zip(args.into_iter()) {
                            expanded.push(ComponentStmt::Let {
                                name: Ident {
                                    name: p.clone(),
                                    span: *p_span,
                                },
                                ann: None,
                                mutable: false,
                                value: a,
                                span,
                            });
                        }
                        expanded.extend(body.iter().cloned());
                        let expanded = expand_self_calls(
                            expanded,
                            bodies,
                            known_msgs,
                            depth + 1,
                            expanded_any,
                        )?;
                        // Wrap in a scoped block so caller and callee locals (e.g. `var i int = 0`)
                        // do not collide with `source.duplicate` in the same block.
                        out.push(ComponentStmt::If {
                            cond: Expr {
                                span,
                                kind: ExprKind::BoolLit(true),
                            },
                            then: expanded,
                            els: None,
                            span,
                        });
                    } else {
                        out.push(ComponentStmt::Call { call, span });
                    }
                }
                ComponentStmt::Effect { value, span } => {
                    if let Some((msg, args)) = self_handler_call_parts(&value, known_msgs) {
                        let Some((_, body, params)) = bodies.iter().find(|(m, _, _)| m == &msg)
                        else {
                            out.push(ComponentStmt::Effect { value, span });
                            continue;
                        };
                        if params.len() != args.len() {
                            return Err(vec![text_diag(
                                "source.age.component-unsupported",
                                format!(
                                    "`.{msg}(…)` passes {} arg(s) but handler `{msg}` takes {}",
                                    args.len(),
                                    params.len()
                                ),
                                span,
                            )]);
                        }
                        *expanded_any = true;
                        let mut expanded = Vec::with_capacity(params.len() + body.len());
                        for ((p, p_span), a) in params.iter().zip(args.into_iter()) {
                            expanded.push(ComponentStmt::Let {
                                name: Ident {
                                    name: p.clone(),
                                    span: *p_span,
                                },
                                ann: None,
                                mutable: false,
                                value: a,
                                span,
                            });
                        }
                        expanded.extend(body.iter().cloned());
                        let expanded = expand_self_calls(
                            expanded,
                            bodies,
                            known_msgs,
                            depth + 1,
                            expanded_any,
                        )?;
                        out.push(ComponentStmt::If {
                            cond: Expr {
                                span,
                                kind: ExprKind::BoolLit(true),
                            },
                            then: expanded,
                            els: None,
                            span,
                        });
                    } else {
                        out.push(ComponentStmt::Effect { value, span });
                    }
                }
                ComponentStmt::If {
                    cond,
                    then,
                    els,
                    span,
                } => {
                    out.push(ComponentStmt::If {
                        cond,
                        then: expand_self_calls(then, bodies, known_msgs, depth, expanded_any)?,
                        els: match els {
                            Some(e) => Some(expand_self_calls(
                                e,
                                bodies,
                                known_msgs,
                                depth,
                                expanded_any,
                            )?),
                            None => None,
                        },
                        span,
                    });
                }
                ComponentStmt::For {
                    name,
                    iter,
                    body,
                    span,
                } => {
                    out.push(ComponentStmt::For {
                        name,
                        iter,
                        body: expand_self_calls(body, bodies, known_msgs, depth, expanded_any)?,
                        span,
                    });
                }
                ComponentStmt::While { cond, body, span } => {
                    out.push(ComponentStmt::While {
                        cond,
                        body: expand_self_calls(body, bodies, known_msgs, depth, expanded_any)?,
                        span,
                    });
                }
                ComponentStmt::Try { body, catch, span } => {
                    out.push(ComponentStmt::Try {
                        body: expand_self_calls(body, bodies, known_msgs, depth, expanded_any)?,
                        catch: expand_self_calls(catch, bodies, known_msgs, depth, expanded_any)?,
                        span,
                    });
                }
                other => out.push(other),
            }
        }
        Ok(out)
    }

    fn flat_assigns(stmts: &[ComponentStmt], out: &mut Vec<ComponentAssign>) {
        for s in stmts {
            match s {
                ComponentStmt::Assign(a) if a.path.is_empty() => out.push(a.clone()),
                ComponentStmt::If { then, els, .. } => {
                    flat_assigns(then, out);
                    if let Some(e) = els {
                        flat_assigns(e, out);
                    }
                }
                ComponentStmt::For { body, .. } | ComponentStmt::While { body, .. } => {
                    flat_assigns(body, out)
                }
                _ => {}
            }
        }
    }

    for h in &mut node.handlers {
        let mut expanded_any = false;
        let stmts = std::mem::take(&mut h.stmts);
        h.stmts = expand_self_calls(stmts, &bodies, &known_msgs, 0, &mut expanded_any)?;
        if expanded_any {
            h.body_foreign = h.unprojected_body || has_foreign_handler_calls(&h.stmts);
            let mut assigns = Vec::new();
            flat_assigns(&h.stmts, &mut assigns);
            h.assigns = assigns;
        }
    }
    for body in node.members.iter_mut().filter_map(|m| m.watch_body.as_mut()) {
        let mut expanded = false;
        *body = expand_self_calls(std::mem::take(body), &bodies, &known_msgs, 0, &mut expanded)?;
    }
    Ok(())
}

/// PLAN-105 T-02：组件面是否必须走 collections HIR 域（列表构造/字面量/下标/push）。
fn needs_collections_face(node: &ComponentNode) -> bool {
    fn stmt_needs(st: &ComponentStmt) -> bool {
        match st {
            ComponentStmt::Assign(a) => needs_collections_face_expr(&a.rhs),
            ComponentStmt::Call { call: value, .. }
            | ComponentStmt::Let { value, .. }
            | ComponentStmt::Effect { value, .. }
            | ComponentStmt::Focus { target: value, .. }
            | ComponentStmt::Navigate {
                destination: Some(value),
                ..
            }
            | ComponentStmt::AssignLocal { value, .. } => needs_collections_face_expr(value),
            ComponentStmt::Send { args, .. } => args.iter().any(needs_collections_face_expr),
            ComponentStmt::If {
                cond, then, els, ..
            } => {
                needs_collections_face_expr(cond)
                    || then.iter().any(stmt_needs)
                    || els.as_ref().is_some_and(|e| e.iter().any(stmt_needs))
            }
            ComponentStmt::For { iter, body, .. } => {
                needs_collections_face_expr(iter) || body.iter().any(stmt_needs)
            }
            ComponentStmt::While { cond, body, .. } => {
                needs_collections_face_expr(cond) || body.iter().any(stmt_needs)
            }
            ComponentStmt::Try { body, catch, .. } => {
                body.iter().any(stmt_needs) || catch.iter().any(stmt_needs)
            }
            ComponentStmt::Return {
                value: Some(value), ..
            } => needs_collections_face_expr(value),
            ComponentStmt::Navigate {
                destination: None, ..
            }
            | ComponentStmt::Return { value: None, .. }
            | ComponentStmt::Break { .. }
            | ComponentStmt::Continue { .. } => false,
        }
    }
    node.handlers.iter().any(|h| h.stmts.iter().any(stmt_needs))
        || node.fields.iter().any(|f| {
            let t = f.ty.trim();
            t.starts_with("[]") || t.starts_with('[')
        })
}

/// PLAN-117（round-26）：`needs_collections_face` 的表达式谓词提为模块级——
/// 事件道的 view-data 初值门复用同一判定（物化 Let 携带的集合形状）。
fn needs_collections_face_expr(e: &Expr) -> bool {
    match &e.kind {
        ExprKind::ArrayLit(_) | ExprKind::Index { .. } => true,
        ExprKind::GenericType { .. } => true,
        ExprKind::Method { recv, args, .. } | ExprKind::MethodCall { recv, args, .. } => {
            needs_collections_face_expr(recv)
                || args.iter().any(|a| match a {
                    crate::source::ast::Arg::Pos(x) | crate::source::ast::Arg::MovePos(x) => {
                        needs_collections_face_expr(x)
                    }
                    crate::source::ast::Arg::Named { value, .. } => {
                        needs_collections_face_expr(value)
                    }
                })
        }
        ExprKind::TextDisplay(x) | ExprKind::Await(x) | ExprKind::Go(x) => {
            needs_collections_face_expr(x)
        }
        ExprKind::Unary { operand, .. } => needs_collections_face_expr(operand),
        ExprKind::Binary { lhs, rhs, .. } => {
            needs_collections_face_expr(lhs) || needs_collections_face_expr(rhs)
        }
        ExprKind::Call { args, .. } => args.iter().any(|a| match a {
            crate::source::ast::Arg::Pos(x) | crate::source::ast::Arg::MovePos(x) => {
                needs_collections_face_expr(x)
            }
            crate::source::ast::Arg::Named { value, .. } => needs_collections_face_expr(value),
        }),
        _ => false,
    }
}
/// PLAN-105 T-02：模块级 store 声明的结构候选（独立于 node 候选——store 单元
/// 可以只有 store 声明）。
pub fn project_component_stores(src: &str) -> Result<Vec<ComponentStore>, Vec<Diagnostic>> {
    let src = &desugar_widget_src(src)?;
    match parse_domain_whole_module(
        src,
        SourceProfile::AgeComponent,
        FrontBudget::WORK_OWNED_64MIB,
    ) {
        FrontOutcome::Ok(ok) => Ok(ok.component_stores),
        FrontOutcome::Diag(ds) => Err(ds),
        FrontOutcome::ResourceExhausted { what, limit } => Err(vec![text_diag(
            "source.resource",
            format!("resource exhausted: {what} (limit {limit})"),
            Span {
                start: 0,
                end: src.len(),
            },
        )]),
        FrontOutcome::StaleForeign(_) | FrontOutcome::Infra(_) => Err(vec![text_diag(
            "source.resource",
            "front-end could not produce a store projection".to_string(),
            Span {
                start: 0,
                end: src.len(),
            },
        )]),
    }
}

pub fn project_component_candidates(src: &str) -> Result<Vec<ComponentNode>, Vec<Diagnostic>> {
    let src = &desugar_widget_src(src)?;
    match parse_domain_whole_module(
        src,
        SourceProfile::AgeComponent,
        FrontBudget::WORK_OWNED_64MIB,
    ) {
        FrontOutcome::Ok(ok) => {
            // PLAN-105 T-02（U03 真语料 013/016）：store 声明在**投影出口**内联
            // （字段/消息/处理器前缀化、`.store.field` 改写），所有消费者
            // （描述面/场景面/A2Vue/SFC）拿到的都是同一份 store-free 结构；
            // store 方法调度等未接面由 `inline_store_decl` 具名拒。
            let mut nodes = ok.component_nodes;
            for node in nodes.iter_mut() {
                inline_computed_members(node)?;
                inline_store_decl(node)?;
                inline_self_handler_calls(node)?;
            }
            // 内联后仍残留 `.store.*` = store 声明不在本源（U03 的 store 在独立
            // 单元）——具名拒（否则会落到隐藏函数的 "no local named self"）。
            for node in &nodes {
                if let Some(span) = node
                    .view
                    .texts
                    .iter()
                    .find(|t| expr_refs_store(&t.expr))
                    .map(|t| t.span)
                {
                    return Err(vec![text_diag(
                        "source.age.component-unsupported",
                        "`.store.*` references need the store declaration in the same source \
                         (or the package face); cross-unit store loading is not wired yet (S1)"
                            .to_string(),
                        span,
                    )]);
                }
            }
            Ok(nodes)
        }
        FrontOutcome::Diag(ds) => Err(ds),
        FrontOutcome::ResourceExhausted { what, limit } => Err(vec![text_diag(
            "source.resource",
            format!("resource exhausted: {what} (limit {limit})"),
            Span {
                start: 0,
                end: src.len(),
            },
        )]),
        FrontOutcome::StaleForeign(m) | FrontOutcome::Infra(m) => Err(vec![text_diag(
            "source.domain-frontend",
            format!("AGE component front door: {m}"),
            Span {
                start: 0,
                end: src.len(),
            },
        )]),
    }
}

/// 组件面前门：候选 → 兼容闸 → 隐藏名 → 脱糖 → **唯一 verify** → 版本化描述。
/// PLAN-105 T-02：表达式是否含 `.store.*` 引用链（组件面 S1 具名拒用）。
fn expr_refs_store(e: &Expr) -> bool {
    match &e.kind {
        ExprKind::Field { base, .. } => is_store_base(e) || expr_refs_store(base),
        ExprKind::Method { recv, .. } | ExprKind::MethodCall { recv, .. } => {
            is_store_base(recv) || expr_refs_store(recv)
        }
        ExprKind::TextDisplay(inner) | ExprKind::Await(inner) | ExprKind::Go(inner) => {
            expr_refs_store(inner)
        }
        ExprKind::Binary { lhs, rhs, .. } => expr_refs_store(lhs) || expr_refs_store(rhs),
        ExprKind::Call { args, .. } => args.iter().any(|a| match a {
            crate::source::ast::Arg::Pos(e) | crate::source::ast::Arg::MovePos(e) => {
                expr_refs_store(e)
            }
            crate::source::ast::Arg::Named { value, .. } => expr_refs_store(value),
        }),
        _ => false,
    }
}

/// PLAN-105 T-02：语句面里是否有 `.store.*` 引用（返回首个 span）。
pub(crate) fn stmt_refs_store(stmts: &[ComponentStmt]) -> Option<Span> {
    for st in stmts {
        match st {
            ComponentStmt::Assign(a) => {
                if expr_refs_store(&a.rhs) {
                    return Some(a.span);
                }
            }
            ComponentStmt::Call { call: value, span }
            | ComponentStmt::Let { value, span, .. }
            | ComponentStmt::Effect { value, span }
            | ComponentStmt::Focus {
                target: value,
                span,
            }
            | ComponentStmt::Navigate {
                destination: Some(value),
                span,
            }
            | ComponentStmt::AssignLocal { value, span, .. } => {
                if expr_refs_store(value) {
                    return Some(*span);
                }
            }
            ComponentStmt::Send { args, span, .. } => {
                if args.iter().any(expr_refs_store) {
                    return Some(*span);
                }
            }
            ComponentStmt::If {
                cond,
                then,
                els,
                span,
            } => {
                if expr_refs_store(cond) {
                    return Some(*span);
                }
                if let Some(s) = stmt_refs_store(then) {
                    return Some(s);
                }
                if let Some(e) = els {
                    if let Some(s) = stmt_refs_store(e) {
                        return Some(s);
                    }
                }
            }
            ComponentStmt::While { cond, body, span } => {
                if expr_refs_store(cond) {
                    return Some(*span);
                }
                if let Some(s) = stmt_refs_store(body) {
                    return Some(s);
                }
            }
            ComponentStmt::For {
                iter, body, span, ..
            } => {
                if expr_refs_store(iter) {
                    return Some(*span);
                }
                if let Some(s) = stmt_refs_store(body) {
                    return Some(s);
                }
            }
            ComponentStmt::Try {
                body, catch, span, ..
            } => {
                if let Some(s) = stmt_refs_store(body).or_else(|| stmt_refs_store(catch)) {
                    return Some(s);
                }
                let _ = span;
            }
            ComponentStmt::Return {
                value: Some(value),
                span,
            } => {
                if expr_refs_store(value) {
                    return Some(*span);
                }
            }
            ComponentStmt::Navigate {
                destination: None, ..
            }
            | ComponentStmt::Return { value: None, .. }
            | ComponentStmt::Break { .. }
            | ComponentStmt::Continue { .. } => {}
        }
    }
    None
}

pub fn compile_age_component(
    src: &str,
    module_path: &str,
    alias: LegacyWidgetAlias,
    capabilities: &[String],
) -> Result<ComponentCompilation, Vec<Diagnostic>> {
    // PLAN-980：widget f-string desugar 在入口统一应用；下游（候选/程序项/
    // adapter 的 span 映射与 input_hash）全部使用 desugar 后源，保证 span
    // 一致（PLAN-964 同边界：f-string 内部 span 可能移位）。
    let src = &desugar_widget_src(src)?;
    let mut candidates = project_component_candidates(src)?;
    // PLAN-105 T-02（U03 真语料 013/016）：单源组件面没有 store 单元（S1 未
    // 接线）——`.store.*` 引用在此**具名拒**，不再落到隐藏函数的
    // 「no local named self」这类间接错误。
    if let Some(span) = candidates.iter().find_map(|n| {
        n.view
            .texts
            .iter()
            .find(|t| expr_refs_store(&t.expr))
            .map(|t| t.span)
            .or_else(|| n.handlers.iter().find_map(|h| stmt_refs_store(&h.stmts)))
    }) {
        return Err(vec![text_diag(
            "source.age.component-unsupported",
            "`.store.*` references need the package face: store declarations are not \
             wired into the component slice yet (S1)",
            span,
        )]);
    }
    // 兼容配置：别名关闭时旧声明头受控拒绝（不回落旧引擎）。
    if !alias.is_accept() {
        if let Some(n) = candidates.iter().find(|n| n.legacy_widget) {
            return Err(vec![text_diag(
                "source.age.legacy-widget",
                "legacy `widget` declarations require the AGE legacy-widget compat config; \
                 write `node` or enable the compat config explicitly",
                n.head_span,
            )]);
        }
    }
    // PLAN-105 T-02（U03 真语料 013/016）：store 声明→组件面**内联**（共享
    // store 状态：字段并入前缀 `st_`、消息并入 `St_`、`.store.field` 改写成
    // 前缀字段）。store 方法调度/未知字段仍具名拒（见 `inline_store_decl`）。
    for node in candidates.iter_mut() {
        inline_store_decl(node)?;
        inline_self_handler_calls(node)?;
    } // 未接线的语义：具名拒绝（不是静默忽略）。
    if let Some(h) = candidates.iter().find_map(|n| n.handlers.first()) {
        return Err(vec![text_diag(
            "source.age.component-unsupported",
            format!(
                "`on {}` handlers are not wired yet in the component slice; the shared runtime \
                 for instance state/events lands next",
                h.msg
            ),
            h.span,
        )]);
    }
    if let Some(f) = candidates.iter().find_map(|n| n.fields.first()) {
        return Err(vec![text_diag(
            "source.age.component-unsupported",
            format!(
                "`model` field `{}` is not wired yet in the component slice; the shared runtime \
                 for instance state/events lands next",
                f.name
            ),
            f.span,
        )]);
    }
    // F11：程序项只解析一次（隐藏名检查与脱糖共用）。
    let items = parse_program_items(src)?;
    if let Some(d) = hidden_name_conflict(&items) {
        return Err(vec![d]);
    }
    // 脱糖：每个文本叶一个隐藏求值函数（普通 Auto 源，由共享 verify 检查）。
    let mut items = items;
    let hir_profile = if candidates.iter().any(needs_collections_face) {
        SourceProfile::Collections
    } else {
        SourceProfile::TextRecord
    };
    let mut leaves = Vec::new();
    for (ni, n) in candidates.iter().enumerate() {
        for (ti, leaf) in n.view.texts.iter().enumerate() {
            let name = format!("{AGE_COMPONENT_HIDDEN_PREFIX}{}", leaves.len());
            // PLAN-105 T-02（U03 真语料 012/016/022）：**视图循环变量**作文本叶
            // （`for r in .rows { text r }`）——动态列表展开是独立里程碑，此处先
            // 以**空串占位叶**保住叶序（不静默丢叶；叶值待展开面）。
            if let Some(v) = unbound_leaf_var(&leaf.expr, &n.fields) {
                items.push(Item::Fn(empty_text_fn(&name, leaf.expr.span)));
                leaves.push((name, ni, ti));
                let _ = v;
                continue;
            }
            items.push(Item::Fn(hidden_fn(
                &name,
                &leaf.expr,
                leaf.expr.span,
                text_leaf_is_int_field(&leaf.expr, &n.fields)
                    || text_leaf_is_int_param(&leaf.expr, &n.params),
                hir_profile == SourceProfile::Collections,
            )));
            leaves.push((name, ni, ti));
        }
    }
    let desugared = Program { items };
    let parts = match super::adapter::compile_program_parts_age_elem_view(
        &desugared,
        src,
        module_path,
        capabilities,
        hir_profile,
    ) {
        Ok(p) => p,
        Err(ds) => return Err(relabel_leaf_diags(ds, &candidates)),
    };
    let input_hash = parts.input_hash.clone();
    let checked = match if hir_profile == SourceProfile::Auto {
        crate::verify::verify_auto_language_age_elem_view(parts.bundle)
    } else if hir_profile == SourceProfile::Collections {
        crate::verify::verify_collection_family_age_elem_view(
            parts.bundle,
            crate::hir::HirDomain::Collections,
        )
    } else {
        crate::verify::verify_text_record_age(parts.bundle)
    } {
        Ok(c) => c,
        Err(ds) => return Err(relabel_leaf_diags(ds, &candidates)),
    };
    // 描述：从 Checked HIR 读共享结论（文本种类 + def id）。
    let mut nodes = Vec::new();
    for (ni, n) in candidates.iter().enumerate() {
        let mut texts = Vec::new();
        for (ti, leaf) in n.view.texts.iter().enumerate() {
            let fn_name = leaves
                .iter()
                .find(|(_, hni, hti)| *hni == ni && *hti == ti)
                .map(|(f, _, _)| f.clone())
                .unwrap_or_default();
            let (def_id, kind) =
                super::domain::hidden_conclusion(&checked, &fn_name).ok_or_else(|| {
                    vec![text_diag(
                        "source.age.text-type",
                        "a component value expression must be text (`str` or `Str`); the shared \
                         type checker rejected this expression",
                        leaf.expr.span,
                    )]
                })?;
            texts.push(ComponentText {
                role: leaf.role.clone(),
                component_span: leaf.component_span,
                span: leaf.span,
                kind,
                fn_name,
                def_id,
                references: collect_expr_names(&leaf.expr),
            });
        }
        nodes.push(ComponentNodeOut {
            name: n.name.name.clone(),
            head_role: n.head_role.clone(),
            head_span: n.head_span,
            legacy_widget: n.legacy_widget,
            fields: n
                .fields
                .iter()
                .map(|f| (f.name.clone(), f.ty.clone()))
                .collect(),
            handler_msgs: n.handlers.iter().map(|h| h.msg.clone()).collect(),
            handler_assigns: n
                .handlers
                .iter()
                .map(|h| {
                    (
                        h.msg.clone(),
                        h.assigns
                            .iter()
                            .map(|a| (a.field.clone(), a.rhs.clone()))
                            .collect(),
                    )
                })
                .collect(),
            // PLAN-980 WEB #6p：通道调用行 + 域外体标记按 handler 透出
            //（lane 判臂/缺席与 emit/props 发射用；实参=投影原样、原源 span）。
            handler_channel_calls: n
                .handlers
                .iter()
                .map(|h| (h.msg.clone(), h.channel_calls.clone(), h.body_foreign))
                .collect(),
            // PLAN-981（G2）：完整语句面（msg → 源序）；assign-only 消费者
            // 见 Let/If 时必须具名拒——见字段契约。
            handler_stmts: n
                .handlers
                .iter()
                .map(|h| (h.msg.clone(), h.stmts.clone()))
                .collect(),
            field_inits: n
                .fields
                .iter()
                .map(|f| (f.name.clone(), f.init.clone()))
                .collect(),
            instance_texts: Vec::new(),
            instance_states: Vec::new(),
            view: ComponentViewOut {
                role: n.view.role.clone(),
                span: n.view.span,
                texts,
                cond_spans: n.view.all_cond_spans(),
                node_refs: n.view.node_refs.clone(),
            },
            span: n.span,
        });
    }
    let grammar_id = match super::cst::profile_grammar(SourceProfile::AgeComponent) {
        Ok(g) => format!("{}", g.program().identity.grammar_id.0),
        Err(_) => String::new(),
    };
    Ok(ComponentCompilation {
        description: ComponentDescription {
            domain: AGE_COMPONENT_DOMAIN,
            grammar_id,
            alias,
            nodes,
        },
        checked,
        input_hash,
        desugar_hash: crate::source::cst::content_sha(parts.atom_text.as_bytes()),
        atom_text: parts.atom_text,
    })
}

/// 同一次解析的普通程序项（供脱糖与隐藏名检查复用一次解析）。
fn parse_program_items(src: &str) -> Result<Vec<Item>, Vec<Diagnostic>> {
    let src = &desugar_widget_src(src)?;
    match parse_domain_whole_module(
        src,
        SourceProfile::AgeComponent,
        FrontBudget::WORK_OWNED_64MIB,
    ) {
        FrontOutcome::Ok(ok) => Ok(ok.program.items),
        FrontOutcome::Diag(ds) => Err(ds),
        _ => Err(vec![text_diag(
            "source.domain-frontend",
            "component front door failed",
            Span {
                start: 0,
                end: src.len(),
            },
        )]),
    }
}

/// 隐藏求值函数：`fn <prefix><n>() Str { return (<expr>).clone() }`。
/// 收集表达式里**引用到的名字**（按出现序、去重）。
///
/// 这是给描述面用的最小事实：`text label(c)` → `["c"]`，`text "x".to(...)` → `[]`。
/// 只做名字提取，不做类型/绑定判断（那些由共享 resolver 负责）。
pub(crate) fn collect_expr_names(e: &Expr) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    fn walk(e: &Expr, out: &mut Vec<String>) {
        match &e.kind {
            ExprKind::Var(id) => {
                if !out.contains(&id.name) {
                    out.push(id.name.clone());
                }
            }
            ExprKind::Field { base, name } => {
                walk(base, out);
                if !out.contains(&name.name) {
                    out.push(name.name.clone());
                }
            }
            ExprKind::TupleLit(items) => items.iter().for_each(|i| walk(i, out)),
            ExprKind::Unary { operand, .. }
            | ExprKind::Await(operand)
            | ExprKind::Go(operand)
            | ExprKind::TextDisplay(operand) => walk(operand, out),
            ExprKind::Binary { lhs, rhs, .. } => {
                walk(lhs, out);
                walk(rhs, out);
            }
            ExprKind::Call { callee, args } => {
                if !out.contains(&callee.name) {
                    out.push(callee.name.clone());
                }
                for a in args {
                    if let crate::source::ast::Arg::Pos(x) | crate::source::ast::Arg::MovePos(x) = a
                    {
                        walk(x, out);
                    }
                }
            }
            ExprKind::Method { recv, name, args }
            | ExprKind::MethodCall {
                recv, name, args, ..
            } => {
                walk(recv, out);
                if !out.contains(&name.name) {
                    out.push(name.name.clone());
                }
                for a in args {
                    if let crate::source::ast::Arg::Pos(x) | crate::source::ast::Arg::MovePos(x) = a
                    {
                        walk(x, out);
                    }
                }
            }
            _ => {}
        }
    }
    walk(e, &mut out);
    out
}

/// 文本叶是否是**自由变量**（视图循环变量等，不在 model 字段/形参里）。
fn unbound_leaf_var(e: &Expr, fields: &[ComponentField]) -> Option<String> {
    match &e.kind {
        ExprKind::Var(v) => {
            if fields.iter().any(|f| f.name == v.name) || v.name == "self" {
                None
            } else {
                Some(v.name.clone())
            }
        }
        // `.name` 形态：`self.<name>` 且 `<name>` 不是 model 字段 → 同样视为
        // 未绑定（视图循环变量在投影里可能已是字段形态）。
        ExprKind::Field { base, name } => match unbound_leaf_var(base, fields) {
            Some(_) => None,
            None => {
                if matches!(&base.kind, ExprKind::Var(v) if v.name == "self")
                    && !fields.iter().any(|f| f.name == name.name)
                {
                    Some(name.name.clone())
                } else {
                    None
                }
            }
        },
        _ => None,
    }
}

/// 空串占位叶（叶序保持；动态列表展开前的显式占位）。
fn empty_text_fn(name: &str, span: Span) -> FnItem {
    FnItem {
        proto: false,
        test_attribute: None,
        name: Ident {
            name: name.to_string(),
            span,
        },
        type_params: Vec::new(),
        params: Vec::new(),
        ret: TypeAnn {
            kind: TypeRef::Builtin(TypeWord::StrOwned),
            span,
        },
        body: Block {
            stmts: vec![Stmt::Return {
                value: Expr {
                    span,
                    kind: ExprKind::StrLit(String::new()),
                },
                span,
            }],
            span,
        },
        span,
        script: false,
        owner: None,
        receiver: crate::source::ast::Receiver::Free,
    }
}
fn hidden_fn(name: &str, expr: &Expr, span: Span, display: bool, owned_text: bool) -> FnItem {
    if owned_text {
        if let ExprKind::StrLit(_) = expr.kind {
            return FnItem {
                proto: false,
                test_attribute: None,
                name: Ident {
                    name: name.to_string(),
                    span,
                },
                type_params: Vec::new(),
                params: Vec::new(),
                ret: TypeAnn {
                    kind: TypeRef::Builtin(TypeWord::StrOwned),
                    span,
                },
                body: Block {
                    stmts: vec![Stmt::Return {
                        value: expr.clone(),
                        span,
                    }],
                    span,
                },
                span,
                script: false,
                owner: None,
                receiver: crate::source::ast::Receiver::Free,
            };
        }
    }
    // PLAN-105 T-02（U03）：文本叶按静态类型选承载——`int` 字段走
    // `TextDisplay`（PLAN-964 的 <int>→str 显示节点，组件面/包面同一 resolver），
    // 其余仍 `.clone()`。此前一律 clone 只对 str 成立，`text .n`（int 字段）
    // 在 verify 期被 `numeric receiver has no method clone` 拒。
    let body_expr = if display {
        Expr {
            span,
            kind: ExprKind::TextDisplay(Box::new(expr.clone())),
        }
    } else {
        Expr {
            span,
            kind: ExprKind::Method {
                recv: Box::new(expr.clone()),
                name: Ident {
                    name: "clone".to_string(),
                    span,
                },
                args: Vec::new(),
            },
        }
    };
    FnItem {
        name: Ident {
            name: name.to_string(),
            span,
        },
        type_params: Vec::new(),
        params: Vec::new(),
        ret: TypeAnn {
            kind: TypeRef::Builtin(TypeWord::StrOwned),
            span,
        },
        body: Block {
            stmts: vec![Stmt::Return {
                value: body_expr,
                span,
            }],
            span,
        },
        span,
        receiver: Receiver::Free,
        owner: None,
        script: false,
        proto: false,
        test_attribute: None,
    }
}

/// 文本叶的静态整数判定：仅 `self.<field>` 形且该字段类型为 `int/i32`。
///
/// 只做这一档是因为投影期没有表达式类型推断；真语料里 int 文本叶都是裸字段
/// 读（`text .n`），复合表达式仍走 clone/str（后续按实测扩面）。
pub(crate) fn text_leaf_is_int_field(expr: &Expr, fields: &[ComponentField]) -> bool {
    if let ExprKind::Field { base, name } = &expr.kind {
        let is_self = matches!(&base.kind, ExprKind::Var(v) if v.name == "self");
        if is_self {
            return fields
                .iter()
                .any(|f| f.name == name.name && field_type(f) == Some(TypeWord::I32));
        }
    }
    false
}

pub(crate) fn text_leaf_is_int_param(expr: &Expr, params: &[ComponentParam]) -> bool {
    if let ExprKind::Field { base, name } = &expr.kind {
        let is_self = matches!(&base.kind, ExprKind::Var(v) if v.name == "self");
        if is_self {
            return params
                .iter()
                .any(|p| p.name == name.name && matches!(p.ty.as_str(), "int" | "i32"));
        }
    }
    false
}

/// 文本叶内的共享拒绝 → 领域代码标注（同 H0 口径）。
fn relabel_leaf_diags(mut diags: Vec<Diagnostic>, candidates: &[ComponentNode]) -> Vec<Diagnostic> {
    for d in &mut diags {
        let inside = candidates.iter().any(|n| {
            n.view
                .texts
                .iter()
                .any(|l| d.span.start >= l.expr.span.start && d.span.start <= l.expr.span.end)
        });
        if inside {
            let text_ness = d.message.contains("clone");
            d.code = if text_ness {
                "source.age.text-type".to_string()
            } else {
                "source.age.leaf-expr".to_string()
            };
            d.message = if text_ness {
                format!(
                    "a component value expression must be text (`str` or `Str`); the shared \
                     checker rejected it: {}",
                    d.message
                )
            } else {
                format!("the component value expression was rejected: {}", d.message)
            };
        }
    }
    diags
}

/// 组件 profile 的通用入口拒绝（与 H0 同一函数）。
pub fn component_profile_refusal(profile: SourceProfile, src_len: usize) -> Option<Diagnostic> {
    domain_profile_refusal(profile, src_len)
}

// ---------------------------------------------------------------- 场景驱动

/// 组件场景（消费者配置；不是源语言的一部分）。
#[derive(Clone, Debug)]
pub struct ComponentScenario {
    /// 实例数（同一 node 定义的独立实例）。
    pub instances: usize,
    /// 定向操作序列。
    pub ops: Vec<ScenarioOp>,
}

/// 场景操作：把消息发给指定实例，或推进该实例一次（`Life.Tick` 的切片建模）。
#[derive(Clone, Debug)]
pub enum ScenarioOp {
    Send {
        instance: usize,
        msg: String,
    },
    /// PLAN-981（IF-981-EVENT-PAYLOAD-B，B-W1）：带载荷的定向派发
    /// （`.Add(3)`）。`args` 是**未受信候选表达式**——与实参源同走唯一
    /// verify（不信任字符串类型表）；在声明作用域求值**一次**、按位置绑定
    /// 到卫生局部名后供 handler 体使用。既有 [`ScenarioOp::Send`] 保持
    /// **等价空载荷**：向声明了载荷槽的变体 `Send` 是 arity 域错误
    /// （`source.age.component-event`），不再是 A 期的具名 unsupported。
    SendArgs {
        instance: usize,
        msg: String,
        args: Vec<Expr>,
    },
    Tick {
        instance: usize,
    },
    /// PLAN-981 B-W1（D-981-SESSION-MULTI ①余量）：**组件级**定向——把内层
    /// op 限定到包内第 `node` 个组件（0 基，组件声明序）。内层 `instance` 仍
    /// 是该组件自己的实例下标；未包裹的 op 沿用"对每个组件重放"的旧语义
    /// （向后兼容）。两组件 2:1 事件由此可在**一个**场景里表达。
    ForNode {
        node: usize,
        op: Box<ScenarioOp>,
    },
}

impl ScenarioOp {
    /// 该 op 的**组件限定**（`ForNode` 才有；其余 = 对所有组件重放）。
    pub fn node_scope(&self) -> Option<usize> {
        match self {
            ScenarioOp::ForNode { node, .. } => Some(*node),
            _ => None,
        }
    }
    /// 剥掉 `ForNode` 包装后的内层 op（未包裹 = 自身）。
    pub fn inner(&self) -> &ScenarioOp {
        match self {
            ScenarioOp::ForNode { op, .. } => op.inner(),
            _ => self,
        }
    }
    /// 宿主值抬升（IF-981-EVENT-PAYLOAD-B）：运行时 typed 值 → 字面量候选
    /// 表达式。字面量仍走同一条唯一 verify；span 锚定消息变体声明（宿主值
    /// 没有作者 span，不用 0 充当）。
    pub fn send_args_from_values(
        instance: usize,
        msg: impl Into<String>,
        args: &[InitialValue],
        anchor: Span,
    ) -> ScenarioOp {
        ScenarioOp::SendArgs {
            instance,
            msg: msg.into(),
            args: args.iter().map(|v| initial_literal(v, anchor)).collect(),
        }
    }
}

/// 每实例的初始字段值（props 种子）——消费者配置，不是源语言的一部分。
///
/// PLAN-980 STATE：UI 桥以 mount 时传入的 per-instance 初值覆盖源内 `model`
/// 初始化（源保持原样；覆盖只进脱糖）。校验：字段须存在、类型须匹配、
/// `int` 值须在 i32 域内、单实例内不得重复。
#[derive(Clone, Debug, Default)]
pub struct ComponentInitials {
    /// 按实例序（长度必须等于 `ComponentScenario::instances`）：`(字段名, 值)`。
    pub per_instance: Vec<Vec<(String, InitialValue)>>,
}

/// 单个初始值的承载类型（与 `field_type` 的映射域一致：int/bool/str）。
#[derive(Clone, Debug)]
pub enum InitialValue {
    Int(i64),
    Bool(bool),
    Str(String),
    /// PLAN-981（`D-981-F32-CONSUMER-WINDOW`）：f32 字段的 props/种子初值
    ///（承载精度就是 f32 本身；`1.25` 这类二进制可精确表示的值原样进入）。
    Float(f32),
    /// PLAN-131 T-18：`double`/`f64` 字段的种子初值，承载精度就是 f64。
    Double(f64),
}

/// 组件驱动的观察结果（编码值）。
#[derive(Clone, Debug)]
pub struct ComponentDriver {
    pub fn_name: String,
    pub span: Span,
}

/// 场景驱动编译：把 model/handlers 内联成普通 Auto 驱动函数，交唯一 verify。
pub fn compile_component_scenario(
    src: &str,
    module_path: &str,
    alias: LegacyWidgetAlias,
    capabilities: &[String],
    scenario: &ComponentScenario,
) -> Result<ComponentCompilation, Vec<Diagnostic>> {
    compile_component_scenario_observing(src, module_path, alias, capabilities, scenario, None)
}

/// 同前，但可指定**观测字段**（必须是 `int`；缺省取首个 `int` 字段）。
pub fn compile_component_scenario_observing(
    src: &str,
    module_path: &str,
    alias: LegacyWidgetAlias,
    capabilities: &[String],
    scenario: &ComponentScenario,
    observed: Option<&str>,
) -> Result<ComponentCompilation, Vec<Diagnostic>> {
    // 979 冻结打包车道：无 int 观测字段仍具名拒（observe_compiled 依赖
    // `__age_drive` 打包编码）。免驱动模式只开给 980 新入口。
    compile_component_scenario_full(
        src,
        module_path,
        alias,
        capabilities,
        scenario,
        observed,
        None,
        true,
        false,
        None,
    )
}

/// PLAN-980 STATE：同 `compile_component_scenario_observing`，另带每实例初始
/// 字段值（props 种子；见 `ComponentInitials`）。初值只改写脱糖后的实例局部
/// 初始化，源与 `input_hash` 不变，`desugar_hash` 随初值变化。
pub fn compile_component_scenario_with_initials(
    src: &str,
    module_path: &str,
    alias: LegacyWidgetAlias,
    capabilities: &[String],
    scenario: &ComponentScenario,
    observed: Option<&str>,
    initials: &ComponentInitials,
) -> Result<ComponentCompilation, Vec<Diagnostic>> {
    compile_component_scenario_full(
        src,
        module_path,
        alias,
        capabilities,
        scenario,
        observed,
        Some(initials),
        true,
        true,
        None,
    )
}

/// PLAN-980 STATE：**states-only** 场景编译——发射状态函数与驱动，**不发射**
/// 文本叶求值函数（`instance_texts` 为空行）。
///
/// 边界（具名）：f-string 文本叶（`` `x ${int}` `` → HIR `TextDisplay`）在
/// av.owned/1 执行车道不可 lowering（整模块 lowering 会连带失败）；状态通道
/// 不依赖文本叶，故 states-only 对此类源可用。完整文本观察（含 f-string 源）
/// 保持既有行为（拒绝），待后续 profile/接线工作关闭。
pub fn compile_component_scenario_states(
    src: &str,
    module_path: &str,
    alias: LegacyWidgetAlias,
    capabilities: &[String],
    scenario: &ComponentScenario,
    initials: &ComponentInitials,
) -> Result<ComponentCompilation, Vec<Diagnostic>> {
    compile_component_scenario_full(
        src,
        module_path,
        alias,
        capabilities,
        scenario,
        None,
        Some(initials),
        false,
        true,
        None,
    )
}

/// PLAN-980 WEB 切片#6n：**node 选择器**形态——多 node/widget 同文件源按
/// 声明序选第 `node_index` 个编译（真语料 vue_capabilities 双 widget 形
/// [65]/[66]；完整多 node 组合语义=IF-981-MODULE 域，本入口只做"选一编译"
/// ——非选中 node 不进本编译，命名仍单 node 形，无组合/跨引用语义）。
pub fn compile_component_scenario_states_at(
    src: &str,
    module_path: &str,
    alias: LegacyWidgetAlias,
    capabilities: &[String],
    scenario: &ComponentScenario,
    initials: &ComponentInitials,
    node_index: usize,
) -> Result<ComponentCompilation, Vec<Diagnostic>> {
    compile_component_scenario_full(
        src,
        module_path,
        alias,
        capabilities,
        scenario,
        None,
        Some(initials),
        false,
        true,
        Some(node_index),
    )
}

fn compile_component_scenario_full(
    src: &str,
    module_path: &str,
    alias: LegacyWidgetAlias,
    capabilities: &[String],
    scenario: &ComponentScenario,
    observed: Option<&str>,
    initials: Option<&ComponentInitials>,
    emit_view_texts: bool,
    allow_driverless: bool,
    node_index: Option<usize>,
) -> Result<ComponentCompilation, Vec<Diagnostic>> {
    // PLAN-980：同 compile_age_component——入口统一 desugar，下游 span 一致。
    let src = &desugar_widget_src(src)?;
    let candidates = project_component_candidates(src)?;
    if !alias.is_accept() {
        if let Some(n) = candidates.iter().find(|n| n.legacy_widget) {
            return Err(vec![text_diag(
                "source.age.legacy-widget",
                "legacy `widget` declarations require the AGE legacy-widget compat config; \
                 write `node` or enable the compat config explicitly",
                n.head_span,
            )]);
        }
    }
    // PLAN-980 WEB #6n：node 选择器——Some(i) 选第 i 个（越界具名拒），
    // None 保持单 node 形状门。
    if node_index.is_none() && candidates.len() != 1 {
        let span = candidates
            .first()
            .map(|n| n.span)
            .unwrap_or(Span { start: 0, end: 0 });
        return Err(vec![text_diag(
            "source.age.component-shape",
            format!(
                "the component slice holds exactly one node definition; found {}",
                candidates.len()
            ),
            span,
        )]);
    }
    let node = match node_index {
        Some(i) => candidates.get(i).ok_or_else(|| {
            vec![text_diag(
                "source.age.component-shape",
                format!(
                    "node index {i} is out of range; the source declares {} node(s)",
                    candidates.len()
                ),
                candidates
                    .first()
                    .map(|n| n.span)
                    .unwrap_or(Span { start: 0, end: 0 }),
            )]
        })?,
        None => &candidates[0],
    };
    // PLAN-117（round-27）：场景车道的 view-data **读改写**——handler 体内的
    // `.vd_field` 读改为 fn 入口局部（与事件道同一 rewrite；物化在
    // behavior_check_fn 按 handler 按需发 Let）。写侧 PLAN-106 收据跳过不变。
    // candidates 本地持有——转出可变所有权就地改写（clone 成本 = 单节点）。
    let mut owned_node = node.clone();
    for h in owned_node.handlers.iter_mut() {
        rewrite_view_data_reads(&mut h.stmts, &owned_node.view_data);
    }
    let node = &owned_node;
    // 隐藏名前缀与用户顶层名冲突：两个前门共用同一策略（先于场景自检）。
    // F11：程序项只解析一次（隐藏名检查与脱糖共用）。
    let items = parse_program_items(src)?;
    if let Some(d) = hidden_name_conflict(&items) {
        return Err(vec![d]);
    }
    if scenario.instances == 0 || scenario.instances > 4 {
        return Err(vec![text_diag(
            "source.age.component-scenario",
            format!(
                "the component slice supports 1..=4 instances per scenario; the observation packs instance i at 256^i, so it is injective only while each observed state is < 256 (instance 3 needs < 128 to stay in i32); got {}",
                scenario.instances
            ),
            node.span,
        )]);
    }
    // 重复的 model 字段名：具名拒（否则会在生成符号处报通用 duplicate）。
    let mut seen_fields: Vec<&str> = Vec::new();
    for f in &node.fields {
        if seen_fields.contains(&f.name.as_str()) {
            return Err(vec![text_diag(
                "source.age.component-duplicate",
                format!("duplicate `model` field `{}`", f.name),
                f.span,
            )]);
        }
        seen_fields.push(&f.name);
    }
    // PLAN-1165 B-4: the root lane accepts a model field whose type is a
    // declared record (its leaves are the lane's owned/scalar shapes).
    let record_names: Vec<&str> = if root_record_fields() {
        items
            .iter()
            .filter_map(|item| match item {
                Item::Type(t) => Some(t.name.name.as_str()),
                _ => None,
            })
            .collect()
    } else {
        Vec::new()
    };
    // 模型限制（本步）：字段类型须可映射（int/i32/bool）；观测字段另由下方规则校验
    // （缺省首个 int 字段，或按名指定）。
    for f in &node.fields {
        // PLAN-105 T-02（U03 真语料 013/015）：列表字段（`[]T`/`[N]T`）也承载
        // （collections 域 `List<T>`）；状态观测通道只打包 int 字段，其余跳过。
        // PLAN-113（U04 026 真语料）：**裸 `List`** 泛型字段同样承载（`List<str>`
        // 或经记录推断的 `List<Record>`——`dbNodesFull`/`dbExpanded` 树与选择态）。
        let declared_record = record_names.iter().any(|name| f.ty.trim() == *name);
        if !declared_record
            && field_type(f).is_none()
            && field_ann(f).is_none()
            && model_list_type(f).is_none()
        {
            return Err(vec![text_diag(
                "source.age.component-unsupported",
                format!(
                    "the component slice supports `int`/`i32`/`bool`/`str`/`f32` and `[]T`/`[N]T`/`List` model fields; field `{}` is `{}`",
                    f.name, f.ty
                ),
                f.ty_span,
            )]);
        }
    }
    // 形状优先：没有 model 字段是形状问题（不是"没有 int 字段"的未接线问题）。
    if node.fields.is_empty() {
        return Err(vec![text_diag(
            "source.age.component-shape",
            "the scenario slice requires at least one `model` field to observe",
            node.view.span,
        )]);
    }
    // 观测字段：显式指定者必须存在且是 `int`；缺省取首个 `int` 字段。
    let observed = match observed {
        Some(name) => {
            let f = node.fields.iter().find(|f| f.name == name);
            let Some(f) = f else {
                return Err(vec![text_diag(
                    "source.age.component-unknown-field",
                    format!("no model field named `{name}` to observe"),
                    node.span,
                )]);
            };
            if field_type(f) != Some(TypeWord::I32) {
                return Err(vec![text_diag(
                    "source.age.component-unsupported",
                    format!(
                        "the observed field must be `int` (the driver encodes it as i32); `{name}` \
                         is `{}`",
                        f.ty
                    ),
                    f.ty_span,
                )]);
            }
            Some(f)
        }
        None => node
            .fields
            .iter()
            .find(|f| field_type(f) == Some(TypeWord::I32)),
    };
    // PLAN-980 NATIVE：observed=None 且无 int 字段 = **免驱动模式**（001 形：
    // str/bool 状态 + 文本叶）——不发射 `__age_drive`，texts/states 照发（逐
    // 字段观察与文本叶不依赖打包编码）。仅 980 新入口（allow_driverless）开放；
    // 979 冻结打包车道保持编译期具名拒。缺省有 int 仍取首个 int（口径不变）。
    let observed_field = match observed {
        Some(f) => Some(f),
        None if allow_driverless => None,
        None => {
            return Err(vec![text_diag(
                "source.age.component-unsupported",
                "the scenario needs at least one `int` model field to observe (the driver encodes it                  as i32)",
                node.fields
                    .first()
                    .map(|f| f.ty_span)
                    .unwrap_or(node.view.span),
            )])
        }
    };
    if node.view.texts.is_empty() && emit_view_texts {
        // PLAN-980 WEB（真语料全量双轨）：text 叶形状门只约束**文本观测车
        // 道**（`__age_c_text` 发射依赖至少一个文本叶）。states-only 车道
        //（`emit_view_texts=false`：状态函数/检查函数/值函数，无文本叶发
        // 射）不依赖文本叶——无 `text` 叶的真实工程视图（button/input-only
        // 形，vue_capabilities 主导形态）在 states-only 下可编译。完整文本
        // 观察车道保持原门不变。
        return Err(vec![text_diag(
            "source.age.component-shape",
            "the component slice requires at least one `text` leaf in `view`",
            node.view.span,
        )]);
    }
    // 场景自检：越界实例必须在发射前具名拒绝（不静默跳过）。组件面只有
    // 一个 node——`ForNode` 限定到其它组件在这里就是越界（具名拒）。
    for op in &scenario.ops {
        if let Some(want) = op.node_scope() {
            if want != 0 {
                return Err(vec![text_diag(
                    "source.age.component-scenario",
                    format!(
                        "the component face holds exactly one node; the op targets node {want}, which does not exist here",
                    ),
                    node.span,
                )]);
            }
        }
        if op.instance() >= scenario.instances {
            return Err(vec![text_diag(
                "source.age.component-scenario",
                format!(
                    "scenario targets instance {} but only {} instance(s) are declared",
                    op.instance() + 1,
                    scenario.instances
                ),
                node.span,
            )]);
        }
    }
    // 场景自检：重复 `on <Msg>` 具名拒（形状/字段检查已在上方完成）。
    let mut seen_msgs: Vec<String> = Vec::new();
    for h in &node.handlers {
        if seen_msgs.contains(&h.msg) {
            return Err(vec![text_diag(
                "source.age.component-duplicate",
                format!(
                    "duplicate `on {}` handler; the scenario slice needs one handler per message \
                     (a silent first-wins would drop behaviour)",
                    h.msg
                ),
                h.span,
            )]);
        }
        seen_msgs.push(h.msg.clone());
    }
    // PLAN-981（IF-981-PARAMS-B）：handler 形参 ↔ 载荷槽数的**声明级**核对
    //（未派发也核对）+ 重复形参具名拒。
    check_handler_bindings(node)?;
    // PLAN-980 WEB #6p：通道调用只承载为**语句**（宿主通知效应）；出现在
    // 值位置（赋值 RHS / 通道实参内嵌套）=效应作值，域内具名拒（比共享
    // verify 的泛化 `source.undefined` 更可诊断；fail-closed 不降级）。
    validate_channel_value_use(node)?;
    // 未派发 handler 的声明语义 verify：每个 handler 铸一个隐藏检查函数
    //（形参 = 真函数参数，载荷类型来自声明拼写）。
    let mut handler_check_items: Vec<Item> = Vec::new();
    for hi in 0..node.handlers.len() {
        match handler_check_fn(node, 0, hi, "__age_hv_", false) {
            Some(Ok(item)) => handler_check_items.push(item),
            Some(Err(ds)) => return Err(ds),
            None => {}
        }
    }
    let mut items = items;
    items.extend(handler_check_items);
    // PLAN-980 WEB（V-EVT-B-ORIGIN，与 981 LANGUAGE 联合）：view 内联
    // lambda 铸值函数 `__age_vl_<seq>`——真实 body/origin（赋值 RHS 原源
    // span）+ 无参环境（lambda 无形参；`.field` 同检查函数语义=实例局
    // 部）。WEB lane 以 span 相交发现并发射（SFC 合成 `__evt_*` handler
    // 体）；单赋值形已验面，多语句体沿 handler 家族边界。
    let mut view_lambda_items: Vec<Item> = Vec::new();
    {
        fn collect_lambdas<'a>(items: &'a [ComponentViewItem], out: &mut Vec<&'a [ComponentStmt]>) {
            for it in items {
                match it {
                    ComponentViewItem::Text(_) => {}
                    ComponentViewItem::Element(e) => collect_lambdas(&e.items, out),
                    // PLAN-1072 刀B：循环子树照走（铸造序=源序）。
                    ComponentViewItem::For(f) => collect_lambdas(&f.items, out),
                    // PLAN-980 view-if：条件子树照走（铸造序=源序——then 先于
                    // else，与方言 DFS 一致）。
                    ComponentViewItem::Cond(c) => {
                        collect_lambdas(&c.then_items, out);
                        collect_lambdas(&c.else_items, out);
                    }
                    ComponentViewItem::Entry(en) => {
                        // #6p：foreign lambda（体含调用形）不铸——缺席；
                        // lambda-if 刀：if 形进 stmts，不再 foreign。
                        if let ComponentEntryValue::Lambda {
                            stmts,
                            foreign: false,
                            ..
                        } = &en.value
                        {
                            out.push(stmts);
                        }
                    }
                }
            }
        }
        let mut lambdas: Vec<&[ComponentStmt]> = Vec::new();
        collect_lambdas(&node.view.tree, &mut lambdas);
        for (_, items) in &node.view.named_trees {
            collect_lambdas(items, &mut lambdas);
        }
        for (seq, body) in lambdas.iter().enumerate() {
            match lambda_value_fn(node, seq, body, "__age_vl_") {
                Some(Ok(item)) => view_lambda_items.push(item),
                Some(Err(ds)) => return Err(ds),
                None => {}
            }
        }
    }
    items.extend(view_lambda_items);
    // PLAN-980 STATE：初值（props 种子）先验后用——形状/类型/重复在发射前具名拒。
    let initial_maps = validate_initials(initials, node, scenario.instances)?;
    // 每个 (实例, 字段) 一个状态函数：该实例的 init（可被初值覆盖）+ 定向 ops，返回该字段。
    for inst in 0..scenario.instances {
        // PLAN-105 T-02（U03 真语料 012）：**列表字段不进状态观测通道**——状态
        // 函数按内建类型返回（int/bool/str），列表字段由视图/循环消费。
        for f in node.fields.iter().filter(|f| field_type(f).is_some()) {
            let mut stmts = instance_stmts(inst, 0, node, scenario, &initial_maps[inst], false)?;
            stmts.push(Stmt::Return {
                value: Expr {
                    span: f.span,
                    kind: ExprKind::Var(Ident {
                        name: local_name(inst, &f.name),
                        span: f.span,
                    }),
                },
                span: f.span,
            });
            items.push(Item::Fn(FnItem {
                name: Ident {
                    name: state_fn_name(inst, &f.name),
                    span: f.span,
                },
                type_params: Vec::new(),
                params: Vec::new(),
                ret: TypeAnn {
                    kind: TypeRef::Builtin(field_type(f).ok_or_else(|| {
                        vec![text_diag(
                            "source.age.component-unsupported",
                            format!(
                                "`model` field `{}` has type `{}`, which this slice cannot hold \
                                 yet (supported: int/i32/bool)",
                                f.name, f.ty
                            ),
                            f.ty_span,
                        )]
                    })?),
                    span: f.span,
                },
                body: Block {
                    stmts,
                    span: node.span,
                },
                span: node.span,
                receiver: Receiver::Free,
                owner: None,
                script: false,
                proto: false,
                test_attribute: None,
            }));
        }
    } // 文本求值函数：字段引用 → 该实例的 `__age_state_<i>()` 调用。
      // states-only 模式（PLAN-980 STATE）跳过文本叶发射：f-string 叶的
      // `TextDisplay` 在 av.owned/1 车道不可 lowering，而状态通道不依赖文本叶。
      // PLAN-117（round-27）：view-data 读物化的集合形状补判——读驱动的物化
      // Let（view_data_init_expr 解析产物为集合形状）与 handler 体的发射形状
      //（event_stmt_collections）任一命中即升 collections 域。既有
      // needs_collections_face 判定保持不变（叠加，不替换）。
    let vd_collections = node.handlers.iter().any(|h| {
        let reads = handler_reads_view_data(&h.stmts, &node.view_data);
        node.view_data.iter().enumerate().any(|(vi, vd)| {
            reads[vi]
                && view_data_init_expr(&vd.literal)
                    .map(|init| needs_collections_face_expr(&init))
                    .unwrap_or(false)
        })
    });
    let handler_collections = node.handlers.iter().any(|h| {
        h.stmts
            .iter()
            .any(|s| event_stmt_collections(s, &node.view_data))
    });
    let needs_coll = candidates.iter().any(needs_collections_face)
        || vd_collections
        || handler_collections
        || outbound::has_navigation(node)
        || outbound::has_messages(node)
        || outbound::has_focus(node);
    let has_borrowed_str_param = items.iter().any(|item| {
        matches!(
            item,
            Item::Fn(f)
                if f.params
                    .iter()
                    .any(|p| matches!(p.ty.kind, TypeRef::Builtin(TypeWord::Str)))
        )
    }) || node
        .messages
        .iter()
        .any(|m| m.payload.iter().any(|p| p == "str"));
    let hir_profile = if needs_coll && has_borrowed_str_param {
        SourceProfile::Auto
    } else if needs_coll {
        SourceProfile::Collections
    } else {
        SourceProfile::TextRecord
    };
    let mut leaves: Vec<(String, usize, usize)> = Vec::new();
    if emit_view_texts {
        for inst in 0..scenario.instances {
            for (ti, leaf) in node.view.texts.iter().enumerate() {
                let name = format!("{AGE_COMPONENT_HIDDEN_PREFIX}{inst}_text_{ti}");
                let bound = rename_expr(&leaf.expr, FieldBinding::StateFn(inst), &node.fields)?;
                items.push(Item::Fn(hidden_fn(
                    &name,
                    &bound,
                    leaf.expr.span,
                    text_leaf_is_int_field(&leaf.expr, &node.fields)
                        || text_leaf_is_int_param(&leaf.expr, &node.params),
                    hir_profile != SourceProfile::TextRecord,
                )));
                leaves.push((name, inst, ti));
            }
        }
    }
    // 驱动：各实例观测字段状态按 256^i 求和（instance 0 在个位）。免驱动模式
    //（PLAN-980 NATIVE：无 int 观测字段）跳过发射——`observe_compiled` 的打包
    // 车道对该类源不适用，消费者走逐字段/文本叶观察。
    if let Some(observed_field) = observed_field {
        let mut terms: Option<Expr> = None;
        for inst in 0..scenario.instances {
            let call = Expr {
                span: node.span,
                kind: ExprKind::Call {
                    callee: Ident {
                        name: state_fn_name(inst, &observed_field.name),
                        span: node.span,
                    },
                    args: Vec::new(),
                },
            };
            let term = if inst == 0 {
                call
            } else {
                Expr {
                    span: node.span,
                    kind: ExprKind::Binary {
                        op: crate::source::ast::BinOp::Mul,
                        lhs: Box::new(call),
                        rhs: Box::new(Expr {
                            span: node.span,
                            kind: ExprKind::IntLit(256i32.saturating_pow(inst as u32)),
                        }),
                    },
                }
            };
            terms = Some(match terms {
                None => term,
                Some(prev) => Expr {
                    span: node.span,
                    kind: ExprKind::Binary {
                        op: crate::source::ast::BinOp::Add,
                        lhs: Box::new(prev),
                        rhs: Box::new(term),
                    },
                },
            });
        }
        items.push(Item::Fn(FnItem {
            name: Ident {
                name: "__age_drive".to_string(),
                span: node.span,
            },
            type_params: Vec::new(),
            params: Vec::new(),
            ret: TypeAnn {
                kind: TypeRef::Builtin(TypeWord::I32),
                span: node.span,
            },
            body: Block {
                stmts: vec![Stmt::Return {
                    value: terms.expect("at least one instance"),
                    span: node.span,
                }],
                span: node.span,
            },
            span: node.span,
            receiver: Receiver::Free,
            owner: None,
            script: false,
            proto: false,
            test_attribute: None,
        }));
    }
    let desugared = Program { items };
    let parts = match super::adapter::compile_program_parts_age_elem_view(
        &desugared,
        src,
        module_path,
        capabilities,
        hir_profile,
    ) {
        Ok(p) => p,
        Err(ds) => return Err(relabel_leaf_diags(ds, &candidates)),
    };
    let input_hash = parts.input_hash.clone();
    let checked = match if hir_profile == SourceProfile::Auto {
        crate::verify::verify_auto_language_age_elem_view(parts.bundle)
    } else if hir_profile == SourceProfile::Collections {
        crate::verify::verify_collection_family_age_elem_view(
            parts.bundle,
            crate::hir::HirDomain::Collections,
        )
    } else {
        crate::verify::verify_text_record_age(parts.bundle)
    } {
        Ok(c) => c,
        Err(ds) => return Err(relabel_leaf_diags(ds, &candidates)),
    };
    let mut instance_texts: Vec<Vec<ComponentText>> = vec![Vec::new(); scenario.instances];
    for (fn_name, inst, ti) in &leaves {
        let (def_id, kind) =
            super::domain::hidden_conclusion(&checked, fn_name).ok_or_else(|| {
                vec![text_diag(
                    "source.age.text-type",
                    "a component value expression must be text (`str` or `Str`)",
                    node.view.texts[*ti].expr.span,
                )]
            })?;
        instance_texts[*inst].push(ComponentText {
            role: node.view.texts[*ti].role.clone(),
            component_span: node.view.texts[*ti].component_span,
            span: node.view.texts[*ti].span,
            kind,
            fn_name: fn_name.clone(),
            def_id,
            references: collect_expr_names(&node.view.texts[*ti].expr),
        });
    }
    // 状态函数出口：每 (实例, 字段) 的 def id 按共享 adapter 的自由函数约定
    // （`d_<name>`，与 `d___age_drive` 同源），消费者按 def id 逐字段取真值。
    let mut instance_states: Vec<Vec<ComponentStateOut>> = vec![Vec::new(); scenario.instances];
    for inst in 0..scenario.instances {
        // 列表字段没有状态函数（观测通道只按内建类型取真值）。
        for f in node.fields.iter().filter(|f| field_type(f).is_some()) {
            let fn_name = state_fn_name(inst, &f.name);
            instance_states[inst].push(ComponentStateOut {
                field: f.name.clone(),
                ty: f.ty.clone(),
                def_id: super::adapter::free_fn_def_id(&fn_name),
                fn_name,
            });
        }
    }
    Ok(ComponentCompilation {
        description: ComponentDescription {
            domain: AGE_COMPONENT_DOMAIN,
            grammar_id: super::cst::profile_grammar(SourceProfile::AgeComponent)
                .map(|g| format!("{}", g.program().identity.grammar_id.0))
                .unwrap_or_default(),
            alias,
            nodes: vec![ComponentNodeOut {
                name: node.name.name.clone(),
                head_role: node.head_role.clone(),
                head_span: node.head_span,
                legacy_widget: node.legacy_widget,
                fields: node
                    .fields
                    .iter()
                    .map(|f| (f.name.clone(), f.ty.clone()))
                    .collect(),
                handler_msgs: node.handlers.iter().map(|h| h.msg.clone()).collect(),
                handler_assigns: node
                    .handlers
                    .iter()
                    .map(|h| {
                        (
                            h.msg.clone(),
                            h.assigns
                                .iter()
                                .map(|a| (a.field.clone(), a.rhs.clone()))
                                .collect(),
                        )
                    })
                    .collect(),
                // PLAN-980 WEB #6p：同上（场景编译出口）。
                handler_channel_calls: node
                    .handlers
                    .iter()
                    .map(|h| (h.msg.clone(), h.channel_calls.clone(), h.body_foreign))
                    .collect(),
                // PLAN-981（G2）：完整语句面（场景编译出口，同字段契约）。
                handler_stmts: node
                    .handlers
                    .iter()
                    .map(|h| (h.msg.clone(), h.stmts.clone()))
                    .collect(),
                field_inits: node
                    .fields
                    .iter()
                    .map(|f| (f.name.clone(), f.init.clone()))
                    .collect(),
                instance_texts,
                instance_states,
                view: ComponentViewOut {
                    role: node.view.role.clone(),
                    span: node.view.span,
                    texts: Vec::new(),
                    cond_spans: node.view.all_cond_spans(),
                    node_refs: node.view.node_refs.clone(),
                },
                span: node.span,
            }],
        },
        checked,
        input_hash,
        desugar_hash: crate::source::cst::content_sha(parts.atom_text.as_bytes()),
        atom_text: parts.atom_text,
    })
}

impl ScenarioOp {
    pub(crate) fn instance(&self) -> usize {
        match self {
            ScenarioOp::Send { instance, .. }
            | ScenarioOp::SendArgs { instance, .. }
            | ScenarioOp::Tick { instance } => *instance,
            ScenarioOp::ForNode { op, .. } => op.instance(),
        }
    }
    pub(crate) fn msg(&self) -> &str {
        match self {
            ScenarioOp::Send { msg, .. } | ScenarioOp::SendArgs { msg, .. } => msg.as_str(),
            // `Life.Tick` 在本切片建模为保留消息 `Tick`（运行身份归 981）。
            ScenarioOp::Tick { .. } => "Tick",
            ScenarioOp::ForNode { op, .. } => op.msg(),
        }
    }
}

/// PLAN-981（IF-981-EVENT-PAYLOAD-B）：载荷类型拼写 → 共享内建类型。
/// `int/i32/bool/str` 可承载；其余（`float`/`f32`/任意 ident——本切片值域
/// 没有浮点车道）在**派发时**具名拒（`source.age.component-unsupported`，
/// 指向原声明），声明本身保持合法（fail-closed，不静默丢值执行）。
pub(crate) fn payload_type(spelling: &str) -> Option<TypeWord> {
    match spelling {
        "int" | "i32" => Some(TypeWord::I32),
        "bool" => Some(TypeWord::Bool),
        "str" | "Str" => Some(TypeWord::StrOwned),
        "float" | "f32" => Some(TypeWord::Float),
        _ => None,
    }
}

/// PLAN-131 T-22：字段载荷类型——在 [`payload_type`] 之上，`double`/`f64` 字段
/// 也可作载荷。**只用于入口 lambda 的隐藏 handler**（用户追认的范围是 003 所需
/// 的组件输入事件）；一般 handler 的 `double` 载荷仍是不可绑定的具名缺席。
pub(crate) fn field_payload_type(spelling: &str) -> Option<TypeWord> {
    match spelling {
        "double" | "f64" => Some(TypeWord::Double),
        _ => payload_type(spelling),
    }
}

fn handler_payload(node: &ComponentNode, spelling: &str, span: Span) -> Option<TypeAnn> {
    let kind = if let Some(ty) = payload_type(spelling) {
        TypeRef::Builtin(ty)
    } else if node.payload_records.iter().any(|name| name == spelling) {
        TypeRef::Record(Ident {
            name: spelling.to_owned(),
            span,
        })
    } else {
        return None;
    };
    Some(TypeAnn { kind, span })
}

/// 一条定向事件对该 node 声明的核对（IF-981-EVENT-PAYLOAD-B）：
/// arity 与载荷类型域。返回 `(declared_arity, payload_tys)`；unsupported
/// 拼写以 `source.age.component-unsupported` 具名拒（效果前拒）。
pub(crate) fn check_event_dispatch(
    node: &ComponentNode,
    op: &ScenarioOp,
) -> Result<(usize, Vec<TypeAnn>), Vec<Diagnostic>> {
    let args_len = match op {
        ScenarioOp::Send { .. } => 0usize,
        ScenarioOp::SendArgs { args, .. } => args.len(),
        ScenarioOp::Tick { .. } => return Ok((0, Vec::new())),
        // 组件限定在调用侧（frontdoor/instance_stmts）已剥壳；内层已核。
        ScenarioOp::ForNode { .. } => return Ok((0, Vec::new())),
    };
    let variant = node.messages.iter().find(|v| v.name == op.msg());
    let declared = variant.map(|v| v.payload.len()).unwrap_or(0);
    if declared != args_len {
        let span = variant.map(|v| v.span).unwrap_or(node.span);
        return Err(vec![text_diag(
            "source.age.component-event",
            format!(
                "message `{}` declares {} payload slot(s); the directed event carries {} \
                 value(s) — a payload event must not run with dropped, padded or swapped values",
                op.msg(),
                declared,
                args_len
            ),
            span,
        )]);
    }
    let mut tys = Vec::new();
    if let Some(v) = variant {
        for spelling in &v.payload {
            match handler_payload(node, spelling, v.span) {
                Some(t) => tys.push(t),
                None => {
                    return Err(vec![text_diag(
                        "source.age.component-unsupported",
                        format!(
                            "message `{}` declares payload type `{spelling}`, which this slice \
                             cannot hold yet; the dispatch is \
                             rejected instead of running the handler without its value",
                            v.name
                        ),
                        v.span,
                    )]);
                }
            }
        }
    }
    Ok((declared, tys))
}

/// PLAN-981（IF-981-PARAMS-B）：handler 形参与消息载荷的**声明级**绑定核对。
/// 逐 handler：形参数必须等于变体载荷槽数（未声明变体按 0），重复形参具名拒。
/// 未派发也核对（"未调用 handler 亦按原声明语义 verify"）。
pub(crate) fn check_handler_bindings(node: &ComponentNode) -> Result<(), Vec<Diagnostic>> {
    for h in &node.handlers {
        let variant = node.messages.iter().find(|variant| variant.name == h.msg);
        // PLAN-113（026 真语料）：**未声明消息**的 widget 组件回调 handler
        //（`on_toggle: .DbToggle`——TreeView 组件把选中 id 回传）。组件面按
        // handler 自身形参作载荷（无注解时默认 `str`，与 `msg { X(str) }` 的
        // 约定拼写同律）；包面仍由 R65-3（msg-unknown）在进入本核对前拒。
        let declared = variant.map_or(h.params.len(), |variant| variant.payload.len());
        // PLAN-118：显式 `()` = 作者明确不绑定任何载荷槽（`.RCommitted() ->`
        // 的 088 ColorPicker 形——payload 丢弃是作者意图）。缺省 `.Msg ->`
        // 不带括号时仍按逐槽核对（保持既有严格面）。
        let binds_nothing_explicitly = h.empty_params && h.params.is_empty();
        if h.params.len() != declared && !binds_nothing_explicitly {
            // span 指到“多出来的那个形参”；形参不足时落在 handler 自身。
            let span = h
                .params
                .get(declared)
                .map(|(_, s)| *s)
                .or(h.params.last().map(|(_, s)| *s))
                .unwrap_or(h.span);
            return Err(vec![text_diag(
                "source.age.component-event",
                format!(
                    "handler `{}` binds {} parameter(s) but the message declares {} payload \
                     slot(s); handlers and payloads must agree position by position",
                    h.msg,
                    h.params.len(),
                    declared
                ),
                span,
            )]);
        }
        if let Some(variant) = variant {
            for (annotation, expected) in h.param_annotations.iter().zip(&variant.payload) {
                let Some((written, span)) = annotation else {
                    continue;
                };
                let equivalent = matches!(
                    (payload_type(written), payload_type(expected)),
                    (Some(written), Some(expected)) if written == expected
                );
                if written != expected && !equivalent {
                    return Err(vec![text_diag(
                        "source.age.handler-parameter-type",
                        format!(
                            "handler `{}` declares `{written}` for a `{expected}` payload",
                            h.msg
                        ),
                        *span,
                    )]);
                }
            }
        }
        let mut seen: Vec<&str> = Vec::new();
        for (name, span) in &h.params {
            if seen.contains(&name.as_str()) {
                return Err(vec![text_diag(
                    "source.age.component-event",
                    format!(
                        "handler `{}` binds parameter `{name}` twice; each payload slot needs \
                         its own binder",
                        h.msg
                    ),
                    *span,
                )]);
            }
            seen.push(name);
        }
        // 赋值目标必须是本 node 的 model 字段——**未派发**也核对（R59-3 同一
        // 规则；此前只在实际派发 replay 时才查，未调用 handler 的坏赋值静默）。
        // PLAN-981（G2）：核对走**完整语句面**（if/else 分支里的赋值同样核，
        // 不因藏在分支里就静默）；hook-local `let` 的名字是局部绑定，不查字段。
        let mut bad: Option<(String, Span)> = None;
        fn collect_assign_targets(stmts: &[ComponentStmt], out: &mut Vec<(String, Span)>) {
            for st in stmts {
                match st {
                    ComponentStmt::Assign(a) => {
                        out.push((a.field.clone(), a.span));
                    }
                    ComponentStmt::If { then, els, .. } => {
                        collect_assign_targets(then, out);
                        if let Some(e) = els {
                            collect_assign_targets(e, out);
                        }
                    }
                    ComponentStmt::For { body, .. } | ComponentStmt::While { body, .. } => {
                        collect_assign_targets(body, out);
                    }
                    ComponentStmt::Try { body, catch, .. } => {
                        collect_assign_targets(body, out);
                        collect_assign_targets(catch, out);
                    }
                    ComponentStmt::Let { .. }
                    | ComponentStmt::AssignLocal { .. }
                    | ComponentStmt::Call { .. }
                    | ComponentStmt::Effect { .. }
                    | ComponentStmt::Send { .. }
                    | ComponentStmt::Focus { .. }
                    | ComponentStmt::Navigate { .. }
                    | ComponentStmt::Return { .. }
                    | ComponentStmt::Break { .. }
                    | ComponentStmt::Continue { .. } => {}
                }
            }
        }
        let mut targets = Vec::new();
        collect_assign_targets(&h.stmts, &mut targets);
        // PLAN-105 T-02（U03 真语料 012）：hook 局部量（`let`/`var` 声明）的
        // **再赋值**（`if cc < 10 { cc_str = "0" + cc_str }`）是局部写，不是
        // 模型字段写——按声明名集合跳过字段核对（未声明的裸名仍具名拒）。
        let mut locals: Vec<String> = Vec::new();
        fn collect_local_names(stmts: &[ComponentStmt], out: &mut Vec<String>) {
            for st in stmts {
                match st {
                    ComponentStmt::Let { name, .. } => out.push(name.name.clone()),
                    ComponentStmt::If { then, els, .. } => {
                        collect_local_names(then, out);
                        if let Some(e) = els {
                            collect_local_names(e, out);
                        }
                    }
                    ComponentStmt::Assign(_)
                    | ComponentStmt::AssignLocal { .. }
                    | ComponentStmt::Call { .. }
                    | ComponentStmt::Effect { .. }
                    | ComponentStmt::Send { .. }
                    | ComponentStmt::Focus { .. }
                    | ComponentStmt::Navigate { .. }
                    | ComponentStmt::Return { .. }
                    | ComponentStmt::Break { .. }
                    | ComponentStmt::Continue { .. } => {}
                    ComponentStmt::For { body, .. } | ComponentStmt::While { body, .. } => {
                        collect_local_names(body, out)
                    }
                    ComponentStmt::Try { body, catch, .. } => {
                        collect_local_names(body, out);
                        collect_local_names(catch, out);
                    }
                }
            }
        }
        collect_local_names(&h.stmts, &mut locals);
        for (field, span) in &targets {
            if locals.iter().any(|l| l == field) {
                continue;
            }
            // PLAN-106（014 真语料）：handler 重写无类型 view-data 记录列表
            // （`.hourly = [ … ]`）——只读展示数据的**惰性收据**写。事件车道
            // 不落 state cell（展示读 view_data 初值）；赋值得 bind，发射侧
            // 跳过（hook_stmts_lower 同判定）。仍拒真正的未知字段。
            if !node.fields.iter().any(|f| &f.name == field)
                && !node.view_data.iter().any(|f| &f.name == field)
            {
                bad = Some((field.clone(), *span));
                break;
            }
        }
        if let Some((field, span)) = bad {
            return Err(vec![text_diag(
                "source.age.component-event",
                format!("`on {}` assigns undeclared model field `{}`", h.msg, field),
                span,
            )]);
        }
    }
    Ok(())
}

/// PLAN-981（IF-981-PARAMS-B）：把一个 handler 体铸成**隐藏检查函数**——
/// 形参成为真函数参数（类型来自载荷声明拼写经共享类型表），model 字段按
/// 实例 0 声明初始化，赋值体逐条重放。这样**未派发**的 handler 也按原声明
/// 语义进唯一 verify（未绑定名/类型/作用域全由共享检查判定），不造默认值
/// 或常量场景。返回 `None` 表示该 handler 无需/无法发射（无字段可观察，或
/// 载荷拼写本切片不可承载——后者派发车道已具名拒）。
/// PLAN-980 WEB #6p：通道调用**值位置**走查——`expr` 含以头参数名为 callee
/// 的调用即命中（赋值 RHS / 通道实参内嵌套同判）。只走 rename_expr 支持的
/// 形状（其它形状在重命名/verify 阶段已有具名拒）。
fn expr_uses_channel_value(expr: &Expr, channels: &[String]) -> bool {
    match &expr.kind {
        ExprKind::IntLit(_)
        | ExprKind::BoolLit(_)
        | ExprKind::StrLit(_)
        | ExprKind::CharLit(_)
        | ExprKind::NilLit => false,
        ExprKind::Unary { operand, .. }
        | ExprKind::Await(operand)
        | ExprKind::Go(operand)
        | ExprKind::TextDisplay(operand) => expr_uses_channel_value(operand, channels),
        ExprKind::Binary { lhs, rhs, .. } => {
            expr_uses_channel_value(lhs, channels) || expr_uses_channel_value(rhs, channels)
        }
        ExprKind::Call { callee, args } => {
            if channels.iter().any(|c| *c == callee.name) {
                return true;
            }
            args.iter().any(|a| match a {
                crate::source::ast::Arg::Pos(e)
                | crate::source::ast::Arg::MovePos(e)
                | crate::source::ast::Arg::Named { value: e, .. } => {
                    expr_uses_channel_value(e, channels)
                }
            })
        }
        ExprKind::Method { recv, args, .. } => {
            expr_uses_channel_value(recv, channels)
                || args.iter().any(|a| match a {
                    crate::source::ast::Arg::Pos(e)
                    | crate::source::ast::Arg::MovePos(e)
                    | crate::source::ast::Arg::Named { value: e, .. } => {
                        expr_uses_channel_value(e, channels)
                    }
                })
        }
        _ => false,
    }
}

/// PLAN-981（G2）：值位置走查覆盖**完整语句面**（赋值 RHS / hook-local
/// let 初值 / if 条件——分支里的同样拒，不静默漏）。PLAN-980 lambda-if 刀
/// 提升为模块级：handler 面（`h.stmts`）与 view lambda 面（`Lambda.stmts`）
/// 共用同一条深走查。
fn walk_stmt_exprs(
    stmts: &[ComponentStmt],
    f: &mut impl FnMut(&Expr) -> Option<Vec<Diagnostic>>,
) -> Result<(), Vec<Diagnostic>> {
    for st in stmts {
        match st {
            ComponentStmt::Assign(a) => {
                if let Some(ds) = f(&a.rhs) {
                    return Err(ds);
                }
            }
            ComponentStmt::Let { value, .. }
            | ComponentStmt::AssignLocal { value, .. }
            | ComponentStmt::Call { call: value, .. }
            | ComponentStmt::Effect { value, .. } => {
                if let Some(ds) = f(value) {
                    return Err(ds);
                }
            }
            ComponentStmt::For {
                iter: condition,
                body,
                ..
            }
            | ComponentStmt::While {
                cond: condition,
                body,
                ..
            } => {
                if let Some(ds) = f(condition) {
                    return Err(ds);
                }
                walk_stmt_exprs(body, f)?;
            }
            ComponentStmt::If {
                cond, then, els, ..
            } => {
                if let Some(ds) = f(cond) {
                    return Err(ds);
                }
                walk_stmt_exprs(then, f)?;
                if let Some(e) = els {
                    walk_stmt_exprs(e, f)?;
                }
            }
            ComponentStmt::Send { args, .. } => {
                for arg in args {
                    if let Some(ds) = f(arg) {
                        return Err(ds);
                    }
                }
            }
            ComponentStmt::Focus { target, .. }
            | ComponentStmt::Navigate {
                destination: Some(target),
                ..
            } => {
                if let Some(ds) = f(target) {
                    return Err(ds);
                }
            }
            ComponentStmt::Try { body, catch, .. } => {
                walk_stmt_exprs(body, f)?;
                walk_stmt_exprs(catch, f)?;
            }
            ComponentStmt::Return {
                value: Some(value), ..
            } => {
                if let Some(ds) = f(value) {
                    return Err(ds);
                }
            }
            ComponentStmt::Navigate {
                destination: None, ..
            }
            | ComponentStmt::Return { value: None, .. }
            | ComponentStmt::Break { .. }
            | ComponentStmt::Continue { .. } => {}
        }
    }
    Ok(())
}

/// 通道调用值位置具名拒：赋值 RHS（handler 与 view lambda）与通道实参
/// 嵌套调用——语句位通道行（`channel_calls`）是唯一合法承载。
fn validate_channel_value_use(node: &ComponentNode) -> Result<(), Vec<Diagnostic>> {
    let channels: Vec<String> = node.params.iter().map(|p| p.name.clone()).collect();
    if channels.is_empty() {
        return Ok(());
    }
    let check = |rhs: &Expr, span: Span| -> Option<Vec<Diagnostic>> {
        expr_uses_channel_value(rhs, &channels).then(|| {
            vec![text_diag(
                "source.age.component-unsupported",
                "a host-channel call is an effect statement (`on_x(args);`), not a value \
                 expression; assign a real value instead",
                span,
            )]
        })
    };
    for h in &node.handlers {
        if let Err(ds) = walk_stmt_exprs(&h.stmts, &mut |e: &Expr| check(e, e.span)) {
            return Err(ds);
        }
        for cc in &h.channel_calls {
            for arg in &cc.args {
                if let Some(ds) = check(arg, arg.span) {
                    return Err(ds);
                }
            }
        }
    }
    fn walk_items(
        items: &[ComponentViewItem],
        f: &mut impl FnMut(&Expr) -> Option<Vec<Diagnostic>>,
    ) -> Result<(), Vec<Diagnostic>> {
        for it in items {
            match it {
                ComponentViewItem::Text(_) => {}
                ComponentViewItem::Element(e) => walk_items(&e.items, f)?,
                // PLAN-1072 刀B：循环子树照走（迭代式不属验证面——惰性）。
                ComponentViewItem::For(fl) => walk_items(&fl.items, f)?,
                // PLAN-980 view-if：结构遍历进双子树（条件表达式本身不属
                // lambda RHS 验证面）。
                ComponentViewItem::Cond(c) => {
                    walk_items(&c.then_items, f)?;
                    walk_items(&c.else_items, f)?;
                }
                ComponentViewItem::Entry(en) => {
                    // PLAN-980 lambda-if 刀：值位置走查覆盖完整语句面
                    //（赋值 RHS / if 条件——分支里同样拒，不静默漏；与
                    // handler 面 walk_stmt_exprs 同判）。
                    if let ComponentEntryValue::Lambda { stmts, .. } = &en.value {
                        walk_stmt_exprs(stmts, f)?;
                    }
                }
            }
        }
        Ok(())
    }
    let mut f = |rhs: &Expr| check(rhs, rhs.span);
    walk_items(&node.view.tree, &mut f)?;
    for (_, items) in &node.view.named_trees {
        walk_items(items, &mut f)?;
    }
    Ok(())
}

pub(crate) fn handler_check_fn(
    node: &ComponentNode,
    node_index: usize,
    handler_index: usize,
    prefix: &str,
    package_lists: bool,
) -> Option<Result<Item, Vec<Diagnostic>>> {
    let h = &node.handlers[handler_index];
    // PLAN-113（026 真语料）：**组件面车道**（package_lists=false）handler 体
    // 引用惰性 view-data 列表（`for r in .customers`、`.customers.len()`、
    // `.schemaColumns = […]` 重写）——惰性字段不落状态，检查函数无法静态
    // 承载（共享 verify 会对 self.field 报 undefined/iterate 系）；与域外体
    // 同律不铸检查函数（装载通过，派发按 handler 具名拒）。包面契约（p105
    // list-iteration pending surface）保持原样——本跳过只作用于组件面车道。
    if !package_lists
        && handler_reads_view_data(&h.stmts, &node.view_data)
            .into_iter()
            .any(|read| read)
    {
        return None;
    }
    // PLAN-980 WEB #6o 合同闭合（#6p 实装）：域外体（let/if/非头参数调用）
    // **不铸检查函数**——部分体 verify 禁止；lane 缺席（旧道承载）。
    // （#6o 落了 body_foreign 标记与场景派发拒，但检查函数铸造未守——
    // 实测 [65] 形 `.n = next; <外部调用>` 部分体拼接、调用语句静默丢。）
    if h.body_foreign {
        return None;
    }
    let payload = node.messages.iter().find(|v| v.name == h.msg).map_or_else(
        // PLAN-113（026 真语料）：未声明消息（组件回调）按 handler 形参
        // 合成载荷拼写——注解优先，缺省 `str`（与 check_handler_bindings
        // 的组件面合成同律）。
        || {
            h.param_annotations
                .iter()
                .map(|ann| {
                    ann.as_ref()
                        .map(|(s, _)| s.clone())
                        .unwrap_or_else(|| "str".to_string())
                })
                .collect::<Vec<_>>()
        },
        |variant| variant.payload.clone(),
    );
    behavior_check_fn(
        node,
        node_index,
        handler_index,
        prefix,
        package_lists,
        Behavior {
            body: &h.stmts,
            params: &h.params,
            payload: &payload,
            channels: &h.channel_calls,
            span: h.span,
            allow_outbound: true,
            owner_ordinal: Some(handler_index),
        },
    )
}

pub(crate) fn watch_check_fn(
    node: &ComponentNode,
    node_index: usize,
    index: usize,
    prefix: &str,
    row: &ComponentMemberRow,
) -> Result<Item, Vec<Diagnostic>> {
    behavior_check_fn(
        node,
        node_index,
        index,
        prefix,
        true,
        Behavior {
            body: row
                .watch_body
                .as_deref()
                .expect("checked package watch body"),
            params: &[],
            payload: &[],
            channels: &[],
            span: row.span,
            allow_outbound: false,
            owner_ordinal: None,
        },
    )
    .ok_or_else(|| {
        vec![text_diag(
            "source.age.watch-model",
            "a checked watch requires a model",
            row.span,
        )]
    })?
}

struct Behavior<'a> {
    body: &'a [ComponentStmt],
    params: &'a [(String, Span)],
    payload: &'a [String],
    channels: &'a [ComponentChannelCall],
    span: Span,
    allow_outbound: bool,
    owner_ordinal: Option<usize>,
}

fn strip_store_call_markers(stmts: &mut Vec<Stmt>, seq: &mut usize) {
    let mut out = Vec::with_capacity(stmts.len());
    for mut stmt in stmts.drain(..) {
        match &mut stmt {
            Stmt::If { then, els, .. } => {
                strip_store_call_markers(&mut then.stmts, seq);
                if let Some(els) = els {
                    strip_store_call_markers(&mut els.stmts, seq);
                }
            }
            Stmt::While { body, .. } | Stmt::Loop { body, .. } | Stmt::ForIn { body, .. } => {
                strip_store_call_markers(&mut body.stmts, seq);
            }
            Stmt::Try {
                body,
                catch,
                finally,
                ..
            } => {
                strip_store_call_markers(&mut body.stmts, seq);
                if let Some(catch) = catch {
                    strip_store_call_markers(&mut catch.body.stmts, seq);
                }
                if let Some(finally) = finally {
                    strip_store_call_markers(&mut finally.stmts, seq);
                }
            }
            _ => {}
        }
        if let Stmt::ExprStmt { value, span } = &stmt {
            if let ExprKind::Call { callee, args } = &value.kind {
                if callee.name.starts_with(STORE_CALL_MARKER) {
                    for arg in args {
                        let expr = match arg {
                            crate::source::ast::Arg::Pos(e)
                            | crate::source::ast::Arg::MovePos(e)
                            | crate::source::ast::Arg::Named { value: e, .. } => e.clone(),
                        };
                        let id = *seq;
                        *seq += 1;
                        out.push(Stmt::Let {
                            kw: *span,
                            name: Ident {
                                name: format!("__age_sc_chk_{id}"),
                                span: *span,
                            },
                            ann: None,
                            mutable: false,
                            value: expr,
                            span: *span,
                        });
                    }
                    continue;
                }
            }
        }
        out.push(stmt);
    }
    *stmts = out;
}

fn behavior_check_fn(
    node: &ComponentNode,
    node_index: usize,
    handler_index: usize,
    prefix: &str,
    package_lists: bool,
    behavior: Behavior<'_>,
) -> Option<Result<Item, Vec<Diagnostic>>> {
    let first_field = node
        .fields
        .iter()
        .find(|field| package_lists || field_type(field).is_some());
    // PLAN-1097 T-03b（019/023 真语料）：navigation is a host-effect request,
    // not a package-list feature; the component face carries it through the
    // hidden per-dispatch queue just like the package lane.
    let has_navigation = outbound::has_navigation(node);
    if first_field.is_none() && !has_navigation {
        return None;
    }
    let is_view_lambda = node
        .handlers
        .get(handler_index)
        .is_some_and(|h| h.msg.starts_with(VIEW_LAMBDA_MSG_PREFIX));
    // 形参类型必须可承载；不可承载的载荷车道由派发守卫具名拒，这里不造假类型。
    let mut params = Vec::new();
    for (i, ((_name, span), spelling)) in behavior.params.iter().zip(behavior.payload).enumerate() {
        let resolved = handler_payload(node, spelling, *span).or_else(|| {
            is_view_lambda
                .then(|| field_payload_type(spelling))
                .flatten()
                .map(|word| TypeAnn {
                    kind: TypeRef::Builtin(word),
                    span: *span,
                })
        });
        match resolved {
            Some(ty) => {
                // owned str 载荷按 `move` 形参铸造——handler 体把值写进 owned 字段，
                // 只读视图形参会在检查时报 ownership（与真实派发路径的 owned let
                // 局部同语义）；int/bool 是拷贝值，Default 即可。
                let mode = if matches!(
                    ty.kind,
                    TypeRef::Builtin(TypeWord::StrOwned) | TypeRef::Record(_)
                ) {
                    crate::source::ast::ParamMode::Move
                } else {
                    crate::source::ast::ParamMode::Default
                };
                params.push(crate::source::ast::Param {
                    name: Ident {
                        name: format!("{prefix}{node_index}_{handler_index}_{i}"),
                        span: *span,
                    },
                    ty,
                    mode,
                    default: None,
                    span: *span,
                })
            }
            None => {
                return None;
            }
        }
    }
    let mut stmts = Vec::new();
    // 实例 0 的字段初始化（声明语义；不用宿主初值覆盖——那是消费侧配置）。
    let inst = 0usize;
    let binding = FieldBinding::local(inst, node, package_lists);
    for f in &node.fields {
        let ty = match model_type(f, package_lists) {
            Ok(ty) => ty,
            Err(ds) => return Some(Err(ds)),
        };
        let init = match rename_model_init(f, &ty, binding, &node.fields) {
            Ok(v) => v,
            Err(ds) => return Some(Err(ds)),
        };
        // 列表字段的空数组初值规范化为 `List<T>.new()`（与场景路径同律）。
        let init = match (&ty.kind, &init.kind) {
            (TypeRef::Generic { name, args }, ExprKind::ArrayLit(_))
                if name.name == "List"
                    && (f.ty.starts_with('[') || f.ty.trim() == "List")
                    && !args.is_empty() =>
            {
                list_new_from_array(init, &args[0])
            }
            _ => init,
        };
        stmts.push(Stmt::Let {
            kw: f.span,
            name: Ident {
                name: local_name(inst, &f.name),
                span: f.span,
            },
            ann: Some(ty),
            mutable: true,
            value: init,
            span: f.span,
        });
    }
    // PLAN-117（round-27）：view-data 字段的**按需读物化**——本 handler 读到的
    // 字段以初值字面量 Let 物化为只读局部（读改写产物 `__age_s_0_<name>` 的
    // 绑定；纯写/零读 handler 不发，文档保持文本域）。
    let vd_reads = handler_reads_view_data(behavior.body, &node.view_data);
    for (vd_i, vd) in node.view_data.iter().enumerate() {
        if !vd_reads[vd_i] {
            continue;
        }
        if let Some(init) = view_data_init_expr(&vd.literal) {
            stmts.push(Stmt::Let {
                kw: vd.span,
                name: Ident {
                    name: local_name(inst, &vd.name),
                    span: vd.span,
                },
                ann: None,
                mutable: false,
                value: init,
                span: vd.span,
            });
        }
    }
    // 赋值体：形参名 → 函数参数名（裸名遮蔽 model；`.field` 恒指字段）。
    let param_locals: Vec<(String, String, Span)> = behavior
        .params
        .iter()
        .enumerate()
        .map(|(i, (name, span))| {
            (
                name.clone(),
                format!("{prefix}{node_index}_{handler_index}_{i}"),
                *span,
            )
        })
        .collect();
    // PLAN-981（G2）：**完整语句面**进唯一 verify（赋值 + hook-local `let` +
    // `if/else`）——检查函数不铸部分体（#6o 合同）；与场景重放
    // （instance_stmts）共用同一条脱糖 `hook_stmts_lower`，无第二求值器。
    // hook-local 局部名以 handler 序定位（同一检查函数内唯一）。
    let has_outbound = package_lists && outbound::has_messages(node);
    let has_focus = package_lists && outbound::has_focus(node);
    let mut locals = HandlerLocals {
        allow_outbound: has_outbound && behavior.allow_outbound,
        allow_focus: has_focus,
        allow_navigation: has_navigation,
        emit_send_as_call: package_lists,
        owner_ordinal: behavior.owner_ordinal,
        ..Default::default()
    };
    if has_outbound {
        stmts.push(outbound::empty_queue(outbound::FIELD, behavior.span));
    }
    if has_focus {
        stmts.push(outbound::empty_queue(outbound::FOCUS_FIELD, behavior.span));
    }
    if has_navigation {
        stmts.push(outbound::empty_queue(
            outbound::NAVIGATION_FIELD,
            behavior.span,
        ));
    }
    if let Err(ds) = hook_handler_lower(
        binding,
        handler_index,
        node,
        behavior.body,
        &param_locals,
        &mut stmts,
        &mut locals,
    ) {
        return Some(Err(ds));
    }
    // PLAN-105 T-02（U03 真语料 012）：被**再赋值**的 hook 局部量需要可变绑定
    // （共享 verify 的 `verify.immutable-write` 拒绝 `let` 再赋值）——语句面
    // 铸完后按赋值目标名把对应 `let` 翻成 `var`。
    if !package_lists {
        let mut targets = Vec::new();
        collect_assign_target_names(&stmts, &mut targets);
        mark_lets_mutable(&mut stmts, &targets);
    }
    // PLAN-984 B-EDIT: in non-runtime check functions (`hv_*`), replace
    // `__age_store_call_<Msg>(args...)` markers with dead-lets that still
    // typecheck every argument expression; runtime transitions expand them
    // into real calls to the target `St_*` handler in `widget_runtime.rs`.
    if !prefix.contains("runtime_handler_") {
        let mut seq = 0usize;
        strip_store_call_markers(&mut stmts, &mut seq);
    }
    // PLAN-980 WEB #6p：通道调用实参验证——**死 let**（无注解推断）承载：
    // 实参经同一重命名通道（形参/字段可见性 + 类型/ownership 由共享 verify
    // 真核），值弃用（通道本身=宿主通知，不进受检值域——#6m 实参=宿主
    // 通道先例）；**原源 span 保留**（lane 按精确 span 经 a2x-ts 发射实参
    // 文本）。未验证的实参拼写绝不直接拼接。
    for (ci, cc) in behavior.channels.iter().enumerate() {
        for (ai, arg) in cc.args.iter().enumerate() {
            let renamed = match rename_expr_with_params(arg, binding, &node.fields, &param_locals) {
                Ok(v) => v,
                Err(ds) => return Some(Err(ds)),
            };
            stmts.push(Stmt::Let {
                kw: cc.span,
                name: Ident {
                    name: format!("__age_cc_{ci}_{ai}"),
                    span: cc.span,
                },
                ann: None,
                mutable: false,
                value: renamed,
                span: cc.span,
            });
        }
    }
    let (span, value, ret_ty) = if let Some(field) = first_field {
        let ty = match model_type(field, package_lists) {
            Ok(ty) => ty,
            Err(ds) => return Some(Err(ds)),
        };
        (
            field.span,
            ExprKind::Var(Ident {
                name: local_name(inst, &field.name),
                span: field.span,
            }),
            ty,
        )
    } else {
        let span = behavior.span;
        // The live transition replaces this check-only return with its model.
        (
            span,
            ExprKind::IntLit(0),
            TypeAnn {
                kind: TypeRef::Builtin(TypeWord::I32),
                span,
            },
        )
    };
    stmts.push(Stmt::Return {
        value: Expr { kind: value, span },
        span,
    });
    Some(Ok(Item::Fn(FnItem {
        name: Ident {
            name: format!("{prefix}{node_index}_{handler_index}"),
            span: behavior.span,
        },
        type_params: Vec::new(),
        params,
        ret: ret_ty,
        body: Block {
            stmts,
            span: behavior.span,
        },
        span: behavior.span,
        receiver: Receiver::Free,
        owner: None,
        script: false,
        proto: false,
        test_attribute: None,
    })))
}

pub(crate) fn local_name(instance: usize, field: &str) -> String {
    format!("__age_s_{instance}_{field}")
}

fn rename_model_init(
    field: &ComponentField,
    ty: &TypeAnn,
    binding: FieldBinding<'_>,
    fields: &[ComponentField],
) -> Result<Expr, Vec<Diagnostic>> {
    // Nominal record literals in a typed package model are static data.
    // Their schema is available after the shared package binder runs.
    if super::age_package::is_model_record_list(ty, &field.init) {
        Ok(field.init.clone())
    } else if field_type(field) == Some(TypeWord::I64) {
        if let ExprKind::IntLit(v) = field.init.kind {
            return Ok(Expr {
                span: field.init.span,
                kind: ExprKind::TypedLit {
                    ty: TypeWord::I64,
                    bits: (v as i64) as u64,
                },
            });
        }
        rename_expr(&field.init, binding, fields)
    } else {
        rename_expr(&field.init, binding, fields)
    }
}

/// PLAN-980 WEB（V-EVT-B-ORIGIN）：view 内联 lambda 的**值函数**铸造——
/// 与 [`handler_check_fn`] 同族结构（字段 init let + 语句体 + return 首字
/// 段），但**无形参**（lambda 无参数；`.field` → 实例局部，无遮蔽表）。
/// 赋值 RHS / if 条件保留**原源 span**（WEB lane 按区间相交发现并整语句
/// 发射）。载荷/类型不可承载时与检查函数同判（None=不铸，fail-closed）。
/// PLAN-980 lambda-if 刀：体=结构化语句面（`ComponentStmt`——Assign/If
/// 序保持）；If 递归降版 `Stmt::If`（分支各自独立——view-stmt 方言无
/// let ⇒ 无 scope/遮蔽需求，「分支快照」语义自然成立）。
pub(crate) fn lambda_value_fn(
    node: &ComponentNode,
    seq: usize,
    body: &[ComponentStmt],
    prefix: &str,
) -> Option<Result<Item, Vec<Diagnostic>>> {
    let first_field = node.fields.first()?;
    let mut stmts = Vec::new();
    let inst = 0usize;
    for f in &node.fields {
        let ann = match field_ann(f) {
            Some(t) => t,
            None => {
                return Some(Err(vec![text_diag(
                    "source.age.component-unsupported",
                    format!(
                        "`model` field `{}` has type `{}`, which this slice cannot hold yet \
                         (supported: int/i32/bool/str and `[]T`/`[N]T` lists)",
                        f.name, f.ty
                    ),
                    f.ty_span,
                )]))
            }
        };
        let init = match rename_expr(&f.init, FieldBinding::Local(inst), &node.fields) {
            Ok(v) => v,
            Err(ds) => return Some(Err(ds)),
        };
        // 列表字段的空数组初值规范化为 `List<T>.new()`（与场景路径同律）。
        let init = match (&ann.kind, &init.kind) {
            (TypeRef::Generic { name, args }, ExprKind::ArrayLit(_))
                if name.name == "List"
                    && (f.ty.starts_with('[') || f.ty.trim() == "List")
                    && !args.is_empty() =>
            {
                list_new_from_array(init, &args[0])
            }
            _ => init,
        };
        stmts.push(Stmt::Let {
            kw: f.span,
            name: Ident {
                name: local_name(inst, &f.name),
                span: f.span,
            },
            ann: Some(ann),
            mutable: true,
            value: init,
            span: f.span,
        });
    }
    // PLAN-980 lambda-if 刀：语句面降版——Assign=既有路径（rename_expr，
    // 不加 owned wrap——lambda 面既有发射语义保持）；If=递归分支；Let 在
    // view-stmt 文法不可达，防御性 None=不铸（fail-closed，同载荷不可承
    // 载判）。返回：Some(Ok(()))=完成 / Some(Err)=具名拒 / None=不铸。
    fn lower_stmt(
        node: &ComponentNode,
        inst: usize,
        body: &[ComponentStmt],
        out: &mut Vec<Stmt>,
    ) -> Option<Result<(), Vec<Diagnostic>>> {
        for st in body {
            match st {
                // PLAN-105 T-02：view inline lambda 的调用语句尚未接线——具名拒。
                ComponentStmt::Call { span, .. } => {
                    return Some(Err(vec![text_diag(
                        "source.age.component-unsupported",
                        "view inline lambda call statements are not wired yet",
                        *span,
                    )]))
                }
                // PLAN-105 T-02：view inline lambda 的 `for`/`for-cond` 结构已入
                // 候选，语义未接——具名拒（不静默丢循环体）。
                ComponentStmt::While { span, .. } => {
                    return Some(Err(vec![text_diag(
                        "source.age.component-unsupported",
                        "view inline lambda `for` loops are not wired yet",
                        *span,
                    )]))
                }
                ComponentStmt::For { span, .. } => {
                    return Some(Err(vec![text_diag(
                        "source.age.component-unsupported",
                        "view inline lambda `for` is not wired yet",
                        *span,
                    )]))
                }
                ComponentStmt::Assign(assign) => {
                    let Some(field) = node.fields.iter().find(|f| f.name == assign.field) else {
                        return Some(Err(vec![text_diag(
                            "source.age.component-event",
                            format!(
                                "view inline lambda assigns undeclared model field `{}`",
                                assign.field
                            ),
                            assign.span,
                        )]));
                    };
                    let renamed =
                        match rename_expr(&assign.rhs, FieldBinding::Local(inst), &node.fields) {
                            Ok(v) => v,
                            Err(ds) => return Some(Err(ds)),
                        };
                    out.push(Stmt::Assign {
                        target: crate::source::ast::AssignTarget {
                            base: Ident {
                                name: local_name(inst, &field.name),
                                span: assign.span,
                            },
                            path: assign.path.clone(),
                        },
                        value: renamed,
                        span: assign.span,
                    });
                }
                ComponentStmt::If {
                    cond,
                    then,
                    els,
                    span,
                } => {
                    let bound_cond =
                        match rename_expr(cond, FieldBinding::Local(inst), &node.fields) {
                            Ok(v) => v,
                            Err(ds) => return Some(Err(ds)),
                        };
                    let mut then_out = Vec::new();
                    match lower_stmt(node, inst, then, &mut then_out) {
                        Some(Ok(())) => {}
                        other => return other,
                    }
                    let els_out = match els {
                        Some(e) => {
                            let mut v = Vec::new();
                            match lower_stmt(node, inst, e, &mut v) {
                                Some(Ok(())) => Some(Block {
                                    stmts: v,
                                    span: *span,
                                }),
                                other => return other,
                            }
                        }
                        None => None,
                    };
                    out.push(Stmt::If {
                        cond: bound_cond,
                        then: Block {
                            stmts: then_out,
                            span: *span,
                        },
                        els: els_out,
                        span: *span,
                    });
                }
                ComponentStmt::Let { .. }
                | ComponentStmt::AssignLocal { .. }
                | ComponentStmt::Effect { .. }
                | ComponentStmt::Send { .. }
                | ComponentStmt::Focus { .. }
                | ComponentStmt::Navigate { .. }
                | ComponentStmt::Return { .. }
                | ComponentStmt::Break { .. }
                | ComponentStmt::Continue { .. } => return None,
                // View inline lambdas have no try/catch in the view-stmt grammar;
                // treat as not-wired (fail-closed, same as the other lambda gaps).
                ComponentStmt::Try { span, .. } => {
                    return Some(Err(vec![text_diag(
                        "source.age.component-unsupported",
                        "view inline lambda `try/catch` is not wired yet",
                        *span,
                    )]))
                }
            }
        }
        Some(Ok(()))
    }
    match lower_stmt(node, inst, body, &mut stmts) {
        Some(Ok(())) => {}
        Some(Err(ds)) => return Some(Err(ds)),
        None => return None,
    }
    stmts.push(Stmt::Return {
        value: Expr {
            span: first_field.span,
            kind: ExprKind::Var(Ident {
                name: local_name(inst, &first_field.name),
                span: first_field.span,
            }),
        },
        span: first_field.span,
    });
    let ret_ty = field_type(first_field)?;
    let fn_span = body
        .first()
        .map(|s| match s {
            ComponentStmt::Assign(a) => a.span,
            ComponentStmt::Let { span, .. }
            | ComponentStmt::AssignLocal { span, .. }
            | ComponentStmt::If { span, .. }
            | ComponentStmt::For { span, .. }
            | ComponentStmt::While { span, .. }
            | ComponentStmt::Call { span, .. }
            | ComponentStmt::Effect { span, .. }
            | ComponentStmt::Send { span, .. }
            | ComponentStmt::Focus { span, .. }
            | ComponentStmt::Navigate { span, .. }
            | ComponentStmt::Return { span, .. }
            | ComponentStmt::Break { span }
            | ComponentStmt::Continue { span }
            | ComponentStmt::Try { span, .. } => *span,
        })
        .unwrap_or(first_field.span);
    Some(Ok(Item::Fn(FnItem {
        name: Ident {
            name: format!("{prefix}{seq}"),
            span: fn_span,
        },
        type_params: Vec::new(),
        params: Vec::new(),
        ret: TypeAnn {
            kind: TypeRef::Builtin(ret_ty),
            span: first_field.ty_span,
        },
        body: Block {
            stmts,
            span: fn_span,
        },
        span: fn_span,
        receiver: Receiver::Free,
        owner: None,
        script: false,
        proto: false,
        test_attribute: None,
    })))
}

/// PLAN-981（IF-981-PARAMS-B）：一次派发的载荷实参卫生局部名。`(实例,
/// 场景序, 位置)` 全局定位——同实例不同事件、不同 node 的状态函数各自
/// 独立发射，互不串局部。
pub(crate) fn arg_local_name(instance: usize, seq: usize, pos: usize) -> String {
    format!("__age_a_{instance}_{seq}_{pos}")
}

/// PLAN-981（G2）：hook-local 绑定的卫生局部名（`__age_hl_<inst>_<seq>_<k>_<名>`）。
/// `k` = 该次重放内语句序（源序确定 ⇒ 名字确定 ⇒ desugar 身份稳定）。
/// 同一 handler 形（形参/hook-local）共用 `(inst, seq)` 定位，互不串局部。
pub(crate) fn hook_local_name(instance: usize, seq: usize, k: usize, name: &str) -> String {
    format!("__age_hl_{instance}_{seq}_{k}_{name}")
}

fn legacy_disjoint_arm(stmt: &ComponentStmt) -> Option<(&str, i32)> {
    let ComponentStmt::If {
        cond,
        then,
        els: None,
        ..
    } = stmt
    else {
        return None;
    };
    let ExprKind::Binary {
        op: crate::source::ast::BinOp::Eq,
        lhs,
        rhs,
    } = &cond.kind
    else {
        return None;
    };
    let (ExprKind::Var(local), ExprKind::IntLit(key)) = (&lhs.kind, &rhs.kind) else {
        return None;
    };
    let scalar_or_local = |expr: &Expr| {
        matches!(
            expr.kind,
            ExprKind::Var(_) | ExprKind::IntLit(_) | ExprKind::BoolLit(_) | ExprKind::StrLit(_)
        )
    };
    // A model-field write or an append to a different local can move
    // resources without assigning the scalar used to select the arm.
    let preserves_key = |stmt: &ComponentStmt| match stmt {
        ComponentStmt::Assign(assign) => scalar_or_local(&assign.rhs),
        ComponentStmt::Effect { value, .. } => matches!(
            &value.kind,
            ExprKind::MethodCall { recv, name, args, .. } | ExprKind::Method { recv, name, args }
                if name.name == "push"
                    && matches!(&recv.kind, ExprKind::Var(target) if target.name != local.name)
                    && matches!(args.as_slice(), [Arg::Pos(item)] if match &item.kind {
                        ExprKind::ObjectLit { fields } => fields.iter().all(|field| scalar_or_local(&field.value)),
                        ExprKind::CtorNamed { fields, .. } => fields.iter().all(|field| scalar_or_local(&field.value)),
                        _ => false,
                    })
        ),
        _ => false,
    };
    // Keep keys exactly representable if legacy numeric widening applies.
    ((-16_777_216..=16_777_216).contains(key) && then.iter().all(preserves_key))
        .then_some((local.name.as_str(), *key))
}

fn snapshot_legacy_list_input(
    node: &ComponentNode,
    input: &Expr,
    local: &str,
    out: &mut Vec<Stmt>,
) -> Option<Expr> {
    let ExprKind::Var(input_name) = &input.kind else {
        return None;
    };
    let property = super::age_package::widget_value_params(node)
        .iter()
        .find(|property| {
            super::age_package::widget_input_name(&property.name) == input_name.name
        })?;
    let ty = super::age_package::widget_prop_type(property)?;
    if !matches!(&ty.kind, TypeRef::Generic { name, .. } if name.name == "List") {
        return None;
    }
    let span = input.span;
    let list = Ident {
        name: format!("{local}_input_snapshot"),
        span,
    };
    let item = Ident {
        name: format!("{local}_input_item"),
        span,
    };
    let read = |name: &Ident| Expr {
        kind: ExprKind::Var(name.clone()),
        span,
    };
    out.push(Stmt::Let {
        kw: span,
        name: list.clone(),
        ann: Some(ty),
        mutable: true,
        value: Expr {
            kind: ExprKind::ArrayLit(Vec::new()),
            span,
        },
        span,
    });
    out.push(Stmt::ForIn {
        var: item.clone(),
        value: None,
        iter: input.clone(),
        body: Block {
            stmts: vec![Stmt::ExprStmt {
                value: Expr {
                    kind: ExprKind::MethodCall {
                        recv: Box::new(read(&list)),
                        name: Ident {
                            name: "push".into(),
                            span,
                        },
                        args: vec![Arg::Pos(read(&item))],
                        instance: None,
                    },
                    span,
                },
                span,
            }],
            span,
        },
        span,
    });
    Some(read(&list))
}

#[derive(Default)]
struct HandlerLocals {
    next: usize,
    inlined_statements: usize,
    calls: Vec<(usize, Span)>,
    allow_outbound: bool,
    allow_focus: bool,
    allow_navigation: bool,
    emit_send_as_call: bool,
    static_dispatch: bool,
    owner_ordinal: Option<usize>,
    exit_flag: Option<Ident>,
}

impl HandlerLocals {
    fn bind(&mut self, instance: usize, seq: usize, name: &str) -> String {
        let local = hook_local_name(instance, seq, self.next, name);
        self.next += 1;
        local
    }

    fn charge_statement(&mut self) -> Result<(), Vec<Diagnostic>> {
        if let Some((_, span)) = self.calls.last() {
            self.inlined_statements += 1;
            if self.inlined_statements > 4096 {
                return Err(vec![text_diag(
                    "source.age.handler-expansion",
                    "nested message calls exceed the handler expansion budget",
                    *span,
                )]);
            }
        }
        Ok(())
    }
}

/// PLAN-981（G2）：`on` 体语句 → 普通 AST 语句（重命名 + hook-local 卫生）。
/// **重放与检查函数共用同一条脱糖**（无第二求值器）。
///
/// `scope` = 当前执行路径已绑定的名字表（形参 + 先前 hook-local）：
/// 裸名先查本表（hook-local 遮蔽同拼写 model 字段，同形参规则）；
/// `.field` 恒指实例字段，不被遮蔽。`if/else` 分支各拿**快照**——分支内
/// 绑定不外泄（回调结束即失效，021 token 语义由隐藏函数体的作用域承担）。
/// PLAN-105 T-02：语句面里的赋值目标名（递归进 if/else 分支）。
fn collect_assign_target_names(stmts: &[Stmt], out: &mut Vec<String>) {
    for st in stmts {
        match st {
            Stmt::Assign { target, .. } => out.push(target.base.name.clone()),
            Stmt::While { body, .. } => {
                collect_assign_target_names(&body.stmts, out);
            }
            Stmt::If { then, els, .. } => {
                collect_assign_target_names(&then.stmts, out);
                if let Some(e) = els {
                    collect_assign_target_names(&e.stmts, out);
                }
            }
            _ => {}
        }
    }
}

/// PLAN-105 T-02：把被再赋值的 `let` 绑定翻成可变（对应 verify 的可变写要求）。
fn mark_lets_mutable(stmts: &mut [Stmt], targets: &[String]) {
    for st in stmts.iter_mut() {
        match st {
            Stmt::Let { name, mutable, .. } => {
                if targets.iter().any(|t| t == &name.name) {
                    *mutable = true;
                }
            }
            Stmt::While { body, .. } => {
                mark_lets_mutable(&mut body.stmts, targets);
            }
            Stmt::If { then, els, .. } => {
                mark_lets_mutable(&mut then.stmts, targets);
                if let Some(e) = els {
                    mark_lets_mutable(&mut e.stmts, targets);
                }
            }
            _ => {}
        }
    }
}

/// Keep state write-back and event publication after the handler body.
/// Each synchronous message call has its own exit flag.
fn hook_handler_lower(
    binding: FieldBinding<'_>,
    seq: usize,
    node: &ComponentNode,
    body: &[ComponentStmt],
    scope: &[(String, String, Span)],
    out: &mut Vec<Stmt>,
    locals: &mut HandlerLocals,
) -> Result<(), Vec<Diagnostic>> {
    let caller_exit = locals.exit_flag.take();
    let mut stmts = Vec::new();
    let result = hook_stmts_lower(binding, seq, node, body, scope, &mut stmts, locals);
    let exit = std::mem::replace(&mut locals.exit_flag, caller_exit);
    result?;
    if let Some(flag) = exit {
        let span = flag.span;
        guard_handler_exit(&mut stmts, &flag);
        out.push(Stmt::Let {
            kw: span,
            name: flag,
            ann: None,
            mutable: true,
            value: Expr {
                kind: ExprKind::BoolLit(false),
                span,
            },
            span,
        });
    }
    out.extend(stmts);
    Ok(())
}

/// Guard each suffix as a block so its local bindings keep their scope.
/// End exited loops before their next condition or element evaluation.
fn guard_handler_exit(stmts: &mut Vec<Stmt>, flag: &Ident) -> bool {
    let read_flag = |span| Expr {
        kind: ExprKind::Var(flag.clone()),
        span,
    };
    let mut guarded_tail = None;
    for (index, stmt) in stmts.iter_mut().enumerate() {
        let exits = match stmt {
            Stmt::Assign { target, .. } => target.base.name == flag.name,
            Stmt::If { then, els, .. } => {
                let then_exits = guard_handler_exit(&mut then.stmts, flag);
                let else_exits = els
                    .as_mut()
                    .is_some_and(|block| guard_handler_exit(&mut block.stmts, flag));
                then_exits || else_exits
            }
            Stmt::While { body, .. } | Stmt::ForIn { body, .. } => {
                let exits = guard_handler_exit(&mut body.stmts, flag);
                if exits {
                    let span = body.span;
                    body.stmts.push(Stmt::If {
                        cond: read_flag(span),
                        then: Block {
                            stmts: vec![Stmt::Break { span }],
                            span,
                        },
                        els: None,
                        span,
                    });
                }
                exits
            }
            Stmt::Try { body, catch, .. } => {
                let body_exits = guard_handler_exit(&mut body.stmts, flag);
                let catch_exits = catch
                    .as_mut()
                    .is_some_and(|clause| guard_handler_exit(&mut clause.body.stmts, flag));
                body_exits || catch_exits
            }
            _ => false,
        };
        if exits {
            guarded_tail = Some(index + 1);
            break;
        }
    }
    let Some(tail_start) = guarded_tail else {
        return false;
    };
    if tail_start < stmts.len() {
        let mut tail = stmts.split_off(tail_start);
        let span = flag.span;
        guard_handler_exit(&mut tail, flag);
        stmts.push(Stmt::If {
            cond: read_flag(span),
            then: Block {
                stmts: Vec::new(),
                span,
            },
            els: Some(Block { stmts: tail, span }),
            span,
        });
    }
    true
}

fn hook_stmts_lower(
    binding: FieldBinding<'_>,
    seq: usize,
    node: &ComponentNode,
    body: &[ComponentStmt],
    scope_in: &[(String, String, Span)],
    out: &mut Vec<Stmt>,
    locals: &mut HandlerLocals,
) -> Result<(), Vec<Diagnostic>> {
    let inst = match binding {
        FieldBinding::Local(inst) | FieldBinding::WidgetLocal { inst, .. } => inst,
        _ => unreachable!("hook statements use local model bindings"),
    };
    let mut scope: Vec<(String, String, Span)> = scope_in.to_vec();
    let mut text_locals = std::collections::BTreeSet::new();
    let mut remaining = body.iter().peekable();
    while let Some(st) = remaining.next() {
        locals.charge_statement()?;
        if let ComponentStmt::Try { .. } = st {}
        match st {
            ComponentStmt::Assign(assign) => {
                // PLAN-105 T-02（U03 真语料 012）：裸名先查执行路径绑定表
                // （hook-local 遮蔽同拼写 model 字段——981 语义注记同款）；
                // 命中即局部写，不落实例字段。
                if assign.bare {
                    let scoped = scope.iter().rev().find(|(n, _, _)| n == &assign.field);
                    if let Some((_, local, _)) = scoped {
                        let value =
                            rename_expr_with_params(&assign.rhs, binding, &node.fields, &scope)?;
                        // 局部写只在**文本**局部上按 owned-str 位置语义补 `.clone()`
                        // （016 的 `.accent_color = .store.accent_color` 镜像链）；
                        // bool/int 局部补 clone 会打成 `clone on bool`。
                        let value = if text_locals.contains(local) {
                            clone_if_place(value)
                        } else {
                            value
                        };
                        out.push(Stmt::Assign {
                            target: crate::source::ast::AssignTarget {
                                base: Ident {
                                    name: local.clone(),
                                    span: assign.span,
                                },
                                path: Vec::new(),
                            },
                            value,
                            span: assign.span,
                        });
                        continue;
                    }
                }
                let Some(field) = node.fields.iter().find(|f| f.name == assign.field) else {
                    // PLAN-106（014 真语料）：view-data 字段写=惰性收据（展示读
                    // view_data 初值，不落 state cell）——bind 已核，这里跳过发射。
                    if assign.path.is_empty()
                        && node.view_data.iter().any(|f| f.name == assign.field)
                    {
                        continue;
                    }
                    return Err(vec![text_diag(
                        "source.age.component-event",
                        format!(
                            "`on` handler assigns undeclared model field `{}`",
                            assign.field
                        ),
                        assign.span,
                    )]);
                };
                let value = rename_expr_with_params(&assign.rhs, binding, &node.fields, &scope)?;
                let value = if assign.path.is_empty() {
                    wrap_owned_transfer(value, field)
                } else {
                    value
                };
                out.push(Stmt::Assign {
                    target: crate::source::ast::AssignTarget {
                        base: Ident {
                            name: local_name(inst, &field.name),
                            span: assign.span,
                        },
                        path: assign.path.clone(),
                    },
                    value,
                    span: assign.span,
                });
            }
            ComponentStmt::Let {
                name,
                mutable,
                ann,
                value,
                span,
            } => {
                let local = locals.bind(inst, seq, &name.name);
                let bound = rename_expr_with_params(value, binding, &node.fields, &scope)?;
                // Binding a legacy list prop makes a local value. Copy its
                // elements through the checked list operations before the
                // new local can consume or mutate them.
                let bound = snapshot_legacy_list_input(node, &bound, &local, out).unwrap_or(bound);
                let bound = match ann.as_ref().map(|ann| &ann.kind) {
                    Some(TypeRef::Generic { name, args })
                        if matches!(binding, FieldBinding::Local(_))
                            && name.name == "List"
                            && args.len() == 1
                            && !matches!(args[0].kind, TypeRef::Builtin(TypeWord::Str)) =>
                    {
                        list_new_from_array(bound, &args[0])
                    }
                    _ => bound,
                };
                let bound = if model_text_element(value, &node.fields, &scope) {
                    text_locals.insert(local.clone());
                    clone_handler_value(bound, value.span)
                } else {
                    bound
                };
                if matches!(
                    ann.as_ref().map(|a| &a.kind),
                    Some(TypeRef::Builtin(TypeWord::StrOwned | TypeWord::Str))
                ) {
                    text_locals.insert(local.clone());
                }
                out.push(Stmt::Let {
                    kw: *span,
                    name: Ident {
                        name: local.clone(),
                        span: name.span,
                    },
                    ann: ann.clone(),
                    mutable: *mutable,
                    value: bound,
                    span: *span,
                });
                scope.push((name.name.clone(), local, name.span));
            }
            ComponentStmt::AssignLocal { name, value, span } => {
                let (_, local, _) = scope
                    .iter()
                    .rev()
                    .find(|(source, _, _)| source == &name.name)
                    .ok_or_else(|| {
                        vec![text_diag(
                            "source.age.component-event",
                            format!("no handler-local binding named `{}`", name.name),
                            name.span,
                        )]
                    })?;
                out.push(Stmt::Assign {
                    target: crate::source::ast::AssignTarget {
                        base: Ident {
                            name: local.clone(),
                            span: name.span,
                        },
                        path: Vec::new(),
                    },
                    value: rename_expr_with_params(value, binding, &node.fields, &scope)?,
                    span: *span,
                });
            }
            ComponentStmt::For {
                name,
                iter,
                body,
                span,
            } => {
                let iter = rename_expr_with_params(iter, binding, &node.fields, &scope)?;
                let local = locals.bind(inst, seq, &name.name);
                let mut scoped = scope.clone();
                scoped.push((name.name.clone(), local.clone(), name.span));
                let mut stmts = Vec::new();
                hook_stmts_lower(binding, seq, node, body, &scoped, &mut stmts, locals)?;
                out.push(Stmt::ForIn {
                    var: Ident {
                        name: local,
                        span: name.span,
                    },
                    value: None,
                    iter,
                    body: Block { stmts, span: *span },
                    span: *span,
                });
            }
            ComponentStmt::While { cond, body, span } => {
                let cond = rename_expr_with_params(cond, binding, &node.fields, &scope)?;
                let mut stmts = Vec::new();
                hook_stmts_lower(binding, seq, node, body, &scope, &mut stmts, locals)?;
                out.push(Stmt::While {
                    cond,
                    body: Block { stmts, span: *span },
                    span: *span,
                });
            }
            ComponentStmt::Effect { value, span } | ComponentStmt::Call { call: value, span } => {
                // PLAN-1155（W1 包面存储宿主）：`storage.get/set` 已登记为受检
                // 宿主目录操作（包面经 AV host import 抵达拥有存储的宿主）——
                // 登记的动词按宿主通道放行；未登记的 storage 动词仍按
                // "需要拥有宿主"具名拒（fail-closed）。
                let storage_receiver_unregistered = match &value.kind {
                    ExprKind::MethodCall { recv, name, .. }
                    | ExprKind::Method { recv, name, .. } => {
                        matches!(&recv.kind, ExprKind::Var(id) if id.name == "storage"
                            && !scope.iter().any(|(name, _, _)| name == &id.name)
                            && !node.fields.iter().any(|field| field.name == id.name)
                            && !node.params.iter().any(|param| param.name == id.name)
                            && !super::widget_host_ops::is_callee(
                                &super::widget_host_ops::dotted("storage", &name.name)))
                    }
                    _ => false,
                };
                if storage_receiver_unregistered {
                    return Err(vec![text_diag(
                        "source.age.handler-effect",
                        "storage calls require the owning host",
                        *span,
                    )]);
                }
                // PLAN-1273：调用本单元声明的 `fn`（含丢弃返回值的语句位
                // 调用与其 `.wait` 拼写）放行；被局部量/形参/字段遮蔽的名字不算。
                let declared_fn_call = match &wait_receiver(value).kind {
                    ExprKind::Call { callee, .. } => Some(callee.name.as_str()),
                    _ => None,
                }
                .is_some_and(|name| {
                    node.declared_fns.iter().any(|declared| declared == name)
                        && !scope.iter().any(|(bound, _, _)| bound == name)
                        && !node.fields.iter().any(|field| field.name == name)
                        && !node.params.iter().any(|param| param.name == name)
                });
                if matches!(st, ComponentStmt::Call { .. }) {
                    let list_method = matches!(&value.kind,
                        ExprKind::MethodCall { name, .. } | ExprKind::Method { name, .. }
                            if matches!(name.name.as_str(), "push" | "get" | "len" | "pop" | "clear" | "set" | "insert" | "remove"));
                    // PLAN-120（T-14）：受检控件内建是语言面已登记的宿主调用
                    // （`code_editor_*` 与 `fs.*` / `File.*` / `console_*` 等），
                    // 与列表操作同样在 handler 体内直接求值。
                    let host_dotted = matches!(&value.kind,
                        ExprKind::MethodCall { recv, name, .. } | ExprKind::Method { recv, name, .. }
                            if matches!(&recv.kind, ExprKind::Var(id)
                                if super::widget_host_ops::is_callee(
                                    &super::widget_host_ops::dotted(&id.name, &name.name))));
                    let host_bare = matches!(&value.kind,
                        ExprKind::Call { callee, .. }
                            if super::widget_host_ops::is_bare_callee(&callee.name));
                    // PLAN-110: 受检 handler 允许宿主 HTTP 调用（live 道 uses_http 承载）。
                    let http_host = is_http_host_call(&value);
                    if !(list_method || host_dotted || host_bare || http_host || declared_fn_call) {
                        return Err(vec![text_diag(
                            "source.age.component-unsupported",
                            "handler calls require a declared widget message, same-unit store method, or checked list operation",
                            *span,
                        )]);
                    }
                }
                // PLAN-117（round-30，029 ToggleFav 真语料）：`X[i].f = v` 的
                // 投影形 `X.set_field(i, "f", v)` / `X.set(i, v)` 的接收位是
                // **裸局部名**——X 为 view-data 字段时改写为物化局部
                //（读改写只覆盖读位，投影的接收位 Var 不经其通道）。
                let mut value = value.clone();
                if let ExprKind::Method { recv, .. } | ExprKind::MethodCall { recv, .. } =
                    &mut value.kind
                {
                    let vd_name = match &recv.kind {
                        ExprKind::Var(id) => Some((id.name.clone(), id.span)),
                        ExprKind::Field { base, name: id }
                            if matches!(base.kind, ExprKind::Var(ref v) if v.name == "self") =>
                        {
                            Some((id.name.clone(), id.span))
                        }
                        _ => None,
                    };
                    if let Some((name, vd_span)) = vd_name {
                        if node.view_data.iter().any(|vd| vd.name == name) {
                            recv.kind = ExprKind::Var(Ident {
                                name: local_name(0, &name),
                                span: vd_span,
                            });
                        }
                    }
                }
                let value = rename_expr_with_params(&value, binding, &node.fields, &scope)?;
                if let ExprKind::Method { recv, name, args } = &value.kind {
                    if name.name == "set_field" {
                        if let (
                            ExprKind::Var(base_ident),
                            [Arg::Pos(idx), Arg::Pos(Expr {
                                kind: ExprKind::StrLit(field_name),
                                span: field_span,
                            }), Arg::Pos(rhs)],
                        ) = (&recv.kind, args.as_slice())
                        {
                            out.push(Stmt::PlaceAssign(crate::source::ast::PlaceAssign {
                                base: base_ident.clone(),
                                steps: vec![
                                    crate::source::ast::PlaceStep::Index(idx.clone()),
                                    crate::source::ast::PlaceStep::Field(Ident {
                                        name: field_name.clone(),
                                        span: *field_span,
                                    }),
                                ],
                                op: crate::source::ast::PlaceOp::Set,
                                value: rhs.clone(),
                                span: *span,
                            }));
                            continue;
                        }
                    }
                }
                if declared_fn_call {
                    // PLAN-1273：丢弃返回值的语句位函数调用——显式死 let
                    // （AGE 表达式语句必须是 unit 效果）。
                    out.push(Stmt::Let {
                        kw: *span,
                        name: Ident { name: "_".to_string(), span: *span },
                        ann: None,
                        mutable: false,
                        value,
                        span: *span,
                    });
                    continue;
                }
                out.push(Stmt::ExprStmt { value, span: *span });
            }
            ComponentStmt::If {
                cond,
                then,
                els,
                span,
            } => {
                if let Some((local, key)) = legacy_disjoint_arm(st).filter(|(local, _)| {
                    node.legacy_widget && scope.iter().any(|(name, _, _)| name == local)
                }) {
                    let mut keys = std::collections::BTreeSet::from([key]);
                    let mut arms = vec![(cond, then, *span)];
                    while let Some(next) = remaining.peek() {
                        let Some((name, key)) = legacy_disjoint_arm(next) else {
                            break;
                        };
                        if name != local || !keys.insert(key) {
                            break;
                        }
                        let Some(ComponentStmt::If {
                            cond, then, span, ..
                        }) = remaining.next()
                        else {
                            unreachable!("peeked at a disjoint arm");
                        };
                        locals.charge_statement()?;
                        arms.push((cond, then, *span));
                    }
                    if arms.len() > 1 {
                        // Lower in authored order to keep spans and name
                        // allocation stable, then connect the false edges.
                        let mut lowered = Vec::with_capacity(arms.len());
                        for (cond, then, span) in arms {
                            let cond =
                                rename_expr_with_params(cond, binding, &node.fields, &scope)?;
                            let mut stmts = Vec::new();
                            hook_stmts_lower(binding, seq, node, then, &scope, &mut stmts, locals)?;
                            lowered.push((cond, Block { stmts, span }));
                        }
                        let mut tail = None;
                        for (cond, then) in lowered.into_iter().rev() {
                            let span = then.span;
                            tail = Some(Block {
                                stmts: vec![Stmt::If {
                                    cond,
                                    then,
                                    els: tail,
                                    span,
                                }],
                                span,
                            });
                        }
                        let mut chain = tail.expect("disjoint arms have a first branch");
                        out.append(&mut chain.stmts);
                        continue;
                    }
                }
                let bound_cond = rename_expr_with_params(cond, binding, &node.fields, &scope)?;
                let mut then_out = Vec::new();
                hook_stmts_lower(binding, seq, node, then, &scope, &mut then_out, locals)?;
                let els_out = match els {
                    Some(els) => {
                        let mut v = Vec::new();
                        hook_stmts_lower(binding, seq, node, els, &scope, &mut v, locals)?;
                        Some(Block {
                            stmts: v,
                            span: *span,
                        })
                    }
                    None => None,
                };
                out.push(Stmt::If {
                    cond: bound_cond,
                    then: Block {
                        stmts: then_out,
                        span: *span,
                    },
                    els: els_out,
                    span: *span,
                });
            }
            ComponentStmt::Focus { target, span } => {
                if !locals.allow_focus {
                    return Err(vec![text_diag(
                        "source.age.handler-focus",
                        "ui.focus requires a checked widget host",
                        *span,
                    )]);
                }
                let target = rename_expr_with_params(target, binding, &node.fields, &scope)?;
                let name = locals.bind(inst, seq, "focus_target");
                outbound::append_text(outbound::FOCUS_FIELD, target, &name, out);
            }
            ComponentStmt::Navigate { destination, span } => {
                if !locals.allow_navigation {
                    return Err(vec![text_diag(
                        "source.age.handler-navigation",
                        "router navigation requires a checked widget host",
                        *span,
                    )]);
                }
                let destination = destination
                    .as_ref()
                    .map(|value| rename_expr_with_params(value, binding, &node.fields, &scope))
                    .transpose()?;
                let name = locals.bind(inst, seq, "route_destination");
                outbound::append_navigation(destination, &name, *span, out);
            }
            ComponentStmt::Return {
                value: Some(_),
                span,
            } => {
                return Err(vec![text_diag(
                    "source.age.handler-return-value",
                    "a widget handler cannot return a value".to_string(),
                    *span,
                )]);
            }
            ComponentStmt::Return { value: None, span } => {
                let flag = match &locals.exit_flag {
                    Some(flag) => flag.clone(),
                    None => {
                        let flag = Ident {
                            name: locals.bind(inst, seq, "handler_return"),
                            span: *span,
                        };
                        locals.exit_flag = Some(flag.clone());
                        flag
                    }
                };
                out.push(Stmt::Assign {
                    target: crate::source::ast::AssignTarget {
                        base: flag,
                        path: Vec::new(),
                    },
                    value: Expr {
                        kind: ExprKind::BoolLit(true),
                        span: *span,
                    },
                    span: *span,
                });
            }
            ComponentStmt::Break { span } => {
                out.push(Stmt::Break { span: *span });
            }
            ComponentStmt::Continue { span } => {
                out.push(Stmt::Continue { span: *span });
            }
            ComponentStmt::Send {
                message,
                args,
                span,
            } => {
                let diagnostic = |code, message| vec![text_diag(code, message, *span)];
                let variant = node
                    .messages
                    .iter()
                    .find(|v| v.name == *message)
                    .ok_or_else(|| {
                        diagnostic(
                            "source.age.handler-message",
                            format!("unknown widget message `{message}`"),
                        )
                    })?;
                if args.len() != variant.payload.len() {
                    return Err(diagnostic(
                        "source.age.handler-payload",
                        format!(
                            "message `{message}` expects {} values, found {}",
                            variant.payload.len(),
                            args.len()
                        ),
                    ));
                }
                let Some((ordinal, target)) = node
                    .handlers
                    .iter()
                    .enumerate()
                    .find(|(_, handler)| handler.msg == *message)
                else {
                    if !locals.allow_outbound {
                        return Err(diagnostic(
                            "source.age.handler-outbound",
                            format!("message `{message}` requires a checked widget event consumer"),
                        ));
                    }
                    let values = args
                        .iter()
                        .map(|arg| rename_expr_with_params(arg, binding, &node.fields, &scope))
                        .collect::<Result<Vec<_>, _>>()?;
                    outbound::append(
                        message,
                        &variant.payload,
                        values,
                        inst,
                        seq,
                        *span,
                        out,
                        locals,
                    )?;
                    continue;
                };
                if target.params.len() != variant.payload.len() {
                    return Err(diagnostic(
                        "source.age.handler-payload",
                        format!("handler for `{message}` does not bind the declared payload"),
                    ));
                }
                if target.body_foreign || !target.channel_calls.is_empty() {
                    return Err(diagnostic(
                        "source.age.handler-effect",
                        format!("message `{message}` requires a host effect"),
                    ));
                }
                if locals.calls.iter().any(|&(active, _)| active == ordinal) {
                    return Err(diagnostic(
                        "source.age.handler-cycle",
                        format!("recursive message call to `{message}`"),
                    ));
                }
                if locals.calls.len() >= 64 {
                    return Err(diagnostic(
                        "source.age.handler-expansion",
                        "message calls are nested more than 64 levels".into(),
                    ));
                }
                let mut stmts = Vec::new();
                let mut params = Vec::new();
                for ((arg, spelling), (name, param_span)) in
                    args.iter().zip(&variant.payload).zip(&target.params)
                {
                    let ty =
                        handler_payload(node, spelling, arg.span).ok_or_else(|| {
                            diagnostic(
                        "source.age.handler-payload",
                        format!("message `{message}` uses unsupported payload type `{spelling}`"),
                    )
                        })?;
                    let local = locals.bind(inst, seq, name);
                    let mut value = rename_expr_with_params(arg, binding, &node.fields, &scope)?;
                    if matches!(ty.kind, TypeRef::Record(_))
                        && matches!(
                            value.kind,
                            ExprKind::Var(_) | ExprKind::Field { .. } | ExprKind::Index { .. }
                        )
                    {
                        return Err(vec![text_diag(
                            "source.age.handler-record-transfer",
                            "pass a fresh record or transfer an owned local with `.move`",
                            arg.span,
                        )]);
                    }
                    if ty.kind == TypeRef::Builtin(TypeWord::StrOwned)
                        && matches!(
                            value.kind,
                            ExprKind::Var(_) | ExprKind::Field { .. } | ExprKind::Index { .. }
                        )
                    {
                        let arg_span = value.span;
                        value = clone_handler_value(value, arg_span);
                    }
                    stmts.push(Stmt::Let {
                        kw: arg.span,
                        name: Ident {
                            name: local.clone(),
                            span: arg.span,
                        },
                        ann: Some(ty),
                        mutable: false,
                        value,
                        span: arg.span,
                    });
                    params.push((name.clone(), local, *param_span));
                }
                if locals.emit_send_as_call || locals.static_dispatch {
                    fn check_send_graph(
                        node: &ComponentNode,
                        stmts: &[ComponentStmt],
                        stack: &mut Vec<usize>,
                        span: Span,
                    ) -> Result<(), Vec<Diagnostic>> {
                        for st in stmts {
                            match st {
                                ComponentStmt::Send { message, .. } => {
                                    let Some((ord, target)) = node
                                        .handlers
                                        .iter()
                                        .enumerate()
                                        .find(|(_, h)| h.msg == *message)
                                    else {
                                        continue;
                                    };
                                    if stack.contains(&ord) {
                                        return Err(vec![text_diag(
                                            "source.age.handler-cycle",
                                            format!("recursive message call to `{message}`"),
                                            span,
                                        )]);
                                    }
                                    if stack.len() >= 64 {
                                        return Err(vec![text_diag(
                                            "source.age.handler-expansion",
                                            "message calls are nested more than 64 levels",
                                            span,
                                        )]);
                                    }
                                    stack.push(ord);
                                    check_send_graph(node, &target.stmts, stack, span)?;
                                    stack.pop();
                                }
                                ComponentStmt::If { then, els, .. } => {
                                    check_send_graph(node, then, stack, span)?;
                                    if let Some(els) = els {
                                        check_send_graph(node, els, stack, span)?;
                                    }
                                }
                                ComponentStmt::For { body, .. }
                                | ComponentStmt::While { body, .. } => {
                                    check_send_graph(node, body, stack, span)?;
                                }
                                ComponentStmt::Try { body, catch, .. } => {
                                    check_send_graph(node, body, stack, span)?;
                                    check_send_graph(node, catch, stack, span)?;
                                }
                                _ => {}
                            }
                        }
                        Ok(())
                    }
                    let mut stack = Vec::new();
                    if let Some(owner) = locals.owner_ordinal {
                        stack.push(owner);
                    }
                    if stack.contains(&ordinal) {
                        return Err(diagnostic(
                            "source.age.handler-cycle",
                            format!("recursive message call to `{message}`"),
                        ));
                    }
                    stack.push(ordinal);
                    check_send_graph(node, &target.stmts, &mut stack, *span)?;
                    let call_args = params
                        .into_iter()
                        .map(|(_, local, p_span)| {
                            crate::source::ast::Arg::Pos(Expr {
                                span: p_span,
                                kind: ExprKind::Var(Ident {
                                    name: local,
                                    span: p_span,
                                }),
                            })
                        })
                        .collect();
                    stmts.push(Stmt::ExprStmt {
                        value: Expr {
                            span: *span,
                            kind: ExprKind::Call {
                                callee: Ident {
                                    name: format!("{STORE_CALL_MARKER}{message}"),
                                    span: *span,
                                },
                                args: call_args,
                            },
                        },
                        span: *span,
                    });
                    out.extend(stmts);
                    continue;
                }
                // PLAN-117（round-29，029 真语料 unbound 根因）：内联展开体
                // 携带被展开 handler 的**读改写**（`__age_s_0_*`），其物化
                // Let 在被展开 handler 自己的检查函数入口——展开位必须按需
                // 补发（读驱动物化，与检查函数/重放道同律）。每次展开的
                // `stmts` 位于独立 If(true) 块作用域，重物化 = 合法遮蔽
                // （与入口同初值），无重复绑定冲突。
                let vd_reads = handler_reads_view_data(&target.stmts, &node.view_data);
                for (vd_i, vd) in node.view_data.iter().enumerate() {
                    if !vd_reads[vd_i] {
                        continue;
                    }
                    if let Some(init) = view_data_init_expr(&vd.literal) {
                        stmts.push(Stmt::Let {
                            kw: vd.span,
                            name: Ident {
                                name: local_name(0, &vd.name),
                                span: vd.span,
                            },
                            ann: None,
                            mutable: false,
                            value: init,
                            span: vd.span,
                        });
                    }
                }
                locals.calls.push((ordinal, *span));
                let lowered = hook_handler_lower(
                    binding,
                    seq,
                    node,
                    &target.stmts,
                    &params,
                    &mut stmts,
                    locals,
                );
                locals.calls.pop();
                lowered?;
                // Keep the argument bindings and callee locals inside their call.
                out.push(Stmt::If {
                    cond: Expr {
                        kind: ExprKind::BoolLit(true),
                        span: *span,
                    },
                    then: Block { stmts, span: *span },
                    els: None,
                    span: *span,
                });
            }
            // PLAN-117（U05 029 真语料）：`try { … } catch { … }` → 共享
            // Stmt::Try（ast 既有形；catch 无绑定形=空 bind）。try/catch 体
            // 各自递归降——局部作用域按体独立（与 if 分支同规则）。
            ComponentStmt::Try { body, catch, span } => {
                let mut try_out = Vec::new();
                // A caught failure can observe partial local writes. Keep
                // the protected body inline, just as for checked store calls.
                let dispatch = std::mem::take(&mut locals.static_dispatch);
                hook_stmts_lower(binding, seq, node, body, &scope, &mut try_out, locals)?;
                locals.static_dispatch = dispatch;
                let mut catch_out = Vec::new();
                hook_stmts_lower(binding, seq, node, catch, &scope, &mut catch_out, locals)?;
                out.push(Stmt::Try {
                    body: Block {
                        stmts: try_out,
                        span: *span,
                    },
                    catch: Some(CatchClause {
                        bind: None,
                        body: Block {
                            stmts: catch_out,
                            span: *span,
                        },
                        span: *span,
                    }),
                    finally: None,
                    span: *span,
                });
            }
        }
    }
    Ok(())
}

/// PLAN-131 T-21 / PLAN-1151：事件车道上的 `math.<f>(args)` → `__age_math_<f>(args)`。
/// 不是 `math.` 调用返回 `None`；库外名字具名拒，不落到 `no local named math`。
fn rename_math_call(
    expr: &Expr,
    binding: FieldBinding,
    fields: &[ComponentField],
    param_locals: &[(String, String, Span)],
) -> Result<Option<Expr>, Vec<Diagnostic>> {
    let ExprKind::MethodCall {
        recv, name, args, ..
    } = &expr.kind
    else {
        return Ok(None);
    };
    if !matches!(&recv.kind, ExprKind::Var(id) if id.name == "math") {
        return Ok(None);
    }
    let Some(callee) = age_math_callee(&name.name) else {
        let registered: Vec<&str> = age_math_graft().1.iter().map(String::as_str).collect();
        let listed = registered
            .iter()
            .map(|n| format!("`math.{n}`"))
            .collect::<Vec<_>>()
            .join(", ");
        return Err(vec![text_diag(
            "source.import.unresolved",
            format!(
                "`math.{}` is not a registered host name on the checked math catalog                  (registered: {listed})",
                name.name
            ),
            expr.span,
        )]);
    };
    let renamed = args
        .iter()
        .map(|arg| match arg {
            crate::source::ast::Arg::Pos(value) => {
                rename_expr_with_params(value, binding, fields, param_locals)
                    .map(crate::source::ast::Arg::Pos)
            }
            other => Ok(other.clone()),
        })
        .collect::<Result<Vec<_>, _>>()?;
    Ok(Some(Expr {
        span: expr.span,
        kind: ExprKind::Call {
            callee: Ident {
                name: callee,
                span: name.span,
            },
            args: renamed,
        },
    }))
}

/// 表达式重命名：model 字段标识符 → 实例局部变量（只支持下述形状，其余具名拒）。
pub(crate) fn rename_expr(
    expr: &Expr,
    binding: FieldBinding,
    fields: &[ComponentField],
) -> Result<Expr, Vec<Diagnostic>> {
    rename_expr_with_params(expr, binding, fields, &[])
}

/// PLAN-981（IF-981-PARAMS-B）：带 handler 形参遮蔽的重命名。`param_locals`
/// 是（形参名 → 卫生局部名）表——**裸标识符**先查形参（param 与 model 字段
/// 同拼写时 param 胜出），`.field` 语法（`self` 基座）仍恒指实例 model，
/// 不被形参遮蔽。形参表为空即等价 [`rename_expr`]。
pub(crate) fn rename_expr_with_params(
    expr: &Expr,
    binding: FieldBinding,
    fields: &[ComponentField],
    param_locals: &[(String, String, Span)],
) -> Result<Expr, Vec<Diagnostic>> {
    // PLAN-131 T-21：`math.<f>(args)`——AGE 数学库的受检宿主名（见
    // [`age_math_callee`]）。库外名字具名拒，不落到 `no local named math`。
    // 只在事件车道作用域内生效（PLAN-1151，见 [`MATH_RENAME`]）。
    if MATH_RENAME.with(std::cell::Cell::get) {
        if let Some(renamed) = rename_math_call(expr, binding, fields, param_locals)? {
            return Ok(renamed);
        }
    }
    Ok(match &expr.kind {
        ExprKind::IntLit(_)
        | ExprKind::BoolLit(_)
        | ExprKind::StrLit(_)
        | ExprKind::CharLit(_)
        | ExprKind::TypeWordArg(_)
        | ExprKind::GenericType { .. }
        | ExprKind::NilLit => expr.clone(),
        ExprKind::ArrayLit(items) => Expr {
            span: expr.span,
            kind: ExprKind::ArrayLit(
                items
                    .iter()
                    .map(|item| rename_expr_with_params(item, binding, fields, param_locals))
                    .collect::<Result<Vec<_>, _>>()?,
            ),
        },
        ExprKind::TupleLit(items) => Expr {
            span: expr.span,
            kind: ExprKind::TupleLit(
                items
                    .iter()
                    .map(|item| rename_expr_with_params(item, binding, fields, param_locals))
                    .collect::<Result<Vec<_>, _>>()?,
            ),
        },
        ExprKind::ObjectLit { fields: entries } => Expr {
            kind: ExprKind::ObjectLit {
                fields: entries
                    .iter()
                    .map(|entry| {
                        Ok(crate::source::ast::ObjectField {
                            key: entry.key.clone(),
                            value: rename_expr_with_params(
                                &entry.value,
                                binding,
                                fields,
                                param_locals,
                            )?,
                            span: entry.span,
                        })
                    })
                    .collect::<Result<Vec<_>, Vec<Diagnostic>>>()?,
            },
            span: expr.span,
        },
        ExprKind::CtorNamed {
            ty,
            args,
            fields: entries,
        } => Expr {
            span: expr.span,
            kind: ExprKind::CtorNamed {
                ty: ty.clone(),
                args: args.clone(),
                fields: entries
                    .iter()
                    .map(|entry| {
                        Ok(super::ast::NamedCtorField {
                            name: entry.name.clone(),
                            span: entry.span,
                            value: rename_expr_with_params(
                                &entry.value,
                                binding,
                                fields,
                                param_locals,
                            )?,
                        })
                    })
                    .collect::<Result<Vec<_>, Vec<Diagnostic>>>()?,
            },
        },
        // PLAN-981（D-981-AGE-F32-SURFACE）：类型化数值字面量（`0.5`/`1.5f32`/
        // `1i64`——浮点字面量恒为此形）原样透传。此前落 `_` 分支被当作"未接线
        // 表达式形"拒，于是 f32 模型初值与 f32 运算的右操作数都进不来；共享
        // resolver 已按 `ty` 给出真实类型，本层不猜也不降级。
        ExprKind::TypedLit { .. } => expr.clone(),
        // PLAN-980：widget DSL 的  引用（投影为 Field{base: Var("self")}）
        // = model 字段引用——与裸 Var 同一重命名通道；PLAN-981 PARAMS-B：
        // `.field` **不**走形参遮蔽（形参只遮蔽裸标识符）。
        ExprKind::Field { base, name } if matches!(base.kind, ExprKind::Var(ref v) if v.name == "self") =>
        {
            match fields.iter().find(|f| f.name == name.name) {
                Some(f) => match binding {
                    FieldBinding::Local(inst) | FieldBinding::WidgetLocal { inst, .. } => Expr {
                        span: expr.span,
                        kind: ExprKind::Var(Ident {
                            name: local_name(inst, &f.name),
                            span: name.span,
                        }),
                    },
                    FieldBinding::StateFn(inst) => Expr {
                        span: expr.span,
                        kind: ExprKind::Call {
                            callee: Ident {
                                name: state_fn_name(inst, &f.name),
                                span: name.span,
                            },
                            args: Vec::new(),
                        },
                    },
                    FieldBinding::StateFnAt { .. } => {
                        binding.package_field(f, name.span, expr.span)?
                    }
                    FieldBinding::GlobalCell => Expr {
                        span: expr.span,
                        kind: ExprKind::Call {
                            callee: Ident {
                                name: format!("module.global.get:{}", event_cell_name(&f.name)),
                                span: name.span,
                            },
                            args: Vec::new(),
                        },
                    },
                },
                None => binding
                    .computed_read(name, expr.span)
                    .or_else(|| binding.widget_input(name, expr.span))
                    .or_else(|| {
                        // PLAN-110：仅当 `.x` 不是 model/computed/input 字段时才查视图循环/局部绑定
                        // （保持 PLAN-981 PARAMS-B：`.field` 不被同名 `var` 局部遮蔽；支持 017 视图循环 `.c.id`）。
                        param_locals
                            .iter()
                            .rev()
                            .find(|(p, _, _)| *p == name.name)
                            .map(|(_, local, _)| Expr {
                                span: expr.span,
                                kind: ExprKind::Var(Ident {
                                    name: local.clone(),
                                    span: name.span,
                                }),
                            })
                    })
                    .unwrap_or_else(|| expr.clone()),
            }
        }
        // PLAN-981（G2，2026-11-18 裁定）：**rename 通用基座**——任意基座的
        // 字段读（`q.start_overlap` / `q.point_x`…）：基座递归走同一通道
        //（hook-local/形参/model 字段各按其规则重命名），字段读形状原样保留；
        // 字段存在性/名义 record 类型由共享 verify 裁定，本层不猜。此前该形状
        // 落 `_` 分支被"未接线表达式形"拒，于是端口 record 的 getter 读不进来。
        ExprKind::Field { base, name } => Expr {
            span: expr.span,
            kind: ExprKind::Field {
                base: Box::new(rename_expr_with_params(
                    base,
                    binding,
                    fields,
                    param_locals,
                )?),
                name: name.clone(),
            },
        },
        // PLAN-980： 等一元形——操作数按同一通道重命名。
        ExprKind::Unary { op, operand } => Expr {
            span: expr.span,
            kind: ExprKind::Unary {
                op: *op,
                operand: Box::new(rename_expr_with_params(
                    operand,
                    binding,
                    fields,
                    param_locals,
                )?),
            },
        },
        // PLAN-981（IF-981-PARAMS-B）：裸标识符——形参先于 model 字段
        //（param 与字段同拼写时 param 胜出；未命中两者的保持原样交共享
        // verify 报未绑定名，本层不猜）。
        ExprKind::Var(id) => {
            if let Some((_, local, _)) = param_locals.iter().rev().find(|(p, _, _)| *p == id.name) {
                return Ok(Expr {
                    span: expr.span,
                    kind: ExprKind::Var(Ident {
                        name: local.clone(),
                        span: id.span,
                    }),
                });
            }
            match fields.iter().find(|f| f.name == id.name) {
                Some(f) => match binding {
                    FieldBinding::Local(inst) | FieldBinding::WidgetLocal { inst, .. } => Expr {
                        span: expr.span,
                        kind: ExprKind::Var(Ident {
                            name: local_name(inst, &f.name),
                            span: id.span,
                        }),
                    },
                    FieldBinding::StateFn(inst) => Expr {
                        span: expr.span,
                        kind: ExprKind::Call {
                            callee: Ident {
                                name: state_fn_name(inst, &f.name),
                                span: id.span,
                            },
                            args: Vec::new(),
                        },
                    },
                    FieldBinding::StateFnAt { .. } => {
                        binding.package_field(f, id.span, expr.span)?
                    }
                    FieldBinding::GlobalCell => Expr {
                        span: expr.span,
                        kind: ExprKind::Call {
                            callee: Ident {
                                name: format!("module.global.get:{}", event_cell_name(&f.name)),
                                span: id.span,
                            },
                            args: Vec::new(),
                        },
                    },
                },
                None => binding
                    .computed_read(id, expr.span)
                    .unwrap_or_else(|| expr.clone()),
            }
        }
        ExprKind::Binary { op, lhs, rhs } => Expr {
            span: expr.span,
            kind: ExprKind::Binary {
                op: *op,
                lhs: Box::new(rename_expr_with_params(lhs, binding, fields, param_locals)?),
                rhs: Box::new(rename_expr_with_params(rhs, binding, fields, param_locals)?),
            },
        },
        ExprKind::Index { base, index } => Expr {
            span: expr.span,
            kind: ExprKind::Index {
                base: Box::new(rename_expr_with_params(
                    base,
                    binding,
                    fields,
                    param_locals,
                )?),
                index: Box::new(rename_expr_with_params(
                    index,
                    binding,
                    fields,
                    param_locals,
                )?),
            },
        },
        ExprKind::IsExpr { scrutinee, arms }
            if arms.iter().all(|arm| {
                matches!(
                    (&arm.pat, &arm.body, &arm.guard),
                    (MatchPattern::BoolLit(_), AggArmBody::Expr(_), None)
                )
            }) =>
        {
            Expr {
                span: expr.span,
                kind: ExprKind::IsExpr {
                    scrutinee: Box::new(rename_expr_with_params(
                        scrutinee,
                        binding,
                        fields,
                        param_locals,
                    )?),
                    arms: arms
                        .iter()
                        .map(|arm| {
                            let AggArmBody::Expr(value) = &arm.body else {
                                unreachable!("a selector arm is a value")
                            };
                            Ok(AggMatchArm {
                                pat: arm.pat.clone(),
                                body: AggArmBody::Expr(rename_expr_with_params(
                                    value,
                                    binding,
                                    fields,
                                    param_locals,
                                )?),
                                guard: None,
                                span: arm.span,
                            })
                        })
                        .collect::<Result<Vec<_>, Vec<Diagnostic>>>()?,
                },
            }
        }
        ExprKind::Call { callee, args } => Expr {
            span: expr.span,
            kind: ExprKind::Call {
                callee: callee.clone(),
                args: args
                    .iter()
                    .map(|a| rename_arg(a, binding, fields, param_locals))
                    .collect::<Result<Vec<_>, Vec<Diagnostic>>>()?,
            },
        },
        ExprKind::Method { recv, name, args } => Expr {
            span: expr.span,
            kind: ExprKind::Method {
                recv: Box::new(rename_expr_with_params(
                    recv,
                    binding,
                    fields,
                    param_locals,
                )?),
                name: name.clone(),
                args: args
                    .iter()
                    .map(|a| rename_arg(a, binding, fields, param_locals))
                    .collect::<Result<Vec<_>, Vec<Diagnostic>>>()?,
            },
        },
        // PLAN-981（G2）：命名空间接收者的服务调用（`query2d.sweep(…)`——
        // 投影为 MethodCall）：接收者/实参按同一通道重命名，调用形状原样
        // 交共享 resolver 定型（gfx 服务表 AgeGfx 车道）。此前落 `_` 分支被
        // "未接线表达式形"拒，hook-local 一次求值的自然写法进不来。
        ExprKind::MethodCall {
            recv,
            name,
            args,
            instance,
        } => Expr {
            span: expr.span,
            kind: ExprKind::MethodCall {
                instance: instance.clone(),
                recv: Box::new(rename_expr_with_params(
                    recv,
                    binding,
                    fields,
                    param_locals,
                )?),
                name: name.clone(),
                args: args
                    .iter()
                    .map(|a| rename_arg(a, binding, fields, param_locals))
                    .collect::<Result<Vec<_>, Vec<Diagnostic>>>()?,
            },
        },
        // PLAN-105 T-02：泛型类型接收位（`List<int>.new()` 的 `List<int>`）——
        // 类型不是值，原样透传（类型实参由共享 resolver 校验）。
        ExprKind::If {
            cond,
            then,
            else_chain,
            els,
            ..
        } => Expr {
            span: expr.span,
            kind: ExprKind::If {
                cond: Box::new(rename_expr_with_params(
                    cond,
                    binding,
                    fields,
                    param_locals,
                )?),
                then: Box::new(rename_expr_with_params(
                    then,
                    binding,
                    fields,
                    param_locals,
                )?),
                else_chain: else_chain
                    .iter()
                    .map(|(c, t)| {
                        Ok((
                            rename_expr_with_params(c, binding, fields, param_locals)?,
                            Box::new(rename_expr_with_params(t, binding, fields, param_locals)?),
                        ))
                    })
                    .collect::<Result<Vec<_>, Vec<Diagnostic>>>()?,
                els: els
                    .as_ref()
                    .map(|e| {
                        rename_expr_with_params(e, binding, fields, param_locals).map(Box::new)
                    })
                    .transpose()?,
                span: expr.span,
            },
        },
        // PLAN-1134（T-02）：`~T` 的显式等待位——表达式形状原样透传，内部
        // 调用/实参走同一重命名通道（await 本身不改变绑定）。
        ExprKind::Await(inner) => Expr {
            span: expr.span,
            kind: ExprKind::Await(Box::new(rename_expr_with_params(
                inner,
                binding,
                fields,
                param_locals,
            )?)),
        },
        _ => {
            return Err(vec![text_diag(
                "source.age.component-unsupported",
                "this expression shape is not wired in the component scenario slice yet",
                expr.span,
            )])
        }
    })
}
fn rename_arg(
    arg: &crate::source::ast::Arg,
    binding: FieldBinding,
    fields: &[ComponentField],
    param_locals: &[(String, String, Span)],
) -> Result<crate::source::ast::Arg, Vec<Diagnostic>> {
    use crate::source::ast::Arg;
    Ok(match arg {
        Arg::Pos(e) => Arg::Pos(rename_expr_with_params(e, binding, fields, param_locals)?),
        Arg::MovePos(e) => Arg::MovePos(rename_expr_with_params(e, binding, fields, param_locals)?),
        Arg::Named { name, value, span } => Arg::Named {
            name: name.clone(),
            value: rename_expr_with_params(value, binding, fields, param_locals)?,
            span: *span,
        },
    })
}
/// Reading an existing local or a record field into an owned model field
/// copies the text. Explicit moves and newly produced values keep their
/// authored ownership semantics.
fn wrap_owned_transfer(value: Expr, field: &ComponentField) -> Expr {
    if matches!(&value.kind, ExprKind::ArrayLit(items) if items.is_empty()) {
        let span = value.span;
        if let Some(TypeRef::Generic { name, args }) = model_list_type(field) {
            return Expr {
                span,
                kind: ExprKind::MethodCall {
                    recv: Box::new(Expr {
                        span,
                        kind: ExprKind::GenericType { name, args },
                    }),
                    name: Ident {
                        name: "new".to_string(),
                        span,
                    },
                    args: Vec::new(),
                    instance: None,
                },
            };
        }
    }
    if field_type(field) == Some(TypeWord::StrOwned) {
        return clone_if_place(value);
    }
    value
}

/// PLAN-105 T-02（U03 真语料 016）：owned `str` 赋值——右手若是**位置表达式**
/// （变量/字段/下标读），HIR 侧需要显式 `.clone()`（否则触发
/// `verify.ownership-required: assignment … implicitly transfers`）；字面量/构造
/// 调用/显示表达式本身即 owned，不动。
fn clone_if_place(value: Expr) -> Expr {
    if matches!(
        value.kind,
        ExprKind::Var(_) | ExprKind::Field { .. } | ExprKind::Index { .. }
    ) {
        let name_span = value.span;
        let span = value.span;
        return Expr {
            span,
            kind: ExprKind::Method {
                recv: Box::new(value),
                name: Ident {
                    name: "clone".to_string(),
                    span: name_span,
                },
                args: Vec::new(),
            },
        };
    }
    value
}

fn clone_handler_value(value: Expr, name_span: Span) -> Expr {
    Expr {
        span: value.span,
        kind: ExprKind::Method {
            recv: Box::new(value),
            name: Ident {
                name: "clone".into(),
                span: name_span,
            },
            args: Vec::new(),
        },
    }
}

fn model_text_element(
    value: &Expr,
    fields: &[ComponentField],
    scope: &[(String, String, Span)],
) -> bool {
    let ExprKind::Index { base, .. } = &value.kind else {
        return false;
    };
    let name = match &base.kind {
        ExprKind::Field { base, name } if matches!(&base.kind, ExprKind::Var(id) if id.name == "self") => {
            name
        }
        ExprKind::Var(id) if !scope.iter().any(|(name, _, _)| *name == id.name) => id,
        _ => return false,
    };
    fields
        .iter()
        .find(|field| field.name == name.name)
        .and_then(model_list_type)
        .is_some_and(|ty| {
            matches!(ty, TypeRef::Generic { args, .. }
            if matches!(args.as_slice(), [TypeAnn {
                kind: TypeRef::Builtin(TypeWord::Str | TypeWord::StrOwned), ..
            }]))
        })
}

/// 场景：单个实例的局部状态 + 定向 ops（驱动、状态函数与文本函数共用形状）。
/// PLAN-980 STATE：`overrides` 命中的字段以初值字面量替换源内 init（源不变）。
pub(crate) fn instance_stmts(
    inst: usize,
    node_index: usize,
    node: &ComponentNode,
    scenario: &ComponentScenario,
    overrides: &std::collections::HashMap<String, InitialValue>,
    package_lists: bool,
) -> Result<Vec<Stmt>, Vec<Diagnostic>> {
    let mut stmts = Vec::new();
    let binding = FieldBinding::local(inst, node, package_lists);
    for f in &node.fields {
        // 轮 49 契约：不支持的类型在**类型 token** 处具名拒绝。必须在 init 的
        // 表达式脱糖之前判——980 STATE 的 init 形状诊断会先命中（同样的
        // `source.age.component-unsupported`，但定位在初值字面量上）。
        let ty = model_type(f, package_lists)?;
        let init = match overrides.get(&f.name) {
            Some(v) => initial_literal(v, f.span),
            None => rename_model_init(f, &ty, binding, &node.fields)?,
        };
        // 列表字段的数组初值：空数组 → `List<T>.new()`；非空数组 → `List<T>.new()`
        // + 逐元素 `push`（数组字面量只允许出现在 let/var 初值位，不能做实参）。
        let mut pushes: Vec<Expr> = Vec::new();
        let init = match (&ty.kind, &init.kind) {
            (TypeRef::Generic { name, args }, ExprKind::ArrayLit(elems))
                if name.name == "List"
                    && (f.ty.starts_with('[') || f.ty.trim() == "List")
                    && !args.is_empty() =>
            {
                if elems.is_empty() {
                    list_new_from_array(init, &args[0])
                } else {
                    let mut elem_ty = args[0].clone();
                    // 文本元素在 collections 域按 owned `Str` 承载（借用 `str`
                    // 的整元素是视图，不能从列表读成值）。
                    if matches!(elem_ty.kind, TypeRef::Builtin(TypeWord::Str)) {
                        elem_ty.kind = TypeRef::Builtin(TypeWord::StrOwned);
                    }
                    pushes = elems.clone();
                    list_new_from_array(
                        Expr {
                            span: init.span,
                            kind: ExprKind::ArrayLit(Vec::new()),
                        },
                        &elem_ty,
                    )
                }
            }
            _ => init,
        };
        stmts.push(Stmt::Let {
            kw: f.span,
            name: Ident {
                name: local_name(inst, &f.name),
                span: f.span,
            },
            ann: Some(ty),
            mutable: true,
            value: init,
            span: f.span,
        });
        for p in pushes {
            stmts.push(Stmt::ExprStmt {
                value: Expr {
                    span: f.span,
                    kind: ExprKind::MethodCall {
                        recv: Box::new(Expr {
                            span: f.span,
                            kind: ExprKind::Var(Ident {
                                name: local_name(inst, &f.name),
                                span: f.span,
                            }),
                        }),
                        name: Ident {
                            name: "push".to_string(),
                            span: f.span,
                        },
                        args: vec![crate::source::ast::Arg::Pos(p)],
                        instance: None,
                    },
                },
                span: f.span,
            });
        }
    }
    for (seq, op) in scenario.ops.iter().enumerate() {
        // PLAN-981 B-W1（组件级调度）：`ForNode` 限定只在本 node 上重放；
        // 未包裹的 op 沿用对每个组件重放的旧语义。派发/绑定判定用内层 op。
        if let Some(want) = op.node_scope() {
            if want != node_index {
                continue;
            }
        }
        let op = op.inner();
        if op.instance() != inst {
            continue;
        }
        let msg = op.msg();
        let handler = node.handlers.iter().find(|h| h.msg == msg).ok_or_else(|| {
            vec![text_diag(
                "source.age.component-event",
                format!(
                    "no `on {msg}` handler is declared; a directed event must name a declared \
                     handler"
                ),
                node.span,
            )]
        })?;
        // PLAN-980 WEB #6o：外部名体（调用/let/if）具名拒——零效果 fail-
        // closed（a2ts.foreign-unsupported 域合同；部分重放=错状态值，禁）。
        if handler.body_foreign {
            return Err(vec![text_diag(
                "source.age.component-unsupported",
                format!(
                    "handler `{}` carries a body outside the checked script domain                      (calls/lets/control flow); a directed event must not run a partial body",
                    msg
                ),
                handler.span,
            )]);
        }
        // PLAN-980 WEB #6p：通道调用=宿主通知效应——场景重放车道无宿主，
        // 零效果具名拒（fail-closed；WEB lane 在 ops 构建侧排除通道
        // handler，此类体走检查函数道发射，不经此处）。
        if !handler.channel_calls.is_empty() {
            return Err(vec![text_diag(
                "source.age.component-unsupported",
                format!(
                    "handler `{}` carries a host-channel call ({}); the scenario replay lane has no \
                     host, so a directed event must not drop the notification",
                    msg,
                    handler
                        .channel_calls
                        .iter()
                        .map(|c| c.channel.as_str())
                        .collect::<Vec<_>>()
                        .join(", ")
                ),
                handler.span,
            )]);
        }
        // PLAN-981（IF-981-EVENT-PAYLOAD-B）：arity/载荷类型域在**效果前**拒。
        // `Send` 恒为空载荷——向声明了载荷槽的变体 `Send` 是 arity 域错误，
        // 不能丢参后跑常量体（A 期的具名 unsupported 由此被真实语义取代）。
        let (_, payload_tys) = check_event_dispatch(node, op)?;
        // PLAN-981（IF-981-PARAMS-B）：实参在声明作用域求值**一次**（一个
        // `let`），按位置绑定到卫生局部名；handler 体里对该形参的引用改名到
        // 同一局部。载荷槽类型来自声明拼写（共享类型表），let 的类型注解让
        // 唯一 verify 在原 span 报错 type/未绑定名。
        let args: &[Expr] = match op {
            ScenarioOp::SendArgs { args, .. } => args,
            ScenarioOp::Send { .. } | ScenarioOp::Tick { .. } | ScenarioOp::ForNode { .. } => &[],
        };
        let anchor = node
            .messages
            .iter()
            .find(|v| v.name == msg)
            .map(|v| v.span)
            .unwrap_or(handler.span);
        let mut param_locals: Vec<(String, String, Span)> = Vec::new();
        for (pos, ((param, p_span), ty)) in
            handler.params.iter().zip(payload_tys.iter()).enumerate()
        {
            let local = arg_local_name(inst, seq, pos);
            let Some(arg) = args.get(pos) else {
                // check_event_dispatch 已保证 arity 一致；这是不可达的纵深防御。
                return Err(vec![text_diag(
                    "source.age.component-event",
                    format!(
                        "message `{msg}` dispatch is missing payload value #{pos} for \
                         parameter `{param}`"
                    ),
                    anchor,
                )]);
            };
            let bound = rename_expr(arg, binding, &node.fields)?;
            stmts.push(Stmt::Let {
                kw: anchor,
                name: Ident {
                    name: local.clone(),
                    span: *p_span,
                },
                ann: Some(ty.clone()),
                mutable: false,
                value: bound,
                span: anchor,
            });
            param_locals.push((param.clone(), local, *p_span));
        }
        // PLAN-981（G2）：**完整语句面**重放（赋值 + hook-local `let` + `if/else`）
        // ——与检查函数（handler_check_fn）共用同一条脱糖，无第二求值器；
        // 分支快照/遮蔽语义见 `hook_stmts_lower`。赋值目标字段存在性在
        // 声明级（check_handler_bindings）已核，这里的同判定是发射侧防御。
        // PLAN-117（round-28）：重放道的 view-data **按需读物化**——与本轮
        // behavior_check_fn 同律；读改写产物 `__age_s_0_*` 的绑定（场景道
        // 的读改写在 compile_component_scenario_full 已跑，重放体同树）。
        let vd_reads = handler_reads_view_data(&handler.stmts, &node.view_data);
        for (vd_i, vd) in node.view_data.iter().enumerate() {
            if !vd_reads[vd_i] {
                continue;
            }
            if let Some(init) = view_data_init_expr(&vd.literal) {
                stmts.push(Stmt::Let {
                    kw: vd.span,
                    name: Ident {
                        name: local_name(inst, &vd.name),
                        span: vd.span,
                    },
                    ann: None,
                    mutable: false,
                    value: init,
                    span: vd.span,
                });
            }
        }
        hook_handler_lower(
            binding,
            seq,
            node,
            &handler.stmts,
            &param_locals,
            &mut stmts,
            &mut HandlerLocals::default(),
        )?;
    }
    // 场景重放同样需要把**再有赋值**的 hook 局部翻成可变（与检查函数同律：
    // 共享 verify 的 `verify.immutable-write` 拒绝 `let` 再赋值）。
    if !package_lists {
        let mut targets = Vec::new();
        collect_assign_target_names(&stmts, &mut targets);
        mark_lets_mutable(&mut stmts, &targets);
    }
    Ok(stmts)
}

/// R64-4：包内**多 node 同名字段**的消歧名——node 0 保持旧拼写（A2R 冻结的
/// `__age_state_0_count` 不变），其余 node 带节点下标。
pub fn state_fn_name_at(node: usize, inst: usize, field: &str) -> String {
    if node == 0 {
        state_fn_name(inst, field)
    } else {
        format!("__age_state_n{node}_{inst}_{field}")
    }
}

pub(crate) fn state_fn_name(inst: usize, field: &str) -> String {
    format!("__age_state_{inst}_{field}")
}

/// 字段标识符的绑定方式：实例局部（驱动内）或状态函数调用（文本求值函数内）。
#[derive(Clone, Copy)]
pub(crate) enum FieldBinding<'a> {
    Local(usize),
    WidgetLocal {
        inst: usize,
        properties: &'a [ComponentParam],
    },
    StateFn(usize),
    /// R64-4：包内第 `node` 个组件的实例 `inst` 状态函数。
    StateFnAt {
        node: usize,
        inst: usize,
        members: &'a [ComponentMemberRow],
        properties: &'a [ComponentParam],
        model: Option<&'a Ident>,
    },
    /// PLAN-1106 T-02：增量事件程序的全局 cell 读——字段引用改写为
    /// `module.global.get:<cell>()` 调用（写入由统一的 cell 提交语句承担，
    /// 不经该绑定）。cell 名见 [`event_cell_name`]。
    GlobalCell,
}

impl<'a> FieldBinding<'a> {
    fn local(inst: usize, node: &'a ComponentNode, package: bool) -> Self {
        let properties = super::age_package::widget_value_params(node);
        if package && !properties.is_empty() {
            Self::WidgetLocal { inst, properties }
        } else {
            Self::Local(inst)
        }
    }

    pub(crate) fn state_at(index: usize, inst: usize, node: &'a ComponentNode) -> Self {
        Self::StateFnAt {
            node: index,
            inst,
            members: &node.members,
            properties: super::age_package::widget_value_params(node),
            model: None,
        }
    }

    pub(crate) fn runtime_at(index: usize, node: &'a ComponentNode, model: &'a Ident) -> Self {
        Self::StateFnAt {
            node: index,
            inst: 0,
            members: &node.members,
            properties: super::age_package::widget_value_params(node),
            model: Some(model),
        }
    }

    fn package_field(
        self,
        field: &ComponentField,
        name_span: Span,
        span: Span,
    ) -> Result<Expr, Vec<Diagnostic>> {
        let Self::StateFnAt {
            node, inst, model, ..
        } = self
        else {
            unreachable!()
        };
        if let Some(model) = model {
            return Ok(widget_model_field(
                model,
                &field.name,
                span,
                name_span,
                field_type(field) == Some(TypeWord::StrOwned),
            ));
        }
        // PLAN-116（U05 030 真语料）：**动态**列表 `[]T` 有具名访问器（包前门按
        // 与内建类型同一个 `__age_state_*` 名字通道发，返回列表本身），故视图
        // 循环可直接观察；定长数组 `[N]T` 无访问器，保持具名拒。
        let ty_text = field.ty.trim_start();
        if ty_text.starts_with('[') && !ty_text.starts_with("[]") {
            return Err(vec![text_diag(
                "source.age.component-unsupported",
                format!(
                    "package view cannot observe bracket list model field `{}`",
                    field.name
                ),
                name_span,
            )]);
        }
        Ok(Expr {
            span,
            kind: ExprKind::Call {
                callee: Ident {
                    name: state_fn_name_at(node, inst, &field.name),
                    span: name_span,
                },
                args: self.widget_args(span),
            },
        })
    }

    fn widget_properties(self) -> &'a [ComponentParam] {
        match self {
            Self::WidgetLocal { properties, .. } | Self::StateFnAt { properties, .. } => properties,
            _ => &[],
        }
    }

    fn widget_input(self, name: &Ident, span: Span) -> Option<Expr> {
        let property = self
            .widget_properties()
            .iter()
            .find(|p| p.name == name.name)?;
        let ty = super::age_package::widget_prop_type(property)?;
        Some(widget_input_expr(property, &ty, span))
    }

    pub(crate) fn widget_args(self, span: Span) -> Vec<Arg> {
        self.widget_properties()
            .iter()
            .filter_map(|property| {
                let ty = super::age_package::widget_prop_type(property)?;
                let value = widget_input_expr(property, &ty, span);
                Some(if ty.kind == TypeRef::Builtin(TypeWord::StrOwned) {
                    Arg::MovePos(value)
                } else {
                    Arg::Pos(value)
                })
            })
            .collect()
    }

    fn computed_read(self, name: &Ident, span: Span) -> Option<Expr> {
        let Self::StateFnAt {
            node,
            inst,
            members,
            model,
            ..
        } = self
        else {
            return None;
        };
        members
            .iter()
            .any(|member| {
                member.role == "computed" && member.name == name.name && member.value.is_some()
            })
            .then(|| {
                let mut args = self.widget_args(span);
                let symbol = if let Some(model) = model {
                    args.push(Arg::Pos(Expr {
                        span,
                        kind: ExprKind::Var(model.clone()),
                    }));
                    super::age_package::runtime_computed_name(node, &name.name)
                } else {
                    super::age_package::computed_fn_name_at(node, inst, &name.name)
                };
                Expr {
                    span,
                    kind: ExprKind::Call {
                        callee: Ident {
                            name: symbol,
                            span: name.span,
                        },
                        args,
                    },
                }
            })
    }
}

pub(crate) fn widget_model_field(
    model: &Ident,
    field: &str,
    span: Span,
    name_span: Span,
    clone_text: bool,
) -> Expr {
    let read = Expr {
        span,
        kind: ExprKind::Field {
            base: Box::new(Expr {
                span,
                kind: ExprKind::Var(model.clone()),
            }),
            name: Ident {
                name: field.into(),
                span: name_span,
            },
        },
    };
    if clone_text {
        Expr {
            span,
            kind: ExprKind::Method {
                recv: Box::new(read),
                name: Ident {
                    name: "clone".into(),
                    span,
                },
                args: Vec::new(),
            },
        }
    } else {
        read
    }
}

fn widget_input_expr(property: &ComponentParam, ty: &TypeAnn, span: Span) -> Expr {
    let value = Expr {
        span,
        kind: ExprKind::Var(Ident {
            name: super::age_package::widget_input_name(&property.name),
            span,
        }),
    };
    if ty.kind == TypeRef::Builtin(TypeWord::StrOwned) {
        Expr {
            span,
            kind: ExprKind::Method {
                recv: Box::new(value),
                name: Ident {
                    name: "clone".into(),
                    span,
                },
                args: Vec::new(),
            },
        }
    } else {
        value
    }
}
/// 脱糖生成的保留名族（值求值 / 状态函数 / 驱动 / 载荷实参局部 / handler
/// 检查函数 / view 内联 lambda 值函数）——用户顶层名不得占用（review-B1：
/// `__age_hv_` 补入，具名拒而不是落到重复符号的通用诊断；#6k：`__age_vl_`
/// 同族补入；PLAN-981 G2：`__age_hl_` hook-local 卫生局部同族补入；
/// PLAN-1106 T-02：`__age_ev_` 事件面族同补）。
const COMPONENT_RESERVED_NAMES: [&str; 8] = [
    AGE_COMPONENT_HIDDEN_PREFIX,
    "__age_state_",
    "__age_drive",
    "__age_a_",
    "__age_hv_",
    "__age_vl_",
    "__age_hl_",
    "__age_ev_",
];

/// 隐藏求值前缀与用户顶层名的具名冲突（两个前门共用，review F6/N6）。
fn hidden_name_conflict(items: &[Item]) -> Option<Diagnostic> {
    for item in items {
        let user = match item {
            Item::Fn(f) => Some(&f.name),
            Item::Type(t) => Some(&t.name),
            Item::Enum(e) => Some(&e.name),
            Item::Const(c) => Some(&c.name),
            Item::Store(s) => Some(&s.name),
            Item::Task(t) => Some(&t.name),
            Item::Node(n) => Some(&n.name),
            Item::ExternType(et) => Some(&et.name),
            Item::UseRs(_) => None,
            Item::UsePy(_) => None,
        };
        if let Some(u) = user {
            for reserved in COMPONENT_RESERVED_NAMES {
                if u.name.contains(reserved) {
                    return Some(text_diag(
                        "source.age.hidden-name",
                        format!(
                            "`{}` contains `{reserved}` which is reserved for component \
                             desugaring (value evaluation / state functions / driver)",
                            u.name
                        ),
                        u.span,
                    ));
                }
            }
        }
    }
    None
}
/// 初值（props 种子）先验：覆盖每个实例、字段存在、类型匹配、int 在 i32 域内、
/// 单实例内不重复。全部具名拒（不静默丢行），span 取字段自身。
fn validate_initials(
    initials: Option<&ComponentInitials>,
    node: &ComponentNode,
    instances: usize,
) -> Result<Vec<std::collections::HashMap<String, InitialValue>>, Vec<Diagnostic>> {
    let empty = vec![std::collections::HashMap::new(); instances];
    let Some(initials) = initials else {
        return Ok(empty);
    };
    if initials.per_instance.len() != instances {
        return Err(vec![text_diag(
            "source.age.component-scenario",
            format!(
                "initials must cover every scenario instance one-for-one; scenario declares {} \
                 instance(s) but initials carry {}",
                instances,
                initials.per_instance.len()
            ),
            node.span,
        )]);
    }
    let mut maps = Vec::new();
    for per in &initials.per_instance {
        let mut map = std::collections::HashMap::new();
        for (name, value) in per {
            let f = node.fields.iter().find(|f| &f.name == name);
            let Some(f) = f else {
                return Err(vec![text_diag(
                    "source.age.component-unknown-field",
                    format!("no model field named `{name}` to seed"),
                    node.span,
                )]);
            };
            let ty_ok = match (&value, field_type(f)) {
                (InitialValue::Int(v), Some(TypeWord::I32)) => {
                    if *v < i32::MIN as i64 || *v > i32::MAX as i64 {
                        return Err(vec![text_diag(
                            "source.age.component-unsupported",
                            format!(
                                "initial for `{name}` is `int` and must stay in i32 range; got {v}"
                            ),
                            f.ty_span,
                        )]);
                    }
                    true
                }
                (InitialValue::Int(_), Some(TypeWord::I64)) => true,
                (InitialValue::Bool(_), Some(TypeWord::Bool)) => true,
                (InitialValue::Str(_), Some(TypeWord::StrOwned)) => true,
                // PLAN-981（D-981-F32-CONSUMER-WINDOW）：f32 字段的种子只接受
                // Float（`Int` 不隐式转 f32——与语言面"混宽不提升"同一纪律）。
                (InitialValue::Float(_), Some(TypeWord::Float)) => true,
                // PLAN-131 T-18：f64 种子只进 `double`/`f64` 字段；f32 与 f64
                // 互不隐式转换（混宽照旧是具名宽不符）。
                (InitialValue::Double(_), Some(TypeWord::Double)) => true,
                _ => false,
            };
            if !ty_ok {
                return Err(vec![text_diag(
                    "source.age.component-unsupported",
                    format!(
                        "initial for field `{}` must be `{}` (field type); the carried value \
                         does not match",
                        f.name, f.ty
                    ),
                    f.ty_span,
                )]);
            }
            if map.insert(name.clone(), value.clone()).is_some() {
                return Err(vec![text_diag(
                    "source.age.component-duplicate",
                    format!("duplicate initial for model field `{name}` in one instance"),
                    f.span,
                )]);
            }
        }
        maps.push(map);
    }
    Ok(maps)
}

/// 初值 → 脱糖字面量（span 落在字段上，诊断可回源）。
fn initial_literal(v: &InitialValue, span: Span) -> Expr {
    let kind = match v {
        InitialValue::Int(i) => ExprKind::IntLit(*i as i32),
        InitialValue::Bool(b) => ExprKind::BoolLit(*b),
        InitialValue::Str(s) => ExprKind::StrLit(s.clone()),
        // f32 种子按位进脱糖字面量，避免任何十进制往返。
        InitialValue::Float(f) => ExprKind::TypedLit {
            ty: TypeWord::Float,
            bits: f.to_bits() as u64,
        },
        // PLAN-131 T-18：f64 种子同样按位进字面量。
        InitialValue::Double(f) => ExprKind::TypedLit {
            ty: TypeWord::Double,
            bits: f.to_bits(),
        },
    };
    Expr { span, kind }
}

/// 模型字段类型 → Auto 内建类型（本切片：int/i32/bool/str/f32）。
/// PLAN-105 T-02（U03 真语料 013/015）：模型字段的**完整类型注解**——列表字段
/// `[]T` / `[N]T` 映射为 `List<T>`（collections 域），其余回落内建/记录类型。
/// 列表元素为记录名时要求该记录已在模块类型表（prep 内联 `type` 声明）。
/// PLAN-105 T-02（U03 真语料 012）：列表初始值规范化——`[]` / 数组字面量在
/// 列表类型位包成 `List<T>.new()`（共享 resolver 要求空字面量带元素类型）。
fn list_new_from_array(value: Expr, elem: &TypeAnn) -> Expr {
    let span = value.span;
    // 仅**空**字面量需要包成 `List<T>.new()`（非空字面量自带元素类型，且
    // 数组字面量在组件面只允许出现在 let/var 初值位）。
    let empty = matches!(&value.kind, ExprKind::ArrayLit(e) if e.is_empty());
    if !empty {
        return value;
    }
    let recv = Expr {
        span,
        kind: ExprKind::GenericType {
            name: Ident {
                name: "List".to_string(),
                span,
            },
            args: vec![elem.clone()],
        },
    };
    let args = Vec::new();
    Expr {
        span,
        kind: ExprKind::MethodCall {
            recv: Box::new(recv),
            name: Ident {
                name: "new".to_string(),
                span,
            },
            instance: None,
            args,
        },
    }
}
pub fn field_ann(f: &ComponentField) -> Option<TypeAnn> {
    if let Some(ann) = &f.collection_type {
        if matches!(&ann.kind, TypeRef::Optional(_))
            || matches!(&ann.kind, TypeRef::Record(id) if id.name == "dynamic")
            || matches!(&ann.kind, TypeRef::Generic { name, args } if (name.name == "Option" && args.len() == 1) || ((name.name == super::sched_desugar::ACTOR_PAYLOAD_TYPE || name.name == super::resolve::INFERRED_OBJECT_TYPE) && args.is_empty()))
        {
            return Some(ann.clone());
        }
    }
    let ty = f.ty.trim();
    // PLAN-1348: `[N]T` keeps its length. The field is a fixed-length array
    // (`VT::Array`), never a list — the initializer, every event write and
    // the restored model must all carry exactly `N` elements.
    let fixed_len = ty.strip_prefix('[').and_then(|rest| {
        let (head, tail) = rest.split_once(']')?;
        (!head.is_empty() && head.chars().all(|c| c.is_ascii_digit()))
            .then(|| (head.parse::<u32>().unwrap_or(u32::MAX), tail))
    });
    let elem = ty.strip_prefix("[]").or_else(|| {
        // `[N]T` 定长数组：取 `]` 之后的元素类型。
        ty.strip_prefix('[')
            .and_then(|rest| rest.find(']').map(|i| &rest[i + 1..]))
    });
    if let Some(elem) = elem {
        let elem = elem.trim();
        let inner = match elem {
            "int" | "i32" => TypeAnn {
                kind: TypeRef::Builtin(TypeWord::I32),
                span: f.ty_span,
            },
            "i64" => TypeAnn {
                kind: TypeRef::Builtin(TypeWord::I64),
                span: f.ty_span,
            },
            "bool" => TypeAnn {
                kind: TypeRef::Builtin(TypeWord::Bool),
                span: f.ty_span,
            },
            "str" | "Str" => TypeAnn {
                kind: TypeRef::Builtin(TypeWord::StrOwned),
                span: f.ty_span,
            },
            "f32" | "float" => TypeAnn {
                kind: TypeRef::Builtin(TypeWord::Float),
                span: f.ty_span,
            },
            name if !name.is_empty() => TypeAnn {
                kind: TypeRef::Record(Ident {
                    name: name.to_string(),
                    span: f.ty_span,
                }),
                span: f.ty_span,
            },
            _ => return None,
        };
        if let Some((len, _)) = fixed_len {
            return Some(TypeAnn {
                kind: TypeRef::FixedArr {
                    len,
                    elem: Box::new(inner),
                },
                span: f.ty_span,
            });
        }
        return Some(TypeAnn {
            kind: TypeRef::Generic {
                name: Ident {
                    name: "List".to_string(),
                    span: f.ty_span,
                },
                args: vec![inner],
            },
            span: f.ty_span,
        });
    }
    let Some(word) = field_type(f) else {
        // PLAN-111：必填记录字段（023 的 `var me User = User { … }）。类型名是
        // 包内声明的记录，与可选记录 `?T` 同一值域，只是不空。
        let name = f.ty.trim();
        return is_record_name(name).then(|| TypeAnn {
            kind: TypeRef::Record(Ident {
                name: name.to_string(),
                span: f.ty_span,
            }),
            span: f.ty_span,
        });
    };
    Some(TypeAnn {
        kind: TypeRef::Builtin(word),
        span: f.ty_span,
    })
}

/// A bare type name that can only be a record declared in the package.
fn is_record_name(name: &str) -> bool {
    let mut bytes = name.bytes();
    bytes
        .next()
        .is_some_and(|byte| byte.is_ascii_alphabetic() || byte == b'_')
        && bytes.all(|byte| byte.is_ascii_alphanumeric() || byte == b'_')
}

pub fn field_type(f: &ComponentField) -> Option<TypeWord> {
    match f.ty.as_str() {
        "int" | "i32" => Some(TypeWord::I32),
        "i64" => Some(TypeWord::I64),
        "bool" => Some(TypeWord::Bool),
        // PLAN-980：传统 widget 工程的 str 状态字段（002 形）。状态函数按
        // Str 返回；驱动观测仍限 int 字段（打包编码不变）。
        "str" | "Str" => Some(TypeWord::StrOwned),
        // PLAN-981（D-981-AGE-F32-SURFACE）：f32 状态字段（UI058 位置/速度）。
        // 组件面 `f32` 是普通 ident、包面是关键字 token——两条投影路径都归到
        // 同一 `Float`（f32）宽度，**不做**隐式提升/`float`→f64 分化。
        "f32" | "float" => Some(TypeWord::Float),
        // PLAN-131 T-18（用户裁定）：`double`/`f64` 状态字段。f64 与 f32 同属
        // 浮点族但不做隐式降级：状态函数按 F64 返回，窄读回走
        // `ComponentFieldValue::F64`（按位比较，-0.0 可判别）。
        "f64" | "double" => Some(TypeWord::Double),
        _ => None,
    }
}

/// The legacy AGE package list spelling covers the tree's owned string IDs.
fn text_list_args(span: Span) -> Vec<TypeAnn> {
    vec![TypeAnn {
        kind: TypeRef::Builtin(TypeWord::StrOwned),
        span,
    }]
}

/// PLAN-1097 T-03f（D-1097-16 构造层）：`List<T>` 泛型拼写的元素注解。
///
/// 组件面的模型字段有三种列表拼写：`[]T` / `[N]T`（`field_ann` 认识）、
/// 裸 `List`（`model_list_type` 归 `List<Str>`）、以及 **`List<T>`**——
/// 最后一种此前三个分支都不认，字段因此不被当作列表：初值保持推断出的
/// `List<Object>`，与全局 cell 声明的 `List<TreeNode>` 撞在 `mir.clone-type`。
///
/// 元素位沿用 `field_ann` 的同一映射（标量 → builtin，其余合法类型名 →
/// record），不新开一条注解语义。
fn list_generic_ann(field: &ComponentField) -> Option<TypeRef> {
    let span = field.ty_span;
    let rest = field.ty.trim().strip_prefix("List<")?;
    let elem = rest.strip_suffix('>')?.trim();
    if elem.is_empty() {
        return None;
    }
    let inner = match elem {
        "int" | "i32" => TypeWord::I32,
        "i64" => TypeWord::I64,
        "bool" => TypeWord::Bool,
        "str" | "Str" => TypeWord::StrOwned,
        "f32" | "float" => TypeWord::Float,
        "f64" | "double" => TypeWord::Double,
        name => {
            // 其余必须是包内声明的 record 名；不猜别的（`List<dyn>` 已有
            // 裸 `List` 拼写承担）。
            if !is_record_name(name) {
                return None;
            }
            return Some(TypeRef::Generic {
                name: Ident {
                    name: "List".to_string(),
                    span,
                },
                args: vec![TypeAnn {
                    kind: TypeRef::Record(Ident {
                        name: name.to_string(),
                        span,
                    }),
                    span,
                }],
            });
        }
    };
    Some(TypeRef::Generic {
        name: Ident {
            name: "List".to_string(),
            span,
        },
        args: vec![TypeAnn {
            kind: TypeRef::Builtin(inner),
            span,
        }],
    })
}

fn model_list_type(field: &ComponentField) -> Option<TypeRef> {
    let span = field.ty_span;
    if field.ty == "List" && field.collection_type.is_none() {
        return Some(TypeRef::Generic {
            name: Ident {
                name: "List".into(),
                span,
            },
            args: text_list_args(span),
        });
    }
    let ann = field.collection_type.as_ref()?;
    match &ann.kind {
        TypeRef::Record(name) if name.name == "List" => Some(ann.kind.clone()),
        TypeRef::Generic { name, args } if name.name == "List" && args.len() == 1 => {
            Some(ann.kind.clone())
        }
        _ => None,
    }
}

fn bare_object_rows(field: &ComponentField) -> bool {
    field.collection_type.is_none()
        && matches!(field.ty.trim(), "List" | "list")
        && matches!(&field.init.kind, ExprKind::ArrayLit(items)
            if !items.is_empty()
                && items.iter().all(|it| matches!(it.kind, ExprKind::ObjectLit { .. })))
}

pub(crate) fn model_type(
    field: &ComponentField,
    package_lists: bool,
) -> Result<TypeAnn, Vec<Diagnostic>> {
    let span = field.ty_span;
    // The package Store projection uses `[]` for untyped mutable lists.
    // Legacy package text lists also keep the dynamic element type used for
    // values from JSON. Other declarations still use their element annotation.
    // D-1167-08: the dynamic rule is for an UNTYPED mutable list (a bare
    // `[]`/`List` whose element type the store projection leaves open). A
    // list with an explicit element annotation (`List<Todo>`) keeps it even
    // when its initializer is empty — otherwise the store's record list
    // degrades to `List<dyn>` on the root.
    // A bare List initialized with object rows cannot take the legacy
    // scalar text default. Keep the dynamic list annotation for the
    // package Store projection, including nested arrays inside a row.
    let package_dynamic_list = package_lists
        && field.collection_type.is_none()
        && (matches!(
            field.ty.trim().strip_prefix("[]").map(str::trim),
            Some("" | "str" | "Str")
        ) || matches!(field.ty.trim(), "List" | "list"))
        && (matches!(&field.init.kind, ExprKind::ArrayLit(items) if items.is_empty())
            || bare_object_rows(field));
    let kind = field_type(field)
        .map(TypeRef::Builtin)
        .or_else(|| {
            package_dynamic_list.then(|| {
                TypeRef::Record(Ident {
                    name: "List".to_string(),
                    span,
                })
            })
        })
        .or_else(|| {
            (package_lists || field.ty.trim() == "List")
                .then(|| model_list_type(field))
                .flatten()
        })
        // PLAN-1097 T-03f（D-1097-16 构造层）: the `List<T>` generic spelling
        // with an explicit element annotation (treeview's
        // `var tvNodes List<TreeNode> = [ … ]`). Neither `field_type` (scalars
        // only) nor `model_list_type` (bare `List` / `collection_type`) covers
        // it, so the field fell through to `field_ann` → `None` → the field was
        // not treated as a list at all and its initializer kept the inferred
        // `List<Object>` type, which the global cell's declared
        // `List<TreeNode>` then rejected as `mir.clone-type`.
        .or_else(|| list_generic_ann(field))
        .or_else(|| field_ann(field).map(|ty| ty.kind))
        .ok_or_else(|| {
            vec![text_diag(
                "source.age.component-unsupported",
                format!(
                    "`model` field `{}` has type `{}`, which this slice cannot hold yet",
                    field.name, field.ty
                ),
                span,
            )]
        })?;
    Ok(TypeAnn { kind, span })
}

// ---------------------------------------------------------------------------
// PLAN-1106 T-02：组件面的**增量事件程序**（可保留执行形态）
// ---------------------------------------------------------------------------

/// PLAN-1106 T-02：一个 `node` 的增量事件程序描述——字段 cell、init/seed、
/// 每 handler 的单事件入口与文本叶求值函数，全部经同一共享前门与唯一 verify。
#[derive(Debug)]
pub struct ComponentEventProgram {
    /// 唯一 verify 后的受检模块（一次编译，会话侧共享；不再按事件重编）。
    pub checked: crate::verify::CheckedModule,
    /// 字段（名, 类型拼写）按声明序——与 cell 名一一对应。
    pub fields: Vec<(String, String)>,
    /// 每 handler 的单事件入口（`module.global.get/set` 语义）。
    pub handlers: Vec<ComponentEventHandlerOut>,
    /// 文本叶求值函数（`emit_texts=true` 时按叶声明序；纯读 cell）。
    pub text_def_ids: Vec<String>,
    pub scene_values: Vec<super::age_package::EventSceneValue>,
    pub batch_values: Vec<super::age_package::EventBatchValue>,
    /// `d___age_ev_init`：写声明初值（每会话代次一次）。
    pub init_def_id: String,
    /// `d___age_ev_seed`：按字段全量覆盖（props 种子；形参=字段声明序）。
    pub seed_def_id: String,
    /// 字段 → 全局 cell 名（声明序；MIR globals 名与之对应）。
    pub cell_names: Vec<String>,
    /// 文本叶数（描述面；求值函数是否发射由 `emit_texts` 决定）。
    pub text_leaf_count: usize,
    /// PLAN-131 T-20：字段 → 是否列表字段（与 `fields`/`cell_names` 同序）。
    /// 列表字段有 cell 但不是可观测状态，seed 也不带它的形参。
    pub list_fields: Vec<bool>,
    /// PLAN-131 T-20：载荷不可绑定而缺席的 handler（消息名, 具名原因）。
    pub absent_handlers: Vec<(String, String)>,
    /// PLAN-131 T-20：本程序编译所用的源 profile（ lowering 按它选降落入口：
    /// Auto profile 的已检模块属 closures-superset 家族域，owned 面不收）。
    pub hir_profile: SourceProfile,
}

/// PLAN-1106 T-02：单事件入口的描述面。
#[derive(Debug)]
pub struct ComponentEventHandlerOut {
    pub msg: String,
    /// 载荷类型拼写（按形参位序；空 = unit 消息）。
    pub payload: Vec<String>,
    pub fn_name: String,
    pub def_id: String,
}

/// PLAN-1106 T-02：事件程序的字段 cell 名（`__age_ev_g_<field>`）。
pub fn event_cell_name(field: &str) -> String {
    format!("__age_ev_g_{field}")
}

/// handler 内的字段局部名（与场景车道同一 `local_name` 实例 0 形）。
fn event_field_local(field: &str) -> String {
    local_name(0, field)
}

/// `let <bind> = module.global.set:<cell>(<value>)`（提交语句）。
/// PLAN-117（round-22）：view-data 字段**读物化**——handler 体内
/// `.vd_field` 读 = view_data 初值字面量的常量物化。惰性字面量本身是合法
/// 表达式语法（列表/记录字面量），借 `parse_program_items` 铸一个壳 fn
/// 提取其体表达式。
pub(crate) fn view_data_init_expr(literal: &str) -> Option<Expr> {
    // PLAN-117（round-26 修正）：AGE 组件 profile 的 fn 头**必须带返回类型
    // 注解**（无注解 = parse 期具名拒）——铸壳 fn 此前裸 `fn` 头，全部
    // view-data 初值物化静默走 PARSE-FAIL（None）臂，读改写产物悬空在
    // 「no local named __age_s_*」。壳补 `-> int` 注解 + 尾部 return；仅取
    // Let 值，返回语句不影响提取。
    // PLAN-1190 (026): object-row list literals (`[{ id: 1, col1: "..." }]`)
    // need the domain front door so `{ k: v }` parses as `ObjectLit`; the
    // domain entry admits the AGE component profile only (AgePackage is the
    // merge-stage profile and trips its debug assertion).
    let src = format!("fn __age_vd_cast() int {{ let __v = {literal}; return 0 }}");
    let items = parse_program_items(&src).ok().or_else(|| {
        let desugared = desugar_widget_src(&src).ok()?;
        match parse_domain_whole_module(
            &desugared,
            SourceProfile::AgeComponent,
            FrontBudget::WORK_OWNED_64MIB,
        ) {
            FrontOutcome::Ok(ok) => Some(ok.program.items),
            _ => None,
        }
    })?;
    let body = items.iter().find_map(|item| match item {
        Item::Fn(f) if f.name.name == "__age_vd_cast" => Some(&f.body),
        _ => None,
    })?;
    body.stmts.iter().find_map(|st| match st {
        Stmt::Let { value, .. } => Some(value.clone()),
        _ => None,
    })
}

fn event_stmt_collections(st: &ComponentStmt, vd: &[ComponentViewDataField]) -> bool {
    match st {
        ComponentStmt::Assign(a) => {
            if !a.bare && vd.iter().any(|f| f.name == a.field) {
                return false;
            }
            needs_collections_face_expr(&a.rhs)
        }
        ComponentStmt::Call { call, .. }
        | ComponentStmt::Let { value: call, .. }
        | ComponentStmt::Effect { value: call, .. }
        | ComponentStmt::Focus { target: call, .. }
        | ComponentStmt::Navigate {
            destination: Some(call),
            ..
        }
        | ComponentStmt::AssignLocal { value: call, .. } => needs_collections_face_expr(call),
        ComponentStmt::Send { args, .. } => args.iter().any(needs_collections_face_expr),
        ComponentStmt::If {
            cond, then, els, ..
        } => {
            needs_collections_face_expr(cond)
                || then.iter().any(|s| event_stmt_collections(s, vd))
                || els
                    .as_ref()
                    .is_some_and(|e| e.iter().any(|s| event_stmt_collections(s, vd)))
        }
        ComponentStmt::For { iter, body, .. }
        | ComponentStmt::While {
            cond: iter, body, ..
        } => {
            needs_collections_face_expr(iter) || body.iter().any(|s| event_stmt_collections(s, vd))
        }
        ComponentStmt::Try { body, catch, .. } => {
            body.iter().any(|s| event_stmt_collections(s, vd))
                || catch.iter().any(|s| event_stmt_collections(s, vd))
        }
        ComponentStmt::Return {
            value: Some(value), ..
        } => needs_collections_face_expr(value),
        ComponentStmt::Navigate {
            destination: None, ..
        }
        | ComponentStmt::Return { value: None, .. }
        | ComponentStmt::Break { .. }
        | ComponentStmt::Continue { .. } => false,
    }
}

/// PLAN-117（round-26）：handler 体是否**读**某 view-data 字段（`self.<name>`
/// 形）——物化按需（未被读的字段不发 Let；纯写/零读 handler 保持文本域文档）。
pub(super) fn handler_reads_view_data(
    stmts: &[ComponentStmt],
    vd: &[ComponentViewDataField],
) -> Vec<bool> {
    fn expr_reads(e: &Expr, vd: &[ComponentViewDataField], hits: &mut Vec<bool>) {
        // 读改写后的形态（Var(local_name(0, name))）先判——本检查在改写后跑。
        if let ExprKind::Var(v) = &e.kind {
            if let Some(i) = vd.iter().position(|f| v.name == local_name(0, &f.name)) {
                hits[i] = true;
            }
            return;
        }
        if let ExprKind::Field { base, name } = &e.kind {
            if matches!(base.kind, ExprKind::Var(ref v) if v.name == "self") {
                if let Some(i) = vd.iter().position(|f| f.name == name.name) {
                    hits[i] = true;
                }
                return;
            }
            expr_reads(base, vd, hits);
            return;
        }
        match &e.kind {
            ExprKind::ArrayLit(items) => items.iter().for_each(|it| expr_reads(it, vd, hits)),
            ExprKind::ObjectLit { fields } => {
                fields.iter().for_each(|f| expr_reads(&f.value, vd, hits))
            }
            ExprKind::Binary { lhs, rhs, .. } => {
                expr_reads(lhs, vd, hits);
                expr_reads(rhs, vd, hits);
            }
            ExprKind::Unary { operand, .. } => expr_reads(operand, vd, hits),
            ExprKind::Index { base, index } => {
                expr_reads(base, vd, hits);
                expr_reads(index, vd, hits);
            }
            ExprKind::Method { recv, args, .. } | ExprKind::MethodCall { recv, args, .. } => {
                expr_reads(recv, vd, hits);
                args.iter().for_each(|a| match a {
                    super::ast::Arg::Pos(x) | super::ast::Arg::MovePos(x) => {
                        expr_reads(x, vd, hits)
                    }
                    super::ast::Arg::Named { value, .. } => expr_reads(value, vd, hits),
                });
            }
            ExprKind::Call { args, .. } => args.iter().for_each(|a| match a {
                super::ast::Arg::Pos(x) | super::ast::Arg::MovePos(x) => expr_reads(x, vd, hits),
                super::ast::Arg::Named { value, .. } => expr_reads(value, vd, hits),
            }),
            ExprKind::Await(x) | ExprKind::Go(x) | ExprKind::TextDisplay(x) => {
                expr_reads(x, vd, hits)
            }
            _ => {}
        }
    }
    fn stmt_reads(stmts: &[ComponentStmt], vd: &[ComponentViewDataField], hits: &mut Vec<bool>) {
        for st in stmts {
            match st {
                ComponentStmt::Assign(a) => expr_reads(&a.rhs, vd, hits),
                ComponentStmt::Let { value, .. } | ComponentStmt::AssignLocal { value, .. } => {
                    expr_reads(value, vd, hits)
                }
                ComponentStmt::Call { call, .. } | ComponentStmt::Effect { value: call, .. } => {
                    expr_reads(call, vd, hits)
                }
                ComponentStmt::Focus { target, .. }
                | ComponentStmt::Navigate {
                    destination: Some(target),
                    ..
                } => expr_reads(target, vd, hits),
                ComponentStmt::Send { args, .. } => {
                    args.iter().for_each(|a| expr_reads(a, vd, hits))
                }
                ComponentStmt::If {
                    cond, then, els, ..
                } => {
                    expr_reads(cond, vd, hits);
                    stmt_reads(then, vd, hits);
                    if let Some(e) = els {
                        stmt_reads(e, vd, hits);
                    }
                }
                ComponentStmt::For { iter, body, .. }
                | ComponentStmt::While {
                    cond: iter, body, ..
                } => {
                    expr_reads(iter, vd, hits);
                    stmt_reads(body, vd, hits);
                }
                ComponentStmt::Try { body, catch, .. } => {
                    stmt_reads(body, vd, hits);
                    stmt_reads(catch, vd, hits);
                }
                ComponentStmt::Return {
                    value: Some(value), ..
                } => expr_reads(value, vd, hits),
                ComponentStmt::Navigate {
                    destination: None, ..
                }
                | ComponentStmt::Return { value: None, .. }
                | ComponentStmt::Break { .. }
                | ComponentStmt::Continue { .. } => {}
            }
        }
    }
    let mut hits = vec![false; vd.len()];
    stmt_reads(stmts, vd, &mut hits);
    hits
}

/// PLAN-117：handler 体语句树里的 view-data 读改写——`Field{Var(self), name}`
/// 且 name ∈ view_data → `Var(local_name(0, name))`（与 fn 入口的物化 Let
/// 对应；写侧既有 PLAN-106 收据跳过不变）。
/// [`rewrite_view_data_reads`] 的包面变体（PLAN-1153，026 真语料）。
///
/// 包面此前完全不跑这条改写，handler 里对 view-data 的任何读都留下未绑定的
/// `self`。PLAN-105 冻结了两条待定面：**迭代**（`for r in .xs`）和**下标**
/// （`.xs[i]`）必须具名拒绝——本变体只改其它位置的读（调用实参、赋值右值、
/// 方法接收者），这两处保持原样。
/// PLAN-1190 (W2 026): promote untyped `view_data` list fields (`name = [...]`)
/// that are mutated in handlers (`.xs = ...`, `.xs.push(...)`) or hold
/// object-row literals iterated in handlers (`for r in .xs`) into real mutable
/// `List` (`List<Dyn>`) model fields so state mutation, iteration, and read-back
/// share one authoritative state-root cell. Read-only scalar view-data lists
/// (such as `p1153`'s `var rows = [1, 2]`) remain in `view_data`.
pub(super) fn materialize_mutable_view_data_lists(
    node: &mut ComponentNode,
    extra_usage: Option<(&std::collections::BTreeSet<String>, &std::collections::BTreeSet<String>)>,
) {
    use super::ast::ExprKind;
    if node.view_data.is_empty() {
        return;
    }
    let mut mutated: std::collections::HashSet<String> = std::collections::HashSet::new();
    let mut iterated: std::collections::HashSet<String> = std::collections::HashSet::new();
    if let Some((extra_mutated, _)) = extra_usage {
        for field in extra_mutated {
            mutated.insert(field.clone());
        }
    }
    fn self_field_name(expr: &Expr) -> Option<&str> {
        let ExprKind::Field { base, name } = &expr.kind else {
            return None;
        };
        if matches!(&base.kind, ExprKind::Var(v) if v.name == "self") {
            Some(name.name.as_str())
        } else {
            None
        }
    }
    fn scan_stmts(
        stmts: &[ComponentStmt],
        mutated: &mut std::collections::HashSet<String>,
        iterated: &mut std::collections::HashSet<String>,
    ) {
        for stmt in stmts {
            match stmt {
                ComponentStmt::Assign(a) => {
                    if !a.bare {
                        mutated.insert(a.field.clone());
                    }
                }
                ComponentStmt::Call { call, .. } | ComponentStmt::Effect { value: call, .. } => {
                    if let ExprKind::Method { recv, name, .. } = &call.kind {
                        if matches!(
                            name.name.as_str(),
                            "push" | "pop" | "clear" | "remove" | "insert" | "set"
                        ) {
                            if let Some(field) = self_field_name(recv) {
                                mutated.insert(field.to_string());
                            }
                        }
                    }
                }
                ComponentStmt::For { iter, body, .. } => {
                    if let Some(field) = self_field_name(iter) {
                        iterated.insert(field.to_string());
                    }
                    scan_stmts(body, mutated, iterated);
                }
                ComponentStmt::If { then, els, .. } => {
                    scan_stmts(then, mutated, iterated);
                    if let Some(e) = els {
                        scan_stmts(e, mutated, iterated);
                    }
                }
                ComponentStmt::While { body, .. } => scan_stmts(body, mutated, iterated),
                ComponentStmt::Try { body, catch, .. } => {
                    scan_stmts(body, mutated, iterated);
                    scan_stmts(catch, mutated, iterated);
                }
                _ => {}
            }
        }
    }
    for handler in &node.handlers {
        scan_stmts(&handler.stmts, &mut mutated, &mut iterated);
    }
    let mut read_by_handler = vec![false; node.view_data.len()];
    for handler in &node.handlers {
        for (slot, used) in read_by_handler
            .iter_mut()
            .zip(handler_reads_view_data(&handler.stmts, &node.view_data))
        {
            *slot |= used;
        }
    }
    if let Some((_, extra_used)) = extra_usage {
        for (slot, vd) in node.view_data.iter().enumerate() {
            if extra_used.contains(&vd.name) {
                read_by_handler[slot] = true;
            }
        }
    }
    let old_vd = std::mem::take(&mut node.view_data);
    let mut kept_vd = Vec::with_capacity(old_vd.len());
    for (vd, is_read) in old_vd.into_iter().zip(read_by_handler) {
        let already_field = node.fields.iter().any(|f| f.name == vd.name);
        let is_empty_list = vd
            .literal
            .chars()
            .filter(|ch| !ch.is_whitespace())
            .eq("[]".chars());
        let init_opt = if already_field {
            None
        } else if is_empty_list {
            Some(Expr {
                kind: ExprKind::ArrayLit(Vec::new()),
                span: vd.span,
            })
        } else {
            view_data_init_expr(&vd.literal)
        };
        let promote = match init_opt.as_ref().map(|e| &e.kind) {
            Some(ExprKind::ArrayLit(elems)) => {
                mutated.contains(&vd.name)
                    || ((iterated.contains(&vd.name) || is_read)
                        && !elems.is_empty()
                        && elems
                            .iter()
                            .all(|e| matches!(e.kind, ExprKind::ObjectLit { .. })))
            }
            _ => false,
        };
        if promote {
            if let Some(init) = init_opt {
                let imported_store_fields: std::collections::HashSet<&str> = node
                    .imported_stores
                    .iter()
                    .flat_map(|store| store.fields.iter().map(String::as_str))
                    .collect();
                let new_field = ComponentField {
                    name: vd.name,
                    ty: "List".to_string(),
                    ty_span: vd.span,
                    collection_type: Some(TypeAnn {
                        kind: TypeRef::Record(Ident {
                            name: "List".to_string(),
                            span: vd.span,
                        }),
                        span: vd.span,
                    }),
                    init,
                    mutable: true,
                    span: vd.span,
                };
                // Match `admit_typed_model_data`'s `span.start` ordering for the widget's
                // own fields while keeping inlined store fields at the end.
                let insert_at = node
                    .fields
                    .iter()
                    .position(|f| {
                        imported_store_fields.contains(f.name.as_str())
                            || f.span.start > new_field.span.start
                    })
                    .unwrap_or(node.fields.len());
                node.fields.insert(insert_at, new_field);
                continue;
            }
        }
        kept_vd.push(vd);
    }
    node.view_data = kept_vd;
}

pub(super) fn rewrite_package_handler_view_data_reads(node: &mut ComponentNode) {
    let vd = std::mem::take(&mut node.view_data);
    for handler in &mut node.handlers {
        rewrite_view_data_reads_in(&mut handler.stmts, &vd, true);
    }
    node.view_data = vd;
}

/// PLAN-1166 T-06: the first `self.<vd>` reference inside `expr` that names a
/// view-data binding the model does not declare (a computed binding, not a
/// list literal the event lane can materialize).
fn computed_view_data_leaf(expr: &Expr, node: &ComponentNode) -> Option<String> {
    use super::ast::ExprKind;
    fn walk(e: &Expr, node: &ComponentNode, out: &mut Option<String>) {
        if out.is_some() {
            return;
        }
        match &e.kind {
            ExprKind::Field { base, name } => {
                if matches!(base.kind, ExprKind::Var(ref v) if v.name == "self")
                    && node.view_data.iter().any(|vd| vd.name == name.name)
                    && !node.fields.iter().any(|f| f.name == name.name)
                {
                    *out = Some(name.name.clone());
                    return;
                }
                walk(base, node, out);
            }
            ExprKind::Call { args, .. } | ExprKind::ConstCall { args, .. } => {
                for arg in args {
                    match arg {
                        super::ast::Arg::Pos(v)
                        | super::ast::Arg::MovePos(v)
                        | super::ast::Arg::Named { value: v, .. } => walk(v, node, out),
                    }
                }
            }
            ExprKind::Method { recv, args, .. } => {
                walk(recv, node, out);
                for arg in args {
                    match arg {
                        super::ast::Arg::Pos(v)
                        | super::ast::Arg::MovePos(v)
                        | super::ast::Arg::Named { value: v, .. } => walk(v, node, out),
                    }
                }
            }
            ExprKind::Binary { lhs, rhs, .. } => {
                walk(lhs, node, out);
                walk(rhs, node, out);
            }
            ExprKind::Unary { operand, .. }
            | ExprKind::Await(operand)
            | ExprKind::Go(operand) => walk(operand, node, out),
            ExprKind::TextDisplay(inner) => walk(inner, node, out),
            _ => {}
        }
    }
    let mut out = None;
    walk(expr, node, &mut out);
    out
}

fn rewrite_view_data_reads(stmts: &mut [ComponentStmt], vd: &[ComponentViewDataField]) {
    rewrite_view_data_reads_in(stmts, vd, false)
}

fn rewrite_view_data_reads_in(
    stmts: &mut [ComponentStmt],
    vd: &[ComponentViewDataField],
    pending_surfaces: bool,
) {
    use super::ast::ExprKind;
    fn rewrite_expr(e: &mut Expr, vd: &[ComponentViewDataField], pending_surfaces: bool) {
        if let ExprKind::Field { base, name } = &mut e.kind {
            if matches!(base.kind, ExprKind::Var(ref v) if v.name == "self")
                && vd.iter().any(|f| f.name == name.name)
            {
                e.kind = ExprKind::Var(Ident {
                    name: local_name(0, &name.name),
                    span: name.span,
                });
                return;
            }
            rewrite_expr(base, vd, pending_surfaces);
            return;
        }
        // 递归容器。
        match &mut e.kind {
            ExprKind::ArrayLit(items) => {
                for it in items {
                    rewrite_expr(it, vd, pending_surfaces);
                }
            }
            ExprKind::ObjectLit { fields } => {
                for f in fields.iter_mut() {
                    rewrite_expr(&mut f.value, vd, pending_surfaces);
                }
            }
            ExprKind::Binary { lhs, rhs, .. } => {
                rewrite_expr(lhs, vd, pending_surfaces);
                rewrite_expr(rhs, vd, pending_surfaces);
            }
            ExprKind::Unary { operand, .. } => rewrite_expr(operand, vd, pending_surfaces),
            ExprKind::Index { base, index } => {
                // PLAN-1206（A23 `031-paint`: `if .palette[k] == .cur`）：包面
                // handler 对只读 `view_data` 列表的下标读同样改写到物化局部；
                // `for r in .rows` 迭代仍保持待定面拒绝。
                let _ = pending_surfaces;
                rewrite_expr(base, vd, pending_surfaces);
                rewrite_expr(index, vd, pending_surfaces);
            }
            ExprKind::Field { base, name } => {
                rewrite_expr(base, vd, pending_surfaces);
                let _ = name;
            }
            ExprKind::Method { recv, args, .. } | ExprKind::MethodCall { recv, args, .. } => {
                rewrite_expr(recv, vd, pending_surfaces);
                for a in args.iter_mut() {
                    match a {
                        super::ast::Arg::Pos(x) | super::ast::Arg::MovePos(x) => {
                            rewrite_expr(x, vd, pending_surfaces)
                        }
                        super::ast::Arg::Named { value, .. } => {
                            rewrite_expr(value, vd, pending_surfaces)
                        }
                    }
                }
            }
            ExprKind::Call { callee: _, args } => {
                for a in args.iter_mut() {
                    match a {
                        super::ast::Arg::Pos(x) | super::ast::Arg::MovePos(x) => {
                            rewrite_expr(x, vd, pending_surfaces)
                        }
                        super::ast::Arg::Named { value, .. } => {
                            rewrite_expr(value, vd, pending_surfaces)
                        }
                    }
                }
            }
            ExprKind::Await(x) | ExprKind::Go(x) => rewrite_expr(x, vd, pending_surfaces),
            _ => {}
        }
    }
    fn rewrite_stmts(
        stmts: &mut [ComponentStmt],
        vd: &[ComponentViewDataField],
        pending_surfaces: bool,
    ) {
        for st in stmts.iter_mut() {
            match st {
                ComponentStmt::Assign(a) => rewrite_expr(&mut a.rhs, vd, pending_surfaces),
                ComponentStmt::Let { value, .. } | ComponentStmt::AssignLocal { value, .. } => {
                    rewrite_expr(value, vd, pending_surfaces)
                }
                ComponentStmt::Call { call, .. } | ComponentStmt::Effect { value: call, .. } => {
                    rewrite_expr(call, vd, pending_surfaces)
                }
                ComponentStmt::Focus { target, .. }
                | ComponentStmt::Navigate {
                    destination: Some(target),
                    ..
                } => rewrite_expr(target, vd, pending_surfaces),
                ComponentStmt::Send { args, .. } => {
                    for a in args.iter_mut() {
                        rewrite_expr(a, vd, pending_surfaces);
                    }
                }
                ComponentStmt::If {
                    cond, then, els, ..
                } => {
                    rewrite_expr(cond, vd, pending_surfaces);
                    rewrite_stmts(then, vd, pending_surfaces);
                    if let Some(e) = els {
                        rewrite_stmts(e, vd, pending_surfaces);
                    }
                }
                ComponentStmt::While { cond, body, .. } => {
                    rewrite_expr(cond, vd, pending_surfaces);
                    rewrite_stmts(body, vd, pending_surfaces);
                }
                // 包面：`for r in .xs` 是待定面，迭代式保持原样（循环体照改）。
                ComponentStmt::For { iter, body, .. } => {
                    if !pending_surfaces {
                        rewrite_expr(iter, vd, pending_surfaces);
                    }
                    rewrite_stmts(body, vd, pending_surfaces);
                }
                ComponentStmt::Try { body, catch, .. } => {
                    rewrite_stmts(body, vd, pending_surfaces);
                    rewrite_stmts(catch, vd, pending_surfaces);
                }
                ComponentStmt::Return {
                    value: Some(value), ..
                } => rewrite_expr(value, vd, pending_surfaces),
                ComponentStmt::Navigate {
                    destination: None, ..
                }
                | ComponentStmt::Return { value: None, .. }
                | ComponentStmt::Break { .. }
                | ComponentStmt::Continue { .. } => {}
            }
        }
    }
    rewrite_stmts(stmts, vd, pending_surfaces);
}

#[derive(Default)]
struct EventLocalRefs {
    used: std::collections::HashSet<String>,
    assigned: std::collections::HashSet<String>,
}

impl EventLocalRefs {
    fn insert(&mut self, name: String) {
        self.assigned.insert(name.clone());
        self.used.insert(name);
    }
}

/// Exhaustively collects identifier names referenced by `stmts` (conservative:
/// includes shadowed names and call callees so event handlers never miss a
/// touched model-field local).
fn collect_stmts_local_refs(stmts: &[Stmt], out: &mut EventLocalRefs) {
    for stmt in stmts {
        collect_stmt_local_refs(stmt, out);
    }
}

fn collect_arg_local_refs(arg: &crate::source::ast::Arg, out: &mut EventLocalRefs) {
    match arg {
        crate::source::ast::Arg::Pos(e)
        | crate::source::ast::Arg::MovePos(e)
        | crate::source::ast::Arg::Named { value: e, .. } => collect_expr_local_refs(e, out),
    }
}

fn collect_stmt_local_refs(stmt: &Stmt, out: &mut EventLocalRefs) {
    match stmt {
        Stmt::ExprStmt { value, .. } => collect_expr_local_refs(value, out),
        Stmt::Let { value, .. } => collect_expr_local_refs(value, out),
        Stmt::VarUninit { .. } => {}
        Stmt::Assign { target, value, .. } => {
            out.insert(target.base.name.clone());
            collect_expr_local_refs(value, out);
        }
        Stmt::IndexAssign(assign) => {
            out.insert(assign.base.name.clone());
            collect_expr_local_refs(&assign.index, out);
            collect_expr_local_refs(&assign.value, out);
        }
        Stmt::PlaceAssign(assign) => {
            out.insert(assign.base.name.clone());
            for step in &assign.steps {
                match step {
                    crate::source::ast::PlaceStep::Field(_) => {}
                    crate::source::ast::PlaceStep::Index(e) => collect_expr_local_refs(e, out),
                }
            }
            collect_expr_local_refs(&assign.value, out);
        }
        Stmt::LetDestruct { value, .. } => collect_expr_local_refs(value, out),
        Stmt::Hold { name, body, .. } => {
            out.insert(name.name.clone());
            collect_stmts_local_refs(&body.stmts, out);
        }
        Stmt::Return { value, .. } => collect_expr_local_refs(value, out),
        Stmt::If { cond, then, els, .. } => {
            collect_expr_local_refs(cond, out);
            collect_stmts_local_refs(&then.stmts, out);
            if let Some(els) = els {
                collect_stmts_local_refs(&els.stmts, out);
            }
        }
        Stmt::While { cond, body, .. } => {
            collect_expr_local_refs(cond, out);
            collect_stmts_local_refs(&body.stmts, out);
        }
        Stmt::Loop { body, .. } => collect_stmts_local_refs(&body.stmts, out),
        Stmt::Break { .. } | Stmt::Continue { .. } => {}
        Stmt::IsMatch { scrutinee, arms, .. } => {
            out.insert(scrutinee.name.clone());
            for arm in arms {
                collect_stmts_local_refs(&arm.body.stmts, out);
            }
        }
        Stmt::ForIn { iter, body, .. } => {
            collect_expr_local_refs(iter, out);
            collect_stmts_local_refs(&body.stmts, out);
        }
        Stmt::AggIsMatch { scrutinee, arms, .. } => {
            collect_expr_local_refs(scrutinee, out);
            for arm in arms {
                if let Some(guard) = &arm.guard {
                    collect_expr_local_refs(guard, out);
                }
                match &arm.body {
                    crate::source::ast::AggArmBody::Block(b) => {
                        collect_stmts_local_refs(&b.stmts, out);
                    }
                    crate::source::ast::AggArmBody::Expr(e) => {
                        collect_expr_local_refs(e, out);
                    }
                }
            }
        }
        Stmt::Try {
            body,
            catch,
            finally,
            ..
        } => {
            collect_stmts_local_refs(&body.stmts, out);
            if let Some(catch) = catch {
                collect_stmts_local_refs(&catch.body.stmts, out);
            }
            if let Some(finally) = finally {
                collect_stmts_local_refs(&finally.stmts, out);
            }
        }
        Stmt::With { expr, body, .. } => {
            collect_expr_local_refs(expr, out);
            collect_stmts_local_refs(&body.stmts, out);
        }
        Stmt::Yield { value, .. } => collect_expr_local_refs(value, out),
        Stmt::HashIf { then, els, .. } => {
            collect_stmts_local_refs(&then.stmts, out);
            if let Some(els) = els {
                collect_stmts_local_refs(&els.stmts, out);
            }
        }
        Stmt::HashFor { body, .. } => collect_stmts_local_refs(&body.stmts, out),
        Stmt::HashIs { arms, .. } => {
            for arm in arms {
                collect_stmts_local_refs(&arm.body.stmts, out);
            }
        }
        Stmt::NestedFn { item } => collect_stmts_local_refs(&item.body.stmts, out),
    }
}

fn collect_expr_local_refs(expr: &Expr, out: &mut EventLocalRefs) {
    match &expr.kind {
        ExprKind::IntLit(_)
        | ExprKind::TypedLit { .. }
        | ExprKind::BoolLit(_)
        | ExprKind::StrLit(_)
        | ExprKind::CharLit(_)
        | ExprKind::NilLit
        | ExprKind::TypeWordArg(_)
        | ExprKind::GenericType { .. } => {}
        ExprKind::Var(id) => {
            out.used.insert(id.name.clone());
        }
        ExprKind::ViewArg { name } | ExprKind::MutArg { name } => {
            out.insert(name.name.clone());
        }
        ExprKind::TupleLit(es) | ExprKind::ArrayLit(es) => {
            for e in es {
                collect_expr_local_refs(e, out);
            }
        }
        ExprKind::ArrayConditionalElem { cond, value } => {
            collect_expr_local_refs(cond, out);
            collect_expr_local_refs(value, out);
        }
        ExprKind::GridLit { rows, .. } => {
            for row in rows {
                for e in row {
                    collect_expr_local_refs(e, out);
                }
            }
        }
        ExprKind::Index { base, index } => {
            collect_expr_local_refs(base, out);
            collect_expr_local_refs(index, out);
        }
        ExprKind::PySlice { base, bounds } => {
            collect_expr_local_refs(base, out);
            for bound in bounds.iter().flatten() {
                collect_expr_local_refs(bound, out);
            }
        }
        ExprKind::ObjectLit { fields } => {
            for field in fields {
                collect_expr_local_refs(&field.value, out);
            }
        }
        ExprKind::TextDisplay(e)
        | ExprKind::Await(e)
        | ExprKind::Go(e)
        | ExprKind::HashExpr { expr: e }
        | ExprKind::Propagate { inner: e } => collect_expr_local_refs(e, out),
        ExprKind::Range { start, end, .. } => {
            collect_expr_local_refs(start, out);
            collect_expr_local_refs(end, out);
        }
        ExprKind::If {
            cond,
            then,
            else_chain,
            els,
            ..
        } => {
            collect_expr_local_refs(cond, out);
            collect_expr_local_refs(then, out);
            for (c, v) in else_chain {
                collect_expr_local_refs(c, out);
                collect_expr_local_refs(v, out);
            }
            if let Some(els) = els {
                collect_expr_local_refs(els, out);
            }
        }
        ExprKind::Method { recv, args, .. } | ExprKind::MethodCall { recv, args, .. } => {
            // Treat every method receiver as a potential write. Scalar
            // arguments to free functions can only be modified via MutArg.
            if let ExprKind::Var(id) = &recv.kind {
                out.assigned.insert(id.name.clone());
            }
            collect_expr_local_refs(recv, out);
            for arg in args {
                collect_arg_local_refs(arg, out);
            }
        }
        ExprKind::Call { callee, args } | ExprKind::ConstCall { callee, args, .. } => {
            out.insert(callee.name.clone());
            for arg in args {
                collect_arg_local_refs(arg, out);
            }
        }
        ExprKind::CallValue { callee, args } => {
            collect_expr_local_refs(callee, out);
            for arg in args {
                collect_arg_local_refs(arg, out);
            }
        }
        ExprKind::Binary { lhs, rhs, .. } => {
            collect_expr_local_refs(lhs, out);
            collect_expr_local_refs(rhs, out);
        }
        ExprKind::Unary { operand, .. } => collect_expr_local_refs(operand, out),
        ExprKind::CtorNamed { fields, .. } => {
            for field in fields {
                collect_expr_local_refs(&field.value, out);
            }
        }
        ExprKind::Field { base, .. } => collect_expr_local_refs(base, out),
        ExprKind::Closure { body, .. } => match body.as_ref() {
            crate::source::ast::ClosureBody::Expr(e) => collect_expr_local_refs(e, out),
            crate::source::ast::ClosureBody::Block(b) => collect_stmts_local_refs(&b.stmts, out),
        },
        ExprKind::UnwrapOr { inner, fallback } => {
            collect_expr_local_refs(inner, out);
            collect_expr_local_refs(fallback, out);
        }
        ExprKind::IsExpr { scrutinee, arms } => {
            collect_expr_local_refs(scrutinee, out);
            for arm in arms {
                if let Some(guard) = &arm.guard {
                    collect_expr_local_refs(guard, out);
                }
                match &arm.body {
                    crate::source::ast::AggArmBody::Block(b) => {
                        collect_stmts_local_refs(&b.stmts, out);
                    }
                    crate::source::ast::AggArmBody::Expr(e) => {
                        collect_expr_local_refs(e, out);
                    }
                }
            }
        }
    }
}

fn cell_set_stmt(bind: &str, field: &str, value: Expr, span: Span) -> Stmt {
    Stmt::Let {
        kw: span,
        name: Ident {
            name: bind.to_string(),
            span,
        },
        ann: None,
        mutable: false,
        value: Expr {
            span,
            kind: ExprKind::Call {
                callee: Ident {
                    name: format!("module.global.set:{}", event_cell_name(field)),
                    span,
                },
                args: vec![crate::source::ast::Arg::Pos(value)],
            },
        },
        span,
    }
}

/// `module.global.get:<cell>()`（纯读）。
fn cell_get_expr(field: &str, span: Span) -> Expr {
    Expr {
        span,
        kind: ExprKind::Call {
            callee: Ident {
                name: format!("module.global.get:{}", event_cell_name(field)),
                span,
            },
            args: Vec::new(),
        },
    }
}

/// PLAN-131 T-22：视图事件位上的**内联 lambda**（`oninput: () => { .f = … }`）在
/// 事件车道上的消息名前缀。序号 = 视图遍历序（主视图，然后命名视图按声明序）。
pub const VIEW_LAMBDA_MSG_PREFIX: &str = "__age_view_lambda_";

pub fn view_lambda_message(index: usize) -> String {
    format!("{VIEW_LAMBDA_MSG_PREFIX}{index}")
}

/// PLAN-131 T-22：内联 lambda 所在 entry 的 span 与它所在的输入框绑定的字段名
/// （`input (value: .f) { oninput: () => {…} }`；没有绑定字段为 `None`），按
/// [`view_lambda_message`] 的序。只收事件位上、语句面完整（非 `foreign`）的
/// lambda。宿主据此把输入框的键入路由到对应的隐藏 handler。
pub fn view_lambda_entries(node: &ComponentNode) -> Vec<(Span, Option<String>)> {
    fn bound_field(items: &[ComponentViewItem]) -> Option<String> {
        items.iter().find_map(|item| match item {
            ComponentViewItem::Entry(en) if !en.is_event && en.key == "value" => {
                let ComponentEntryValue::Expr(expr) = &en.value else {
                    return None;
                };
                let ExprKind::Field { base, name } = &expr.kind else {
                    return None;
                };
                matches!(&base.kind, ExprKind::Var(v) if v.name == "self")
                    .then(|| name.name.clone())
            }
            _ => None,
        })
    }
    fn walk(
        items: &[ComponentViewItem],
        field: Option<&str>,
        out: &mut Vec<(Span, Option<String>)>,
    ) {
        for item in items {
            match item {
                ComponentViewItem::Text(_) => {}
                ComponentViewItem::Element(e) => {
                    let field = bound_field(&e.items);
                    // 顺序与宿主（auto-ui `project_view_shape`）一致：本元素的直接
                    // lambda 先于嵌套元素里的。
                    for sub in &e.items {
                        if let ComponentViewItem::Entry(en) = sub {
                            if en.is_event {
                                if let ComponentEntryValue::Lambda { foreign: false, .. } =
                                    &en.value
                                {
                                    out.push((en.span, field.clone()));
                                }
                            }
                        }
                    }
                    for sub in &e.items {
                        if !matches!(sub, ComponentViewItem::Entry(_)) {
                            walk(std::slice::from_ref(sub), field.as_deref(), out);
                        }
                    }
                }
                ComponentViewItem::For(f) => walk(&f.items, field, out),
                ComponentViewItem::Cond(c) => {
                    walk(&c.then_items, field, out);
                    walk(&c.else_items, field, out);
                }
                ComponentViewItem::Entry(en) => {
                    if en.is_event {
                        if let ComponentEntryValue::Lambda { foreign: false, .. } = &en.value {
                            out.push((en.span, field.map(str::to_string)));
                        }
                    }
                }
            }
        }
    }
    let mut out = Vec::new();
    walk(&node.view.tree, None, &mut out);
    for (_, items) in &node.view.named_trees {
        walk(items, None, &mut out);
    }
    out
}

/// PLAN-131 T-22 / PLAN-1176: synthesize checked message variants and handlers
/// for inline view event lambdas (`__age_view_lambda_<index>`). Idempotent:
/// package binding (`packages/binding.rs`) and event derivation
/// (`derive_event_items`) both call it, so a synthesized entry is never doubled.
pub(crate) fn synthesize_view_lambda_handlers(node: &mut ComponentNode) {
    for (index, (span, field)) in view_lambda_entries(node).into_iter().enumerate() {
        let msg = view_lambda_message(index);
        if node.handlers.iter().any(|h| h.msg == msg) {
            continue;
        }
        let mut found: Option<(String, Vec<ComponentStmt>)> = None;
        fn find(
            items: &[ComponentViewItem],
            span: Span,
            out: &mut Option<(String, Vec<ComponentStmt>)>,
        ) {
            for item in items {
                match item {
                    ComponentViewItem::Element(e) => find(&e.items, span, out),
                    ComponentViewItem::For(f) => find(&f.items, span, out),
                    ComponentViewItem::Cond(c) => {
                        find(&c.then_items, span, out);
                        find(&c.else_items, span, out);
                    }
                    ComponentViewItem::Entry(en) => {
                        if en.span.start == span.start {
                            if let ComponentEntryValue::Lambda { stmts: body, .. } = &en.value {
                                *out = Some((en.key.clone(), body.clone()));
                            }
                        }
                    }
                    ComponentViewItem::Text(_) => {}
                }
            }
        }
        find(&node.view.tree, span, &mut found);
        for (_, items) in &node.view.named_trees {
            find(items, span, &mut found);
        }
        let Some((event_key, mut stmts)) = found else {
            continue;
        };
        if !node.view_data.is_empty() {
            let vd = node.view_data.clone();
            rewrite_view_data_reads(&mut stmts, &vd);
        }
        // An `oninput` lambda on an input bound to a field writes the typed
        // payload into the field first, then runs the body (the PLAN-131 T-22
        // "write the value, then dispatch" semantics). Any other event key is
        // a 0-payload handler.
        let spelling = match field
            .as_deref()
            .and_then(|f| node.fields.iter().find(|c| c.name == f))
        {
            Some(decl) if event_key == "oninput" && field_payload_type(&decl.ty).is_some() => {
                decl.ty.clone()
            }
            _ => String::new(),
        };
        let (payload, params, annotations) = if !spelling.is_empty() {
            let name = "__age_typed".to_string();
            (
                vec![spelling.clone()],
                vec![(name.clone(), span)],
                vec![Some((spelling.clone(), span))],
            )
        } else if event_key == "oninput" {
            (vec!["str".to_string()], Vec::new(), Vec::new())
        } else {
            (Vec::new(), Vec::new(), Vec::new())
        };
        if let Some(field) = &field {
            if !spelling.is_empty() {
                stmts.insert(
                    0,
                    ComponentStmt::Assign(ComponentAssign {
                        field: field.clone(),
                        path: Vec::new(),
                        bare: false,
                        rhs: Expr {
                            span,
                            kind: ExprKind::Var(Ident {
                                name: "__age_typed".to_string(),
                                span,
                            }),
                        },
                        span,
                    }),
                );
            }
        }
        let mut assigns = Vec::new();
        lambda_assigns(&stmts, &mut assigns);
        if !node.messages.iter().any(|m| m.name == msg) {
            node.messages.push(ComponentMsgVariant {
                name: msg.clone(),
                outbound: false,
                payload,
                span,
            });
        }
        node.handlers.push(ComponentHandler {
            msg,
            params,
            param_annotations: annotations,
            empty_params: false,
            from_widget: false,
            body_foreign: false,
            unprojected_body: false,
            channel_calls: Vec::new(),
            stmts,
            assigns,
            span,
        });
    }
}

fn lambda_assigns(stmts: &[ComponentStmt], out: &mut Vec<ComponentAssign>) {
    for st in stmts {
        match st {
            ComponentStmt::Assign(a) => out.push(a.clone()),
            ComponentStmt::If { then, els, .. } => {
                lambda_assigns(then, out);
                if let Some(els) = els {
                    lambda_assigns(els, out);
                }
            }
            ComponentStmt::For { body, .. } | ComponentStmt::While { body, .. } => {
                lambda_assigns(body, out)
            }
            ComponentStmt::Try { body, catch, .. } => {
                lambda_assigns(body, out);
                lambda_assigns(catch, out);
            }
            _ => {}
        }
    }
}

thread_local! {
    /// PLAN-131 T-22：事件车道编译期间，源里不带后缀的十进制浮点字面量
    /// （span → 按原文解析的 f64）。只在 [`with_f64_literal_texts`] 的作用域内有效。
    static F64_LITERAL_TEXTS: std::cell::RefCell<Vec<(usize, usize, f64)>> =
        std::cell::RefCell::new(Vec::new());
}

/// PLAN-131 T-22：登记 `src` 里的不带后缀浮点字面量并在作用域内跑 `f`，退出时清空。
pub(crate) fn with_f64_literal_texts<T>(src: &str, f: impl FnOnce() -> T) -> T {
    with_f64_literal_texts_multi(&[(src, 0)], f)
}

/// PLAN-1190 (T-04b): multi-segment variant for the AGE package face, registering
/// unsuffixed decimal float literals at their merged flat span offsets.
pub(crate) fn with_f64_literal_texts_multi<T>(
    sources: &[(&str, usize)],
    f: impl FnOnce() -> T,
) -> T {
    let mut table: Vec<(usize, usize, f64)> = Vec::new();
    for &(src, base) in sources {
        let bytes = src.as_bytes();
        let mut i = 0usize;
        while i < bytes.len() {
            let c = bytes[i];
            if c.is_ascii_digit() {
                let start = i;
                while i < bytes.len()
                    && (bytes[i].is_ascii_digit() || bytes[i] == b'_' || bytes[i] == b'.')
                {
                    i += 1;
                }
                let text = &src[start..i];
                let after_digit = i < bytes.len()
                    && (bytes[i].is_ascii_alphabetic() | bytes[i].is_ascii_digit());
                if text.contains('.') && text.chars().any(|c| c.is_ascii_digit()) && !after_digit {
                    let clean: String = text.chars().filter(|c| *c != '_').collect();
                    if let Ok(value) = clean.parse::<f64>() {
                        table.push((base + start, base + i, value));
                    }
                }
            } else {
                i += 1;
            }
        }
    }
    F64_LITERAL_TEXTS.with(|t| *t.borrow_mut() = table);
    struct Clear;
    impl Drop for Clear {
        fn drop(&mut self) {
            F64_LITERAL_TEXTS.with(|t| t.borrow_mut().clear());
        }
    }
    let _clear = Clear;
    f()
}

thread_local! {
    /// PLAN-1151：`math.<f>(…)` 改写成 `__age_math_<f>`（PLAN-131 T-21）只属于
    /// 组件面事件车道（[`compile_component_event_program`] 的整个编译期间，见
    /// [`with_math_rename`]）。包面与场景车道的
    /// `math.*` 保持原样，由绑定器层的 `std::age_math` 嫁接（PLAN-116）解析。
    static MATH_RENAME: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// PLAN-1151：在 `f` 的作用域内启用事件车道的 `math.*` 改名（PLAN-131 T-21），
/// 退出时恢复原值。事件车道的改名点不全在 [`with_f64_literal_texts`] 的闭包里
/// （文本叶函数在它之前铸），所以开关挂在本函数上。
fn with_math_rename<T>(f: impl FnOnce() -> T) -> T {
    struct Restore(bool);
    impl Drop for Restore {
        fn drop(&mut self) {
            MATH_RENAME.with(|m| m.set(self.0));
        }
    }
    let restore = Restore(MATH_RENAME.replace(true));
    let _ = &restore;
    f()
}

/// 幅值取自原文，符号取自字面量（折叠后）的 f32 位模式。
pub(crate) fn with_literal_sign(magnitude: f64, f32_bits: u64) -> f64 {
    let magnitude = magnitude.abs();
    if f32_bits & 0x8000_0000 != 0 {
        -magnitude
    } else {
        magnitude
    }
}

pub(crate) fn f64_literal_text(span: Span) -> Option<f64> {
    F64_LITERAL_TEXTS.with(|t| {
        t.borrow()
            .iter()
            .find(|(s, e, _)| *s == span.start && *e == span.end)
            .map(|(_, _, v)| *v)
    })
}

/// PLAN-131 T-21：`double` 字段的不带后缀浮点字面量初值按**字段声明类型**定型。
///
/// `var c double = 0.0`：字面量取它所初始化的字段的声明宽度（f64，按原文重新
/// 解析，不经 f32 中转）。这只是声明位的上下文定型，不是值转换——运算位上
/// f64 与 f32 字面量的混合宽度仍是具名拒绝（003 的 `.c * 9.0`，待裁定）。
/// 其余字段形状原样返回。
fn double_field_init<'a>(
    f: &ComponentField,
    init: &'a Expr,
    src: &str,
) -> std::borrow::Cow<'a, Expr> {
    if field_type(f) == Some(TypeWord::I64) {
        if let ExprKind::IntLit(v) = init.kind {
            return std::borrow::Cow::Owned(Expr {
                span: init.span,
                kind: ExprKind::TypedLit {
                    ty: TypeWord::I64,
                    bits: (v as i64) as u64,
                },
            });
        }
        return std::borrow::Cow::Borrowed(init);
    }
    if field_type(f) == Some(TypeWord::Float) {
        if let ExprKind::IntLit(v) = init.kind {
            return std::borrow::Cow::Owned(Expr {
                span: init.span,
                kind: ExprKind::TypedLit {
                    ty: TypeWord::Float,
                    bits: (v as f32).to_bits() as u64,
                },
            });
        }
        return std::borrow::Cow::Borrowed(init);
    }
    if field_type(f) != Some(TypeWord::Double) {
        return std::borrow::Cow::Borrowed(init);
    }
    // 声明位的负字面量（`-1.5`）在初值里是 `Unary(Neg, 字面量)`：定型内层字面量，
    // 取负留给一元运算。
    if let ExprKind::Unary { op, operand } = &init.kind {
        if matches!(op, crate::source::ast::UnaryOp::Neg) {
            return match double_field_init(f, operand, src) {
                std::borrow::Cow::Borrowed(_) => std::borrow::Cow::Borrowed(init),
                std::borrow::Cow::Owned(inner) => std::borrow::Cow::Owned(Expr {
                    span: init.span,
                    kind: ExprKind::Unary {
                        op: crate::source::ast::UnaryOp::Neg,
                        operand: Box::new(inner),
                    },
                }),
            };
        }
        return std::borrow::Cow::Borrowed(init);
    }
    let ExprKind::TypedLit { ty, bits } = &init.kind else {
        return std::borrow::Cow::Borrowed(init);
    };
    if matches!(ty, TypeWord::Double | TypeWord::F64) {
        return std::borrow::Cow::Borrowed(init);
    }
    let text = src.get(init.span.start..init.span.end).unwrap_or("");
    // 只认不带后缀的十进制浮点字面量原文。
    let Ok(value) = text.trim_start_matches('-').parse::<f64>() else {
        return std::borrow::Cow::Borrowed(init);
    };
    let _ = bits;
    let value = value.abs();
    std::borrow::Cow::Owned(Expr {
        span: init.span,
        kind: ExprKind::TypedLit {
            ty: TypeWord::Double,
            bits: value.to_bits(),
        },
    })
}

/// PLAN-131 T-21：类型位是否 List 形（`List<T>` 或裸 `List`）。
fn type_ann_holds_list(ty: &TypeAnn) -> bool {
    matches!(
        &ty.kind,
        TypeRef::Generic { name, .. } | TypeRef::Record(name) if name.name == "List"
    )
}

/// PLAN-131 T-21：组件面事件车道的 **`math.*` 受检宿主名合同**。
///
/// `math.<f>(…)` 绑定到 AGE 数学库（`stdlib/ace/age/math.at`，与包面嫁接的
/// `std::age_math` 同一份源）：纯 Auto、经共享 verify 的函数，不是外部调用。
/// 源里用到 `math.` 时把整库的函数（名字加前缀 `__age_math_`）嫁接进本模块，
/// `math.<f>(args)` 改写成对 `__age_math_<f>` 的调用。库外名字具名拒。
const AGE_MATH_PREFIX: &str = "__age_math_";

/// 嫁接源 + 库内登记的公开函数名（源序）。
fn age_math_graft() -> &'static (String, Vec<String>) {
    static GRAFT: std::sync::OnceLock<(String, Vec<String>)> = std::sync::OnceLock::new();
    GRAFT.get_or_init(|| {
        let src = super::packages::stdlib::age_math_source();
        let mut names: Vec<String> = Vec::new();
        let mut all_fn_names: Vec<String> = Vec::new();
        for line in src.lines() {
            let trimmed = line.trim_start();
            let rest = if let Some(r) = trimmed.strip_prefix("pub fn ") {
                Some((r, true))
            } else if let Some(r) = trimmed.strip_prefix("fn ") {
                Some((r, false))
            } else {
                None
            };
            if let Some((rest, is_pub)) = rest {
                let len = rest
                    .find(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
                    .unwrap_or(rest.len());
                let name = &rest[..len];
                if !name.is_empty() {
                    if is_pub && !names.iter().any(|n| n == name) {
                        names.push(name.to_string());
                    }
                    if !all_fn_names.iter().any(|n| n == name) {
                        all_fn_names.push(name.to_string());
                    }
                }
            }
        }
        // 库里以文档登记、执行体由 [`ROUND_FAMILY`] 铸成的合同名（`round`）。
        for def in ROUND_FAMILY {
            if !names.iter().any(|n| n == def.name) && def.name == "round" {
                names.push(def.name.to_string());
            }
        }
        // 登记名 = 库的公开函数（`pub fn`）＋文档登记的 `round`；
        // 标识符级前缀改写覆盖全部库内函数（含私有 helper），跳过 `//` 注释与 `.` 成员位。
        let bytes = src.as_bytes();
        let mut out = String::with_capacity(src.len() + 16 * all_fn_names.len());
        let mut i = 0usize;
        while i < bytes.len() {
            let c = bytes[i];
            if c == b'/' && bytes.get(i + 1) == Some(&b'/') {
                let end = src[i..].find('\n').map(|off| i + off).unwrap_or(bytes.len());
                out.push_str(&src[i..end]);
                i = end;
            } else if c.is_ascii_alphabetic() || c == b'_' {
                let start = i;
                while i < bytes.len() && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'_') {
                    i += 1;
                }
                let word = &src[start..i];
                let dotted = start > 0 && bytes[start - 1] == b'.';
                if !dotted && all_fn_names.iter().any(|n| n == word) {
                    out.push_str(AGE_MATH_PREFIX);
                }
                out.push_str(word);
            } else if c.is_ascii() {
                out.push(c as char);
                i += 1;
            } else {
                let ch = src[i..].chars().next().expect("char boundary");
                out.push(ch);
                i += ch.len_utf8();
            }
        }
        (out, names)
    })
}

/// `math.<name>` 是否登记；登记则给出模块内符号名。
pub(crate) fn age_math_callee(name: &str) -> Option<String> {
    let (_, names) = age_math_graft();
    names
        .iter()
        .any(|n| n == name)
        .then(|| format!("{AGE_MATH_PREFIX}{name}"))
}

fn age_math_f32_items() -> Result<&'static [Item], Vec<Diagnostic>> {
    static ITEMS: std::sync::OnceLock<Result<Vec<Item>, Vec<Diagnostic>>> =
        std::sync::OnceLock::new();
    let res = ITEMS.get_or_init(|| {
        let (graft_src, _) = age_math_graft();
        super::cst::parse_packages_front_age_with(
            graft_src,
            FrontBudget::WORK_OWNED_64MIB,
            &ComponentScenario {
                instances: 1,
                ops: Vec::new(),
            },
            0,
            false,
            None,
            false,
        )
        .map(|syntax| syntax.program.items)
    });
    match res {
        Ok(items) => Ok(items.as_slice()),
        Err(ds) => Err(ds.clone()),
    }
}

fn age_math_graft_items(used: &[String]) -> Result<Vec<Item>, Vec<Diagnostic>> {
    let (_, names) = age_math_graft();
    let mut needed: Vec<String> = used.to_vec();
    needed.retain(|n| names.iter().any(|c| c == n));
    let mut out = Vec::new();
    // 组件面前门的 fn 文法不收 `double`，`round` 仍直接按 [`ROUND_FAMILY`] 铸 f64 AST。
    if needed.iter().any(|n| n.as_str() == "round") {
        out.extend(ROUND_FAMILY.iter().map(|f| f.item()));
    }
    if needed.iter().any(|n| n.as_str() != "round") {
        out.extend(age_math_f32_items()?.iter().cloned());
    }
    Ok(out)
}

/// 组件面嫁接用的 f64 函数定义（名字不带前缀；[`MathFnDef::item`] 加前缀）。
struct MathFnDef {
    name: &'static str,
    params: &'static [&'static str],
    /// 槽位：形参 0..params，其后的局部按声明序。
    body: fn(&[Expr], &mut Vec<Expr>, &mut Vec<Stmt>),
}

const ZERO: Span = Span { start: 0, end: 0 };
const D: TypeWord = TypeWord::Double;

fn f64_lit(bits: f64) -> Expr {
    Expr {
        span: ZERO,
        kind: ExprKind::TypedLit {
            ty: D,
            bits: bits.to_bits(),
        },
    }
}

fn slot(i: usize) -> Expr {
    Expr {
        span: ZERO,
        kind: ExprKind::Var(Ident {
            name: format!("am{i}"),
            span: ZERO,
        }),
    }
}

fn bin(op: super::ast::BinOp, lhs: Expr, rhs: Expr) -> Expr {
    Expr {
        span: ZERO,
        kind: ExprKind::Binary {
            op,
            lhs: Box::new(lhs),
            rhs: Box::new(rhs),
        },
    }
}

fn call(callee: &str, args: Vec<Expr>) -> Expr {
    Expr {
        span: ZERO,
        kind: ExprKind::Call {
            callee: Ident {
                name: format!("{AGE_MATH_PREFIX}{callee}"),
                span: ZERO,
            },
            args: args.into_iter().map(crate::source::ast::Arg::Pos).collect(),
        },
    }
}

fn assign(name: &str, value: Expr) -> Stmt {
    Stmt::Assign {
        target: crate::source::ast::AssignTarget {
            base: Ident {
                name: name.to_string(),
                span: ZERO,
            },
            path: Vec::new(),
        },
        value,
        span: ZERO,
    }
}

fn block(stmts: Vec<Stmt>) -> Block {
    Block { stmts, span: ZERO }
}

impl MathFnDef {
    fn item(&self) -> Item {
        let params: Vec<crate::source::ast::Param> = self
            .params
            .iter()
            .enumerate()
            .map(|(i, name)| crate::source::ast::Param {
                name: Ident {
                    name: format!("am{i}"),
                    span: ZERO,
                },
                ty: TypeAnn {
                    kind: TypeRef::Builtin(D),
                    span: ZERO,
                },
                mode: crate::source::ast::ParamMode::Default,
                default: None,
                span: ZERO,
            })
            .collect();
        let mut locals: Vec<Expr> = Vec::new();
        let mut stmts = Vec::new();
        (self.body)(
            &params
                .iter()
                .enumerate()
                .map(|(i, _)| slot(i))
                .collect::<Vec<_>>(),
            &mut locals,
            &mut stmts,
        );
        // 局部槽位紧随形参：`let` 声明先于使用（倒序插入到语句前）。
        let mut all = Vec::new();
        let base = self.params.len();
        for (k, value) in locals.iter().rev().enumerate() {
            let i = base + locals.len() - 1 - k;
            all.push(Stmt::Let {
                kw: ZERO,
                name: Ident {
                    name: format!("am{i}"),
                    span: ZERO,
                },
                ann: Some(TypeAnn {
                    kind: TypeRef::Builtin(D),
                    span: ZERO,
                }),
                mutable: true,
                value: value.clone(),
                span: ZERO,
            });
        }
        all.extend(stmts);
        Item::Fn(FnItem {
            name: Ident {
                name: format!("{AGE_MATH_PREFIX}{}", self.name),
                span: ZERO,
            },
            type_params: Vec::new(),
            params,
            ret: TypeAnn {
                kind: TypeRef::Builtin(D),
                span: ZERO,
            },
            body: block(all),
            span: ZERO,
            receiver: Receiver::Free,
            owner: None,
            script: false,
            proto: false,
            test_attribute: None,
        })
    }
}

/// `am{i}` 读槽位；`locals` 的下标 k 对应槽位 `params + k`。
fn lp(base: usize, k: usize) -> Expr {
    slot(base + k)
}

/// 库里 f64 族的定义：`round`、`round_abs`、`round_floor`
/// （合同登记在 `stdlib/ace/age/math.at`；这里不带局部变量，幅值 floor 写成
/// 递归——合成局部在受检 fn 面不可读）。
static ROUND_FAMILY: &[MathFnDef] = &[
    MathFnDef {
        name: "round",
        params: &["x"],
        body: round_body,
    },
    MathFnDef {
        name: "round_neg",
        params: &["x"],
        body: round_neg_body,
    },
    MathFnDef {
        name: "round_pos",
        params: &["x"],
        body: round_pos_body,
    },
    MathFnDef {
        name: "round_abs",
        params: &["x"],
        body: round_abs_body,
    },
    MathFnDef {
        name: "round_floor",
        params: &["x"],
        body: round_floor_body,
    },
    MathFnDef {
        name: "round_floor_scaled",
        params: &["x", "scale"],
        body: round_floor_scaled_body,
    },
    MathFnDef {
        name: "round_acc",
        params: &["x", "scale", "acc"],
        body: round_acc_body,
    },
];

fn ret(value: Expr) -> Stmt {
    Stmt::Return { value, span: ZERO }
}

fn iff(cond: Expr, value: Expr) -> Stmt {
    Stmt::If {
        cond,
        then: block(vec![ret(value)]),
        els: None,
        span: ZERO,
    }
}

/// round(x)：零保持符号；否则把 |x| 交给符号分支。
fn round_body(p: &[Expr], locals: &mut Vec<Expr>, stmts: &mut Vec<Stmt>) {
    use super::ast::BinOp::{Eq, Lt};
    let _ = locals;
    let x = p[0].clone();
    stmts.push(iff(bin(Eq, x.clone(), f64_lit(0.0)), x.clone()));
    stmts.push(iff(
        bin(Lt, x.clone(), f64_lit(0.0)),
        call("round_neg", vec![x.clone()]),
    ));
    stmts.push(ret(call("round_pos", vec![x])));
}

/// round_neg(x)（x < 0）：-( round(|x|) )——中点远离零。
fn round_neg_body(p: &[Expr], locals: &mut Vec<Expr>, stmts: &mut Vec<Stmt>) {
    use super::ast::BinOp::{Eq, Mul, Sub};
    let _ = locals;
    let x = p[0].clone();
    let magnitude = call("round_pos", vec![call("round_abs", vec![x.clone()])]);
    // 幅值舍成零时结果是 -0.0（与 `f64::round(-0.25)` 一致）：`0.0 - 0.0` 是 +0.0，
    // 用 `x * 0.0` 保留符号。
    stmts.push(iff(
        bin(Eq, magnitude.clone(), f64_lit(0.0)),
        bin(Mul, x, f64_lit(0.0)),
    ));
    stmts.push(ret(bin(Sub, f64_lit(0.0), magnitude)));
}

/// round_pos(x)（x ≥ 0）：floor(x)，小数部分 ≥ 0.5 则加一。
fn round_pos_body(p: &[Expr], locals: &mut Vec<Expr>, stmts: &mut Vec<Stmt>) {
    use super::ast::BinOp::{Add, Ge, Sub};
    let _ = locals;
    let x = p[0].clone();
    let floor = || call("round_floor", vec![x.clone()]);
    stmts.push(iff(
        bin(Ge, bin(Sub, x.clone(), floor()), f64_lit(0.5)),
        bin(Add, floor(), f64_lit(1.0)),
    ));
    stmts.push(ret(floor()));
}

fn round_abs_body(p: &[Expr], locals: &mut Vec<Expr>, stmts: &mut Vec<Stmt>) {
    use super::ast::BinOp::{Lt, Sub};
    let _ = locals;
    stmts.push(iff(
        bin(Lt, p[0].clone(), f64_lit(0.0)),
        bin(Sub, f64_lit(0.0), p[0].clone()),
    ));
    stmts.push(ret(p[0].clone()));
}

/// 循环体里给外层局部赋值在受检 fn 面不被接受（`no local named`），所以幅值
/// floor 写成三个递归函数：先倍增到不小于 x 的刻度，再逐位折半累加。
/// x ≥ 2^52 时 x 本身已是整数，直接返回。
fn round_floor_body(p: &[Expr], locals: &mut Vec<Expr>, stmts: &mut Vec<Stmt>) {
    use super::ast::BinOp::Ge;
    let _ = locals;
    let x = p[0].clone();
    stmts.push(iff(
        bin(Ge, x.clone(), f64_lit(4503599627370496.0)),
        x.clone(),
    ));
    stmts.push(ret(call("round_floor_scaled", vec![x, f64_lit(1.0)])));
}

fn round_floor_scaled_body(p: &[Expr], locals: &mut Vec<Expr>, stmts: &mut Vec<Stmt>) {
    use super::ast::BinOp::{Le, Mul};
    let _ = locals;
    let (x, scale) = (p[0].clone(), p[1].clone());
    stmts.push(iff(
        bin(Le, bin(Mul, scale.clone(), f64_lit(2.0)), x.clone()),
        call(
            "round_floor_scaled",
            vec![x.clone(), bin(Mul, scale.clone(), f64_lit(2.0))],
        ),
    ));
    stmts.push(ret(call("round_acc", vec![x, scale, f64_lit(0.0)])));
}

fn round_acc_body(p: &[Expr], locals: &mut Vec<Expr>, stmts: &mut Vec<Stmt>) {
    use super::ast::BinOp::{Add, Div, Le, Lt};
    let _ = locals;
    let (x, scale, acc) = (p[0].clone(), p[1].clone(), p[2].clone());
    let half = bin(Div, scale.clone(), f64_lit(2.0));
    stmts.push(iff(bin(Lt, scale.clone(), f64_lit(1.0)), acc.clone()));
    stmts.push(iff(
        bin(Le, bin(Add, acc.clone(), scale.clone()), x.clone()),
        call(
            "round_acc",
            vec![
                x.clone(),
                half.clone(),
                bin(Add, acc.clone(), scale.clone()),
            ],
        ),
    ));
    stmts.push(ret(call("round_acc", vec![x, half, acc])));
}

/// 零值字面量（cell 声明占位初值与函数返回用；真实初值由 init 写入）。
/// PLAN-131 T-20：事件车道承载的**列表字段**类型（`[]T`/`[N]T`/`List` →
/// `List<T>`，与场景车道 [`model_type`] 同一判）。列表字段同样落 `store`
/// cell（与包面 store 共用全局 cell 机制），但不是可观测状态：`read_states`
/// 只回标量字段，seed 也不带列表形参（列表不能作入口实参）。标量字段与
/// 其他形状（记录、可选、未知名字）返回 `None`，仍由字段门具名拒绝。
pub(crate) fn event_list_type(f: &ComponentField) -> Option<TypeAnn> {
    if field_type(f).is_some() {
        return None;
    }
    let ty = model_type(f, false).ok()?;
    matches!(&ty.kind, TypeRef::Generic { name, .. } if name.name == "List").then_some(ty)
}

/// PLAN-131 T-20：事件车道的字段 cell 类型——标量 builtin、列表 `List<T>`，
/// 或（PLAN-1165 B-4，仅状态根车道）已声明的 record 类型。
/// PLAN-1174: `?<T>` / `Option<T>` on the state-root lane (declared records
/// and scalar leaves only; unknown or nested optional shapes stay refused).
fn root_option_ann(f: &ComponentField, records: &[String]) -> Option<TypeAnn> {
    let ty = f.ty.trim();
    let inner = ty
        .strip_prefix('?')
        .or_else(|| ty.strip_prefix("Option<")?.strip_suffix('>'))?
        .trim();
    if inner.is_empty() || inner.starts_with('?') || inner.starts_with("Option<") {
        return None;
    }
    let inner_ref = if records.iter().any(|name| name == inner) {
        TypeRef::Record(Ident {
            name: inner.to_string(),
            span: f.ty_span,
        })
    } else {
        match inner {
            "int" | "i32" => TypeRef::Builtin(TypeWord::Int),
            "bool" => TypeRef::Builtin(TypeWord::Bool),
            "str" | "Str" => TypeRef::Builtin(TypeWord::StrOwned),
            "f32" | "float" => TypeRef::Builtin(TypeWord::Float),
            "f64" | "double" => TypeRef::Builtin(TypeWord::F64),
            _ => return None,
        }
    };
    Some(TypeAnn {
        kind: TypeRef::Optional(Box::new(TypeAnn {
            kind: inner_ref,
            span: f.ty_span,
        })),
        span: f.ty_span,
    })
}

/// PLAN-1174: project a bare `[]` model/store list on the state-root lane ONLY
/// when all handler push/assign sites prove one unique, verifiable concrete
/// element type (declared record or scalar). Untyped, ambiguous, or conflicting
/// lists stay `"[]"` and are refused by name at the checked front door.
fn infer_bare_list_fields(node: &mut ComponentNode, records: &[String]) {
    if !root_record_fields() {
        return;
    }
    fn is_packable_scalar(ty: &str) -> bool {
        matches!(
            ty,
            "int" | "i32" | "bool" | "str" | "Str" | "f32" | "float" | "f64" | "double"
        )
    }
    fn ann_local_type(ann: &TypeAnn, records: &[String]) -> Option<(Option<String>, bool)> {
        match &ann.kind {
            TypeRef::Builtin(word) => match word {
                TypeWord::Int => Some((Some("int".to_string()), false)),
                TypeWord::I32 => Some((Some("i32".to_string()), false)),
                TypeWord::Bool => Some((Some("bool".to_string()), false)),
                TypeWord::Str => Some((Some("str".to_string()), false)),
                TypeWord::StrOwned => Some((Some("Str".to_string()), false)),
                TypeWord::Float => Some((Some("f32".to_string()), false)),
                TypeWord::Double | TypeWord::F64 => Some((Some("f64".to_string()), false)),
                _ => None,
            },
            TypeRef::Record(id) => {
                if matches!(id.name.as_str(), "List" | "list" | "Dyn") {
                    Some((None, true))
                } else if records.iter().any(|r| r == &id.name) {
                    Some((Some(id.name.clone()), false))
                } else {
                    None
                }
            }
            _ => None,
        }
    }
    fn lookup_var<'a>(
        name: &str,
        params: &'a [(String, String)],
        locals: &'a [(String, Option<String>, bool)],
    ) -> Option<(Option<&'a str>, bool)> {
        if let Some((_, ty, is_dyn)) = locals.iter().rev().find(|(n, _, _)| n == name) {
            return Some((ty.as_deref(), *is_dyn));
        }
        if let Some((_, ty)) = params.iter().find(|(p, _)| p == name) {
            if matches!(ty.as_str(), "List" | "list" | "Dyn") {
                return Some((None, true));
            }
            return Some((Some(ty.as_str()), false));
        }
        None
    }
    fn expr_elem_type(
        e: &Expr,
        params: &[(String, String)],
        locals: &[(String, Option<String>, bool)],
        records: &[String],
    ) -> Option<String> {
        match &e.kind {
            ExprKind::CtorNamed { ty, .. } if records.iter().any(|r| r == &ty.name) => {
                Some(ty.name.clone())
            }
            ExprKind::Var(v) => lookup_var(&v.name, params, locals)
                .and_then(|(ty, is_dyn)| (!is_dyn).then_some(ty).flatten())
                .map(|ty| ty.to_string())
                .filter(|ty| records.iter().any(|r| r == ty) || is_packable_scalar(ty)),
            ExprKind::StrLit(_) => Some("str".to_string()),
            ExprKind::IntLit(_) => Some("int".to_string()),
            ExprKind::BoolLit(_) => Some("bool".to_string()),
            _ => None,
        }
    }
    fn walk_stmts(
        stmts: &[ComponentStmt],
        field: &str,
        params: &[(String, String)],
        locals: &mut Vec<(String, Option<String>, bool)>,
        records: &[String],
        inferred: &mut Option<String>,
        ambiguous: &mut bool,
        dyn_assigned: &mut bool,
    ) {
        fn dynamic_source(e: &Expr) -> bool {
            // PLAN-1175 / PLAN-1190 (020/030 `st_playlist = data.entries ?? []`):
            // a whole-list assignment whose RHS is a dynamic producer
            // (`json.parse(..)`, `Http.get_json(..)`, a field/index read on a
            // local dynamic object, or a coalesce over one) carries `Dyn` elements.
            match &e.kind {
                ExprKind::Await(inner) => dynamic_source(inner),
                ExprKind::Binary {
                    op: crate::source::ast::BinOp::NullCoalesce,
                    lhs,
                    rhs,
                } => {
                    dynamic_source(lhs)
                        || matches!(&lhs.kind, ExprKind::Var(v) if v.name != "self")
                        || dynamic_source(rhs)
                }
                ExprKind::Field { base, .. } => {
                    dynamic_source(base)
                        || matches!(&base.kind, ExprKind::Var(v) if v.name != "self")
                }
                ExprKind::Index { base, .. } => {
                    dynamic_source(base)
                        || matches!(&base.kind, ExprKind::Var(v) if v.name != "self")
                }
                ExprKind::Method { recv, name, .. } | ExprKind::MethodCall { recv, name, .. } => {
                    matches!(
                        (&recv.kind, name.name.as_str()),
                        (ExprKind::Var(v), "parse" | "to_value") if v.name == "json"
                    ) || matches!(
                        (&recv.kind, name.name.as_str()),
                        (ExprKind::Var(v), "get_json" | "get") if v.name == "Http"
                    )
                }
                ExprKind::Call { callee, .. } => {
                    let name = callee.name.as_str();
                    name == "json.parse"
                        || name.starts_with("json.parse:")
                        || name == "json.to_value"
                        || name.starts_with("json.to_value:")
                        || name == "Http.get_json"
                        || name.starts_with("Http.get_json:")
                        || name == "Http.get"
                        || name.starts_with("Http.get:")
                }
                _ => false,
            }
        }
        fn widen_to_dyn(
            inferred: &mut Option<String>,
            dyn_assigned: &mut bool,
            ambiguous: &mut bool,
        ) {
            if let Some(prev) = inferred.as_deref() {
                if is_packable_scalar(prev) {
                    *inferred = None;
                    *dyn_assigned = true;
                } else {
                    *ambiguous = true;
                }
            } else {
                *dyn_assigned = true;
            }
        }
        for st in stmts {
            if *ambiguous {
                return;
            }
            match st {
                ComponentStmt::Let {
                    name, ann, value, ..
                } => {
                    if dynamic_source(value) {
                        locals.push((name.name.clone(), None, true));
                    } else if let Some((ty, is_dyn)) =
                        ann.as_ref().and_then(|a| ann_local_type(a, records))
                    {
                        locals.push((name.name.clone(), ty, is_dyn));
                    } else if let Some(ty) = expr_elem_type(value, params, locals, records) {
                        locals.push((name.name.clone(), Some(ty), false));
                    }
                }
                ComponentStmt::Call { call, .. } | ComponentStmt::Effect { value: call, .. } => {
                    if let ExprKind::Method { recv, name, args }
                    | ExprKind::MethodCall { recv, name, args, .. } = &call.kind
                    {
                        let is_target = name.name == "push"
                            && matches!(
                                &recv.kind,
                                ExprKind::Field { base, name: f }
                                    if f.name == field
                                        && matches!(&base.kind, ExprKind::Var(v) if v.name == "self")
                            );
                        if is_target {
                            if let [crate::source::ast::Arg::Pos(arg)
                            | crate::source::ast::Arg::MovePos(arg)] = args.as_slice()
                            {
                                let dyn_local = matches!(
                                    &arg.kind,
                                    ExprKind::Var(v)
                                        if lookup_var(&v.name, params, locals)
                                            .is_some_and(|(_, is_dyn)| is_dyn)
                                );
                                match expr_elem_type(arg, params, locals, records) {
                                    Some(ty) if *dyn_assigned => {
                                        if !is_packable_scalar(&ty) {
                                            *ambiguous = true;
                                        }
                                    }
                                    Some(ty) => match inferred {
                                        None => *inferred = Some(ty),
                                        Some(prev) if prev == &ty => {}
                                        Some(_) => *ambiguous = true,
                                    },
                                    None if matches!(arg.kind, ExprKind::ObjectLit { .. })
                                        || dynamic_source(arg)
                                        || dyn_local =>
                                    {
                                        widen_to_dyn(inferred, dyn_assigned, ambiguous);
                                    }
                                    _ => *ambiguous = true,
                                }
                            } else {
                                *ambiguous = true;
                            }
                        }
                    }
                }
                ComponentStmt::Assign(a) if a.field == field => match &a.rhs.kind {
                    ExprKind::ArrayLit(items) => {
                        for item in items {
                            let dyn_local = matches!(
                                &item.kind,
                                ExprKind::Var(v)
                                    if lookup_var(&v.name, params, locals)
                                        .is_some_and(|(_, is_dyn)| is_dyn)
                            );
                            match expr_elem_type(item, params, locals, records) {
                                Some(ty) if *dyn_assigned => {
                                    if !is_packable_scalar(&ty) {
                                        *ambiguous = true;
                                    }
                                }
                                Some(ty) => match inferred {
                                    None => *inferred = Some(ty),
                                    Some(prev) if prev == &ty => {}
                                    Some(_) => *ambiguous = true,
                                },
                                None if matches!(item.kind, ExprKind::ObjectLit { .. })
                                    || dyn_local =>
                                {
                                    widen_to_dyn(inferred, dyn_assigned, ambiguous);
                                }
                                _ => *ambiguous = true,
                            }
                        }
                    }
                    // PLAN-1175 (D-1097-24): a whole-list assignment from a
                    // dynamic producer marks the field `Dyn`-elemented unless
                    // a concrete record push already proved a record element type.
                    _ if dynamic_source(&a.rhs) => {
                        widen_to_dyn(inferred, dyn_assigned, ambiguous);
                    }
                    // PLAN-1190 (026): on untyped `[]` / `List` fields, helper
                    // calls such as `copy_records(.customers)` or
                    // `lc_block_rows_of(...)` return `List<Dyn>` on the package
                    // face; leaving bare `[]` unresolved or `List` as
                    // `List<StrOwned>` rejects or fails unboxing at runtime.
                    ExprKind::Call { .. } => {
                        widen_to_dyn(inferred, dyn_assigned, ambiguous);
                    }
                    // A bare `List` local fed by a dynamic producer
                    // (`.ranked = data` where `let data List = json.parse(..)`).
                    ExprKind::Var(v) => {
                        if v.name != "self" {
                            widen_to_dyn(inferred, dyn_assigned, ambiguous);
                        } else {
                            *ambiguous = true;
                        }
                    }
                    _ => *ambiguous = true,
                },
                ComponentStmt::If { then, els, .. } => {
                    let saved = locals.len();
                    walk_stmts(
                        then,
                        field,
                        params,
                        locals,
                        records,
                        inferred,
                        ambiguous,
                        dyn_assigned,
                    );
                    locals.truncate(saved);
                    if let Some(e) = els {
                        let saved_els = locals.len();
                        walk_stmts(
                            e,
                            field,
                            params,
                            locals,
                            records,
                            inferred,
                            ambiguous,
                            dyn_assigned,
                        );
                        locals.truncate(saved_els);
                    }
                }
                ComponentStmt::For { body, .. } | ComponentStmt::While { body, .. } => {
                    let saved = locals.len();
                    walk_stmts(
                        body,
                        field,
                        params,
                        locals,
                        records,
                        inferred,
                        ambiguous,
                        dyn_assigned,
                    );
                    locals.truncate(saved);
                }
                ComponentStmt::Try { body, catch, .. } => {
                    let saved = locals.len();
                    walk_stmts(
                        body,
                        field,
                        params,
                        locals,
                        records,
                        inferred,
                        ambiguous,
                        dyn_assigned,
                    );
                    locals.truncate(saved);
                    let saved_catch = locals.len();
                    walk_stmts(
                        catch,
                        field,
                        params,
                        locals,
                        records,
                        inferred,
                        ambiguous,
                        dyn_assigned,
                    );
                    locals.truncate(saved_catch);
                }
                _ => {}
            }
        }
    }
    let handlers = node.handlers.clone();
    for f in &mut node.fields {
        let bare_empty = matches!(
            &f.init.kind,
            ExprKind::ArrayLit(items)
                if items.is_empty()
                    || items.iter().all(|it| matches!(it.kind, ExprKind::ObjectLit { .. }))
        );
        let is_list_word = matches!(f.ty.trim(), "List" | "list" | "[]str" | "[]Str")
            && f.collection_type.is_none()
            && bare_empty;
        let is_bare = f.ty.trim() == "[]" || is_list_word;
        if !is_bare {
            continue;
        }
        let mut inferred: Option<String> = None;
        let mut ambiguous = false;
        let mut dyn_assigned = false;
        for h in &handlers {
            let params: Vec<(String, String)> = h
                .params
                .iter()
                .zip(h.param_annotations.iter())
                .filter_map(|((name, _), ann)| {
                    ann.as_ref().map(|(ty, _)| (name.clone(), ty.trim().to_string()))
                })
                .collect();
            let mut locals = Vec::new();
            walk_stmts(
                &h.stmts,
                &f.name,
                &params,
                &mut locals,
                records,
                &mut inferred,
                &mut ambiguous,
                &mut dyn_assigned,
            );
        }
        if !ambiguous {
            if let Some(elem) = inferred {
                f.ty = format!("[]{elem}");
            } else if dyn_assigned || bare_object_rows(f) {
                // PLAN-1175: a `Dyn`-elemented state cell (`TypeRef::Record("List")`
                // resolves to `List<Dyn>`). The host reads it back as typed JSON
                // values via `acmod.list.<n>.elem.v1` (`ListElemKind::Dyn`).
                f.ty = "List".to_string();
                f.collection_type = Some(TypeAnn {
                    kind: TypeRef::Record(Ident {
                        name: "List".to_string(),
                        span: f.ty_span,
                    }),
                    span: f.ty_span,
                });
            }
        }
    }
}

fn event_cell_type(f: &ComponentField, records: &[String]) -> Option<TypeAnn> {
    if records.iter().any(|name| f.ty.trim() == name.as_str()) {
        return Some(TypeAnn {
            kind: TypeRef::Record(Ident {
                name: f.ty.trim().to_string(),
                span: f.ty_span,
            }),
            span: f.ty_span,
        });
    }
    field_type(f)
        .map(|ty| TypeAnn {
            kind: TypeRef::Builtin(ty),
            span: f.ty_span,
        })
        .or_else(|| event_list_type(f))
        // Package-backed pages carry their list model spellings (`[]T`/`[N]T`
        // via the collection annotation) through the same component fields.
        .or_else(|| {
            // Only the state-root lane (single source or package) takes the
            // collection and optional-record spellings; the AV component slice
            // keeps its gate.
            if root_record_fields() {
                model_list_type(f)
                    .map(|kind| TypeAnn {
                        kind,
                        span: f.ty_span,
                    })
                    .or_else(|| root_list_ann(f))
                    .or_else(|| root_option_ann(f, records))
            } else {
                None
            }
        })
}

/// The `[]T`/`[N]T` spellings only, as `List<T>` — the part of `field_ann` the
/// state-root lane can materialize (PLAN-1166). `?T`/`Option<T>` and bare
/// record names stay outside the gate so they refuse by name.
fn root_list_ann(f: &ComponentField) -> Option<TypeAnn> {
    let ty = f.ty.trim();
    let collection = ty.starts_with("[]")
        || (ty.starts_with('[') && ty[1..].contains(']') && !ty[1..].starts_with(']'));
    if collection {
        field_ann(f)
    } else {
        None
    }
}

/// `List<T>` 的元素类型；借用 `str` 元素在 collections 域按 owned `Str` 承载。
fn list_elem_ann(ty: &TypeAnn) -> Option<TypeAnn> {
    match &ty.kind {
        TypeRef::Generic { args, .. } if args.len() == 1 => {
            let mut elem = args[0].clone();
            if matches!(elem.kind, TypeRef::Builtin(TypeWord::Str)) {
                elem.kind = TypeRef::Builtin(TypeWord::StrOwned);
            }
            Some(elem)
        }
        _ => None,
    }
}

/// PLAN-131 T-20：cell 声明占位初值（标量零值；列表为 `List<T>.new()`）。
fn cell_placeholder(f: &ComponentField, ty: &TypeAnn) -> Option<Expr> {
    match &ty.kind {
        TypeRef::Record(_) => Some(f.init.clone()),
        TypeRef::Builtin(word) => Some(zero_literal(*word, f.span)),
        TypeRef::Optional(_) => Some(Expr {
            span: f.span,
            kind: ExprKind::Var(Ident {
                name: "None".to_string(),
                span: f.span,
            }),
        }),
        _ => list_elem_ann(ty).map(|elem| {
            list_new_from_array(
                Expr {
                    span: f.span,
                    kind: ExprKind::ArrayLit(Vec::new()),
                },
                &elem,
            )
        }),
    }
}

/// PLAN-131 T-20：列表字段的初值语句（声明局部 `local`）——空数组 →
/// `List<T>.new()`；非空数组 → `List<T>.new()` + 逐元素 `push`（数组字面量
/// 只允许出现在 let/var 初值位，不能做实参；与场景车道同律）。
fn list_init_stmts(f: &ComponentField, ty: &TypeAnn, local: &str, init: Expr) -> Option<Vec<Stmt>> {
    // PLAN-1190 (T-06, Design 69 r2): when a typed record-list model field is
    // initialized from nested object literals (e.g. `List<TreeNode>`), keep the
    // `ArrayLit` intact on `Stmt::Let` so `age_package::expand_model_record_literals`
    // expands every recursive nesting level into typed record constructors
    // identically to the AV package lane (matching `rename_model_init`).
    if super::age_package::is_model_record_list(ty, &init) {
        return Some(vec![Stmt::Let {
            kw: f.span,
            name: Ident {
                name: local.to_string(),
                span: f.span,
            },
            ann: Some(ty.clone()),
            mutable: true,
            value: init,
            span: f.span,
        }]);
    }
    let elem_ty = list_elem_ann(ty)?;
    let (init, pushes) = match &init.kind {
        ExprKind::ArrayLit(elems) if !elems.is_empty() => (
            list_new_from_array(
                Expr {
                    span: init.span,
                    kind: ExprKind::ArrayLit(Vec::new()),
                },
                &elem_ty,
            ),
            elems.clone(),
        ),
        _ => (init, Vec::new()),
    };
    let mut stmts = vec![Stmt::Let {
        kw: f.span,
        name: Ident {
            name: local.to_string(),
            span: f.span,
        },
        ann: Some(ty.clone()),
        mutable: true,
        value: init,
        span: f.span,
    }];
    for p in pushes {
        stmts.push(Stmt::ExprStmt {
            value: Expr {
                span: f.span,
                kind: ExprKind::MethodCall {
                    recv: Box::new(Expr {
                        span: f.span,
                        kind: ExprKind::Var(Ident {
                            name: local.to_string(),
                            span: f.span,
                        }),
                    }),
                    name: Ident {
                        name: "push".to_string(),
                        span: f.span,
                    },
                    args: vec![crate::source::ast::Arg::Pos(p)],
                    instance: None,
                },
            },
            span: f.span,
        });
    }
    Some(stmts)
}

fn zero_literal(ty: TypeWord, span: Span) -> Expr {
    let kind = match ty {
        TypeWord::I32 => ExprKind::IntLit(0),
        TypeWord::Bool => ExprKind::BoolLit(false),
        TypeWord::StrOwned => ExprKind::StrLit(String::new()),
        TypeWord::Double => ExprKind::TypedLit {
            ty: TypeWord::Double,
            bits: 0f64.to_bits(),
        },
        _ => ExprKind::TypedLit {
            ty: TypeWord::Float,
            bits: 0f32.to_bits() as u64,
        },
    };
    Expr { span, kind }
}

/// PLAN-1106 T-02：编译一个 node 的**增量事件程序**——与场景车道同一形状
/// 门/字段门/重复门/绑定检查，但脱糖产物不是“历史内联的状态函数”，而是：
///
/// - 每字段一个 `store` cell（`__age_ev_g_<field>`）；
/// - `__age_ev_init()`：写声明初值（会话开启时每代次一次）；
/// - `__age_ev_seed(<字段形参…>)`：props 种子全量覆盖；
/// - 每 handler 一个 `__age_ev_on_<msg>(<载荷形参…>)`：开头把全部 cell 载入
///   局部（`hook_stmts_lower` 同一脱糖跑业务语句），末尾**统一提交**全部
///   cell——业务中途 trap ⇒ 零提交，旧态保留（事务性）；
/// - 每文本叶一个 `__age_ev_text_<ti>()`（`emit_texts`）：纯读 cell 求值。
///
/// `emit_texts=false`（states-only，对齐场景车道的同名边界）：不发射文本叶
/// 求值函数（f-string 叶在 av.owned/1 不可 lowering 的既有边界内的状态使用）。
pub fn compile_component_event_program(
    src: &str,
    module_path: &str,
    alias: LegacyWidgetAlias,
    capabilities: &[String],
    node_index: Option<usize>,
    emit_texts: bool,
) -> Result<ComponentEventProgram, Vec<Diagnostic>> {
    with_math_rename(|| {
        compile_component_event_program_inner(
            src,
            module_path,
            alias,
            capabilities,
            node_index,
            emit_texts,
            false,
        )
    })
}

/// PLAN-1097 T-02: the same front door with ONE relaxation — a component with
/// no `model` field is admitted. A stateless component has nothing for the AV
/// state face to observe (that is why the strict entry refuses it and the AV
/// host renders it as a static face), but its view still has text leaves, and
/// AC machine code can evaluate them: init returns 0, seed takes no
/// parameters, and every text leaf is still one function. Used by the
/// loadable-module build (`acmod`) and by nothing else.
pub fn compile_component_event_program_allow_stateless(
    src: &str,
    module_path: &str,
    alias: LegacyWidgetAlias,
    capabilities: &[String],
    node_index: Option<usize>,
    emit_texts: bool,
) -> Result<ComponentEventProgram, Vec<Diagnostic>> {
    with_math_rename(|| {
        compile_component_event_program_inner(
            src,
            module_path,
            alias,
            capabilities,
            node_index,
            emit_texts,
            true,
        )
    })
}

fn scalar_lists_for_node(node: &ComponentNode) -> Vec<bool> {
    node.view_data
        .iter()
        .map(|field| {
            if node
                .handlers
                .iter()
                .flat_map(|handler| &handler.assigns)
                .any(|assign| !assign.bare && assign.field == field.name)
            {
                return false;
            }
            let Some(init) = view_data_init_expr(&field.literal) else {
                return false;
            };
            let ExprKind::ArrayLit(elements) = &init.kind else {
                return false;
            };
            !elements.is_empty()
                && elements.iter().all(|element| {
                    matches!(
                        element.kind,
                        ExprKind::IntLit(_) | ExprKind::BoolLit(_) | ExprKind::StrLit(_)
                    )
                })
        })
        .collect()
}

/// Returns `true` when a single-file component has any non-foreign handler
/// reading non-scalar `view_data` (e.g. `var rows = []`), so the host can
/// route it to the checked package lane instead of dropping those handlers.
pub fn node_needs_package_view_data_lane(node: &ComponentNode) -> bool {
    if node.view_data.is_empty() {
        return false;
    }
    let scalar_lists = scalar_lists_for_node(node);
    node.handlers.iter().any(|handler| {
        !handler.body_foreign
            && handler.channel_calls.is_empty()
            && handler_reads_view_data(&handler.stmts, &node.view_data)
                .into_iter()
                .zip(&scalar_lists)
                .any(|(read, scalar_list)| read && !scalar_list)
    })
}

/// PLAN-1165 B-4: the state-root lane's front door. Same component slice,
/// plus `record` model fields whose leaves are the lane's owned/scalar
/// shapes (the root keeps them per instance; the AV observation channel
/// still packs only int fields).
thread_local! {
    /// PLAN-1165 B-4: inside the state-root lane's front door only,
    /// `record` model fields are part of the slice.
    static ROOT_RECORD_FIELDS: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

fn with_root_record_fields<T>(f: impl FnOnce() -> T) -> T {
    let previous = ROOT_RECORD_FIELDS.with(|flag| flag.replace(true));
    let out = f();
    ROOT_RECORD_FIELDS.with(|flag| flag.set(previous));
    out
}

pub(crate) fn with_root_lane<T>(f: impl FnOnce() -> T) -> T {
    with_root_record_fields(f)
}

fn root_record_fields() -> bool {
    ROOT_RECORD_FIELDS.with(|flag| flag.get())
}

pub fn compile_component_event_program_root(
    src: &str,
    module_path: &str,
    alias: LegacyWidgetAlias,
    capabilities: &[String],
    node_index: Option<usize>,
    emit_texts: bool,
) -> Result<ComponentEventProgram, Vec<Diagnostic>> {
    with_root_record_fields(|| {
        with_math_rename(|| {
            compile_component_event_program_inner(
                src,
                module_path,
                alias,
                capabilities,
                node_index,
                emit_texts,
                true,
            )
        })
    })
}

/// PLAN-1166 T-02: the component event derivation over ONE component node.
///
/// Pure AST work: it generates the cell `store` declarations, the
/// `__age_ev_init`/`__age_ev_seed` entries, one entry per handler and the
/// text-leaf functions, then hands the items back. Name resolution,
/// visibility and module mangling belong to the caller that produced
/// `node` — the single-source lane parses one module, the package lane
/// appends the result to its bound, merged program.
struct DerivedEventItems {
    items: Vec<Item>,
    fields: Vec<(String, String)>,
    handlers: Vec<ComponentEventHandlerOut>,
    text_def_ids: Vec<String>,
    cell_names: Vec<String>,
    text_leaf_count: usize,
    list_fields: Vec<bool>,
    absent_handlers: Vec<(String, String)>,
    hir_profile: SourceProfile,
}

#[allow(clippy::too_many_arguments)]
fn derive_event_items(
    node: &mut ComponentNode,
    base_items: Vec<Item>,
    src: &str,
    record_names: &[String],
    allow_stateless: bool,
    emit_texts: bool,
    static_root: bool,
) -> Result<DerivedEventItems, Vec<Diagnostic>> {
    let items = base_items;
    // PLAN-1273：本单元声明的顶层 `fn`。调用它们的 handler 不再整段缺席
    // ——函数体里的 `Http` 宿主调用在位挂起/恢复。空表时与施工前逐位相同。
    let declared_fns: Vec<String> = items
        .iter()
        .filter_map(|item| match item {
            Item::Fn(f) => Some(f.name.name.clone()),
            _ => None,
        })
        .collect();
    node.declared_fns = declared_fns.clone();
    let queue_lanes = root_record_fields() || allow_stateless;
    // PLAN-1165 B-4: the declared record names the root lane admits as
    // model fields (empty outside that lane). The package lane passes the
    // names across its units; `base_items` carries the single-source ones.
    // Keep both — recomputing from `base_items` alone dropped every package
    // record (023's `st_me User`).
    let record_names: Vec<String> = if root_record_fields() {
        let mut names = record_names.to_vec();
        names.extend(items.iter().filter_map(|item| match item {
            Item::Type(t) => Some(t.name.name.clone()),
            _ => None,
        }));
        names.sort();
        names.dedup();
        names
    } else {
        Vec::new()
    };
    // 字段门（与场景车道同一判：可映射类型 + 至少一字段 + 无重复名）。
    let mut seen_fields: Vec<&str> = Vec::new();
    for f in &node.fields {
        if seen_fields.contains(&f.name.as_str()) {
            return Err(vec![text_diag(
                "source.age.component-duplicate",
                format!("duplicate `model` field `{}`", f.name),
                f.span,
            )]);
        }
        seen_fields.push(&f.name);
    }
    // PLAN-1174: infer bare `[]` list fields on the state-root lane when all
    // handler push/assign sites prove one unique concrete element type.
    infer_bare_list_fields(node, &record_names);
    for f in &node.fields {
        if event_cell_type(f, &record_names).is_none() {
            return Err(vec![text_diag(
                "source.age.component-unsupported",
                format!(
                    "the component slice supports `int`/`i32`/`bool`/`str`/`f32`/`f64` and `[]T`/`[N]T`/`List` model fields; field `{}` is `{}`",
                    f.name, f.ty
                ),
                f.ty_span,
            )]);
        }
    }
    if node.fields.is_empty() && !allow_stateless {
        return Err(vec![text_diag(
            "source.age.component-shape",
            "the component slice requires at least one `model` field to observe",
            node.view.span,
        )]);
    }
    // 重复 `on <Msg>` 具名拒（同场景车道）。
    // PLAN-1097 T-03b: the root/event lane runs every authored handler in
    // declaration order, so two `on Msg` blocks mean both bodies run. Merge
    // them (a silent first-wins would drop behaviour, which is why the
    // component slice refuses); differing parameter or unprojected shapes
    // stay a named refusal. Non-root faces keep the strict gate.
    if root_record_fields() {
        let mut merged: Vec<ComponentHandler> = Vec::with_capacity(node.handlers.len());
        for handler in node.handlers.drain(..) {
            if let Some(existing) = merged.iter_mut().find(|m| m.msg == handler.msg) {
                // Source locations differ by construction. Compare the
                // actual binding names and types, including omitted types.
                let names_match = existing.params.iter().map(|p| &p.0)
                    .eq(handler.params.iter().map(|p| &p.0));
                let annotations_match = existing.param_annotations.iter()
                    .map(|a| a.as_ref().map(|p| &p.0))
                    .eq(handler.param_annotations.iter().map(|a| a.as_ref().map(|p| &p.0)));
                if !names_match
                    || !annotations_match
                    || existing.empty_params != handler.empty_params
                    || existing.unprojected_body
                    || handler.unprojected_body
                {
                    return Err(vec![text_diag(
                        "source.age.component-duplicate",
                        format!(
                            "duplicate `on {}` handler with a different parameter or unprojected \
                             shape; the event lane cannot merge them",
                            handler.msg
                        ),
                        handler.span,
                    )]);
                }
                existing.stmts.extend(handler.stmts);
                existing.assigns.extend(handler.assigns);
                existing.channel_calls.extend(handler.channel_calls);
                existing.body_foreign |= handler.body_foreign;
                existing.from_widget &= handler.from_widget;
                existing.span = existing.span.join(handler.span);
            } else {
                merged.push(handler);
            }
        }
        node.handlers = merged;
    }
    let mut seen_msgs: Vec<String> = Vec::new();
    for h in &node.handlers {
        if seen_msgs.contains(&h.msg) {
            return Err(vec![text_diag(
                "source.age.component-duplicate",
                format!(
                    "duplicate `on {}` handler; the component slice needs one handler per message \
                     (a silent first-wins would drop behaviour)",
                    h.msg
                ),
                h.span,
            )]);
        }
        seen_msgs.push(h.msg.clone());
    }
    // 形参 ↔ 载荷声明级核对 + 通道调用值位拒（同场景车道）。
    check_handler_bindings(node)?;
    validate_channel_value_use(node)?;
    synthesize_view_lambda_handlers(node);
    // The event lane can materialize a scalar list from its literal. Reassigned
    // view data, empty lists, and untyped record rows stay projection-only.
    let scalar_lists = scalar_lists_for_node(node);
    let view_data = &node.view_data;
    let mut pre_absent_handlers: Vec<(String, String)> = Vec::new();
    // PLAN-1273：被遮蔽的函数名调用按施工前处理——域外效果，handler 缺席；而不是
    // 放行后在 lowering 里报错（那会让原本能装载的程序变成编译失败）。判据取保守侧：
    // handler 作用域里有绑定遮蔽了某个已声明函数名，且 handler 的源文本里出现了对
    // 这个名字的裸调用（嵌在赋值右值、实参里的调用都算）。
    if !node.declared_fns.is_empty() {
        let shadow_roots: Vec<String> = node
            .fields
            .iter()
            .map(|field| field.name.clone())
            .chain(node.params.iter().map(|param| param.name.clone()))
            .collect();
        let shadowed: Vec<bool> = node
            .handlers
            .iter()
            .map(|handler| {
                let roots: Vec<String> = shadow_roots
                    .iter()
                    .cloned()
                    .chain(handler.params.iter().map(|(name, _)| name.clone()))
                    .collect();
                let mut bound = roots.clone();
                collect_bound_names(&roots, &handler.stmts, &mut bound);
                let text = src
                    .get(handler.span.start..handler.span.end)
                    .unwrap_or("");
                bound
                    .iter()
                    .any(|name| node.declared_fns.contains(name) && text_calls_bare(text, name))
            })
            .collect();
        for (handler, shadowed) in node.handlers.iter_mut().zip(shadowed) {
            if shadowed {
                handler.body_foreign = true;
            }
        }
    }
    node.handlers.retain(|handler| {
        if handler.body_foreign {
            pre_absent_handlers.push((
                handler.msg.clone(),
                format!(
                    "handler `{}` uses a foreign host effect; the event lane leaves it absent",
                    handler.msg
                ),
            ));
            return false;
        }
        if !handler.channel_calls.is_empty() {
            pre_absent_handlers.push((
                handler.msg.clone(),
                format!(
                    "handler `{}` invokes a widget channel; the event lane leaves it absent",
                    handler.msg
                ),
            ));
            return false;
        }
        if handler_reads_view_data(&handler.stmts, view_data)
            .into_iter()
            .zip(&scalar_lists)
            .any(|(read, scalar_list)| read && !scalar_list)
        {
            pre_absent_handlers.push((
                handler.msg.clone(),
                format!(
                    "handler `{}` reads projection-only view data; the event lane leaves it absent",
                    handler.msg
                ),
            ));
            return false;
        }
        true
    });

    {
        let vd = node.view_data.clone();
        if !vd.is_empty() {
            for h in node.handlers.iter_mut() {
                // PLAN-117：读改写（`.vd` 读 → `local_name(0, vd)`）。
                rewrite_view_data_reads(&mut h.stmts, &vd);
            }
        }
    }
    // Keep the module declarations in scope for the generated event functions,
    // just as the scenario lane does for its generated state functions.
    let mut out_items = items;
    // PLAN-1165 B-4: a record used as a model field keeps owned text in the
    // root lane — the component slice's field mapping (`str` -> owned) applies
    // to its leaves too, so the record's `str` fields are rewritten to
    // `StrOwned` before lowering.
    if root_record_fields() && !record_names.is_empty() {
        for item in out_items.iter_mut() {
            if let Item::Type(t) = item {
                if !record_names.iter().any(|name| t.name.name == *name) {
                    continue;
                }
                for field in t.fields.iter_mut() {
                    if let TypeRef::Builtin(TypeWord::Str) = field.ty.kind {
                        field.ty.kind = TypeRef::Builtin(TypeWord::StrOwned);
                    }
                }
            }
        }
    }
    // PLAN-131 T-21：源里用到 `math.` 时嫁接 AGE 数学库（与包面 `std::age_math`
    // 同一份源；不用 `math.` 的程序逐字节不变）。
    // 只在源里真的调用了登记名时嫁接（注释或字符串里的 `math.` 不算）。
    let (_, math_names) = age_math_graft();
    let math_used: Vec<String> = math_names
        .iter()
        .filter(|n| src.contains(&format!("math.{n}(")))
        .cloned()
        .collect();
    if !math_used.is_empty() {
        out_items.extend(age_math_graft_items(&math_used)?);
    }
    // PLAN-1097 T-03b（019/023 导航、028 组件回调）：the state-root/
    // loadable-module lanes carry host-effect requests as per-dispatch
    // queues. Give the node a hidden `List<str>` cell per requested queue so
    // the host can read the requests back; the event functions commit it
    // with the rest of the model fields. Appended **after** the handler
    // set is final (view lambdas become hidden handlers above, and 028's
    // outbound messages all live in lambda bodies).
    if queue_lanes {
        let span = node.span;
        let mut queues: Vec<&str> = Vec::new();
        if outbound::has_navigation(node) {
            queues.push(outbound::NAVIGATION_FIELD);
        }
        if outbound::has_messages(node) {
            queues.push(outbound::FIELD);
        }
        if outbound::has_focus(node) {
            queues.push(outbound::FOCUS_FIELD);
        }
        for queue in queues {
            node.fields.push(ComponentField {
                name: queue.to_string(),
                ty: "List".to_string(),
                ty_span: span,
                collection_type: Some(TypeAnn {
                    kind: TypeRef::Generic {
                        name: Ident {
                            name: "List".to_string(),
                            span,
                        },
                        args: vec![TypeAnn {
                            kind: TypeRef::Builtin(TypeWord::StrOwned),
                            span,
                        }],
                    },
                    span,
                }),
                init: Expr {
                    kind: ExprKind::ArrayLit(Vec::new()),
                    span,
                },
                mutable: true,
                span,
            });
        }
    }
    // (1) 字段 cell（store 声明只注册访问子伪签名；真实初值由 init 写入，
    //     声明占位值取该类型的零值）。
    for f in &node.fields {
        let ty = event_cell_type(f, &record_names).expect("field gate passed");
        let placeholder = cell_placeholder(f, &ty).expect("field gate passed");
        out_items.push(Item::Store(crate::source::ast::StoreItem {
            name: Ident {
                name: event_cell_name(&f.name),
                span: f.span,
            },
            ty: ty.clone(),
            value: placeholder,
            span: f.span,
        }));
    }
    // A list cell is any list the gate admitted: `List<T>` through
    // `model_type`, or (state-root lane) the `[]T`/`[N]T`/`List` spellings the
    // package page carries in its collection annotation. Both must skip the
    // seed: the collection has no scalar parameter, and a half-detected list
    // (admitted cell, missing seed value) would be a gate/seed disagreement.
    let list_fields: Vec<bool> = node
        .fields
        .iter()
        .map(|f| {
            event_list_type(f).is_some()
                || (root_record_fields()
                    && (model_list_type(f).is_some()
                        || root_option_ann(f, &record_names).is_some()))
        })
        .collect();
    // PLAN-1165 B-4 / PLAN-1174: a record or optional field is not a seed
    // parameter (written by the init/handler surface, like a list).
    let record_fields: Vec<bool> = node
        .fields
        .iter()
        .map(|f| {
            matches!(
                event_cell_type(f, &record_names).map(|ty| ty.kind),
                Some(TypeRef::Record(_) | TypeRef::Optional(_))
            )
        })
        .collect();
    // (2) `__age_ev_init()`：写声明初值（字段声明序；初值表达式里的字段引用
    //     按声明序读 cell——与场景车道的局部序求值同构）。
    {
        let mut stmts = Vec::new();
        for (i, f) in node.fields.iter().enumerate() {
            if let Some(ty) = event_list_type(f) {
                let init = rename_expr(&f.init, FieldBinding::GlobalCell, &node.fields)?;
                let local = format!("__age_ev_il_{i}");
                stmts.extend(list_init_stmts(f, &ty, &local, init).expect("field gate passed"));
                stmts.push(cell_set_stmt(
                    &format!("__age_ev_is_{i}"),
                    &f.name,
                    Expr {
                        span: f.span,
                        kind: ExprKind::Var(Ident {
                            name: local,
                            span: f.span,
                        }),
                    },
                    f.span,
                ));
                continue;
            }
            let init = rename_expr(
                &double_field_init(f, &f.init, src),
                FieldBinding::GlobalCell,
                &node.fields,
            )?;
            stmts.push(cell_set_stmt(
                &format!("__age_ev_iw_{i}"),
                &f.name,
                init,
                f.span,
            ));
        }
        stmts.push(Stmt::Return {
            value: zero_literal(TypeWord::I32, node.span),
            span: node.span,
        });
        out_items.push(Item::Fn(FnItem {
            name: Ident {
                name: "__age_ev_init".to_string(),
                span: node.span,
            },
            type_params: Vec::new(),
            params: Vec::new(),
            ret: TypeAnn {
                kind: TypeRef::Builtin(TypeWord::I32),
                span: node.span,
            },
            body: Block {
                stmts,
                span: node.span,
            },
            span: node.span,
            receiver: crate::source::ast::Receiver::Free,
            owner: None,
            script: false,
            proto: false,
            test_attribute: None,
        }));
    }
    // (3) `__age_ev_seed(<字段形参…>)`：全量覆盖（形参=字段声明序；owned str
    //     按 move 形参——与 handler 载荷同一纪律）。
    {
        let mut params = Vec::new();
        let mut stmts = Vec::new();
        for (i, f) in node.fields.iter().enumerate() {
            // PLAN-131 T-20：列表字段不进 seed（形参只收标量，下标保持字段序）；
            // PLAN-1165 B-4：record 字段同理。
            if list_fields[i] || record_fields[i] {
                continue;
            }
            // The gate above admits exactly the scalar cells; a field that
            // reaches here without one is refused by name, never panicked on.
            let Some(ty) = field_type(f) else {
                return Err(vec![text_diag(
                    "source.age.component-unsupported",
                    format!(
                        "the component slice supports `int`/`i32`/`bool`/`str`/`f32`/`f64` and `[]T`/`[N]T`/`List` model fields; field `{}` is `{}`",
                        f.name, f.ty
                    ),
                    f.ty_span,
                )]);
            };
            // PLAN-1106：str 字段种子同样按借用 `str` 形参 + 一次 clone 落
            // owned 局部（入口准入同 handler 载荷）。
            let borrowed_str = matches!(ty, TypeWord::StrOwned);
            let param_ty = if borrowed_str { TypeWord::Str } else { ty };
            params.push(crate::source::ast::Param {
                name: Ident {
                    name: format!("__age_ev_p{i}"),
                    span: f.span,
                },
                ty: TypeAnn {
                    kind: TypeRef::Builtin(param_ty),
                    span: f.ty_span,
                },
                mode: crate::source::ast::ParamMode::Default,
                default: None,
                span: f.span,
            });
            let value = if borrowed_str {
                Expr {
                    span: f.span,
                    kind: ExprKind::Method {
                        recv: Box::new(Expr {
                            span: f.span,
                            kind: ExprKind::Var(Ident {
                                name: format!("__age_ev_p{i}"),
                                span: f.span,
                            }),
                        }),
                        name: Ident {
                            name: "clone".to_string(),
                            span: f.span,
                        },
                        args: Vec::new(),
                    },
                }
            } else {
                Expr {
                    span: f.span,
                    kind: ExprKind::Var(Ident {
                        name: format!("__age_ev_p{i}"),
                        span: f.span,
                    }),
                }
            };
            stmts.push(cell_set_stmt(
                &format!("__age_ev_sw_{i}"),
                &f.name,
                value,
                f.span,
            ));
        }
        stmts.push(Stmt::Return {
            value: zero_literal(TypeWord::I32, node.span),
            span: node.span,
        });
        out_items.push(Item::Fn(FnItem {
            name: Ident {
                name: "__age_ev_seed".to_string(),
                span: node.span,
            },
            type_params: Vec::new(),
            params,
            ret: TypeAnn {
                kind: TypeRef::Builtin(TypeWord::I32),
                span: node.span,
            },
            body: Block {
                stmts,
                span: node.span,
            },
            span: node.span,
            receiver: crate::source::ast::Receiver::Free,
            owner: None,
            script: false,
            proto: false,
            test_attribute: None,
        }));
    }
    // (4) 每 handler 一个单事件入口：载入 cell → hook_stmts_lower（同一脱糖）
    //     → 统一提交全部 cell → 返回 0。
    let mut handlers_out = Vec::new();
    // PLAN-131 T-20：载荷槽不可绑定的 handler **缺席**（不铸入口），与场景车道
    // “载荷不可承载 ⇒ 该 handler 不铸、fail-closed”同一纪律；此前这里是整程序
    // 拒绝，一条带记录载荷的 handler 会让其余可执行 handler 一起消失。缺席
    // 的消息与原因进 `absent_handlers`，派发时具名拒绝。
    let mut absent_handlers: Vec<(String, String)> = pre_absent_handlers;
    struct PendingEventHandler {
        msg: String,
        payload: Vec<String>,
        fn_name: String,
        params: Vec<crate::source::ast::Param>,
        stmts: Vec<Stmt>,
        queues: Vec<String>,
        requests: bool,
        touched_fields: Vec<ComponentField>,
        span: Span,
    }
    let mut pending_handlers: Vec<PendingEventHandler> = Vec::new();
    'handler: for (hi, h) in node.handlers.iter().enumerate() {
        // PLAN-1097 T-03b P-04: a handler whose body is a foreign host effect
        // is **absent** on this lane — the AV and Vue lanes record the same
        // rows as "not applicable" (m2-autoui D-④-4, 2026-11-19 ruling).
        // `print`/`toast` are projected as effects (named explicitly); other
        // foreign bodies arrive through `body_foreign`. Do not mint an entry
        // that would call an unknown function; dispatch refuses the message.
        if h.body_foreign || h.unprojected_body || has_unavailable_effect(&h.stmts, static_root) {
            absent_handlers.push((
                h.msg.clone(),
                format!(
                    "handler `{}` uses a foreign host effect; the event lane leaves it absent \
                     (the AV/Vue contract records the same row as not applicable)",
                    h.msg
                ),
            ));
            continue 'handler;
        }
        let variant = node.messages.iter().find(|v| v.name == h.msg);
        let payload = variant
            .map(|v| v.payload.iter().map(|s| s.to_string()).collect::<Vec<_>>())
            .unwrap_or_default();
        let mut params = Vec::new();
        let mut param_locals: Vec<(String, String, Span)> = Vec::new();
        let mut entry_payload = Vec::new();
        let mut vector_locals = Vec::new();
        let entry_lambda = h.msg.starts_with(VIEW_LAMBDA_MSG_PREFIX);
        let interaction_raycast = root_record_fields()
            && super::age_resources::is_raycast_message(&h.msg);
        for (pi, ((name, p_span), spelling)) in h.params.iter().zip(payload.iter()).enumerate() {
            if interaction_raycast
                && spelling == "Vec3"
                && node.payload_records.iter().any(|ty| ty == spelling)
            {
                use crate::source::ast::{NamedCtorField, Param, ParamMode};
                let span = *p_span;
                let local = format!("__age_ev_a_{hi}_{pi}");
                let fields = ["x", "y", "z"].into_iter().map(|axis| {
                    let id = Ident { name: format!("{local}_{axis}"), span };
                    params.push(Param {
                        name: id.clone(),
                        ty: TypeAnn { kind: TypeRef::Builtin(TypeWord::Float), span },
                        mode: ParamMode::Default,
                        default: None,
                        span,
                    });
                    entry_payload.push("float".to_owned());
                    NamedCtorField {
                        name: Ident { name: axis.into(), span },
                        value: Expr { kind: ExprKind::Var(id), span },
                        span,
                    }
                }).collect();
                let ty = Ident { name: spelling.clone(), span };
                vector_locals.push(Stmt::Let {
                    kw: span,
                    name: Ident { name: local.clone(), span },
                    ann: Some(TypeAnn { kind: TypeRef::Record(ty.clone()), span }),
                    mutable: false,
                    value: Expr { kind: ExprKind::CtorNamed { ty, args: Vec::new(), fields }, span },
                    span,
                });
                param_locals.push((name.clone(), local, span));
                continue;
            }
            entry_payload.push(spelling.clone());
            let ty = if entry_lambda {
                field_payload_type(spelling)
            } else {
                payload_type(spelling)
            };
            let record_payload = ty.is_none()
                && root_record_fields()
                && payload.len() == 1
                && (record_names.iter().any(|r| r == spelling)
                    || node.payload_records.iter().any(|r| r == spelling));
            let Some(ty) = ty else {
                // PLAN-1190 (W2 027): a declared record payload (e.g. `DirListing`)
                // binds on the root-mode event lane as a by-value `Record` parameter;
                // the AC transaction wrapper decodes a lossless binary wire buffer.
                if record_payload {
                    let local = format!("__age_ev_a_{hi}_{pi}");
                    params.push(crate::source::ast::Param {
                        name: Ident {
                            name: local.clone(),
                            span: *p_span,
                        },
                        ty: TypeAnn {
                            kind: TypeRef::Record(Ident {
                                name: spelling.clone(),
                                span: *p_span,
                            }),
                            span: *p_span,
                        },
                        mode: crate::source::ast::ParamMode::Default,
                        default: None,
                        span: *p_span,
                    });
                    param_locals.push((name.clone(), local, *p_span));
                    continue;
                }
                absent_handlers.push((
                    h.msg.clone(),
                    format!(
                        "handler `{}` payload slot #{pi} carries type `{spelling}`, which the \
                         event lane cannot bind",
                        h.msg
                    ),
                ));
                continue 'handler;
            };
            // PLAN-1106：str 载荷按**借用** `str` 形参铸造（执行器入口准入
            // 只接纳 StrView 实参——owned `Str` 不能作入口实参），随后一次
            // `.clone()` 落 owned 卫生局部；体内引用（含写入 owned 字段）都
            // 走该局部——与场景车道的 owned 载荷局部同语义。
            let borrowed_str = matches!(ty, TypeWord::StrOwned);
            let param_ty = if borrowed_str { TypeWord::Str } else { ty };
            let local = format!("__age_ev_a_{hi}_{pi}");
            params.push(crate::source::ast::Param {
                name: Ident {
                    name: local.clone(),
                    span: *p_span,
                },
                ty: TypeAnn {
                    kind: TypeRef::Builtin(param_ty),
                    span: *p_span,
                },
                mode: crate::source::ast::ParamMode::Default,
                default: None,
                span: *p_span,
            });
            param_locals.push((
                name.clone(),
                if borrowed_str {
                    format!("__age_ev_ac_{hi}_{pi}")
                } else {
                    local
                },
                *p_span,
            ));
        }
        let mut prefix_stmts = vector_locals;
        // 借用 str 形参 → owned 卫生局部（一次 clone；后续读写均用局部）。
        for (pi, ((_name, p_span), spelling)) in h.params.iter().zip(payload.iter()).enumerate() {
            if payload_type(spelling) == Some(TypeWord::StrOwned) {
                prefix_stmts.push(Stmt::Let {
                    kw: *p_span,
                    name: Ident {
                        name: format!("__age_ev_ac_{hi}_{pi}"),
                        span: *p_span,
                    },
                    ann: Some(TypeAnn {
                        kind: TypeRef::Builtin(TypeWord::StrOwned),
                        span: *p_span,
                    }),
                    mutable: false,
                    value: Expr {
                        span: *p_span,
                        kind: ExprKind::Method {
                            recv: Box::new(Expr {
                                span: *p_span,
                                kind: ExprKind::Var(Ident {
                                    name: format!("__age_ev_a_{hi}_{pi}"),
                                    span: *p_span,
                                }),
                            }),
                            name: Ident {
                                name: "clone".to_string(),
                                span: *p_span,
                            },
                            args: Vec::new(),
                        },
                    },
                    span: *p_span,
                });
            }
        }
        // 先生成 handler 体语句，再只为体中实际引用的模型字段（含队列）
        // 发射载入、store-call 刷新/重载与写回，避免 N_handlers × N_fields 膨胀。
        let mut body_stmts = Vec::new();
        // PLAN-117（round-22）：view-data 字段的**读物化 Let**——handler
        // 入口把初值字面量物化为只读局部（与 rewrite_view_data_reads 的
        // 读改写对应；写侧 PLAN-106 收据跳过不变）。
        // PLAN-117（round-26）：物化按需——只发**被本 handler 读**的字段
        // （纯写/零读的 handler 不携带集合初值，文档保持文本域）。
        let vd_reads = handler_reads_view_data(&h.stmts, &node.view_data);
        for (vd_i, vd) in node.view_data.iter().enumerate() {
            if !vd_reads[vd_i] {
                continue;
            }
            if let Some(init) = view_data_init_expr(&vd.literal) {
                body_stmts.push(Stmt::Let {
                    kw: vd.span,
                    name: Ident {
                        name: local_name(0, &vd.name),
                        span: vd.span,
                    },
                    ann: None,
                    mutable: false,
                    value: init,
                    span: vd.span,
                });
            }
        }
        // 业务语句：与场景重放/检查函数共用同一条脱糖（无第二求值器）。
        // PLAN-1097 T-03b：navigation requests queue per dispatch; the
        // hidden model cell is committed with the rest of the fields.
        let nav_requests = queue_lanes && outbound::has_navigation(node);
        let outbound_requests = queue_lanes && outbound::has_messages(node);
        let focus_requests = queue_lanes && outbound::has_focus(node);
        let mut queues: Vec<&str> = Vec::new();
        if outbound_requests {
            queues.push(outbound::FIELD);
        }
        if focus_requests {
            queues.push(outbound::FOCUS_FIELD);
        }
        if nav_requests {
            queues.push(outbound::NAVIGATION_FIELD);
        }
        for queue in queues.iter().filter(|_| !static_root) {
            body_stmts.push(outbound::empty_queue(queue, h.span));
        }
        let mut hook_locals = HandlerLocals::default();
        // Static package handlers already have checked callable entries.
        // Use the package dispatch protocol instead of copying a full body
        // into each caller. The recursion check remains in hook_stmts_lower.
        hook_locals.static_dispatch = static_root;
        if hook_locals.static_dispatch {
            hook_locals.owner_ordinal = Some(hi);
        }
        hook_locals.allow_navigation = nav_requests;
        hook_locals.allow_outbound = outbound_requests;
        hook_locals.allow_focus = focus_requests;
        hook_handler_lower(
            FieldBinding::Local(0),
            hi,
            &node,
            &h.stmts,
            &param_locals,
            &mut body_stmts,
            &mut hook_locals,
        )?;
        for queue in queues.iter().filter(|_| !static_root) {
            // Copy the per-dispatch queue into the hidden model local; the
            // commit loop below writes it to the queue cell.
            body_stmts.push(Stmt::Assign {
                target: crate::source::ast::AssignTarget {
                    base: Ident {
                        name: event_field_local(queue),
                        span: h.span,
                    },
                    path: Vec::new(),
                },
                value: Expr {
                    kind: ExprKind::Var(Ident {
                        name: queue.to_string(),
                        span: h.span,
                    }),
                    span: h.span,
                },
                span: h.span,
            });
        }
        // Static root queues are write-only dispatch results. Analyze the
        // lowered body before creating their prologue and epilogue, so an
        // inlined send in a try block participates just like a direct one.
        let mut refs = EventLocalRefs::default();
        collect_stmts_local_refs(&body_stmts, &mut refs);
        let requests = !static_root || queues.iter().any(|q| refs.used.contains(*q));
        let touched_fields: Vec<(usize, ComponentField)> = node
            .fields
            .iter()
            .enumerate()
            .filter(|(_, f)| refs.used.contains(&event_field_local(&f.name)))
            .map(|(i, f)| (i, f.clone()))
            .collect();
        let mut stmts = prefix_stmts;
        // 载入：仅本 handler 触及的字段（cell 纯读）。
        for (_, f) in &touched_fields {
            let ty = event_cell_type(f, &record_names).expect("field gate passed");
            stmts.push(Stmt::Let {
                kw: f.span,
                name: Ident {
                    name: event_field_local(&f.name),
                    span: f.span,
                },
                ann: Some(ty),
                mutable: true,
                value: cell_get_expr(&f.name, f.span),
                span: f.span,
            });
        }
        stmts.extend(body_stmts);
        // 提交：仅本 handler 触及的字段写回 cell（业务中途 trap ⇒ 不达此处 ⇒ 旧态保留）。
        for (i, f) in &touched_fields {
            // A read-only scalar/text local is already current. A nested
            // handler commits its own writes and the caller reloads them.
            // Retain writeback for all aggregates and aliasable references.
            if static_root && !refs.assigned.contains(&event_field_local(&f.name))
                && matches!(event_cell_type(f, &record_names).unwrap().kind,
                    TypeRef::Builtin(TypeWord::I32 | TypeWord::I64 | TypeWord::Bool
                        | TypeWord::Float | TypeWord::StrOwned))
            {
                continue;
            }
            stmts.push(cell_set_stmt(
                &format!("__age_ev_ow_{i}"),
                &f.name,
                Expr {
                    span: f.span,
                    kind: ExprKind::Var(Ident {
                        name: event_field_local(&f.name),
                        span: f.span,
                    }),
                },
                f.span,
            ));
        }
        stmts.push(Stmt::Return {
            value: zero_literal(TypeWord::I32, h.span),
            span: h.span,
        });
        // Lifecycle messages keep their dotted source spelling in the receipt.
        // Generated Atom identifiers cannot contain dots, and a user message
        // such as Life_Tick must remain distinct from Life.Tick.
        let fn_name = if h.msg.contains('.') {
            format!("__age_ev_lifecycle_{hi}")
        } else {
            format!("__age_ev_on_{}", h.msg)
        };
        pending_handlers.push(PendingEventHandler {
            msg: h.msg.clone(),
            payload: if interaction_raycast { entry_payload } else { payload },
            fn_name,
            params,
            stmts,
            queues: queues.iter().map(|q| (*q).to_string()).collect(),
            requests,
            touched_fields: touched_fields.into_iter().map(|(_, f)| f).collect(),
            span: h.span,
        });
    }
    // PLAN-1217: expand `__age_store_call_<Msg>(args...)` markers on the event
    // lane (mirrors `age_package/widget_runtime.rs`), dropping any caller whose
    // target handler was marked absent above (fixpoint).
    fn collect_store_call_targets(stmts: &[Stmt], out: &mut Vec<String>) {
        for stmt in stmts {
            match stmt {
                Stmt::If { then, els, .. } => {
                    collect_store_call_targets(&then.stmts, out);
                    if let Some(els) = els {
                        collect_store_call_targets(&els.stmts, out);
                    }
                }
                Stmt::While { body, .. } | Stmt::Loop { body, .. } | Stmt::ForIn { body, .. } => {
                    collect_store_call_targets(&body.stmts, out);
                }
                Stmt::Try {
                    body,
                    catch,
                    finally,
                    ..
                } => {
                    collect_store_call_targets(&body.stmts, out);
                    if let Some(catch) = catch {
                        collect_store_call_targets(&catch.body.stmts, out);
                    }
                    if let Some(finally) = finally {
                        collect_store_call_targets(&finally.stmts, out);
                    }
                }
                Stmt::ExprStmt { value, .. } => {
                    if let ExprKind::Call { callee, .. } = &value.kind {
                        if let Some(target_msg) = callee.name.strip_prefix(STORE_CALL_MARKER) {
                            out.push(target_msg.to_string());
                        }
                    }
                }
                _ => {}
            }
        }
    }
    loop {
        let live_msgs: std::collections::BTreeSet<String> =
            pending_handlers.iter().map(|h| h.msg.clone()).collect();
        let mut dropped = false;
        let mut kept = Vec::with_capacity(pending_handlers.len());
        for handler in pending_handlers {
            let mut targets = Vec::new();
            collect_store_call_targets(&handler.stmts, &mut targets);
            if let Some(missing) = targets.into_iter().find(|t| !live_msgs.contains(t)) {
                absent_handlers.push((
                    handler.msg,
                    format!(
                        "handler calls store message `{missing}`, which is absent on the event lane"
                    ),
                ));
                dropped = true;
            } else {
                kept.push(handler);
            }
        }
        pending_handlers = kept;
        if !dropped {
            break;
        }
    }
    // A nested dispatch can only observe or change a local through the
    // shared cells it references transitively. Preserve queue protocol and
    // the full caller commit at handler exit. The fixpoint also covers
    // store cycles and intervening handlers that never read the field.
    type SyncFields = std::collections::BTreeSet<String>;
    struct DispatchTarget {
        name: String,
        params: Vec<TypeAnn>,
        sync: Option<SyncFields>,
        requests: bool,
    }
    type Targets = std::collections::BTreeMap<String, DispatchTarget>;
    let mut store_targets: Targets = pending_handlers.iter().map(|h| {
        let sync = static_root.then(|| h.touched_fields.iter().map(|f| f.name.clone()).collect());
        (h.msg.clone(), DispatchTarget {
            name: h.fn_name.clone(),
            params: h.params.iter().map(|p| p.ty.clone()).collect(),
            sync,
            requests: h.requests,
        })
    }).collect();
    if static_root {
        let mut callers = std::collections::BTreeMap::<String, Vec<String>>::new();
        for h in &pending_handlers {
            let mut calls = Vec::new();
            collect_store_call_targets(&h.stmts, &mut calls);
            for msg in calls {
                callers.entry(msg).or_default().push(h.msg.clone());
            }
        }
        let mut todo: SyncFields = callers.keys().cloned().collect();
        while let Some(msg) = todo.pop_first() {
            let fields = store_targets[&msg].sync.clone().unwrap();
            let requests = store_targets[&msg].requests;
            for caller in callers.get(&msg).into_iter().flatten() {
                let target = store_targets.get_mut(caller).unwrap();
                let changed = requests && !target.requests;
                target.requests |= requests;
                let used = target.sync.as_mut().unwrap();
                let old = used.len();
                used.extend(fields.iter().cloned());
                if changed || used.len() != old {
                    todo.insert(caller.clone());
                }
            }
        }
    }
    fn expand_event_store_call_markers(
        stmts: &mut Vec<Stmt>,
        fields: &[ComponentField],
        queues: &[String],
        targets: &Targets,
        seq: &mut usize,
    ) {
        let mut out = Vec::with_capacity(stmts.len());
        for mut stmt in stmts.drain(..) {
            match &mut stmt {
                Stmt::If { then, els, .. } => {
                    expand_event_store_call_markers(&mut then.stmts, fields, queues, targets, seq);
                    if let Some(els) = els {
                        expand_event_store_call_markers(&mut els.stmts, fields, queues, targets, seq);
                    }
                }
                Stmt::While { body, .. } | Stmt::Loop { body, .. } | Stmt::ForIn { body, .. } => {
                    expand_event_store_call_markers(&mut body.stmts, fields, queues, targets, seq);
                }
                Stmt::Try {
                    body,
                    catch,
                    finally,
                    ..
                } => {
                    expand_event_store_call_markers(&mut body.stmts, fields, queues, targets, seq);
                    if let Some(catch) = catch {
                        expand_event_store_call_markers(&mut catch.body.stmts, fields, queues, targets, seq);
                    }
                    if let Some(finally) = finally {
                        expand_event_store_call_markers(&mut finally.stmts, fields, queues, targets, seq);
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
                        .map(|target| (target, args.clone(), *span))
                } else {
                    None
                }
            } else {
                None
            };
            let Some((target, args, span)) = replacement else {
                out.push(stmt);
                continue;
            };
            let call_id = *seq;
            *seq += 1;
            let mut call_args = Vec::with_capacity(args.len());
            for (ai, arg) in args.into_iter().enumerate() {
                let expr = match arg {
                    crate::source::ast::Arg::Pos(e)
                    | crate::source::ast::Arg::MovePos(e)
                    | crate::source::ast::Arg::Named { value: e, .. } => e,
                };
                let local_ident = Ident {
                    name: format!("__age_ev_sc_a_{call_id}_{ai}"),
                    span,
                };
                out.push(Stmt::Let {
                    kw: span,
                    name: local_ident.clone(),
                    ann: target.params.get(ai).cloned(),
                    mutable: false,
                    value: expr,
                    span,
                });
                call_args.push(crate::source::ast::Arg::Pos(Expr {
                    span,
                    kind: ExprKind::Var(local_ident),
                }));
            }
            // Static callees allocate fresh locals for the requests they
            // can produce. No caller seed or merge of an empty result.
            let queues = if target.requests { queues } else { &[] };
            for queue in queues.iter().filter(|_| target.sync.is_none()) {
                // Seed callee with an empty queue so the caller's accumulated queue
                // is preserved and callee emissions are appended after return.
                out.push(Stmt::Assign {
                    target: crate::source::ast::AssignTarget {
                        base: Ident {
                            name: event_field_local(queue),
                            span,
                        },
                        path: Vec::new(),
                    },
                    value: Expr {
                        span,
                        kind: ExprKind::ArrayLit(Vec::new()),
                    },
                    span,
                });
            }
            let share = |f: &ComponentField| {
                target.sync.as_ref().is_none_or(|used| used.contains(&f.name))
                    || queues.contains(&f.name)
            };
            for (fi, f) in fields.iter().enumerate().filter(|(_, f)| share(f)) {
                out.push(cell_set_stmt(
                    &format!("__age_ev_sc_w_{call_id}_{fi}"),
                    &f.name,
                    Expr {
                        span,
                        kind: ExprKind::Var(Ident {
                            name: event_field_local(&f.name),
                            span,
                        }),
                    },
                    span,
                ));
            }
            out.push(Stmt::Let {
                kw: span,
                name: Ident {
                    name: format!("__age_ev_sc_r_{call_id}"),
                    span,
                },
                ann: Some(TypeAnn {
                    kind: TypeRef::Builtin(TypeWord::I32),
                    span,
                }),
                mutable: false,
                value: Expr {
                    span,
                    kind: ExprKind::Call {
                        callee: Ident {
                            name: target.name.clone(),
                            span,
                        },
                        args: call_args,
                    },
                },
                span,
            });
            for f in fields.iter().filter(|f| share(f)) {
                out.push(Stmt::Assign {
                    target: crate::source::ast::AssignTarget {
                        base: Ident {
                            name: event_field_local(&f.name),
                            span,
                        },
                        path: Vec::new(),
                    },
                    value: cell_get_expr(&f.name, span),
                    span,
                });
            }
            for (qi, queue) in queues.iter().enumerate() {
                let item_ident = Ident {
                    name: format!("__age_ev_sc_qi_{call_id}_{qi}"),
                    span,
                };
                out.push(Stmt::ForIn {
                    var: item_ident.clone(),
                    value: None,
                    iter: cell_get_expr(queue, span),
                    body: Block {
                        stmts: vec![Stmt::ExprStmt {
                            span,
                            value: Expr {
                                span,
                                kind: ExprKind::MethodCall {
                                    recv: Box::new(Expr {
                                        span,
                                        kind: ExprKind::Var(Ident {
                                            name: queue.clone(),
                                            span,
                                        }),
                                    }),
                                    name: Ident {
                                        name: "push".into(),
                                        span,
                                    },
                                    args: vec![crate::source::ast::Arg::Pos(Expr {
                                        span,
                                        kind: ExprKind::Method {
                                            recv: Box::new(Expr {
                                                span,
                                                kind: ExprKind::Var(item_ident),
                                            }),
                                            name: Ident {
                                                name: "clone".into(),
                                                span,
                                            },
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
    let mut has_reset = false;
    for mut handler in pending_handlers {
        let mut seq = 0usize;
        expand_event_store_call_markers(
            &mut handler.stmts,
            &handler.touched_fields,
            &handler.queues,
            &store_targets,
            &mut seq,
        );
        if static_root && !handler.queues.is_empty() {
            // Every successful external dispatch publishes fresh queues,
            // including an empty result for a quiet handler. Keep that
            // publication inside the transaction and share its code across
            // quiet handlers. A trap or suspension never reaches this call.
            const RESET: &str = "__age_ev_reset_requests";
            let span = handler.span;
            let empty = || handler.queues.iter().map(|q| outbound::empty_queue(q, span));
            let publish = || handler.queues.iter().enumerate().map(|(i, q)| {
                cell_set_stmt(
                    &format!("__age_ev_publish_{i}"),
                    q,
                    Expr {
                        kind: ExprKind::Var(Ident { name: q.clone(), span }),
                        span,
                    },
                    span,
                )
            });
            let ret = handler.stmts.pop().expect("generated handler return");
            if store_targets[&handler.msg].requests {
                handler.stmts.splice(..0, empty());
                handler.stmts.extend(publish());
                handler.stmts.push(ret);
            } else {
                if !has_reset {
                    let stmts = empty().chain(publish()).chain([ret]).collect();
                    out_items.push(Item::Fn(FnItem {
                        name: Ident { name: RESET.into(), span },
                        type_params: Vec::new(),
                        params: Vec::new(),
                        ret: TypeAnn { kind: TypeRef::Builtin(TypeWord::I32), span },
                        body: Block { stmts, span },
                        span,
                        receiver: crate::source::ast::Receiver::Free,
                        owner: None,
                        script: false,
                        proto: false,
                        test_attribute: None,
                    }));
                    has_reset = true;
                }
                handler.stmts.push(Stmt::Return {
                    value: Expr {
                        kind: ExprKind::Call {
                            callee: Ident { name: RESET.into(), span },
                            args: Vec::new(),
                        },
                        span,
                    },
                    span,
                });
            }
        }
        out_items.push(Item::Fn(FnItem {
            name: Ident {
                name: handler.fn_name.clone(),
                span: handler.span,
            },
            type_params: Vec::new(),
            params: handler.params,
            ret: TypeAnn {
                kind: TypeRef::Builtin(TypeWord::I32),
                span: handler.span,
            },
            body: Block {
                stmts: handler.stmts,
                span: handler.span,
            },
            span: handler.span,
            receiver: crate::source::ast::Receiver::Free,
            owner: None,
            script: false,
            proto: false,
            test_attribute: None,
        }));
        let def_id = super::adapter::free_fn_def_id(&handler.fn_name);
        handlers_out.push(ComponentEventHandlerOut {
            msg: handler.msg,
            payload: handler.payload,
            fn_name: handler.fn_name,
            def_id,
        });
    }
    let materializes_view_data = node.handlers.iter().any(|h| {
        let reads = handler_reads_view_data(&h.stmts, &node.view_data);
        reads.into_iter().any(|read| read)
    });
    let handler_collections = node.handlers.iter().any(|h| {
        h.stmts
            .iter()
            .any(|s| event_stmt_collections(s, &node.view_data))
    });
    let has_list_fields = list_fields.iter().any(|b| *b);
    // PLAN-131 T-20：两种形状要求 Auto profile，与包面同一先例（`age_package.rs`
    // 按需切 Auto profile + `verify_auto_language_age_elem_view`）：
    // ① **列表字段**——cell 是 `store` 项，`List<T>` 注解只在 auto language 面走
    //    collections 类型表（其他面的 `vt_of_ann` 在类型位拒 `type `List<..>``）；
    // ② **带 List 字段的记录**（013 的 `TodoCompletion.rows`）——复合记录字段是
    //    aggregates 面的形状，collections 面具名拒 `source.list-value-context`。
    let record_holds_list = out_items.iter().any(
        |item| matches!(item, Item::Type(t) if t.fields.iter().any(|f| type_ann_holds_list(&f.ty))),
    );
    let has_borrowed_str_param = out_items.iter().any(|item| {
        matches!(
            item,
            Item::Fn(f)
                if f.params
                    .iter()
                    .any(|p| matches!(p.ty.kind, TypeRef::Builtin(TypeWord::Str)))
        )
    }) || node.messages.iter().any(|m| {
        m.payload.iter().any(|p| p == "str")
    });
    let has_console = static_root && node.handlers.iter().any(|handler| {
        has_foreign_effect_builtin(&handler.stmts) && !has_unavailable_effect(&handler.stmts, true)
    });
    let hir_profile = if has_console || record_holds_list
        || has_list_fields
        || ((handler_collections || materializes_view_data) && has_borrowed_str_param)
    {
        SourceProfile::Auto
    } else if handler_collections || materializes_view_data {
        SourceProfile::Collections
    } else {
        SourceProfile::TextRecord
    };
    // (5) 文本叶求值函数（纯读 cell；`emit_texts=false` 跳过——states-only）。
    let mut text_def_ids = Vec::new();
    if emit_texts {
        for (ti, leaf) in node.view.texts.iter().enumerate() {
            let fn_name = format!("__age_ev_text_{ti}");
            // A text leaf over a COMPUTED view-data binding (`pline =>
            // pline_calc(...)`) has no event-lane materialization: the plain
            // handlers get a prologue local, leaves do not. Refuse it by name
            // instead of letting the resolver report `no local named self`.
            if let Some(name) = computed_view_data_leaf(&leaf.expr, node) {
                return Err(vec![text_diag(
                    "source.age.view-data-leaf",
                    format!(
                        "the text leaf reads computed view-data `{name}`; the event lane has no materialization for it yet (boundary)"
                    ),
                    leaf.expr.span,
                )]);
            }
            let bound = rename_expr(&leaf.expr, FieldBinding::GlobalCell, &node.fields)?;
            // PLAN-131 T-20：叶按静态类型选承载，与场景车道同一判——`int` 字段叶
            // 走 `TextDisplay`（此前一律 clone，`view mini` 的 `text .count` 让
            // 整个带文本叶的形态不可编译，程序退到 states-only）；collections /
            // Auto profile 下 owned 文本按值返回。
            out_items.push(Item::Fn(hidden_fn(
                &fn_name,
                &bound,
                leaf.expr.span,
                text_leaf_is_int_field(&leaf.expr, &node.fields)
                    || text_leaf_is_int_param(&leaf.expr, &node.params),
                hir_profile != SourceProfile::TextRecord,
            )));
            text_def_ids.push(super::adapter::free_fn_def_id(&fn_name));
        }
    }
    Ok(DerivedEventItems {
        fields: node
            .fields
            .iter()
            .map(|f| (f.name.clone(), f.ty.clone()))
            .collect(),
        cell_names: node
            .fields
            .iter()
            .map(|f| event_cell_name(&f.name))
            .collect(),
        text_leaf_count: node.view.texts.len(),
        items: out_items,
        handlers: handlers_out,
        text_def_ids,
        list_fields,
        absent_handlers,
        hir_profile,
    })
}

/// PLAN-1166 T-02: the event derivation over a **package-bound** entry
/// component.
///
/// The package lane binds the entry and every `use` module first (visibility,
/// member binding and mangling all happen there); this function then takes the
/// bound entry component — whose references are already rewritten — and runs
/// the SAME derivation the single-source lane uses. The returned items are
/// appended to the bound program by the package tail (`acmod::build_root_package`).
///
/// `units` are the host-resolved module inputs (entry included); `entry` names
/// the entry module key. Returns the derived items, the bound product (its
/// merged program is the base the caller appends to) and the derivation parts.
/// PLAN-1191 F5: selected root component identity and source location inside
/// the entry module (`start..end` byte span and 1-based `line`/`col`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RootComponentLocation {
    pub name: String,
    pub span: Span,
    pub line: u32,
    pub col: u32,
}

/// 1-based `(line, col)` of `byte_offset` in `source` (counting UTF-8 chars
/// after the preceding `\n`, stripping a trailing `\r` if any).
pub fn line_col_at(source: &str, byte_offset: usize) -> (u32, u32) {
    let clamped = byte_offset.min(source.len());
    let mut prefix_end = clamped;
    while prefix_end > 0 && !source.is_char_boundary(prefix_end) {
        prefix_end -= 1;
    }
    let prefix = &source[..prefix_end];
    let line = prefix.bytes().filter(|&b| b == b'\n').count() as u32 + 1;
    let line_start = prefix.rfind('\n').map_or(0, |idx| idx + 1);
    let col = prefix[line_start..].chars().count() as u32 + 1;
    (line, col)
}

pub struct PackageEventDerivation {
    pub items: Vec<Item>,
    pub fields: Vec<(String, String)>,
    pub handlers: Vec<ComponentEventHandlerOut>,
    pub text_def_ids: Vec<String>,
    pub scene_values: Vec<super::age_package::EventSceneValue>,
    pub batch_values: Vec<super::age_package::EventBatchValue>,
    pub cell_names: Vec<String>,
    pub text_leaf_count: usize,
    pub list_fields: Vec<bool>,
    pub absent_handlers: Vec<(String, String)>,
    pub hir_profile: SourceProfile,
    /// PLAN-1191 F5: the selected root component's name and source span in the
    /// entry module so AC receipts can bind root identity for host verification.
    pub root_component: RootComponentLocation,
    /// The bound product (merged program WITHOUT the derived items yet).
    pub product: crate::source::packages::PackagedAge,
    /// The entry module's source text (span re-anchoring / literal rewrite).
    pub entry_src: String,
    /// The bound entry component, kept for callers that need its text fns.
    pub entry_module: String,
    /// The entry module's `use` imports (bind name -> package member).
    pub entry_imports: Vec<crate::source::packages::PackageImport>,
}

pub fn derive_component_event_items_for_package(
    units: &[crate::source::packages::PackageModuleInput],
    entry: &str,
    alias: LegacyWidgetAlias,
    capabilities: &[String],
    node_index: Option<usize>,
    emit_texts: bool,
    entry_node: Option<&str>,
) -> Result<PackageEventDerivation, Vec<Diagnostic>> {
    derive_package_event_items(
        units, entry, alias, capabilities, node_index, emit_texts, entry_node, false,
    )
}

/// Only static hosts observe the final projection after dispatch. Watch
/// assignments, Store events and native requests must run on the actual root
/// through the same checked lane as authored handlers. The widget runtime
/// already schedules watches itself and must not receive extra entries.
fn static_watch_handlers(node: &mut ComponentNode) -> Result<(), Vec<Diagnostic>> {
    for (index, row) in node.members.iter().filter(|row| row.role == "watch").enumerate() {
        let name = format!("AcWatch{index}");
        if node.messages.iter().any(|m| m.name == name) || node.handlers.iter().any(|h| h.msg == name) {
            return Err(vec![text_diag(
                "source.age.component-shape",
                format!("watch #{index} needs reserved static event {name}"),
                row.span,
            )]);
        }
        let Some(stmts) = row.watch_body.clone() else {
            return Err(vec![text_diag(
                "source.age.component-shape",
                format!("watch #{index} did not project an event body"),
                row.span,
            )]);
        };
        let mut assigns = Vec::new();
        lambda_assigns(&stmts, &mut assigns);
        node.messages.push(ComponentMsgVariant {
            name: name.clone(),
            outbound: false,
            payload: Vec::new(),
            span: row.span,
        });
        node.handlers.push(ComponentHandler {
            msg: name,
            params: Vec::new(),
            param_annotations: Vec::new(),
            empty_params: false,
            from_widget: true,
            body_foreign: false,
            unprojected_body: false,
            channel_calls: Vec::new(),
            stmts,
            assigns,
            span: row.span,
        });
    }
    Ok(())
}

#[allow(clippy::too_many_arguments)]
pub(super) fn derive_package_event_items(
    units: &[crate::source::packages::PackageModuleInput],
    entry: &str,
    alias: LegacyWidgetAlias,
    capabilities: &[String],
    node_index: Option<usize>,
    emit_texts: bool,
    entry_node: Option<&str>,
    static_root: bool,
) -> Result<PackageEventDerivation, Vec<Diagnostic>> {
    // 1) Bind exactly as the package lane does (one parse/visibility/mangle).
    let scenario = ComponentScenario {
        instances: 1,
        ops: Vec::new(),
    };
    let mut product = crate::source::packages::bind_packages_age_mode(
        units,
        entry,
        capabilities,
        FrontBudget::WORK_OWNED_64MIB,
        &scenario,
        false,
    )
    .map_err(|failure| {
        let mut diagnostic = failure.diagnostic;
        if failure.module != entry {
            diagnostic.message = format!("module `{}`: {}", failure.module, diagnostic.message);
        }
        vec![diagnostic]
    })?;
    // 2) The compat gate, over the bound components.
    if !alias.is_accept() {
        if let Some(c) = product.age_components.iter().find(|c| c.node.legacy_widget) {
            return Err(vec![text_diag(
                "source.age.legacy-widget",
                "legacy `widget` declarations require the AGE legacy-widget compat config;                  write `node` or enable the compat config explicitly",
                c.node.head_span,
            )]);
        }
    }
    // 3) Pick the entry component.
    //
    // PLAN-1105 T-06: an entry module may declare several components (the
    // PLAN-1101 3D root declares `Platform` and `Marker` ahead of `Game`), so
    // "the entry module's component" is ambiguous. A caller that knows the
    // root names it (`entry_node`); without a name the entry module must
    // declare exactly one component, and an ambiguous module is a NAMED
    // refusal. Silently taking the first one produced a module that built fine
    // but carried no state machine at all.
    let entry_components: Vec<usize> = product
        .age_components
        .iter()
        .enumerate()
        .filter(|(_, c)| c.module == entry)
        .map(|(index, _)| index)
        .collect();
    let entry_index = match (entry_node, entry_components.as_slice()) {
        (Some(name), []) => {
            return Err(vec![text_diag(
                "source.age.component-shape",
                format!("the entry module `{entry}` declares no component (asked for `{name}`)"),
                Span { start: 0, end: 0 },
            )])
        }
        (Some(name), candidates) => {
            // A name must resolve to exactly one component. The binder does not
            // reject two same-named nodes in one module, so a plain "find"
            // would silently take the first — the same class of defect as the
            // unnamed case this selector exists to fix.
            let named: Vec<usize> = candidates
                .iter()
                .copied()
                .filter(|&index| product.age_components[index].node.name.name == name)
                .collect();
            match named.as_slice() {
                [only] => *only,
                [] => {
                    let declared: Vec<&str> = candidates
                        .iter()
                        .map(|&index| product.age_components[index].node.name.name.as_str())
                        .collect();
                    return Err(vec![text_diag(
                        "source.age.component-shape",
                        format!(
                            "the entry module `{entry}` declares no component named `{name}`; \
                             it declares {}",
                            declared.join(", ")
                        ),
                        Span { start: 0, end: 0 },
                    )]);
                }
                many => {
                    return Err(vec![text_diag(
                        "source.age.component-shape",
                        format!(
                            "the entry module `{entry}` declares {} components named `{name}`; \
                             the root must be declared once",
                            many.len()
                        ),
                        product.age_components[many[0]].node.head_span,
                    )]);
                }
            }
        }
        (None, []) => {
            return Err(vec![text_diag(
                "source.age.component-shape",
                format!("the entry module `{entry}` declares no component"),
                Span { start: 0, end: 0 },
            )])
        }
        (None, [only]) => *only,
        (None, many) => {
            let declared: Vec<&str> = many
                .iter()
                .map(|&index| product.age_components[index].node.name.name.as_str())
                .collect();
            return Err(vec![text_diag(
                "source.age.component-shape",
                format!(
                    "the entry module `{entry}` declares {} components ({}); \
                     name the root node",
                    many.len(),
                    declared.join(", ")
                ),
                product.age_components[many[0]].node.head_span,
            )]);
        }
    };
    let mut node = product.age_components[entry_index].node.clone();
    if let Some(index) = node_index {
        if index != 0 {
            return Err(vec![text_diag(
                "source.age.component-shape",
                format!("node index {index} is out of range; the entry module declares one node"),
                node.span,
            )]);
        }
    }
    let entry_module = product.age_components[entry_index].module.clone();
    let entry_imports = product.age_components[entry_index].module_imports.clone();
    let entry_src = units
        .iter()
        .find(|unit| format!("{}::{}", unit.package, unit.id) == entry_module || unit.id == entry)
        .map(|unit| unit.source.clone())
        .unwrap_or_default();
    let root_span = Span {
        start: node.head_span.start,
        end: node.name.span.end.max(node.head_span.end),
    };
    let (root_line, root_col) = line_col_at(&entry_src, root_span.start);
    let root_component = RootComponentLocation {
        name: node.name.name.clone(),
        span: root_span,
        line: root_line,
        col: root_col,
    };
    // 4) The declared record names the root lane admits (across every unit).
    // Take them from the binder's type origins: a package unit with `use`
    // lines or a store body does not parse through the single-source item
    // parser, which silently dropped every record (023's `User` lives in the
    // back.api contract unit, so `st_me User` was refused).
    let mut record_names: Vec<String> = Vec::new();
    if root_record_fields() {
        record_names.extend(product.bound.type_origins.values().map(|(_, _, name)| name.clone()));
        record_names.sort();
        record_names.dedup();
    }
    // 5) Derive on the bound node (its references are already mangled).
    if static_root {
        static_watch_handlers(&mut node)?;
    }
    let derived = derive_event_items(
        &mut node,
        Vec::new(),
        &entry_src,
        &record_names,
        true,
        emit_texts,
        static_root,
    )?;
    let mut derived = derived;
    // The component's synthesized record types (record-list element shapes such
    // as `__age_p_hidden_record_App_0`) are declared in the same items the
    // single-source front door extends; the package lane appends the derived
    // cells/handlers to the bound program instead, so the declarations must
    // travel with them or resolve reports `no record type named …`.
    if !node.inferred_records.is_empty() {
        derived
            .items
            .extend(node.inferred_records.iter().cloned().map(Item::Type));
    }
    let mut scene_values = Vec::new();
    for (read, function) in super::age_package::event_scene_value_functions(&node)? {
        scene_values.push(read);
        derived.items.push(Item::Fn(function));
    }
    let mut batch_values = Vec::new();
    for (batch, function) in super::age_package::event_batch_value_functions(&node)? {
        batch_values.push(batch);
        derived.items.push(Item::Fn(function));
    }
    Ok(PackageEventDerivation {
        items: derived.items,
        fields: derived.fields,
        handlers: derived.handlers,
        text_def_ids: derived.text_def_ids,
        scene_values,
        batch_values,
        cell_names: derived.cell_names,
        text_leaf_count: derived.text_leaf_count,
        list_fields: derived.list_fields,
        absent_handlers: derived.absent_handlers,
        hir_profile: derived.hir_profile,
        root_component,
        product,
        entry_src,
        entry_module,
        entry_imports,
    })
}

fn compile_component_event_program_inner(
    src: &str,
    module_path: &str,
    alias: LegacyWidgetAlias,
    capabilities: &[String],
    node_index: Option<usize>,
    emit_texts: bool,
    allow_stateless: bool,
) -> Result<ComponentEventProgram, Vec<Diagnostic>> {
    let src = &desugar_widget_src(src)?;
    // PLAN-1273：投影之前先登记本单元声明的顶层 `fn` 名——`body_foreign` 在投影
    // 与 store 调用展开里判定，必须与后面的 lowering 看到同一份表。解析失败时
    // 留空表，由下方的正式解析报错。
    let _declared_fns_guard = DeclaredFnsGuard::set(
        parse_program_items(src)
            .unwrap_or_default()
            .into_iter()
            .filter_map(|item| match item {
                Item::Fn(f) => Some(f.name.name.clone()),
                _ => None,
            })
            .collect(),
    );
    let mut candidates = project_component_candidates(src)?;
    if !alias.is_accept() {
        if let Some(n) = candidates.iter().find(|n| n.legacy_widget) {
            return Err(vec![text_diag(
                "source.age.legacy-widget",
                "legacy `widget` declarations require the AGE legacy-widget compat config; \
                 write `node` or enable the compat config explicitly",
                n.head_span,
            )]);
        }
    }
    if node_index.is_none() && candidates.len() != 1 {
        let span = candidates
            .first()
            .map(|n| n.span)
            .unwrap_or(Span { start: 0, end: 0 });
        return Err(vec![text_diag(
            "source.age.component-shape",
            format!(
                "the component slice holds exactly one node definition; found {}",
                candidates.len()
            ),
            span,
        )]);
    }
    let node = match node_index {
        Some(i) => {
            if i >= candidates.len() {
                let span = candidates
                    .first()
                    .map(|n| n.span)
                    .unwrap_or(Span { start: 0, end: 0 });
                return Err(vec![text_diag(
                    "source.age.component-shape",
                    format!(
                        "node index {i} is out of range; the source declares {} node(s)",
                        candidates.len()
                    ),
                    span,
                )]);
            }
            &mut candidates[i]
        }
        None => &mut candidates[0],
    };
    let items = parse_program_items(src)?;
    if let Some(d) = hidden_name_conflict(&items) {
        return Err(vec![d]);
    }
    // PLAN-1165 B-4: the declared record names the root lane admits as
    // model fields (empty outside that lane).
    let record_names: Vec<String> = if root_record_fields() {
        items
            .iter()
            .filter_map(|item| match item {
                Item::Type(t) => Some(t.name.name.clone()),
                _ => None,
            })
            .collect()
    } else {
        Vec::new()
    };
    let DerivedEventItems {
        items: out_items,
        fields,
        handlers: handlers_out,
        text_def_ids,
        cell_names,
        text_leaf_count,
        list_fields,
        absent_handlers,
        mut hir_profile,
    } = derive_event_items(node, items, src, &record_names, allow_stateless, emit_texts, false)?;
    let desugared = Program { items: out_items };
    let parts = with_f64_literal_texts(src, || {
        super::adapter::compile_program_parts_age_elem_view(
            &desugared,
            src,
            module_path,
            capabilities,
            hir_profile,
        )
    });
    let mut parts = match parts {
        Ok(p) => p,
        Err(ds) => return Err(relabel_leaf_diags(ds, &candidates)),
    };
    let has_dyn = parts.bundle.modules.iter().any(|m| {
        m.types.iter().any(|t| {
            matches!(
                t.kind,
                crate::hir::TypeKind::Dyn | crate::hir::TypeKind::Object { .. }
            )
        })
    });
    if hir_profile != SourceProfile::Auto && hir_profile != SourceProfile::Collections && has_dyn {
        hir_profile = SourceProfile::Auto;
        parts = match with_f64_literal_texts(src, || {
            super::adapter::compile_program_parts_age_elem_view(
                &desugared,
                src,
                module_path,
                capabilities,
                hir_profile,
            )
        }) {
            Ok(p) => p,
            Err(ds) => return Err(relabel_leaf_diags(ds, &candidates)),
        };
    }
    let mut checked = match if hir_profile == SourceProfile::Auto {
        crate::verify::verify_auto_language_age_elem_view(parts.bundle)
    } else if hir_profile == SourceProfile::Collections {
        crate::verify::verify_collection_family_age_elem_view(
            parts.bundle,
            crate::hir::HirDomain::Collections,
        )
    } else {
        crate::verify::verify_text_record_age(parts.bundle)
    } {
        Ok(c) => c,
        Err(ds) => return Err(relabel_leaf_diags(ds, &candidates)),
    };
    // PLAN-1074 T-02 (W3): the binder facts are already decided by this
    // front door (`cell_names` are the model fields in declaration order),
    // so pin them onto the checked module — the same `ModuleGlobalsPlan`
    // the package lane publishes. Without it `SemanticView` refuses every
    // `module.global` accessor, which is the A2R lane's only cell shape.
    // The AC lane ignores the plan; attaching it changes no verified HIR.
    let init_def_id = super::adapter::free_fn_def_id("__age_ev_init");
    let seed_def_id = super::adapter::free_fn_def_id("__age_ev_seed");
    let facts = cell_names
        .iter()
        .enumerate()
        .map(|(index, symbol)| {
            let field = node.fields.get(index);
            crate::verify::GlobalFact {
                symbol: symbol.clone(),
                name: field.map(|f| f.name.clone()).unwrap_or_else(|| symbol.clone()),
                mutable: field.map(|f| f.mutable).unwrap_or(true),
            }
        })
        .collect();
    checked.set_module_globals(crate::verify::ModuleGlobalsPlan {
        init_order: cell_names.clone(),
        init_fns: vec![init_def_id.clone()],
        facts,
    });
    Ok(ComponentEventProgram {
        checked,
        fields,
        handlers: handlers_out,
        text_def_ids,
        scene_values: Vec::new(),
        batch_values: Vec::new(),
        init_def_id,
        seed_def_id,
        cell_names,
        text_leaf_count,
        list_fields,
        absent_handlers,
        hir_profile,
    })
}

#[cfg(test)]
mod package_event_derivation_tests {
    use super::*;
    use crate::source::packages::PackageModuleInput;

    const THEMES: &str = r#"
pub fn label() str {
    return "Auto"
}
"#;

    const ENTRY: &str = r#"
use themes.themes: label

node Demo {
    msg { Set }
    model {
        var name str = label()
    }
    view {
        col {
            text "probe"
        }
    }
    on {
        .Set -> { .name = label() }
    }
}
"#;

    fn test_caps() -> Vec<String> {
        [
            "ac.runtime.text.v1",
            "json.value/1",
            crate::source::packages::PACKAGES_CAPABILITY,
        ]
        .iter()
        .map(|c| c.to_string())
        .collect()
    }

    const ENTRY_KEY: &str = "app::app";

    fn units() -> Vec<PackageModuleInput> {
        vec![
            PackageModuleInput {
                package: "themes".to_string(),
                version: "0.1.0".to_string(),
                id: "themes".to_string(),
                source: THEMES.to_string(),
                provider: None,
            },
            PackageModuleInput {
                package: "app".to_string(),
                version: "0.1.0".to_string(),
                id: "app".to_string(),
                source: ENTRY.to_string(),
                provider: None,
            },
        ]
    }

    #[test]
    fn the_event_items_derive_over_a_bound_entry_component() {
        let caps = test_caps();
        let derived = derive_component_event_items_for_package(
            &units(),
            ENTRY_KEY,
            LegacyWidgetAlias::Accept,
            &caps,
            None,
            true,
            None,
        )
        .unwrap_or_else(|ds| panic!("derivation: {ds:?}"));
        let names: Vec<String> = derived
            .items
            .iter()
            .filter_map(|item| match item {
                Item::Fn(f) => Some(f.name.name.clone()),
                Item::Store(s) => Some(s.name.name.clone()),
                _ => None,
            })
            .collect();
        for expected in ["__age_ev_init", "__age_ev_seed", "__age_ev_on_Set"] {
            assert!(
                names.iter().any(|n| n == expected),
                "missing {expected} in {names:?}"
            );
        }
        assert!(
            names.iter().any(|n| n.starts_with("__age_ev_g_")),
            "missing the model cell store: {names:?}"
        );
        assert_eq!(derived.fields.len(), 1);
        assert_eq!(derived.cell_names.len(), 1);
        // The bound program knows both modules (the entry's `use` resolved).
        let modules: Vec<&str> = derived
            .product
            .bound
            .segments
            .iter()
            .map(|s| s.module.as_str())
            .collect();
        assert!(modules.contains(&"app"), "{modules:?}");
        assert!(modules.contains(&"themes"), "{modules:?}");
    }

    #[test]
    fn a_missing_package_member_stays_a_named_rejection() {
        let mut broken = units();
        broken[1].source = ENTRY
            .replace("label()", "missing()")
            .replace("label", "missing");
        let caps = test_caps();
        let error = match derive_component_event_items_for_package(
            &broken,
            ENTRY_KEY,
            LegacyWidgetAlias::Accept,
            &caps,
            None,
            true,
            None,
        ) {
            Ok(_) => panic!("a missing member must be refused"),
            Err(error) => error,
        };
        let text = format!("{error:?}");
        assert!(
            text.contains("missing")
                || text.contains("unknown declaration")
                || text.contains("undefined")
                || text.contains("no local"),
            "{text}"
        );
    }

    /// PLAN-1105 T-06: an entry module that declares several components must
    /// name the root. Before this the derivation took the FIRST component in
    /// the entry module, so a root declared after another component built a
    /// module with no cells and no handlers while still exiting 0.
    #[test]
    fn a_multi_component_entry_module_must_name_its_root() {
        const MULTI: &str = r#"
node Deck {
    view-3d {
        cylinder3d plate {
            position: (0.0, -0.5, 0.0)
            visible: false
        }
    }
}

node Game {
    msg { Hit }
    model {
        taken int = 0
    }
    on {
        .Hit -> { .taken = .taken + 1 }
    }
}
"#;
        let mut multi = units();
        multi[1].source = MULTI.to_string();
        let caps = test_caps();

        // Unnamed: a named refusal that counts the components.
        let refused = derive_component_event_items_for_package(
            &multi,
            ENTRY_KEY,
            LegacyWidgetAlias::Accept,
            &caps,
            None,
            true,
            None,
        )
        .map_err(|ds| format!("{ds:?}"));
        let text = match refused {
            Ok(_) => panic!("an ambiguous entry module must refuse"),
            Err(text) => text,
        };
        assert!(text.contains("declares 2 components"), "{text}");
        assert!(text.contains("name the root node"), "{text}");
        assert!(text.contains("Deck") && text.contains("Game"), "{text}");

        // Named `Game`: the round, not the deck.
        let derived = derive_component_event_items_for_package(
            &multi,
            ENTRY_KEY,
            LegacyWidgetAlias::Accept,
            &caps,
            None,
            true,
            Some("Game"),
        )
        .map_err(|ds| format!("{ds:?}"))
        .expect("named derivation");
        assert_eq!(derived.cell_names, vec!["__age_ev_g_taken".to_string()]);
        assert_eq!(derived.handlers.len(), 1, "one handler, from Game");
        assert_eq!(derived.handlers[0].msg, "Hit");

        // Named `Deck`: selected literally, and the deck has no state.
        let deck = derive_component_event_items_for_package(
            &multi,
            ENTRY_KEY,
            LegacyWidgetAlias::Accept,
            &caps,
            None,
            true,
            Some("Deck"),
        )
        .map_err(|ds| format!("{ds:?}"))
        .expect("deck derivation");
        assert!(deck.cell_names.is_empty(), "{:?}", deck.cell_names);
        assert!(deck.handlers.is_empty(), "the deck declares no handler");
    }

    /// A name that resolves to more than one component is refused, not
    /// silently narrowed to the first — the same failure class as the unnamed
    /// case.
    #[test]
    fn a_duplicated_root_name_is_refused() {
        const TWICE: &str = r#"
node Game {
    model { a int = 0 }
}

node Game {
    model { b int = 0 }
}
"#;
        let mut twice = units();
        twice[1].source = TWICE.to_string();
        let refused = derive_component_event_items_for_package(
            &twice,
            ENTRY_KEY,
            LegacyWidgetAlias::Accept,
            &test_caps(),
            None,
            true,
            Some("Game"),
        )
        .map_err(|ds| format!("{ds:?}"));
        let text = match refused {
            Ok(_) => panic!("a duplicated root name must refuse"),
            Err(text) => text,
        };
        assert!(
            text.contains("named `Game`") && text.contains("declared once"),
            "{text}"
        );
    }
}

    /// D-1097-16 构造层: the `List<T>` model-field spelling (treeview's
    /// `var tvNodes List<TreeNode> = [ … ]`) must resolve to a list type with
    /// the DECLARED element, not fall through to the scalar/record arm.
    ///
    /// Before T-03f `model_type` covered `[]T`/`[N]T` (`field_ann`), the bare
    /// `List` (`model_list_type`), and scalar/record names. `List<Row>` matched
    /// none, so the field was not a list: its initializer kept the inferred
    /// `List<Object>` type and the declared `List<Row>` cell rejected it as
    /// `mir.clone-type` (treeview/filetree's first error).
    #[test]
    fn a_list_generic_model_field_keeps_its_declared_element() {
        use crate::source::ast::TypeRef;

        let field = |ty: &str| ComponentField {
            name: "rows".to_string(),
            ty: ty.to_string(),
            ty_span: Span { start: 0, end: ty.len() },
            collection_type: None,
            mutable: true,
            span: Span { start: 0, end: 0 },
            init: Expr {
                kind: ExprKind::ArrayLit(Vec::new()),
                span: Span { start: 0, end: 0 },
            },
        };

        // A record element.
        match model_type(&field("List<Row>"), false).expect("List<Row>").kind {
            TypeRef::Generic { name, args } => {
                assert_eq!(name.name, "List");
                assert_eq!(args.len(), 1);
                assert!(
                    matches!(&args[0].kind, TypeRef::Record(r) if r.name == "Row"),
                    "declared element must survive: {:?}",
                    args[0].kind
                );
            }
            other => panic!("expected a List generic, got {other:?}"),
        }

        // A scalar element keeps the same mapping as `[]T`.
        match model_type(&field("List<int>"), false).expect("List<int>").kind {
            TypeRef::Generic { args, .. } => assert!(
                matches!(args[0].kind, TypeRef::Builtin(TypeWord::I32)),
                "{:?}",
                args[0].kind
            ),
            other => panic!("expected a List generic, got {other:?}"),
        }

        // The negative control: the generic spelling is exactly what the other
        // arms do NOT know. `field_ann` answers nothing for it, and
        // `model_list_type` (bare `List` / `collection_type`) is `None` because
        // `collection_type` is unset — so without `list_generic_ann` the field
        // falls through to `field_ann` = None and `model_type` refuses it.
        assert!(
            field_ann(&field("List<Row>")).is_none(),
            "field_ann must not resolve the generic spelling"
        );
        assert!(
            model_list_type(&field("List<Row>")).is_none(),
            "model_list_type must not resolve the generic spelling"
        );
    }

    #[test]
    fn wave5r_design_entry_rewrites_imported_store_field() {
        use crate::source::packages::PackageModuleInput;
        let caps = vec![
            "ac.runtime.text.v1".to_string(),
            "json.value/1".to_string(),
            crate::source::packages::PACKAGES_CAPABILITY.to_string(),
        ];
        let theme_store = r#"
store Theme {
    model {
        var dark_mode bool = true
    }
    msg Msg { Toggle }
    on {
        .Toggle -> { .dark_mode = !.dark_mode }
    }
}
"#;
        let app_src = r#"
use theme_store: Theme

widget App {
    msg Msg { Init }
    model {
        var title str = "cfg"
    }
    design {
        theme: "Auto"
        mode: if .dark_mode { "dark" } else { "light" }
    }
    view {
        text .title {}
    }
    on {
        .Init -> {}
    }
}
"#;
        let inputs = vec![
            PackageModuleInput {
                package: "app".to_string(),
                version: "0.1.0".to_string(),
                id: "theme_store".to_string(),
                source: theme_store.to_string(),
                provider: None,
            },
            PackageModuleInput {
                package: "app".to_string(),
                version: "0.1.0".to_string(),
                id: "app".to_string(),
                source: app_src.to_string(),
                provider: None,
            },
        ];
        let scenario = ComponentScenario {
            instances: 1,
            ops: Vec::new(),
        };
        let product = crate::source::packages::bind_packages_age_mode(
            &inputs,
            "app::app",
            &caps,
            FrontBudget::WORK_OWNED_64MIB,
            &scenario,
            false,
        )
        .unwrap_or_else(|failure| panic!("imported store field in design should compile: {failure:?}"));
        let app = product
            .age_components
            .iter()
            .find(|c| c.module == "app::app")
            .expect("app component");
        let mode_entry = app
            .node
            .design
            .iter()
            .find(|d| d.key == "mode")
            .expect("mode design entry");
        let cond = mode_entry.cond.as_ref().expect("mode design cond");
        assert!(
            matches!(
                &cond.kind,
                ExprKind::Field { base, name }
                    if matches!(&base.kind, ExprKind::Var(v) if v.name == "self")
                        && name.name == "st_dark_mode"
            ),
            "expected design[mode].cond to be rewritten to self.st_dark_mode, got: {cond:?}"
        );
    }

    #[test]
    fn wave5r_design_entry_preserves_local_field_over_imported_store() {
        use crate::source::packages::PackageModuleInput;
        let caps = vec![
            "ac.runtime.text.v1".to_string(),
            "json.value/1".to_string(),
            crate::source::packages::PACKAGES_CAPABILITY.to_string(),
        ];
        let theme_store = r#"
store Theme {
    model {
        var dark_mode bool = true
    }
    msg Msg { Toggle }
    on {
        .Toggle -> { .dark_mode = !.dark_mode }
    }
}
"#;
        let app_src = r#"
use theme_store: Theme

widget App {
    msg Msg { Init }
    model {
        var dark_mode bool = false
    }
    design {
        theme: "Auto"
        mode: if .dark_mode { "dark" } else { "light" }
    }
    view {
        text "ok" {}
    }
    on {
        .Init -> {}
    }
}
"#;
        let inputs = vec![
            PackageModuleInput {
                package: "app".to_string(),
                version: "0.1.0".to_string(),
                id: "theme_store".to_string(),
                source: theme_store.to_string(),
                provider: None,
            },
            PackageModuleInput {
                package: "app".to_string(),
                version: "0.1.0".to_string(),
                id: "app".to_string(),
                source: app_src.to_string(),
                provider: None,
            },
        ];
        let scenario = ComponentScenario {
            instances: 1,
            ops: Vec::new(),
        };
        let product = crate::source::packages::bind_packages_age_mode(
            &inputs,
            "app::app",
            &caps,
            FrontBudget::WORK_OWNED_64MIB,
            &scenario,
            false,
        )
        .unwrap_or_else(|failure| panic!("local field in design should compile: {failure:?}"));
        let app = product
            .age_components
            .iter()
            .find(|c| c.module == "app::app")
            .expect("app component");
        let mode_entry = app
            .node
            .design
            .iter()
            .find(|d| d.key == "mode")
            .expect("mode design entry");
        let cond = mode_entry.cond.as_ref().expect("mode design cond");
        assert!(
            matches!(
                &cond.kind,
                ExprKind::Field { base, name }
                    if matches!(&base.kind, ExprKind::Var(v) if v.name == "self")
                        && name.name == "dark_mode"
            ),
            "expected design[mode].cond to keep local self.dark_mode, got: {cond:?}"
        );
    }

    #[test]
    fn math_f32_floor_and_pow_compile_on_component_lane() {
        let src = r#"widget CalcProbe {
    msg { Eval }
    model {
        var x float = 3.7
        var y float = 2.0
        var out float = 0.0
    }
    view { text "ok" {} }
    on {
        .Eval -> {
            .out = math.floor(.x) + math.pow(.y, 3.0)
        }
    }
}"#;
        let program = compile_component_event_program(
            src,
            "calc_probe",
            LegacyWidgetAlias::Accept,
            &[],
            None,
            false,
        )
        .unwrap_or_else(|ds| panic!("math.floor / math.pow should compile: {ds:?}"));
        assert!(
            program.handlers.iter().any(|h| h.msg == "Eval"),
            "Eval handler missing"
        );
    }
