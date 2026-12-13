//! PLAN-935（T-02/T-04）：有限标量模板实例层。
//!
//! 模板是**未具体化语义描述**，绝不是 Checked 可执行单元。本层消费统一
//! 前门 `scalar-instances` 能力面投影出的模板 AST，按调用点实参与期望
//! **由 796 求解器真 unify** 解出 `T`（T-04：`Ann::TyParam` 签名 stub +
//! 调用钩子 mint 共享 var + `take_instance_demands`——替换 T-02 的受限推
//! 导车辆），产具体实例并把整个模块**脱糖为纯具体程序**：
//!
//! ```text
//! 模板程序 ─(求解器：模板=签名 stub；调用点 unify)→ 需求 (模板, substitution)
//!          ─(fixpoint：实例体内的模板调用再发现)→ 全部需求
//!          ─(concretize：T→具体类型；同实例自调用重绑)→ 实例 fn
//!          ─(模板移除/实例落位/调用点按 span 重绑)→ 具体程序 → 934 事实路径
//! ```
//!
//! 身份分层（计划 §5.5）：
//! * 逻辑实例 = TemplateLogicalId（package+module+声明名）+ 有序 canonical
//!   substitution（int/i32 同型 I32，bool 异型）——不带 span/callsite/body 版本；
//! * 实现键 = 逻辑实例 + 模板签名/体版本 + substitution + 算法/schema
//!   （[`InstanceRecord::key`]，域 [`INSTANCES_KEY_DOMAIN`]）；
//! * 具体函数名（`choose_i32`）只是脱糖程序内的**装配拼写**，不是身份；
//!   拼写经确定性探测避让同名用户声明（见 [`concrete_name`]）。
//!
//! 版本域独立（SD-03）：不混入 934 事实页 schema；具体函数自身的 sig/body
//! 页仍走 934 域（它们就是普通具体函数），实例域只承载模板→实例的调度
//! 事实（T-02 进程内；T-05 持久化实例页）。
//!
//! 诊断面（T-04）：discovery 的裁决是**求解器真诊断**（type-mismatch/
//! unsolved-variable/arity-mismatch/unknown-parameter…，span 指向原源），
//! 以 Stage::Bind 原码透出；不再使用 T-02 车辆的合成码。

use crate::ident::{signature_version, sq_hash};
use crate::produce::ProduceLimits;
use crate::walk::walk_body;
use ace_core::atom_text::{Diagnostic, Span, Stage};
use ace_core::source::ast::{
    Arg, Block, ClosureBody, Expr, ExprKind, FnItem, Ident, Item, Param, Program, Stmt, TypeAnn,
    TypeParamDecl, TypeParamKind, TypeRef, TypeWord,
};
use ace_semantics::adapter::project_body_scoped_with_caps;
use ace_semantics::{InferOutcome, InferSession};
use std::collections::{BTreeMap, BTreeSet};

/// PLAN-935 实例层 producer / schema / 域身份（SD-03 注册）。
pub const INSTANCES_PRODUCER: &str = "plan935/source-instances";
pub const INSTANCES_SCHEMA: &str = "ac935/instances/v1";
/// 完整实例键（实现 recipe 键）域。
pub const INSTANCES_KEY_DOMAIN: &str = "ac935/instance-key/v1";
/// 逻辑实例域（package+module+模板声明名）。
pub const INSTANCES_LOGICAL_DOMAIN: &str = "ac935/instance-logical/v1";
/// 实例化发现算法身份（T-04：796 求解器 mint_var+unify 替换 T-02 受限推导
/// ——算法换面必须换键，防旧键伪命中）。PLAN-963（T-02）把值域从标量扩到
/// 文本与记录，故算法面换代（`/3`）。
pub const INSTANCES_ALGO: &str = "ac935/instances-discovery/3";

/// 泛型实参的具体类型（PLAN-963：标量 + 文本 + 记录名）。
///
/// 与 934 事实可移植类型（[`crate::facts::PortableTy`]）**刻意分离**：事实
/// 页只承载标量/Unit 的可移植面（NodeFact 为 `Copy` 且 schema 冻结），实例
/// 值域是脱糖期的装配事实——记录/文本不需要进事实页。`I32`/`Bool` 的规范
/// 拼写与 935 一致（单参实例键字节不变）。
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum InstanceTy {
    I32,
    Bool,
    Text,
    /// 声明记录（名义名；脱糖时还原为 `TypeRef::Record`）。
    Record(String),
}

/// 一个已解出的泛型实参（PLAN-963：声明序 `(参数名, 规范类型)`）。
///
/// 单参实例的身份字节与 935 完全一致（见 [`instance_key`]）：多参数只是把
/// 同一 `(name, ty)` 序列延长，不改变 N=1 的历史键。
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct InstanceArg {
    pub param: String,
    pub ty: InstanceTy,
}

/// 一个已解出的值实参（PLAN-963 T-04：声明序 `(参数名, 值)`；声明类型 u32）。
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct InstanceConstArg {
    pub param: String,
    pub value: u32,
}

/// 一个已生产实例的调度记录（T-02 进程内；T-05 持久化为实例页）。
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct InstanceRecord {
    /// 逻辑实例 id（`INSTANCES_LOGICAL_DOMAIN`）。
    pub logical: String,
    /// 完整实现键 canonical（`INSTANCES_KEY_DOMAIN`）。
    pub key: String,
    pub template: String,
    /// 规范 substitution（类型参数，声明序；int/i32 已并 I32）。
    pub args: Vec<InstanceArg>,
    /// PLAN-963（T-04）：值实参（声明序）。与 `args` 一起构成声明序身份。
    pub consts: Vec<InstanceConstArg>,
    /// 脱糖程序中的具体函数名（装配拼写，非身份）。
    pub concrete_name: String,
    /// 模板签名轴版本（变化 → 调用者重验 + 实例键变化）。
    pub sig_version: String,
    /// 模板体轴版本（变化 → 实例重产，签名读者不动）。
    pub body_version: String,
    /// 该实例被多少个调用点需求（attempt 计量的需求面）。
    pub demands: usize,
}

/// 实例化产出：脱糖具体程序 + 实例记录。
pub struct InstantiateOutcome {
    pub program: Program,
    pub instances: Vec<InstanceRecord>,
    /// 重绑的调用点数（模板调用 → 具体实例调用）。
    pub rebinding_count: usize,
}

/// 模板签名里一个参数位/返回位的类型形状。
#[derive(Clone, PartialEq, Eq, Debug)]
enum SlotTy {
    /// 该位是类型参数 T。
    Var,
    /// 该位是具体类型。
    Concrete(InstanceTy),
}

/// 非类型参数注解位的具体类型（int/i32 并 I32；文本与记录同样具体）。
fn concrete_of(ann: &TypeAnn) -> Option<InstanceTy> {
    match &ann.kind {
        TypeRef::Builtin(TypeWord::Int | TypeWord::I32) => Some(InstanceTy::I32),
        TypeRef::Builtin(TypeWord::Bool) => Some(InstanceTy::Bool),
        TypeRef::Builtin(TypeWord::Str | TypeWord::StrOwned) => Some(InstanceTy::Text),
        TypeRef::Record(id) => Some(InstanceTy::Record(id.name.clone())),
        _ => None,
    }
}

/// 从模板 FnItem 提取一位的形状；任一已声明类型参数匹配；具体位取值；
/// 越界面具名拒。
fn slot_of(ann: &TypeAnn, ty_params: &[String], diags: &mut Vec<Diagnostic>) -> SlotTy {
    match &ann.kind {
        TypeRef::TyVar(id) if ty_params.iter().any(|p| *p == id.name) => SlotTy::Var,
        TypeRef::TyVar(id) => {
            diags.push(Diagnostic::new(
                Stage::Text,
                "source.instances-unsupported",
                format!(
                    "type parameter `{}` is not declared by this template (declared: `{}`)",
                    id.name,
                    ty_params.join("`, `")
                ),
                id.span,
            ));
            SlotTy::Concrete(InstanceTy::I32)
        }
        _ => match concrete_of(ann) {
            Some(t) => SlotTy::Concrete(t),
            None => {
                diags.push(Diagnostic::new(
                    Stage::Text,
                    "source.instances-unsupported",
                    format!(
                        "template type `{}` is outside the finite instances surface (T/int/i32/bool/str/record)",
                        spell_ty(&ann.kind)
                    ),
                    ann.span,
                ));
                SlotTy::Concrete(InstanceTy::I32)
            }
        },
    }
}

