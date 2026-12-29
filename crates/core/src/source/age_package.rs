//! PLAN-981（SOURCE 批，IF-981-MODULE）：**AGE 多模块包前门**。
//!
//! 职责（§5 交接合同）：把"普通 Auto 模块图"与"AGE 领域候选"放进**同一次**
//! 解析、**同一**绑定图、**唯一** verify，产出可被 AV 与新 A2R 共同消费的
//! 结果；不新建第二解析器、第二绑定器或第二类型检查器。
//!
//! 数据流（与 979 单模块前门同构，只是驱动换成共享包绑定器）：
//! `每模块 CST → 普通包项 + AGE 候选（同一次解析）` →
//! `共享 bind_packages`（可见性/导入/初始化序/mangle）→
//! `共享 resolved→typecheck→emit→verify_text_record`（唯一 verify）→
//! `按模块读回 AGE 行的 Checked 结论 + 原文件 source map`。
//!
//! 语义边界（本切片**具名**）：
//! - 领域结构只在 `age-package` 裁剪里成立（`age-node-c-item` 规则存在）；
//! - 文本叶表达式脱糖为普通隐藏函数后由**共享** verify 检查（不二次解释）；
//! - 模块级 `const`/`var` 照 960 规则进 init 链；它们在 A2R 端的缺口由
//!   RUST 批具名关闭（本模块不假装已支持）；
//! - 任一模块拒绝即整包拒绝，且诊断归位到**原文件** span（不是合成偏移）。

use super::age_component::{
    ComponentNode, ComponentText, ComponentViewEntry, ComponentViewFor, ComponentViewItem,
    ComponentViewOut,
};
use super::age_h0::{text_diag, LegacyWidgetAlias, TextKind};
use super::ast::{
    Arg, BinOp, Block, Expr, ExprKind, FieldDecl, FnItem, Ident, Item, NamedCtorField, Receiver,
    Stmt, TypeAnn, TypeRef, TypeWord, UnaryOp,
};
use super::cst::FrontBudget;
use super::item_tree::{
    compute_handler_store_closure, is_stateless_callback_handler, scan_module_item_tree,
    scan_package_lazy_hints, stub_untouched_handlers, stub_views_and_untouched_handlers,
    ComponentSkeleton, ModuleItemTree, TopItemSkeleton,
};
use super::packages::{
    bind_packages_age_mode_filtered, unit_key, PackageModuleInput, PackagedAgeComponent,
};
use super::SourceProfile;
use crate::atom_text::{Diagnostic, Span};
use crate::verify::CheckedModule;

mod lighting_env;
pub mod effects3d;
pub mod advanced_sim;
pub mod compute_shader;
pub mod gaussian_splat;
pub mod large_scene;
mod live_view;
mod materials_postfx;
mod pbr;
pub mod physics3d;
mod procedural;
pub mod w2;
pub(crate) use lighting_env::lighting_env_scene_value_functions;
pub(crate) use materials_postfx::postfx_scene_value_functions;
pub(crate) use pbr::{has_extended_model_pose, model_pose_value_kind, stateful_scene_value_functions};
pub(crate) use pbr::{event_batch_value_functions, event_scene_value_functions};
pub use pbr::{EventBatchValue, EventSceneValue};
pub(crate) use procedural::procedural_scene_value_functions;
pub(crate) mod text_input;
pub(crate) mod widget_lists;
mod widget_runtime;
pub use live_view::{is_widget_view_fn_symbol, widget_timer_fn_name_at, widget_view_fn_name_at, ImageSurfaceEventPayload};
pub(crate) use widget_runtime::{add_widget_runtime_state, runtime_computed_name, WidgetRuntimeFilter};
pub use widget_runtime::{
    widget_timer_interval_ms, AgeWidgetRuntimeComponent, AgeWidgetRuntimeHandler,
    AgeWidgetRuntimeLazyHandler, AgeWidgetRuntimeTimer, AgeWidgetRuntimeWatch,
    AgeWidgetWatchSource,
};
pub use super::item_tree::{FrozenListElementHint, ModelDataLazyHint, PackageLazyHints};

/// Phase 2 (`SP2-C`): Execution strategy for [`compile_age_package_widget_runtime_lazy`].
#[derive(Clone, Debug)]
pub enum WidgetLazyMode {
    EagerAll,
    LazyStartup,
    SingleHandler {
        target_component: (String, String),
        target_message: String,
        hints: PackageLazyHints,
    },
}

pub const WIDGET_UUID_SYMBOL: &str = "auto.widget.uuid.v1";
pub const WIDGET_UUID_CAPABILITY: &str = "widget.identity/1";
pub const MATH_ROUND_SYMBOL: &str = "auto.math.round.v1";
pub const MATH_VALUE_CAPABILITY: &str = "math.value/1";
pub use super::age_component::outbound::FIELD as WIDGET_OUTBOUND_FIELD;
pub use super::age_component::outbound::FOCUS_FIELD as WIDGET_FOCUS_FIELD;
pub use super::age_component::outbound::NAVIGATION_FIELD as WIDGET_NAVIGATION_FIELD;

/// The source literal identifying a host-owned directory listing binding.
pub const FILE_LIST_BINDING: &str = "\"file:list\"";
pub const TODO_SERVICE_BINDING: &str = "\"service:todo\"";
pub const FILE_MUTATE_BINDING: &str = "\"file:mutate\"";
pub const FILE_OPEN_BINDING: &str = "\"file:open\"";
pub const WIDGET_CONTEXT_BINDING: &str = "\"widget:context\"";
/// PLAN-1135: the host reports the visible item range of a widget through this binding.
pub const WIDGET_VIEWPORT_BINDING: &str = "\"widget:viewport\"";

/// PLAN-981：包面的**消费者配置**（不是源语言的一部分）——实例数与定向事件
/// 序列。与 979 组件场景是**同一个类型**（同一套脱糖口径，不复制一份）。
pub use super::age_component::ComponentScenario as AgePackageScenario;

/// 包面领域身份（进入描述与证据身份；与 grammar id 一起构成交接件身份）。
pub const AGE_PACKAGE_DOMAIN: &str = "ace.age.package/v1";
/// 隐藏求值函数前缀（用户顶层名含此前缀 = 具名冲突）。
pub const AGE_PACKAGE_HIDDEN_PREFIX: &str = "__age_p_hidden_";
pub(super) const WIDGET_PROPERTY_VALUE: &str = "__age_p_hidden_property_value";
pub(crate) const AGE_PACKAGE_HANDLER_PREFIX: &str = "__age_p_hidden_hv_";
/// 脱糖生成的保留名族（隐藏求值函数；用户顶层名不得占用）。
const RESERVED: [&str; 1] = [AGE_PACKAGE_HIDDEN_PREFIX];

/// 一个模块在包图里的**源坐标**：诊断归位与 source map 的唯一依据。
#[derive(Clone, Debug)]
pub struct AgeModuleSource {
    /// `pkg::mod` 键（与共享绑定器同一身份）。
    pub key: String,
    /// 该模块源文本的原字节长度。
    pub source_len: usize,
    /// 该模块在扁平坐标里的起点（绑定器给出）。
    pub flat_start: usize,
}

/// 受检的一段 AGE 文本叶（描述里的表达式标识 + 共享检查结论）。
#[derive(Clone, Debug)]
pub struct AgePackageText {
    pub role: String,
    pub span: Span,
    /// 共享 resolver/verify 判定的文本种类。
    pub kind: TextKind,
    /// 隐藏求值函数名与 def id（AV/A2R consumer 按它走共享后端）。
    pub fn_name: String,
    pub def_id: String,
    /// 所属模块键（跨模块 domain 行的归属事实）。
    pub module: String,
    /// PLAN-981：该文本表达式引用到的名字（如 `text label(c)` 的 `c`）。
    /// 979 核"文本是否由 model 字段驱动"时需要它，否则只能反查隐藏函数体。
    pub references: Vec<String>,
}

/// PLAN-981（B-LANGUAGE-I / AGE-L01）：`msg { Variant, … }` 的变体事实。
///
/// 名字是作者拼写；`payload` 是**类型拼写**（本面不做隐式解析——消费者需要时
/// 按共同 Schema 解析；不接受"悄悄把拼写当已解析类型"）。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AgeMessageVariant {
    pub name: String,
    pub payload: Vec<String>,
    pub span: Span,
}
/// PLAN-981（B-LANGUAGE-I / AGE-L02）：`design { key: <expr> … }` 的一条条目。
///
/// `value` 是作者表达式（含 span）；`if/else` 形在本切片结构性保留为 `None`
/// （不是静默丢——span 仍锚定原位，消费者能看到"这里有一条未求值的条目"）。
#[derive(Clone, Debug)]
pub struct AgeDesignEntry {
    pub key: String,
    pub value: Option<Expr>,
    /// R60-4：`if` 形态的三段（条件/Then/Else）；普通条目三项为空。
    pub cond: Option<Expr>,
    pub then_value: Option<Expr>,
    pub else_value: Option<Expr>,
    pub span: Span,
}
/// PLAN-981（B-LANGUAGE-I / AGE-L02）：其余成员槽位的结构化行。
///
/// 与 `design` 同原则：槽位恢复必须留下**可见事实**（角色 + 名字 + 作者值/文本/
/// 数字 + 原 span）。语义执行（绑定/路由/生命周期/计算/侦听/定时器）由 980 面的
/// consumer 负责，投影层不冒充已执行。
#[derive(Clone, Debug)]
pub struct AgeMemberRow {
    /// 槽位角色（`named-view` / `bind` / `route` / `expose` / `lifecycle` /
    /// `computed` / `watch` / `timer`）。
    pub role: String,
    pub name: String,
    pub value: Option<Expr>,
    pub text: Option<String>,
    pub num: Option<i64>,
    /// B-LANGUAGE-I（R59-3）：lifecycle/watch 体语句（`.field = rhs`），按声明序。
    pub stmts: Vec<(String, Expr)>,
    /// R61-2/R62-2：`watch` 的全部源（按声明序；带修饰写 `a.b`）。
    pub sources: Vec<String>,
    pub source_spans: Vec<Span>,
    pub span: Span,
}
/// PLAN-981（R61-4/R62-5）：一个命名 view 的**有界结构事实**——名字、文本叶数、
/// 结构项数（深层形状留给 V 批次的描述面决定，这里不冒充完整树）。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AgeNamedViewFact {
    pub name: String,
    pub texts: usize,
    pub items: usize,
}
/// PLAN-110：常量载荷通道（无状态子组件 `.Msg -> { on_channel(字面量…) }`）的一个实参。
///
/// 保留作者写法的**字面量种类**：转发到父消息时按原种类投递。若只存文本再回推
/// （`"42"` → Int、`"true"` → Bool），合法源会被入口准入拒绝或送错类型。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ForwardLiteral {
    Str(String),
    Int(i32),
    Bool(bool),
}

/// 受检的一个 AGE 组件（一个 node 声明）。
#[derive(Clone, Debug)]
pub struct AgePackageComponent {
    pub name: String,
    pub head_span: Span,
    pub legacy_widget: bool,
    /// model 字段（名字 + 类型拼写，按声明序）。
    pub fields: Vec<(String, String)>,
    pub imported_stores: Vec<super::age_component::ImportedStore>,
    /// `on <msg>` 消息名（按声明序；可能带 `.`，如 `Life.Tick`）。
    pub handler_msgs: Vec<String>,
    /// Bound declaration-check functions for payload or structured model handlers.
    pub checked_handler_symbols: std::collections::BTreeMap<String, String>,
    /// Unit handlers that forward to a declared message parameter, with the
    /// author's constant literal arguments kept at their own kinds.
    pub handler_forwards: std::collections::BTreeMap<String, (String, Vec<ForwardLiteral>)>,
    /// A checked handler can emit an event to its parent.
    pub emits_outbound: bool,
    /// The component declares checked watch transitions.
    pub has_watches: bool,
    /// A checked transition can request focus from the widget host.
    pub requests_focus: bool,
    /// A checked transition can request navigation from a routed widget host.
    pub requests_navigation: bool,
    /// PLAN-981（B-LANGUAGE-I / AGE-L01）：`msg` 变体（名字 + payload 类型拼写，按声明序）。
    pub messages: Vec<AgeMessageVariant>,
    /// PLAN-981（B-LANGUAGE-I / AGE-L02）：其余成员槽位的结构化行（按声明序）。
    pub members: Vec<AgeMemberRow>,
    /// PLAN-981（B-LANGUAGE-I / AGE-L02）：`design` 条目（key + 作者表达式，按声明序）。
    pub design: Vec<AgeDesignEntry>,
    /// PLAN-981：每个 `on` 处理器做的事（消息名 → `(字段, 赋值右手)`，按声明序）。
    ///
    /// 只有 `handler_msgs` 时，`count = count + 1` 与 `count = count + 2` 的区别
    /// 在描述面完全丢失；979 核"2:1 事件、各 N 次 Tick 后两实例各自推进几次"必须
    /// 知道每个 handler 的行为。
    pub handler_assigns: Vec<(String, Vec<(String, Expr)>)>,
    /// PLAN-981（G2）：每 handler 的**完整语句面**（msg → 源序语句）。
    /// `handler_assigns` 只是其中赋值子集。使用平铺复放的消费方必须拒绝 Let/If。
    pub handler_stmts: Vec<(String, Vec<crate::source::age_component::ComponentStmt>)>,
    /// PLAN-981：`model` 字段的初值表达式（按声明序）。
    ///
    /// `fields` 只给 `(名字, 类型拼写)`；`count int = 3` 里的 `3` 原先不在描述面，
    /// 979 无法核对"改 helper 初值后两个后端结果应随之改变"。
    pub field_inits: Vec<(String, Expr)>,
    /// PLAN-981：`model` 字段初值的 **CPU 已解析值**。
    ///
    /// 与场景属性同理：只给 `Expr` 等于把形状判断推给消费者。979 要核"改 helper
    /// 初值后两后端结果随之改变"，需要直接读得到值——而 `count int = seed()` 这类
    /// 函数调用我们**不猜**，给 `Unresolved`，消费者回看 `field_inits`。
    pub field_init_cpu: Vec<(String, AgeSceneValue)>,
    /// PLAN-981（IF-981-REF）：`pub node` 声明的可见性位。
    pub public: bool,
    /// PLAN-981（IF-981-FIELDS）：本组件的 `model` 初值是否真的进了求值链
    /// （即每个字段都有实例状态函数）。没有它，"model.init" 不得算已覆盖。
    pub initialized: bool,
    /// PLAN-981（IF-981-ORIGINAL）：作者 typed 参数（名字 + 类型拼写）。
    pub params: Vec<(String, String)>,
    /// PLAN-981（IF-981-REF）：本组件 view 里**已解析**的实例引用。
    pub refs: Vec<AgeResolvedRef>,
    /// PLAN-981（IF-981-ORIGINAL）：场景行资源引用的**已解析**关系。
    ///
    /// 与 `AgeSceneValue::Symbol` 的差别是实质性的：`material: res2.red` 在 CPU
    /// 值面只剩末段 `"red"`，而两个模块都可以各声明一个 `red`。消费者若按名字
    /// 匹配就可能在两个模块间选错——那正是 §5 禁止的"按名字字符串决定引用关系"。
    /// 本字段给出检查器已经解析过的目标（声明模块 + 名字 + 端口），消费者不必
    /// 复刻绑定器的导入/可见性规则。
    pub resource_refs: Vec<AgeResolvedResourceRef>,
    pub texts: Vec<AgePackageText>,
    /// PLAN-981（view-if 第二片）：view 内**全部**条件项的原源 span（树序，
    /// 含 else-if 链每层；首个=作者最前 `if`）——包观察入口具名拒的判据与
    /// 锚点（`texts` 平铺不承载条件可见性，两支不得当作同时可见）。
    pub cond_spans: Vec<Span>,
    /// B-LANGUAGE-I（AGE-L03）：本 node 声明的全部直属出口（去重、按声明序）。
    pub exits: Vec<AgeViewExit>,
    /// R60-8：逐文本叶的出口归属（与 `texts` 同序）。
    pub text_exits: Vec<Option<AgeViewExit>>,
    /// PLAN-981（R61-4/R62-5）：命名 view 的有界结构事实（按声明序）。
    pub named_views: Vec<AgeNamedViewFact>,
    /// PLAN-981（IF-981-EVENT-A）：`msg Msg { … }` 的具名段（匿名 msg 为 None）。
    pub message_set_name: Option<String>,
    /// PLAN-981（B-LANGUAGE-V，980/A 真实源）：view 属性里的**事件绑定**
    /// `(属性键, 消息名, span)`（如 `onclick: .Inc` / `onclick: .Pick(id)`）。绑定是事实；点击→dispatch
    /// 的宿主行为归 AV/SESSION。
    pub view_events: Vec<(String, String, Span)>,
    /// PLAN-981（IF-981-EVENT-A）：每个 handler 的参数名（按声明序；空 = unit handler）。
    /// 参数**执行**在 A 切片未实现，前门对带参 handler 具名拒绝。
    pub handler_params: Vec<(String, Vec<String>)>,
    /// 声明所在模块键。
    pub module: String,
    /// PLAN-981（轮 51）：该 node 的 view 出口（`view` / `view-2d` / `view-3d`）。
    pub exit: AgeViewExit,
    /// PLAN-981（IF-981-ORIGINAL）：2D/3D 场景出口里的组件实例行，**按声明序**
    /// （即 2D 绘制序）。属性值保留作者表达式与其 span，领域语义由消费端解释。
    pub scene: Vec<AgeSceneRow>,
    /// PLAN-981 B-W1（IF-981-PROOF-AV）：场景属性值**函数**的登记事实——
    /// AV 观察通道按它逐属性取 f32/int/bool 真值（`cpu` 是前门 CPU 面的
    /// 已解码值；本字段是**执行通道**的入口，两者并存互证）。
    pub scene_values: Vec<AgeSceneValueFn>,
}

/// PLAN-981 B-W1（IF-981-PROOF-AV）：一条场景属性值函数的登记事实。
#[derive(Clone, Debug)]
pub struct AgeSceneValueFn {
    /// 场景行实例名（`red_disc` / `bar`）。
    pub row: String,
    /// 属性名（`position` / `x`）。
    pub attr: String,
    /// 元组属性的第几分量（单值属性为 `None`）。
    pub component: Option<usize>,
    /// 隐藏函数**源名**（消费者经 `symbols_by_module`/origins 解析成真实符号）。
    pub fn_name: String,
    /// 形参数。`>0` = 参数化行（引用 node 参数），AV 观察通道**不执行**、
    /// 具名跳过（不猜实参、不填默认值）。
    pub params: usize,
    /// Stateful scene values have one checked evaluator per AV instance.
    pub pbr_instance: Option<usize>,
}

/// 一个 node 的 **view 出口**（M1：一个 node 恰有一个出口）。
///
/// PLAN-981（轮 51）：此前描述面只有 `texts[].role`（恒为 `"view"`），出口种类
/// 完全不可见——纯场景 node 与 UI node 无法区分，`view-3d` 出口删掉也无人发现。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AgeViewExit {
    /// UI `view { … }`。
    View,
    /// 2D 场景出口 `view-2d { … }`。
    View2d,
    /// 3D 场景出口 `view-3d { … }`。
    View3d,
    /// PLAN-981（B-LANGUAGE-I / AGE-L03）：竖屏 UI 出口 `view-portrait { … }`。
    ViewPortrait,
    /// PLAN-981（B-LANGUAGE-I / AGE-L03）：widget 出口 `view-widget { … }`。
    ViewWidget,
}

/// PLAN-981（B-LANGUAGE-I / AGE-L04）：一次呈现请求——选择的唯一输入。
///
/// 选择是**纯函数**：只看 node 已声明的出口与这次请求（用途/领域/逻辑尺寸），
/// 不偷看宿主、不按命名猜平台。选择规则见
/// `plan-artifacts/plan-981/language/L04-L05-decisions.md`。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AgeViewRequest {
    /// UI 呈现：可选 widget 宿主形态，逻辑宽高用于 portrait 判定。
    Ui {
        /// 逻辑宽（像素；作者/宿主给定）。
        width: u32,
        /// 逻辑高（像素）。
        height: u32,
        /// 该次请求是否来自 widget 宿主（`view-widget` 只在此命中）。
        widget_host: bool,
    },
    /// 2D 场景请求（只接受 `view-2d`）。
    Scene2d,
    /// 3D 场景请求（只接受 `view-3d`）。
    Scene3d,
}

/// 选择失败（纯函数没有源 span，故带 `&'static str` 码 + 人读消息）。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AgeSelectionError {
    /// 稳定诊断码（`source.age.…`）。
    pub code: &'static str,
    /// 人读消息（含请求与已声明出口，便于定位）。
    pub message: String,
}

/// AGE-L04：按"用途/领域 + 逻辑尺寸"从 node 已声明出口里选一个。
///
/// - UI：`view-widget`（仅 widget 宿主）→ `view-portrait`（仅 H > W）→ 默认 `view`；
///   方形（H == W）**走默认**，不隐式选 portrait。
/// - 2D/3D：只接受对应场景出口，**无跨域 fallback**。
/// - 无候选（如场景请求遇到纯 UI 出口、或 UI 请求遇到纯场景出口）→ 具名拒绝。
/// - 零尺寸 → 具名拒绝（不伪装成空画面）。
pub fn select_exit(
    declared: &[AgeViewExit],
    request: AgeViewRequest,
) -> Result<AgeViewExit, AgeSelectionError> {
    let declared_label = || {
        declared
            .iter()
            .map(|e| exit_label(*e))
            .collect::<Vec<_>>()
            .join(" / ")
    };
    let pick = |want: AgeViewExit| -> Option<AgeViewExit> {
        declared.iter().copied().find(|e| *e == want)
    };
    match request {
        AgeViewRequest::Scene2d => pick(AgeViewExit::View2d).ok_or_else(|| AgeSelectionError {
            code: "source.age.exit-unavailable",
            message: format!(
                "a 2D scene request needs a `view-2d` exit; declared: [{}] (no cross-domain \
                 fallback)",
                declared_label()
            ),
        }),
        AgeViewRequest::Scene3d => pick(AgeViewExit::View3d).ok_or_else(|| AgeSelectionError {
            code: "source.age.exit-unavailable",
            message: format!(
                "a 3D scene request needs a `view-3d` exit; declared: [{}] (no cross-domain \
                 fallback)",
                declared_label()
            ),
        }),
        AgeViewRequest::Ui {
            width,
            height,
            widget_host,
        } => {
            if width == 0 || height == 0 {
                return Err(AgeSelectionError {
                    code: "source.age.view-request",
                    message: format!(
                        "a UI request needs a non-zero logical size (got {width}x{height})"
                    ),
                });
            }
            // 计划 AGE-L04 的顺序：widget → portrait（仅 H>W）→ 默认 view；方形走默认。
            let order: [AgeViewExit; 3] = [
                AgeViewExit::ViewWidget,
                AgeViewExit::ViewPortrait,
                AgeViewExit::View,
            ];
            for (i, cand) in order.iter().enumerate() {
                let eligible = match i {
                    0 => widget_host,
                    1 => height > width,
                    _ => true,
                };
                if eligible {
                    if let Some(found) = pick(*cand) {
                        return Ok(found);
                    }
                }
            }
            Err(AgeSelectionError {
                code: "source.age.exit-unavailable",
                message: format!(
                    "this UI request ({}x{}, widget_host={}) is not served by any declared \
                     exit [{}]",
                    width,
                    height,
                    widget_host,
                    declared_label()
                ),
            })
        }
    }
}

/// 成员槽位角色的稳定标签（事实面用 `&'static str`，避免把动态串泄漏进清单）。
fn member_role_label(role: &str) -> &'static str {
    match role {
        "named-view" => "named-view",
        "bind" => "bind",
        "route" => "route",
        "expose" => "expose",
        "lifecycle" => "lifecycle",
        "computed" => "computed",
        "watch" => "watch",
        "timer" => "timer",
        _ => "member",
    }
}
/// PLAN-981（B-LANGUAGE-I / AGE-L05）：一个逻辑 owner 在一次测试调度下的
/// Start/Tick/Frame 预算。
///
/// 这是 LANGUAGE 冻结的 **oracle**（§5："5 Tick + 3 owner Frame 周期、两个出口，
/// Start=1 / Tick=5 / Frame=3"）：`Frame` 是呈现时钟，**不随出口/view 数量倍增**；
/// `Tick` 是逻辑时钟，按调度次数计；`Start` 每个逻辑 owner 恰一次。
/// 真实调度由 SESSION 宿主执行，V-L-LIFE 用本函数给出的数字核对宿主计数。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AgeLifecycleBudget {
    /// 每个逻辑 owner 的启动次数（恒 1）。
    pub starts: u32,
    /// 逻辑 Tick 次数（= 调度给定次数）。
    pub ticks: u32,
    /// 呈现 Frame 周期数（= 调度给定周期数；**不**乘出口数）。
    pub frames: u32,
}

/// AGE-L05：给定调度次数与出口数，返回期望的 Start/Tick/Frame 计数。
///
/// 出口数只做**合法性**检查（0 个出口没有可呈现的面 → 具名拒绝），不参与计数：
/// 这正是 "Frame/Tick 不随 view 倍增" 的机械表达。
pub fn lifecycle_budget(
    ticks: u32,
    frames: u32,
    exit_count: usize,
) -> Result<AgeLifecycleBudget, AgeSelectionError> {
    if exit_count == 0 {
        return Err(AgeSelectionError {
            code: "source.age.lifecycle",
            message: "a scheduled owner needs at least one declared presentation exit".to_string(),
        });
    }
    Ok(AgeLifecycleBudget {
        starts: 1,
        ticks,
        frames,
    })
}
/// B-LANGUAGE-I（AGE-L03）：出口键拼写 → 出口枚举（唯一映射，不按命名猜）。
pub(crate) fn exit_from_kind(kind: &str) -> AgeViewExit {
    match kind {
        "view-2d" => AgeViewExit::View2d,
        "view-3d" => AgeViewExit::View3d,
        "view-portrait" => AgeViewExit::ViewPortrait,
        "view-widget" => AgeViewExit::ViewWidget,
        _ => AgeViewExit::View,
    }
}
/// 出口的稳定标签（与 description 的 exit 事实同字）。
fn exit_label(exit: AgeViewExit) -> &'static str {
    match exit {
        AgeViewExit::View => "view",
        AgeViewExit::View2d => "view-2d",
        AgeViewExit::View3d => "view-3d",
        AgeViewExit::ViewPortrait => "view-portrait",
        AgeViewExit::ViewWidget => "view-widget",
    }
}

/// 一条场景行（组件实例）。
#[derive(Clone, Debug)]
pub struct AgeSceneRow {
    /// 组件种类拼写（`shape2d` / `Disc`）。
    pub kind: String,
    /// PLAN-981（轮 47）：该行**解析后**的元素种类。
    ///
    /// 只有 `kind` 时，`Disc d1 { … }` 与同包另一个模块里同名的 `Disc` 无法区分
    /// ——消费者只能按名字字符串匹配声明，正是 §5 禁止的做法。这里给出检查器
    /// 已解析的目标：冻结叶（shape2d / 3D）或声明所在模块的 node。
    pub element: AgeSceneElement,
    /// 实例名（`red_disc`）。
    pub name: String,
    /// Index of the enclosing group in this component's scene rows.
    pub parent_row: Option<usize>,
    /// 属性名 → 属性值（作者表达式；按书写序）。
    pub attrs: Vec<(String, Expr)>,
    /// 该行在原模块源里的跨度。
    pub span: Span,
    /// PLAN-981（IF-981-ORIGINAL）：属性值的 **CPU 已解析值**（属性名 → 值）。
    ///
    /// 979 的 V-DETAIL-01 要求"CPU 读取入口"，而只给 `Expr` 等于把 AST 形状的
    /// 判断推给消费者——每个消费者都得自己再判一次"这是字面量吗、取多少"。
    /// 这里给出**已经解码好**的值，同时保留 `attrs` 里的原始表达式，两者并存：
    /// 消费者读值用本字段，需要作者拼写时回看 `attrs`。
    pub cpu: Vec<(String, AgeSceneValue)>,
    /// PLAN-981（G1，2026-11-18 用户裁定）：`shape2d.layer` 的 **typed 行事实**。
    /// `layer: render-only` = 该行可见但**不参与碰撞**（render-only）——宿主
    /// 碰撞候选集按本字段排除该行；`None` = 无声明（照常进碰撞候选）。
    /// 同一份受检行描述交 AV/AC/A2R（`cpu` 里同步有 `Symbol("render-only")`
    /// 的可观察值）；移除该属性 ⇒ 本字段为 `None` ⇒ 地面重新进碰撞候选。
    pub layer: Option<AgeRowLayer>,
}

/// Receipt identity for a typed scene row, including its declaration ordinal.
pub fn hierarchy_scene_read_name(ordinal: usize, name: &str) -> String {
    format!("{ordinal}:{name}")
}

/// PLAN-981（G1）：场景行的 layer 事实（typed，不 stringly）。
/// 本批只有一个冻结值：`render-only`（可见不碰撞）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AgeRowLayer {
    /// `layer: render-only`——绘制该行，但不进碰撞候选集。
    RenderOnly,
}

/// 一条场景行元素的**解析结果**（PLAN-981 轮 47）。
#[derive(Clone, Debug, PartialEq)]
pub enum AgeSceneElement {
    /// 冻结 2D 叶（`shape2d`）。
    Shape2d,
    Group2d,
    /// A verified tile-map projection with a separately resolved resource reference.
    TileMap(AgeTileMapProjection),
    /// A checked selection of a named node in a static scene asset.
    SceneAsset(AgeSceneAssetProjection),
    PbrMaterial,
    PbrDirectionalLight,
    PbrDirectionalSet,
    /// Procedural 3D primitive (`primitive3d`) with CPU/GPU geometry + transform.
    Primitive3d {
        kind: String,
    },
    /// GPU-instanced procedural mesh batch (`instancedMesh`).
    InstancedMesh {
        kind: String,
        color_is_fn: bool,
    },
    HemisphereLight,
    PointLight,
    SpotLight,
    Sky3d,
    EnvLight {
        kind: String,
    },
    Fog3d {
        mode: String,
    },
    Camera3d,
    CameraController3d {
        mode: String,
        target_node: Option<String>,
    },
    Physics3d(Box<physics3d::PhysicsRow>),
    LargeScene(Box<large_scene::LargeSceneRow>),
    ComputeShader(Box<compute_shader::ComputeShaderRow>),
    AdvancedSim(Box<advanced_sim::AdvancedSimRow>),
    GaussianSplat(Box<gaussian_splat::Splat3d>),
    ParticleEmitter3d(Box<effects3d::ParticleEmitter>),
    DeformModel3d(Box<effects3d::DeformModel>),
    PostFx3d {
        tonemapping: String,
    },
    /// 冻结 3D 叶（`cylinder3d` / `model3d` / `group3d`）。
    Element3d,
    /// 作者定义的 AGE node 实例化，已解析到声明模块。
    Node {
        /// 声明所在模块的全键（`pkg::mod`，与 `AgePackageComponent.module` 同一身份）。
        module: String,
        /// 该模块里 node 的源名。
        node: String,
    },
}

/// The signed world-grid camera coordinate comes from a constant or AV model state.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AgeTileMapCamera {
    Constant(i32),
    ModelField(String),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AgeTileMapProjection {
    pub layer: u8,
    pub order: i32,
    pub camera_x: AgeTileMapCamera,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AgeSceneAssetProjection {
    pub instance: String,
    pub instance_span: Span,
    pub has_position: bool,
    pub has_clip: bool,
    pub pbr_material: Option<AgePbrMaterialBinding>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AgePbrMaterialBinding {
    Named(String),
    Imported,
}

/// 一个场景属性的 CPU 已解析值。
#[derive(Clone, Debug, PartialEq)]
pub enum AgeSceneValue {
    /// `x: -20.0` / `diameter: 30.0` —— 单个 f32。
    Float(f32),
    /// `n int = 42` —— 单个整数（model 初值常见）。
    Int(i64),
    /// `position: (1.0, 2.0)` / `size: (30.0, 30.0)` —— f32 元组（按书写序）。
    Floats(Vec<f32>),
    /// `visible: false`。
    Bool(bool),
    /// `kind: circle`、`material: resources.red` 这类**符号**：值为末段拼写，
    /// 不在这里判定它的类型（那是 `attr_port` / 引用检查的职责）。
    Symbol(String),
    /// 形状无法在本批解码（例如参数引用 `x`、方法链）。消费者必须回看 `attrs`；
    /// **不猜**、不填默认值。
    Unresolved,
}

impl AgeSceneValue {
    pub fn as_float(&self) -> Option<f32> {
        match self {
            AgeSceneValue::Float(v) => Some(*v),
            _ => None,
        }
    }
    pub fn as_int(&self) -> Option<i64> {
        match self {
            AgeSceneValue::Int(v) => Some(*v),
            _ => None,
        }
    }
    pub fn as_floats(&self) -> Option<&[f32]> {
        match self {
            AgeSceneValue::Floats(v) => Some(v),
            _ => None,
        }
    }
    pub fn as_bool(&self) -> Option<bool> {
        match self {
            AgeSceneValue::Bool(v) => Some(*v),
            _ => None,
        }
    }
    pub fn as_symbol(&self) -> Option<&str> {
        match self {
            AgeSceneValue::Symbol(s) => Some(s),
            _ => None,
        }
    }
}

/// 包面版本化描述（AV/A2R 共同消费面）。
#[derive(Clone, Debug)]
pub struct AgePackageDescription {
    pub domain: &'static str,
    pub grammar_id: String,
    pub alias: LegacyWidgetAlias,
    pub entry: String,
    pub components: Vec<AgePackageComponent>,
    /// 参与本包的模块源事实（module graph identity 的可读面）。
    pub modules: Vec<AgeModuleSource>,
    /// PLAN-981（IF-981-ORIGINAL）：具名 AGE 资源（模块常量 → 其构造事实）。
    /// 按模块 + 声明序排列；消费端据此取得颜色分量/alpha 等真实值。
    pub resources: Vec<AgeResource>,
}

/// PLAN-1193 (`IF-TOPDOWN-TOUCH-ROUTE`): checked mapping from an owner
/// component's scene row ordinal (returned by `query2d.segment` /
/// `query2d.sweep`) to a concrete component instance identity.
///
/// Both AC (`acmod` state-root instances) and A2R (`a2r.mod/1` per-DLL
/// instances) derive their instance dispatch tables from this single checked
/// projection of [`AgePackageDescription`], keeping `row_ordinal`,
/// `for_node_index` (`ScenarioOp::ForNode`), `instance_index`
/// (`__age_state_<inst>_<field>`), and `accepted_unit_messages` in lockstep.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CheckedSceneInstance {
    /// 0-based scene row ordinal in the owner component's scene (matches `Cast2D.node` / `Sweep2D.node`).
    pub row_ordinal: i32,
    /// Author-declared instance row name (e.g. `"target_a"`, `"target_b"`).
    pub row_name: String,
    /// Declaring module key of the target component (e.g. `"plan058::main"`).
    pub target_module: String,
    /// Declaring node name of the target component (e.g. `"Target"`).
    pub target_node: String,
    /// 0-based component declaration index within `target_module` (matches `ScenarioOp::ForNode { node }`).
    pub for_node_index: usize,
    /// 0-based instance ordinal among rows instantiating `(target_module, target_node)` in declaration order.
    pub instance_index: usize,
    /// Declared unit-payload message names handled by `target_node` (e.g. `["Touch"]`).
    pub accepted_unit_messages: Vec<String>,
}

/// Derive the checked scene-row → component-instance dispatch table for an
/// owner component in `description`.
///
/// Non-instance rows (`shape2d`, `tilemap`, etc.) are omitted; consumers must
/// refuse dispatching to them with a named error (`age-gfx.not-an-instance`).
pub fn checked_scene_instances(
    description: &AgePackageDescription,
    owner_module: &str,
    owner_node: &str,
) -> Result<Vec<CheckedSceneInstance>, String> {
    let owner = description
        .components
        .iter()
        .find(|c| c.module == owner_module && c.name == owner_node)
        .ok_or_else(|| {
            format!("owner component `{owner_module}::{owner_node}` is not in the package description")
        })?;

    let mut per_target_counts: std::collections::BTreeMap<(String, String), usize> =
        std::collections::BTreeMap::new();
    let mut instances = Vec::new();

    for (ordinal, row) in owner.scene.iter().enumerate() {
        let AgeSceneElement::Node { module, node } = &row.element else {
            continue;
        };
        let mut for_node_index = None;
        let mut target_component = None;
        let mut module_local_index = 0usize;
        for comp in &description.components {
            if comp.module != *module {
                continue;
            }
            if comp.name == *node {
                for_node_index = Some(module_local_index);
                target_component = Some(comp);
                break;
            }
            module_local_index += 1;
        }
        let (Some(for_node_index), Some(target_component)) = (for_node_index, target_component)
        else {
            return Err(format!(
                "scene row #{ordinal} (`{}`) targets unknown component `{module}::{node}`",
                row.name
            ));
        };
        let row_ordinal = i32::try_from(ordinal)
            .map_err(|_| format!("scene row ordinal {ordinal} overflows i32"))?;
        let key = (module.clone(), node.clone());
        let instance_index = *per_target_counts.entry(key.clone()).or_insert(0);
        *per_target_counts.get_mut(&key).unwrap() += 1;

        let accepted_unit_messages = target_component
            .handler_msgs
            .iter()
            .filter(|msg| {
                !msg.starts_with("Life.")
                    && target_component
                        .handler_params
                        .iter()
                        .find(|(m, _)| m == *msg)
                        .map(|(_, params)| params.is_empty())
                        .unwrap_or(true)
            })
            .cloned()
            .collect();

        instances.push(CheckedSceneInstance {
            row_ordinal,
            row_name: row.name.clone(),
            target_module: module.clone(),
            target_node: node.clone(),
            for_node_index,
            instance_index,
            accepted_unit_messages,
        });
    }

    Ok(instances)
}

/// 一个具名 AGE 资源：`let red_alpha = material2d.color(0.9, 0.3, 0.2, 0.5)`。
#[derive(Clone, Debug)]
pub struct AgeResource {
    /// Location of the single path literal in its own source module, if present.
    pub path_span: Option<Span>,
    /// 资源名（`red_alpha`）。
    pub name: String,
    /// 声明所在模块键。
    pub module: String,
    /// 端口类型名（`Material2D` / `Mesh2D` / `Model3D`）。
    pub port: String,
    /// PLAN-981（轮 46）：构造器的**稳定符号**（`age.mesh2d.circle.v1`）。
    ///
    /// 只有 `port` 时，`mesh2d.circle(30.0)` 与 `mesh2d.quad(30.0, 40.0)` 都是
    /// `Mesh2D`，构造身份完全丢失：消费者只能按实参个数**猜**形状，而端口声明
    /// 的字段（`Mesh2D` = w,h）对 circle 的单个直径根本不成立。符号来自
    /// `age_resources` 声明表，是跨后端身份，不是本层重新命名的。
    pub op: String,
    /// PLAN-981（轮 46）：作者书写的实参个数（含具名实参与非字面量实参）。
    pub arity: usize,
    /// PLAN-981（轮 46）：**按书写序**的每个实参，缺口用 `Unresolved` 显式占位。
    ///
    /// 此前非字面量实参被整段跳过，`material2d.color(base.r, 0.3, 0.2, 0.5)`
    /// 于是得到 `[0.3, 0.2, 0.5]`——消费者会读成 r=0.3,g=0.2,b=0.5，**静默错位**。
    /// 现在第 4 个分量缺失这件事是可见的，而不是被压缩掉。
    pub args: Vec<AgeResourceArg>,
    /// 构造器实参的 f32 分量（按书写序）；非字面量参数不在此列。
    ///
    /// **只在全部实参都是 f32 字面量时才是完整的**；否则为空（不给局部列表，
    /// 见 `args` 的逐位事实）。`Model3D` 的构造器收**路径字符串**，其值在
    /// [`Self::symbol`]。
    pub components: Vec<f32>,
    /// 构造器的**符号实参**（按书写序）。
    ///
    /// 补这个字段是因为实测发现的静默丢弃：`let ship = model3d.glb("assets/ship.glb")`
    /// 原先 `components` 为**空**——字符串实参既不进 `components`，也没有别处承载，
    /// 消费者拿不到 GLB 路径。现在字符串进本字段；仅在"恰好一个实参且为字符串"
    /// 时给出（多实参下不再用"最后一个字符串"冒充整条构造）。
    pub symbol: Option<String>,
}

/// 一个资源构造器实参的**逐位**事实（PLAN-981 轮 46）。
#[derive(Clone, Debug, PartialEq)]
pub enum AgeResourceArg {
    /// f32 字面量（含一元负号）。
    Float(f32),
    /// 字符串字面量原文（`model3d.glb("assets/ship.glb")` 的路径）。
    Str(String),
    /// 名字实参的末段拼写（模块常量/参数引用，值不在此层求）。
    Symbol(String),
    /// 本批无法解码的实参（字段访问、调用、计算值）。位置仍保留。
    Unresolved,
}

/// 行首 `use ` 语句的字节范围（整行非空白部分）。PLAN-1134：跨单元 store
/// 内联后 handler span 锚到导入语句，数值提升面按该锚点识别 legacy 包 store 体。
fn use_statement_lines(source: &str) -> Vec<(usize, usize)> {
    let mut out = Vec::new();
    let mut offset = 0usize;
    for line in source.split('\n') {
        let trimmed = line.trim_start();
        if trimmed.starts_with("use ") {
            let indent = line.len() - trimmed.len();
            out.push((offset + indent, offset + line.trim_end().len()));
        }
        offset += line.len() + 1;
    }
    out
}

/// 一次 AGE 包编译结果。
#[derive(Debug)]
pub struct AgePackageCompilation {
    pub description: AgePackageDescription,
    pub checked: CheckedModule,
    /// Widget uses resolved to the exact supplied component module, keyed by
    /// the declaring module and widget. Paths are discovered by the host.
    pub widget_refs: std::collections::BTreeMap<(String, String), Vec<AgeWidgetRef>>,
    /// State entry points emitted only by the interactive widget front door.
    pub widget_runtime: Vec<AgeWidgetRuntimeComponent>,
    /// 源函数名 → 绑定器 HIR 符号（脱糖函数与普通函数都在内）。
    ///
    /// **多模块下是有损的**：两个模块各有一个同名 helper 时，本表只留得下一条
    /// （键是源名，不是模块+源名）。多模块消费者必须用
    /// [`AgePackageCompilation::symbol_of_in`] / [`symbols_by_module`]。
    pub symbols: std::collections::BTreeMap<String, String>,
    /// PLAN-981（轮 47）：`(模块全键, 源函数名) → HIR 符号`——跨模块同名不互相覆盖。
    pub symbols_by_module: std::collections::BTreeMap<(String, String), String>,
    /// 包图身份（源 + 模块图 + grammar + 兼容配置）。
    pub input_hash: String,
    /// 脱糖后模块内容的身份（换领域行为即换它；源哈希不含脱糖）。
    pub desugar_hash: u64,
    pub atom_text: String,
    /// PLAN-981（A2C 宿主面真 cl 腿）：本包的**完整绑定图**——A2X packages
    /// 车道（`PackageA2xTarget`）经 `PackageProduct` 消费同一受检包；age 车道
    /// 的调用方据此构造 Product（`CompiledSource` 全 pub 字段 + 本 bound），
    /// 不重跑第二次绑定。
    pub bound: super::packages::BoundPackages,
    /// Phase 2 (`SP2-C`): Package-wide lexical hints computed from full unstubbed sources.
    pub lazy_hints: Option<PackageLazyHints>,
    pub eager_emitted_handlers: usize,
    pub lazy_omitted_handlers: usize,
    /// PLAN-1350: the host-resolved Web calls of this package, one per
    /// distinct Web export the checked sources call. The JS widget consumer
    /// maps `symbol` to the ES import it generates; other targets must
    /// reject a package with a non-empty list.
    pub web_calls: Vec<crate::source::web_imports::AgeWebCallFact>,
    /// PLAN-1350: content identity of the host Web bindings (already mixed
    /// into `input_hash`). `None` when the package was compiled without a
    /// host Web scope.
    pub web_imports_digest: Option<String>,
}

#[derive(Clone, Debug)]
pub struct AgeWidgetRef {
    pub module: String,
    pub node: String,
    pub authored_node: String,
    pub span: Span,
    /// Bindings in the child's declaration order, including authored defaults.
    pub properties: Vec<AgeWidgetProperty>,
    /// Checked connections from the child's declared events to parent messages.
    pub events: Vec<AgeWidgetEvent>,
}

#[derive(Clone, Debug)]
pub struct AgeWidgetEvent {
    pub name: String,
    pub target: String,
}

#[derive(Clone, Debug)]
pub enum AgeWidgetProperty {
    /// A checked evaluator in the parent (argument) or child (default) module.
    Value {
        name: String,
        module: String,
        evaluators: Vec<String>,
        authored_default: bool,
        /// The evaluator accepting the current parent model in interactive packages.
        runtime_evaluator: Option<String>,
    },
    /// A scoped argument checked inside the enclosing authored view loops.
    ScopedValue {
        name: String,
        checker: String,
        span: Span,
    },
    /// A child message channel bound to a declared parent message.
    Message {
        name: String,
        target: String,
        payload: Vec<String>,
    },
}

pub type AgeWidgetRefs = std::collections::BTreeMap<(String, String), Vec<AgeWidgetRef>>;

impl AgePackageCompilation {
    pub fn entry_node(&self) -> Option<&ComponentNode> {
        let unit = self.bound.units.get(&self.description.entry)?;
        unit.age_components.first().map(|(node, _, _)| node)
    }

    pub fn first_widget_ref(&self) -> Option<&AgeWidgetRef> {
        self.widget_refs.values().find_map(|refs| refs.first())
    }

    /// 源名 → 绑定器给出的 HIR 符号（`sf_<mangled>`），供 AV/A2R 消费者按
    /// 同一事实取函数；查不到返回 None（不猜命名规则）。
    pub fn symbol_of(&self, source_name: &str) -> Option<String> {
        self.symbols.get(source_name).cloned()
    }

    /// PLAN-981（轮 47）：在**指定模块**里取源函数名的 HIR 符号。
    ///
    /// 多模块包里同名 helper 是合法的（各自 mangle 成不同符号），`symbol_of`
    /// 按源名查会在两个模块间任选一个——消费端必须用本方法。
    pub fn symbol_of_in(&self, module: &str, source_name: &str) -> Option<String> {
        self.symbols_by_module
            .get(&(module.to_string(), source_name.to_string()))
            .cloned()
    }

    /// 证据身份（与 979 领域接面同元组：id/version/grammar/源/兼容配置）。
    pub fn identity(&self) -> super::domain::DomainIdentity {
        super::domain::DomainIdentity {
            id: AGE_PACKAGE_DOMAIN,
            version: super::domain::DomainVersion { major: 1, minor: 0 },
            grammar_id: self.description.grammar_id.clone(),
            input_hash: self.input_hash.clone(),
            compat: matches!(self.description.alias, LegacyWidgetAlias::Accept),
        }
    }
}

/// AGE 包前门：多模块源 → 同一次解析 → 共享绑定 → 唯一 verify → 版本化描述。
///
/// `inputs` 是宿主提供的模块闭包（无文件系统发现/源拼接）；`entry` 是
/// `pkg::mod` 形式的入口模块键（与 960 同一身份格式）。
pub fn compile_age_package(
    inputs: &[PackageModuleInput],
    entry: &str,
    alias: LegacyWidgetAlias,
    capabilities: &[String],
) -> Result<AgePackageCompilation, Vec<Diagnostic>> {
    compile_age_package_with_scenario(
        inputs,
        entry,
        alias,
        capabilities,
        &crate::source::age_component::ComponentScenario {
            instances: 0,
            ops: Vec::new(),
        },
    )
}

/// PLAN-1166 T-03: the verified event program of a package-mode component.
///
/// The event derivation runs over the **bound** entry component (its names are
/// already mangled), its generated items are appended to the bound merged
/// program, and the package lane's resolution/typecheck/emit/verify tail runs
/// unchanged. The result is what the stateful AC lane lowers.
pub struct PackageEventChecked {
    pub checked: crate::verify::CheckedModule,
    pub fields: Vec<(String, String)>,
    pub handlers: Vec<crate::source::age_component::ComponentEventHandlerOut>,
    pub text_def_ids: Vec<String>,
    pub scene_values: Vec<EventSceneValue>,
    pub batch_values: Vec<EventBatchValue>,
    pub cell_names: Vec<String>,
    pub text_leaf_count: usize,
    pub list_fields: Vec<bool>,
    pub absent_handlers: Vec<(String, String)>,
    pub hir_profile: crate::source::SourceProfile,
    /// PLAN-1191 F5: selected root component identity and source location.
    pub root_component: crate::source::age_component::RootComponentLocation,
    /// Package graph identity (entry + every bound module).
    pub input_hash: String,
}

/// PLAN-1166 T-03: the binder's (bind name → mangled symbol) map for one
/// module's `use` imports. A symbol that the binder did not declare is left
/// out (the binder already refused it, so this is a consistency check, not a
/// second visibility pass).
fn import_symbol_map(
    imports: &[crate::source::packages::PackageImport],
    bound: &crate::source::packages::BoundPackages,
    entry: &str,
    own_package: &str,
) -> std::collections::BTreeMap<String, (String, bool)> {
    let mut map = std::collections::BTreeMap::new();
    for import in imports {
        let (package, module, item): (&str, String, &str) = match import.path.as_slice() {
            [module, item] => (own_package, module.clone(), item.as_str()),
            [package, module, item] => (package.as_str(), module.clone(), item.as_str()),
            // PLAN-120（T-14）/ PLAN-1097 P-02: a nested package module
            // (`bps.navigation.filetree.tree_util: toggle_id`). The binder
            // joins the middle segments into the dotted module id; the derived
            // items need the same symbol mapping or the call stays bare.
            [package, rest @ .., item] if rest.len() >= 2 => {
                (package.as_str(), rest.join("."), item.as_str())
            }
            _ => continue,
        };
        let bound_name = import.bound_name().to_string();
        let fn_sym = crate::source::packages::fn_symbol(package, &module, item, entry);
        if bound.origins.contains_key(&fn_sym) {
            map.insert(bound_name, (fn_sym, false));
            continue;
        }
        let global_sym = crate::source::packages::global_symbol(package, &module, item);
        if bound.globals.contains_key(&global_sym) {
            map.insert(bound_name, (global_sym, false));
            continue;
        }
        let type_sym = crate::source::packages::type_symbol(package, &module, item);
        if bound.type_origins.contains_key(&type_sym) {
            map.insert(bound_name, (type_sym, true));
        }
    }
    // Handler expressions are derived after the package binder grafts math3d.
    // Bind calls through the same namespace when the entry uses the graft.
    let math_module = ["std", "age_math3d"];
    if let (Some(root), Some(math)) = (bound.units.get(entry), bound.units.get("std::age_math3d")) {
        let local_module = format!("{own_package}::math3d");
        let implicit = !bound.units.contains_key(&local_module)
            && !root.declarations.contains_key("math3d")
            && !root.imports.iter().any(|import| import.bound_name() == "math3d");
        let aliases = root.imports.iter()
            .filter(|import| import.path == math_module)
            .map(|import| import.bound_name())
            .chain(implicit.then_some("math3d"));
        for alias in aliases {
            for (symbol, (package, module, name)) in &bound.origins {
                if package == "std" && module == "age_math3d" && math.exports.contains(name) {
                    map.insert(format!("{alias}.{name}"), (symbol.clone(), false));
                }
            }
        }
    }
    // The entry module's OWN declarations are mangled too (a handler may call
    // a local helper such as `eval_expr`). Imports keep precedence.
    for (symbol, (package, module, name)) in &bound.origins {
        let key = format!("{package}::{module}");
        if key == entry || module == entry {
            map.entry(name.clone()).or_insert((symbol.clone(), false));
        }
    }
    for (symbol, (package, module, name)) in &bound.type_origins {
        if package == "std" && module == "age_math3d" {
            map.insert(format!("math3d.{name}"), (symbol.clone(), true));
        }
        let key = format!("{package}::{module}");
        if key == entry || module == entry {
            map.entry(name.clone()).or_insert((symbol.clone(), true));
        }
    }
    // A widget-property model field can name a record the entry module never
    // imported (013's `st_todos List<Todo>`: `Todo` is declared in a sibling
    // module of the same package). Bind such a name to its declaration only
    // when the whole program has exactly one type of that name; an ambiguous
    // name stays unresolved and fails by name later.
    let mut unique: std::collections::BTreeMap<&str, Option<&str>> =
        std::collections::BTreeMap::new();
    for (symbol, (_, _, name)) in &bound.type_origins {
        unique
            .entry(name.as_str())
            .and_modify(|slot| {
                if slot.as_deref() != Some(symbol.as_str()) {
                    *slot = None;
                }
            })
            .or_insert(Some(symbol.as_str()));
    }
    for (name, symbol) in unique {
        if let Some(symbol) = symbol {
            map.entry(name.to_string())
                .or_insert((symbol.to_string(), true));
        }
    }
    map
}

fn rewrite_type_ann(
    ann: &mut crate::source::ast::TypeAnn,
    map: &std::collections::BTreeMap<String, (String, bool)>,
) {
    use crate::source::ast::{TypeAnn, TypeRef};
    match &mut ann.kind {
        TypeRef::Record(name) => {
            if let Some((symbol, is_type)) = map.get(&name.name) {
                if *is_type {
                    name.name = symbol.clone();
                }
            }
        }
        TypeRef::Optional(inner) => rewrite_type_ann(inner, map),
        TypeRef::Generic { args, .. } => {
            for arg in args {
                rewrite_type_ann(arg, map);
            }
        }
        _ => {}
    }
    let _ = std::mem::size_of::<TypeAnn>();
}

/// The AC event bodies are derived separately from the bound page helpers.
/// Preserve the same lexical scope at imported Store call sites, without
/// adding any provider-private symbols to the consumer's ordinary imports.
struct DerivedSymbols<'a> {
    names: &'a std::collections::BTreeMap<String, (String, bool)>,
    store_calls: std::collections::BTreeMap<(usize, usize), std::collections::BTreeMap<&'a str, &'a str>>,
}

fn rewrite_expr(
    expr: &mut crate::source::ast::Expr,
    map: &DerivedSymbols<'_>,
) {
    use crate::source::ast::{Arg, ExprKind};
    let call = matches!(&expr.kind, ExprKind::Call { .. });
    match &mut expr.kind {
        ExprKind::Var(name) | ExprKind::Call { callee: name, .. } => {
            // A type name reaches the expression surface as its constructor
            // (`HiddenRecord_App_0 { … }`); mapping it is how the bare
            // synthesized name and its mangled declaration stay one type.
            let helper = call.then(|| map.store_calls.get(&(name.span.start, name.span.end)))
                .flatten().and_then(|scope| scope.get(name.name.as_str()));
            if let Some(symbol) = helper {
                name.name = (*symbol).to_owned();
            } else if let Some((symbol, _)) = map.names.get(&name.name) {
                name.name = symbol.clone();
            }
            if let ExprKind::Call { args, .. } = &mut expr.kind {
                for arg in args {
                    match arg {
                        Arg::Pos(value) | Arg::MovePos(value) | Arg::Named { value, .. } => {
                            rewrite_expr(value, map)
                        }
                    }
                }
            }
        }
        ExprKind::Method { recv, name, args }
        | ExprKind::MethodCall { recv, name, args, instance: None } => {
            for arg in args.iter_mut() {
                match arg {
                    Arg::Pos(value) | Arg::MovePos(value) | Arg::Named { value, .. } => {
                        rewrite_expr(value, map)
                    }
                }
            }
            if let ExprKind::Var(owner) = &recv.kind {
                let qualified = format!("{}.{}", owner.name, name.name);
                if let Some((symbol, false)) = map.names.get(&qualified) {
                    expr.kind = ExprKind::Call {
                        callee: super::ast::Ident { name: symbol.clone(), span: expr.span },
                        args: std::mem::take(args),
                    };
                    return;
                }
            }
            rewrite_expr(recv, map);
        }
        // The AGE record profile spells the same call as `MethodCall`; a
        // placeholder receiver (`List<Record>.new()`) or a record constructor
        // in its arguments is only reachable through this arm.
        ExprKind::MethodCall { recv, args, .. } => {
            rewrite_expr(recv, map);
            for arg in args {
                match arg {
                    Arg::Pos(value) | Arg::MovePos(value) | Arg::Named { value, .. } => {
                        rewrite_expr(value, map)
                    }
                }
            }
        }
        ExprKind::Field { base, .. } => rewrite_expr(base, map),
        ExprKind::PySlice { base, bounds } => {
            rewrite_expr(base, map);
            for bound in bounds.iter_mut().flatten() {
                rewrite_expr(bound, map);
            }
        }
        ExprKind::Binary { lhs, rhs, .. } => {
            rewrite_expr(lhs, map);
            rewrite_expr(rhs, map);
        }
        ExprKind::Unary { operand, .. } => rewrite_expr(operand, map),
        ExprKind::Index { base, index } => {
            rewrite_expr(base, map);
            rewrite_expr(index, map);
        }
        ExprKind::If {
            cond,
            then,
            else_chain,
            els,
            ..
        } => {
            rewrite_expr(cond, map);
            rewrite_expr(then, map);
            for (condition, value) in else_chain.iter_mut() {
                rewrite_expr(condition, map);
                rewrite_expr(value, map);
            }
            if let Some(value) = els {
                rewrite_expr(value, map);
            }
        }
        ExprKind::TupleLit(values) | ExprKind::ArrayLit(values) => {
            for value in values {
                rewrite_expr(value, map);
            }
        }
        ExprKind::TextDisplay(inner) | ExprKind::Await(inner) | ExprKind::Go(inner) => {
            rewrite_expr(inner, map)
        }
        ExprKind::Range { start, end, .. } => {
            rewrite_expr(start, map);
            rewrite_expr(end, map);
        }
        ExprKind::CallValue {
            callee: value,
            args,
        } => {
            rewrite_expr(value, map);
            for arg in args {
                match arg {
                    Arg::Pos(value) | Arg::MovePos(value) | Arg::Named { value, .. } => {
                        rewrite_expr(value, map)
                    }
                }
            }
        }
        ExprKind::ConstCall { callee, args, .. } => {
            if let Some((symbol, is_type)) = map.names.get(&callee.name) {
                if !*is_type {
                    callee.name = symbol.clone();
                }
            }
            for arg in args {
                match arg {
                    Arg::Pos(value) | Arg::MovePos(value) | Arg::Named { value, .. } => {
                        rewrite_expr(value, map)
                    }
                }
            }
        }
        ExprKind::ArrayConditionalElem { cond, value } => {
            rewrite_expr(cond, map);
            rewrite_expr(value, map);
        }
        ExprKind::ObjectLit { fields } => {
            for field in fields {
                rewrite_expr(&mut field.value, map);
            }
        }
        // A record-list view-data initializer is projected as a named
        // constructor of the synthesized record; its type name needs the same
        // rewrite as the annotation, or bind reports the bare name as unknown.
        ExprKind::CtorNamed { ty, args, fields } => {
            if let Some((symbol, _)) = map.names.get(&ty.name) {
                ty.name = symbol.clone();
            }
            for arg in args {
                rewrite_type_ann(arg, map.names);
            }
            for field in fields {
                rewrite_expr(&mut field.value, map);
            }
        }
        // PLAN-1097 T-03b P-03: a list placeholder is emitted as
        // `List<Record>.new()`; the type name lives in the receiver's type
        // arguments, which the annotation rewrite alone does not reach.
        ExprKind::GenericType { name, args } => {
            if let Some((symbol, _)) = map.names.get(&name.name) {
                name.name = symbol.clone();
            }
            for arg in args {
                rewrite_type_ann(arg, map.names);
            }
        }
        ExprKind::GridLit { rows, .. } => {
            for row in rows {
                for value in row {
                    rewrite_expr(value, map);
                }
            }
        }
        _ => {}
    }
}

fn rewrite_view_item(
    item: &mut crate::source::age_component::ComponentViewItem,
    map: &DerivedSymbols<'_>,
) {
    use crate::source::age_component::ComponentViewItem;
    match item {
        ComponentViewItem::Text(text) => rewrite_expr(&mut text.expr, map),
        ComponentViewItem::Element(element) => {
            for child in element.items.iter_mut() {
                rewrite_view_item(child, map);
            }
        }
        _ => {}
    }
}

fn rewrite_stmt(
    stmt: &mut crate::source::ast::Stmt,
    map: &DerivedSymbols<'_>,
) {
    use crate::source::ast::{Block, Stmt};
    match stmt {
        Stmt::ExprStmt { value, .. } => rewrite_expr(value, map),
        Stmt::Let { value, ann, .. } => {
            rewrite_expr(value, map);
            if let Some(ann) = ann {
                rewrite_type_ann(ann, map.names);
            }
        }
        Stmt::Assign { value, target, .. } => {
            rewrite_expr(value, map);
            let _ = target;
        }
        Stmt::Return { value, .. } => rewrite_expr(value, map),
        Stmt::If {
            cond, then, els, ..
        } => {
            rewrite_expr(cond, map);
            rewrite_block(then, map);
            if let Some(block) = els {
                rewrite_block(block, map);
            }
        }
        Stmt::While { cond, body, .. } => {
            rewrite_expr(cond, map);
            rewrite_block(body, map);
        }
        Stmt::Loop { body, .. } => rewrite_block(body, map),
        Stmt::ForIn { iter, body, .. } => {
            rewrite_expr(iter, map);
            rewrite_block(body, map);
        }
        Stmt::LetDestruct { names, value, .. } => {
            let _ = names;
            rewrite_expr(value, map);
        }
        Stmt::Hold { body, .. } => rewrite_block(body, map),
        Stmt::IndexAssign(assign) => {
            let _ = &assign.base;
            rewrite_expr(&mut assign.index, map);
            rewrite_expr(&mut assign.value, map);
        }
        Stmt::PlaceAssign(assign) => {
            for step in &mut assign.steps {
                if let crate::source::ast::PlaceStep::Index(index) = step {
                    rewrite_expr(index, map);
                }
            }
            rewrite_expr(&mut assign.value, map);
        }
        Stmt::IsMatch { arms, .. } => {
            for arm in arms {
                rewrite_block(&mut arm.body, map);
            }
        }
        Stmt::AggIsMatch {
            scrutinee, arms, ..
        } => {
            rewrite_expr(scrutinee, map);
            for arm in arms {
                if let Some(guard) = &mut arm.guard {
                    rewrite_expr(guard, map);
                }
                match &mut arm.body {
                    crate::source::ast::AggArmBody::Block(block) => rewrite_block(block, map),
                    crate::source::ast::AggArmBody::Expr(expr) => rewrite_expr(expr, map),
                }
            }
        }
        Stmt::Try {
            body,
            catch,
            finally,
            ..
        } => {
            rewrite_block(body, map);
            if let Some(catch) = catch {
                rewrite_block(&mut catch.body, map);
            }
            if let Some(finally) = finally {
                rewrite_block(finally, map);
            }
        }
        Stmt::With { expr, body, .. } => {
            rewrite_expr(expr, map);
            rewrite_block(body, map);
        }
        Stmt::Yield { value, .. } => rewrite_expr(value, map),
        _ => {}
    }
    let _ = std::mem::size_of::<Block>();
}

fn rewrite_block(
    block: &mut crate::source::ast::Block,
    map: &DerivedSymbols<'_>,
) {
    for stmt in &mut block.stmts {
        rewrite_stmt(stmt, map);
    }
}

/// Shift one span by `delta` (module-local -> flat).
fn shift(span: &mut crate::atom_text::Span, delta: usize) {
    span.start += delta;
    span.end += delta;
}

fn shift_ann(ann: &mut crate::source::ast::TypeAnn, delta: usize) {
    shift(&mut ann.span, delta);
    match &mut ann.kind {
        crate::source::ast::TypeRef::Optional(inner) => shift_ann(inner, delta),
        crate::source::ast::TypeRef::Generic { args, .. } => {
            for arg in args {
                shift_ann(arg, delta);
            }
        }
        crate::source::ast::TypeRef::Record(name) | crate::source::ast::TypeRef::TyVar(name) => {
            shift(&mut name.span, delta)
        }
        _ => {}
    }
}

fn shift_expr(expr: &mut crate::source::ast::Expr, delta: usize) {
    use crate::source::ast::{Arg, ExprKind};
    shift(&mut expr.span, delta);
    match &mut expr.kind {
        ExprKind::Var(name) => shift(&mut name.span, delta),
        ExprKind::Call { callee, args } => {
            shift(&mut callee.span, delta);
            for arg in args {
                shift_arg(arg, delta);
            }
        }
        ExprKind::ConstCall { callee, args, .. } => {
            shift(&mut callee.span, delta);
            for arg in args {
                shift_arg(arg, delta);
            }
        }
        ExprKind::Method { recv, name, args } => {
            shift_expr(recv, delta);
            shift(&mut name.span, delta);
            for arg in args {
                shift_arg(arg, delta);
            }
        }
        ExprKind::Binary { lhs, rhs, .. } => {
            shift_expr(lhs, delta);
            shift_expr(rhs, delta);
        }
        ExprKind::Unary { operand, .. } => shift_expr(operand, delta),
        ExprKind::Index { base, index } => {
            shift_expr(base, delta);
            shift_expr(index, delta);
        }
        ExprKind::If {
            cond,
            then,
            else_chain,
            els,
            ..
        } => {
            shift_expr(cond, delta);
            shift_expr(then, delta);
            for (condition, value) in else_chain.iter_mut() {
                shift_expr(condition, delta);
                shift_expr(value, delta);
            }
            if let Some(value) = els {
                shift_expr(value, delta);
            }
        }
        ExprKind::TupleLit(values) | ExprKind::ArrayLit(values) => {
            for value in values {
                shift_expr(value, delta);
            }
        }
        ExprKind::TextDisplay(inner) | ExprKind::Await(inner) | ExprKind::Go(inner) => {
            shift_expr(inner, delta)
        }
        ExprKind::Range { start, end, .. } => {
            shift_expr(start, delta);
            shift_expr(end, delta);
        }
        ExprKind::CallValue { callee, args } => {
            shift_expr(callee, delta);
            for arg in args {
                shift_arg(arg, delta);
            }
        }
        ExprKind::Field { base, name } => {
            shift_expr(base, delta);
            shift(&mut name.span, delta);
        }
        ExprKind::ArrayConditionalElem { cond, value } => {
            shift_expr(cond, delta);
            shift_expr(value, delta);
        }
        _ => {}
    }
}

fn shift_arg(arg: &mut crate::source::ast::Arg, delta: usize) {
    use crate::source::ast::Arg;
    match arg {
        Arg::Pos(value) | Arg::MovePos(value) => shift_expr(value, delta),
        Arg::Named { name, value, span } => {
            shift(&mut name.span, delta);
            shift_expr(value, delta);
            shift(span, delta);
        }
    }
}

fn shift_block(block: &mut crate::source::ast::Block, delta: usize) {
    shift(&mut block.span, delta);
    for stmt in &mut block.stmts {
        shift_stmt(stmt, delta);
    }
}

fn shift_stmt(stmt: &mut crate::source::ast::Stmt, delta: usize) {
    use crate::source::ast::Stmt;
    match stmt {
        Stmt::ExprStmt { value, span } => {
            shift_expr(value, delta);
            shift(span, delta);
        }
        Stmt::Let {
            kw,
            name,
            ann,
            value,
            span,
            ..
        } => {
            shift(kw, delta);
            shift(&mut name.span, delta);
            if let Some(ann) = ann {
                shift_ann(ann, delta);
            }
            shift_expr(value, delta);
            shift(span, delta);
        }
        Stmt::Assign {
            target,
            value,
            span,
        } => {
            shift(&mut target.base.span, delta);
            shift_expr(value, delta);
            shift(span, delta);
        }
        Stmt::Return { value, .. } => shift_expr(value, delta),
        Stmt::If {
            cond, then, els, ..
        } => {
            shift_expr(cond, delta);
            shift_block(then, delta);
            if let Some(block) = els {
                shift_block(block, delta);
            }
        }
        Stmt::While { cond, body, .. } => {
            shift_expr(cond, delta);
            shift_block(body, delta);
        }
        Stmt::Loop { body, .. } => shift_block(body, delta),
        Stmt::ForIn { iter, body, .. } => {
            shift_expr(iter, delta);
            shift_block(body, delta);
        }
        _ => {}
    }
}

/// PLAN-1166 T-06: re-anchor derived items from module-local spans into the
/// merged program's flat span space (segment.start + local). Without this the
/// appended items look as if they sat at the start of module 0 and surface
/// checks attribute their types to the wrong module.
fn reanchor_items(items: &mut [Item], delta: usize) {
    if delta == 0 {
        return;
    }
    for item in items {
        match item {
            Item::Fn(function) => {
                shift(&mut function.span, delta);
                shift(&mut function.name.span, delta);
                shift_ann(&mut function.ret, delta);
                for param in &mut function.params {
                    shift(&mut param.span, delta);
                    shift(&mut param.name.span, delta);
                    shift_ann(&mut param.ty, delta);
                }
                shift_block(&mut function.body, delta);
            }
            Item::Store(store) => {
                shift(&mut store.span, delta);
                shift(&mut store.name.span, delta);
                shift_ann(&mut store.ty, delta);
                shift_expr(&mut store.value, delta);
            }
            Item::Const(constant) => {
                shift(&mut constant.span, delta);
                shift(&mut constant.name.span, delta);
                shift_ann(&mut constant.ty, delta);
                shift_expr(&mut constant.value, delta);
            }
            Item::Type(record) => {
                shift(&mut record.span, delta);
                shift(&mut record.name.span, delta);
                for field in &mut record.fields {
                    shift(&mut field.span, delta);
                    shift(&mut field.name.span, delta);
                    shift_ann(&mut field.ty, delta);
                }
            }
            _ => {}
        }
    }
}

/// Rewrite every imported name in `items` to the binder's mangled symbol so
/// the resolver sees declarations it can find (the binder rewrote its own
/// items; appended generated items were never through that pass).
fn rewrite_derived_items(
    items: &mut [Item],
    imports: &[crate::source::packages::PackageImport],
    bound: &crate::source::packages::BoundPackages,
    entry: &str,
    own_package: &str,
    synthetic: &std::collections::BTreeMap<String, String>,
) {
    let mut map = import_symbol_map(imports, bound, entry, own_package);
    for (name, symbol) in synthetic {
        map.insert(name.clone(), (symbol.clone(), true));
    }
    let mut symbols = DerivedSymbols { names: &map, store_calls: Default::default() };
    if let Some(unit) = bound.units.get(entry) {
        for (anchor, owners) in &unit.age_store_owners {
            if owners.len() != 1 {
                continue;
            }
            let Some((pkg, module)) = owners.first().and_then(|owner| owner.split_once("::")) else {
                continue;
            };
            for (symbol, (owner_pkg, owner_module, name)) in &bound.origins {
                if owner_pkg == pkg && owner_module == module {
                    symbols.store_calls.entry(*anchor).or_default().insert(name, symbol);
                }
            }
        }
    }
    apply_derived_symbols(items, &symbols);
}

fn apply_symbol_map(items: &mut [Item], map: &std::collections::BTreeMap<String, (String, bool)>) {
    apply_derived_symbols(items, &DerivedSymbols { names: map, store_calls: Default::default() });
}

fn apply_derived_symbols(items: &mut [Item], map: &DerivedSymbols<'_>) {
    if map.names.is_empty() && map.store_calls.is_empty() {
        return;
    }
    for item in items {
        match item {
            Item::Fn(function) => {
                rewrite_type_ann(&mut function.ret, map.names);
                for param in &mut function.params {
                    rewrite_type_ann(&mut param.ty, map.names);
                }
                rewrite_block(&mut function.body, map);
            }
            Item::Store(store) => {
                rewrite_type_ann(&mut store.ty, map.names);
                rewrite_expr(&mut store.value, map);
            }
            Item::Const(constant) => {
                rewrite_type_ann(&mut constant.ty, map.names);
                rewrite_expr(&mut constant.value, map);
            }
            Item::Type(record) => {
                for field in &mut record.fields {
                    rewrite_type_ann(&mut field.ty, map.names);
                }
            }
            _ => {}
        }
    }
}

fn bundle_has_dyn_or_object(bundle: &crate::hir::Bundle) -> bool {
    bundle.modules.iter().any(|m| {
        m.types.iter().any(|t| {
            matches!(
                t.kind,
                crate::hir::TypeKind::Dyn | crate::hir::TypeKind::Object { .. }
            )
        })
    })
}

pub fn compile_age_package_event_program(
    inputs: &[crate::source::packages::PackageModuleInput],
    entry: &str,
    alias: LegacyWidgetAlias,
    capabilities: &[String],
    node_index: Option<usize>,
    emit_texts: bool,
) -> Result<PackageEventChecked, Vec<Diagnostic>> {
    compile_age_package_event_program_with_node(
        inputs,
        entry,
        alias,
        capabilities,
        node_index,
        emit_texts,
        None,
    )
}

/// PLAN-1105 T-06: the same derivation, with the entry module's root component
/// named explicitly. An entry module may declare several components (the
/// PLAN-1101 3D root declares `Platform`/`Marker` ahead of `Game`); without a
/// name the derivation requires exactly one and refuses an ambiguous module by
/// name instead of silently taking the first declaration.
pub fn compile_age_package_event_program_with_node(
    inputs: &[crate::source::packages::PackageModuleInput],
    entry: &str,
    alias: LegacyWidgetAlias,
    capabilities: &[String],
    node_index: Option<usize>,
    emit_texts: bool,
    entry_node: Option<&str>,
) -> Result<PackageEventChecked, Vec<Diagnostic>> {
    compile_age_package_event_lane(inputs, entry, alias, capabilities, node_index, emit_texts, entry_node, false, None)
}

thread_local! {
    // The CST package binder is shared with the runtime view path. Only
    // static event compilation discards scenario observations after binding.
    static ONE_INITIALIZER: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

pub(crate) fn single_initializer_body() -> bool {
    ONE_INITIALIZER.with(|flag| flag.get())
}

fn with_initializer_policy<T>(single: bool, f: impl FnOnce() -> T) -> T {
    struct Restore(bool);
    impl Drop for Restore {
        fn drop(&mut self) {
            ONE_INITIALIZER.with(|flag| flag.set(self.0));
        }
    }
    let _restore = Restore(ONE_INITIALIZER.with(|flag| flag.replace(single)));
    f()
}

/// A statically linked desktop root can export more than one external props
/// writer. Each additional def id follows the original seed in field order.
/// Declaration initialization and authored functions always stay intact.
pub fn compile_static_age_package_events(
    inputs: &[PackageModuleInput],
    entry: &str,
    alias: LegacyWidgetAlias,
    capabilities: &[String],
    entry_node: Option<&str>,
) -> Result<(PackageEventChecked, Vec<String>), Vec<Diagnostic>> {
    let mut pages = Vec::new();
    let checked = compile_age_package_event_lane(
        inputs, entry, alias, capabilities, None, true, entry_node, false, Some(&mut pages),
    )?;
    Ok((checked, pages))
}

// Work on compiler-synthesized items before the package merge. The seed is
// exactly one write per scalar parameter, followed by return 0. Keep each
// borrowed string together with its owned clone. Lists and records have no
// seed parameter. Ordinary seed signatures remain ABI-compatible.
fn page_static_seed(items: &mut Vec<Item>, pages: &mut Vec<String>) -> Result<(), Vec<Diagnostic>> {
    let Some(seed) = items.iter_mut().find_map(|item| match item {
        Item::Fn(function) if function.name.name == "__age_ev_seed" => Some(function),
        _ => None,
    }) else {
        return Ok(());
    };
    if seed.params.len() <= u8::MAX as usize {
        return Ok(());
    }
    if seed.body.stmts.len() != seed.params.len() + 1
        || !matches!(seed.body.stmts.last(), Some(Stmt::Return { .. }))
    {
        return Err(vec![text_diag(
            "source.age.component-unsupported",
            "cannot page non-scalar seed writes",
            seed.span,
        )]);
    }
    // Two native carriers per string plus one leading state word.
    const PAGE: usize = u8::MAX as usize / 2;
    let ret = seed.body.stmts.pop().unwrap();
    let params = std::mem::take(&mut seed.params);
    let writes = std::mem::take(&mut seed.body.stmts);
    let mut parts = params.chunks(PAGE).zip(writes.chunks(PAGE)).enumerate().map(
        |(i, (args, body))| {
            let mut part = seed.clone();
            if i > 0 {
                part.name.name.push_str(&format!("_{i}"));
                pages.push(super::adapter::free_fn_def_id(&part.name.name));
            }
            part.params.extend_from_slice(args);
            part.body.stmts.extend_from_slice(body);
            part.body.stmts.push(ret.clone());
            part
        },
    ).collect::<Vec<_>>();
    *seed = parts.remove(0);
    items.extend(parts.into_iter().map(Item::Fn));
    Ok(())
}

/// The renderer binds file-backed Model3D resources using the checked scene description.
/// The resident AV program evaluates scene fields and handlers without opening model files.
pub fn compile_age_resident_scene_events(
    inputs: &[crate::source::packages::PackageModuleInput],
    entry: &str,
    alias: LegacyWidgetAlias,
    capabilities: &[String],
    entry_node: &str,
) -> Result<PackageEventChecked, Vec<Diagnostic>> {
    compile_age_package_event_lane(inputs, entry, alias, capabilities, None, false, Some(entry_node), true, None)
}

#[allow(clippy::too_many_arguments)]
fn compile_age_package_event_lane(
    inputs: &[crate::source::packages::PackageModuleInput],
    entry: &str,
    alias: LegacyWidgetAlias,
    capabilities: &[String],
    node_index: Option<usize>,
    emit_texts: bool,
    entry_node: Option<&str>,
    scene_resources_in_host: bool,
    static_seed_pages: Option<&mut Vec<String>>,
) -> Result<PackageEventChecked, Vec<Diagnostic>> {
    // The package entry serves the state-root lane, so it runs the derivation
    // under that lane's (wider) model-field surface.
    // Keep all synthesized names when authored code can refer to one.
    // Otherwise avoid constructing N identical initializer bodies just to
    // discard N-1 after package binding. Type checks still visit every field.
    let single = static_seed_pages.is_some()
        && !inputs.iter().any(|unit| unit.source.contains("__age_state_"));
    let derived = with_initializer_policy(single, || crate::source::age_component::with_root_lane(|| {
        crate::source::age_component::derive_package_event_items(
            inputs,
            entry,
            alias,
            capabilities,
            node_index,
            emit_texts,
            entry_node,
            static_seed_pages.is_some(),
        )
    }))?;
    let mut derived = derived;
    let static_root = static_seed_pages.is_some();
    if let Some(pages) = static_seed_pages {
        page_static_seed(&mut derived.items, pages)?;
    }
    let mut product = derived.product;
    if scene_resources_in_host {
        prune_resident_model_globals(&mut product.bound);
    }
    if let Some(component) = product.age_components.iter().find(|component| {
        component.module == entry && entry_node.is_none_or(|name| component.node.name.name == name)
    }) {
        append_static_scene_reads(&component.node, &mut derived.items, &mut derived.scene_values)?;
    }
    if capabilities
        .iter()
        .any(|cap| cap == super::age_resources::CAP_AGE2D_RESOURCE)
    {
        append_material_reads(
            &product.bound,
            &mut derived.items,
            &mut derived.scene_values,
        );
    }
    // The package lane's AGE-component evaluation functions (view texts,
    // computed properties) belong to the AV/widget runtime; the AC event lane
    // derives its own entries and cells, and those functions carry slot shapes
    // the owned lowering surface does not accept. Drop them (roots only —
    // nothing else in the merged program calls them).
    {
        let mut page_only: std::collections::BTreeSet<String> = product
            .bound
            .origins
            .iter()
            .filter(|(_, (_, _, name))| name.starts_with(AGE_PACKAGE_HIDDEN_PREFIX))
            .map(|(symbol, _)| symbol.clone())
            .collect();
        if static_root {
            // Each synthetic scenario getter runs the *same complete*
            // instance_stmts and only differs in the final return. The
            // desktop entries use their own cells and init, not these
            // scenario observations. Keep one full validation body per
            // component (including every initializer) and any explicitly
            // referenced getter. Match actual field registrations, never
            // a prefix that might also match an authored function.
            let referenced: Vec<_> = inputs
                .iter()
                .filter(|unit| unit.source.contains("__age_state_"))
                .collect();
            for (node_index, component) in product.age_components.iter().enumerate() {
                let Some((package, module)) = component.module.split_once("::") else {
                    continue;
                };
                let mut kept_initializer = false;
                for field in &component.node.fields {
                    let ty = field.ty.trim_start();
                    if ty.starts_with('[') && !ty.starts_with("[]") {
                        continue;
                    }
                    let name = super::age_component::state_fn_name_at(node_index, 0, &field.name);
                    let symbol = super::packages::fn_symbol(package, module, &name, entry);
                    if !product.bound.origins.contains_key(&symbol) {
                        continue;
                    }
                    if kept_initializer && !referenced.iter().any(|u| u.source.contains(&name)) {
                        page_only.insert(symbol);
                    }
                    kept_initializer = true;
                }
            }
        }
        product.bound.program.items.retain(|item| match item {
            Item::Fn(function) => !page_only.contains(&function.name.name),
            _ => true,
        });
        if single {
            // A signature registered for legacy view binding must never
            // become an executable root, even if the naming rules change.
            for item in &product.bound.program.items {
                if let Item::Fn(f) = item {
                    if f.body.stmts.is_empty()
                        && product.bound.origins.get(&f.name.name)
                            .is_some_and(|(_, _, name)| name.starts_with("__age_state_"))
                    {
                        return Err(vec![text_diag(
                            "source.age.state-observation",
                            "an unmaterialized static observation escaped package binding",
                            f.span,
                        )]);
                    }
                }
            }
        }
    }
    let own_package = entry
        .split_once("::")
        .map(|(package, _)| package)
        .unwrap_or(entry);
    // Module-local spans -> the merged program's flat space, so diagnostics on
    // the appended items are attributed to the entry module.
    let delta = product
        .bound
        .segment_start(&derived.entry_module)
        .unwrap_or(0);
    // The component's synthesized records (`__age_p_hidden_record_*` and the
    // sparse variant) are already declared in the bound program under their
    // mangled symbol (the widget-property projection authored them there). The
    // derived cells must name that symbol too; a bare duplicate would become a
    // second, unequal nominal type and the cell read would fail `global.type`.
    let mut synthetic: std::collections::BTreeMap<String, String> =
        std::collections::BTreeMap::new();
    {
        let declared: std::collections::BTreeSet<&str> = product
            .bound
            .program
            .items
            .iter()
            .filter_map(|item| match item {
                Item::Type(record) => Some(record.name.name.as_str()),
                _ => None,
            })
            .collect();
        let (package, module) = entry.split_once("::").unwrap_or((entry, entry));
        let names: Vec<String> = derived
            .items
            .iter()
            .filter_map(|item| match item {
                Item::Type(record) => Some(record.name.name.clone()),
                _ => None,
            })
            .collect();
        for name in names {
            let symbol = crate::source::packages::type_symbol(package, module, &name);
            if declared.contains(symbol.as_str()) {
                synthetic.insert(name, symbol);
            }
        }
        if !synthetic.is_empty() {
            derived
                .items
                .retain(|item| match item {
                    Item::Type(record) => !synthetic.contains_key(&record.name.name),
                    _ => true,
                });
            // The widget-property projection inside the bound program refers to
            // these records by their source name while declaring them under
            // the binder's symbol; normalize both sides to one nominal type.
            let map: std::collections::BTreeMap<String, (String, bool)> = synthetic
                .iter()
                .map(|(name, symbol)| (name.clone(), (symbol.clone(), true)))
                .collect();
            let items = &mut product.bound.program.items;
            apply_symbol_map(items, &map);
        }
    }
    // PLAN-1097 T-03b: the derived bodies can come from a projected store unit
    // (`sys_store.at` calls `fmt.name_key`), so the entry's imports alone do
    // not name every callee. Map the union of all bound units' imports; the
    // entry keeps precedence inside `import_symbol_map`.
    let derived_imports: Vec<crate::source::packages::PackageImport> = product
        .bound
        .units
        .values()
        .flat_map(|unit| unit.imports.iter().cloned())
        .collect();
    rewrite_derived_items(
        &mut derived.items,
        &derived_imports,
        &product.bound,
        entry,
        own_package,
        &synthetic,
    );
    // The lexical Store scopes above use the entry's original module spans.
    reanchor_items(&mut derived.items, delta);
    // PLAN-1097 T-03b P-03: a store-projected model field (`st_board []BoardRow`)
    // and the injected type declaration are both source-level names. The binder
    // declared the type under its symbol, but the appended derived items were
    // never through that pass, so the cell's bare `BoardRow` would not resolve
    // (`no type named BoardRow in this module`). Map the source names declared
    // in the entry module (then any module, without overriding) onto the
    // binder's symbols. Only derived items are rewritten: the bound program is
    // already mangled, and a duplicate declaration must stay untouched.
    let mut declared: std::collections::BTreeMap<String, String> =
        std::collections::BTreeMap::new();
    {
        let (entry_pkg, entry_mod) = entry.split_once("::").unwrap_or((entry, entry));
        // Only the entry module's own declarations (the store projection has
        // already injected the store's records into it). A same-named type in
        // another module is reached through the import map above, never by a
        // guessed symbol.
        for (symbol, (package, module, name)) in &product.bound.type_origins {
            if package == entry_pkg && module == entry_mod {
                declared.insert(name.clone(), symbol.clone());
            }
        }
        let map: std::collections::BTreeMap<String, (String, bool)> = declared
            .iter()
            .map(|(name, symbol)| (name.clone(), (symbol.clone(), true)))
            .collect();
        apply_symbol_map(&mut derived.items, &map);
    }
    // Our generated names are hidden-prefixed; a user item must not squat on
    // them (the binder checked the untouched program, so re-check after the
    // append set is known).
    for item in &product.bound.program.items {
        let user_name = match item {
            Item::Fn(f) => Some(f.name.name.as_str()),
            Item::Store(s) => Some(s.name.name.as_str()),
            _ => None,
        };
        if let Some(name) = user_name {
            if name.starts_with("__age_ev_") {
                return Err(vec![text_diag(
                    "source.age.hidden-name",
                    format!("the program uses the reserved name `{name}`"),
                    Span { start: 0, end: 0 },
                )]);
            }
        }
    }
    // The package lane's post-bind transforms (the same order the AV pack
    // lane uses): widget property bindings, then the record-literal
    // expansion over the merged program (our appended items included).
    finish_widget_properties(&mut product.bound, &product.widget_refs)
        .map_err(|d| vec![product.bound.locate(d).diagnostic])?;
    product.bound.program.items.extend(derived.items);
    expand_model_record_literals(&mut product.bound.program)
        .map_err(|d| vec![product.bound.locate(d).diagnostic])?;
    // PLAN-1097 T-03b: the AC event program is the same package lane as the AV
    // package face, so it must link the same text surface. It previously
    // hard-coded `split: false`, leaving `.split(…)` unresolved ("stdlib text
    // method is not linked") for 025/031-paint; detect it from the units.
    let uses_text_split = inputs.iter().any(|unit| {
        unit.source.match_indices(".split").any(|(index, name)| {
            unit.source[index + name.len()..]
                .trim_start()
                .starts_with('(')
        })
    });
    if uses_text_split
        || inputs
            .iter()
            .any(|unit| super::adapter::needs_text_predicates(&unit.source))
        || inputs.iter().any(|unit| unit.source.contains(".substr("))
    {
        super::adapter::graft_package_text_predicates(&mut product.bound, uses_text_split)
            .map_err(|d| vec![d])?;
    }
    let _ = super::adapter::graft_package_text_compare(&mut product.bound).map_err(|d| vec![d])?;
    super::adapter::graft_package_integer_parse(&mut product.bound).map_err(|d| vec![d])?;
    // P-03: the post-bind transforms (widget properties, record-literal
    // expansion) author items after the derived rewrite; re-apply the declared
    // source-name map over the whole merged program so a re-created
    // `List<BoardRow>.new()` or `BoardRow { … }` names the binder's symbol.
    if !declared.is_empty() {
        let map: std::collections::BTreeMap<String, (String, bool)> = declared
            .iter()
            .map(|(name, symbol)| (name.clone(), (symbol.clone(), true)))
            .collect();
        apply_symbol_map(&mut product.bound.program.items, &map);
    }
    // The post-bind transforms (widget properties, record-literal expansion)
    // author items after the first normalization; re-apply it over the whole
    // merged program so every synthesized-record reference names the binder's
    // symbol and no bare duplicate declaration survives.
    if !synthetic.is_empty() {
        let map: std::collections::BTreeMap<String, (String, bool)> = synthetic
            .iter()
            .map(|(name, symbol)| (name.clone(), (symbol.clone(), true)))
            .collect();
        apply_symbol_map(&mut product.bound.program.items, &map);
        product.bound.program.items.retain(|item| match item {
            Item::Type(record) => !synthetic.contains_key(&record.name.name),
            _ => true,
        });
    }
    super::infer::complete(&mut product.bound.program)
        .map_err(|ds| relabel_package_diags(locate_all(&product.bound, ds)))?;
    // The profile must follow the MERGED program, exactly like the AV package
    // lane: a List / optional / typed-wide surface anywhere in the bound items
    // (user helpers included, not only the entry's model fields) needs the
    // auto family; the package face would reject those types.
    let needs_auto = product.bound.program.items.iter().any(|item| {
        let ann_needs_auto = |ann: &crate::source::ast::TypeAnn| {
            crate::source::age_package::is_list_annotation(ann)
                || matches!(
                    ann.kind,
                    TypeRef::Optional(_) | TypeRef::Builtin(TypeWord::U64 | TypeWord::I64)
                )
                || matches!(&ann.kind, TypeRef::Record(id) if id.name == "dynamic")
                || matches!(&ann.kind, TypeRef::Generic { name, args }
                    if ((name.name == "Option" || name.name == "Future") && args.len() == 1)
                        || (name.name == "Map" && args.len() == 2)
                        || ((name.name == crate::source::sched_desugar::ACTOR_PAYLOAD_TYPE
                            || name.name == crate::source::resolve::INFERRED_OBJECT_TYPE)
                            && args.is_empty()))
        };
        match item {
            Item::Fn(function) => {
                function
                    .params
                    .iter()
                    .any(|param| ann_needs_auto(&param.ty))
                    || ann_needs_auto(&function.ret)
                    || crate::source::age_package::function_has_typed_list(function)
            }
            Item::Type(record) => record.fields.iter().any(|f| ann_needs_auto(&f.ty)),
            _ => false,
        }
    });
    let profile = if needs_auto || (static_root && derived.hir_profile == SourceProfile::Auto) {
        crate::source::SourceProfile::Auto
    } else {
        crate::source::SourceProfile::AgePackage
    };
    // PLAN-1097 T-03b: the AV package lane admits int↔float promotion inside
    // legacy widget bodies and the store units they inline (PLAN-1134 D-2/C).
    // The AC event program used empty spans, so a store-derived `f32 >= i32`
    // was rejected (025/041). Pass the same spans.
    let legacy_widgets: Vec<Span> = product
        .age_components
        .iter()
        .filter(|component| component.node.legacy_widget)
        .filter_map(|component| {
            let offset = product.bound.segment_start(&component.module)?;
            let span = component.node.span;
            Some(Span {
                start: offset + span.start,
                end: offset + span.end,
            })
        })
        .collect();
    let entry_pkg = entry.split_once("::").map(|(p, _)| p);
    let legacy_component_pkgs: std::collections::BTreeSet<&str> = product
        .age_components
        .iter()
        .filter(|component| component.node.legacy_widget)
        .filter_map(|component| component.module.split_once("::").map(|(p, _)| p))
        .filter(|pkg| Some(*pkg) != entry_pkg)
        .collect();
    let mut numeric_promote = legacy_widgets.clone();
    if !legacy_widgets.is_empty() {
        for segment in &product.bound.segments {
            if legacy_component_pkgs.contains(segment.package.as_str()) {
                numeric_promote.push(Span {
                    start: segment.start,
                    end: segment.start + segment.source.len(),
                });
                continue;
            }
            for (start, end) in use_statement_lines(&segment.source) {
                numeric_promote.push(Span {
                    start: segment.start + start,
                    end: segment.start + end,
                });
            }
        }
    }
    numeric_promote.sort_unstable_by_key(|span| span.start);
    let f64_segments: Vec<(&str, usize)> = product
        .bound
        .segments
        .iter()
        .map(|s| (s.source.as_str(), s.start))
        .collect();
    let (resolved, legacy_numeric_casts) =
        crate::source::age_component::with_f64_literal_texts_multi(&f64_segments, || {
            crate::source::resolve::resolve_age_package(
                &product.bound.program,
                capabilities,
                profile,
                &legacy_widgets,
                &numeric_promote,
            )
        })
        .map_err(|ds| relabel_package_diags(locate_all(&product.bound, ds)))?;
    crate::source::typecheck_with(&resolved, crate::source::SourceProfile::AgePackage)
        .map_err(|ds| relabel_package_diags(locate_all(&product.bound, ds)))?;
    let mut profile = if legacy_numeric_casts {
        crate::source::SourceProfile::Auto
    } else {
        profile
    };
    let mut parts = crate::source::adapter::emit_resolved_packages_parts_profile(
        &resolved,
        &product.bound,
        "packages",
        profile,
    )
    .map_err(|ds| relabel_package_diags(locate_all(&product.bound, ds)))?;
    if profile != crate::source::SourceProfile::Auto && bundle_has_dyn_or_object(&parts.bundle) {
        profile = crate::source::SourceProfile::Auto;
        parts = crate::source::adapter::emit_resolved_packages_parts_profile(
            &resolved,
            &product.bound,
            "packages",
            profile,
        )
        .map_err(|ds| relabel_package_diags(locate_all(&product.bound, ds)))?;
    }
    let input_hash = parts.input_hash.clone();
    let mut checked = if profile == crate::source::SourceProfile::Auto {
        crate::verify::verify_auto_language_age_elem_view(parts.bundle)
    } else {
        crate::verify::verify_text_record_age_elem_view(parts.bundle)
    }
    .map_err(|ds| relabel_package_diags(locate_all(&product.bound, ds)))?;
    let plan = crate::verify::ModuleGlobalsPlan {
        init_order: product.bound.init_order.clone(),
        init_fns: product
            .bound
            .module_init_order
            .iter()
            .filter_map(|k| product.bound.module_init_fns.get(k).cloned())
            .collect(),
        facts: product
            .bound
            .globals
            .iter()
            .map(|(sym, decl)| crate::verify::GlobalFact {
                symbol: sym.clone(),
                name: decl.name.clone(),
                mutable: decl.mutable,
            })
            .collect(),
    };
    checked.set_module_globals(plan);
    Ok(PackageEventChecked {
        checked,
        fields: derived.fields,
        handlers: derived.handlers,
        text_def_ids: derived.text_def_ids,
        scene_values: derived.scene_values,
        batch_values: derived.batch_values,
        cell_names: derived.cell_names,
        text_leaf_count: derived.text_leaf_count,
        list_fields: derived.list_fields,
        absent_handlers: derived.absent_handlers,
        hir_profile: profile,
        root_component: derived.root_component,
        input_hash,
    })
}

/// 同 [`compile_age_package`]，但显式给出**消费者场景**（实例数与定向事件）。
pub fn compile_age_package_with_scenario(
    inputs: &[PackageModuleInput],
    entry: &str,
    alias: LegacyWidgetAlias,
    capabilities: &[String],
    scenario: &crate::source::age_component::ComponentScenario,
) -> Result<AgePackageCompilation, Vec<Diagnostic>> {
    compile_age_package_mode(inputs, entry, alias, capabilities, scenario, false)
}

/// PLAN-1350: [`compile_age_package_widget_runtime`] under the host's Web
/// bindings (`use.web <fn> from "<path>"`). Each import is resolved against
/// `web`; an import the host did not bind is a named rejection. The bindings
/// enter `input_hash`, and every host-bound Web export (called or not) is
/// reported in `web_calls`.
pub fn compile_age_package_widget_runtime_web(
    inputs: &[PackageModuleInput],
    entry: &str,
    alias: LegacyWidgetAlias,
    capabilities: &[String],
    web: &crate::source::web_imports::AgeWebImports,
) -> Result<AgePackageCompilation, Vec<Diagnostic>> {
    crate::source::web_imports::with_web_imports(web, || {
        under_web_bindings(compile_age_package_widget_runtime(
            inputs,
            entry,
            alias,
            capabilities,
        ))
    })
}

/// PLAN-1350: [`compile_age_package_widget_runtime_lazy`] under the host's
/// Web bindings — the same contract as
/// [`compile_age_package_widget_runtime_web`] for the incremental consumer
/// that compiles one handler or the eager startup set per `mode`.
pub fn compile_age_package_widget_runtime_lazy_web(
    inputs: &[PackageModuleInput],
    entry: &str,
    alias: LegacyWidgetAlias,
    capabilities: &[String],
    mode: &WidgetLazyMode,
    web: &crate::source::web_imports::AgeWebImports,
) -> Result<AgePackageCompilation, Vec<Diagnostic>> {
    crate::source::web_imports::with_web_imports(web, || {
        under_web_bindings(compile_age_package_widget_runtime_lazy(
            inputs,
            entry,
            alias,
            capabilities,
            mode,
        ))
    })
}

/// The shared tail of a Web compile: report the Web exports the checked
/// sources call, and report one rejection per source position.
fn under_web_bindings(
    result: Result<AgePackageCompilation, Vec<Diagnostic>>,
) -> Result<AgePackageCompilation, Vec<Diagnostic>> {
    match result {
        Ok(mut compiled) => {
            compiled.web_calls = crate::source::web_imports::scope_call_facts();
            Ok(compiled)
        }
        // One widget handler is checked through more than one derived
        // function (the model transition and the runtime handler). They
        // read the same source call, so the same rejection at the same
        // source position is reported once.
        Err(diagnostics) => {
            let mut seen: Vec<Diagnostic> = Vec::new();
            Err(diagnostics
                .into_iter()
                .filter(|d| {
                    if seen.iter().any(|kept| {
                        kept.code == d.code && kept.span == d.span && kept.message == d.message
                    }) {
                        false
                    } else {
                        seen.push(d.clone());
                        true
                    }
                })
                .collect())
        }
    }
}

/// Compile the widget closure with reusable initialization and event functions.
/// Each handler accepts the previous model and returns the entire updated model.
pub fn compile_age_package_widget_runtime(
    inputs: &[PackageModuleInput],
    entry: &str,
    alias: LegacyWidgetAlias,
    capabilities: &[String],
) -> Result<AgePackageCompilation, Vec<Diagnostic>> {
    let scenario = super::age_component::ComponentScenario {
        instances: 1,
        ops: Vec::new(),
    };
    compile_age_package_mode(inputs, entry, alias, capabilities, &scenario, true)
}

/// Compile the widget closure with reusable initialization and event functions,
/// keeping startup compilation bounded according to `mode` (Phase 2 / `SP2-C`).
pub fn compile_age_package_widget_runtime_lazy(
    inputs: &[PackageModuleInput],
    entry: &str,
    alias: LegacyWidgetAlias,
    capabilities: &[String],
    mode: &WidgetLazyMode,
) -> Result<AgePackageCompilation, Vec<Diagnostic>> {
    use std::collections::{BTreeMap, BTreeSet};

    let scenario = super::age_component::ComponentScenario {
        instances: 1,
        ops: Vec::new(),
    };
    match mode {
        WidgetLazyMode::EagerAll => compile_age_package_mode_with(
            inputs,
            entry,
            alias,
            capabilities,
            &scenario,
            true,
            None,
            &WidgetRuntimeFilter::EagerAll,
        ),
        WidgetLazyMode::LazyStartup => {
            let hints = scan_package_lazy_hints(inputs);
            let mut trees: BTreeMap<String, ModuleItemTree> = BTreeMap::new();
            let mut sources: BTreeMap<String, &str> = BTreeMap::new();
            for unit in inputs {
                let key = unit_key(&unit.package, &unit.id);
                sources.insert(key.clone(), unit.source.as_str());
                if let Ok(tree) = scan_module_item_tree(&key, &unit.source) {
                    trees.insert(key, tree);
                }
            }

            let mut stub_keep_by_mod: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
            let mut eager_handlers: BTreeMap<(String, String), BTreeSet<String>> = BTreeMap::new();

            for (mod_key, tree) in &trees {
                let mod_src = sources.get(mod_key).copied().unwrap_or("");
                let is_root_mod = mod_key == entry;
                for item in &tree.items {
                    let TopItemSkeleton::Component(comp) = item else {
                        continue;
                    };
                    let mut seeds = detect_eager_seed_messages(mod_src, comp, is_root_mod);
                    let view_has_lambda = comp
                        .view
                        .iter()
                        .chain(comp.named_views.iter().map(|(_, b)| b))
                        .any(|v| v.span.slice(mod_src).contains("=>"));
                    if view_has_lambda {
                        seeds.insert("__VIEW__".to_string());
                    }
                    let (comp_keep, _) = compute_handler_store_closure(
                        &trees,
                        &sources,
                        mod_key,
                        &comp.name,
                        &seeds,
                    );
                    let comp_eager = eager_handlers
                        .entry((mod_key.clone(), comp.name.clone()))
                        .or_default();
                    for msg in &seeds {
                        comp_eager.insert(msg.clone());
                    }
                    for (k_mod, msgs) in comp_keep {
                        if &k_mod == mod_key {
                            comp_eager.extend(msgs.iter().cloned());
                        }
                        let sk = stub_keep_by_mod.entry(k_mod.clone()).or_default();
                        for m in msgs {
                            sk.insert(m.clone());
                            // Imported store handlers are prefixed `St_<Msg>` inside components.
                            if let Some(t) = trees.get(&k_mod) {
                                let has_store = t.items.iter().any(|it| {
                                    matches!(it, TopItemSkeleton::Store(s) if s.handlers.iter().any(|h| h.message == m))
                                });
                                if has_store {
                                    comp_eager.insert(format!("St_{m}"));
                                }
                            }
                        }
                    }
                }
            }

            let stubbed_inputs: Vec<PackageModuleInput> = inputs
                .iter()
                .map(|unit| {
                    let key = unit_key(&unit.package, &unit.id);
                    let new_src = match trees.get(&key) {
                        Some(tree) => {
                            let keep_ref: BTreeSet<&str> = stub_keep_by_mod
                                .get(&key)
                                .into_iter()
                                .flat_map(|s| s.iter().map(String::as_str))
                                .collect();
                            stub_untouched_handlers(&unit.source, tree, &keep_ref)
                        }
                        None => unit.source.clone(),
                    };
                    PackageModuleInput {
                        package: unit.package.clone(),
                        version: unit.version.clone(),
                        id: unit.id.clone(),
                        source: new_src,
                        provider: unit.provider.clone(),
                    }
                })
                .collect();

            let filter = WidgetRuntimeFilter::LazyStartup {
                eager_handlers,
                queue_overrides: hints.component_queues.clone(),
                view_data_overrides: hints.view_data_overrides.clone(),
                model_data_hints: hints.model_data_hints.clone(),
            };
            let mut compiled = compile_age_package_mode_with(
                &stubbed_inputs,
                entry,
                alias,
                capabilities,
                &scenario,
                true,
                Some(&hints),
                &filter,
            )?;
            let mut final_hints = hints;
            if let Some(snapshot) = compiled.lazy_hints.take() {
                final_hints.frozen_built_lists = snapshot.frozen_built_lists;
            }
            final_hints.force_auto_profile |= compiled.checked.domain()
                == crate::hir::HirDomain::Closures
                && compiled
                    .checked
                    .required_capabilities()
                    .iter()
                    .any(|c| c == "av.aggregates/1");
            compiled.lazy_omitted_handlers = compiled
                .widget_runtime
                .iter()
                .map(|r| r.lazy_handlers.len())
                .sum();
            compiled.eager_emitted_handlers = compiled
                .widget_runtime
                .iter()
                .map(|r| {
                    r.handlers
                        .iter()
                        .filter(|h| !h.message.starts_with("St_"))
                        .count()
                })
                .sum();
            compiled.lazy_hints = Some(final_hints);
            Ok(compiled)
        }
        WidgetLazyMode::SingleHandler {
            target_component,
            target_message,
            hints,
        } => {
            let mut trees: BTreeMap<String, ModuleItemTree> = BTreeMap::new();
            let mut sources: BTreeMap<String, &str> = BTreeMap::new();
            for unit in inputs {
                let key = unit_key(&unit.package, &unit.id);
                sources.insert(key.clone(), unit.source.as_str());
                if let Ok(tree) = scan_module_item_tree(&key, &unit.source) {
                    trees.insert(key, tree);
                }
            }
            let mut seed_msgs = BTreeSet::new();
            seed_msgs.insert(target_message.clone());
            let (keep_by_mod, _) = compute_handler_store_closure(
                &trees,
                &sources,
                &target_component.0,
                &target_component.1,
                &seed_msgs,
            );
            let mut keep_handlers = BTreeSet::new();
            keep_handlers.insert(target_message.clone());
            for (k_mod, msgs) in &keep_by_mod {
                if k_mod == &target_component.0 {
                    keep_handlers.extend(msgs.iter().cloned());
                }
                if let Some(t) = trees.get(k_mod) {
                    for m in msgs {
                        let has_store = t.items.iter().any(|it| {
                            matches!(it, TopItemSkeleton::Store(s) if s.handlers.iter().any(|h| h.message == *m))
                        });
                        if has_store {
                            keep_handlers.insert(format!("St_{m}"));
                        }
                    }
                }
            }

            let has_widget_list_param = trees.iter().any(|(mod_key, tree)| {
                let mod_src = sources.get(mod_key).copied().unwrap_or("");
                tree.items.iter().any(|item| match item {
                    TopItemSkeleton::Component(c) => {
                        let head = c.head_span.slice(mod_src);
                        head.contains("List") || head.contains("[]")
                    }
                    _ => false,
                })
            });
            let stub_views = !target_message.starts_with("__") && !has_widget_list_param;
            let stubbed_inputs: Vec<PackageModuleInput> = inputs
                .iter()
                .map(|unit| {
                    let key = unit_key(&unit.package, &unit.id);
                    let new_src = match trees.get(&key) {
                        Some(tree) => {
                            let keep_ref: BTreeSet<&str> = keep_by_mod
                                .get(&key)
                                .into_iter()
                                .flat_map(|s| s.iter().map(String::as_str))
                                .collect();
                            stub_views_and_untouched_handlers(
                                &unit.source,
                                tree,
                                &keep_ref,
                                stub_views,
                            )
                        }
                        None => unit.source.clone(),
                    };
                    PackageModuleInput {
                        package: unit.package.clone(),
                        version: unit.version.clone(),
                        id: unit.id.clone(),
                        source: new_src,
                        provider: unit.provider.clone(),
                    }
                })
                .collect();

            let filter = WidgetRuntimeFilter::SingleHandler {
                target_component: target_component.clone(),
                keep_handlers,
                queue_overrides: hints.component_queues.clone(),
                view_data_overrides: hints.view_data_overrides.clone(),
                model_data_hints: hints.model_data_hints.clone(),
                frozen_built_lists: hints.frozen_built_lists.clone(),
            };
            let mut compiled = compile_age_package_mode_with(
                &stubbed_inputs,
                entry,
                alias,
                capabilities,
                &scenario,
                true,
                Some(hints),
                &filter,
            )?;
            compiled.lazy_hints = Some(hints.clone());
            Ok(compiled)
        }
    }
}

fn detect_eager_seed_messages(
    mod_src: &str,
    comp: &ComponentSkeleton,
    is_root_mod: bool,
) -> std::collections::BTreeSet<String> {
    let mut seeds = std::collections::BTreeSet::new();
    if is_root_mod {
        seeds.insert("Init".to_string());
    }
    let comp_src = comp.full_span.slice(mod_src);
    for line in comp_src.lines() {
        let trimmed = line.trim();
        let has_host_bind = trimmed.contains("\"file:list\"")
            || trimmed.contains("\"service:todo\"")
            || trimmed.contains("\"widget:context\"")
            || trimmed.contains("\"widget:viewport\"")
            || trimmed.contains("\"file:mutate\"")
            || trimmed.contains("\"file:open\"");
        if has_host_bind {
            let mut rest = trimmed;
            while let Some(dot) = rest.find('.') {
                let after = &rest[dot + 1..];
                let ident_len = after
                    .bytes()
                    .take_while(|b| b.is_ascii_alphanumeric() || *b == b'_')
                    .count();
                if ident_len > 0 && after.as_bytes()[0].is_ascii_uppercase() {
                    seeds.insert(after[..ident_len].to_string());
                }
                rest = &after[ident_len..];
            }
        }
    }
    if let Some(msg_slice) = comp.msg {
        let msg_text = msg_slice.span.slice(mod_src);
        let bytes = msg_text.as_bytes();
        let len = bytes.len();
        let mut i = 0usize;
        while i < len {
            if bytes[i].is_ascii_uppercase() {
                let start = i;
                while i < len && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'_') {
                    i += 1;
                }
                let variant = &msg_text[start..i];
                let mut j = i;
                while j < len && bytes[j].is_ascii_whitespace() {
                    j += 1;
                }
                if j < len && bytes[j] == b'(' {
                    if let Some(rel_close) = msg_text[j..].find(')') {
                        let inner = msg_text[j + 1..j + rel_close].trim();
                        if !inner.is_empty() && !inner.contains(',') {
                            let ty_word = inner
                                .split(|c: char| c.is_whitespace() || c == ':')
                                .rfind(|s| !s.is_empty())
                                .unwrap_or("");
                            let is_prim = matches!(
                                ty_word,
                                "int" | "i32" | "i64" | "u64" | "u32" | "float" | "f32" | "f64" | "bool" | "str" | "Str" | "String"
                            );
                            if !is_prim && !ty_word.is_empty() {
                                seeds.insert(variant.to_string());
                            }
                        }
                        i = j + rel_close + 1;
                        continue;
                    }
                }
            } else {
                i += 1;
            }
        }
    }
    for h in &comp.handlers {
        if h.message == "Init" || is_stateless_callback_handler(h, h.body.span.slice(mod_src)) {
            seeds.insert(h.message.clone());
        }
    }
    // `input (value: .field) { oninput: .Callback }` synthesizes `__age_p_hidden_text_input_*`
    // which directly sends zero-arg `.Callback`; keep those callbacks eager so `text_input::bind`
    // executes their authored body cleanly.
    let view_slices = comp
        .view
        .iter()
        .chain(comp.named_views.iter().map(|(_, b)| b));
    for v_slice in view_slices {
        for line in v_slice.span.slice(mod_src).lines() {
            if let Some(pos) = line.find("oninput:") {
                let after = line[pos + "oninput:".len()..].trim_start();
                if let Some(rest) = after.strip_prefix('.') {
                    let ident_len = rest
                        .bytes()
                        .take_while(|b| b.is_ascii_alphanumeric() || *b == b'_')
                        .count();
                    if ident_len > 0 && rest.as_bytes()[0].is_ascii_uppercase() {
                        let cb = &rest[..ident_len];
                        if comp.handlers.iter().any(|h| h.message == cb && h.params_text.is_empty()) {
                            seeds.insert(cb.to_string());
                        }
                    }
                }
            }
        }
    }
    seeds
}

fn compile_age_package_mode(
    inputs: &[PackageModuleInput],
    entry: &str,
    alias: LegacyWidgetAlias,
    capabilities: &[String],
    scenario: &crate::source::age_component::ComponentScenario,
    runtime_state: bool,
) -> Result<AgePackageCompilation, Vec<Diagnostic>> {
    compile_age_package_mode_with(
        inputs,
        entry,
        alias,
        capabilities,
        scenario,
        runtime_state,
        None,
        &WidgetRuntimeFilter::EagerAll,
    )
}

#[allow(clippy::too_many_arguments)]
fn compile_age_package_mode_with(
    inputs: &[PackageModuleInput],
    entry: &str,
    alias: LegacyWidgetAlias,
    capabilities: &[String],
    scenario: &crate::source::age_component::ComponentScenario,
    runtime_state: bool,
    lazy_hints: Option<&PackageLazyHints>,
    runtime_filter: &WidgetRuntimeFilter,
) -> Result<AgePackageCompilation, Vec<Diagnostic>> {
    let diag = std::env::var_os("AUTO_AV_CACHE_DIAG").is_some();
    let t_total = std::time::Instant::now();
    let t0 = std::time::Instant::now();
    // 1) 共享包绑定：包模块面 ∪ AGE 面**一次**解析；可见性/导入/初始化序/
    //    mangle 全部由 960 的绑定器裁定（本模块不重做任何一项）。
    let mut product = bind_packages_age_mode_filtered(
        inputs,
        entry,
        capabilities,
        FrontBudget::WORK_OWNED_64MIB,
        scenario,
        runtime_state,
        runtime_filter,
    )
    .map_err(|failure| {
        let mut diagnostic = failure.diagnostic;
        if failure.module != entry {
            diagnostic.message = format!("module `{}`: {}", failure.module, diagnostic.message);
        }
        vec![diagnostic]
    })?;
    let bind_ms = t0.elapsed().as_millis();
    let t_post = std::time::Instant::now();
    let frozen_built_lists = if matches!(runtime_filter, WidgetRuntimeFilter::LazyStartup { .. }) {
        snapshot_frozen_built_lists(&product.age_components)
    } else {
        std::collections::BTreeMap::new()
    };

    // 2) 兼容闸：旧 `widget` 声明头只在显式开启时准入（同 979 口径）。
    if !alias.is_accept() {
        if let Some(c) = product.age_components.iter().find(|c| c.node.legacy_widget) {
            return Err(vec![text_diag(
                "source.age.legacy-widget",
                "legacy `widget` declarations require the AGE legacy-widget compat config; \
                 write `node` or enable the compat config explicitly",
                flat_to_module(&product.sources, c.node.head_span),
            )]);
        }
    }

    // 3) 隐藏名冲突：任何用户顶层名含保留前缀即具名冲突（不静默遮蔽）。
    //    排除本前门自己注入的隐藏函数——判据是"**用户**是否占用了保留名"。
    let injected: Vec<&str> = product
        .age_components
        .iter()
        .flat_map(|c| c.text_fns.iter().map(|(n, _)| n.as_str()))
        .collect();
    // 场景属性值函数同样由本前门生成（阶段 N），按前缀一并排除。
    let is_injected =
        |name: &str| injected.contains(&name) || name.starts_with(AGE_PACKAGE_HIDDEN_PREFIX);
    if let Some(d) = hidden_name_conflict(&product.bound, &is_injected) {
        return Err(vec![d]);
    }
    // 3a-bis) query token 失效语义（差额表 #1b/#6b，021 fault 13 的语言侧缝）：
    //         同一 callback 内第二次 query2d.* 使先前 token 绑定失效。
    if let Some(d) = check_query_token_staleness(&product.bound) {
        return Err(vec![d]);
    }

    // 3b) 场景元素种类 + 资源引用：元素必须解析到**真实的** node 声明（冻结叶
    //     除外），`material:`/`tint:` 必须指向**已声明的 AGE 端口**资源。
    //     缺失或不符类型都具名拒绝——实测过"不存在的资源名静默通过"的缺口。
    let resolved_elements =
        resolve_scene_elements(&product.age_components, &product.bound, capabilities)?;
    let resolved_resource_refs =
        check_scene_resource_refs(&product.bound, &product.age_components)?;

    finish_widget_properties(&mut product.bound, &product.widget_refs)
        .map_err(|d| vec![product.bound.locate(d).diagnostic])?;
    expand_model_record_literals(&mut product.bound.program)
        .map_err(|d| vec![product.bound.locate(d).diagnostic])?;
    let uses_text_split = lazy_hints.map_or_else(
        || {
            inputs.iter().any(|unit| {
                unit.source.match_indices(".split").any(|(index, name)| {
                    unit.source[index + name.len()..]
                        .trim_start()
                        .starts_with('(')
                })
            })
        },
        |h| h.uses_text_split,
    );
    let uses_checked_text_methods = lazy_hints.map_or_else(
        || {
            uses_text_split
                || inputs.iter().any(|unit| {
                    super::adapter::needs_text_predicates(&unit.source)
                        || [".to_lower", ".lower"].into_iter().any(|method| {
                            unit.source.match_indices(method).any(|(index, name)| {
                                unit.source[index + name.len()..]
                                    .trim_start()
                                    .starts_with('(')
                            })
                        })
                })
        },
        |h| h.uses_checked_text_methods,
    );
    if uses_text_split
        || lazy_hints.map_or_else(
            || {
                inputs
                    .iter()
                    .any(|unit| super::adapter::needs_linked_text_predicates(&unit.source))
            },
            |h| h.needs_linked_text_predicates,
        )
        || lazy_hints.map_or_else(
            || inputs.iter().any(|unit| unit.source.contains(".substr(")),
            |h| h.uses_substr,
        )
    {
        let source =
            super::adapter::graft_package_text_predicates(&mut product.bound, uses_text_split)
                .map_err(|d| vec![d])?;
        product.sources.push(source);
    }
    if let Some(source) =
        super::adapter::graft_package_text_compare(&mut product.bound).map_err(|d| vec![d])?
    {
        product.sources.push(source);
    }
    // PLAN-118：包面 `.to(int)` 解析接枝（与文本谓词接枝同位，独立 helper）。
    super::adapter::graft_package_integer_parse(&mut product.bound).map_err(|d| vec![d])?;

    let post_bind_ms = t_post.elapsed().as_millis();
    let t_infer = std::time::Instant::now();
    // 4) 唯一 verify：几何域 = text-record（与 979/960 同一条链）。
    // 解析/检查用**本面的真实身份**（AgePackage），与发射一致：AGE 的资源端口、
    // f32 类型表、参数模式等规则都以它为准。此前传 TextRecord 导致"门说 TextRecord、
    // 面规则永不触发"这一类缺陷（端口/ f32 / move 各一次）。
    super::infer::complete(&mut product.bound.program)
        .map_err(|ds| relabel_package_diags(locate_all(&product.bound, ds)))?;
    let infer_ms = t_infer.elapsed().as_millis();
    // List models, record fields and helpers use the ordinary Auto ownership
    // and collection verifier.
    let auto_type = |ann: &TypeAnn| {
        is_list_annotation(ann)
            || matches!(
                ann.kind,
                TypeRef::Optional(_) | TypeRef::Builtin(TypeWord::U64 | TypeWord::I64)
            )
            || matches!(&ann.kind, TypeRef::Record(id) if id.name == "dynamic")
            || matches!(&ann.kind, TypeRef::Generic { name, args }
                if ((name.name == "Option" || name.name == "Future") && args.len() == 1)
                    || (name.name == "Map" && args.len() == 2)
                    || ((name.name == crate::source::sched_desugar::ACTOR_PAYLOAD_TYPE
                        || name.name == crate::source::resolve::INFERRED_OBJECT_TYPE)
                        && args.is_empty()))
    };
    let profile = if lazy_hints.is_some_and(|h| h.force_auto_profile)
        || uses_checked_text_methods
        || product.bound.program.items.iter().any(|item| match item {
            Item::Fn(function) => {
                function_has_typed_list(function)
                    || auto_type(&function.ret)
                    || function.params.iter().any(|param| auto_type(&param.ty))
            }
            Item::Type(record) => record.fields.iter().any(|field| auto_type(&field.ty)),
            _ => false,
        }) {
        SourceProfile::Auto
    } else {
        SourceProfile::AgePackage
    };
    let mut legacy_widgets = product
        .age_components
        .iter()
        .filter(|component| component.node.legacy_widget)
        .filter_map(|component| {
            let offset = product.bound.segment_start(&component.module)?;
            let span = component.node.span;
            Some(Span {
                start: offset + span.start,
                end: offset + span.end,
            })
        })
        .collect::<Vec<_>>();
    legacy_widgets.sort_unstable_by_key(|span| span.start);
    // PLAN-1134（D-1134-2/C）：legacy 包的 store 体同享 int↔float 提升。
    // 跨单元 store 在消费单元被内联，其 handler/表达式 span 被**锚到导入语句**
    //（`anchor_imported_store`），所以提升面按包级补上各单元的 `use` 行跨度；
    // 普通模块函数（如 `fn outside(n int) float`）不在导入行内，仍保持严格
    // 同型（`plan981_age_package_av::p107_legacy_chart_coordinates_widen_...`
    // 的负控继续成立）。只放宽数值提升，文本/所有权语义仍走 widget 跨度
    //（`CollTables::legacy_age_widget_at`）。
    let entry_pkg = entry.split_once("::").map(|(p, _)| p);
    let legacy_component_pkgs: std::collections::BTreeSet<&str> = product
        .age_components
        .iter()
        .filter(|component| component.node.legacy_widget)
        .filter_map(|component| component.module.split_once("::").map(|(p, _)| p))
        .filter(|pkg| Some(*pkg) != entry_pkg)
        .collect();
    let mut numeric_promote = legacy_widgets.clone();
    if !legacy_widgets.is_empty() {
        for segment in &product.bound.segments {
            if legacy_component_pkgs.contains(segment.package.as_str()) {
                numeric_promote.push(Span {
                    start: segment.start,
                    end: segment.start + segment.source.len(),
                });
                continue;
            }
            for (start, end) in use_statement_lines(&segment.source) {
                numeric_promote.push(Span {
                    start: segment.start + start,
                    end: segment.start + end,
                });
            }
        }
    }
    numeric_promote.sort_unstable_by_key(|span| span.start);
    let f64_segments: Vec<(&str, usize)> = product
        .bound
        .segments
        .iter()
        .map(|s| (s.source.as_str(), s.start))
        .collect();
    let t_resolve = std::time::Instant::now();
    let (resolved, legacy_numeric_casts) =
        crate::source::age_component::with_f64_literal_texts_multi(&f64_segments, || {
            crate::source::resolve::resolve_age_package(
                &product.bound.program,
                capabilities,
                profile,
                &legacy_widgets,
                &numeric_promote,
            )
        })
        .map_err(|ds| relabel_package_diags(locate_all(&product.bound, ds)))?;
    let resolve_ms = t_resolve.elapsed().as_millis();
    let t_tc = std::time::Instant::now();
    crate::source::typecheck_with(&resolved, SourceProfile::AgePackage)
        .map_err(|ds| relabel_package_diags(locate_all(&product.bound, ds)))?;
    let typecheck_ms = t_tc.elapsed().as_millis();
    // The scalar AGE descriptor has no cast expression. The existing
    // collection descriptor verifies that numeric operation as well.
    let mut profile = if legacy_numeric_casts {
        SourceProfile::Auto
    } else {
        profile
    };
    let t_ver = std::time::Instant::now();
    // PLAN-981：AGE 作者面发射（f32 类型表等按本面发射；协议身份仍是包文档）。
    let mut parts = crate::source::adapter::emit_resolved_packages_parts_profile(
        &resolved,
        &product.bound,
        "packages",
        profile,
    )
    .map_err(|ds| relabel_package_diags(locate_all(&product.bound, ds)))?;
    if profile != SourceProfile::Auto && bundle_has_dyn_or_object(&parts.bundle) {
        profile = SourceProfile::Auto;
        parts = crate::source::adapter::emit_resolved_packages_parts_profile(
            &resolved,
            &product.bound,
            "packages",
            profile,
        )
        .map_err(|ds| relabel_package_diags(locate_all(&product.bound, ds)))?;
    }
    let input_hash = parts.input_hash.clone();
    // PLAN-1350: a changed host binding is a changed input (clean and
    // incremental compilations of the same sources must not share an
    // identity once a signature or resolution moves).
    let web_digest = crate::source::web_imports::scope_digest();
    let input_hash = match &web_digest {
        Some(digest) => crate::runtime_contract::sha256_hex(
            format!("{input_hash}\nweb:{digest}").as_bytes(),
        ),
        None => input_hash,
    };
    let desugar_hash = crate::source::cst::content_sha(parts.atom_text.as_bytes());
    let mut checked = if profile == SourceProfile::Auto {
        crate::verify::verify_auto_language_age_elem_view(parts.bundle)
    } else {
        // PLAN-106（B3）：包面 AGE 走 age verify（Str==str 与组件面同旗）。
        crate::verify::verify_text_record_age_elem_view(parts.bundle)
    }
    .map_err(|ds| relabel_package_diags(locate_all(&product.bound, ds)))?;
    let verify_hir_ms = t_ver.elapsed().as_millis();
    // 4a-bis) PLAN-981（D-981-MODULE-GLOBAL-A2R）：把绑定器的模块全局事实钉进
    //        CheckedModule——A2R 后端按表消费（符号/可变性/init 链），不从 HIR 猜。
    {
        let plan = crate::verify::ModuleGlobalsPlan {
            init_order: product.bound.init_order.clone(),
            init_fns: product
                .bound
                .module_init_order
                .iter()
                .filter_map(|k| product.bound.module_init_fns.get(k).cloned())
                .collect(),
            facts: product
                .bound
                .globals
                .iter()
                .map(|(sym, decl)| crate::verify::GlobalFact {
                    symbol: sym.clone(),
                    name: decl.name.clone(),
                    mutable: decl.mutable,
                })
                .collect(),
        };
        checked.set_module_globals(plan);
    }

    // 4b) PLAN-981（IF-981-REF）：解析 view 里的节点实例引用。可见性判据复用
    //     共享绑定器的 exports/imports 事实；失败即整包具名拒绝（带原模块 span）。
    let t_rb = std::time::Instant::now();
    let resolved_refs = resolve_refs(&product.bound, &product.age_components)?;

    // 5) 从 Checked HIR 读回每条行为的结论（共享 resolver 的判定，不是本层猜的）。
    //    隐藏函数的 HIR 名已被绑定器 mangle（`sf_p3_appm4_main___age_p_hidden_0`），
    //    故用共享 `origins` 表把源名映到真实符号再查——不猜命名规则。
    let components = read_back_components(
        &product.age_components,
        &checked,
        &product.bound,
        &resolved_refs,
        &resolved_resource_refs,
        &resolved_elements,
        lazy_hints,
        &product.runtime_components,
    )?;
    if diag {
        let mode_str = match runtime_filter {
            WidgetRuntimeFilter::EagerAll => "eager",
            WidgetRuntimeFilter::LazyStartup { .. } => "lazy",
            WidgetRuntimeFilter::SingleHandler { .. } => "single",
        };
        eprintln!(
            "[ace-phase] mode={} items={} bind_ms={} post_bind_ms={} infer_ms={} resolve_ms={} typecheck_ms={} verify_hir_ms={} readback_ms={} total_ms={}",
            mode_str,
            product.bound.program.items.len(),
            bind_ms,
            post_bind_ms,
            infer_ms,
            resolve_ms,
            typecheck_ms,
            verify_hir_ms,
            t_rb.elapsed().as_millis(),
            t_total.elapsed().as_millis(),
        );
    }

    Ok(AgePackageCompilation {
        widget_refs: product.widget_refs,
        widget_runtime: product.runtime_components,
        description: AgePackageDescription {
            domain: AGE_PACKAGE_DOMAIN,
            grammar_id: product.grammar_id.clone(),
            alias,
            entry: entry.to_string(),
            components,
            modules: product.sources.clone(),
            resources: collect_age_resources(&product.bound),
        },
        checked,
        symbols: product
            .bound
            .origins
            .iter()
            .map(|(sym, (_, _, original))| (original.clone(), sym.clone()))
            .collect(),
        // 轮 47：多模块同名 helper 的**权威**映射（上面的 `symbols` 按源名会冲突）。
        symbols_by_module: product
            .bound
            .origins
            .iter()
            .map(|(sym, (pkg, module, original))| {
                (
                    (super::packages::unit_key(pkg, module), original.clone()),
                    sym.clone(),
                )
            })
            .collect(),
        input_hash,
        desugar_hash,
        atom_text: parts.atom_text,
        // PLAN-981（A2C 宿主面真 cl 腿）：绑定图随产物交出（A2X packages 车道
        // 消费同一受检包，不重跑绑定）。
        bound: product.bound,
        lazy_hints: if !frozen_built_lists.is_empty() {
            Some(PackageLazyHints {
                frozen_built_lists,
                ..PackageLazyHints::default()
            })
        } else {
            None
        },
        eager_emitted_handlers: 0,
        lazy_omitted_handlers: 0,
        web_calls: crate::source::web_imports::scope_call_facts(),
        web_imports_digest: web_digest,
    })
}

fn type_word_to_hint(word: TypeWord) -> &'static str {
    match word {
        TypeWord::Int => "int",
        TypeWord::I32 => "i32",
        TypeWord::Bool => "bool",
        TypeWord::Str => "str",
        TypeWord::StrOwned => "Str",
        TypeWord::Char => "char",
        TypeWord::Void => "void",
        TypeWord::I8 => "i8",
        TypeWord::U8 => "u8",
        TypeWord::Byte => "byte",
        TypeWord::Uint => "uint",
        TypeWord::U32 => "u32",
        TypeWord::I64 => "i64",
        TypeWord::U64 => "u64",
        TypeWord::Float => "float",
        TypeWord::Double => "double",
        TypeWord::F64 => "f64",
    }
}

fn snapshot_frozen_built_lists(
    components: &[PackagedAgeComponent],
) -> std::collections::BTreeMap<
    (String, String),
    std::collections::BTreeMap<String, FrozenListElementHint>,
> {
    use std::collections::BTreeMap;
    let mut out: BTreeMap<(String, String), BTreeMap<String, FrozenListElementHint>> =
        BTreeMap::new();
    for comp in components {
        if !comp.node.legacy_widget {
            continue;
        }
        let mut fields = BTreeMap::new();
        for f in &comp.node.fields {
            if !matches!(&f.init.kind, ExprKind::ArrayLit(items) if items.is_empty()) {
                continue;
            }
            let hint = match f.collection_type.as_ref().map(|a| &a.kind) {
                Some(TypeRef::Generic { name, args })
                    if name.name == "List" && args.len() == 1 =>
                {
                    match &args[0].kind {
                        TypeRef::Builtin(word) => {
                            Some(FrozenListElementHint::Scalar(type_word_to_hint(*word).into()))
                        }
                        TypeRef::Record(rec_id) => comp
                            .node
                            .inferred_records
                            .iter()
                            .find(|r| r.name.name == rec_id.name)
                            .and_then(|rec| {
                                rec.fields
                                    .iter()
                                    .map(|rf| match rf.ty.kind {
                                        TypeRef::Builtin(w) => {
                                            Some((rf.name.name.clone(), type_word_to_hint(w).into()))
                                        }
                                        _ => None,
                                    })
                                    .collect::<Option<Vec<_>>>()
                                    .map(FrozenListElementHint::Record)
                            }),
                        _ => None,
                    }
                }
                None | Some(TypeRef::Record(_)) if f.ty == "List" => {
                    let is_bare_list = f.collection_type.as_ref().is_none_or(|a| {
                        matches!(&a.kind, TypeRef::Record(id) if id.name == "List")
                    });
                    is_bare_list.then_some(FrozenListElementHint::Dynamic)
                }
                _ => None,
            };
            if let Some(hint) = hint {
                fields.insert(f.name.clone(), hint);
            }
        }
        if !fields.is_empty() {
            out.insert((comp.module.clone(), comp.node.name.name.clone()), fields);
        }
    }
    out
}

/// 把扁平坐标的诊断归位到**原文件**（保模块内偏移，标出所属模块）。
fn relabel_package_diags(mut diags: Vec<Diagnostic>) -> Vec<Diagnostic> {
    for d in &mut diags {
        if d.code == "source.age.text-type" {
            d.message = format!(
                "an AGE value expression must be text (`str` or `Str`); the shared checker \
                 rejected it: {}",
                d.message
            );
        }
    }
    diags
}

/// 扁平坐标的诊断归位到所属模块（保模块内偏移）——跨模块错误不报合成偏移。
fn locate_all(bound: &super::packages::BoundPackages, ds: Vec<Diagnostic>) -> Vec<Diagnostic> {
    ds.into_iter()
        .map(|diagnostic| {
            let super::packages::PackageDiagnostic {
                module,
                mut diagnostic,
                ..
            } = bound.locate(diagnostic);
            if let Some(segment) = bound
                .segments
                .iter()
                .find(|segment| {
                    super::packages::unit_key(&segment.package, &segment.module) == module
                })
                .filter(|segment| segment.source.is_char_boundary(diagnostic.span.start))
            {
                let (line, column) =
                    crate::atom_text::line_col(&segment.source, diagnostic.span.start);
                diagnostic.message = format!("{module}:{line}:{column}: {}", diagnostic.message);
            }
            diagnostic
        })
        .collect()
}

fn list_element(ann: &TypeAnn) -> Option<&TypeAnn> {
    match &ann.kind {
        TypeRef::Generic { name, args } if name.name == "List" => match args.as_slice() {
            [element] => Some(element),
            _ => None,
        },
        _ => None,
    }
}

fn is_list_annotation(ann: &TypeAnn) -> bool {
    matches!(&ann.kind, TypeRef::Record(name) | TypeRef::Generic { name, .. }
        if name.name == "List")
}

pub(super) fn is_bare_list_annotation(ann: &TypeAnn) -> bool {
    matches!(&ann.kind, TypeRef::Record(name) if name.name == "List")
}

pub(crate) fn is_model_record_list(ann: &TypeAnn, value: &Expr) -> bool {
    matches!(
        list_element(ann).map(|elem| &elem.kind),
        Some(TypeRef::Record(_))
    ) && matches!(&value.kind, ExprKind::ArrayLit(items)
            if items.iter().any(|item| matches!(&item.kind, ExprKind::ObjectLit { .. })))
}

/// PLAN-118：子组件属性值引用**惰性 view-data 字段**（`var palette = [ … ]`
/// 无类型列表——AGE 包面按展示数据承载，不进 model 字段表）时，属性求值函数
/// 里没有 `self` 可绑定。按 view-data 的**原字面量**内联成属性值（展示数据是
/// 只读常量；与视图读同一来源），使 088 ColorPicker 的 `palette: .palette`
/// 这类真语料形可绑定。
pub(crate) fn view_data_property_value(
    node: &super::age_component::ComponentNode,
    expr: &Expr,
) -> Option<Expr> {
    let ExprKind::Field { base, name } = &expr.kind else {
        return None;
    };
    if !matches!(&base.kind, ExprKind::Var(v) if v.name == "self") {
        return None;
    }
    let field = node
        .view_data
        .iter()
        .find(|field| field.name == name.name)?;
    super::age_component::view_data_init_expr(&field.literal)
}

/// PLAN-1153（026 真语料）：表达式**内部**（调用实参、操作数）对惰性 view-data
/// 字段的读，与 [`view_data_property_value`] 的裸字段同一消费语义——按原字面量
/// 内联。view-data 不进 model 字段表，留在表达式里会在求值函数中变成未绑定的
/// `self`（026 的 `computed { dbNodes => filter_tree(.dbNodesFull, .treeFilter) }`）。
/// 递归覆盖携带子表达式的全部形；不含 view-data 读时返回 `None`（调用方免克隆）。
pub(crate) fn inline_view_data_reads(
    node: &super::age_component::ComponentNode,
    expr: &Expr,
) -> Option<Expr> {
    let mut out = expr.clone();
    rewrite_view_data_reads(node, &mut out).then_some(out)
}

fn rewrite_view_data_reads(node: &super::age_component::ComponentNode, expr: &mut Expr) -> bool {
    if let ExprKind::Field { base, name } = &expr.kind {
        if matches!(&base.kind, ExprKind::Var(v) if v.name == "self")
            && node.view_data.iter().any(|field| field.name == name.name)
        {
            if let Some(literal) = view_data_property_value(node, expr) {
                *expr = literal;
                return true;
            }
        }
    }
    let mut changed = false;
    for child in child_exprs(expr) {
        changed |= rewrite_view_data_reads(node, child);
    }
    changed
}

/// `expr` 直接携带的子表达式（与 `ExprKind` 的容器形一一对应）。
fn child_exprs(expr: &mut Expr) -> Vec<&mut Expr> {
    let mut out = Vec::new();
    fn arg_exprs(args: &mut Vec<super::ast::Arg>) -> Vec<&mut Expr> {
        let mut out = Vec::new();
        for arg in args {
            match arg {
                super::ast::Arg::Pos(value) | super::ast::Arg::MovePos(value) => out.push(value),
                super::ast::Arg::Named { value, .. } => out.push(value),
            }
        }
        out
    }
    match &mut expr.kind {
        ExprKind::IntLit(_)
        | ExprKind::NilLit
        | ExprKind::TypedLit { .. }
        | ExprKind::BoolLit(_)
        | ExprKind::Var(_)
        | ExprKind::StrLit(_)
        | ExprKind::CharLit(_)
        | ExprKind::TypeWordArg(_)
        | ExprKind::ViewArg { .. }
        | ExprKind::MutArg { .. }
        | ExprKind::GenericType { .. }
        | ExprKind::Closure { .. }
        | ExprKind::IsExpr { .. } => {}
        ExprKind::TupleLit(items) | ExprKind::ArrayLit(items) => out.extend(items),
        ExprKind::GridLit { rows, .. } => out.extend(rows.iter_mut().flatten()),
        ExprKind::ArrayConditionalElem { cond, value } => {
            out.push(cond);
            out.push(value);
        }
        ExprKind::TextDisplay(cond)
        | ExprKind::Await(cond)
        | ExprKind::Go(cond)
        | ExprKind::HashExpr { expr: cond }
        | ExprKind::Propagate { inner: cond } => {
            out.push(cond);
        }
        ExprKind::Index { base, index } => {
            out.push(base);
            out.push(index);
        }
        ExprKind::PySlice { base, bounds } => {
            out.push(base);
            out.extend(bounds.iter_mut().flatten());
        }
        ExprKind::ObjectLit { fields } => {
            out.extend(fields.iter_mut().map(|field| &mut field.value))
        }
        ExprKind::Range { start, end, .. } => {
            out.push(start);
            out.push(end);
        }
        ExprKind::If {
            cond,
            then,
            else_chain,
            els,
            ..
        } => {
            out.push(cond);
            out.push(then);
            for (guard, value) in else_chain {
                out.push(guard);
                out.push(value);
            }
            out.extend(els.iter_mut().map(|value| &mut **value));
        }
        ExprKind::Method {
            recv, args: this, ..
        }
        | ExprKind::MethodCall {
            recv, args: this, ..
        } => {
            out.push(recv);
            out.extend(arg_exprs(this));
        }
        ExprKind::Call { args: this, .. } | ExprKind::ConstCall { args: this, .. } => {
            out.extend(arg_exprs(this))
        }
        ExprKind::CallValue { callee, args: this } => {
            out.push(callee);
            out.extend(arg_exprs(this));
        }
        ExprKind::Binary { lhs, rhs, .. } => {
            out.push(lhs);
            out.push(rhs);
        }
        ExprKind::Unary { operand, .. } => out.push(operand),
        ExprKind::CtorNamed { fields, .. } => {
            out.extend(fields.iter_mut().map(|field| &mut field.value))
        }
        ExprKind::Field { base, .. } => out.push(base),
        ExprKind::UnwrapOr { inner, fallback } => {
            out.push(inner);
            out.push(fallback);
        }
    }
    out
}

fn function_has_typed_list(function: &FnItem) -> bool {
    if is_list_annotation(&function.ret)
        || function
            .params
            .iter()
            .any(|param| is_list_annotation(&param.ty))
    {
        return true;
    }
    let mut pending = vec![&function.body];
    while let Some(block) = pending.pop() {
        for statement in &block.stmts {
            match statement {
                Stmt::Let { ann: Some(ty), .. }
                    if is_list_annotation(ty)
                        || matches!(&ty.kind, TypeRef::Generic { name, args } if name.name == "Map" && args.len() == 2) =>
                {
                    return true
                }
                Stmt::If { then, els, .. } => {
                    pending.push(then);
                    pending.extend(els.iter());
                }
                Stmt::ForIn { body, .. } | Stmt::While { body, .. } | Stmt::Loop { body, .. } => {
                    pending.push(body);
                }
                _ => {}
            }
        }
    }
    false
}

fn expand_model_record_literals(program: &mut super::ast::Program) -> Result<(), Diagnostic> {
    let model_literal = |stmt: &Stmt| {
        matches!(stmt, Stmt::Let { name, span, ann: Some(ann), value, .. }
            // Generated model bindings use the whole declaration as the name span.
            if name.span == *span && is_model_record_list(ann, value))
    };
    let records: std::collections::HashMap<_, _> = program
        .items
        .iter()
        .filter_map(|item| match item {
            Item::Type(record) => Some((record.name.name.clone(), record.fields.clone())),
            _ => None,
        })
        .collect();
    for item in &mut program.items {
        let Item::Fn(function) = item else { continue };
        bind_handler_list_context(&mut function.body)?;
        if !function.body.stmts.iter().any(model_literal) {
            continue;
        }

        let mut literal = ModelRecordLiteral {
            records: &records,
            stmts: Vec::new(),
            next: 0,
        };
        for mut stmt in std::mem::take(&mut function.body.stmts) {
            if model_literal(&stmt) {
                if let Stmt::Let {
                    ann: Some(ann),
                    value,
                    ..
                } = &mut stmt
                {
                    literal.expand(value, Some(ann), false)?;
                }
            }
            literal.stmts.push(stmt);
        }
        function.body.stmts = literal.stmts;
    }
    Ok(())
}

/// Generated handler locals have unique names across branches. An empty
/// list can take its type from the model slot that receives the whole value.
fn bind_handler_list_context(body: &mut Block) -> Result<(), Diagnostic> {
    use std::collections::BTreeMap;

    let model_lists: BTreeMap<_, _> = body
        .stmts
        .iter()
        .filter_map(|stmt| match stmt {
            Stmt::Let {
                name,
                ann: Some(ann),
                span,
                ..
            } if name.span == *span
                && name.name.starts_with("__age_s_")
                && list_element(ann).is_some() =>
            {
                Some((name.name.clone(), ann.clone()))
            }
            _ => None,
        })
        .collect();
    if model_lists.is_empty() {
        return Ok(());
    }

    let mut local_lists = BTreeMap::new();
    let mut hints = BTreeMap::new();
    let mut pending = vec![&*body];
    while let Some(block) = pending.pop() {
        for stmt in &block.stmts {
            match stmt {
                Stmt::Let {
                    name,
                    ann: Some(ann),
                    ..
                } if list_element(ann).is_some() => {
                    local_lists.insert(name.name.clone(), ann.clone());
                }
                Stmt::Assign { target, value, .. } if target.path.is_empty() => {
                    if let (Some(ann), ExprKind::Var(local)) =
                        (model_lists.get(&target.base.name), &value.kind)
                    {
                        if local.name.starts_with("__age_hl_") {
                            // The shared checker also checks any later store,
                            // including an incompatible destination type.
                            hints
                                .entry(local.name.clone())
                                .or_insert_with(|| ann.clone());
                        }
                    }
                }
                Stmt::If { then, els, .. } => {
                    pending.extend(els.iter());
                    pending.push(then);
                }
                Stmt::Try {
                    body,
                    catch,
                    finally,
                    ..
                } => {
                    pending.extend(finally.iter());
                    pending.extend(catch.iter().map(|clause| &clause.body));
                    pending.push(body);
                }
                Stmt::ForIn { body, .. } | Stmt::While { body, .. } => pending.push(body),
                _ => {}
            }
        }
    }

    let mut pending = vec![body];
    while let Some(block) = pending.pop() {
        for stmt in &mut block.stmts {
            match stmt {
                Stmt::Let {
                    name, ann, value, ..
                } if ann.is_none()
                    && matches!(&value.kind, ExprKind::ArrayLit(items) if items.is_empty()) =>
                {
                    if let Some(hint) = hints.remove(&name.name) {
                        let hint = TypeAnn {
                            kind: hint.kind,
                            span: value.span,
                        };
                        local_lists.insert(name.name.clone(), hint.clone());
                        *ann = Some(hint);
                    }
                }
                Stmt::ExprStmt { value, .. } => bind_handler_record_append(value, &local_lists)?,
                Stmt::Assign { target, value, .. } if target.path.is_empty() => {
                    if let (Some(ty), ExprKind::ArrayLit(items)) = (
                        model_lists
                            .get(&target.base.name)
                            .and_then(list_record_element),
                        &mut value.kind,
                    ) {
                        for item in items {
                            bind_handler_record(item, ty)?;
                        }
                    }
                }
                Stmt::If { then, els, .. } => {
                    pending.extend(els.iter_mut());
                    pending.push(then);
                }
                Stmt::Try {
                    body,
                    catch,
                    finally,
                    ..
                } => {
                    pending.extend(finally.iter_mut());
                    pending.extend(catch.iter_mut().map(|clause| &mut clause.body));
                    pending.push(body);
                }
                Stmt::ForIn { body, .. } | Stmt::While { body, .. } => pending.push(body),
                _ => {}
            }
        }
    }
    Ok(())
}

fn bind_handler_record_append(
    expr: &mut Expr,
    lists: &std::collections::BTreeMap<String, TypeAnn>,
) -> Result<(), Diagnostic> {
    let ExprKind::Method { recv, name, args } = &mut expr.kind else {
        return Ok(());
    };
    let ("push", ExprKind::Var(local), [Arg::Pos(value)]) =
        (name.name.as_str(), &recv.kind, args.as_mut_slice())
    else {
        return Ok(());
    };
    let Some(ty) = lists.get(&local.name).and_then(list_record_element) else {
        return Ok(());
    };
    bind_handler_record(value, ty)
}

fn list_record_element(ann: &TypeAnn) -> Option<&Ident> {
    match &list_element(ann)?.kind {
        TypeRef::Record(ty) => Some(ty),
        _ => None,
    }
}

fn bind_handler_record(value: &mut Expr, ty: &Ident) -> Result<(), Diagnostic> {
    let ExprKind::ObjectLit { fields } = &mut value.kind else {
        return Ok(());
    };
    let fields = std::mem::take(fields)
        .into_iter()
        .map(|field| {
            let crate::hir::ObjectKey::Text(name) = field.key else {
                return Err(text_diag(
                    "source.argument",
                    "a record field name must be text",
                    field.span,
                ));
            };
            Ok(NamedCtorField {
                name: Ident {
                    name,
                    span: field.span,
                },
                value: field.value,
                span: field.span,
            })
        })
        .collect::<Result<Vec<_>, Diagnostic>>()?;
    value.kind = ExprKind::CtorNamed {
        ty: Ident {
            name: ty.name.clone(),
            span: value.span,
        },
        args: Vec::new(),
        fields,
    };
    Ok(())
}

struct ModelRecordLiteral<'a> {
    records: &'a std::collections::HashMap<String, Vec<FieldDecl>>,
    stmts: Vec<Stmt>,
    next: usize,
}

impl ModelRecordLiteral<'_> {
    /// Keep object shorthand confined to literal data. Hoisting its nested
    /// lists into owned temporaries therefore cannot reorder authored calls.
    fn expand(
        &mut self,
        expr: &mut Expr,
        ty: Option<&TypeAnn>,
        nested: bool,
    ) -> Result<(), Diagnostic> {
        let span = expr.span;
        match &mut expr.kind {
            ExprKind::ArrayLit(items) => {
                let Some((ann, element)) = ty.and_then(|ann| Some((ann, list_element(ann)?)))
                else {
                    return Err(text_diag(
                        "source.type-mismatch",
                        "this array requires a List field",
                        span,
                    ));
                };
                if nested || !items.is_empty() {
                    let taken = std::mem::take(items);
                    let name = Ident {
                        name: format!("{AGE_PACKAGE_HIDDEN_PREFIX}model_data_{}", self.next),
                        span,
                    };
                    self.next += 1;
                    self.stmts.push(Stmt::Let {
                        kw: span,
                        name: name.clone(),
                        ann: Some(ann.clone()),
                        mutable: !taken.is_empty(),
                        value: Expr {
                            kind: ExprKind::ArrayLit(Vec::new()),
                            span,
                        },
                        span,
                    });
                    for mut item in taken {
                        let item_span = item.span;
                        self.expand(&mut item, Some(element), true)?;
                        self.stmts.push(Stmt::ExprStmt {
                            value: Expr {
                                kind: ExprKind::Method {
                                    recv: Box::new(Expr {
                                        kind: ExprKind::Var(name.clone()),
                                        span: item_span,
                                    }),
                                    name: Ident {
                                        name: "push".into(),
                                        span: item_span,
                                    },
                                    args: vec![Arg::Pos(item)],
                                },
                                span: item_span,
                            },
                            span: item_span,
                        });
                    }
                    expr.kind = ExprKind::Method {
                        recv: Box::new(Expr {
                            kind: ExprKind::Var(name),
                            span,
                        }),
                        name: Ident {
                            name: "move".into(),
                            span,
                        },
                        args: Vec::new(),
                    };
                }
            }
            ExprKind::ObjectLit { fields } => {
                let Some(TypeRef::Record(ty)) = ty.map(|ann| &ann.kind) else {
                    return Err(text_diag(
                        "source.type-mismatch",
                        "this object requires a record field",
                        span,
                    ));
                };
                let schema = self.records.get(&ty.name);
                let mut entries = Vec::with_capacity(fields.len());
                for field in std::mem::take(fields) {
                    let crate::hir::ObjectKey::Text(name) = field.key else {
                        return Err(text_diag(
                            "source.argument",
                            "a record field name must be text",
                            field.span,
                        ));
                    };
                    let field_ty = schema
                        .and_then(|fields| fields.iter().find(|f| f.name.name == name))
                        .map(|field| &field.ty);
                    let mut value = field.value;
                    self.expand(&mut value, field_ty, true)?;
                    entries.push(NamedCtorField {
                        name: Ident {
                            name,
                            span: field.span,
                        },
                        value,
                        span: field.span,
                    });
                }
                let ty = Ident {
                    name: ty.name.clone(),
                    span,
                };
                expr.kind = ExprKind::CtorNamed {
                    ty,
                    args: Vec::new(),
                    fields: entries,
                };
            }
            ExprKind::IntLit(_)
            | ExprKind::TypedLit { .. }
            | ExprKind::StrLit(_)
            | ExprKind::BoolLit(_)
            | ExprKind::CharLit(_)
            | ExprKind::NilLit => {}
            ExprKind::Unary {
                op: UnaryOp::Neg,
                operand,
            } if matches!(operand.kind, ExprKind::IntLit(_)) => {}
            _ => {
                return Err(text_diag(
                    "source.age.model-record-literal",
                    "record shorthand in a model list only accepts literal field values",
                    span,
                ));
            }
        }
        Ok(())
    }
}

/// 把 AGE 领域候选里的 span 交回诊断：**原样返回，不做换算**。
///
/// 这些 span 是**模块本地**坐标。证据（我先前判断错了一次，这里留下判据）：
/// 领域候选由 `parse_package_source_age` 逐模块解析、由 binder 原样 `clone` 进
/// 产物，所以其 span 就是该模块源内的偏移——与 `AgeResolvedRef.span` 同一口径。
///
/// 曾经的减法 `span.start - flat_start` 在**大多数**布局下碰巧无害，因为本地
/// 偏移通常小于后置模块的 `flat_start`，`find` 会落到第一个模块（`flat_start`
/// 为 0）上，减 0 等于没减。但把故障放在模块**深处**就会暴露：
///
/// ```text
/// 本地偏移 316 → 报成 248（命中的是填充注释 "qqqq…" 而不是 `Nowhere`）
/// ```
///
/// 判据要这样构造才能看见它：故障模块必须**不是**入口模块、且本地偏移**大于**
/// 其它模块的 `flat_start`。反例（我一开始用的短模块）会让缺陷隐身——这正是
/// 我上一轮误判"减法必需"的原因。
fn flat_to_module(_sources: &[AgeModuleSource], span: Span) -> Span {
    span
}

/// PLAN-981（IF-981-ORIGINAL）：把一个场景属性表达式解成 **CPU 值**。
///
/// 只解码**形状确定**的情形：f32 字面量（含一元负号）、f32 元组、bool、
/// 以及符号引用（`kind: circle` / `material: resources.red`）。其余（参数引用
/// `x`、方法链、计算值）返回 [`AgeSceneValue::Unresolved`]——**不猜**，消费者
/// 回看 `attrs` 里的原始表达式。
fn scene_value_cpu(e: &Expr) -> AgeSceneValue {
    use super::ast::ExprKind;
    if let Some(v) = f32_literal(e) {
        return AgeSceneValue::Float(v);
    }
    // 整数：IntLit（含负号折叠）与 TypedLit{Int}。
    match &e.kind {
        ExprKind::IntLit(v) => return AgeSceneValue::Int(*v as i64),
        ExprKind::TypedLit {
            ty: super::ast::TypeWord::Int | super::ast::TypeWord::I32,
            bits,
        } => return AgeSceneValue::Int(*bits as i32 as i64),
        _ => {}
    }
    match &e.kind {
        ExprKind::TupleLit(items) => {
            let mut vals = Vec::with_capacity(items.len());
            for it in items {
                match f32_literal(it) {
                    Some(v) => vals.push(v),
                    None => return AgeSceneValue::Unresolved,
                }
            }
            AgeSceneValue::Floats(vals)
        }
        ExprKind::BoolLit(b) => AgeSceneValue::Bool(*b),
        ExprKind::Var(id) => AgeSceneValue::Symbol(id.name.clone()),
        // `resources.red` → 末段拼写 `red`（与资源引用检查同一口径）。
        ExprKind::Field { name, .. } => AgeSceneValue::Symbol(name.name.clone()),
        _ => AgeSceneValue::Unresolved,
    }
}

/// 用户顶层名与保留前缀的冲突（具名拒绝，不静默遮蔽）。
///
/// 按 `units` 里的**源名**判：绑定器已把程序项 mangle 成包/模块限定符号
/// （必然含前缀片段），拿 mangle 后的名字判会把自己的隐藏函数判成冲突。
fn hidden_name_conflict(
    bound: &super::packages::BoundPackages,
    is_injected: &dyn Fn(&str) -> bool,
) -> Option<Diagnostic> {
    for unit in bound.units.values() {
        for item in &unit.program.items {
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
                if is_injected(&u.name) {
                    continue;
                }
                for reserved in RESERVED {
                    if u.name.contains(reserved) {
                        return Some(text_diag(
                            "source.age.hidden-name",
                            format!(
                                "`{}` contains `{reserved}` which is reserved for AGE package \
                                 desugaring (value evaluation)",
                                u.name
                            ),
                            u.span,
                        ));
                    }
                }
            }
        }
    }
    None
}

/// 从 Checked HIR 精确读回每个文本叶的 def id 与文本种类。
fn read_back_components(
    packaged: &[PackagedAgeComponent],
    checked: &CheckedModule,
    bound: &super::packages::BoundPackages,
    refs: &std::collections::BTreeMap<(String, String), Vec<AgeResolvedRef>>,
    resource_refs: &std::collections::BTreeMap<(String, String), Vec<AgeResolvedResourceRef>>,
    elements: &std::collections::BTreeMap<(String, String), Vec<AgeSceneElement>>,
    lazy_hints: Option<&PackageLazyHints>,
    runtime_components: &[AgeWidgetRuntimeComponent],
) -> Result<Vec<AgePackageComponent>, Vec<Diagnostic>> {
    let mut out = Vec::new();
    for (node_index, p) in packaged.iter().enumerate() {
        let mut texts = Vec::new();
        // `text_fns` 与 `node.view.texts` 由同一次投影按同序产生，故按下标对位取
        // 该文本表达式引用到的名字（`text label(c)` → `["c"]`）。
        for (ti, (fn_name, orig_span)) in p.text_fns.iter().enumerate() {
            // 源名 → 绑定器给出的真实 HIR 符号（962/960 的 origins 表是唯一事实源），
            // 再按 adapter 的唯一约定取 `sf_<symbol>` 的 HIR 名（同一个 helper，不猜）。
            let symbol = bound
                .origins
                .iter()
                .find(|(_, (pkg, module, original))| {
                    original == fn_name && super::packages::unit_key(pkg, module) == p.module
                })
                .map(|(sym, _)| sym.clone());
            let conclusion = symbol
                .as_deref()
                .and_then(|sym| super::domain::hidden_conclusion(checked, sym));
            let Some((def_id, kind)) = conclusion else {
                return Err(vec![text_diag(
                    "source.age.text-type",
                    "an AGE value expression must be text (`str` or `Str`); the shared type \
                     checker rejected this expression",
                    *orig_span,
                )]);
            };
            texts.push(AgePackageText {
                // R60-2：文本叶的 role 按叶自身记录（命名 view 的叶是
                // `named-view:<name>`），不再一律写 view 的 role。
                role: p
                    .node
                    .view
                    .texts
                    .get(ti)
                    .map(|t| {
                        // 命名 view 的叶保留 `named-view:<name>`；普通 view 的叶
                        // 沿用面 role（历史合同是 `view`）。
                        if t.role.starts_with("named-view:") {
                            t.role.clone()
                        } else {
                            p.node.view.role.clone()
                        }
                    })
                    .unwrap_or_else(|| p.node.view.role.clone()),
                span: *orig_span,
                kind,
                fn_name: fn_name.clone(),
                def_id,
                module: p.module.clone(),
                references: p
                    .node
                    .view
                    .texts
                    .get(ti)
                    .map(|t| crate::source::age_component::collect_expr_names(&t.expr))
                    .unwrap_or_default(),
            });
        }
        let queue_hint = lazy_hints
            .and_then(|h| h.component_queues.get(&(p.module.clone(), p.node.name.name.clone())))
            .copied()
            .unwrap_or((false, false, false));
        out.push(AgePackageComponent {
            name: p.node.name.name.clone(),
            head_span: p.node.head_span,
            legacy_widget: p.node.legacy_widget,
            imported_stores: p.node.imported_stores.clone(),
            fields: p
                .node
                .fields
                .iter()
                .map(|f| (f.name.clone(), f.ty.clone()))
                .collect(),
            handler_msgs: p.node.handlers.iter().map(|h| h.msg.clone()).collect(),
            checked_handler_symbols: p
                .node
                .handlers
                .iter()
                .enumerate()
                .filter(|(_, handler)| {
                    (!handler.params.is_empty() || handler.stmts.iter().any(|stmt| {
                        !matches!(stmt, crate::source::age_component::ComponentStmt::Assign(assign) if assign.path.is_empty())
                    }))
                        && !handler.body_foreign
                        && handler.channel_calls.is_empty()
                })
                .filter_map(|(handler_index, handler)| {
                    let name = format!("{AGE_PACKAGE_HANDLER_PREFIX}{node_index}_{handler_index}");
                    bound.origins.iter().find_map(|(symbol, (pkg, module, original))| {
                        (original == &name && super::packages::unit_key(pkg, module) == p.module)
                            .then(|| (handler.msg.clone(), symbol.clone()))
                    })
                })
                .collect(),
            handler_forwards: p.node.handlers.iter().filter_map(|handler| {
                widget_runtime::unit_callback_literal(&p.node, handler)
                    .map(|(channel, args)| (handler.msg.clone(), (channel, args)))
                    .or_else(|| {
                        widget_runtime::passthrough_callback(&p.node, handler)
                            .map(|channel| (handler.msg.clone(), (channel.to_owned(), Vec::new())))
                    })
            }).collect(),
            emits_outbound: super::age_component::outbound::has_messages(&p.node) || queue_hint.0,
            has_watches: p.node.members.iter().any(|row| row.watch_body.is_some()),
            requests_focus: super::age_component::outbound::has_focus(&p.node) || queue_hint.1,
            requests_navigation: super::age_component::outbound::has_navigation(&p.node) || queue_hint.2,
            handler_assigns: p
                .node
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
            // PLAN-981（G2）：完整语句面（msg → 源序），供各目标核对处理器边界。
            handler_stmts: p
                .node
                .handlers
                .iter()
                .map(|h| (h.msg.clone(), h.stmts.clone()))
                .collect(),
            field_inits: p
                .node
                .fields
                .iter()
                .map(|f| (f.name.clone(), f.init.clone()))
                .collect(),
            field_init_cpu: p
                .node
                .fields
                .iter()
                .map(|f| (f.name.clone(), scene_value_cpu(&f.init)))
                .collect(),
            public: p.node.public,
            initialized: state_functions_present(bound, &p.module, &p.node.fields, node_index)
                || runtime_components
                    .iter()
                    .any(|r| r.node == node_index && r.initialize.is_some()),
            params: p
                .node
                .params
                .iter()
                .map(|q| (q.name.clone(), q.ty.clone()))
                .collect(),
            scene: p
                .node
                .view
                .scene_components
                .iter()
                .enumerate()
                .map(|(ri, row)| AgeSceneRow {
                    kind: row.kind.clone(),
                    // 元素解析结果与场景行由同一次投影按同序产生（见
                    // `resolve_scene_elements`）；缺位是内部不变量破坏，不是用户输入。
                    element: elements
                        .get(&(p.module.clone(), p.node.name.name.clone()))
                        .and_then(|v| v.get(ri))
                        .cloned()
                        .expect("scene elements are resolved in row order"),
                    name: row.name.clone(),
                    parent_row: row.parent_row,
                    attrs: row
                        .attrs
                        .iter()
                        .map(|a| (a.key.clone(), a.value.clone()))
                        .collect(),
                    span: row.span,
                    cpu: row
                        .attrs
                        .iter()
                        .map(|a| (a.key.clone(), scene_value_cpu(&a.value)))
                        .collect(),
                    // PLAN-981（G1）：`layer: render-only` 的 typed 行事实——
                    // 投影把它落成 Var("render-only")，前门已保证该拼写只在
                    // shape2d 行上合法（其它元素/其它值具名拒）。
                    layer: row.attrs.iter().find_map(|a| {
                        (a.key == "layer"
                            && matches!(
                                &a.value.kind,
                                super::ast::ExprKind::Var(v) if v.name == "render-only"
                            ))
                        .then_some(AgeRowLayer::RenderOnly)
                    }),
                })
                .collect(),
            // PLAN-981 B-W1（IF-981-PROOF-AV）：值函数登记事实直接透传
            //（前门发射时按 `(row, attr, 分量)` 收集；观察通道按 origins 解析）。
            scene_values: p.scene_fns.clone(),
            refs: refs
                .get(&(p.module.clone(), p.node.name.name.clone()))
                .cloned()
                .unwrap_or_default(),
            resource_refs: resource_refs
                .get(&(p.module.clone(), p.node.name.name.clone()))
                .cloned()
                .unwrap_or_default(),
            exits: p
                .node
                .view
                .exits
                .iter()
                .map(|e| exit_from_kind(&e.kind))
                .collect(),
            text_exits: p
                .node
                .view
                .text_exits
                .iter()
                .map(|e| e.as_deref().map(exit_from_kind))
                .collect(),
            message_set_name: p.node.message_set_name.clone(),
            view_events: {
                let msgs: Vec<String> = p.node.messages.iter().map(|m| m.name.clone()).collect();
                let mut out = Vec::new();
                collect_view_event_bindings(&p.node.view.tree, &msgs, &mut out);
                for (_, items) in &p.node.view.named_trees {
                    collect_view_event_bindings(items, &msgs, &mut out);
                }
                out
            },
            handler_params: p
                .node
                .handlers
                .iter()
                .map(|h| {
                    (
                        h.msg.clone(),
                        h.params.iter().map(|(n, _)| n.clone()).collect::<Vec<_>>(),
                    )
                })
                .collect(),
            named_views: p
                .node
                .view
                .named_trees
                .iter()
                .map(|(name, items)| {
                    use crate::source::age_component::ComponentViewItem;
                    fn count_texts(items: &[ComponentViewItem]) -> usize {
                        items
                            .iter()
                            .map(|it| match it {
                                ComponentViewItem::Text(_) => 1,
                                ComponentViewItem::Element(e) => count_texts(&e.items),
                                // PLAN-980 view-if：条件子树计入（结构面）。
                                ComponentViewItem::Cond(c) => {
                                    count_texts(&c.then_items) + count_texts(&c.else_items)
                                }
                                // PLAN-1072 刀B：循环体文本不入 texts（循环变量
                                // 无绑定域）——计 0 与 collect 的丢弃 sink 一致。
                                ComponentViewItem::For(_) => 0,
                                ComponentViewItem::Entry(_) => 0,
                            })
                            .sum()
                    }
                    fn count_items(items: &[ComponentViewItem]) -> usize {
                        items
                            .iter()
                            .map(|it| match it {
                                ComponentViewItem::Text(_) => 1,
                                ComponentViewItem::Element(e) => 1 + count_items(&e.items),
                                // PLAN-980 view-if：条件项计 1+双子树（结构面）。
                                ComponentViewItem::Cond(c) => {
                                    1 + count_items(&c.then_items) + count_items(&c.else_items)
                                }
                                // PLAN-1072 刀B：循环项计 1+子树（结构面）。
                                ComponentViewItem::For(f) => 1 + count_items(&f.items),
                                ComponentViewItem::Entry(_) => 1,
                            })
                            .sum()
                    }
                    AgeNamedViewFact {
                        name: name.clone(),
                        texts: count_texts(items),
                        items: count_items(items),
                    }
                })
                .collect(),
            exit: exit_from_kind(&p.node.view.exit),
            members: p
                .node
                .members
                .iter()
                .map(|m| AgeMemberRow {
                    role: m.role.to_string(),
                    name: m.name.clone(),
                    value: m.value.clone(),
                    text: m.text.clone(),
                    num: m.num,
                    stmts: m.stmts.clone(),
                    sources: m.sources.clone(),
                    source_spans: m.source_spans.clone(),
                    span: m.span,
                })
                .collect(),
            design: p
                .node
                .design
                .iter()
                .map(|d| AgeDesignEntry {
                    key: d.key.clone(),
                    value: d.value.clone(),
                    cond: d.cond.clone(),
                    then_value: d.then_value.clone(),
                    else_value: d.else_value.clone(),
                    span: d.span,
                })
                .collect(),
            messages: p
                .node
                .messages
                .iter()
                .map(|m| AgeMessageVariant {
                    name: m.name.clone(),
                    payload: m.payload.clone(),
                    span: m.span,
                })
                .collect(),
            texts,
            // PLAN-981（view-if 第二片）：条件项事实（树序 span）——包观察
            // 入口的具名拒判据（平铺 texts 不承载分支可见性）。
            cond_spans: p.node.view.all_cond_spans(),
            module: p.module.clone(),
        });
    }
    Ok(out)
}

/// B-LANGUAGE-I（R59-3 修复）：成员/`design` 的**值表达式**检查函数。
///
/// 形状：`fn <name>() int { let __v = (<expr>); return 0 }`——返回值固定 int，
/// 让任意类型的表达式都能被**唯一 verify** 检查（名字解析/类型/可见性），
/// 同时不引入第二套判据。表达式 span 原样保留，诊断落回作者源。
/// The standalone package checks retain a view's optional-model guards.
/// Otherwise the same leaf is checked both in the live branch and outside it.
pub(crate) struct ViewOptionGuard<'a> {
    branch: Span,
    condition: &'a Expr,
    then_branch: bool,
}

pub(crate) fn view_option_guards(node: &ComponentNode) -> Vec<ViewOptionGuard<'_>> {
    use super::age_component::ComponentViewItem;
    use super::ast::BinOp;
    fn item_span(item: &ComponentViewItem) -> Span {
        match item {
            ComponentViewItem::Text(text) => text.span,
            ComponentViewItem::Element(element) => element.span,
            ComponentViewItem::Entry(entry) => entry.span,
            ComponentViewItem::Cond(cond) => cond.span,
            ComponentViewItem::For(loop_) => loop_.span,
        }
    }
    fn is_model_guard(condition: &Expr, optional: &[&str]) -> bool {
        let ExprKind::Binary {
            op: BinOp::Eq | BinOp::Ne,
            lhs,
            rhs,
        } = &condition.kind
        else {
            return false;
        };
        let is_none =
            |expr: &Expr| matches!(&expr.kind, ExprKind::Var(name) if name.name == "None");
        let model_field = |expr: &Expr| {
            matches!(&expr.kind, ExprKind::Field { base, name }
            if matches!(&base.kind, ExprKind::Var(root) if root.name == "self")
                && optional.contains(&name.name.as_str()))
        };
        (is_none(lhs) && model_field(rhs)) || (is_none(rhs) && model_field(lhs))
    }
    fn collect<'a>(
        items: &'a [ComponentViewItem],
        optional: &[&str],
        guards: &mut Vec<ViewOptionGuard<'a>>,
    ) {
        for item in items {
            match item {
                ComponentViewItem::Cond(cond) => {
                    let guarded = is_model_guard(&cond.cond, optional);
                    for (then_branch, arm) in [(true, &cond.then_items), (false, &cond.else_items)]
                    {
                        if guarded {
                            if let (Some(first), Some(last)) = (arm.first(), arm.last()) {
                                guards.push(ViewOptionGuard {
                                    branch: Span {
                                        start: item_span(first).start,
                                        end: item_span(last).end,
                                    },
                                    condition: &cond.cond,
                                    then_branch,
                                });
                            }
                        }
                        collect(arm, optional, guards);
                    }
                }
                ComponentViewItem::Element(element) => collect(&element.items, optional, guards),
                ComponentViewItem::For(loop_) => collect(&loop_.items, optional, guards),
                ComponentViewItem::Text(_) | ComponentViewItem::Entry(_) => {}
            }
        }
    }

    let optional = node.fields.iter().filter_map(|field| {
        let ty = super::age_component::model_type(field, true).ok()?.kind;
        (matches!(ty, TypeRef::Optional(_))
            || matches!(ty, TypeRef::Generic { name, args } if name.name == "Option" && args.len() == 1))
            .then_some(field.name.as_str())
    }).collect::<Vec<_>>();
    let mut guards = Vec::new();
    if !optional.is_empty() {
        collect(&node.view.tree, &optional, &mut guards);
        for (_, items) in &node.view.named_trees {
            collect(items, &optional, &mut guards);
        }
    }
    guards
}

pub(crate) fn wrap_view_option_guards(
    mut stmts: Vec<Stmt>,
    guards: &[ViewOptionGuard<'_>],
    span: Span,
    mut rename: impl FnMut(&Expr) -> Result<Expr, Vec<Diagnostic>>,
) -> Result<Vec<Stmt>, Vec<Diagnostic>> {
    for guard in guards
        .iter()
        .rev()
        .filter(|g| g.branch.start <= span.start && span.end <= g.branch.end)
    {
        let cond = rename(guard.condition)?;
        let block = Block { stmts, span };
        let (then, els) = if guard.then_branch {
            (block, None)
        } else {
            (
                Block {
                    stmts: Vec::new(),
                    span,
                },
                Some(block),
            )
        };
        stmts = vec![Stmt::If {
            cond,
            then,
            els,
            span,
        }];
    }
    Ok(stmts)
}

pub(crate) fn hidden_value_fn(
    name: &str,
    node: &ComponentNode,
    node_index: usize,
    expr: &Expr,
    loops: &[&ComponentViewFor],
    guards: &[ViewOptionGuard<'_>],
) -> Result<FnItem, Vec<Diagnostic>> {
    use super::age_component::{rename_expr_with_params, FieldBinding};

    let binding = FieldBinding::state_at(node_index, 0, node);
    let loops = if view_expr_uses_loop(expr, loops) {
        loops
    } else {
        &[]
    };
    let (loop_sources, visible) = view_check_loop_sources(name, node, binding, loops)?;
    // PLAN-1153（026）：裸字段与嵌在调用/f 串里的 view-data 读同一语义，先整体内联。
    let inlined = inline_view_data_reads(node, expr);
    let expr = inlined.as_ref().unwrap_or(expr);
    let bound = rename_expr_with_params(expr, binding, &node.fields, &visible)?;
    let span = expr.span;
    let let_stmt = Stmt::Let {
        kw: span,
        name: Ident {
            name: "__v".to_string(),
            span,
        },
        ann: None,
        mutable: false,
        value: bound,
        span,
    };
    let zero = Expr {
        span,
        kind: ExprKind::IntLit(0),
    };
    let checked = wrap_view_option_guards(vec![let_stmt], guards, span, |cond| {
        rename_expr_with_params(cond, binding, &node.fields, &visible)
    })?;
    let mut stmts = wrap_view_check_loops(checked, loop_sources);
    stmts.push(Stmt::Return { value: zero, span });
    Ok(FnItem {
        name: Ident {
            name: name.to_string(),
            span,
        },
        type_params: Vec::new(),
        params: Vec::new(),
        ret: TypeAnn {
            kind: TypeRef::Builtin(TypeWord::Int),
            span,
        },
        body: Block { stmts, span },
        span,
        receiver: Receiver::Free,
        owner: None,
        script: false,
        proto: false,
        test_attribute: None,
    })
}

fn view_expr_uses_loop(expr: &Expr, loops: &[&ComponentViewFor]) -> bool {
    if loops.is_empty() {
        return false;
    }
    let names = loops
        .iter()
        .flat_map(|loop_| std::iter::once(loop_.value.clone()).chain(loop_.index.clone()))
        .collect();
    !super::closure_capture::analyze_capture_uses(
        &[],
        &super::ast::ClosureBody::Expr(expr.clone()),
        &names,
    )
    .is_empty()
}

/// Check a view-message invocation with the same expression and List rules as
/// the rest of the package. This function is never invoked by the host.
pub(crate) fn check_view_message_call(
    symbol: String,
    node: &ComponentNode,
    node_index: usize,
    element_tag: &str,
    entry: &ComponentViewEntry,
    loops: &[&ComponentViewFor],
) -> Result<Option<Item>, Vec<Diagnostic>> {
    use super::age_component::{payload_type, rename_expr_with_params, FieldBinding};

    let Some((name, args)) = entry.message_call() else {
        return Ok(None);
    };
    let Some(variant) = node
        .messages
        .iter()
        .find(|variant| variant.name == name.name)
    else {
        return Err(vec![text_diag(
            "source.age.msg-unknown",
            format!("view event names undeclared message `{}`", name.name),
            name.span,
        )]);
    };
    if let Some(payload) = ImageSurfaceEventPayload::from_binding(element_tag, &entry.key)
        .filter(|payload| payload.matches_arguments(args))
    {
        if payload.matches_types(&variant.payload) {
            return Ok(None);
        }
        return Err(vec![text_diag(
            "source.age.image-surface-payload",
            format!(
                "image surface event `{}` has an incompatible message payload",
                entry.key
            ),
            entry.span,
        )]);
    }
    if args.len() != variant.payload.len() {
        return Err(vec![text_diag(
            "source.age.event-payload-arity",
            format!(
                "message `{}` expects {} arguments, got {}",
                name.name,
                variant.payload.len(),
                args.len()
            ),
            entry.span,
        )]);
    }
    if args.is_empty() {
        return Ok(None);
    }

    let binding = FieldBinding::state_at(node_index, 0, node);
    let (loop_sources, visible) = view_check_loop_sources(&symbol, node, binding, loops)?;

    let span = entry.span;
    let zero = Expr {
        kind: ExprKind::IntLit(0),
        span,
    };
    let mut body = Vec::new();
    for (i, (arg, spelling)) in args.iter().zip(&variant.payload).enumerate() {
        let Arg::Pos(expr) = arg else {
            return Err(vec![text_diag(
                "source.age.event-payload-argument",
                format!("message `{}` takes positional event arguments", name.name),
                span,
            )]);
        };
        let Some(ty) = payload_type(spelling) else {
            return Err(vec![text_diag(
                "source.age.component-unsupported",
                format!(
                    "message `{}` has unsupported event payload type `{spelling}`",
                    name.name
                ),
                expr.span,
            )]);
        };
        if live_view::is_input_text_argument(expr) {
            if !matches!(element_tag, "input" | "textarea")
                || entry.key != "oninput"
                || ty != TypeWord::StrOwned
            {
                return Err(vec![text_diag(
                    "source.age.input-event-payload",
                    "`$event` requires a text argument on an `input` or `textarea` `oninput` binding",
                    expr.span,
                )]);
            }
            continue;
        }
        if live_view::is_positional_event_arg(element_tag, &entry.key, expr) {
            let expected = if element_tag == "video" {
                TypeWord::StrOwned
            } else {
                TypeWord::Float
            };
            if ty != expected {
                return Err(vec![text_diag(
                    "source.age.event-payload-type",
                    format!(
                        "`$0` on `{element_tag}.{}` expects `{expected:?}` payload",
                        entry.key
                    ),
                    expr.span,
                )]);
            }
            continue;
        }
        let value = rename_expr_with_params(expr, binding, &node.fields, &visible)?;
        let span = expr.span;
        // Give a dynamic value the declared text context before checking it.
        // The other payload types keep their exact operator checks.
        let value = if ty == TypeWord::StrOwned {
            value
        } else {
            let (op, witness) = if ty == TypeWord::Bool {
                (BinOp::Eq, ExprKind::BoolLit(false))
            } else {
                (BinOp::Sub, ExprKind::IntLit(0))
            };
            Expr {
                kind: ExprKind::Binary {
                    op,
                    lhs: Box::new(value),
                    rhs: Box::new(Expr {
                        kind: witness,
                        span,
                    }),
                },
                span,
            }
        };
        body.push(Stmt::Let {
            kw: span,
            name: Ident {
                name: format!("{symbol}_arg_{i}"),
                span,
            },
            ann: Some(TypeAnn {
                kind: TypeRef::Builtin(ty),
                span,
            }),
            mutable: false,
            value,
            span,
        });
    }
    let mut body = wrap_view_check_loops(body, loop_sources);
    body.push(Stmt::Return { value: zero, span });
    Ok(Some(Item::Fn(FnItem {
        name: Ident { name: symbol, span },
        type_params: Vec::new(),
        params: Vec::new(),
        ret: TypeAnn {
            kind: TypeRef::Builtin(TypeWord::Int),
            span,
        },
        body: Block { stmts: body, span },
        span,
        receiver: Receiver::Free,
        owner: None,
        script: false,
        proto: false,
        test_attribute: None,
    })))
}

struct ViewCheckLoop {
    source: Ident,
    iter: Expr,
    value: Ident,
    index: Option<Ident>,
}

type ViewCheckLocals = Vec<(String, String, Span)>;

fn view_check_loop_sources(
    symbol: &str,
    node: &ComponentNode,
    binding: super::age_component::FieldBinding<'_>,
    loops: &[&ComponentViewFor],
) -> Result<(Vec<ViewCheckLoop>, ViewCheckLocals), Vec<Diagnostic>> {
    let mut visible = Vec::new();
    let mut loop_sources = Vec::new();
    for (depth, view_loop) in loops.iter().enumerate() {
        let iter = super::age_component::rename_expr_with_params(
            &view_loop.iter,
            binding,
            &node.fields,
            &visible,
        )?;
        let span = view_loop.span;
        let value = Ident {
            name: format!("{symbol}_value_{depth}"),
            span,
        };
        visible.insert(0, (view_loop.value.clone(), value.name.clone(), span));
        let index = view_loop.index.as_ref().map(|name| {
            let index = Ident {
                name: format!("{symbol}_index_{depth}"),
                span,
            };
            visible.insert(0, (name.clone(), index.name.clone(), span));
            index
        });
        let source = Ident {
            name: format!("{symbol}_source_{depth}"),
            span,
        };
        loop_sources.push(ViewCheckLoop {
            source,
            iter,
            value,
            index,
        });
    }
    Ok((loop_sources, visible))
}

fn wrap_view_check_loops(mut body: Vec<Stmt>, loops: Vec<ViewCheckLoop>) -> Vec<Stmt> {
    for ViewCheckLoop {
        source,
        iter,
        value,
        index,
    } in loops.into_iter().rev()
    {
        let span = source.span;
        if let Some(index) = index {
            // The checker needs the index type and scope only. Runtime
            // iteration supplies the actual index to the event.
            body.insert(
                0,
                Stmt::Let {
                    kw: span,
                    name: index,
                    ann: None,
                    mutable: false,
                    value: Expr {
                        kind: ExprKind::IntLit(0),
                        span,
                    },
                    span,
                },
            );
        }
        body = vec![
            Stmt::Let {
                kw: span,
                name: source.clone(),
                ann: None,
                mutable: false,
                value: iter,
                span,
            },
            Stmt::ForIn {
                var: value,
                value: None,
                iter: Expr {
                    kind: ExprKind::Var(source),
                    span,
                },
                body: Block { stmts: body, span },
                span,
            },
        ];
    }
    body
}

/// Source symbol of a checked per-instance computed value.
pub fn computed_fn_name_at(node: usize, instance: usize, field: &str) -> String {
    format!("{AGE_PACKAGE_HIDDEN_PREFIX}computed_{node}_{instance}_{field}")
}

pub(crate) fn computed_fn(name: String, value: Expr) -> Item {
    let span = value.span;
    Item::Fn(FnItem {
        name: Ident { name, span },
        type_params: Vec::new(),
        params: Vec::new(),
        ret: TypeAnn {
            kind: TypeRef::Inferred,
            span,
        },
        body: computed_return(value),
        span,
        receiver: Receiver::Free,
        owner: None,
        script: false,
        proto: false,
        test_attribute: None,
    })
}

// Computed values return through the checked statement-branch path. Each arm
// participates in return inference and receives the inferred return context.
fn computed_return(mut value: Expr) -> Block {
    let span = value.span;
    let stmt = match std::mem::replace(&mut value.kind, ExprKind::IntLit(0)) {
        ExprKind::If {
            cond,
            then,
            else_chain,
            els: Some(els),
            ..
        } => {
            let mut otherwise = computed_return(*els);
            for (cond, result) in else_chain.into_iter().rev() {
                let span = cond.span.join(otherwise.span);
                otherwise = Block {
                    stmts: vec![Stmt::If {
                        cond,
                        then: computed_return(*result),
                        els: Some(otherwise),
                        span,
                    }],
                    span,
                };
            }
            Stmt::If {
                cond: *cond,
                then: computed_return(*then),
                els: Some(otherwise),
                span,
            }
        }
        kind => Stmt::Return {
            value: Expr { kind, span },
            span,
        },
    };
    Block {
        stmts: vec![stmt],
        span,
    }
}

#[derive(Clone)]
struct ViewScope<'a> {
    node: &'a ComponentNode,
    binding: super::age_component::FieldBinding<'a>,
    visible: Vec<(String, String, Span)>,
    loops: Vec<(Ident, Expr, Ident, Option<Ident>)>,
}

impl<'a> ViewScope<'a> {
    fn new(
        symbol: &str,
        node: &'a ComponentNode,
        node_index: usize,
        instance: usize,
        loops: &[&ComponentViewFor],
    ) -> Result<Self, Vec<Diagnostic>> {
        Self::with_binding(
            symbol,
            node,
            super::age_component::FieldBinding::state_at(node_index, instance, node),
            loops,
        )
    }

    fn with_binding(
        symbol: &str,
        node: &'a ComponentNode,
        binding: super::age_component::FieldBinding<'a>,
        loops: &[&ComponentViewFor],
    ) -> Result<Self, Vec<Diagnostic>> {
        let mut scope = Self {
            node,
            binding,
            visible: Vec::new(),
            loops: Vec::new(),
        };
        for (depth, view_loop) in loops.iter().enumerate() {
            let iter = scope.rename(&view_loop.iter)?;
            let span = view_loop.span;
            let (value, index) = scope.bind_loop_names(symbol, view_loop, depth);
            let source = Ident {
                name: format!("{symbol}_source_{depth}"),
                span,
            };
            scope.loops.push((source, iter, value, index));
        }
        Ok(scope)
    }

    fn rename(&self, expr: &Expr) -> Result<Expr, Vec<Diagnostic>> {
        // PLAN-118 / PLAN-1190 (026): inline both bare and nested view-data
        // reads (e.g. `filter_tree(.dbNodesFull, .treeFilter)` from computed)
        // before renaming model fields so no unbound `self` remains.
        let inlined = inline_view_data_reads(self.node, expr);
        let expr = inlined.as_ref().unwrap_or(expr);
        super::age_component::rename_expr_with_params(
            expr,
            self.binding,
            &self.node.fields,
            &self.visible,
        )
    }

    fn bind_loop_names(
        &mut self,
        symbol: &str,
        iteration: &ComponentViewFor,
        depth: usize,
    ) -> (Ident, Option<Ident>) {
        let span = iteration.span;
        let value = Ident {
            name: format!("{symbol}_value_{depth}"),
            span,
        };
        self.visible
            .insert(0, (iteration.value.clone(), value.name.clone(), span));
        let index = iteration.index.as_ref().map(|name| {
            let index = Ident {
                name: format!("{symbol}_index_{depth}"),
                span,
            };
            self.visible
                .insert(0, (name.clone(), index.name.clone(), span));
            index
        });
        (value, index)
    }

    fn wrap(self, mut body: Vec<Stmt>) -> Vec<Stmt> {
        for (source, iter, value, index) in self.loops.into_iter().rev() {
            let span = source.span;
            if let Some(index) = index {
                // Runtime iteration supplies the actual position. This body
                // checks the position's type and scope.
                body.insert(
                    0,
                    Stmt::Let {
                        kw: span,
                        name: index,
                        ann: None,
                        mutable: false,
                        value: Expr {
                            kind: ExprKind::IntLit(0),
                            span,
                        },
                        span,
                    },
                );
            }
            body = vec![
                Stmt::Let {
                    kw: span,
                    name: source.clone(),
                    ann: None,
                    mutable: false,
                    value: iter,
                    span,
                },
                Stmt::ForIn {
                    var: value,
                    value: None,
                    iter: Expr {
                        kind: ExprKind::Var(source),
                        span,
                    },
                    body: Block { stmts: body, span },
                    span,
                },
            ];
        }
        body
    }
}

pub(crate) enum ScopedViewCheck<'a> {
    Iteration,
    Value(&'a Expr),
    Text(&'a Expr),
    Condition(&'a Expr),
    Key(&'a Expr),
}

pub(crate) fn check_scoped_view_value(
    symbol: String,
    node: &ComponentNode,
    node_index: usize,
    loops: &[&ComponentViewFor],
    check: ScopedViewCheck<'_>,
    guards: &[ViewOptionGuard<'_>],
) -> Result<Item, Vec<Diagnostic>> {
    let scope = ViewScope::new(&symbol, node, node_index, 0, loops)?;
    let (span, body) = match check {
        ScopedViewCheck::Iteration => (loops.last().expect("scoped view loop").span, Vec::new()),
        ScopedViewCheck::Value(expr)
        | ScopedViewCheck::Text(expr)
        | ScopedViewCheck::Condition(expr)
        | ScopedViewCheck::Key(expr) => {
            let span = expr.span;
            let bound = scope.rename(expr)?;
            let value = match check {
                ScopedViewCheck::Condition(_) => Expr {
                    span,
                    kind: ExprKind::Unary {
                        op: UnaryOp::Not,
                        operand: Box::new(bound),
                    },
                },
                ScopedViewCheck::Text(_) | ScopedViewCheck::Key(_) => Expr {
                    span,
                    kind: ExprKind::Call {
                        callee: Ident {
                            name: "__fstr".into(),
                            span,
                        },
                        args: vec![Arg::Pos(bound)],
                    },
                },
                _ => bound,
            };
            (span, vec![Stmt::ExprStmt { value, span }])
        }
    };
    let body = wrap_view_option_guards(body, guards, span, |cond| scope.rename(cond))?;
    let mut body = scope.wrap(body);
    body.push(Stmt::Return {
        value: Expr {
            kind: ExprKind::IntLit(0),
            span,
        },
        span,
    });
    Ok(Item::Fn(FnItem {
        name: Ident { name: symbol, span },
        type_params: Vec::new(),
        params: Vec::new(),
        ret: TypeAnn {
            kind: TypeRef::Builtin(TypeWord::Int),
            span,
        },
        body: Block { stmts: body, span },
        span,
        receiver: Receiver::Free,
        owner: None,
        script: false,
        proto: false,
        test_attribute: None,
    }))
}

/// 隐藏求值函数的**源形状**：`fn <prefix><n>() Str { return (<expr>).clone() }`。
///
/// 这是普通 Auto 源，交给唯一 verify；本函数不改判据、不建第二套检查。
pub(crate) fn hidden_fn(name: &str, expr: &Expr, span: Span, display: bool) -> FnItem {
    // PLAN-105 T-02（U03）：与组件面同律——int 文本叶走 `TextDisplay`，
    // 其余仍 `.clone()`（见 `age_component::hidden_fn` 注）。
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

/// PLAN-981：把场景里的 `Tick` 解析成**作者实际声明**的生命周期消息拼写。
///
/// 979 的组件场景把 `Life.Tick` 建模为保留消息 `Tick`（"运行身份归 981"）——
/// 本条就是那个运行身份：包面接受 `Tick` 与 `Life.Tick` 两种拼写，并归一到本
/// node 真正声明的那一个；两者都没声明才保持原样交给共享检查具名拒绝。
pub(crate) fn resolve_tick_spelling(
    scenario: &crate::source::age_component::ComponentScenario,
    node: &ComponentNode,
) -> crate::source::age_component::ComponentScenario {
    use crate::source::age_component::{ComponentScenario, ScenarioOp};
    let declared = node
        .handlers
        .iter()
        .find(|h| h.msg == "Life.Tick")
        .or_else(|| node.handlers.iter().find(|h| h.msg == "Tick"))
        .map(|h| h.msg.clone());
    let Some(declared) = declared else {
        return scenario.clone();
    };
    let ops = scenario
        .ops
        .iter()
        .map(|op| match op {
            ScenarioOp::Tick { instance } => ScenarioOp::Send {
                instance: *instance,
                msg: declared.clone(),
            },
            // PLAN-981 B-W1：组件限定的 Tick 同样归一到目标组件的生命周期
            // 拼写（`ForNode{Tick}` → `ForNode{Send}`，限定制保留）。
            ScenarioOp::ForNode { node, op: inner } => ScenarioOp::ForNode {
                node: *node,
                op: Box::new(match inner.as_ref() {
                    ScenarioOp::Tick { instance } => ScenarioOp::Send {
                        instance: *instance,
                        msg: declared.clone(),
                    },
                    other => other.clone(),
                }),
            },
            other => other.clone(),
        })
        .collect();
    ComponentScenario {
        instances: scenario.instances,
        ops,
    }
}

/// PLAN-981（轮 46，IF-981-ORIGINAL）：一条**已解析**的场景资源引用。
///
/// 场景属性里的 `material: tint` / `tint: resources.red_alpha` 在 CPU 值面只剩
/// 末段符号（`"tint"` / `"red_alpha"`），丢失了"它指向**哪个**声明"这一事实。
/// 本类型承载检查器的结论；`spelling` 保留作者原拼写（含限定词）。
#[derive(Clone, Debug)]
pub struct AgeResolvedResourceRef {
    /// 场景行实例名（`red_disc`）。
    pub row: String,
    /// 属性名（`material` / `tint` / `model`）。
    pub attr: String,
    /// 作者拼写（`resources.red_alpha` / `tint`）。
    pub spelling: String,
    /// 解析结果。
    pub target: AgeResourceTarget,
    /// 引用处 span（与 `AgeSceneRow.span` 同坐标）。
    pub span: Span,
}

/// 一个场景资源引用的解析目标。
#[derive(Clone, Debug, PartialEq)]
pub enum AgeResourceTarget {
    /// 本 node 的 typed 参数（`node Disc(..., tint: Material2D)`）。
    ///
    /// 实际值由实例化处的实参决定：消费者要沿着"定义行参数 → 实例行同名实参"
    /// 这一层关系取值，而不是把参数名当资源名去找。
    Param { name: String, port: String },
    /// 模块级具名资源（`let red_alpha = material2d.color(...)`）。
    Resource {
        /// 声明模块的全键（`pkg::mod`，与 `AgeResource.module` 同一身份）。
        module: String,
        name: String,
        /// 该资源的端口类型（`Material2D` / `Mesh2D` / `Model3D`）。
        port: String,
    },
}

/// PLAN-981（IF-981-REF）：一条**已解析**的节点实例引用。
#[derive(Clone, Debug)]
pub struct AgeResolvedRef {
    /// 作者写的类型拼写。
    pub ty_spelling: String,
    /// 解析到的模块键（`pkg::mod`）。
    pub module: String,
    /// 该模块里 node 的源名。
    pub node: String,
    /// 实例名。
    pub name: String,
    /// 引用处原 span（原模块内）。
    pub span: Span,
}

/// PLAN-981（IF-981-REF）：实例引用解析失败的具名原因。
///
/// 失败必须**互斥可辨**（979 V-10 要求"是引用/可见性诊断而非偶然类型错"）：
/// 名字不存在、存在但没有导入（不可见）、**不是 node**（声明了但不是 AGE 节点），
/// 以及同名 node 出现在多个模块且本模块一个都没导入（歧义，必须显式选一个）。
fn ref_failure_code(kind: &RefFailure) -> &'static str {
    match kind {
        RefFailure::Undeclared => "source.age.ref-undeclared",
        RefFailure::Invisible => "source.age.ref-invisible",
        RefFailure::NotANode => "source.age.ref-not-a-node",
        RefFailure::Ambiguous => "source.age.ref-ambiguous",
    }
}

#[derive(Clone, Copy, Debug)]
enum RefFailure {
    /// 本模块与已导入符号里都没有这个名字。
    Undeclared,
    /// 名字存在，但声明在别的模块且本模块没有导入它。
    Invisible,
    /// 名字是有可见性的类型，但它不是 AGE node 声明。
    NotANode,
    /// 名字在**多个**模块里都是 node，而本模块一个都没导入——必须显式选一个。
    Ambiguous,
}

/// Resolve widget tags and lower their arguments in the declaring modules.
pub(crate) fn bind_widget_packages(
    components: &[super::packages::PackagedAgeComponent],
    units: &mut std::collections::BTreeMap<String, super::packages::PackageSyntax>,
    entry: &str,
    scenario: &super::age_component::ComponentScenario,
    sites: &WidgetSiteTargets,
    available_packages: &std::collections::BTreeSet<&str>,
    skip_static_views: bool,
) -> Result<AgeWidgetRefs, super::packages::PackageDiagnostic> {
    use std::collections::{BTreeMap, BTreeSet};

    let mut resolved: AgeWidgetRefs = BTreeMap::new();
    let mut signatures = BTreeSet::new();
    walk_widget_sites(
        components,
        available_packages,
        scenario.instances.max(1),
        sites,
        |site, target| {
            let properties = site.bind(target, units, &mut signatures, skip_static_views)?;
            let events = site.bind_events(target)?;
            resolved
                .entry((
                    site.component.module.clone(),
                    site.component.node.name.name.clone(),
                ))
                .or_default()
                .push(AgeWidgetRef {
                    module: target.module.clone(),
                    node: target.node.name.name.clone(),
                    authored_node: target.node.authored_name.clone(),
                    span: site.element.span,
                    properties,
                    events,
                });
            Ok(())
        },
    )?;
    for ((module, _), refs) in &resolved {
        // A bound child parameter supplies the context for its value
        // (for instance, copying an owned text field out of a row view).
        // The untyped view-expression check at that same site is redundant.
        let checked_spans: BTreeSet<_> = refs
            .iter()
            .flat_map(|widget| &widget.properties)
            .filter_map(|prop| match prop {
                AgeWidgetProperty::ScopedValue { span, .. } => Some((span.start, span.end)),
                _ => None,
            })
            .collect();
        let view_prefix = format!("{AGE_PACKAGE_HIDDEN_PREFIX}val_");
        if !checked_spans.is_empty() {
            units.get_mut(module).expect("parent module was parsed")
                .program.items.retain(|item| !matches!(item, Item::Fn(function)
                    if (function.name.name.starts_with(&view_prefix) || function.name.name.starts_with(&format!("{AGE_PACKAGE_HIDDEN_PREFIX}view_")))
                        && checked_spans.contains(&(function.span.start, function.span.end))));
        }
    }
    if !skip_static_views {
        live_view::add_widget_views(components, units, &resolved, entry, scenario)?;
    }
    Ok(resolved)
}

pub(crate) type WidgetSiteTargets = std::collections::BTreeMap<(String, usize), usize>;

fn walk_widget_sites(
    components: &[PackagedAgeComponent],
    available_packages: &std::collections::BTreeSet<&str>,
    instances: usize,
    sites: &WidgetSiteTargets,
    mut visit: impl FnMut(
        WidgetArgumentSite<'_>,
        &PackagedAgeComponent,
    ) -> Result<(), super::packages::PackageDiagnostic>,
) -> Result<(), super::packages::PackageDiagnostic> {
    use super::age_component::{ComponentEntryValue, ComponentViewItem};
    use std::collections::{BTreeMap, BTreeSet};

    let mut supplied = BTreeMap::<&str, Vec<_>>::new();
    for component in components {
        let (package, _) = component.module.split_once("::").expect("bound module key");
        supplied.entry(package).or_default().push(component);
    }
    let imported: BTreeSet<_> = components
        .iter()
        .flat_map(|component| &component.node.package_imports)
        .map(|import| import.package.name.as_str())
        .collect();
    for (node_index, component) in components.iter().enumerate() {
        let node = &component.node;
        let failure = |diagnostic| super::packages::PackageDiagnostic {
            module: component.module.clone(),
            function: None,
            diagnostic,
        };
        let (own_package, _) = component.module.split_once("::").expect("bound module key");
        let has_widget_scope = !node.package_imports.is_empty() || imported.contains(own_package);

        let mut directories = BTreeMap::new();
        for declaration in &node.package_imports {
            let name = declaration.package.name.as_str();
            let directory = declaration.directory.as_str();
            if directory.is_empty() {
                return Err(failure(text_diag(
                    "source.age.component-package-unresolved",
                    format!("widget `{}` requires project component package `{name}` from {directory:?}", node.name.name),
                    declaration.span,
                )));
            }
            if directories
                .insert(name, directory)
                .is_some_and(|earlier| earlier != directory)
            {
                return Err(failure(text_diag(
                    "source.age.component-package-ambiguous",
                    format!(
                        "widget `{}` declares different directories for package `{name}`",
                        node.name.name
                    ),
                    declaration.span,
                )));
            }
        }
        let mut package_tiers: Vec<&str> = vec![own_package];
        for declaration in node.package_imports.iter().rev() {
            let name = declaration.package.name.as_str();
            if !package_tiers.contains(&name) {
                package_tiers.push(name);
            }
        }
        let visible_widgets = |pkg_name: &str| {
            supplied
                .get(pkg_name)
                .into_iter()
                .flatten()
                .filter(|target| {
                    target.node.legacy_widget || target.node.public || target.module == component.module
                })
        };
        let widgets: Vec<_> = package_tiers
            .iter()
            .flat_map(|name| visible_widgets(name))
            .collect();
        let mut use_index = 0;
        let mut work: Vec<_> = node
            .view
            .named_trees
            .iter()
            .rev()
            .flat_map(|(_, items)| items.iter().rev().map(|item| (item, Vec::new())))
            .collect();
        work.extend(node.view.tree.iter().rev().map(|item| (item, Vec::new())));
        while let Some((item, loops)) = work.pop() {
            match item {
                ComponentViewItem::Element(element) => {
                    let named = element
                        .tag
                        .starts_with(|letter: char| letter.is_ascii_uppercase());
                    let children = element.items.iter().rev();
                    let imported_widget = component.module_imports.iter().find_map(|import| {
                        if import.bound_name() != element.tag {
                            return None;
                        }
                        let (pkg, module, name): (&str, String, &str) = match import.path.as_slice()
                        {
                            [module, name] => (own_package, module.clone(), name.as_str()),
                            [pkg, rest @ .., name] if !rest.is_empty() => {
                                (pkg.as_str(), rest.join("."), name.as_str())
                            }
                            _ => return None,
                        };
                        supplied.get(pkg)?.iter().copied().find(|target| {
                            target
                                .module
                                .split_once("::")
                                .is_some_and(|(_, id)| id == module)
                                && target.node.authored_name == name
                                && (target.node.legacy_widget || target.node.public)
                        })
                    });
                    if imported_widget.is_none()
                        && (!has_widget_scope || (!named && !element.tag.contains(['-', '_'])))
                    {
                        work.extend(children.map(|item| (item, loops.clone())));
                        continue;
                    }
                    let specialized = sites
                        .get(&(component.module.clone(), element.span.start))
                        .map(|&index| &components[index]);
                    let matches_vec: Vec<_> = if let Some(selected) = specialized {
                        if widgets.iter().any(|target| {
                            selected.module == target.module
                                && selected.node.name.name == target.node.name.name
                        }) || imported_widget.is_some()
                        {
                            vec![selected]
                        } else {
                            Vec::new()
                        }
                    } else if let Some(selected) = imported_widget {
                        vec![selected]
                    } else {
                        let mut tier_matches = Vec::new();
                        for pkg_name in &package_tiers {
                            let found: Vec<_> = visible_widgets(pkg_name)
                                .copied()
                                .filter(|target| widget_tag_matches(&element.tag, &target.node.name.name))
                                .collect();
                            if !found.is_empty() {
                                tier_matches = found;
                                break;
                            }
                        }
                        tier_matches
                    };
                    let mut matching = matches_vec.into_iter();
                    let Some(target) = matching.next() else {
                        if let Some(import) = node.package_imports.iter().find(|import| {
                            !available_packages.contains(import.package.name.as_str())
                        }) {
                            return Err(failure(text_diag(
                                "source.age.component-package-unresolved",
                                format!(
                                    "missing project component package `{}` from {:?} while resolving `{}`",
                                    import.package.name, import.directory, element.tag
                                ),
                                import.span,
                            )));
                        }
                        if !named {
                            work.extend(children.map(|item| (item, loops.clone())));
                            continue;
                        }
                        return Err(failure(text_diag(
                            "source.age.widget-unresolved",
                            format!(
                                "widget `{}` is absent from the declared component packages",
                                element.tag
                            ),
                            element.span,
                        )));
                    };
                    if let Some(other) = matching.next() {
                        return Err(failure(text_diag(
                            "source.age.widget-ambiguous",
                            format!(
                                "widget `{}` is declared in `{}` and `{}`",
                                element.tag, target.module, other.module
                            ),
                            element.span,
                        )));
                    }
                    work.extend(
                        children
                            .filter(|item| {
                                !matches!(item, ComponentViewItem::Entry(entry)
                            if matches!(entry.value, ComponentEntryValue::ChildEvent(_)))
                            })
                            .map(|item| (item, loops.clone())),
                    );
                    visit(
                        WidgetArgumentSite {
                            component,
                            node_index,
                            use_index,
                            element,
                            loops: &loops,
                            instances,
                        },
                        target,
                    )?;
                    use_index += 1;
                }
                ComponentViewItem::For(iteration) => {
                    let mut loops = loops;
                    loops.push(iteration);
                    work.extend(
                        iteration
                            .items
                            .iter()
                            .rev()
                            .map(|item| (item, loops.clone())),
                    );
                }
                ComponentViewItem::Cond(branch) => {
                    work.extend(
                        branch
                            .else_items
                            .iter()
                            .rev()
                            .map(|item| (item, loops.clone())),
                    );
                    work.extend(
                        branch
                            .then_items
                            .iter()
                            .rev()
                            .map(|item| (item, loops.clone())),
                    );
                }
                ComponentViewItem::Entry(entry)
                    if matches!(entry.value, ComponentEntryValue::ChildEvent(_)) =>
                {
                    return Err(failure(text_diag(
                        "source.age.child-event-site",
                        "`$event` requires an event binding on a declared child widget",
                        entry.span,
                    )));
                }
                ComponentViewItem::Text(_) | ComponentViewItem::Entry(_) => {}
            }
        }
    }
    Ok(())
}

fn fold_widget_tag(tag: &str) -> String {
    tag.chars()
        .filter(|ch| !matches!(ch, '-' | '_'))
        .collect::<String>()
        .to_lowercase()
}

/// Match the authored tag and declared name of a package widget.
pub fn widget_tag_matches(tag: &str, name: &str) -> bool {
    tag == name || (tag.contains(['-', '_']) && fold_widget_tag(tag) == fold_widget_tag(name))
}

fn widget_prop_name(kind: &str, widget: &str, property: &str) -> String {
    format!(
        "{AGE_PACKAGE_HIDDEN_PREFIX}prop_{kind}_{}_{widget}_{property}",
        widget.len()
    )
}

pub(crate) fn legacy_widget_default_list_element(value: &Expr) -> Option<TypeWord> {
    let ExprKind::ArrayLit(items) = &value.kind else {
        return None;
    };
    if items
        .iter()
        .all(|item| matches!(item.kind, ExprKind::StrLit(_)))
    {
        // Keep the established text element type for an empty legacy default.
        return Some(TypeWord::StrOwned);
    }
    items
        .iter()
        .all(|item| matches!(item.kind, ExprKind::IntLit(_)))
        .then_some(TypeWord::I32)
}

pub(crate) fn widget_prop_type(param: &super::age_component::ComponentParam) -> Option<TypeAnn> {
    if let Some(ann) = &param.collection_type {
        return (is_bare_list_annotation(ann) || list_element(ann).is_some()).then(|| ann.clone());
    }
    // An authored homogeneous scalar default establishes the legacy List shape.
    let span = param.ty_span;
    let kind = if param.ty == "List" {
        // PLAN-1151：没有默认值的 `List` 值参数与空默认 `= []` 同形——裸 `List`
        // （元素 `Dyn`）。此前无默认即判「无类型」，参数不生成输入形参，handler
        // 里的 `.data` 读无从改写，留下 `self` 落到共享 verify（画廊图表组件的
        // `widget AreaChart (data: List, …)`）。
        let empty_or_absent = match &param.default {
            None => true,
            Some(Expr {
                kind: ExprKind::ArrayLit(items),
                ..
            }) => items.is_empty(),
            _ => false,
        };
        if empty_or_absent {
            TypeRef::Record(Ident {
                name: "List".into(),
                span,
            })
        } else {
            let element = legacy_widget_default_list_element(param.default.as_ref()?)?;
            TypeRef::Generic {
                name: Ident {
                    name: "List".into(),
                    span,
                },
                args: vec![TypeAnn {
                    kind: TypeRef::Builtin(element),
                    span,
                }],
            }
        }
    } else {
        TypeRef::Builtin(super::age_component::payload_type(&param.ty)?)
    };
    Some(TypeAnn { kind, span })
}

pub(crate) fn widget_value_params(node: &ComponentNode) -> &[super::age_component::ComponentParam] {
    if node.legacy_widget {
        &node.params
    } else {
        &[]
    }
}

pub(crate) fn widget_input_name(property: &str) -> String {
    format!("{AGE_PACKAGE_HIDDEN_PREFIX}input_{property}")
}

pub(crate) fn widget_input_params(node: &ComponentNode) -> Vec<super::ast::Param> {
    widget_value_params(node)
        .iter()
        .filter_map(|property| {
            let ty = widget_prop_type(property)?;
            let span = property.ty_span;
            Some(super::ast::Param {
                name: Ident {
                    name: widget_input_name(&property.name),
                    span,
                },
                mode: if ty.kind == TypeRef::Builtin(TypeWord::StrOwned) {
                    super::ast::ParamMode::Move
                } else {
                    super::ast::ParamMode::Default
                },
                ty,
                default: None,
                span,
            })
        })
        .collect()
}

struct WidgetArgumentSite<'a> {
    component: &'a PackagedAgeComponent,
    node_index: usize,
    use_index: usize,
    element: &'a super::age_component::ComponentViewElement,
    loops: &'a [&'a ComponentViewFor],
    instances: usize,
}

fn legacy_widget_event<'a>(node: &ComponentNode, property: &'a str) -> Option<&'a str> {
    let event = property.strip_prefix("on_")?;
    (node.legacy_widget
        && node
            .params
            .iter()
            .any(|param| param.name == property && param.ty == "msg")
        && !node.handlers.iter().any(|handler| {
            handler
                .channel_calls
                .iter()
                .any(|call| call.channel == property)
        })
        && node
            .messages
            .iter()
            .any(|msg| msg.outbound && msg.name == event))
    .then_some(event)
}

impl WidgetArgumentSite<'_> {
    fn bind_events(
        &self,
        child: &PackagedAgeComponent,
    ) -> Result<Vec<AgeWidgetEvent>, super::packages::PackageDiagnostic> {
        use super::age_component::{payload_type, ComponentEntryValue, ComponentViewItem};
        let mut events = Vec::<AgeWidgetEvent>::new();
        for item in &self.element.items {
            let ComponentViewItem::Entry(entry) = item else {
                continue;
            };
            let event_name = legacy_widget_event(&child.node, &entry.key)
                .or_else(|| entry.key.strip_prefix("on"));
            let event = event_name.and_then(|name| {
                child
                    .node
                    .messages
                    .iter()
                    .find(|message| message.outbound && message.name == name)
            });
            let (target, implicit) = match &entry.value {
                ComponentEntryValue::ChildEvent(target) => (target, false),
                // The authoring Widget face uses `onEvent: .ParentMessage`
                // to forward the child payload. Resolve this only at a known
                // child whose matching outbound message is declared.
                ComponentEntryValue::Expr(Expr {
                    kind: ExprKind::Field { base, name },
                    ..
                }) if self.component.node.legacy_widget
                    && event.is_some()
                    && !child
                        .node
                        .params
                        .iter()
                        .any(|param| param.name == entry.key)
                    && matches!(&base.kind, ExprKind::Var(id) if id.name == "self") =>
                {
                    (name, true)
                }
                _ => continue,
            };
            let error = |code, message| super::packages::PackageDiagnostic {
                module: self.component.module.clone(),
                function: None,
                diagnostic: text_diag(code, message, entry.span),
            };
            let Some(event) = event else {
                return Err(error(
                    "source.age.child-event-unknown",
                    format!(
                        "widget `{}` has no declared outbound event for `{}`",
                        child.node.name.name, entry.key,
                    ),
                ));
            };
            let same_key = |item: &&ComponentViewItem| matches!(item, ComponentViewItem::Entry(other) if other.key == entry.key);
            if events.iter().any(|bound| bound.name == event.name)
                || self.element.items.iter().filter(same_key).nth(1).is_some()
            {
                return Err(error(
                    "source.age.child-event-duplicate",
                    format!(
                        "widget `{}` binds event `{}` more than once",
                        child.node.name.name, event.name,
                    ),
                ));
            }
            let Some(parent) = self
                .component
                .node
                .messages
                .iter()
                .find(|message| message.name == target.name)
            else {
                return Err(error(
                    "source.age.child-event-target",
                    format!(
                        "event `{}` targets undeclared parent message `{}`",
                        event.name, target.name,
                    ),
                ));
            };
            let same_payload = match (event.payload.as_slice(), parent.payload.as_slice()) {
                ([], []) => implicit,
                ([source], [target]) => {
                    payload_type(source).is_some_and(|ty| Some(ty) == payload_type(target))
                }
                _ => false,
            };
            if !same_payload {
                let requirement = if implicit {
                    "must both be unit messages or carry the same scalar payload"
                } else {
                    "must carry the same scalar payload"
                };
                return Err(error(
                    "source.age.child-event-payload",
                    format!(
                        "event `{}` ({}) and parent message `{}` ({}) {requirement}",
                        event.name,
                        event.payload.join(", "),
                        parent.name,
                        parent.payload.join(", "),
                    ),
                ));
            }
            events.push(AgeWidgetEvent {
                name: event.name.clone(),
                target: parent.name.clone(),
            });
        }
        Ok(events)
    }

    fn bind(
        &self,
        target: &PackagedAgeComponent,
        units: &mut std::collections::BTreeMap<String, super::packages::PackageSyntax>,
        signatures: &mut std::collections::BTreeSet<(String, String)>,
        skip_static_views: bool,
    ) -> Result<Vec<AgeWidgetProperty>, super::packages::PackageDiagnostic> {
        use super::age_component::{ComponentEntryValue, ComponentViewItem};

        let mut props = Vec::new();
        let parent = &self.component.module;
        let child = &target.module;
        let widget = &target.node.name.name;
        let error = |code, message, span| super::packages::PackageDiagnostic {
            module: parent.clone(),
            function: None,
            diagnostic: text_diag(code, message, span),
        };
        for (index, param) in target.node.params.iter().enumerate() {
            let mut args = self.element.items.iter().filter_map(|item| match item {
                ComponentViewItem::Entry(entry) if entry.key == param.name => Some(entry),
                _ => None,
            });
            let arg = args.next();
            if let Some(duplicate) = args.next() {
                return Err(error(
                    "source.age.widget-prop-duplicate",
                    format!("widget `{widget}` receives property `{}` twice", param.name),
                    duplicate.span,
                ));
            }
            // A legacy `on_<event>: msg` mirrors a declared outbound event.
            // A payload-forwarding binding is consumed by bind_events, and an
            // unsubscribed event requires no value in the child's model.
            if legacy_widget_event(&target.node, &param.name).is_some()
                && arg.is_none_or(|entry| matches!(entry.value, ComponentEntryValue::ChildEvent(_)))
            {
                continue;
            }
            // PLAN-1156 (029): `records: if .win_view { .store.records } else { .gal_records }`.
            // A conditional property keeps its branch structure; the evaluator
            // returns from each arm through the checked statement path.
            let conditional = arg.and_then(|entry| conditional_entry_expr(&entry.value));
            let provided = match arg {
                Some(entry) => match (&entry.value, conditional.as_ref()) {
                    (_, Some(value)) => Some(value),
                    (ComponentEntryValue::Expr(value), None) => Some(value),
                    _ => {
                        return Err(error(
                            "source.age.widget-prop-value",
                            format!(
                                "widget property `{}` requires a value expression",
                                param.name
                            ),
                            entry.span,
                        ))
                    }
                },
                None if param.default.is_some() => None,
                None => {
                    return Err(error(
                        "source.age.widget-prop-required",
                        format!("widget `{widget}` requires property `{}`", param.name),
                        self.element.span,
                    ))
                }
            };
            if param.ty == "msg" {
                let value = provided.expect("msg has no default");
                let ExprKind::Field { base, name } = &value.kind else {
                    return Err(error(
                        "source.age.widget-prop-message",
                        format!(
                            "widget channel `{}` requires a declared parent message",
                            param.name
                        ),
                        value.span,
                    ));
                };
                let variant = self
                    .component
                    .node
                    .messages
                    .iter()
                    .find(|m| {
                        m.name == name.name
                            && matches!(&base.kind, ExprKind::Var(id) if id.name == "self")
                    })
                    .ok_or_else(|| {
                        error(
                            "source.age.widget-prop-message",
                            format!(
                                "widget channel `{}` requires a declared parent message",
                                param.name
                            ),
                            value.span,
                        )
                    })?;
                if !variant.payload.is_empty()
                    && target.node.handlers.iter().any(|handler| {
                        widget_runtime::unit_callback(&target.node, handler)
                            == Some(param.name.as_str())
                    })
                {
                    return Err(error(
                        "source.age.widget-prop-message",
                        format!("widget channel `{}` forwards without a payload", param.name),
                        value.span,
                    ));
                }
                if let Some(handler) = target.node.handlers.iter().find(|handler| {
                    widget_runtime::passthrough_callback(&target.node, handler)
                        == Some(param.name.as_str())
                        && handler.params.len() != variant.payload.len()
                }) {
                    return Err(error(
                        "source.age.widget-prop-message",
                        format!(
                            "widget channel `{}` forwards {} argument(s) to parent message `{}` expecting {}",
                            param.name,
                            handler.params.len(),
                            variant.name,
                            variant.payload.len()
                        ),
                        value.span,
                    ));
                }
                props.push(AgeWidgetProperty::Message {
                    name: param.name.clone(),
                    target: variant.name.clone(),
                    payload: variant.payload.clone(),
                });
                continue;
            }
            let Some(ty) = widget_prop_type(param) else {
                return Err(super::packages::PackageDiagnostic {
                    module: child.clone(),
                    function: None,
                    diagnostic: text_diag(
                        "source.age.widget-prop-type",
                        format!(
                            "widget property `{}` requires a scalar or explicit List<T> type",
                            param.name
                        ),
                        param.ty_span,
                    ),
                });
            };
            let sig = widget_prop_name("type", widget, &param.name);
            let default_name = widget_prop_name("default", widget, &param.name);
            if signatures.insert((child.clone(), sig.clone())) {
                let items = &mut units
                    .get_mut(child)
                    .expect("widget module was parsed")
                    .program
                    .items;
                items.push(widget_prop_signature(sig, ty.clone()));
                if let Some(value) = &param.default {
                    let default =
                        widget_prop_evaluator(default_name.clone(), value.clone(), &ty, true);
                    items.push(Item::Fn(default));
                }
            }

            let Some(expr) = provided else {
                props.push(AgeWidgetProperty::Value {
                    name: param.name.clone(),
                    module: child.clone(),
                    evaluators: vec![default_name; self.instances],
                    authored_default: true,
                    runtime_evaluator: None,
                });
                continue;
            };
            let base = format!(
                "{AGE_PACKAGE_HIDDEN_PREFIX}prop_value_{}_{}_{index}",
                self.node_index, self.use_index,
            );
            let translate = |mut ds: Vec<Diagnostic>| super::packages::PackageDiagnostic {
                module: parent.clone(),
                function: None,
                diagnostic: ds.remove(0),
            };
            // PLAN-1190 (W2 026, DataTableView `PaginationControl(pageSizes:
            // .pageSizes)` inside `for epoch in .bindings`): a NON-loop-
            // dependent plain value keeps the hoisted `Value` form. A
            // conditional stays on the loop-scoped path below so the named
            // "no loop-scoped tail" rejection is preserved (PLAN-1156 ③).
            let plain_value_in_loop = !matches!(expr.kind, ExprKind::If { .. });
            let uses_loop = !self.loops.is_empty()
                && (view_expr_uses_loop(expr, self.loops) || !plain_value_in_loop);
            let prop_loops: &[_] = if uses_loop { self.loops } else { &[] };
            let make_value = |symbol: String,
                              instance: usize|
             -> Result<_, super::packages::PackageDiagnostic> {
                let scope = ViewScope::new(
                    &symbol,
                    &self.component.node,
                    self.node_index,
                    instance,
                    prop_loops,
                )
                .map_err(translate)?;
                let value = if is_model_record_list(&ty, expr) {
                    expr.clone()
                } else {
                    // PLAN-1153（026）：裸字段与嵌在调用里的 view-data 读都按字面量内联。
                    let inlined = inline_view_data_reads(&self.component.node, expr);
                    scope
                        .rename(inlined.as_ref().unwrap_or(expr))
                        .map_err(translate)?
                };
                let mut function = widget_prop_evaluator(symbol, value, &ty, false);
                function.params = widget_input_params(&self.component.node);
                Ok((function, scope))
            };
            let items = &mut units
                .get_mut(parent)
                .expect("parent module was parsed")
                .program
                .items;
            if !uses_loop {
                if skip_static_views && !self.component.node.fields.is_empty() {
                    props.push(AgeWidgetProperty::Value {
                        name: param.name.clone(),
                        module: parent.clone(),
                        evaluators: vec![format!("{base}_0")],
                        authored_default: false,
                        runtime_evaluator: None,
                    });
                } else {
                    let mut evaluators = Vec::new();
                    for instance in 0..self.instances {
                        let symbol = format!("{base}_{instance}");
                        let (function, _) = make_value(symbol.clone(), instance)?;
                        items.push(Item::Fn(function));
                        evaluators.push(symbol);
                    }
                    props.push(AgeWidgetProperty::Value {
                        name: param.name.clone(),
                        module: parent.clone(),
                        evaluators,
                        authored_default: false,
                        runtime_evaluator: None,
                    });
                }
            } else {
                // The loop form turns the evaluator's tail into a loop-scoped
                // expression; a conditional evaluator has no single tail value.
                if matches!(expr.kind, ExprKind::If { .. }) {
                    return Err(error(
                        "source.age.widget-prop-value",
                        format!(
                            "widget property `{}` cannot take a conditional value inside a `for` loop",
                            param.name
                        ),
                        expr.span,
                    ));
                }
                let span = expr.span;
                if !skip_static_views {
                    let (mut function, scope) = make_value(base.clone(), 0)?;
                    let Some(Stmt::Return { value, .. }) = function.body.stmts.pop() else {
                        unreachable!("widget property evaluator must return its value");
                    };
                    function.body.stmts.push(Stmt::ExprStmt { value, span });
                    function.body.stmts = scope.wrap(std::mem::take(&mut function.body.stmts));
                    function.body.stmts.push(Stmt::Return {
                        value: Expr {
                            kind: ExprKind::IntLit(0),
                            span,
                        },
                        span,
                    });
                    function.ret = TypeAnn {
                        kind: TypeRef::Builtin(TypeWord::Int),
                        span,
                    };
                    items.push(Item::Fn(function));
                }
                props.push(AgeWidgetProperty::ScopedValue {
                    name: param.name.clone(),
                    checker: base,
                    span,
                });
            }
        }
        Ok(props)
    }
}

/// PLAN-1156 (029): a conditional view value (`if <cond> { <then> } else { <else> }`,
/// with any `else if` chain) as the expression form the property evaluators take.
/// Every arm carries an `else`, so the value is total.
pub(crate) fn conditional_entry_expr(
    value: &super::age_component::ComponentEntryValue,
) -> Option<Expr> {
    let super::age_component::ComponentEntryValue::If {
        cond,
        then_value,
        else_chain,
        else_value,
    } = value
    else {
        return None;
    };
    let span = cond.span.join(else_value.span);
    Some(Expr {
        span,
        kind: ExprKind::If {
            cond: Box::new(cond.clone()),
            then: Box::new(then_value.clone()),
            else_chain: else_chain
                .iter()
                .map(|(c, v)| (c.clone(), Box::new(v.clone())))
                .collect(),
            els: Some(Box::new(else_value.clone())),
            span,
        },
    })
}

fn widget_prop_signature(name: String, ty: TypeAnn) -> Item {
    let span = ty.span;
    let value = Expr {
        kind: ExprKind::IntLit(0),
        span,
    };
    let Item::Fn(mut function) = computed_fn(name, value) else {
        unreachable!()
    };
    function.ret = TypeAnn {
        kind: TypeRef::Builtin(TypeWord::Int),
        span,
    };
    function.params.push(super::ast::Param {
        name: Ident {
            name: "__age_value".into(),
            span,
        },
        mode: if ty.kind == TypeRef::Builtin(TypeWord::StrOwned) {
            super::ast::ParamMode::Move
        } else {
            super::ast::ParamMode::Default
        },
        ty,
        default: None,
        span,
    });
    Item::Fn(function)
}

fn widget_prop_evaluator(name: String, mut value: Expr, ty: &TypeAnn, default: bool) -> FnItem {
    let span = value.span;
    // A conditional value returns from every arm: the statement-branch path
    // keeps each arm in return inference (the expression form is not lowered).
    if let ExprKind::If { els: Some(_), .. } = value.kind {
        let ExprKind::If {
            cond,
            then,
            else_chain,
            els: Some(els),
            ..
        } = std::mem::replace(&mut value.kind, ExprKind::IntLit(0))
        else {
            unreachable!("checked by the guard above")
        };
        let owned = ty.kind == TypeRef::Builtin(TypeWord::StrOwned);
        // An arm that is itself conditional (an `else if` spelled as a nested
        // `if`) returns through its own branches: the expression form of `if`
        // is not lowered, so every arm ends in a plain `return`.
        let owned_wrap = |mut value: Expr| {
            if owned {
                let span = value.span;
                value = Expr {
                    span,
                    kind: ExprKind::Method {
                        recv: Box::new(value),
                        name: Ident {
                            name: "clone".into(),
                            span,
                        },
                        args: Vec::new(),
                    },
                };
            }
            value
        };
        fn wrap_returns(stmts: Vec<Stmt>, owned_wrap: &dyn Fn(Expr) -> Expr) -> Vec<Stmt> {
            let mut out = Vec::with_capacity(stmts.len());
            for mut stmt in stmts {
                let blank = |value: &Expr| Expr {
                    span: value.span,
                    kind: ExprKind::IntLit(0),
                };
                match &mut stmt {
                    Stmt::Return { value, .. } => {
                        let taken = std::mem::replace(value, blank(value));
                        *value = owned_wrap(taken);
                    }
                    Stmt::If { then, els, .. } => {
                        let inner = std::mem::take(&mut then.stmts);
                        then.stmts = wrap_returns(inner, owned_wrap);
                        if let Some(els) = els {
                            let inner = std::mem::take(&mut els.stmts);
                            els.stmts = wrap_returns(inner, owned_wrap);
                        }
                    }
                    _ => {}
                }
                out.push(stmt);
            }
            out
        }
        let arm = |mut arm: Expr| -> Vec<Stmt> {
            let span = arm.span;
            let kind = std::mem::replace(&mut arm.kind, ExprKind::IntLit(0));
            let stmts = match kind {
                ExprKind::If { els: Some(_), .. } => {
                    let mut block = computed_return(Expr { kind, span });
                    std::mem::take(&mut block.stmts)
                }
                kind => {
                    arm.kind = kind;
                    vec![Stmt::Return { value: arm, span }]
                }
            };
            wrap_returns(stmts, &owned_wrap)
        };
        let mut otherwise = Block {
            stmts: arm(*els),
            span,
        };
        for (chain_cond, chain_value) in else_chain.into_iter().rev() {
            let span = chain_cond.span.join(otherwise.span);
            otherwise = Block {
                stmts: vec![Stmt::If {
                    cond: chain_cond,
                    then: Block {
                        stmts: arm(*chain_value),
                        span,
                    },
                    els: Some(otherwise),
                    span,
                }],
                span,
            };
        }
        let Item::Fn(mut function) = computed_fn(
            name,
            Expr {
                kind: ExprKind::IntLit(0),
                span,
            },
        ) else {
            unreachable!()
        };
        function.body = Block {
            stmts: vec![Stmt::If {
                cond: *cond,
                then: Block {
                    stmts: arm(*then),
                    span,
                },
                els: Some(otherwise),
                span,
            }],
            span,
        };
        if default {
            function.ret = TypeAnn {
                kind: ty.kind.clone(),
                span,
            };
        }
        return function;
    }
    if ty.kind == TypeRef::Builtin(TypeWord::StrOwned) {
        value = Expr {
            span,
            kind: ExprKind::Method {
                recv: Box::new(value),
                name: Ident {
                    name: "clone".into(),
                    span,
                },
                args: Vec::new(),
            },
        };
    }
    let local = Ident {
        name: WIDGET_PROPERTY_VALUE.into(),
        span,
    };
    let returned = Expr {
        kind: ExprKind::Var(local.clone()),
        span,
    };
    let Item::Fn(mut function) = computed_fn(name, returned) else {
        unreachable!()
    };
    // A default lives in the declaration's module. The caller's type is
    // filled in after both modules' names have been bound.
    let annotation = default.then(|| TypeAnn {
        kind: ty.kind.clone(),
        span,
    });
    if let Some(ty) = &annotation {
        function.ret = ty.clone();
    }
    function.body.stmts.insert(
        0,
        Stmt::Let {
            kw: span,
            name: local,
            ann: annotation,
            mutable: false,
            value,
            span,
        },
    );
    function
}

fn finish_widget_properties(
    bound: &mut super::packages::BoundPackages,
    refs: &AgeWidgetRefs,
) -> Result<(), Diagnostic> {
    use std::collections::BTreeMap;
    if refs.is_empty() {
        return Ok(());
    }
    let symbol = |module: &str, name: &str| {
        let (package, id) = module.split_once("::").expect("bound module key");
        super::packages::fn_symbol(package, id, name, &bound.entry)
    };
    let mut types = BTreeMap::new();
    let mut pending = BTreeMap::new();
    for ((parent, _), widgets) in refs {
        for widget in widgets {
            for prop in &widget.properties {
                let (name, evaluators, scoped) = match prop {
                    AgeWidgetProperty::Value {
                        name,
                        module,
                        evaluators,
                        runtime_evaluator,
                        authored_default: false,
                    } => (
                        name,
                        evaluators
                            .iter()
                            .chain(runtime_evaluator)
                            .map(|evaluator| symbol(module, evaluator))
                            .collect(),
                        false,
                    ),
                    AgeWidgetProperty::ScopedValue { name, checker, .. } => {
                        (name, vec![symbol(parent, checker)], true)
                    }
                    _ => continue,
                };
                let sig = symbol(
                    &widget.module,
                    &widget_prop_name("type", &widget.node, name),
                );
                types.insert(sig.clone(), None);
                for evaluator in evaluators {
                    pending.insert(evaluator, (sig.clone(), scoped));
                }
            }
        }
    }
    for item in &bound.program.items {
        if let Item::Fn(function) = item {
            if let Some(ty) = types.get_mut(&function.name.name) {
                *ty = Some(function.params[0].ty.clone());
            }
        }
    }
    for item in &mut bound.program.items {
        let Item::Fn(function) = item else { continue };
        let Some((signature, scoped)) = pending.remove(&function.name.name) else {
            continue;
        };
        let Some(Some(ty)) = types.get(&signature) else {
            return Err(text_diag(
                "source.age.widget-prop-type",
                "missing bound widget property type",
                function.span,
            ));
        };
        let ann = TypeAnn {
            kind: ty.kind.clone(),
            span: function.span,
        };
        if scoped {
            let mut block = &mut function.body;
            while let Some(index) = block
                .stmts
                .iter()
                .position(|stmt| matches!(stmt, Stmt::ForIn { .. }))
            {
                let Stmt::ForIn { body, .. } = &mut block.stmts[index] else {
                    unreachable!()
                };
                block = body;
            }
            if let [.., Stmt::Let { ann: binding, .. }, Stmt::ExprStmt { value, span }] =
                block.stmts.as_mut_slice()
            {
                *binding = Some(ann);
                let arg = if ty.kind == TypeRef::Builtin(TypeWord::StrOwned) {
                    Arg::MovePos(value.clone())
                } else {
                    Arg::Pos(value.clone())
                };
                *value = Expr {
                    span: *span,
                    kind: ExprKind::Call {
                        callee: Ident {
                            name: signature.clone(),
                            span: *span,
                        },
                        args: vec![arg],
                    },
                };
                bound
                    .references
                    .entry(function.name.name.clone())
                    .or_default()
                    .insert(signature);
            }
        } else if let Some(Stmt::Let { ann: binding, .. }) = function.body.stmts.first_mut() {
            *binding = Some(ann.clone());
            function.ret = ann;
        } else if matches!(function.body.stmts.as_slice(), [Stmt::If { .. }]) {
            // A conditional getter types its return only: every arm returns.
            function.ret = ann;
        } else {
            unreachable!("widget value getter has a binding");
        }
    }
    Ok(())
}

/// 解析一个模块里的全部实例引用（IF-981-REF 的核心判据）。
///
/// 可见性规则**完全复用** 960 绑定器的事实：`unit.exports`（公共面）与本模块
/// `imports`（导入绑定）。本函数只做"按引用查符号"，不建第二套命名/可见性规则。
fn resolve_refs(
    bound: &super::packages::BoundPackages,
    packaged: &[PackagedAgeComponent],
) -> Result<std::collections::BTreeMap<(String, String), Vec<AgeResolvedRef>>, Vec<Diagnostic>> {
    // 每个模块**自己**声明的 node 名（可见性只约束**跨模块**）。
    let mut own_nodes: std::collections::BTreeMap<&str, std::collections::BTreeSet<&str>> =
        std::collections::BTreeMap::new();
    let mut all_type_names: std::collections::BTreeMap<String, Vec<String>> =
        std::collections::BTreeMap::new();
    for p in packaged {
        own_nodes
            .entry(p.module.as_str())
            .or_default()
            .insert(p.node.name.name.as_str());
    }
    for (key, unit) in &bound.units {
        for item in &unit.program.items {
            if let Item::Type(t) = item {
                all_type_names
                    .entry(key.clone())
                    .or_default()
                    .push(t.name.name.clone());
            }
        }
    }

    // 键是 **(模块, node)**，不是模块。
    //
    // 此前按模块聚合，于是同一模块里**每个**组件都拿到整份引用列表：实测
    // `A` 引用 `Widget x1`、`B` 引用 `Widget y1` 时，`A`、`B`、连毫无引用的
    // `Unrelated`，三者拿到的都是 `["Widget:x1","Widget:y1"]`；连被引用的
    // `Widget` 自己都拿到了这两条（等于"自己引用自己"）。
    // 那是 979 V-10 实例身份的实质错误，不是显示问题。
    let mut out: std::collections::BTreeMap<(String, String), Vec<AgeResolvedRef>> =
        std::collections::BTreeMap::new();
    for p in packaged {
        let mut resolved = Vec::new();
        let unit = bound.units.get(&p.module);
        for r in &p.node.view.node_refs {
            let want = &r.ty.name;
            // 1) 本模块声明优先（不需要导入；可见性仅约束**跨模块**）。
            if own_nodes
                .get(p.module.as_str())
                .is_some_and(|s| s.contains(want.as_str()))
            {
                resolved.push(AgeResolvedRef {
                    ty_spelling: want.clone(),
                    module: p.module.clone(),
                    node: want.clone(),
                    name: r.name.name.clone(),
                    span: r.span,
                });
                continue;
            }
            // 2) 跨模块：必须**从声明模块导入**。
            //
            //    符号表导入就是显式的跨模块意愿（2026-11-16 裁定），不需要 `pub`
            //    ——AGE 作者面不写 pub，g01 的原源形态就是 `use shapes: Disc`。
            //    此前这里按**全包** node 名直接命中、从不查导入：未导入的
            //    `Far f1 {}` 被静默接受，同名两模块还会按模块键任选一个（轮 48
            //    R47-1）。现在沿 `pub use` 重导出链解析到**真正声明**的模块。
            if let Some(target_key) =
                imported_node_origin(&own_nodes, bound, &p.module, want, 8, false)
            {
                resolved.push(AgeResolvedRef {
                    ty_spelling: want.clone(),
                    module: target_key,
                    node: want.clone(),
                    name: r.name.name.clone(),
                    span: r.span,
                });
                continue;
            }
            // 3) 导入表里绑定的是**非 node** 的名字 → 具名 NotANode。
            if let Some(imp) = unit.and_then(|u| u.imports.iter().find(|i| i.bound_name() == want))
            {
                let (target_key, item) = match imp.path.len() {
                    2 => (
                        super::packages::unit_key(
                            p.module.split_once("::").map(|(pk, _)| pk).unwrap_or(""),
                            &imp.path[0],
                        ),
                        imp.path[1].clone(),
                    ),
                    3 => (
                        super::packages::unit_key(&imp.path[0], &imp.path[1]),
                        imp.path[2].clone(),
                    ),
                    _ => (String::new(), want.clone()),
                };
                let is_plain_type = all_type_names
                    .get(&target_key)
                    .map(|v| v.iter().any(|n| n == &item))
                    .unwrap_or(false);
                if is_plain_type {
                    // 名字是类型，但它不是 AGE node —— 与"不可见"分开报。
                    return Err(vec![ref_diag(
                        RefFailure::NotANode,
                        format!(
                            "`{want}` resolves to a declared type, not an AGE `node`; an \
                             instance reference must name a node declaration"
                        ),
                        flat_to_module(&bound_sources(bound), r.span),
                    )]);
                }
                return Err(vec![ref_diag(
                    RefFailure::Invisible,
                    format!(
                        "`{want}` is imported from `{target_key}` but is not a `node` \
                         declaration there; an instance reference needs an AGE node"
                    ),
                    flat_to_module(&bound_sources(bound), r.span),
                )]);
            }
            // 4) 没有导入：别处声明的 node → invisible（唯一候选）或 ambiguous（多候选）。
            let candidates: Vec<&str> = own_nodes
                .iter()
                .filter(|(k, v)| **k != p.module.as_str() && v.contains(want.as_str()))
                .map(|(k, _)| *k)
                .collect();
            if candidates.len() > 1 {
                return Err(vec![ref_diag(
                    RefFailure::Ambiguous,
                    format!(
                        "`{want}` is declared as a node in several modules ({}); import exactly \
                         the one you mean, e.g. `use <module>: {want}`",
                        candidates.join(", ")
                    ),
                    flat_to_module(&bound_sources(bound), r.span),
                )]);
            }
            if let Some(only) = candidates.first() {
                let short = only.split_once("::").map(|(_, m)| m).unwrap_or(only);
                return Err(vec![ref_diag(
                    RefFailure::Invisible,
                    format!(
                        "`{want}` is a node declared in `{only}`, but `{}` does not import it; \
                         add `use {short}: {want}`",
                        p.module
                    ),
                    flat_to_module(&bound_sources(bound), r.span),
                )]);
            }
            // 5) 全项目都没有同名 node：是普通类型 → NotANode；否则 Undeclared。
            let is_type_elsewhere = all_type_names
                .iter()
                .any(|(_, v)| v.iter().any(|n| n == want));
            let kind = if is_type_elsewhere {
                RefFailure::NotANode
            } else {
                RefFailure::Undeclared
            };
            return Err(vec![ref_diag(
                kind,
                format!(
                    "no `node {want}` is declared here or imported; an instance reference \
                     must name a visible node declaration"
                ),
                flat_to_module(&bound_sources(bound), r.span),
            )]);
        }
        // 按模块**累加**，不是覆盖。
        //
        // 此前是 `out.insert(p.module.clone(), resolved)`：同一模块里的第二个 node
        // 会用**它自己的**空 refs 顶掉第一个 node 的结果。实测：一个模块里
        // `Widget` + `Counter`（后者 `view` 里有 `Widget w1 {}`）时 refs 正常；
        // 再加**任何**第三个 node（哪怕它毫无引用），整个模块的 refs 都变空——
        // 因为最后那个 node 的 `resolved` 是空的。
        out.entry((p.module.clone(), p.node.name.name.clone()))
            .or_default()
            .extend(resolved);
    }
    Ok(out)
}

/// `model` 初值事实是否成立：该模块里每个字段都存在实例 0 的状态函数。
///
/// 用绑定器自己的 `origins` 表查（源名 → 符号），不猜命名规则。
/// PLAN-981（B-LANGUAGE-V，980/A 真实源）：view 属性里的 `.Msg` 事件绑定。
/// 只认 `on*` 键 + `Field{base: Var("self"), name}` 且 name 是本 node 声明的消息。
fn collect_view_event_bindings(
    items: &[crate::source::age_component::ComponentViewItem],
    msgs: &[String],
    out: &mut Vec<(String, String, Span)>,
) {
    use crate::source::age_component::{ComponentEntryValue, ComponentViewItem};
    for it in items {
        match it {
            ComponentViewItem::Text(_) => {}
            ComponentViewItem::Element(e) => {
                collect_view_event_bindings(&e.items, msgs, out);
            }
            // PLAN-1072 刀B：事件绑定收集进循环子树（结构面）。
            ComponentViewItem::For(f) => {
                collect_view_event_bindings(&f.items, msgs, out);
            }
            // PLAN-980 view-if：事件绑定收集进条件双子树（结构面）。
            ComponentViewItem::Cond(c) => {
                collect_view_event_bindings(&c.then_items, msgs, out);
                collect_view_event_bindings(&c.else_items, msgs, out);
            }
            ComponentViewItem::Entry(en) => {
                if !en.is_event {
                    continue;
                }
                if let Some((name, _)) = en.message_call() {
                    out.push((en.key.clone(), name.name.clone(), en.span));
                    continue;
                }
                if let ComponentEntryValue::Expr(Expr {
                    kind: crate::source::ast::ExprKind::Field { base, name },
                    ..
                }) = &en.value
                {
                    if matches!(base.kind, crate::source::ast::ExprKind::Var(ref v) if v.name == "self")
                        && msgs.iter().any(|m| *m == name.name)
                    {
                        out.push((en.key.clone(), name.name.clone(), en.span));
                    }
                }
            }
        }
    }
}

pub(crate) fn walk_view_message_calls<'a>(
    items: &'a [ComponentViewItem],
    element_tag: &'a str,
    loops: &mut Vec<&'a ComponentViewFor>,
    visit: &mut impl FnMut(
        &'a str,
        &'a ComponentViewEntry,
        &[&'a ComponentViewFor],
    ) -> Result<(), Vec<Diagnostic>>,
) -> Result<(), Vec<Diagnostic>> {
    for item in items {
        match item {
            ComponentViewItem::Element(element) => {
                walk_view_message_calls(&element.items, &element.tag, loops, visit)?;
            }
            ComponentViewItem::For(view_loop) => {
                loops.push(view_loop);
                walk_view_message_calls(&view_loop.items, element_tag, loops, visit)?;
                loops.pop();
            }
            ComponentViewItem::Cond(cond) => {
                walk_view_message_calls(&cond.then_items, element_tag, loops, visit)?;
                walk_view_message_calls(&cond.else_items, element_tag, loops, visit)?;
            }
            ComponentViewItem::Entry(entry) if entry.message_call().is_some() => {
                visit(element_tag, entry, loops)?
            }
            ComponentViewItem::Entry(_) | ComponentViewItem::Text(_) => {}
        }
    }
    Ok(())
}
fn state_functions_present(
    bound: &super::packages::BoundPackages,
    module: &str,
    fields: &[crate::source::age_component::ComponentField],
    node_index: usize,
) -> bool {
    if fields.is_empty() {
        return false;
    }
    fields.iter().all(|f| {
        // R64-4：与包前门同一套多 node 消歧命名。
        let want = crate::source::age_component::state_fn_name_at(node_index, 0, &f.name);
        bound.origins.iter().any(|(_, (pkg, m, original))| {
            original == &want && super::packages::unit_key(pkg, m) == module
        })
    })
}

fn ref_diag(kind: RefFailure, message: String, span: Span) -> Diagnostic {
    text_diag(ref_failure_code(&kind), message, span)
}

/// 绑定器给出的模块源坐标（供诊断归位；与描述面同源）。
fn bound_sources(bound: &super::packages::BoundPackages) -> Vec<AgeModuleSource> {
    bound
        .segments
        .iter()
        .map(|s| AgeModuleSource {
            key: super::packages::unit_key(&s.package, &s.module),
            source_len: s.source.len(),
            flat_start: s.start,
        })
        .collect()
}

/// PLAN-981（IF-981-FIELDS）：AGE 作者语言的**构造清单**（required rows）。
///
/// 每一行是"作者可写的一个构造 → 它在受检描述里必须留下的 typed 事实 → 谁消费
/// 它"。清单是**数据**：真实的覆盖检查（[`age_construct_coverage`]）逐行核对，
/// 删掉一行或删掉对应的投影都会让检查变红（见 T-01 冻结的删行反控用例）。
///
/// 与 980 的 IF-980-FIELDS（UI 组件字段表）**取并集**，不互相替代；本表只覆盖
/// AGE node 这一侧的构造（`node/model/on/view` 及其成员与视图引用）。
pub struct AgeConstruct {
    /// 构造键（稳定、可追踪；不随拼写改名）。
    pub key: &'static str,
    /// 作者实际写的语法形状（文档/诊断用）。
    pub spelling: &'static str,
    /// 该构造在受检产物里必须留下的 typed 事实。
    pub fact: &'static str,
    /// 消费该事实的下游 owner（本批 = 包前门自己的描述面）。
    pub consumer: &'static str,
    /// 该构造由哪一族规范条款要求（AGE-L / AG-A / V-DETAIL）。
    pub requirement: &'static str,
}

/// 兼容变体：旧 `widget` 声明头。**不属于** canonical 源必须覆盖的构造集，
/// 但它是同一 Schema 的合法别名，故单独登记、单独验证（compat 开/关各一态）。
pub const AGE_COMPAT_CONSTRUCTS: &[AgeConstruct] = &[AgeConstruct {
    key: "node.legacy-widget",
    spelling: "widget <Name> { … }",
    fact: "the same node row, flagged as the legacy compat head",
    consumer: "age_package (compat gate)",
    requirement: "AC-NODE-CHAIN",
}];

/// AGE 构造清单（本批实际迁入的范围；canonical 源必须逐行覆盖）。
pub const AGE_CONSTRUCTS: &[AgeConstruct] = &[
    AgeConstruct {
        key: "node",
        spelling: "node <Name> { … }",
        fact: "a component row carrying the declared node name + original head span",
        consumer: "age_package::AgePackageDescription.components",
        requirement: "AGE-L01",
    },
    AgeConstruct {
        key: "model",
        spelling: "model { <field> <type> = <init> }",
        fact: "per-field (name, type) rows in declaration order",
        consumer: "age_package::AgePackageComponent.fields",
        requirement: "AGE-L01",
    },
    AgeConstruct {
        key: "model.init",
        spelling: "<field> <type> = <init>",
        fact: "a per-instance state function built from the initializer",
        consumer: "av::age_package (instance_states)",
        requirement: "AGE-L01",
    },
    // PLAN-981（B-LANGUAGE-I / AGE-L02）：其余成员槽位的结构化行。
    AgeConstruct {
        key: "named-view",
        spelling: "view <name> { … }",
        fact: "a named-view row with its face name",
        consumer: "age_package::AgePackageComponent.members",
        requirement: "AGE-L02",
    },
    AgeConstruct {
        key: "bind",
        spelling: "bind { key -> .Handler }",
        fact: "a bind row (key + handler target in author spelling)",
        consumer: "age_package::AgePackageComponent.members",
        requirement: "AGE-L02",
    },
    AgeConstruct {
        key: "route",
        spelling: "routes { path -> use module }",
        fact: "a route row (path + module target)",
        consumer: "age_package::AgePackageComponent.members",
        requirement: "AGE-L02",
    },
    AgeConstruct {
        key: "expose",
        spelling: "expose { name, … }",
        fact: "an expose row (exposed name)",
        consumer: "age_package::AgePackageComponent.members",
        requirement: "AGE-L02",
    },
    AgeConstruct {
        key: "lifecycle",
        spelling: "lifecycle { method => { … } }",
        fact: "a lifecycle row (method name)",
        consumer: "age_package::AgePackageComponent.members",
        requirement: "AGE-L02",
    },
    AgeConstruct {
        key: "computed",
        spelling: "computed { name => <expr> }",
        fact: "a computed row (name + author expression)",
        consumer: "age_package::AgePackageComponent.members",
        requirement: "AGE-L02",
    },
    AgeConstruct {
        key: "watch",
        spelling: "watch { .src -> { … } }",
        fact: "a watch row (source + declaration text)",
        consumer: "age_package::AgePackageComponent.members",
        requirement: "AGE-L02",
    },
    AgeConstruct {
        key: "timer",
        spelling: "timer { Msg (every_ms: n) }",
        fact: "a timer row (message + interval)",
        consumer: "age_package::AgePackageComponent.members",
        requirement: "AGE-L02",
    }, // PLAN-981（B-LANGUAGE-I / AGE-L02）：`design` 条目（key + 作者表达式）。
    AgeConstruct {
        key: "design",
        spelling: "design { key: <expr> }",
        fact: "the design entries with their author expressions and spans",
        consumer: "age_package::AgePackageComponent.design",
        requirement: "AGE-L02",
    }, // PLAN-981（B-LANGUAGE-I / AGE-L01）：`msg` 变体是 AGE 作者语法的一部分；
    // SOURCE 交接时它属 AG-A 范围外（B-LANGUAGE 消费），现在以完整投影进入本面。
    AgeConstruct {
        key: "msg",
        spelling: "msg { Variant, Variant(<ty>, …) }",
        fact: "the declared message variants with their payload type spellings",
        consumer: "age_package::AgePackageComponent.messages",
        requirement: "AGE-L01",
    },
    AgeConstruct {
        key: "on",
        spelling: "on <Msg> { <field> = <expr> }",
        fact: "the handler message names in declaration order",
        consumer: "age_package::AgePackageComponent.handler_msgs",
        requirement: "AGE-L01",
    },
    AgeConstruct {
        key: "on.lifecycle",
        spelling: "on Life.Tick { … }",
        fact: "the qualified lifecycle message, kept in author spelling",
        consumer: "av::age_package (Tick resolution)",
        requirement: "AGE-L05",
    },
    AgeConstruct {
        key: "view",
        spelling: "view { … }",
        fact: "the UI `view` exit + its text leaves",
        consumer: "age_package::AgePackageComponent.{exit,texts}",
        requirement: "AGE-L02",
    },
    // PLAN-981（轮 51，V-11 缺口）：2D/3D 出口此前没有清单行——语法明确支持
    // （`view-2d`/`view-3d`），但删掉 3D 出口不会被完整性检查抓到。
    AgeConstruct {
        key: "view-2d",
        spelling: "view-2d { <element> … }",
        fact: "the 2D scene exit appears in the description's exit fact",
        consumer: "age_package::AgePackageComponent.exit / scene",
        requirement: "AGE-L03",
    },
    AgeConstruct {
        key: "view-3d",
        spelling: "view-3d { <element> … }",
        fact: "the 3D scene exit appears in the description's exit fact",
        consumer: "age_package::AgePackageComponent.exit / scene",
        requirement: "AGE-L03",
    }, // PLAN-981（B-LANGUAGE-I / AGE-L03）：五 view 的另外两个直属呈现出口。
    AgeConstruct {
        key: "view-portrait",
        spelling: "view-portrait { … }",
        fact: "the portrait UI exit appears in the description's exit fact",
        consumer: "age_package::AgePackageComponent.{exit,texts,tree}",
        requirement: "AGE-L03",
    },
    AgeConstruct {
        key: "view-widget",
        spelling: "view-widget { … }",
        fact: "the widget UI exit appears in the description's exit fact",
        consumer: "age_package::AgePackageComponent.{exit,texts,tree}",
        requirement: "AGE-L03",
    },
    AgeConstruct {
        key: "view.text",
        spelling: "text <expression> {}",
        fact: "a checked text value function (def id + kind)",
        consumer: "av::age_package / a2x (value functions)",
        requirement: "AGE-L02",
    },
    AgeConstruct {
        key: "view.node-ref",
        spelling: "<Type> <name> {}",
        fact: "a resolved instance-reference row (declaring module + node)",
        consumer: "age_package::AgePackageComponent.refs",
        requirement: "AGE-L03",
    },
    // PLAN-981（IF-981-ORIGINAL）：`view-2d`/`view-3d` 的**场景出口**——叶是
    // `shape2d` 或冻结 3D 元素，携带作者属性（坐标/尺寸/材质/可见性）。它此前
    // 被投影、被断言，却**不在本表里**，于是"清单覆盖"看不见它。
    AgeConstruct {
        key: "view.scene",
        spelling: "<element> <name> { <attr>: <value> }",
        fact: "a scene instance row with its authored attributes (declaration order)",
        consumer: "age_package::AgeSceneRow",
        requirement: "AGE-L03",
    },
    // PLAN-981（轮 46）：场景行里的**资源引用**也是一类构造事实——只留末段符号
    // 等于把"指向哪个声明"推给消费者。本行要求产物留下**已解析**的目标。
    AgeConstruct {
        key: "view.scene.resource",
        spelling: "material: <resource> / tint: <resource> / model: <resource>",
        fact: "a resolved resource reference row (declaring module + name, or a node parameter)",
        consumer: "age_package::AgePackageComponent.resource_refs",
        requirement: "AGE-L03",
    },
];

/// IF-981-FIELDS 合同（AGE-L01..05、AG-A01..09 与 980 IF-980-FIELDS 取并集）里
/// **不由本表覆盖**的 requirement，以及其真实 owner。
///
/// 本表只覆盖 `age-package` 裁剪**可表达**的 AGE node 构造。把不可表达的构造
/// 硬塞成 forever-red 的行，只会逼人删行；把它悄悄删掉，又违反 V-11"分母不许
/// 自己变小"。所以这里显式登记范围外项，并由
/// `p981_fields_requirement_split_is_exhaustive` 机械核对：合同点名的每个
/// requirement 必须出现在本表或本清单里，二者只能居其一。
pub const AGE_CONSTRUCTS_OUT_OF_SCOPE: &[(&str, &str)] = &[
    (
        "AGE-L04",
        "`#if`/CT 条件归 966（LANGUAGE 只消费）；选择已由 `select_exit` 落地（AGE-L04 的用途/领域序）",
    ),
    (
        "AG-A01..AG-A09",
        "UI 组件/authoring 矩阵：980 IF-980-FIELDS（与 981/LANGUAGE 并集）",
    ),
];

/// 构造清单覆盖检查：清单里每一行的 `fact` 必须在**实际产物**里出现。
///
/// 这是 IF-981-FIELDS 的通用判据（与 979 的 `mapping_complete` 同口径）：
/// - 删掉清单里的一行 → 该行不再是 required，检查仍绿（清单是分母，不是产物）；
/// - 删掉**投影**（产物不再留该事实）→ 用 kept 清单检查时必须红；
/// - 合法近邻（产物多出别的事实）不受影响。
///
/// 所以真实反控的做法是：用**完整**清单核对**被削弱**的产物 → 必须报缺失。
pub fn age_construct_coverage(
    description: &AgePackageDescription,
    required: &[AgeConstruct],
) -> Result<(), Vec<String>> {
    let present = collect_facts(description);
    let missing: Vec<String> = required
        .iter()
        .filter(|c| !present.contains(&c.key))
        .map(|c| c.key.to_string())
        .collect();
    if missing.is_empty() {
        Ok(())
    } else {
        Err(missing)
    }
}

/// 产物里实际留下的构造键（没有任何行靠"名字像"混过去：每项都要有实体事实）。
pub fn collect_facts(description: &AgePackageDescription) -> Vec<&'static str> {
    let mut out: Vec<&'static str> = Vec::new();
    if description.components.is_empty() {
        return out;
    }
    out.push("node");
    for c in &description.components {
        if c.legacy_widget && !out.contains(&"node.legacy-widget") {
            out.push("node.legacy-widget");
        }
        if !c.fields.is_empty() {
            if !out.contains(&"model") {
                out.push("model");
            }
            // 字段初值真的参与了求值（有状态函数），才算 init 事实成立。
            if c.initialized && !out.contains(&"model.init") {
                out.push("model.init");
            }
        }
        if !c.handler_msgs.is_empty() && !out.contains(&"on") {
            out.push("on");
        }
        if c.handler_msgs.iter().any(|m| m.contains('.')) && !out.contains(&"on.lifecycle") {
            out.push("on.lifecycle");
        }
        // view 出口事实：作者写的是 UI / 2D / 3D 哪个出口（轮 51）。
        //
        // 此前 `view` 只在**有文本叶**时产生，于是纯 `view-2d`/`view-3d` 的 node
        // 永远不满足 `view` 行（与 fact 文本不符），而 2D/3D 出口本身没有清单行，
        // 删掉 3D 出口不会被完整性检查抓到。
        let exit_fact = match c.exit {
            AgeViewExit::View => "view",
            AgeViewExit::View2d => "view-2d",
            AgeViewExit::View3d => "view-3d",
            AgeViewExit::ViewPortrait => "view-portrait",
            AgeViewExit::ViewWidget => "view-widget",
        };
        if !out.contains(&exit_fact) {
            out.push(exit_fact);
        }
        // B-LANGUAGE-I（AGE-L02）：每个出现的成员槽位角色都产生事实行。
        for m in &c.members {
            let label = member_role_label(&m.role);
            if !out.contains(&label) {
                out.push(label);
            }
        }
        // B-LANGUAGE-I（AGE-L02）：`design` 条目进入事实面。
        if !c.design.is_empty() && !out.contains(&"design") {
            out.push("design");
        }
        // B-LANGUAGE-I（AGE-L01）：`msg` 变体进入事实面（有变体即产生该行）。
        if !c.messages.is_empty() && !out.contains(&"msg") {
            out.push("msg");
        }
        for t in &c.texts {
            if !t.fn_name.is_empty() && !t.def_id.is_empty() && !out.contains(&"view.text") {
                out.push("view.text");
            }
        }
        if !c.refs.is_empty() && !out.contains(&"view.node-ref") {
            out.push("view.node-ref");
        }
        // 场景出口的事实：只要有行，就必须能在产物里看见（不只是"解析过"）。
        if !c.scene.is_empty() && !out.contains(&"view.scene") {
            out.push("view.scene");
        }
        // 资源引用的事实：解析结果必须真的落在产物里（不是检查完就丢）。
        if !c.resource_refs.is_empty() && !out.contains(&"view.scene.resource") {
            out.push("view.scene.resource");
        }
    }
    out
}

/// PLAN-981（IF-981-ORIGINAL）：场景属性值的求值函数。
///
/// 与 [`hidden_fn`] 同一机制（普通 Auto 源交给唯一 verify），差别只在**返回
/// 类型**：场景属性是 f32 / 元组 / 资源引用等作者值，不是文本，故按值的语法
/// 形状给出真实类型；形状无法判定时返回 `None`（调用方具名拒绝，不猜 i32）。
/// 把场景属性值降级成**一个或多个**求值函数。
///
/// 标量值 → 一个函数；元组值（`position`/`size`）→ **逐分量**各一个函数，每个
/// 用自己真实的分量类型。这样分量值仍由共享 verify 检查，又不需要打开 aggregates
/// 面（tuple *类型*属那一面）。领域行保留原 key 与元组形状。
pub(crate) fn hidden_fns_scene_value(
    name: &str,
    expr: &Expr,
    span: Span,
    node_params: &[crate::source::age_component::ComponentParam],
) -> Option<Vec<FnItem>> {
    if let ExprKind::TupleLit(items) = &expr.kind {
        let mut out = Vec::new();
        for (i, it) in items.iter().enumerate() {
            out.push(hidden_fn_scene_value(
                &format!("{name}_c{i}"),
                it,
                it.span,
                node_params,
            )?);
        }
        return Some(out);
    }
    Some(vec![hidden_fn_scene_value(name, expr, span, node_params)?])
}

fn hidden_fn_scene_value(
    name: &str,
    expr: &Expr,
    span: Span,
    node_params: &[crate::source::age_component::ComponentParam],
) -> Option<FnItem> {
    let ret = scene_value_type(expr, node_params)?;
    // 只带**本值真正引用到**的参数。节点可能声明若干参数而某个属性一个都不碰
    // （`Disc` 的 `tint` 之于 `position`）；把全部参数塞进签名会让每个值函数都
    // 卡在那一个无法传递的类型上。
    let mut params = Vec::new();
    for p in node_params.iter().filter(|p| expr_mentions(expr, &p.name)) {
        let kind = match p.ty.as_str() {
            "float" => TypeRef::Builtin(TypeWord::Float),
            "int" | "i32" => TypeRef::Builtin(TypeWord::I32),
            "bool" => TypeRef::Builtin(TypeWord::Bool),
            // 端口参数：裸传 → verify 要求借用；声明 `move` → verify 要求拥有
            // 缓冲。两条路都被实测拒绝，故引用端口参数时本函数不可表示。
            _ => return None,
        };
        params.push(crate::source::ast::Param {
            name: Ident {
                name: p.name.clone(),
                span: p.span,
            },
            mode: crate::source::ast::ParamMode::Default,
            ty: TypeAnn {
                kind,
                span: p.ty_span,
            },
            default: None,
            span: p.span,
        });
    }
    Some(typed_scene_fn(name, expr, span, params, ret))
}

fn prune_resident_model_globals(bound: &mut super::packages::BoundPackages) {
    use super::packages::{global_symbol, GLOBAL_SET_PREFIX};
    let excluded: std::collections::BTreeSet<_> = collect_age_resources(bound)
        .into_iter()
        .filter(|resource| resource.op == super::age_resources::MODEL3D_GLB_SYMBOL)
        .filter_map(|resource| {
            let (package, module) = resource.module.split_once("::")?;
            Some(global_symbol(package, module, &resource.name))
        })
        .collect();
    if excluded.is_empty() {
        return;
    }
    let init_functions: std::collections::BTreeSet<_> = bound.module_init_fns.values().cloned().collect();
    bound.program.items.retain_mut(|item| match item {
        Item::Const(declaration) => !excluded.contains(&declaration.name.name),
        Item::Store(declaration) => !excluded.contains(&declaration.name.name),
        Item::Fn(function) if init_functions.contains(&function.name.name) => {
            function.body.stmts.retain(|statement| {
                !matches!(
                    statement,
                    Stmt::Let { value: Expr { kind: ExprKind::Call { callee, .. }, .. }, .. }
                        if callee.name.strip_prefix(GLOBAL_SET_PREFIX).is_some_and(|name| excluded.contains(name))
                )
            });
            true
        }
        _ => true,
    });
    bound.globals.retain(|name, _| !excluded.contains(name));
    bound.init_order.retain(|name| !excluded.contains(name));
}

fn append_static_scene_reads(
    node: &ComponentNode,
    items: &mut Vec<Item>,
    reads: &mut Vec<EventSceneValue>,
) -> Result<(), Vec<Diagnostic>> {
    use super::age_component::{rename_expr, FieldBinding};

    if !node.fields.is_empty() || !node.handlers.is_empty() || !node.params.is_empty() {
        return Ok(());
    }
    let rows = &node.view.scene_components;
    let has_hierarchy = rows
        .iter()
        .any(|row| matches!(row.kind.as_str(), "group2d" | "group3d"));
    let editor_scene = node.view.exits.len() == 2
        && node.view.exits.iter().all(|exit| {
            matches!(exit.kind.as_str(), "view-2d" | "view-3d")
        })
        && rows.iter().any(|row| {
            row.kind == "shape2d" && row.attrs.iter().any(|attr| attr.key == "rgba")
        });
    if !has_hierarchy && !editor_scene {
        return Ok(());
    }
    for (ordinal, row) in rows.iter().enumerate() {
        let name = hierarchy_scene_read_name(ordinal, &row.name);
        for attr in &row.attrs {
            let (ty, expressions) = match attr.key.as_str() {
                "visible" => (TypeWord::Bool, vec![(None, &attr.value)]),
                "position" | "scale" | "rgba" => {
                    let dimensions = match attr.key.as_str() {
                        "rgba" if editor_scene => 4,
                        "scale" if editor_scene => 3,
                        "position"
                            if editor_scene || super::age_resources::is_3d_element(&row.kind) =>
                        {
                            3
                        }
                        "position" => 2,
                        _ => continue,
                    };
                    let ExprKind::TupleLit(parts) = &attr.value.kind else {
                        return Err(vec![text_diag(
                            "source.age.scene-static-vector",
                            format!("`{}` needs individual coordinate expressions", attr.key),
                            attr.value.span,
                        )]);
                    };
                    if parts.len() != dimensions {
                        return Err(vec![text_diag(
                            "source.age.scene-static-vector",
                            format!("`{}` needs {dimensions} coordinates", attr.key),
                            attr.value.span,
                        )]);
                    }
                    let axes = parts
                        .iter()
                        .enumerate()
                        .map(|(axis, part)| (Some(axis), part))
                        .collect();
                    (TypeWord::Float, axes)
                }
                _ => continue,
            };
            for (axis, value) in expressions {
                let expression = rename_expr(value, FieldBinding::GlobalCell, &node.fields)?;
                let function = format!("__age_ev_scene_{}", reads.len());
                items.push(Item::Fn(typed_scene_fn(
                    &function,
                    &expression,
                    expression.span,
                    Vec::new(),
                    TypeRef::Builtin(ty),
                )));
                reads.push(EventSceneValue {
                    row: name.clone(),
                    attr: attr.key.clone(),
                    axis,
                    def_id: super::adapter::free_fn_def_id(&function),
                    ty,
                });
            }
        }
    }
    Ok(())
}

fn append_material_reads(
    bound: &super::packages::BoundPackages,
    items: &mut Vec<Item>,
    reads: &mut Vec<EventSceneValue>,
) {
    use super::age_resources::{MATERIAL2D_COLOR_SYMBOL, MATERIAL2D_SCENE_RGBA};
    for resource in collect_age_resources(bound)
        .into_iter()
        .filter(|resource| resource.op == MATERIAL2D_COLOR_SYMBOL)
    {
        let (package, module) = resource.module.split_once("::").expect("bound module key");
        let symbol = super::packages::global_symbol(package, module, &resource.name);
        let row = format!("{}::{}", resource.module, resource.name);
        let span = Span { start: 0, end: 0 };
        for (axis, field) in ["r", "g", "b", "a"].into_iter().enumerate() {
            let name = format!("__age_ev_scene_{}", reads.len());
            let expression = Expr {
                kind: ExprKind::Field {
                    base: Box::new(Expr {
                        kind: ExprKind::Call {
                            callee: Ident {
                                name: format!("{}{symbol}", super::packages::GLOBAL_GET_PREFIX),
                                span,
                            },
                            args: Vec::new(),
                        },
                        span,
                    }),
                    name: Ident {
                        name: field.to_owned(),
                        span,
                    },
                },
                span,
            };
            items.push(Item::Fn(typed_scene_fn(
                &name,
                &expression,
                span,
                Vec::new(),
                TypeRef::Builtin(TypeWord::Float),
            )));
            reads.push(EventSceneValue {
                row: row.clone(),
                attr: MATERIAL2D_SCENE_RGBA.to_owned(),
                axis: Some(axis),
                def_id: super::adapter::free_fn_def_id(&name),
                ty: TypeWord::Float,
            });
        }
    }
}

fn typed_scene_fn(
    name: &str,
    expr: &Expr,
    span: Span,
    params: Vec<crate::source::ast::Param>,
    ret: TypeRef,
) -> FnItem {
    FnItem {
        name: Ident {
            name: name.to_string(),
            span,
        },
        type_params: Vec::new(),
        params,
        ret: TypeAnn { kind: ret, span },
        body: Block {
            stmts: vec![Stmt::Return {
                value: expr.clone(),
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

/// 场景属性值的类型（按语法形状；不是推断引擎）。
/// 该表达式是否引用了名为 `name` 的参数（浅遍历，不建求值器）。
fn expr_mentions(e: &Expr, name: &str) -> bool {
    match &e.kind {
        ExprKind::Var(id) => id.name == name,
        ExprKind::TupleLit(items) => items.iter().any(|i| expr_mentions(i, name)),
        ExprKind::Unary { operand, .. } => expr_mentions(operand, name),
        _ => false,
    }
}

pub(crate) fn scene_value_type(
    e: &Expr,
    node_params: &[crate::source::age_component::ComponentParam],
) -> Option<TypeRef> {
    // 参数的引用按其声明类型（`x` 在 `node Disc(x: float)` 里就是 `float`）。
    if let ExprKind::Var(id) = &e.kind {
        if let Some(p) = node_params.iter().find(|p| p.name == id.name) {
            // 端口类型的参数引用在这里也返回 None：与函数签名同一理由。
            return Some(match p.ty.as_str() {
                "float" => TypeRef::Builtin(TypeWord::Float),
                "int" | "i32" => TypeRef::Builtin(TypeWord::I32),
                "bool" => TypeRef::Builtin(TypeWord::Bool),
                _ => return None,
            });
        }
        return None;
    }
    match &e.kind {
        ExprKind::TypedLit { ty, .. } => Some(match ty {
            TypeWord::Float => TypeRef::Builtin(TypeWord::Float),
            TypeWord::Double | TypeWord::F64 => TypeRef::Builtin(TypeWord::Double),
            TypeWord::Int | TypeWord::I32 => TypeRef::Builtin(TypeWord::I32),
            TypeWord::Bool => TypeRef::Builtin(TypeWord::Bool),
            _ => return None,
        }),
        ExprKind::IntLit(_) => Some(TypeRef::Builtin(TypeWord::I32)),
        // 一元运算的结果类型**就是**操作数类型：`-20.0` 是 float，`!b` 是 bool。
        // （不是"负数特例"——`Neg` 与 `Not` 都保持操作数类型，这里不必分叉。）
        ExprKind::Unary { operand, .. } => scene_value_type(operand, node_params),
        ExprKind::BoolLit(_) => Some(TypeRef::Builtin(TypeWord::Bool)),
        ExprKind::StrLit(_) => Some(TypeRef::Builtin(TypeWord::Str)),
        // 元组在 `hidden_fns_scene_value` 里被分解成逐分量函数，故不在此给元组类型。
        ExprKind::TupleLit(_) => None,
        // 资源引用/服务调用：类型由共享 resolver 判定，这里沿用 AGE 端口符号形式。
        // 具体端口名在 resolver 的服务分类里有定论，故返回 `None` 让调用方
        // 按"值来自服务调用"的既有路径处理，不在此处猜。
        _ => None,
    }
}

/// PLAN-981（IF-981-ORIGINAL）：场景元素的种类必须真实存在。
///
/// 投影层只能看到一个名字的**拼写**，它没有全项目的 node 事实——于是此前用
/// 「首字母大写即当组件实例」来放行，拼错的 `Discc`（`Disc` 的 typo）与根本
/// 不存在的 `NotANode` 都会被静默接受，产出一条绑定到空处的场景行。
///
/// 这里用 binder 的既定事实裁定：元素要么是冻结的 3D 元素（`cylinder3d` 等），
/// 要么是 `shape2d`，要么是**某个模块里真实声明的 AGE node**（跨模块引用沿用
/// 与 IF-981-REF 相同的"符号表导入即可见"规则，不额外要求 `pub`）。
/// PLAN-981（轮 47）：场景元素**解析**（不再只做"名字在不在"的检查）。
///
/// 判据沿用 binder 事实：元素要么是冻结叶（`shape2d` / `cylinder3d`/`model3d`/
/// `group3d`），要么是**某模块真实声明的 AGE node**——同模块声明天然可见，跨模块
/// 必须是本模块**确实导入**的名字，且该导入的来源模块里真有这个 node（只导入一个
/// 同名的普通函数不算）。
///
/// 返回值按 (模块键, node 源名) 聚合、**与场景行同序**：消费者拿到的不是拼写，
/// 而是声明所在模块（`Disc` 在两个模块各有一份时不会撞车）。
fn resolve_scene_elements(
    packaged: &[PackagedAgeComponent],
    bound: &super::packages::BoundPackages,
    capabilities: &[String],
) -> Result<std::collections::BTreeMap<(String, String), Vec<AgeSceneElement>>, Vec<Diagnostic>> {
    // 每个模块**自己**声明的 node 名（同模块引用天然可见）。
    let mut own: std::collections::BTreeMap<&str, std::collections::BTreeSet<&str>> =
        std::collections::BTreeMap::new();
    for p in packaged {
        own.entry(p.module.as_str())
            .or_default()
            .insert(p.node.name.name.as_str());
    }
    let mut out: std::collections::BTreeMap<(String, String), Vec<AgeSceneElement>> =
        std::collections::BTreeMap::new();
    for comp in packaged {
        pbr::check_profile(&comp.node.view.scene_components, capabilities)
            .map_err(|diagnostic| vec![diagnostic])?;
        procedural::check_profile(&comp.node.view.scene_components, capabilities)
            .map_err(|mut diagnostic| {
                diagnostic.span = flat_to_module(&bound_sources(bound), diagnostic.span);
                vec![diagnostic]
            })?;
        lighting_env::check_profile(&comp.node.view.scene_components, capabilities)
            .map_err(|mut diagnostic| {
                diagnostic.span = flat_to_module(&bound_sources(bound), diagnostic.span);
                vec![diagnostic]
            })?;
        materials_postfx::check_profile(&comp.node.view.scene_components, capabilities)
            .map_err(|mut diagnostic| {
                diagnostic.span = flat_to_module(&bound_sources(bound), diagnostic.span);
                vec![diagnostic]
            })?;
        lighting_env::check_interaction_profile(&comp.node, capabilities)
            .map_err(|mut diagnostic| {
                diagnostic.span = flat_to_module(&bound_sources(bound), diagnostic.span);
                vec![diagnostic]
            })?;
        let mut physics = physics3d::check_profile(&comp.node, capabilities).map_err(|mut diagnostic| {
            diagnostic.span = flat_to_module(&bound_sources(bound), diagnostic.span);
            vec![diagnostic]
        })?;
        let mut effects = effects3d::check_profile(&comp.node, capabilities).map_err(|mut diagnostic| {
            diagnostic.span = flat_to_module(&bound_sources(bound), diagnostic.span);
            vec![diagnostic]
        })?;
        let mut large_scene =
            large_scene::check_profile(&comp.node, capabilities).map_err(|mut diagnostic| {
                diagnostic.span = flat_to_module(&bound_sources(bound), diagnostic.span);
                vec![diagnostic]
            })?;
        let mut compute_shader =
            compute_shader::check_profile(&comp.node, capabilities).map_err(|mut diagnostic| {
                diagnostic.span = flat_to_module(&bound_sources(bound), diagnostic.span);
                vec![diagnostic]
            })?;
        let mut advanced_sim =
            advanced_sim::check_profile(&comp.node, capabilities).map_err(|mut diagnostic| {
                diagnostic.span = flat_to_module(&bound_sources(bound), diagnostic.span);
                vec![diagnostic]
            })?;
        let mut gaussian_splats =
            gaussian_splat::check_profile(&comp.node, capabilities).map_err(|mut diagnostic| {
                diagnostic.span = flat_to_module(&bound_sources(bound), diagnostic.span);
                vec![diagnostic]
            })?;
        let mut rows: Vec<AgeSceneElement> = Vec::new();
        for (index, row) in comp.node.view.scene_components.iter().enumerate() {
            let element = if let Some(physical) = physics.remove(&index) {
                AgeSceneElement::Physics3d(Box::new(physical))
            } else if let Some(large) = large_scene.remove(&index) {
                AgeSceneElement::LargeScene(Box::new(large))
            } else if let Some(shader_row) = compute_shader.remove(&index) {
                AgeSceneElement::ComputeShader(Box::new(shader_row))
            } else if let Some(adv) = advanced_sim.remove(&index) {
                AgeSceneElement::AdvancedSim(Box::new(adv))
            } else if let Some(splat) = gaussian_splats.remove(&index) {
                AgeSceneElement::GaussianSplat(Box::new(splat))
            } else if let Some(effect) = effects.remove(&index) {
                effect
            } else if row.kind == "shape2d" {
                AgeSceneElement::Shape2d
            } else if row.kind == "group2d" {
                AgeSceneElement::Group2d
            } else if row.kind == "tilemap" {
                if comp
                    .node
                    .view
                    .scene_components
                    .iter()
                    .filter(|other| other.name == row.name)
                    .count()
                    != 1
                {
                    return Err(vec![text_diag(
                        "source.age.tilemap-row",
                        format!("tilemap row `{}` must be unique", row.name),
                        row.span,
                    )]);
                }
                AgeSceneElement::TileMap(resolve_tilemap_projection(row, &comp.node.fields)?)
            } else if row.kind == "pbrMaterial" {
                AgeSceneElement::PbrMaterial
            } else if row.kind == "directionalLight" {
                AgeSceneElement::PbrDirectionalLight
            } else if row.kind == "directionalSet" {
                AgeSceneElement::PbrDirectionalSet
            } else if row.kind == "hemisphereLight" {
                AgeSceneElement::HemisphereLight
            } else if row.kind == "pointLight" {
                AgeSceneElement::PointLight
            } else if row.kind == "spotLight" {
                AgeSceneElement::SpotLight
            } else if row.kind == "sky3d" {
                AgeSceneElement::Sky3d
            } else if row.kind == "envLight" {
                let kind = row
                    .attrs
                    .iter()
                    .find(|attr| attr.key == "kind")
                    .and_then(|attr| match &attr.value.kind {
                        ExprKind::StrLit(s) => Some(s.clone()),
                        _ => None,
                    })
                    .unwrap_or_else(|| "room".to_string());
                AgeSceneElement::EnvLight { kind }
            } else if row.kind == "fog3d" {
                let mode = row
                    .attrs
                    .iter()
                    .find(|attr| attr.key == "mode")
                    .and_then(|attr| match &attr.value.kind {
                        ExprKind::StrLit(s) => Some(s.clone()),
                        _ => None,
                    })
                    .unwrap_or_default();
                AgeSceneElement::Fog3d { mode }
            } else if row.kind == "camera3d" {
                AgeSceneElement::Camera3d
            } else if row.kind == "cameraController3d" {
                let literal = |key| row.attrs.iter().find_map(|attr| {
                    match &attr.value.kind {
                        ExprKind::StrLit(value) if attr.key == key => Some(value.clone()),
                        _ => None,
                    }
                });
                AgeSceneElement::CameraController3d {
                    mode: literal("mode").unwrap_or_else(|| "orbit".into()),
                    target_node: literal("target_node"),
                }
            } else if row.kind == "postfx3d" {
                let tonemapping = row
                    .attrs
                    .iter()
                    .find(|attr| attr.key == "tonemapping")
                    .and_then(|attr| match &attr.value.kind {
                        ExprKind::StrLit(s) => Some(s.clone()),
                        _ => None,
                    })
                    .unwrap_or_else(|| "none".to_string());
                AgeSceneElement::PostFx3d { tonemapping }
            } else if row.kind == "primitive3d" {
                let kind = row
                    .attrs
                    .iter()
                    .find(|attr| attr.key == "kind")
                    .and_then(|attr| match &attr.value.kind {
                        ExprKind::StrLit(s) => Some(s.clone()),
                        _ => None,
                    })
                    .unwrap_or_default();
                AgeSceneElement::Primitive3d { kind }
            } else if row.kind == "instancedMesh" {
                let kind = row
                    .attrs
                    .iter()
                    .find(|attr| attr.key == "kind")
                    .and_then(|attr| match &attr.value.kind {
                        ExprKind::StrLit(s) => Some(s.clone()),
                        _ => None,
                    })
                    .unwrap_or_default();
                let color_is_fn = row
                    .attrs
                    .iter()
                    .find(|attr| attr.key == "color")
                    .is_some_and(|attr| {
                        matches!(&attr.value.kind, ExprKind::Var(_) | ExprKind::Field { .. })
                    });
                AgeSceneElement::InstancedMesh { kind, color_is_fn }
            } else if row.kind == "model3d"
                && row.attrs.iter().any(|attr| matches!(attr.key.as_str(), "asset" | "instance" | "pbr")
                    || super::age_resources::clip_attr_kind(&attr.key).is_some())
            {
                if !capabilities.iter().any(|cap| cap == super::age_resources::CAP_AGE3D_SCENE_ASSET) {
                    return Err(vec![text_diag(
                        "source.age.scene-asset-capability",
                        "model3d scene assets require the age3d.scene-asset.v1 capability",
                        flat_to_module(&bound_sources(bound), row.span),
                    )]);
                }
                if comp.node.view.scene_components.iter().filter(|other| other.name == row.name).count() != 1 {
                    return Err(vec![text_diag(
                        "source.age.scene-asset-row",
                        format!("scene asset row `{}` must be unique", row.name),
                        flat_to_module(&bound_sources(bound), row.span),
                    )]);
                }
                let mut projection = resolve_scene_asset_projection(row, capabilities).map_err(|mut diagnostic| {
                    diagnostic.span = flat_to_module(&bound_sources(bound), diagnostic.span);
                    vec![diagnostic]
                })?;
                projection.instance_span = flat_to_module(&bound_sources(bound), projection.instance_span);
                AgeSceneElement::SceneAsset(projection)
            } else if super::age_resources::is_3d_element(&row.kind) {
                AgeSceneElement::Element3d
            } else if own
                .get(comp.module.as_str())
                .is_some_and(|s| s.contains(row.kind.as_str()))
            {
                AgeSceneElement::Node {
                    module: comp.module.clone(),
                    node: row.kind.clone(),
                }
            } else if let Some(origin) = imported_node_origin(
                &own,
                bound,
                comp.module.as_str(),
                row.kind.as_str(),
                8,
                false,
            ) {
                AgeSceneElement::Node {
                    module: origin,
                    node: row.kind.clone(),
                }
            } else {
                return Err(vec![text_diag(
                    "source.age.scene-element",
                    format!(
                        "`{}` is not a node declared in or imported by `{}` \
                         (2D: `shape2d` / `tilemap`; 3D: cylinder3d/model3d/group3d)",
                        row.kind, comp.module
                    ),
                    row.span,
                )]);
            };
            rows.push(element);
        }
        out.insert((comp.module.clone(), comp.node.name.name.clone()), rows);
    }
    Ok(out)
}

fn resolve_scene_asset_projection(
    row: &crate::source::age_component::ComponentSceneInstance,
    capabilities: &[String],
) -> Result<AgeSceneAssetProjection, Diagnostic> {
    let mut instance = None;
    let mut has_asset = false;
    let mut has_position = false;
    let mut has_pickable = false;
    let mut pbr_material = None;
    let mut clip_fields = std::collections::BTreeSet::new();
    for attr in &row.attrs {
        match attr.key.as_str() {
            "asset" if !has_asset => has_asset = true,
            "instance" if instance.is_none() => {
                let ExprKind::StrLit(name) = &attr.value.kind else {
                    return Err(text_diag("source.age.scene-asset-instance", "instance requires a nonempty literal node label", attr.value.span));
                };
                if name.is_empty() {
                    return Err(text_diag("source.age.scene-asset-instance", "instance requires a nonempty literal node label", attr.value.span));
                }
                instance = Some((name.clone(), attr.value.span));
            }
            "position" if !has_position => {
                if !matches!(&attr.value.kind, ExprKind::TupleLit(parts) if parts.len() == 3 &&
                    parts.iter().all(|part| f32_literal(part).is_some_and(f32::is_finite)))
                {
                    return Err(text_diag("source.age.scene-asset-position", "position requires three finite Float literals", attr.value.span));
                }
                has_position = true;
            }
            "pickable" if !has_pickable
                && capabilities.iter().any(|cap| cap == super::age_resources::CAP_AGE3D_INTERACTION_CAMERA) =>
            {
                has_pickable = true;
            }
            "pbr" if pbr_material.is_none() => {
                let ExprKind::Var(id) = &attr.value.kind else {
                    return Err(text_diag("source.age.pbr-material", "pbr must name a material row", attr.value.span));
                };
                pbr_material = Some(if id.name == "imported" {
                    AgePbrMaterialBinding::Imported
                } else {
                    AgePbrMaterialBinding::Named(id.name.clone())
                });
            }
            field if super::age_resources::clip_attr_kind(field).is_some()
                && clip_fields.insert(field) =>
            {
                if !capabilities.iter().any(|cap| cap == super::age_resources::CAP_AGE3D_TRANSFORM_CLIPS) {
                    return Err(text_diag(
                        "source.age.clip-capability",
                        "clip playback requires age3d.transform-clips.v1",
                        attr.span,
                    ));
                }
            }
            other => {
                return Err(text_diag(
                    "source.age.scene-asset-attr",
                    format!("`{other}` is repeated or unavailable on a scene asset row"),
                    attr.span,
                ));
            }
        }
    }
    let has_clip = clip_fields.contains("clip");
    if (!clip_fields.is_empty() && !has_clip)
        || clip_fields.contains("seek") != clip_fields.contains("seek_serial")
    {
        return Err(text_diag(
            "source.age.clip-fields",
            "playback fields require clip; seek and seek_serial must be present together",
            row.span,
        ));
    }
    match (has_asset, instance) {
        (true, Some((instance, instance_span))) => Ok(AgeSceneAssetProjection {
            instance,
            instance_span,
            has_position,
            has_clip,
            pbr_material,
        }),
        _ => Err(text_diag(
            "source.age.scene-asset-attr",
            "a scene asset row requires asset and instance",
            row.span,
        )),
    }
}

fn resolve_tilemap_projection(
    row: &crate::source::age_component::ComponentSceneInstance,
    model: &[crate::source::age_component::ComponentField],
) -> Result<AgeTileMapProjection, Vec<Diagnostic>> {
    let attr = |key| row.attrs.iter().find(|attr| attr.key == key);
    let required = |key| {
        attr(key).ok_or_else(|| {
            vec![text_diag(
                "source.age.tilemap-attr",
                format!("tilemap row `{}` requires `{key}`", row.name),
                row.span,
            )]
        })
    };
    let integer = |attr: &crate::source::age_component::ComponentSceneAttr| {
        scene_value_cpu(&attr.value)
            .as_int()
            .and_then(|n| i32::try_from(n).ok())
            .ok_or_else(|| {
                vec![text_diag(
                    "source.age.tilemap-integer",
                    format!("tilemap `{}` requires a signed 32-bit integer", attr.key),
                    attr.value.span,
                )]
            })
    };

    required("asset")?;
    let layer_attr = required("layer")?;
    let layer = match integer(layer_attr)? {
        layer @ 0..=1 => layer as u8,
        _ => {
            return Err(vec![text_diag(
                "source.age.tilemap-layer",
                "tilemap layer must be 0 or 1".to_owned(),
                layer_attr.value.span,
            )])
        }
    };
    let order = attr("order").map(integer).transpose()?.unwrap_or_default();
    let camera = required("camera_x")?;
    let camera_x = match &camera.value.kind {
        ExprKind::Field { base, name } if matches!(&base.kind, ExprKind::Var(id) if id.name == "self") =>
        {
            let valid = model.iter().any(|field| {
                field.name == name.name
                    && matches!(field.ty.as_str(), "int" | "i32")
                    && field.collection_type.is_none()
            });
            if !valid {
                return Err(vec![text_diag(
                    "source.age.tilemap-camera",
                    format!(
                        "tilemap camera_x requires an int model field, got `.{}`",
                        name.name
                    ),
                    camera.value.span,
                )]);
            }
            AgeTileMapCamera::ModelField(name.name.clone())
        }
        _ => AgeTileMapCamera::Constant(integer(camera)?),
    };
    Ok(AgeTileMapProjection {
        layer,
        order,
        camera_x,
    })
}

/// 从 `module_key` 的导入（可沿 `pub use` 重导出链）找到**真正声明** `name` 的模块。
///
/// 只跟随 `reexport` 的导入（第一跳除外）：`mid` 的私有导入不应让 `main` 看见它。
/// 深度上限防御环（环本身是绑定期问题，这里只保证不递归爆栈）。
fn imported_node_origin(
    own: &std::collections::BTreeMap<&str, std::collections::BTreeSet<&str>>,
    bound: &super::packages::BoundPackages,
    module_key: &str,
    name: &str,
    depth: u32,
    via_reexport_only: bool,
) -> Option<String> {
    if depth == 0 {
        return None;
    }
    // 该模块自己声明了它 → 就是声明地。
    if own.get(module_key).is_some_and(|s| s.contains(name)) {
        return Some(module_key.to_string());
    }
    let unit = bound.units.get(module_key)?;
    let pkg = module_key
        .split_once("::")
        .map(|(p, _)| p)
        .unwrap_or(module_key);
    for imp in &unit.imports {
        if imp.bound_name() != name || (via_reexport_only && !imp.reexport) {
            continue;
        }
        let origin = match imp.path.len() {
            2 => format!("{pkg}::{}", imp.path[0]),
            3 => format!("{}::{}", imp.path[0], imp.path[1]),
            _ => continue,
        };
        if let Some(found) =
            imported_node_origin(own, bound, origin.as_str(), name, depth - 1, true)
        {
            return Some(found);
        }
    }
    None
}

/// PLAN-981（IF-981-ORIGINAL）：场景 `material:`/`tint:` 的**资源引用**检查。
///
/// 这是存在性/可见性 + 端口类型问题，**不是**值类型推断：
/// - 引用必须解析到一个已声明的模块全局（`let x = material2d.color(...)` 降级出的
///   const），否则是 `source.age.scene-resource-unknown`；
/// - 该全局的声明类型必须是 AGE 端口（`Material2D`/`Mesh2D`），否则是
///   `source.age.scene-resource-type`——不是"随便一个常量都能当资源"。
///
/// 判据用 binder 自己的事实（`globals` + 符号命名规则），不重复实现可见性。
fn check_scene_resource_refs(
    bound: &super::packages::BoundPackages,
    packaged: &[PackagedAgeComponent],
) -> Result<
    std::collections::BTreeMap<(String, String), Vec<AgeResolvedResourceRef>>,
    Vec<Diagnostic>,
> {
    let mut out: std::collections::BTreeMap<(String, String), Vec<AgeResolvedResourceRef>> =
        std::collections::BTreeMap::new();
    for comp in packaged {
        for row in &comp.node.view.scene_components {
            for attr in &row.attrs {
                // 用**同一张**属性分类表决定哪些属性是资源引用；此前这里硬编码
                // `material|tint`，于是 3D 的 `model:`/2D 的 `mesh:` 被整段跳过——
                // 不存在的资源名也因此静默通过（实测）。
                if super::age_resources::scene_attr_value_kind(&row.kind, &attr.key)
                    != Some(super::age_resources::AttrValueKind::ResourceRef)
                {
                    continue;
                }
                // 引用形状（实测）：限定写法是 `Field { base: Var(ns), name }`，
                // 裸写法是 `Var`。其它形状**必须具名拒绝**——此前这里是 `_ => continue`，
                // 于是 `resources.nope.clone()`、`nope()`、`resources.nope.deep` 这类
                // 方法/字段链里的未知资源**从未被存在性检查**（复审 B6）。
                let (module_spelling, symbol_spelling) = match &attr.value.kind {
                    super::ast::ExprKind::Field { base, name } => match &base.kind {
                        super::ast::ExprKind::Var(id) => (Some(id.name.clone()), name.name.clone()),
                        // 深链（`a.b.c`）：根不是简单模块名，按非引用拒绝。
                        _ => {
                            return Err(vec![text_diag(
                                "source.age.scene-resource",
                                format!(
                                    "`{key}` must name a resource directly \
                                     (`<module>.<symbol>` or an imported symbol), not a chained \
                                     expression",
                                    key = attr.key
                                ),
                                flat_to_module(&bound_sources(bound), attr.span),
                            )]);
                        }
                    },
                    super::ast::ExprKind::Var(id) => (None, id.name.clone()),
                    // 方法调用 / 任意计算值：不是可解析的资源引用。
                    _ => {
                        return Err(vec![text_diag(
                            "source.age.scene-resource",
                            format!(
                                "`{key}` must name a resource (`<module>.<symbol>` or an imported \
                                 symbol); a computed value is not a resource reference",
                                key = attr.key
                            ),
                            flat_to_module(&bound_sources(bound), attr.span),
                        )]);
                    }
                };
                // 作者原拼写（含限定词）：消费者复核引用时看到的就是它。
                let spelling = match module_spelling.as_deref() {
                    Some(m) => format!("{m}.{symbol_spelling}"),
                    None => symbol_spelling.clone(),
                };
                let mut push_ref = |target: AgeResourceTarget| {
                    out.entry((comp.module.clone(), comp.node.name.name.clone()))
                        .or_default()
                        .push(AgeResolvedResourceRef {
                            row: row.name.clone(),
                            attr: attr.key.clone(),
                            spelling: spelling.clone(),
                            target,
                            span: attr.span,
                        });
                };
                // `material: tint` 里的 `tint` 是**本 node 自己的参数**——它不是
                // 模块全局资源，但它**仍然必须**是该位置期望的端口类型。此前这里
                // 无条件 `continue`，于是 `node Disc(tint: int)` 把一个整数塞进
                // `Material2D` 位也无人过问（复审 B4）。
                let is_scene_asset = super::age_resources::attr_port(&row.kind, &attr.key)
                    == Some(super::age_resources::SCENE_ASSET_PORT);
                if let Some(param) = comp.node.params.iter().find(|p| {
                    p.name == symbol_spelling && (!is_scene_asset || module_spelling.is_none())
                }) {
                    if is_scene_asset {
                        return Err(vec![text_diag(
                            "source.age.scene-asset-binding",
                            "asset requires a module scene3d.load declaration",
                            flat_to_module(&bound_sources(bound), attr.value.span),
                        )]);
                    }
                    if let Some(want) =
                        super::age_resources::attr_port(row.kind.as_str(), &attr.key)
                    {
                        if param.ty != want {
                            return Err(vec![text_diag(
                                "source.age.scene-resource-type",
                                format!(
                                    "`{key}` on `{elem}` requires a `{want}` resource, but the \
                                     node parameter `{name}` is declared `{ty}`",
                                    key = attr.key,
                                    elem = row.kind,
                                    name = param.name,
                                    ty = param.ty
                                ),
                                flat_to_module(&bound_sources(bound), param.ty_span),
                            )]);
                        }
                    }
                    push_ref(AgeResourceTarget::Param {
                        name: param.name.clone(),
                        port: param.ty.clone(),
                    });
                    continue;
                }
                // 找声明：**必须**尊重导入可见性。
                //
                // B5 修了限定词的硬编码通配（`m == "resources"`），但裸名路径仍是
                // 按全项目 `bound.globals` 匹配——于是"某个从未被本模块导入的模块里
                // 恰好有同名资源"也能通过。这与场景元素种类那条（B3）是**同一缺陷类**：
                // 用全项目名字集代替导入集。实测：无 `use` 时 `material: red` 与
                // `material: assets.red` 都 ACCEPTED。
                //
                // 现在两条路径都要求：声明所在模块 == 本模块，或本模块**确实导入**了
                // 这个资源符号（`PackageImport::bound_name()`）。
                let this_module = comp.module.as_str();
                // `GlobalDecl.module` 是**短模块名**（`main`），而 `comp.module` 是
                // `pkg::mod` 键。比较前先归一，否则"本模块自己的资源"会被误判成
                // "别的模块且未导入"（实测：`let ship = model3d.glb(...)` 与使用它的
                // 场景行同在一个模块，却报 `scene-resource-invisible`）。
                let this_short = this_module
                    .split_once("::")
                    .map(|(_, m)| m)
                    .unwrap_or(this_module);
                let imported_names: std::collections::BTreeSet<&str> = bound
                    .units
                    .get(this_module)
                    .map(|u| u.imports.iter().map(|i| i.bound_name()).collect())
                    .unwrap_or_default();
                // 限定写法的可见性必须核到**限定词所指的那个模块**。
                //
                // 只按裸名导入集判会放行跨模块冒名：实测 `use res1: red` +
                // `material: res2.red`（res2 从未被导入，只是它也有个 `red`）
                // 会被接受——因为导入集里有裸名 `red`。导入路径的首段（2 段
                // `mod.item`）或中段（3 段 `pkg.mod.item`）就是来源模块。
                let imports_of_this_module = bound
                    .units
                    .get(this_module)
                    .map(|u| u.imports.as_slice())
                    .unwrap_or(&[]);
                let imported_from = |m: &str, symbol: &str| {
                    imports_of_this_module.iter().any(|i| {
                        let origin = match i.path.len() {
                            2 => Some(i.path[0].as_str()),
                            3 => Some(i.path[1].as_str()),
                            _ => None,
                        };
                        origin == Some(m) && i.bound_name() == symbol
                    })
                };
                let visible = match module_spelling.as_deref() {
                    Some(m) => imported_from(m, &symbol_spelling),
                    None => imported_names.contains(symbol_spelling.as_str()),
                };
                let found = bound.globals.iter().find(|(sym, decl)| {
                    if decl.name != symbol_spelling || !sym.starts_with('g') {
                        return false;
                    }
                    // 限定写法：限定词必须就是声明所在模块（短名或全键均可）。
                    if let Some(m) = module_spelling.as_deref() {
                        if decl.module != m && Some(decl.module.as_str()) != Some(this_short) {
                            return false;
                        }
                    }
                    // 可见性：本模块自有的资源，或**本模块确实从该来源导入**的名字。
                    decl.module == this_short || decl.module == this_module
                        || (visible && (!is_scene_asset || imported_from(&decl.module, &symbol_spelling)))
                });
                let Some((_sym, decl)) = found else {
                    // 区分"根本不存在"与"存在但本模块没导入"——979 V-10 要求两类
                    // 诊断**互斥可辨**，不能用一个笼统的 "unknown" 混过去。
                    let exists_elsewhere = bound.globals.values().any(|d| {
                        d.name == symbol_spelling
                            && module_spelling.as_deref().is_none_or(|m| d.module == m)
                    });
                    let (code, msg) = if exists_elsewhere {
                        (
                            "source.age.scene-resource-invisible",
                            format!(
                                "`{key}` references `{symbol_spelling}`, which is declared in \
                                 another module that `{this_module}` does not import; \
                                 add a `use` for it",
                                key = attr.key
                            ),
                        )
                    } else {
                        (
                            "source.age.scene-resource-unknown",
                            format!(
                                "`{key}` references `{symbol_spelling}`, which is not a declared \
                                 resource in this project",
                                key = attr.key
                            ),
                        )
                    };
                    return Err(vec![text_diag(
                        code,
                        msg,
                        flat_to_module(&bound_sources(bound), attr.span),
                    )]);
                };
                // 声明类型必须是 AGE 端口，且必须是**该属性该场景行该有的那个端口**。
                // 只验"是某个端口"不够：`model3d` 的 `model:` 收 `Model3D`，把颜色资源
                // `Material2D` 绑上去必须被拒（实测曾静默通过）。
                let ty_name = match &decl.ty.kind {
                    super::ast::TypeRef::Record(id) => id.name.clone(),
                    _ => String::new(),
                };
                if !super::age_resources::is_port_type(&ty_name) {
                    return Err(vec![text_diag(
                        "source.age.scene-resource-type",
                        format!(
                            "`{key}` references `{symbol_spelling}`, whose type is not an AGE \
                             resource port (expected Material2D or Mesh2D)",
                            key = attr.key
                        ),
                        flat_to_module(&bound_sources(bound), attr.span),
                    )]);
                }
                if let Some(want) = super::age_resources::attr_port(row.kind.as_str(), &attr.key) {
                    if ty_name != want {
                        return Err(vec![text_diag(
                            "source.age.scene-resource-type",
                            format!(
                                "`{key}` on `{elem}` requires a `{want}` resource, but \
                                 `{symbol_spelling}` is a `{ty_name}`",
                                key = attr.key,
                                elem = row.kind
                            ),
                            flat_to_module(&bound_sources(bound), attr.span),
                        )]);
                    }
                }
                if ty_name == super::age_resources::SCENE_ASSET_PORT {
                    let valid = decl.init.as_ref().is_some_and(|init| {
                        matches!(&init.kind, ExprKind::MethodCall { recv, name, args, .. }
                            if matches!(&recv.kind, ExprKind::Var(namespace) if namespace.name == "scene3d")
                                && name.name == "load"
                                && matches!(args.as_slice(), [arg] if matches!(
                                    arg,
                                    super::ast::Arg::Pos(Expr { kind: ExprKind::StrLit(path), .. })
                                    | super::ast::Arg::MovePos(Expr { kind: ExprKind::StrLit(path), .. })
                                    | super::ast::Arg::Named { value: Expr { kind: ExprKind::StrLit(path), .. }, .. }
                                    if !path.is_empty())))
                    });
                    if !valid {
                        return Err(vec![text_diag(
                            "source.age.scene-asset-binding",
                            "asset requires a direct scene3d.load with one nonempty path literal",
                            flat_to_module(&bound_sources(bound), attr.value.span),
                        )]);
                    }
                }
                push_ref(AgeResourceTarget::Resource {
                    module: super::packages::unit_key(&decl.package, &decl.module),
                    name: decl.name.clone(),
                    port: ty_name,
                });
            }
        }
    }
    Ok(out)
}

/// PLAN-981（IF-981-ORIGINAL）：从 binder 的全局事实里取出**具名 AGE 资源**。
///
/// 判据是初值本身：`material2d.color(r,g,b,a)` / `mesh2d.*` 这类服务调用，端口
/// 类型即其返回端口。分量只收**字面量**（含一元负号）；非字面量不猜、留空。
///
/// 注意：这里 `continue` 掉的是**非资源**全局（普通常量/store），不是丢弃——凡是
/// 被场景行当作资源引用的名字，都由 `check_scene_resource_refs` 先确认为端口类型，
/// 因此必然在本表里出现（否则那条检查会报 `scene-resource-type`）。
fn collect_age_resources(bound: &super::packages::BoundPackages) -> Vec<AgeResource> {
    let mut out = Vec::new();
    for decl in bound.globals.values() {
        let Some(init) = &decl.init else { continue };
        let super::ast::ExprKind::MethodCall {
            recv, name, args, ..
        } = &init.kind
        else {
            continue;
        };
        let super::ast::ExprKind::Var(ns) = &recv.kind else {
            continue;
        };
        let dotted = format!("{}.{}", ns.name, name.name);
        let (port, symbol_id) = match super::age_resources::lookup(&dotted) {
            Some(op) => (op.result_port, op.symbol),
            None => match super::age_resources::gfx_lookup(&dotted) {
                Some(op) if matches!(op.symbol, super::age_resources::TILE_MAP_LOAD_SYMBOL | super::age_resources::SCENE_ASSET_LOAD_SYMBOL) =>
                    (op.result_port_name().expect("asset constructors return a port"), op.symbol),
                _ => continue,
            },
        };
        // 实参**逐位**解码（轮 46）。
        //
        // 此前具名实参被整体 `continue`、非字面量实参被跳过且不留位——于是
        // `material2d.color(base.r, 0.3, 0.2, 0.5)` 得到 `[0.3, 0.2, 0.5]`，消费者
        // 会读成 r=0.3,g=0.2,b=0.5，**静默错位**；`material2d.color(r: 0.9, …)`
        // 则得到空表。共享调用检查按**书写序**把实参与声明参数对齐（具名实参也
        // 不按名字重排），所以本表同样按书写序取值，不猜。
        let mut decoded = Vec::with_capacity(args.len());
        for a in args {
            let e = match a {
                super::ast::Arg::Pos(x) | super::ast::Arg::MovePos(x) => x,
                super::ast::Arg::Named { value, .. } => value,
            };
            decoded.push(resource_arg(e));
        }
        // `components` 只在**全部**实参都是 f32 字面量时才是完整列表；否则为空，
        // 逐位事实看 `args`。不给局部列表——那会让消费者把第 2 个分量当第 1 个。
        let components: Vec<f32> = if decoded
            .iter()
            .all(|a| matches!(a, AgeResourceArg::Float(_)))
        {
            decoded
                .iter()
                .filter_map(|a| match a {
                    AgeResourceArg::Float(v) => Some(*v),
                    _ => None,
                })
                .collect()
        } else {
            Vec::new()
        };
        // `symbol` 只在"恰好一个字符串实参"时给出（`model3d.glb(path)`）；多实参
        // 或名字实参下不再用最后一个字符串冒充整条构造。
        let symbol = match decoded.as_slice() {
            [AgeResourceArg::Str(s)] => Some(s.clone()),
            _ => None,
        };
        let path_span = if symbol.is_some() {
            args.first().map(|arg| {
                let value = match arg {
                    super::ast::Arg::Pos(value) | super::ast::Arg::MovePos(value) => value,
                    super::ast::Arg::Named { value, .. } => value,
                };
                flat_to_module(&bound_sources(bound), value.span)
            })
        } else {
            None
        };
        let arity = decoded.len();
        out.push(AgeResource {
            path_span,
            name: decl.name.clone(),
            module: super::packages::unit_key(&decl.package, &decl.module),
            port: port.to_string(),
            op: symbol_id.to_string(),
            arity,
            args: decoded,
            components,
            symbol,
        });
    }
    out.sort_by(|a, b| (&a.module, &a.name).cmp(&(&b.module, &b.name)));
    out
}

/// 一个构造器实参的逐位事实（不猜：认不出就 `Unresolved`，但**位置不丢**）。
fn resource_arg(e: &super::ast::Expr) -> AgeResourceArg {
    if let Some(v) = f32_literal(e) {
        return AgeResourceArg::Float(v);
    }
    match &e.kind {
        super::ast::ExprKind::StrLit(text) => AgeResourceArg::Str(text.clone()),
        // 名字实参（模块常量/参数引用）：记末段拼写，值由后续检查/后端求。
        super::ast::ExprKind::Var(id) => AgeResourceArg::Symbol(id.name.clone()),
        _ => AgeResourceArg::Unresolved,
    }
}

/// 表达式的 f32 字面量值（`0.9` 或 `-45.0`）；非字面量返回 `None`（不猜）。
fn f32_literal(e: &super::ast::Expr) -> Option<f32> {
    use super::ast::{ExprKind, TypeWord, UnaryOp};
    match &e.kind {
        ExprKind::TypedLit {
            ty: TypeWord::Float,
            bits,
        } => Some(f32::from_bits(*bits as u32)),
        ExprKind::Unary {
            op: UnaryOp::Neg,
            operand,
        } => f32_literal(operand).map(|v| -v),
        _ => None,
    }
}

/// 描述里的叶角色汇总（最小资源要求面；本切片不申请运行时资源）。
pub fn component_roles(description: &AgePackageDescription) -> Vec<&str> {
    let mut out = vec!["node", "view", "text"];
    for c in &description.components {
        // B-LANGUAGE-I（AGE-L02）：每个出现的成员槽位角色都产生事实行。
        for m in &c.members {
            let label = member_role_label(&m.role);
            if !out.contains(&label) {
                out.push(label);
            }
        }
        // B-LANGUAGE-I（AGE-L02）：`design` 条目进入事实面。
        if !c.design.is_empty() && !out.contains(&"design") {
            out.push("design");
        }
        // B-LANGUAGE-I（AGE-L01）：`msg` 变体进入事实面（有变体即产生该行）。
        if !c.messages.is_empty() && !out.contains(&"msg") {
            out.push("msg");
        }
        for t in &c.texts {
            if !out.contains(&t.role.as_str()) {
                out.push(&t.role);
            }
        }
    }
    out
}

/// 未使用但保留口径的类型别名（与 979 描述面同形，便于消费端统一处理）。
pub type AgePackageViewOut = ComponentViewOut;
/// 同上（组件候选面的共享类型）。
pub type AgePackageNode = ComponentNode;
/// 同上（受检文本面的共享类型）。
pub type AgePackageTextOut = ComponentText;

/// 差额表 #1b/#6b（PLAN-981）：query token 失效语义的**语言侧缝**——同一
/// callback（每个 fn，含脱糖后的隐藏 handler fn）内，第二次 `query2d.*` 调用
/// 使**先前**的 query 结果绑定失效（021 fault 13 语义）；此后读旧 token
/// 具名拒。静态近似：源序走查 + 单调 generation；分支/循环保守处理（循环
/// 体内的 query 同样使外层旧 token 失效——二次迭代语义）。宿主车道的动态
/// stale 判定（真实 fault 13 载荷）归 UI058 消费同一语义。
fn check_query_token_staleness(bound: &super::packages::BoundPackages) -> Option<Diagnostic> {
    for unit in bound.units.values() {
        for item in &unit.program.items {
            let Item::Fn(f) = item else { continue };
            let mut w = QueryTokenWalk::default();
            if let Some(d) = w.block(&f.body) {
                return Some(d);
            }
        }
    }
    None
}

#[derive(Default)]
struct QueryTokenWalk {
    gen: u32,
    tokens: std::collections::BTreeMap<String, u32>,
}

fn is_query2d_call(e: &Expr) -> bool {
    matches!(&e.kind,
        ExprKind::MethodCall { recv, name, .. }
            if matches!(&recv.kind, ExprKind::Var(id) if id.name == "query2d")
                && matches!(name.name.as_str(), "segment" | "sweep"))
}

impl QueryTokenWalk {
    fn stale_read(&self, id: &Ident) -> Option<Diagnostic> {
        if let Some(bound_gen) = self.tokens.get(&id.name) {
            if *bound_gen < self.gen {
                return Some(text_diag(
                    "source.age.query-token-stale",
                    format!(
                        "`{}` holds a query token from before the latest query in this callback; \
                         the second query invalidated it (021 fault 13 semantics) — re-query and \
                         read within the same segment",
                        id.name
                    ),
                    id.span,
                ));
            }
        }
        None
    }

    fn arg(&mut self, a: &super::ast::Arg) -> Option<Diagnostic> {
        match a {
            super::ast::Arg::Pos(e) | super::ast::Arg::MovePos(e) => self.expr(e),
            super::ast::Arg::Named { value, .. } => self.expr(value),
        }
    }

    fn expr(&mut self, e: &Expr) -> Option<Diagnostic> {
        match &e.kind {
            ExprKind::Var(id) => self.stale_read(id),
            ExprKind::MethodCall {
                recv,
                name: _,
                args,
                ..
            } => {
                for a in args {
                    if let Some(d) = self.arg(a) {
                        return Some(d);
                    }
                }
                if let Some(d) = self.expr(recv) {
                    return Some(d);
                }
                if is_query2d_call(e) {
                    self.gen += 1;
                }
                None
            }
            ExprKind::Method { recv, args, .. } => {
                for a in args {
                    if let Some(d) = self.arg(a) {
                        return Some(d);
                    }
                }
                self.expr(recv)
            }
            ExprKind::Call { args, .. } | ExprKind::ConstCall { args, .. } => {
                for a in args {
                    if let Some(d) = self.arg(a) {
                        return Some(d);
                    }
                }
                None
            }
            ExprKind::CallValue { callee, args } => {
                if let Some(d) = self.expr(callee) {
                    return Some(d);
                }
                for a in args {
                    if let Some(d) = self.arg(a) {
                        return Some(d);
                    }
                }
                None
            }
            ExprKind::Field { base, .. } => self.expr(base),
            ExprKind::Index { base, index } => {
                if let Some(d) = self.expr(base) {
                    return Some(d);
                }
                self.expr(index)
            }
            ExprKind::Binary { lhs, rhs, .. } => {
                if let Some(d) = self.expr(lhs) {
                    return Some(d);
                }
                self.expr(rhs)
            }
            ExprKind::Unary { operand, .. } => self.expr(operand),
            ExprKind::TupleLit(xs) | ExprKind::ArrayLit(xs) => {
                for x in xs {
                    if let Some(d) = self.expr(x) {
                        return Some(d);
                    }
                }
                None
            }
            ExprKind::TextDisplay(x)
            | ExprKind::Await(x)
            | ExprKind::Go(x)
            | ExprKind::Propagate { inner: x }
            | ExprKind::HashExpr { expr: x } => self.expr(x),
            ExprKind::UnwrapOr { inner, fallback } => {
                if let Some(d) = self.expr(inner) {
                    return Some(d);
                }
                self.expr(fallback)
            }
            ExprKind::Range { start, end, .. } => {
                if let Some(d) = self.expr(start) {
                    return Some(d);
                }
                self.expr(end)
            }
            ExprKind::CtorNamed { fields, .. } => {
                for f in fields {
                    if let Some(d) = self.expr(&f.value) {
                        return Some(d);
                    }
                }
                None
            }
            ExprKind::ObjectLit { fields } => {
                for f in fields {
                    if let Some(d) = self.expr(&f.value) {
                        return Some(d);
                    }
                }
                None
            }
            ExprKind::GridLit { rows, .. } => {
                for r in rows {
                    for x in r {
                        if let Some(d) = self.expr(x) {
                            return Some(d);
                        }
                    }
                }
                None
            }
            ExprKind::IsExpr { scrutinee, .. } => self.expr(scrutinee),
            ExprKind::Closure { body, .. } => match body.as_ref() {
                super::ast::ClosureBody::Expr(e) => self.expr(e),
                super::ast::ClosureBody::Block(b) => self.block(b),
            },
            // 叶子/类型形/借用形：无子表达式。
            _ => None,
        }
    }

    fn block(&mut self, b: &Block) -> Option<Diagnostic> {
        for s in &b.stmts {
            match s {
                Stmt::Let { name, value, .. } => {
                    if let Some(d) = self.expr(value) {
                        return Some(d);
                    }
                    if is_query2d_call(value) {
                        self.tokens.insert(name.name.clone(), self.gen);
                    }
                }
                Stmt::LetDestruct { names, value, .. } => {
                    if let Some(d) = self.expr(value) {
                        return Some(d);
                    }
                    if is_query2d_call(value) {
                        for n in names {
                            self.tokens.insert(n.name.clone(), self.gen);
                        }
                    }
                }
                Stmt::Assign { target, value, .. } => {
                    if let Some(d) = self.expr(value) {
                        return Some(d);
                    }
                    // 重绑（含非 query 初值）刷新该名字的 generation——变量
                    // 不再持有旧 token。
                    self.tokens.insert(target.base.name.clone(), self.gen);
                }
                Stmt::IndexAssign(ia) => {
                    if let Some(d) = self.expr(&ia.index) {
                        return Some(d);
                    }
                    if let Some(d) = self.expr(&ia.value) {
                        return Some(d);
                    }
                }
                Stmt::ExprStmt { value, .. } | Stmt::Return { value, .. } => {
                    if let Some(d) = self.expr(value) {
                        return Some(d);
                    }
                }
                Stmt::Hold { body, .. } => {
                    if let Some(d) = self.block(body) {
                        return Some(d);
                    }
                }
                Stmt::If {
                    cond, then, els, ..
                } => {
                    if let Some(d) = self.expr(cond) {
                        return Some(d);
                    }
                    if let Some(d) = self.block(then) {
                        return Some(d);
                    }
                    if let Some(e) = els {
                        if let Some(d) = self.block(e) {
                            return Some(d);
                        }
                    }
                }
                Stmt::While { cond, body, .. } => {
                    if let Some(d) = self.expr(cond) {
                        return Some(d);
                    }
                    if let Some(d) = self.block(body) {
                        return Some(d);
                    }
                }
                Stmt::Loop { body, .. } => {
                    if let Some(d) = self.block(body) {
                        return Some(d);
                    }
                }
                Stmt::ForIn { iter, body, .. } => {
                    if let Some(d) = self.expr(iter) {
                        return Some(d);
                    }
                    if let Some(d) = self.block(body) {
                        return Some(d);
                    }
                }
                Stmt::Break { .. } | Stmt::Continue { .. } => {}
                // 匹配/尝试语句暂不在本缝内（直线/分支/循环主路径已闭；
                // 见计划 §9 记录的近似边界）。
                _ => {}
            }
        }
        None
    }
}

#[cfg(test)]
mod package_event_program_tests {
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

    fn caps() -> Vec<String> {
        [
            "ac.runtime.text.v1",
            "json.value/1",
            crate::source::packages::PACKAGES_CAPABILITY,
        ]
        .iter()
        .map(|c| c.to_string())
        .collect()
    }

    #[test]
    fn a_package_component_compiles_through_the_event_tail() {
        let checked = compile_age_package_event_program(
            &units(),
            "app::app",
            LegacyWidgetAlias::Accept,
            &caps(),
            None,
            true,
        )
        .unwrap_or_else(|ds| panic!("package event program: {ds:?}"));
        assert_eq!(checked.fields.len(), 1);
        assert_eq!(checked.cell_names.len(), 1);
        assert_eq!(checked.text_leaf_count, 1);
        assert!(!checked.input_hash.is_empty());
        assert!(checked.checked.module_globals().is_some());
    }

    // PLAN-1097 T-03b P-03: the derived list cell is emitted after binding,
    // and its placeholder (`List<Record>.new()`) plus a record constructor in
    // a handler body carry the *source* name. The binder declared the record
    // under its symbol, so without the declared-name rewrite these appended
    // items fail `no type named BoardRow in this module`.
    const STORE_RECORD_ENTRY: &str = r#"
type BoardRow {
    x int
    y int
}
widget App {
    model {
        st_board []BoardRow = []
    }
    on {
        .Init -> {
        }
    }
    view {
        text "board"
    }
}
"#;

    #[test]
    fn a_derived_record_list_cell_names_the_bound_record_symbol() {
        let units = vec![PackageModuleInput {
            package: "app".to_string(),
            version: "0.1.0".to_string(),
            id: "app".to_string(),
            source: STORE_RECORD_ENTRY.to_string(),
            provider: None,
        }];
        compile_age_package_event_program(
            &units,
            "app::app",
            LegacyWidgetAlias::Accept,
            &caps(),
            None,
            true,
        )
        .unwrap_or_else(|ds| panic!("derived record-list cell: {ds:?}"));
    }

    // PLAN-1097 T-03b: a `{ … }` literal pushed into a `[]Record` model list
    // is a fresh construction of that record (016's `cells.push({ … })`).
    // The AGE execution face erases the values to Dyn; each is materialized at
    // the declared field type and a borrowed `str` is owned.
    const OBJECT_PUSH_ENTRY: &str = r#"
type Row {
    x int
    label str
}
widget App {
    msg { Add }
    model {
        rows []Row = []
    }
    on {
        .Add -> {
            .rows.push({ x: 1, label: "a" })
        }
    }
    view {
        text "x"
    }
}
"#;

    #[test]
    fn publishing_a_list_to_the_model_snapshots_the_local() {
        let copies = |target: &str| {
            let source = r#"
widget App {
    model {
        var history []int = []
        var count int = 0
    }
    msg Msg { Init }
    on {
        .Init -> {
            var next []int = []
            var other []int = []
            next.push(7)
            TARGET = next
            next.push(9)
            .count = next.len()
        }
    }
    view { text "ok" }
}
"#;
            let input = PackageModuleInput {
                package: "app".into(),
                id: "app".into(),
                version: "0.1.0".into(),
                source: source.replace("TARGET", target),
                provider: None,
            };
            let program = compile_age_package_event_program(
                &[input], "app::app", LegacyWidgetAlias::Accept, &caps(), None, true,
            ).unwrap_or_else(|ds| panic!("list publication: {ds:?}"));
            program.checked.bundle().modules.iter()
                .flat_map(|m| &m.bodies)
                .flat_map(|b| &b.exprs)
                .filter(|e| matches!(e.kind, crate::hir::ExprKind::OwnedClone { .. }))
                .count()
        };
        // Local-to-local assignment remains a move, still checked by MIR.
        assert_eq!(copies(".history"), copies("other") + 1);
    }

    #[test]
    fn static_nested_dispatch_shares_checked_entries_and_preserves_catches() {
        let source = r#"
widget App {
    model {
        var n int = 3
        var title str = "hello"
        var words List = []
    }
    msg Msg { Run(int), Via(int), Update(int), Guard(int) }
    on {
        .Run(v) -> {
            .n = v
            .Via(.n + 1)
            .Via(.n + 2)
            .title = .title + "!"
        }
        .Via(v) -> { .Update(v) }
        .Update(v) -> {
            .n = .n + v
            .words.push("中")
            var xs List = [11, 22]
            var value int = xs[v]
            .n = value
        }
        .Guard(v) -> {
            try { .Update(v) } catch { .n = .n + 10 }
        }
    }
    view { text .title {} }
}
"#;
        let compile = |code: &str| {
            let input = [PackageModuleInput {
                package: "app".into(),
                id: "app".into(),
                version: "0.1.0".into(),
                source: code.into(),
                provider: None,
            }];
            compile_static_age_package_events(
                &input, "app::app", LegacyWidgetAlias::Accept, &caps(), None,
            )
        };
        for text in [source.to_owned(), format!("{source}\n// __age_state_0_title")] {
            let (program, _) = compile(&text).unwrap_or_else(|ds| panic!("{ds:?}"));
            assert!(program.absent_handlers.is_empty());
            assert_eq!(program.fields.len(), 3);
            let name = |msg: &str| {
                &program.handlers.iter().find(|h| h.msg == msg).unwrap().def_id
            };
            let calls = |caller: &str, target: &str| {
                program.checked.bundle().modules.iter().map(|m| {
                    m.bodies.iter()
                        .filter(|body| m.defs[body.owner.0 as usize].id_text == *name(caller))
                        .flat_map(|body| body.exprs.iter())
                        .filter(|expr| matches!(expr.kind, crate::hir::ExprKind::Call { callee, .. }
                            if m.defs[callee.0 as usize].id_text == *name(target)))
                        .count()
                }).sum::<usize>()
            };
            assert_eq!(calls("Run", "Via"), 2);
            assert_eq!(calls("Via", "Update"), 1);
            // A catch can observe writes before the failing expression.
            assert_eq!(calls("Guard", "Update"), 0);
        }
        let invalid = source.replace("= \"hello\"", "= UnknownTitle()");
        let errors = compile(&invalid).err().expect("all sibling initializers must bind");
        assert!(errors.iter().any(|d| d.message.contains("UnknownTitle")));
    }

    #[test]
    fn static_dispatch_shares_only_quiet_request_resets() {
        let source = r#"
widget App {
    model {
        var n int = 3
        var label str = "inner"
        var info str = ""
    }
    msg Msg { Run, Via, Focus, Quiet, Read, Echo(str) }
    on {
        .Run() -> {
            .Via()
            .Quiet()
        }
        .Via() -> { .Focus() }
        .Focus() -> {
            ui.focus(.label)
            .Echo("inner")
        }
        .Quiet() -> { .info = .label + "!" }
        .Read() -> {
            .n = .n + 1
            .Quiet()
            .info = .info + "?"
        }
    }
    view { text .label {} }
}
"#;
        let input = [PackageModuleInput {
            package: "app".into(),
            id: "app".into(),
            version: "0.1.0".into(),
            source: source.into(),
            provider: None,
        }];
        let (program, _) = compile_static_age_package_events(
            &input, "app::app", LegacyWidgetAlias::Accept, &caps(), None,
        ).unwrap_or_else(|ds| panic!("{ds:?}"));
        assert!(program.absent_handlers.is_empty());
        assert_eq!(program.handlers.len(), 5);
        assert_eq!(program.fields.len(), 5);
        let calls = |owner: &str| {
            program.checked.bundle().modules.iter().flat_map(|m| {
                m.bodies.iter()
                    .filter(|body| m.defs[body.owner.0 as usize].id_text == owner)
                    .flat_map(|body| body.exprs.iter())
                    .filter_map(|expr| match expr.kind {
                        crate::hir::ExprKind::Call { callee, .. } =>
                            Some(m.defs[callee.0 as usize].id_text.clone()),
                        _ => None,
                    })
            }).collect::<Vec<_>>()
        };
        let reset = "d___age_ev_reset_requests";
        for msg in ["Run", "Via", "Focus", "Quiet", "Read"] {
            let row = calls(&format!("d___age_ev_on_{msg}"));
            let quiet = matches!(msg, "Quiet" | "Read");
            let queues = row.iter().filter(|c| c.contains("_set___age_ev_g___age_p_hidden_")).count();
            assert_eq!(queues, if quiet { 0 } else { 2 });
            let merges = row.iter().filter(|c| c.contains("_get___age_ev_g___age_p_hidden_")).count();
            assert_eq!(merges, if matches!(msg, "Run" | "Via") { 2 } else { 0 });
            assert_eq!(row.iter().any(|c| c == reset), quiet);
        }
        assert_eq!(calls(reset).len(), 2);
        let writes = calls("d___age_ev_on_Quiet");
        assert!(writes.iter().any(|c| c == "d_module_global_set___age_ev_g_info"));
        assert!(!writes.iter().any(|c| c == "d_module_global_set___age_ev_g_label"));
    }

    #[test]
    fn wide_static_root_pages_external_writes_only() {
        let fields = (0..256)
            .map(|i| format!("var x{i} int = {i}\n"))
            .collect::<String>();
        let input = [PackageModuleInput {
            package: "app".into(),
            id: "app".into(),
            version: "0.1.0".into(),
            source: format!(
                r#"widget App {{
                    model {{ var title str = "hello"
                        var ids []int = []
                        {fields} }}
                    msg Msg {{ Set(int) }}
                    on {{ .Set(v) -> {{ .x255 = v }} }}
                    view {{ text "ok" }}
                }}"#
            ),
            provider: None,
        }];
        let (program, pages) = compile_static_age_package_events(
            &input, "app::app", LegacyWidgetAlias::Accept, &caps(), None,
        ).unwrap_or_else(|ds| panic!("wide root: {ds:?}"));
        assert_eq!(program.fields.len(), 258);
        assert_eq!(pages, ["d___age_ev_seed_1", "d___age_ev_seed_2"]);
        let arity = |name: &str| {
            program.checked.bundle().modules.iter().find_map(|m| {
                let def = m.defs.iter().find(|d| d.id_text == name)?;
                let id = def.kind.fn_type()?;
                let crate::hir::TypeKind::Function(sig) = &m.types[id.0 as usize].kind else {
                    return None;
                };
                Some(sig.params.len())
            }).unwrap()
        };
        assert_eq!(arity("d___age_ev_init"), 0);
        assert_eq!(arity("d___age_ev_seed"), 127);
        assert_eq!(arity(&pages[0]), 127);
        assert_eq!(arity(&pages[1]), 3);
        assert_eq!(arity(&program.handlers.iter().find(|h| h.msg == "Set").unwrap().def_id), 1);
    }

    #[test]
    fn static_print_preserves_store_callers_and_excludes_unavailable_effects() {
        let input = |id: &str, source: &str| PackageModuleInput {
            package: "app".into(),
            id: id.into(),
            version: "0.1.0".into(),
            source: source.into(),
            provider: None,
        };
        let app = r#"
use storemod: Demo
widget App {
    model { var interval int = 800 }
    msg Msg { Init }
    on { .Init -> { store.Load() } }
    view { text "ok" }
}
"#;
        let store = r#"
store Demo {
    model { var count int = 0 }
    msg Msg { Load }
    on {
        .Load -> {
            if .count == 0 { print("bench") }
            .count = .count + 1
        }
    }
}
"#;
        let units = [input("app", app), input("storemod", store)];
        let (program, _) = compile_static_age_package_events(
            &units, "app::app", LegacyWidgetAlias::Accept, &caps(), None,
        ).unwrap_or_else(|ds| panic!("static print: {ds:?}"));
        assert!(program.absent_handlers.is_empty(), "{:?}", program.absent_handlers);
        for msg in ["Init", "St_Load"] {
            assert!(program.handlers.iter().any(|h| h.msg == msg));
        }
        let legacy = compile_age_package_event_program(
            &units, "app::app", LegacyWidgetAlias::Accept, &caps(), None, false,
        ).unwrap_or_else(|ds| panic!("non-static: {ds:?}"));
        let unsupported = [input("app", app), input("storemod", &store.replace("print", "toast"))];
        let toast_error = compile_static_age_package_events(
            &unsupported, "app::app", LegacyWidgetAlias::Accept, &caps(), None,
        ).err().expect("toast is not a console operation");
        assert!(toast_error.iter().any(|d| d.code == "source.module-symbol" && d.message.contains("toast")));
        for msg in ["Init", "St_Load"] {
            assert!(legacy.absent_handlers.iter().any(|(name, _)| name == msg));
            assert!(!legacy.handlers.iter().any(|h| h.msg == msg));
        }
    }

    #[test]
    fn imported_store_object_list_is_dynamic_but_explicit_text_still_rejects_it() {
        let input = |id: &str, source: String| PackageModuleInput {
            package: "app".to_string(),
            version: "0.1.0".to_string(),
            id: id.to_string(),
            source,
            provider: None,
        };
        let app = r#"
use tree: Tree
widget App {
    model { var n int = 1 }
    msg Msg { Init }
    on { .Init -> { .n = .n + 1 } }
    view { text "ok" }
}
"#;
        let store = r#"
store Tree {
    model { var nodes TYPE = [{id: "a", children: [{id: "b", children: []}]}] }
    msg Msg { Refresh }
    on { .Refresh -> { UPDATE } }
}
"#;
        for statement in ["", r#".nodes = json.to_value("[]")"#] {
            let checked = |ty: &str| {
                let tree = store.replace("TYPE", ty).replace("UPDATE", statement);
                compile_age_package_event_program(
                    &[input("tree", tree), input("app", app.to_string())],
                    "app::app",
                    LegacyWidgetAlias::Accept,
                    &caps(),
                    None,
                    true,
                )
            };
            checked("List").unwrap_or_else(|ds| panic!("dynamic rows: {ds:?}"));
            let rejected = checked("List<str>").err().expect("typed list must reject object rows");
            assert!(rejected.iter().any(|d| d.code == "source.type-mismatch"));
        }
    }

    #[test]
    fn dynamic_fields_pushed_to_a_typed_scalar_list_take_checked_values() {
        let checked = |expr: &str| {
            let source = r#"
widget App {
    model {
        var ids []int = []
    }
    msg Msg { Update(str) }
    on {
        .Update(raw) -> {
            var row = json.to_value(raw)
            .ids.push(VALUE)
        }
    }
    view { text "queue" }
}
"#
            .replace("VALUE", expr);
            let input = PackageModuleInput {
                package: "app".to_string(),
                version: "0.1.0".to_string(),
                id: "app".to_string(),
                source,
                provider: None,
            };
            compile_age_package_event_program(
                &[input],
                "app::app",
                LegacyWidgetAlias::Accept,
                &caps(),
                None,
                true,
            )
        };
        checked("row.key").unwrap_or_else(|errors| panic!("dynamic key: {errors:?}"));
        let errors = checked("true").err().expect("bool cannot be pushed into []int");
        assert!(errors.iter().any(|d| d.code == "source.type-mismatch"));
    }

    #[test]
    fn dynamic_model_list_length_supplies_a_computed_return_type() {
        let source = r#"
widget App {
    model { var tags List = [] }
    computed { tag_count => .tags.len() }
    msg Msg { Update(str) }
    on {
        .Update(raw) -> {
            var tl List = []
            tl = json.to_value(raw)
            .tags = tl
        }
    }
    view { text "items: ${.tag_count}" }
}
"#;
        let input = PackageModuleInput {
            package: "app".to_string(),
            version: "0.1.0".to_string(),
            id: "app".to_string(),
            source: source.to_string(),
            provider: None,
        };
        compile_age_package_event_program(
            &[input],
            "app::app",
            LegacyWidgetAlias::Accept,
            &caps(),
            None,
            true,
        )
        .unwrap_or_else(|ds| panic!("computed dynamic list length: {ds:?}"));
    }

    #[test]
    fn an_object_literal_pushed_into_a_record_list_is_a_fresh_construction() {
        let units = vec![PackageModuleInput {
            package: "app".to_string(),
            version: "0.1.0".to_string(),
            id: "app".to_string(),
            source: OBJECT_PUSH_ENTRY.to_string(),
            provider: None,
        }];
        compile_age_package_event_program(
            &units,
            "app::app",
            LegacyWidgetAlias::Accept,
            &caps(),
            None,
            true,
        )
        .unwrap_or_else(|ds| panic!("object literal push into a record list: {ds:?}"));
    }

    // PLAN-1097 T-03b: the AGE author face no longer rejects a missing return
    // annotation at parse time; the package parse runs the Auto signature
    // completion, so a body returning a typed local infers its result.
    const INFER_RETURN_ENTRY: &str = r#"
fn pick(flag bool) {
    let x int = 1
    return x
}
widget App {
    model {
        v int = 0
    }
    on {
        .Init -> {
            .v = pick(true)
        }
    }
    view {
        text "x"
    }
}
"#;

    #[test]
    fn an_unannotated_package_function_infers_its_return_type() {
        let units = vec![PackageModuleInput {
            package: "app".to_string(),
            version: "0.1.0".to_string(),
            id: "app".to_string(),
            source: INFER_RETURN_ENTRY.to_string(),
            provider: None,
        }];
        compile_age_package_event_program(
            &units,
            "app::app",
            LegacyWidgetAlias::Accept,
            &caps(),
            None,
            true,
        )
        .unwrap_or_else(|ds| panic!("AGE inferred return: {ds:?}"));
    }
}