/// 诊断用的类型位拼写（有限面）。
fn spell_ty(t: &TypeRef) -> String {
    match t {
        // PLAN-1080：补全遍前置标记（实例面不消费）。
        TypeRef::Inferred => "?".into(),
        TypeRef::Builtin(w) => format!("{w:?}").to_lowercase(),
        TypeRef::TyVar(id) => id.name.clone(),
        TypeRef::Record(id) => id.name.clone(),
        TypeRef::Optional(_) => "?..".into(),
        // PLAN-962: tuple spelling (element spellings in order).
        TypeRef::Tuple(args) => {
            let parts: Vec<String> = args.iter().map(|a| spell_ty(&a.kind)).collect();
            format!("({})", parts.join(","))
        }
        TypeRef::Generic { .. } => "Name<..>".into(),
        TypeRef::Function { .. } => "fn(..)".into(),
        TypeRef::ResultBang(inner) => format!("!{}", spell_ty(&inner.kind)),
        TypeRef::Stream(inner) => format!("~Iter<{}>", spell_ty(&inner.kind)),
        TypeRef::FixedArr { len, elem } => format!("[{len}]{}", spell_ty(&elem.kind)),
    }
}

/// substitution 值的规范拼写（身份字节拼写；单参 i32/bool 与 935 一致）。
fn ty_suffix(ty: &InstanceTy) -> &str {
    match ty {
        InstanceTy::I32 => "i32",
        InstanceTy::Bool => "bool",
        InstanceTy::Text => "text",
        InstanceTy::Record(name) => name,
    }
}

/// substitution 值的规范序（实例落位/键序确定性的单一来源）。
fn ty_order(ty: &InstanceTy) -> (u8, &str) {
    match ty {
        InstanceTy::I32 => (0, ""),
        InstanceTy::Bool => (1, ""),
        InstanceTy::Text => (2, ""),
        InstanceTy::Record(name) => (3, name),
    }
}

/// 实例具体函数名的装配拼写（**不是身份**；身份在 [`InstanceRecord::key`]）。
///
/// 拼写 = `{模板名}_{类型尾...}`（`choose_i32`/`pick_i32_bool`；单参仍是
/// 935 的 `{模板}_{尾}`）。Atom/HIR 标识符域是 `[A-Za-z0-9_]`（`$` 等分隔
/// 符过不了 binder），而源 ident 域允许任何该形状拼写——装配名必须**确定
/// 性探测**避让同名用户声明（同源同探测序；探测不进入身份）。碰撞时后接
/// `__2`/`__3`…（调用点重绑与实例落位共用 by_template 表中的最终名，不重
/// 算拼写）。
fn concrete_name(
    template: &str,
    decls: &[TypeParamDecl],
    tys: &[InstanceTy],
    consts: &[u32],
    taken: &mut BTreeSet<String>,
) -> String {
    let mut base = template.to_string();
    let mut ti = 0usize;
    let mut ci = 0usize;
    for d in decls {
        match d.kind {
            TypeParamKind::Type => {
                base.push('_');
                base.push_str(tys.get(ti).map(ty_suffix).unwrap_or("unknown"));
                ti += 1;
            }
            // PLAN-963（T-04）：值位拼写 `_u32_<十进制值>`（`rep_u32_2`）。
            TypeParamKind::Const => {
                base.push_str(&format!("_u32_{}", consts.get(ci).copied().unwrap_or(0)));
                ci += 1;
            }
        }
    }
    if taken.insert(base.clone()) {
        return base;
    }
    let mut n = 2u32;
    loop {
        let cand = format!("{}__{}", base, n);
        if taken.insert(cand.clone()) {
            return cand;
        }
        n += 1;
    }
}

/// PLAN-963（T-02）：`<T has S>` 约束见证。类型遵从列表来自投影期的
/// `type X as S`（记录声明面），spec 本体在投影期擦除，故遵从列表是此处
/// 唯一见证：实参必须是记录名且其遵从列表含该 spec。标量/文本或未遵从的
/// 记录具名拒（不静默放行，也不把约束折叠成注释）。
fn bounds_satisfied(
    prog: &Program,
    entry: &TemplateEntryFull<'_>,
    subst: &[InstanceTy],
    call_site: Option<Span>,
    diags: &mut Vec<Diagnostic>,
) -> bool {
    let mut ok = true;
    for (i, bound) in entry.bounds.iter().enumerate() {
        let Some(spec) = bound else { continue };
        let Some(ty) = subst.get(i) else { continue };
        let satisfied = match ty {
            InstanceTy::Record(name) => prog.items.iter().any(|it| match it {
                Item::Type(t) => {
                    t.name.name == *name && t.conforms.iter().any(|c| c.name.name == *spec)
                }
                _ => false,
            }),
            _ => false,
        };
        if !satisfied {
            ok = false;
            diags.push(Diagnostic::new(
                if call_site.is_some() {
                    Stage::Bind
                } else {
                    Stage::Text
                },
                "source.instances-bound",
                format!(
                    "type argument `{}` does not satisfy `{spec}` (bound of `{}` in `{}`)",
                    ty_suffix(ty),
                    entry.ty_params[i],
                    entry.name
                ),
                call_site.unwrap_or(entry.item.span),
            ));
        }
    }
    ok
}

/// 模板条目（形状预解 + 源项引用）。
struct TemplateEntryFull<'a> {
    name: String,
    /// 声明序类型参数名（**只含类型参数**；值参数在 `const_params`）。
    ty_params: Vec<String>,
    /// PLAN-963：声明序约束（`<T has S>`；无约束 = None），与 `ty_params` 对齐。
    bounds: Vec<Option<String>>,
    /// PLAN-963（T-04）：声明序值参数名（`<const N>`，声明类型 u32）。
    const_params: Vec<String>,
    #[allow(dead_code)]
    params: Vec<SlotTy>,
    #[allow(dead_code)]
    ret: SlotTy,
    item: &'a FnItem,
}

/// 一组已解出的实例实参（PLAN-963 T-04：类型与值分列，各自声明序）。
///
/// 类型/值分别保序 = 身份在声明序上的忠实投影：值参数不进类型 substitution，
/// 类型参数也不进值代入。
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Debug, Default)]
struct SolvedArgs {
    tys: Vec<InstanceTy>,
    consts: Vec<u32>,
}

/// 需求的内部去重序键（同一模板内单射；类型位沿用 935 序表，值位尾随
/// `9:u32-<hex>`——纯类型模板与旧键完全一致）。
fn order_of(a: &SolvedArgs) -> Vec<String> {
    let mut out: Vec<String> = a
        .tys
        .iter()
        .map(|t| {
            let (k, n) = ty_order(t);
            format!("{k}:{n}")
        })
        .collect();
    for v in &a.consts {
        out.push(format!("9:u32-{v:08x}"));
    }
    out
}

// ---------------------------------------------------------------------------
// concretize：T 注解位 → 具体类型词；自调用按同实例重绑；span 全保留
// ---------------------------------------------------------------------------

fn concretize(
    template: &FnItem,
    args: &[InstanceArg],
    consts: &[InstanceConstArg],
    name: &str,
    span_map: Option<&BTreeMap<(String, u32, u32), (String, String)>>,
) -> FnItem {
    let subst_ann = |a: &TypeAnn| -> TypeAnn {
        substitute_annotation(a, &|id| {
            args.iter()
                .find(|x| x.param == id.name)
                .map(|arg| ty_ref_of(&arg.ty, id.span))
        })
    };
    let mut concrete = materialize_instance(template, &subst_ann, consts, name);
    rebind_self_calls(&mut concrete.body, &template.name.name, name);
    if let Some(map) = span_map {
        rebind_callsites_owned(&mut concrete.body, name, map);
    }
    concrete
}

pub(crate) fn materialize_instance(
    template: &FnItem,
    subst_ann: &impl Fn(&TypeAnn) -> TypeAnn,
    consts: &[InstanceConstArg],
    name: &str,
) -> FnItem {
    let mut body = subst_block_anns(&template.body, subst_ann);
    for_each_block_mut(&mut body, &mut |expr| {
        let types = match &mut expr.kind {
            ExprKind::ConstCall { types, .. } => types,
            ExprKind::GenericType { args, .. } | ExprKind::CtorNamed { args, .. } => args,
            ExprKind::Closure { params, result, .. } => {
                for param in params {
                    param.ty = subst_ann(&param.ty);
                }
                if let Some(result) = result {
                    *result = subst_ann(result);
                }
                return;
            }
            ExprKind::MethodCall {
                instance: Some(args),
                ..
            } => &mut args.types,
            _ => return,
        };
        for ty in types {
            *ty = subst_ann(ty);
        }
    });
    subst_block_consts(&mut body, consts);
    FnItem {
        name: Ident {
            name: name.to_string(),
            span: template.name.span,
        },
        type_params: Vec::new(),
        params: template
            .params
            .iter()
            .map(|p| Param {
                span: p.span,
                name: p.name.clone(),
                ty: subst_ann(&p.ty),
                mode: p.mode,
                default: p.default.clone(),
            })
            .collect(),
        ret: subst_ann(&template.ret),
        body,
        span: template.span,
        receiver: template.receiver,
        owner: template.owner.clone(),
        script: false,
        proto: false,
        test_attribute: None,
    }
}

/// substitution 值 → 具体类型位（脱糖拼写；记录用声明名还原 `TypeRef::Record`）。
fn ty_ref_of(ty: &InstanceTy, span: Span) -> TypeRef {
    match ty {
        InstanceTy::I32 => TypeRef::Builtin(TypeWord::Int),
        InstanceTy::Bool => TypeRef::Builtin(TypeWord::Bool),
        InstanceTy::Text => TypeRef::Builtin(TypeWord::Str),
        InstanceTy::Record(name) => TypeRef::Record(Ident {
            name: name.clone(),
            span,
        }),
    }
}

/// 声明序替换：已声明类型参数 → 具体类型词；嵌套类型形状递归。
pub(crate) fn substitute_annotation(
    a: &TypeAnn,
    lookup: &impl Fn(&Ident) -> Option<TypeRef>,
) -> TypeAnn {
    match &a.kind {
        TypeRef::TyVar(id) => match lookup(id) {
            Some(kind) => TypeAnn { kind, span: a.span },
            None => a.clone(),
        },
        TypeRef::Optional(inner) => TypeAnn {
            kind: TypeRef::Optional(Box::new(substitute_annotation(inner, lookup))),
            span: a.span,
        },
        TypeRef::Generic { name, args: targs } => TypeAnn {
            kind: TypeRef::Generic {
                name: name.clone(),
                args: targs
                    .iter()
                    .map(|t| substitute_annotation(t, lookup))
                    .collect(),
            },
            span: a.span,
        },
        TypeRef::Tuple(elems) => TypeAnn {
            kind: TypeRef::Tuple(
                elems
                    .iter()
                    .map(|t| substitute_annotation(t, lookup))
                    .collect(),
            ),
            span: a.span,
        },
        TypeRef::Function { params, result } => TypeAnn {
            kind: TypeRef::Function {
                params: params
                    .iter()
                    .map(|t| substitute_annotation(t, lookup))
                    .collect(),
                result: Box::new(substitute_annotation(result, lookup)),
            },
            span: a.span,
        },
        TypeRef::ResultBang(inner) => TypeAnn {
            kind: TypeRef::ResultBang(Box::new(substitute_annotation(inner, lookup))),
            span: a.span,
        },
        TypeRef::Stream(inner) => TypeAnn {
            kind: TypeRef::Stream(Box::new(substitute_annotation(inner, lookup))),
            span: a.span,
        },
        _ => a.clone(),
    }
}

/// PLAN-963（T-04）：值参数在模板体内的代入——名字引用换成整数字面量
/// （值参数不是运行时形参；`rep<2>(21)` 的体 `N * x` 变成 `2 * x`）。
///
/// 只替换**值参数名**；同名的局部变量/函数不受影响（语言把值参数名当模板
/// 常量，遮蔽规则与类型参数一致——模板体内不声明同名局部，重名由投影期的
/// 重复声明诊断拒绝）。
fn subst_block_consts(b: &mut Block, consts: &[InstanceConstArg]) {
    if consts.is_empty() {
        return;
    }
    for_each_block_mut(b, &mut |e| {
        if let ExprKind::Var(id) = &e.kind {
            if let Some(c) = consts.iter().find(|x| x.param == id.name) {
                e.kind = ExprKind::IntLit(c.value as i32);
            }
        }
    });
}

fn subst_block_anns(b: &Block, f: &impl Fn(&TypeAnn) -> TypeAnn) -> Block {
    Block {
        stmts: b.stmts.iter().map(|s| subst_stmt_anns(s, f)).collect(),
        span: b.span,
    }
}

fn subst_stmt_anns(s: &Stmt, f: &impl Fn(&TypeAnn) -> TypeAnn) -> Stmt {
    match s {
        Stmt::Let {
            kw,
            name,
            ann,
            mutable,
            value,
            span,
        } => Stmt::Let {
            kw: *kw,
            name: name.clone(),
            ann: ann.as_ref().map(f),
            mutable: *mutable,
            value: value.clone(),
            span: *span,
        },
        Stmt::If {
            cond,
            then,
            els,
            span,
        } => Stmt::If {
            cond: cond.clone(),
            then: subst_block_anns(then, f),
            els: els.as_ref().map(|e| subst_block_anns(e, f)),
            span: *span,
        },
        Stmt::While { cond, body, span } => Stmt::While {
            cond: cond.clone(),
            body: subst_block_anns(body, f),
            span: *span,
        },
        Stmt::Loop { body, span } => Stmt::Loop {
            body: subst_block_anns(body, f),
            span: *span,
        },
        other => other.clone(),
    }
}

// ---------------------------------------------------------------------------
// 表达式/语句全形状遍历（PLAN-963：重绑与自调用替换不得只走 Call/Binary/
// Unary 白名单——`Index`/`TupleLit`/`MethodCall`/`CtorNamed`/`Closure` 等
// 位置里的模板调用同样必须命中，D-962-C1）
// ---------------------------------------------------------------------------

fn arg_value_mut(a: &mut Arg) -> &mut Expr {
    match a {
        Arg::Pos(e) | Arg::MovePos(e) => e,
        Arg::Named { value, .. } => value,
    }
}

/// 先序遍历表达式树（覆盖全部携带子表达式的 `ExprKind` 变体）。
fn for_each_expr_mut(e: &mut Expr, f: &mut impl FnMut(&mut Expr)) {
    f(e);
    match &mut e.kind {
        ExprKind::TupleLit(items) | ExprKind::ArrayLit(items) => {
            for x in items.iter_mut() {
                for_each_expr_mut(x, f);
            }
        }
        ExprKind::GridLit { rows, .. } => {
            for row in rows.iter_mut() {
                for x in row.iter_mut() {
                    for_each_expr_mut(x, f);
                }
            }
        }
        ExprKind::Index { base, index } => {
            for_each_expr_mut(base, f);
            for_each_expr_mut(index, f);
        }
        ExprKind::PySlice { base, bounds } => {
            for_each_expr_mut(base, f);
            for bound in bounds.iter_mut().flatten() {
                for_each_expr_mut(bound, f);
            }
        }
        ExprKind::Range { start, end, .. } => {
            for_each_expr_mut(start, f);
            for_each_expr_mut(end, f);
        }
        ExprKind::Method { recv, args, .. } | ExprKind::MethodCall { recv, args, .. } => {
            for_each_expr_mut(recv, f);
            for a in args.iter_mut() {
                for_each_expr_mut(arg_value_mut(a), f);
            }
        }
        ExprKind::Call { args, .. } | ExprKind::ConstCall { args, .. } => {
            for a in args.iter_mut() {
                for_each_expr_mut(arg_value_mut(a), f);
            }
        }
        ExprKind::CallValue { callee, args } => {
            for_each_expr_mut(callee, f);
            for a in args.iter_mut() {
                for_each_expr_mut(arg_value_mut(a), f);
            }
        }
        ExprKind::Binary { lhs, rhs, .. } => {
            for_each_expr_mut(lhs, f);
            for_each_expr_mut(rhs, f);
        }
        ExprKind::Unary { operand, .. } | ExprKind::HashExpr { expr: operand } => {
            for_each_expr_mut(operand, f)
        }
        ExprKind::CtorNamed { fields, .. } => {
            for fd in fields.iter_mut() {
                for_each_expr_mut(&mut fd.value, f);
            }
        }
        ExprKind::Field { base, .. } => for_each_expr_mut(base, f),
        ExprKind::Closure { body, .. } => match body.as_mut() {
            ClosureBody::Expr(x) => for_each_expr_mut(x, f),
            ClosureBody::Block(b) => for_each_block_mut(b, f),
        },
        _ => {}
    }
}

fn for_each_block_mut(b: &mut Block, f: &mut impl FnMut(&mut Expr)) {
    for s in b.stmts.iter_mut() {
        for_each_stmt_mut(s, f);
    }
}

fn for_each_stmt_mut(s: &mut Stmt, f: &mut impl FnMut(&mut Expr)) {
    match s {
        Stmt::ExprStmt { value, .. }
        | Stmt::Let { value, .. }
        | Stmt::Assign { value, .. }
        | Stmt::LetDestruct { value, .. }
        | Stmt::Return { value, .. } => for_each_expr_mut(value, f),
        Stmt::IndexAssign(ix) => {
            for_each_expr_mut(&mut ix.index, f);
            for_each_expr_mut(&mut ix.value, f);
        }
        Stmt::Hold { body, .. } => for_each_block_mut(body, f),
        Stmt::If {
            cond, then, els, ..
        } => {
            for_each_expr_mut(cond, f);
            for_each_block_mut(then, f);
            if let Some(e) = els {
                for_each_block_mut(e, f);
            }
        }
        Stmt::While { cond, body, .. } => {
            for_each_expr_mut(cond, f);
            for_each_block_mut(body, f);
        }
        Stmt::Loop { body, .. } => for_each_block_mut(body, f),
        Stmt::IsMatch { arms, .. } => {
            for arm in arms.iter_mut() {
                for_each_block_mut(&mut arm.body, f);
            }
        }
        Stmt::ForIn { iter, body, .. } => {
            for_each_expr_mut(iter, f);
            for_each_block_mut(body, f);
        }
        Stmt::AggIsMatch {
            scrutinee, arms, ..
        } => {
            for_each_expr_mut(scrutinee, f);
            for arm in arms.iter_mut() {
                if let Some(g) = &mut arm.guard {
                    for_each_expr_mut(g, f);
                }
                match &mut arm.body {
                    ace_core::source::ast::AggArmBody::Expr(e) => for_each_expr_mut(e, f),
                    ace_core::source::ast::AggArmBody::Block(b) => for_each_block_mut(b, f),
                }
            }
        }
        Stmt::Try {
            body,
            catch,
            finally,
            ..
        } => {
            for_each_block_mut(body, f);
            if let Some(c) = catch {
                for_each_block_mut(&mut c.body, f);
            }
            if let Some(fin) = finally {
                for_each_block_mut(fin, f);
            }
        }
        Stmt::With { expr, body, .. } => {
            for_each_expr_mut(expr, f);
            for_each_block_mut(body, f);
        }
        Stmt::Yield { value, .. } => {
            for_each_expr_mut(value, f);
        }
        _ => {}
    }
}

/// 模板体（已替换注解）内的**自调用**重绑到同实例具体名。
fn rebind_self_calls(b: &mut Block, self_name: &str, concrete: &str) {
    for_each_block_mut(b, &mut |e| {
        if let ExprKind::Call { callee, .. } = &mut e.kind {
            if callee.name == self_name {
                callee.name = concrete.to_string();
            }
        }
    });
}

// ---------------------------------------------------------------------------
// T-04：求解器驱动的需求发现（每轮 = 对当前程序的全部非模板体各跑一次
// body-scoped 推理；模板以签名 stub 参与，调用点 mint 共享 var 真 unify）
// ---------------------------------------------------------------------------

#[derive(Default)]
struct RoundDemands {
    /// 模板名 → (规范序键 → (声明序实参, 首个调用点 span))。
    per_template: BTreeMap<String, BTreeMap<Vec<String>, (SolvedArgs, Span)>>,
    /// (owner fn, 调用点 span) → (模板名, 声明序实参)。owner 必须
    /// 入键：同一模板的两个实例体**共享源 span**（concretize 保 span），仅
    /// 按 span 键会把 wrap_bool 的解覆盖到 wrap_i32 的调用点上。
    callsites: BTreeMap<(String, u32, u32), (String, SolvedArgs)>,
}

/// 求解器类型 → 实例值域（PLAN-963：标量 + 文本 + 记录；未解变元 = None）。
fn instance_ty_of(ty: ace_semantics::Ty) -> Option<InstanceTy> {
    match ty {
        ace_semantics::Ty::I32 => Some(InstanceTy::I32),
        ace_semantics::Ty::Bool => Some(InstanceTy::Bool),
        ace_semantics::Ty::Text => Some(InstanceTy::Text),
        ace_semantics::Ty::Record(name) => Some(InstanceTy::Record(name.to_string())),
        ace_semantics::Ty::Var(_) => None,
    }
}

/// 一轮发现：对 `prog` 的每个非模板函数跑一次真推理，收集模板调用需求。
/// 任何真诊断（type-mismatch/unsolved-variable/arity/unknown-name…）都以
/// 求解器原码透出（Stage::Bind、span 指向原源）。
fn discover_round(
    prog: &Program,
    package: &str,
    module: &str,
    capabilities: &[String],
    limits: &ProduceLimits,
) -> Result<RoundDemands, Vec<Diagnostic>> {
    let mut diags: Vec<Diagnostic> = Vec::new();
    let mut out = RoundDemands::default();
    for item in &prog.items {
        let Item::Fn(f) = item else { continue };
        if !f.type_params.is_empty() {
            continue;
        }
        let input =
            project_body_scoped_with_caps(prog, &f.name.name, package, module, capabilities)
                .map_err(|m| {
                    vec![Diagnostic::new(
                        Stage::Text,
                        "source.instances-unsupported",
                        format!("projection failed for `{}`: {m}", f.name.name),
                        Span { start: 0, end: 0 },
                    )]
                })?;
        let mut session = InferSession::new(&input).with_budget(limits.max_steps, limits.wall);
        match session.infer_function(&f.name.name) {
            InferOutcome::Ok(_) => {}
            InferOutcome::Diags(s) => {
                // 真语言错误（不一定与模板相关）——原码透出。
                for d in &s.facts.diagnostics {
                    diags.push(Diagnostic::new(
                        Stage::Bind,
                        d.code,
                        d.message.clone(),
                        Span {
                            start: d.start as usize,
                            end: d.end as usize,
                        },
                    ));
                }
                continue;
            }
            InferOutcome::ResourceExhausted(e) => {
                return Err(vec![Diagnostic::new(
                    Stage::Text,
                    "source.instances-resource",
                    format!("instance discovery budget: {e}"),
                    Span { start: 0, end: 0 },
                )])
            }
            InferOutcome::Cancelled => {
                return Err(vec![Diagnostic::new(
                    Stage::Text,
                    "source.instances-cancelled",
                    "instance discovery cancelled",
                    Span { start: 0, end: 0 },
                )])
            }
        }
        for (callee, tys, consts, span) in session.take_instance_demands() {
            // 每个声明参数都必须解出具体标量；任一未解（Var/None）即不
            // 准入本轮需求（求解器诊断已是最终裁决）。
            let mut subst = Vec::with_capacity(tys.len());
            let mut solved = true;
            for ty in tys {
                match ty.and_then(instance_ty_of) {
                    Some(t) => subst.push(t),
                    None => {
                        solved = false;
                        break;
                    }
                }
            }
            if !solved {
                continue;
            }
            // PLAN-963（T-04）：值实参随需求进入身份；声明序仍需模板条目
            // 才能交错，此处只按序存值（类型/值各自声明序）。
            let solved_args = SolvedArgs {
                tys: subst.clone(),
                consts,
            };
            let entry_key = order_of(&solved_args);
            let m = out.per_template.entry(callee.clone()).or_default();
            m.entry(entry_key).or_insert_with(|| {
                (
                    solved_args.clone(),
                    Span { start: span.0 as usize, end: span.1 as usize },
                )
            });
            out.callsites
                .insert((f.name.name.clone(), span.0, span.1), (callee, solved_args));
        }
    }
    if !diags.is_empty() {
        return Err(diags);
    }
    Ok(out)
}

// ---------------------------------------------------------------------------
// 主流程：fixpoint 物化 + 脱糖组装
// ---------------------------------------------------------------------------

/// 程序里是否写了值实参调用（`f<..>(..)`）。只用于决定"无模板时是否仍需
/// 跑一轮发现"：有值实参调用就必须让求解器给出具名 arity 诊断。
fn program_has_value_call(prog: &Program) -> bool {
    let mut probe = prog.clone();
    let mut found = false;
    for item in probe.items.iter_mut() {
        if let Item::Fn(f) = item {
            for_each_block_mut(&mut f.body, &mut |e| {
                if matches!(e.kind, ExprKind::ConstCall { .. }) {
                    found = true;
                }
            });
        }
    }
    found
}

/// Phase 3 (`SP3-B`, `PLAN-1313`): metering counters for incremental
/// dirty-owner generic instantiation rounds.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct AutoInstanceMetrics {
    pub rounds: usize,
    pub bodies_walked: usize,
    pub instances_created: usize,
}

/// Expand ordinary Auto source from real binder argument types. The worklist
/// only rewrites calls after their inputs resolve, then replays only the dirty
/// callers + newly materialized instances. No provisional call body reaches Checked
/// HIR or the cache.
pub fn instantiate_auto_program(
    program: &mut Program,
    module_path: &str,
    capabilities: &[String],
) -> Result<(), Vec<Diagnostic>> {
    instantiate_auto_program_metered(program, module_path, capabilities).map(|_| ())
}

/// Same as [`instantiate_auto_program`], returning round / body-walk metrics.
pub fn instantiate_auto_program_metered(
    program: &mut Program,
    module_path: &str,
    capabilities: &[String],
) -> Result<AutoInstanceMetrics, Vec<Diagnostic>> {
    instantiate_auto_program_scoped_metered(program, capabilities, |name| {
        sq_hash(
            "ac1088/local-template/v1",
            &[module_path.as_bytes(), name.as_bytes()],
        )
    })
    .map(|(_, metrics)| metrics)
}

fn method_members(item: &mut Item) -> Option<(&str, &mut Vec<FnItem>)> {
    match item {
        Item::Type(t) => Some((&t.name.name, &mut t.methods)),
        Item::Enum(e) => Some((&e.name.name, &mut e.methods)),
        _ => None,
    }
}

fn register_auto_template(
    templates: &mut BTreeMap<String, FnItem>,
    names: &mut BTreeSet<String>,
    key: String,
    function: &FnItem,
) -> Result<(), Vec<Diagnostic>> {
    if !names.insert(key.clone())
        && (!function.type_params.is_empty() || templates.contains_key(&key))
    {
        return Err(vec![Diagnostic::new(
            Stage::Bind,
            "source.duplicate",
            format!("duplicate function `{key}`"),
            function.name.span,
        )]);
    }
    if !function.type_params.is_empty() {
        templates.insert(key, function.clone());
    }
    Ok(())
}

fn register_auto_methods(
    templates: &mut BTreeMap<String, FnItem>,
    names: &mut BTreeSet<String>,
    owner: &str,
    methods: &mut Vec<FnItem>,
) -> Result<(), Vec<Diagnostic>> {
    for method in methods.iter() {
        register_auto_template(
            templates,
            names,
            format!("{owner}.{}", method.name.name),
            method,
        )?;
    }
    methods.retain(|m| m.type_params.is_empty());
    Ok(())
}

pub(crate) fn verify_auto_bound(
    items: &[Item],
    template: &str,
    param: &ace_core::source::ast::TypeParamDecl,
    ty: &TypeAnn,
    call: Span,
) -> Result<(), Vec<Diagnostic>> {
    let Some(bound) = &param.bound else {
        return Ok(());
    };
    let satisfied = find_bound_record(items, ty).is_some_and(|record| {
        record.spec_memberships.contains(&bound.name)
            || record
                .conforms
                .iter()
                .any(|claim| claim.name.name == bound.name)
    });
    if satisfied {
        Ok(())
    } else {
        Err(vec![Diagnostic::new(
            Stage::Bind,
            "source.instances-bound",
            format!(
                "type argument `{}` does not satisfy `{}` (bound of `{}` in `{template}`)",
                spell_ty(&ty.kind),
                bound.name,
                param.name.name,
            ),
            call,
        )])
    }
}

fn find_bound_record<'a>(
    items: &'a [Item],
    ty: &TypeAnn,
) -> Option<&'a ace_core::source::ast::TypeItem> {
    let records = items.iter().filter_map(|item| match item {
        Item::Type(record) => Some(record),
        _ => None,
    });
    match &ty.kind {
        TypeRef::Record(name) => records.into_iter().find(|r| r.name.name == name.name),
        TypeRef::Generic { name, args } => {
            let mut want = Vec::new();
            for arg in args {
                if matches!(&arg.kind, TypeRef::Generic { .. }) {
                    let nested = find_bound_record(items, arg)?;
                    let nominal = TypeAnn {
                        kind: TypeRef::Record(nested.name.clone()),
                        span: arg.span,
                    };
                    crate::ident::type_canonical(&nominal, &mut want);
                } else {
                    crate::ident::type_canonical(arg, &mut want);
                }
            }
            records.into_iter().find(|r| {
                r.instance.as_ref().is_some_and(|instance| {
                    if instance.template != name.name || instance.arguments.len() != args.len() {
                        return false;
                    }
                    let mut actual = Vec::new();
                    for arg in &instance.arguments {
                        crate::ident::type_canonical(arg, &mut actual);
                    }
                    actual == want
                })
            })
        }
        _ => None,
    }
}

type EnumCallRewrites = BTreeMap<(String, u32, u32), (String, String)>;

pub(crate) fn materialize_enum_instance(
    template: &ace_core::source::ast::EnumItem,
    name: &str,
    types: &BTreeMap<String, TypeAnn>,
) -> ace_core::source::ast::EnumItem {
    let mut concrete = template.clone();
    concrete.name.name = name.to_owned();
    concrete.type_params.clear();
    let mut unbound_arms = Vec::new();
    let lookup = |id: &Ident| types.get(&id.name).map(|ty| ty.kind.clone());
    for arm in &mut concrete.arms {
        let missing = std::cell::Cell::new(false);
        let subst = |ann: &TypeAnn| {
            substitute_annotation(ann, &|id| {
                let value = lookup(id);
                if value.is_none() {
                    missing.set(true);
                }
                value
            })
        };
        if let Some(payload) = &mut arm.payload {
            *payload = subst(payload);
        }
        for (_, ty) in &mut arm.fields {
            *ty = subst(ty);
        }
        if missing.get() {
            // Preserve the original discriminant. This arm cannot be
            // constructed in this instance without a concrete payload type.
            unbound_arms.push(arm.name.name.clone());
            arm.payload = None;
            arm.fields.clear();
        }
    }
    let mut unbound_methods = Vec::new();
    concrete.methods = template
        .methods
        .iter()
        .filter_map(|method| {
            let missing = std::cell::Cell::new(false);
            let substitute = |ann: &TypeAnn| {
                substitute_annotation(ann, &|id| {
                    if method
                        .type_params
                        .iter()
                        .any(|param| param.name.name == id.name)
                    {
                        return None;
                    }
                    let value = lookup(id);
                    if value.is_none() {
                        missing.set(true);
                    }
                    value
                })
            };
            let mut specialized = materialize_instance(method, &substitute, &[], &method.name.name);
            if missing.get() {
                unbound_methods.push(method.name.name.clone());
                return None;
            }
            specialized.type_params = method.type_params.clone();
            specialized.owner = Some(concrete.name.clone());
            Some(specialized)
        })
        .collect();
    concrete.instance = Some(ace_core::source::ast::EnumInstance {
        template: template.name.name.clone(),
        arguments: template
            .type_params
            .iter()
            .map(|p| types.get(&p.name.name).cloned())
            .collect(),
        unbound_arms,
        unbound_methods,
    });
    concrete
}

fn rebind_enum_constructors(body: &mut Block, owner: &str, rewrites: &EnumCallRewrites) -> usize {
    let mut rewritten = 0;
    if rewrites.is_empty() {
        return rewritten;
    }
    for_each_block_mut(body, &mut |expr| {
        let key = (
            owner.to_owned(),
            expr.span.start as u32,
            expr.span.end as u32,
        );
        let Some((template, concrete)) = rewrites.get(&key) else {
            return;
        };
        let receiver = match &mut expr.kind {
            ExprKind::MethodCall { recv, .. } | ExprKind::Field { base: recv, .. } => recv,
            _ => return,
        };
        match &receiver.kind {
            ExprKind::Var(name) | ExprKind::GenericType { name, .. } if &name.name == template => {
                receiver.kind = ExprKind::Var(Ident {
                    name: concrete.clone(),
                    span: name.span,
                });
                rewritten += 1;
            }
            _ => {}
        }
    });
    rewritten
}

/// Return the origin of each concrete symbol so a package can retain source
/// associations after templates are removed from the executable AST.
#[derive(Default)]
pub(crate) struct AutoInstanceOrigins {
    pub(crate) functions: BTreeMap<String, String>,
    pub(crate) records: BTreeMap<String, String>,
}

pub(crate) fn instantiate_auto_program_scoped(
    program: &mut Program,
    capabilities: &[String],
    template_identity: impl Fn(&str) -> String,
) -> Result<AutoInstanceOrigins, Vec<Diagnostic>> {
    instantiate_auto_program_scoped_metered(program, capabilities, template_identity)
        .map(|(origins, _)| origins)
}

pub(crate) fn instantiate_auto_program_scoped_metered(
    program: &mut Program,
    capabilities: &[String],
    template_identity: impl Fn(&str) -> String,
) -> Result<(AutoInstanceOrigins, AutoInstanceMetrics), Vec<Diagnostic>> {
    use ace_core::source::resolve::discover_auto_instance_calls_for_owners;
    use std::time::Instant;

    let mut templates = BTreeMap::new();
    let mut names = BTreeSet::new();
    let mut type_names = BTreeSet::new();
    let mut enums = BTreeMap::new();
    let mut record_templates = BTreeMap::new();
    for item in &mut program.items {
        if let Item::Type(record) = item {
            if !type_names.insert(record.name.name.clone()) && enums.contains_key(&record.name.name)
            {
                return Err(vec![Diagnostic::new(
                    Stage::Bind,
                    "source.duplicate",
                    format!("duplicate type `{}`", record.name.name),
                    record.name.span,
                )]);
            }
            if !record.type_params.is_empty() {
                record_templates.insert(record.name.name.clone(), record.clone());
                continue;
            }
        }
        if let Item::Enum(en) = item {
            if !type_names.insert(en.name.name.clone())
                && (!en.type_params.is_empty() || enums.contains_key(&en.name.name))
            {
                return Err(vec![Diagnostic::new(
                    Stage::Bind,
                    "source.duplicate",
                    format!("duplicate type `{}`", en.name.name),
                    en.name.span,
                )]);
            }
            if !en.type_params.is_empty() {
                enums.insert(en.name.name.clone(), en.clone());
                continue;
            }
        }
        if let Item::Fn(f) = item {
            register_auto_template(&mut templates, &mut names, f.name.name.clone(), f)?;
        } else if let Some((owner, methods)) = method_members(item) {
            register_auto_methods(&mut templates, &mut names, owner, methods)?;
        }
    }
    program.items.retain(|item| match item {
        Item::Fn(f) => f.type_params.is_empty(),
        Item::Enum(en) => en.type_params.is_empty(),
        Item::Type(record) => record.type_params.is_empty(),
        _ => true,
    });
    let mut expanded_enums = BTreeMap::<String, String>::new();
    let mut expanded = BTreeMap::<String, String>::new();
    // The generic enum templates are gone from `program` from here on; the
    // synthesizer needs their names for fields still written `Box<int>`.
    let enum_templates: BTreeSet<String> = enums.keys().cloned().collect();
    let mut origins = AutoInstanceOrigins::default();
    let mut metrics = AutoInstanceMetrics::default();
    let limit = ProduceLimits::default();
    let start = Instant::now();
    let mut steps = 0;
    let mut dirty_owners: Option<BTreeSet<String>> = None;
    loop {
        let prev_rec_count = origins.records.len();
        let new_records = ace_core::source::cst::materialize_auto_record_instances(
            program,
            &record_templates,
        )?;
        let mut next_dirty: BTreeSet<String> = BTreeSet::new();
        for rec_name in new_records.keys() {
            metrics.instances_created += 1;
            if let Some(Item::Type(record)) = program
                .items
                .iter()
                .find(|item| matches!(item, Item::Type(r) if &r.name.name == rec_name))
            {
                for m in &record.methods {
                    next_dirty.insert(format!("{rec_name}.{}", m.name.name));
                }
            }
        }
        let materialized_new_records = !new_records.is_empty() || origins.records.len() != prev_rec_count;
        origins.records.extend(new_records);
        ace_core::source::json_encode_synth::synthesize_json_encodable_methods_with_enums(
            program,
            &enum_templates,
        )?;
        for item in &mut program.items {
            if let Item::Type(record) = item {
                register_auto_methods(
                    &mut templates,
                    &mut names,
                    &record.name.name,
                    &mut record.methods,
                )?;
            }
        }
        // If new record types were just synthesized in Round 2+, any body
        // referencing their field types might need re-check; otherwise walk
        // ONLY `dirty_owners` (`None` on Round 1).
        let round_filter = if materialized_new_records && metrics.rounds > 0 {
            None
        } else {
            dirty_owners.as_ref()
        };
        let discovery = discover_auto_instance_calls_for_owners(
            program,
            &templates,
            &enums,
            capabilities,
            round_filter,
        )?;
        metrics.rounds += 1;
        metrics.bodies_walked += discovery.resolved_owners.len();
        let demands = discovery.demands;
        let Some(first_span) = demands
            .calls
            .first()
            .map(|d| d.call)
            .or_else(|| demands.constructors.first().map(|d| d.call))
        else {
            return Ok((origins, metrics));
        };
        steps += (demands.calls.len() + demands.constructors.len()) as u64;
        if steps > limit.max_steps || start.elapsed() >= limit.wall {
            return Err(vec![Diagnostic::new(
                Stage::Text,
                "source.instances-resource",
                "ordinary instance discovery budget exhausted",
                first_span,
            )]);
        }
        let mut fallback_full_round = false;
        let mut enum_rewrites = BTreeMap::new();
        for demand in demands.constructors {
            let template = &enums[&demand.template];
            let mut key = Vec::new();
            for param in &template.type_params {
                if let Some(ty) = demand.types.get(&param.name.name) {
                    verify_auto_bound(&program.items, &demand.template, param, ty, demand.call)?;
                    key.push(b't');
                    crate::ident::type_canonical(ty, &mut key);
                } else {
                    key.push(b'?');
                }
            }
            let template_key = template_identity(&demand.template);
            let identity = sq_hash("ac1088/enum-instance/v1", &[template_key.as_bytes(), &key]);
            let name = match expanded_enums.entry(identity.clone()) {
                std::collections::btree_map::Entry::Occupied(entry) => entry.into_mut(),
                std::collections::btree_map::Entry::Vacant(entry) => {
                    let base = format!("{}_{}", template.name.name, &identity[..16]);
                    let mut name = base.clone();
                    let mut suffix = 1;
                    while !type_names.insert(name.clone()) {
                        suffix += 1;
                        name = format!("{base}__{suffix}");
                    }
                    let mut instance = materialize_enum_instance(template, &name, &demand.types);
                    register_auto_methods(
                        &mut templates,
                        &mut names,
                        &name,
                        &mut instance.methods,
                    )?;
                    for m in &instance.methods {
                        next_dirty.insert(format!("{name}.{}", m.name.name));
                    }
                    metrics.instances_created += 1;
                    program.items.push(Item::Enum(instance));
                    entry.insert(name)
                }
            };
            if let Some(owner) = demand.owner {
                next_dirty.insert(owner.clone());
                enum_rewrites.insert(
                    (owner, demand.call.start as u32, demand.call.end as u32),
                    (demand.template, name.clone()),
                );
            } else {
                fallback_full_round = true;
            }
        }
        let mut rewrites = BTreeMap::new();
        for demand in demands.calls {
            let template = &templates[&demand.callee];
            let mut consts = Vec::new();
            let mut values = demand.consts.iter();
            let mut key = Vec::new();
            for param in &template.type_params {
                match param.kind {
                    TypeParamKind::Const => {
                        let value = *values.next().expect("binder checked value arity");
                        key.push(b'v');
                        key.extend_from_slice(&value.to_le_bytes());
                        consts.push(InstanceConstArg {
                            param: param.name.name.clone(),
                            value,
                        });
                    }
                    TypeParamKind::Type => {
                        let ty = &demand.types[&param.name.name];
                        verify_auto_bound(&program.items, &demand.callee, param, ty, demand.call)?;
                        key.push(b't');
                        crate::ident::type_canonical(ty, &mut key);
                    }
                }
            }
            let template_key = match demand.callee.rsplit_once('.') {
                Some((owner, method)) if origins.records.contains_key(owner) => {
                    let template = format!("{}.{method}", origins.records[owner]);
                    let owner_key = template_identity(&template);
                    sq_hash(
                        "ac1088/record-method-template/v1",
                        &[owner_key.as_bytes(), owner.as_bytes()],
                    )
                }
                _ => template_identity(&demand.callee),
            };
            let identity = sq_hash("ac1088/auto-instance/v1", &[template_key.as_bytes(), &key]);
            let name = expanded.entry(identity.clone()).or_insert_with(|| {
                let base = format!("{}_{}", template.name.name, &identity[..16]);
                let owner = demand.callee.rsplit_once('.').map(|(owner, _)| owner);
                let mut name = base.clone();
                let mut suffix = 1;
                let concrete_key = loop {
                    let key = match owner {
                        Some(owner) => format!("{owner}.{name}"),
                        None => name.clone(),
                    };
                    if names.insert(key.clone()) {
                        break key;
                    }
                    suffix += 1;
                    name = format!("{base}__{suffix}");
                };
                let mut concrete = materialize_instance(
                    template,
                    &|ann| {
                        substitute_annotation(ann, &|id| {
                            demand.types.get(&id.name).map(|ty| ty.kind.clone())
                        })
                    },
                    &consts,
                    &name,
                );
                if capabilities
                    .iter()
                    .any(|cap| cap == ace_core::source::META_CAPABILITY)
                {
                    for_each_block_mut(&mut concrete.body, &mut |expr| {
                        let ExprKind::Call { callee, args } = &mut expr.kind else {
                            return;
                        };
                        if ace_core::source::meta_intrinsic(&callee.name).is_none() {
                            return;
                        }
                        let Some(Arg::Pos(Expr {
                            kind: ExprKind::Var(selector),
                            ..
                        })) = args.first_mut()
                        else {
                            return;
                        };
                        if let Some(record) = demand
                            .types
                            .get(&selector.name)
                            .and_then(|ty| find_bound_record(&program.items, ty))
                        {
                            selector.name.clone_from(&record.name.name);
                        }
                    });
                }
                if let Some(owner) = owner {
                    let members = program
                        .items
                        .iter_mut()
                        .find_map(|item| {
                            let (symbol, members) = method_members(item)?;
                            (symbol == owner).then_some(members)
                        })
                        .expect("template owner is retained in the concrete AST");
                    members.push(concrete);
                } else {
                    program.items.push(Item::Fn(concrete));
                }
                origins.functions.insert(concrete_key.clone(), demand.callee.clone());
                next_dirty.insert(concrete_key);
                metrics.instances_created += 1;
                name
            });
            next_dirty.insert(demand.owner.clone());
            rewrites.insert(
                (
                    demand.owner,
                    demand.call.start as u32,
                    demand.call.end as u32,
                ),
                (demand.callee, name.clone()),
            );
        }
        let mut rewritten = 0;
        for item in &mut program.items {
            if let Item::Fn(f) = item {
                rewritten += rebind_callsites_owned(&mut f.body, &f.name.name, &rewrites);
                rewritten += rebind_enum_constructors(&mut f.body, &f.name.name, &enum_rewrites);
            } else if let Some((owner, methods)) = method_members(item) {
                for method in methods {
                    let key = format!("{owner}.{}", method.name.name);
                    rewritten += rebind_callsites_owned(&mut method.body, &key, &rewrites);
                    rewritten += rebind_enum_constructors(&mut method.body, &key, &enum_rewrites);
                }
            }
        }
        if rewritten != rewrites.len() + enum_rewrites.len() {
            return Err(vec![Diagnostic::new(
                Stage::Bind,
                "source.instances-rebind",
                "ordinary instance demand could not be rebound to its source call",
                Span { start: 0, end: 0 },
            )]);
        }
        dirty_owners = if fallback_full_round {
            None
        } else {
            Some(next_dirty)
        };
    }
}

/// 实例化一个（可能含模板的）程序。无模板时恒等返回（plain 模块经实例
/// lane 与 plain 面逐字节同产物）。
pub fn instantiate_program(
    prog: &Program,
    package: &str,
    module: &str,
    capabilities: &[String],
) -> Result<InstantiateOutcome, Vec<Diagnostic>> {
    instantiate_program_limited(
        prog,
        package,
        module,
        capabilities,
        &ProduceLimits::default(),
    )
}

pub fn instantiate_program_limited(
    prog: &Program,
    package: &str,
    module: &str,
    capabilities: &[String],
    limits: &ProduceLimits,
) -> Result<InstantiateOutcome, Vec<Diagnostic>> {
    let mut diags: Vec<Diagnostic> = Vec::new();
    // 1. 模板清单 + 唯一性。
    let mut templates: Vec<&FnItem> = Vec::new();
    let mut taken: BTreeSet<String> = BTreeSet::new();
    for item in &prog.items {
        if let Item::Fn(f) = item {
            if !f.type_params.is_empty() {
                templates.push(f);
            }
            taken.insert(f.name.name.clone());
        }
    }
    if templates.is_empty() {
        // PLAN-963（T-04）：没有模板但写了值实参调用（`id<2>(1)`）时不能
        // 恒等放行——否则 resolve 只会给出「须先实例化」的笼统拒绝。跑一轮
        // 发现让求解器给出具名的值 arity 诊断（无值实参调用的 plain 程序
        // 仍在零推理下恒等返回，产物逐字节不变）。
        if !program_has_value_call(prog) {
            return Ok(InstantiateOutcome {
                program: prog.clone(),
                instances: Vec::new(),
                rebinding_count: 0,
            });
        }
    }
    for t in &templates {
        let n = &t.name.name;
        let dup_tpl = templates.iter().filter(|x| x.name.name == *n).count() > 1;
        if dup_tpl {
            diags.push(Diagnostic::new(
                Stage::Text,
                "source.instances-unsupported",
                format!("template `{n}` is declared more than once"),
                t.name.span,
            ));
        }
    }
    // 2. 签名形状（T/int/i32/bool/文本/记录越界面具名拒——求解器之外的第二道面）。
    let mut entries: Vec<TemplateEntryFull> = Vec::new();
    for t in &templates {
        let ty_params: Vec<String> = t
            .type_params
            .iter()
            .filter(|p| p.kind == TypeParamKind::Type)
            .map(|p| p.name.name.clone())
            .collect();
        let const_params: Vec<String> = t
            .type_params
            .iter()
            .filter(|p| p.kind == TypeParamKind::Const)
            .map(|p| p.name.name.clone())
            .collect();
        let mut params = Vec::new();
        for p in &t.params {
            params.push(slot_of(&p.ty, &ty_params, &mut diags));
        }
        let ret = slot_of(&t.ret, &ty_params, &mut diags);
        let bounds: Vec<Option<String>> = t
            .type_params
            .iter()
            .filter(|p| p.kind == TypeParamKind::Type)
            .map(|p| p.bound.as_ref().map(|b| b.name.clone()))
            .collect();
        entries.push(TemplateEntryFull {
            name: t.name.name.clone(),
            ty_params,
            bounds,
            const_params,
            params,
            ret,
            item: t,
        });
    }
    if !diags.is_empty() {
        return Err(diags);
    }

    // 3. fixpoint 物化：每轮真推理发现需求；新需求的具体体入列再发现其
    //    体内的模板调用（跨模板/嵌套模板）；无新需求即收敛（有界：每模
    //    板至多 |{I32,Bool}|^参数数 个实例）。
    let mut materialized: BTreeSet<(String, Vec<String>)> = BTreeSet::new();
    let mut instances: Vec<InstanceRecord> = Vec::new();
    let mut by_template: BTreeMap<String, Vec<(SolvedArgs, String)>> = BTreeMap::new();
    let mut all_callsites: BTreeMap<(String, u32, u32), (String, SolvedArgs)> = BTreeMap::new();
    let mut rounds_left = templates.len() * 2 + 2;
    let ordinary_auto = capabilities
        .iter()
        .any(|cap| cap == ace_core::source::AUTO_SOURCE_ADMISSION_CAP);
    loop {
        // 当前工作程序：原始项 + 已物化实例项（模板保留，供后续轮发现）。
        let mut work_items: Vec<Item> = prog.items.clone();
        for (tpl, list) in &by_template {
            for (solved, name) in list {
                let entry = entries.iter().find(|e| &e.name == tpl).expect("same set");
                let args = instance_args(entry, solved);
                let consts = instance_consts(entry, solved);
                let concrete = concretize(entry.item, &args, &consts, name, None);
                work_items.push(Item::Fn(concrete));
            }
        }
        let work = Program { items: work_items };
        let round = discover_round(&work, package, module, capabilities, limits)?;
        for (k, v) in &round.callsites {
            all_callsites.insert(k.clone(), v.clone());
        }
        let mut fresh = false;
        for (tpl, tys) in &round.per_template {
            for (order, (solved, call_site)) in tys {
                if !materialized.insert((tpl.clone(), order.clone())) {
                    continue;
                }
                fresh = true;
                let entry = entries.iter().find(|e| &e.name == tpl).expect("same set");
                if solved.tys.len() != entry.ty_params.len() {
                    diags.push(Diagnostic::new(
                        Stage::Text,
                        "source.instances-unsupported",
                        format!(
                            "template `{tpl}` declares {} type parameter(s) but a call site solved {}",
                            entry.ty_params.len(),
                            solved.tys.len()
                        ),
                        entry.item.span,
                    ));
                    continue;
                }
                // PLAN-963（T-04）：值实参数量必须与声明一致（求解器已核，
                // 这里再核一次——实例身份不接受未对齐的值序列）。
                if solved.consts.len() != entry.const_params.len() {
                    diags.push(Diagnostic::new(
                        Stage::Text,
                        "source.instances-unsupported",
                        format!(
                            "template `{tpl}` declares {} value parameter(s) but a call site wrote {}",
                            entry.const_params.len(),
                            solved.consts.len()
                        ),
                        entry.item.span,
                    ));
                    continue;
                }
                let args = instance_args(entry, solved);
                let consts = instance_consts(entry, solved);
                if !bounds_satisfied(
                    &work,
                    entry,
                    &solved.tys,
                    ordinary_auto.then_some(*call_site),
                    &mut diags,
                ) {
                    continue;
                }
                let name = concrete_name(
                    tpl,
                    &entry.item.type_params,
                    &solved.tys,
                    &solved.consts,
                    &mut taken,
                );
                let logical = sq_hash(
                    INSTANCES_LOGICAL_DOMAIN,
                    &[
                        package.as_bytes(),
                        module.as_bytes(),
                        b"tpl",
                        tpl.as_bytes(),
                    ],
                );
                let sig_version = signature_version(entry.item).as_str().to_string();
                let body_version = match walk_body(&entry.item.body) {
                    Ok(w) => w.version.as_str().to_string(),
                    Err(e) => {
                        diags.push(Diagnostic::new(
                            Stage::Text,
                            "source.instances-unsupported",
                            format!("template body walk failed: {e}"),
                            entry.item.span,
                        ));
                        continue;
                    }
                };
                instances.push(InstanceRecord {
                    logical,
                    key: instance_key(
                        tpl,
                        package,
                        module,
                        &sig_version,
                        &body_version,
                        &entry.item.type_params,
                        &args,
                        &consts,
                    ),
                    template: tpl.clone(),
                    args,
                    consts,
                    concrete_name: name.clone(),
                    sig_version,
                    body_version,
                    demands: 0,
                });
                by_template
                    .entry(tpl.clone())
                    .or_default()
                    .push((solved.clone(), name));
            }
        }
        if !diags.is_empty() {
            return Err(diags);
        }
        if !fresh {
            break;
        }
        rounds_left -= 1;
        if rounds_left == 0 {
            diags.push(Diagnostic::new(
                Stage::Text,
                "source.instances-unsupported",
                "instance demand fixpoint did not converge within its bound",
                Span { start: 0, end: 0 },
            ));
            return Err(diags);
        }
    }
    // 需求计数按最终累计的调用点（跨轮同 span 去重）。
    let mut count_by: BTreeMap<(String, Vec<String>), usize> = BTreeMap::new();
    for (_span, (tpl, solved)) in &all_callsites {
        *count_by.entry((tpl.clone(), order_of(solved))).or_insert(0) += 1;
    }
    for inst in instances.iter_mut() {
        let solved = SolvedArgs {
            tys: inst.args.iter().map(|a| a.ty.clone()).collect(),
            consts: inst.consts.iter().map(|c| c.value).collect(),
        };
        if let Some(c) = count_by.get(&(inst.template.clone(), order_of(&solved))) {
            inst.demands = *c;
        }
    }

    // 4. 脱糖组装：模板位换成其需求实例（规范序）；非模板体调用点按
    //    span→名表重绑；未需求模板移除（不无限实例化）。
    let mut span_to_name: BTreeMap<(String, u32, u32), (String, String)> = BTreeMap::new();
    for ((owner, s0, s1), (tpl, solved)) in &all_callsites {
        if let Some(list) = by_template.get(tpl) {
            if let Some((_, name)) = list.iter().find(|(t, _)| t == solved) {
                span_to_name.insert((owner.clone(), *s0, *s1), (tpl.clone(), name.clone()));
            }
        }
    }
    let mut items: Vec<Item> = Vec::new();
    let mut rebinding_count = 0usize;
    for item in &prog.items {
        match item {
            Item::Fn(f) if !f.type_params.is_empty() => {
                if let Some(list) = by_template.get(&f.name.name) {
                    for (solved, name) in list {
                        let args: Vec<InstanceArg> = f
                            .type_params
                            .iter()
                            .filter(|p| p.kind == TypeParamKind::Type)
                            .zip(solved.tys.iter())
                            .map(|(p, t)| InstanceArg {
                                param: p.name.name.clone(),
                                ty: t.clone(),
                            })
                            .collect();
                        let consts: Vec<InstanceConstArg> = f
                            .type_params
                            .iter()
                            .filter(|p| p.kind == TypeParamKind::Const)
                            .zip(solved.consts.iter())
                            .map(|(p, v)| InstanceConstArg {
                                param: p.name.name.clone(),
                                value: *v,
                            })
                            .collect();
                        items.push(Item::Fn(concretize(
                            f,
                            &args,
                            &consts,
                            name,
                            Some(&span_to_name),
                        )));
                    }
                }
                // 未需求模板：移除。
            }
            Item::Fn(f) => {
                let mut g = f.clone();
                rebinding_count += rebind_callsites_owned(&mut g.body, &f.name.name, &span_to_name);
                items.push(Item::Fn(g));
            }
            other => items.push(other.clone()),
        }
    }
    Ok(InstantiateOutcome {
        program: Program { items },
        instances,
        rebinding_count,
    })
}

/// 完整实例键：逻辑实例 + 模板签名/体版本 + 逐位 substitution + 算法/schema。
///
/// **单参字节兼容**（PLAN-963 §5.5-3）：N=1 时的成分序与 935 完全一致
/// （`logical,sig,body,param,ty,algo,schema`），故历史键/页语义不漂移；
/// 多参只把 `(param,ty)` 序列按声明序延长。
fn instance_key(
    template: &str,
    package: &str,
    module: &str,
    sig_version: &str,
    body_version: &str,
    decls: &[TypeParamDecl],
    args: &[InstanceArg],
    consts: &[InstanceConstArg],
) -> String {
    let logical = sq_hash(
        INSTANCES_LOGICAL_DOMAIN,
        &[
            package.as_bytes(),
            module.as_bytes(),
            b"tpl",
            template.as_bytes(),
        ],
    );
    let mut parts: Vec<String> = vec![
        logical,
        "sig".to_string(),
        sig_version.to_string(),
        "body".to_string(),
        body_version.to_string(),
    ];
    // PLAN-963（T-04）：按**声明序**交错类型/值实参——纯类型实例的字节序与
    // 935 完全一致（`param,ty` 逐位），值位追加 `param,u32,<8 位 hex>`。
    let mut ti = 0usize;
    let mut ci = 0usize;
    for d in decls {
        match d.kind {
            TypeParamKind::Type => {
                if let Some(a) = args.get(ti) {
                    parts.push(a.param.clone());
                    parts.push(ty_suffix(&a.ty).to_string());
                }
                ti += 1;
            }
            TypeParamKind::Const => {
                if let Some(c) = consts.get(ci) {
                    parts.push(c.param.clone());
                    parts.push("u32".to_string());
                    parts.push(format!("{:08x}", c.value));
                }
                ci += 1;
            }
        }
    }
    parts.push(INSTANCES_ALGO.to_string());
    parts.push(INSTANCES_SCHEMA.to_string());
    let refs: Vec<&[u8]> = parts.iter().map(|s| s.as_bytes()).collect();
    sq_hash(INSTANCES_KEY_DOMAIN, &refs)
}

/// 声明序类型实参（`ty_params` 与已解类型按位对齐）。
fn instance_args(entry: &TemplateEntryFull, solved: &SolvedArgs) -> Vec<InstanceArg> {
    entry
        .ty_params
        .iter()
        .zip(solved.tys.iter())
        .map(|(p, t)| InstanceArg {
            param: p.clone(),
            ty: t.clone(),
        })
        .collect()
}

/// 声明序值实参（`const_params` 与已解值按位对齐）。
fn instance_consts(entry: &TemplateEntryFull, solved: &SolvedArgs) -> Vec<InstanceConstArg> {
    entry
        .const_params
        .iter()
        .zip(solved.consts.iter())
        .map(|(p, v)| InstanceConstArg {
            param: p.clone(),
            value: *v,
        })
        .collect()
}

/// 非模板体调用点重绑：span 命中需求表 → 具体实例名（与发现/落位同一
/// 来源——绑定缺口不靠重算所有 caller 掩盖：重绑只发生在真实模板调用点）。
///
/// 遍历覆盖全部子表达式形状（PLAN-963：旧白名单漏 `Index`/`TupleLit`/
/// `MethodCall` 等，藏在其中的模板调用不会重绑——D-962-C1）。
fn rebind_callsites_owned(
    b: &mut Block,
    owner: &str,
    span_to_name: &BTreeMap<(String, u32, u32), (String, String)>,
) -> usize {
    let mut n = 0;
    for_each_block_mut(b, &mut |e| {
        let key = (owner.to_string(), e.span.start as u32, e.span.end as u32);
        match &mut e.kind {
            // PLAN-936（T-08）：CT 需求原子内的模板调用点同样重绑。hash 对
            // 推理透明（其投影=inner 的形状挂在 hash 的 span 上），故需求
            // 调用点以 hash span 为键——命中则重绑 inner 的直接调用。
            ExprKind::HashExpr { expr: inner } => {
                if let Some((tpl, name)) = span_to_name.get(&key) {
                    if let ExprKind::Call { callee, .. } = &mut inner.kind {
                        if &callee.name == tpl {
                            callee.name = name.clone();
                            n += 1;
                        }
                    }
                }
            }
            ExprKind::Call { callee, .. } => {
                if let Some((tpl, name)) = span_to_name.get(&key) {
                    if &callee.name == tpl {
                        callee.name = name.clone();
                        n += 1;
                    }
                }
            }
            // PLAN-963（T-04）：值实参调用点重绑——值已进需求/身份，脱糖后
            // 就是具体实例的普通调用（`rep<2>(21)` → `rep_u32_2(21)`）。
            ExprKind::ConstCall { callee, args, .. } => {
                if let Some((tpl, name)) = span_to_name.get(&key) {
                    if &callee.name == tpl {
                        let mut callee = callee.clone();
                        callee.name = name.clone();
                        e.kind = ExprKind::Call {
                            callee,
                            args: std::mem::take(args),
                        };
                        n += 1;
                    }
                }
            }
            ExprKind::MethodCall { name, instance, .. } => {
                if let Some((template, concrete)) = span_to_name.get(&key) {
                    if template
                        .rsplit_once('.')
                        .is_some_and(|(_, method)| name.name == method)
                    {
                        name.name.clone_from(concrete);
                        *instance = None;
                        n += 1;
                    }
                }
            }
            _ => {}
        }
    });
    n
}
