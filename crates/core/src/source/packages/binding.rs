//! PLAN-960 完整模块包绑定：包闭包身份、use/dep、别名/重导出、公共类型/
//! 方法/常量与模块 store。先建声明图（use/重导出边需无环），值初始化
//! 循环具名诊断；函数互递归合法。绑定只重写名字与全局读写为
//! `module.global.get/set:<sym>` 内在调用形态。普通 Auto 包在导入绑定前登记
//! 生成类型，绑定后按依赖填充字段和方法。不构造 Checked。
mod record_rounds;
use super::*;
use crate::source::ast::*;
use std::collections::{BTreeMap, BTreeSet};

/// 包闭包的一个输入单元：包名、版本（锁身份）、模块 id 与独立源文本。
/// 包发现由宿主（Man 包锁）提供闭包；本层不搜盘。
/// PLAN-1043（T-02）：`provider` = 所选实现来源层（`io.c.at` 等平铺候选中
/// 被选中的那份；与公共源组成同一逻辑模块——每文件独立 parse/CST/span，
/// 语义装配绝不拼文本）。仅 `bind_packages_assembled` 消费；旧入口对
/// 携带层的输入具名拒。
#[derive(Clone, Debug)]
pub struct PackageModuleInput {
    pub package: String,
    pub version: String,
    pub id: String,
    pub source: String,
    pub provider: Option<PackageImplLayer>,
}

impl PackageModuleInput {
    /// An AGE component package whose manifest was resolved and whose active
    /// view sites did not select any of its source modules.
    pub fn component_manifest(package: String, version: String) -> Self {
        Self { package, version, id: "package".into(), source: String::new(), provider: None }
    }

    pub(super) fn is_component_manifest(&self) -> bool {
        self.id == "package" && self.source.is_empty()
    }
}

/// PLAN-1043（T-02）：所选 provider 实现层（kind + 独立源文本）。
#[derive(Clone, Debug)]
pub struct PackageImplLayer {
    pub kind: super::provider_sources::ProviderKind,
    pub source: String,
}

#[derive(Clone, Debug)]
pub struct PackageDiagnostic {
    /// `pkg::mod` 显示键；诊断 span 已归位到该模块源内。
    pub module: String,
    /// 命中的源函数/方法名（若诊断位于函数/方法体内）。
    pub function: Option<String>,
    pub diagnostic: Diagnostic,
}

#[derive(Clone, Debug)]
pub struct PackageSegment {
    pub package: String,
    pub module: String,
    pub source: String,
    pub start: usize,
}

/// 一个模块级全局（const 或 var）。const 不可变；var 为模块私有 store。
#[derive(Clone, Debug)]
pub struct GlobalDecl {
    pub package: String,
    pub module: String,
    pub name: String,
    pub ty: TypeAnn,
    pub mutable: bool,
    /// 本模块源内的名字 span。
    pub span: Span,
    /// PLAN-981（IF-981-ORIGINAL）：初值表达式。此前只留声明类型，导致模块常量
    /// 的**值**（g01 的资源颜色）无法被任何断言看到。
    pub init: Option<super::super::ast::Expr>,
}

#[derive(Clone, Debug)]
pub struct BoundPackages {
    /// `pkg::mod` 显示键。
    pub entry: String,
    pub capabilities: Vec<String>,
    /// 扁平化程序：fn/type 项（含合成 init 函数）与 const/store 声明项，
    /// 名字已 mangle；声明项仅作 `module.global.get/set:` 访问器伪签名的
    /// 类型载体（其值体由 init 函数求值，不在该层解析——见 `globals`）。
    pub program: Program,
    pub units: BTreeMap<String, PackageSyntax>,
    pub segments: Vec<PackageSegment>,
    /// fn 符号 -> (package, module, 源函数名/合成名)。
    pub origins: BTreeMap<String, (String, String, String)>,
    /// type 符号 -> (package, module, 源类型名)。
    pub type_origins: BTreeMap<String, (String, String, String)>,
    /// global 符号 -> 声明（const/store）。
    pub globals: BTreeMap<String, GlobalDecl>,
    /// 实际直接调用边（fn 符号 -> fn 符号集；init 函数与全局伪 owner 亦在列）。
    pub references: BTreeMap<String, BTreeSet<String>>,
    /// 符号 -> 直接读取的全局符号集（fn 体 / 全局初始化表达式）。
    pub global_reads: BTreeMap<String, BTreeSet<String>>,
    /// 值初始化总序（全局符号；跨模块 topo，模块内亦按依赖序）。
    pub init_order: Vec<String>,
    /// 模块初始化序（`pkg::mod` 键；diamond 去重后每模块恰一次）。
    pub module_init_order: Vec<String>,
    /// 每个含全局的模块的 init 函数符号。
    pub module_init_fns: BTreeMap<String, String>,
    pub binding_walks: BTreeSet<String>,
    pub input_hash: String,
    pub grammar_id: String,
}

impl BoundPackages {
    pub fn source_len(&self) -> usize {
        self.segments.last().map_or(0, |s| s.start + s.source.len())
    }
    pub fn is_char_boundary(&self, pos: usize) -> bool {
        self.segments
            .iter()
            .any(|s| pos >= s.start && s.source.is_char_boundary(pos - s.start))
    }
    pub fn enclosing_function(&self, flat_span: Span) -> Option<String> {
        if flat_span.start == 0 && flat_span.end == 0 {
            return None;
        }
        let mut best: Option<(String, Span)> = None;
        let mut consider = |name: String, sp: Span| {
            if sp.start < sp.end && sp.start <= flat_span.start && flat_span.start <= sp.end {
                let len = sp.end.saturating_sub(sp.start);
                if best
                    .as_ref()
                    .is_none_or(|(_, prev)| len < prev.end.saturating_sub(prev.start))
                {
                    best = Some((name, sp));
                }
            }
        };
        for item in &self.program.items {
            match item {
                Item::Fn(f) => {
                    let display = self
                        .origins
                        .get(&f.name.name)
                        .map(|(_, _, n)| n.as_str())
                        .unwrap_or(f.name.name.as_str());
                    if display != "__init" {
                        consider(display.to_owned(), f.span);
                    }
                }
                Item::Type(t) => {
                    for m in &t.methods {
                        let key = format!("{}.{}", t.name.name, m.name.name);
                        let display = self
                            .origins
                            .get(&key)
                            .map(|(_, _, n)| n.clone())
                            .unwrap_or_else(|| m.name.name.clone());
                        consider(display, m.span);
                    }
                }
                Item::Enum(e) => {
                    for m in &e.methods {
                        let key = format!("{}.{}", e.name.name, m.name.name);
                        let display = self
                            .origins
                            .get(&key)
                            .map(|(_, _, n)| n.clone())
                            .unwrap_or_else(|| m.name.name.clone());
                        consider(display, m.span);
                    }
                }
                _ => {}
            }
        }
        best.map(|(name, _)| name)
    }
    pub fn locate(&self, mut diagnostic: Diagnostic) -> PackageDiagnostic {
        let function = self.enclosing_function(diagnostic.span);
        let segment = self
            .segments
            .iter()
            .rev()
            .find(|s| diagnostic.span.start >= s.start);
        let module = segment
            .map(|s| unit_key(&s.package, &s.module))
            .unwrap_or_default();
        if let Some(s) = segment {
            diagnostic.span.start = diagnostic.span.start.saturating_sub(s.start);
            diagnostic.span.end = diagnostic.span.end.saturating_sub(s.start);
        }
        PackageDiagnostic {
            module,
            function,
            diagnostic,
        }
    }
    /// Native `(ModuleId, LocalSpan)` location preserving module-relative offsets.
    pub fn locate_module_span(&self, diagnostic: &Diagnostic) -> super::graph::ModuleSpan {
        let located = self.locate(diagnostic.clone());
        super::graph::ModuleSpan {
            module: super::graph::ModuleId(located.module),
            span: crate::source::item_tree::LocalSpan {
                start: located.diagnostic.span.start,
                end: located.diagnostic.span.end,
            },
        }
    }
    /// 模块键的段起点（扁平坐标）。
    pub fn segment_start(&self, key: &str) -> Option<usize> {
        self.segments
            .iter()
            .find(|s| unit_key(&s.package, &s.module) == key)
            .map(|s| s.start)
    }
}

pub const GLOBAL_GET_PREFIX: &str = "module.global.get:";
pub const GLOBAL_TAKE_PREFIX: &str = "module.global.take:";
pub const GLOBAL_SET_PREFIX: &str = "module.global.set:";

fn fail(
    module_key: &str,
    code: &'static str,
    message: impl Into<String>,
    span: Span,
) -> PackageDiagnostic {
    PackageDiagnostic {
        module: module_key.into(),
        function: None,
        diagnostic: Diagnostic::new(Stage::Bind, code, message, span),
    }
}

fn valid_id(id: &str) -> bool {
    let mut b = id.bytes();
    matches!(b.next(), Some(b'a'..=b'z' | b'A'..=b'Z' | b'_'))
        && b.all(|b| b.is_ascii_alphanumeric() || b == b'_')
}

fn valid_module_id(id: &str, face: Faces) -> bool {
    if id.is_empty() || id.contains("..") {
        return false;
    }
    if face == Faces::Age {
        // PLAN-120（T-14）：包内多级模块路径的 id 是点分标识符
        // （`navigation.filetree.tree_util`），各段仍须是合法标识符；
        // 前导/尾随/连续点是空段，按非法拒绝。
        id.split(['-', '.']).all(valid_id)
    } else {
        // PLAN-1188（T-03）：非 AGE 包面同样接受点分层级模块 id
        // （`tools.registry`、`runtime.agent`），各段仍须是合法标识符。
        id.split('.').all(valid_id)
    }
}

/// PLAN-1188（T-03）：将相对路径 `super.<rest>` 展开为同包候选模块路径列表。
///
/// 语义取自原工程实际写法（`auto-coder/coder/relay/mod.at`、`forge/mod.at`）：
/// - **目录入口 `mod.at`**（id 无父级段，如 `relay`）：`super.flow.GateType` 指同目录的
///   兄弟模块 `relay.flow`——即 `super` = 该目录自身的包内前缀，**不上溯到根**；
///   真正的根模块由无前缀路径（`use relay.profession`）表达。
/// - **普通文件**（id 有父级段，如 `tools.bash`）：`super.errors` 上溯到父目录
///   （根），即 `errors`；也保留同父目录的兄弟候选（`tools.errors`）。
///
/// 无圆点的 id 既可能是根文件（`main.at`）也可能是目录入口，binder 无法从 id 区分，
/// 因此两种候选都给出，由调用方按**实际存在的模块**裁决：根文件里写 `super.x`
/// 不会命中任何模块而具名拒，目录入口则命中兄弟模块。
pub(super) fn resolve_super_candidates(owner_module: &str, path: &[String]) -> Option<Vec<Vec<String>>> {
    let ups = path.iter().take_while(|s| s.as_str() == "super").count();
    if ups != 1 {
        // 仅支持单个 `super`；`super.super` 越出本层，具名拒。
        return None;
    }
    let rest = &path[ups..];
    if rest.is_empty() || rest.iter().any(|s| s == "super") {
        return None;
    }
    let parts: Vec<&str> = owner_module.split('.').collect();
    let mut cands: Vec<Vec<String>> = Vec::new();
    let mut push = |prefix: &[&str]| {
        let mut c: Vec<String> = prefix.iter().map(|s| (*s).to_string()).collect();
        c.extend(rest.iter().cloned());
        if !cands.contains(&c) {
            cands.push(c);
        }
    };
    if parts.len() <= 1 {
        // 目录入口：`super` = 自身前缀（兄弟模块）。根文件则无候选命中。
        push(&parts);
    } else {
        let enclosing = &parts[..parts.len() - 1];
        // 普通文件：先上溯到父目录，再试同父目录的兄弟。
        if enclosing.len() >= 2 {
            push(&enclosing[..enclosing.len() - 1]);
        } else {
            push(&[]);
        }
        push(enclosing);
    }
    Some(cands)
}

/// 扁平坐标诊断归位到所属模块（用于尚未构造 `BoundPackages` 的收尾遍）。
fn locate_flat(segments: &[PackageSegment], mut d: Diagnostic) -> PackageDiagnostic {
    let seg = segments.iter().rev().find(|s| d.span.start >= s.start);
    let module = seg
        .map(|s| unit_key(&s.package, &s.module))
        .unwrap_or_default();
    if let Some(s) = seg {
        d.span.start = d.span.start.saturating_sub(s.start);
        d.span.end = d.span.end.saturating_sub(s.start);
    }
    PackageDiagnostic {
        module,
        function: None,
        diagnostic: d,
    }
}
fn valid_package(pkg: &str) -> bool {
    let mut b = pkg.bytes();
    matches!(b.next(), Some(b'a'..=b'z'))
        && b.all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}
fn valid_version(v: &str) -> bool {
    !v.is_empty()
        && v.bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-' | b'+' | b'_'))
}

pub fn unit_key(package: &str, module: &str) -> String {
    format!("{package}::{module}")
}
/// PLAN-981：AGE node 的稳定符号（领域命名空间，与 fn/type/const 分开）。
pub fn age_node_symbol(package: &str, name: &str) -> String {
    format!("n{}_{}_{}", package.len(), sym_part(package), name)
}

fn split_key(key: &str) -> (&str, &str) {
    key.split_once("::").unwrap_or((key, ""))
}
/// 包名含 `-` 时在符号中以 `_` 表示（符号须为合法标识符）；长度前缀保证无歧义。
fn sym_part(s: &str) -> String {
    s.replace('-', "_")
}

fn module_symbol(module: &str) -> String {
    if !module.contains(['-', '.']) {
        return format!("m{}_{}", module.len(), module);
    }
    // Route aliases are exact file stems. Keep the escaped namespace distinct
    // from plain module IDs such as `code_editor`.
    use std::fmt::Write;
    let mut escaped = format!("mh{}_", module.len());
    for byte in module.bytes() {
        write!(escaped, "{byte:02x}").unwrap();
    }
    escaped
}

/// fn 符号：entry 模块的 `main` 保持 `main`；其余
/// `p{包长}_{包}m{模块长}_{模块}_{名}`（长度前缀保证无歧义）。
pub fn fn_symbol(package: &str, module: &str, name: &str, entry: &str) -> String {
    if unit_key(package, module) == entry && name == "main" {
        "main".into()
    } else {
        format!(
            "p{}_{}{}_{}",
            package.len(),
            sym_part(package),
            module_symbol(module),
            name
        )
    }
}

pub(crate) fn unqualified_fn_symbol(symbol: &str) -> Option<&str> {
    let (size, suffix) = symbol.strip_prefix('p')?.split_once('_')?;
    let module = suffix.get(size.parse::<usize>().ok()?..)?.strip_prefix('m')?;
    let (encoded, module) = module.strip_prefix('h').map_or((false, module), |rest| (true, rest));
    let (size, suffix) = module.split_once('_')?;
    let size = size.parse::<usize>().ok()?.checked_mul(if encoded { 2 } else { 1 })?;
    suffix.get(size..)?.strip_prefix('_')
}

pub(crate) fn is_age_state_getter_symbol(symbol: &str) -> bool {
    unqualified_fn_symbol(symbol).unwrap_or(symbol).starts_with("__age_state_")
}
/// type 符号：`t{包长}_{包}m{模块长}_{模块}_{名}`。
pub fn type_symbol(package: &str, module: &str, name: &str) -> String {
    format!(
        "t{}_{}{}_{}",
        package.len(),
        sym_part(package),
        module_symbol(module),
        name
    )
}
/// global（const/store）符号：`g{包长}_{包}m{模块长}_{模块}_{名}`。
pub fn global_symbol(package: &str, module: &str, name: &str) -> String {
    format!(
        "g{}_{}{}_{}",
        package.len(),
        sym_part(package),
        module_symbol(module),
        name
    )
}
/// 模块 init 函数符号：`i{包长}_{包}m{模块长}_{模块}`。
pub fn init_symbol(package: &str, module: &str) -> String {
    format!(
        "i{}_{}{}",
        package.len(),
        sym_part(package),
        module_symbol(module)
    )
}

struct UnitDecls {
    fns: BTreeMap<String, Span>,
    types: BTreeMap<String, Span>,
    specs: BTreeMap<String, Span>,
    consts: BTreeMap<String, Span>,
    stores: BTreeMap<String, Span>,
}

enum Target {
    Fn(String),
    Type(String),
    Const(String),
    /// PLAN-981（IF-981-ORIGINAL）：导入的是 AGE **node 声明**（领域引用目标）。
    /// 带稳定符号，但**不**进入值/类型命名空间。
    Node(String),
}

struct BoundImport {
    symbol: String,
    is_type: bool,
    is_const: bool,
    /// PLAN-1064 T-MODULE-I r2: a module-scope import (`use demo`) — the
    /// bound name is a module namespace; members stay qualified.
    is_module: bool,
}

/// 绑定宿主提供的包闭包。无文件系统发现、源拼接、parser 回退、类型
/// 合成或 Checked 构造；可见性与初始化序在此裁定。
pub fn bind_packages(
    inputs: &[PackageModuleInput],
    entry: &str,
    caps: &[String],
    budget: FrontBudget,
) -> Result<BoundPackages, PackageDiagnostic> {
    bind_packages_face(inputs, entry, caps, budget, Faces::Plain)
}

/// PLAN-946（T-02）：aggregates 域的包绑定（同一身份/预算/std 保留/装配
/// 门与绑定走查；模块解析换 packages-aggregates 裁剪面——集合族最小语句
/// 面 + `?T` 可选类型位。见 `parse_package_source_aggregates`）。
pub fn bind_packages_aggregates(
    inputs: &[PackageModuleInput],
    entry: &str,
    caps: &[String],
    budget: FrontBudget,
) -> Result<BoundPackages, PackageDiagnostic> {
    bind_packages_face(inputs, entry, caps, budget, Faces::Aggregates)
}

/// Bind ordinary Auto source in a host-supplied package closure.
pub fn bind_packages_auto(
    inputs: &[PackageModuleInput],
    entry: &str,
    caps: &[String],
    budget: FrontBudget,
) -> Result<BoundPackages, PackageDiagnostic> {
    bind_packages_auto_with_context(
        inputs,
        entry,
        caps,
        budget,
        &super::PackageAssemblyContext::local_av(),
    )
}

/// Bind the ordinary language package face with an explicit target context.
pub fn bind_packages_auto_with_context(
    inputs: &[PackageModuleInput],
    entry: &str,
    caps: &[String],
    budget: FrontBudget,
    context: &super::PackageAssemblyContext,
) -> Result<BoundPackages, PackageDiagnostic> {
    bind_packages_face_with(
        inputs,
        entry,
        caps,
        budget,
        Faces::Auto,
        &crate::source::age_component::ComponentScenario {
            instances: 0,
            ops: Vec::new(),
        },
        None,
        Some(context),
        None,
    )
}

/// Bind the compiler-generated world with the types of its managed empty
/// tables. The declaration and reset expressions keep their source spans.
pub fn bind_generated_world(
    input: PackageModuleInput,
    entry: &str,
    caps: &[String],
    budget: FrontBudget,
    tables: &BTreeMap<String, TypeWord>,
) -> Result<BoundPackages, PackageDiagnostic> {
    bind_generated_world_with_locals(input, entry, caps, budget, tables, &[])
}

/// Bind generated storage and the mutable scalar locals that use the host's
/// Float arithmetic from their initializer onward. Each local is identified
/// by its outer declaration in `function::local` form.
pub fn bind_generated_world_with_locals(
    input: PackageModuleInput,
    entry: &str,
    caps: &[String],
    budget: FrontBudget,
    tables: &BTreeMap<String, TypeWord>,
    float_locals: &[&str],
) -> Result<BoundPackages, PackageDiagnostic> {
    if !caps.iter().any(|cap| cap == GENERATED_WORLD_CAPABILITY) {
        return Err(fail(
            entry,
            "source.generated-tables",
            "missing generated world capability",
            Span { start: 0, end: 0 },
        ));
    }
    bind_packages_face_with(
        &[input],
        entry,
        caps,
        budget,
        Faces::Auto,
        &crate::source::age_component::ComponentScenario {
            instances: 0,
            ops: Vec::new(),
        },
        None,
        Some(&super::PackageAssemblyContext::local_av()),
        Some((tables, float_locals)),
    )
}

/// PLAN-981（IF-981-MODULE）：`age-package` 面的包绑定 —— 同一绑定器、同一
/// 身份/预算/可见性/初始化序规则，只换解析裁剪（包模块面 ∪ AGE 组件面）。
///
/// 与 [`bind_packages`] 的关系是**同一条**链：领域候选与该模块的普通包项在
/// 同一次解析里产出，绑定走查不区分二者（AGE 行的行为已是普通隐藏函数）。
pub fn bind_packages_age(
    inputs: &[PackageModuleInput],
    entry: &str,
    caps: &[String],
    budget: FrontBudget,
    scenario: &crate::source::age_component::ComponentScenario,
) -> Result<PackagedAge, PackageDiagnostic> {
    bind_packages_age_mode(inputs, entry, caps, budget, scenario, false)
}

pub(crate) fn bind_packages_age_mode(
    inputs: &[PackageModuleInput],
    entry: &str,
    caps: &[String],
    budget: FrontBudget,
    scenario: &crate::source::age_component::ComponentScenario,
    runtime_state: bool,
) -> Result<PackagedAge, PackageDiagnostic> {
    let default_filter = crate::source::age_package::WidgetRuntimeFilter::EagerAll;
    bind_packages_age_mode_filtered(inputs, entry, caps, budget, scenario, runtime_state, &default_filter)
}

pub(crate) fn bind_packages_age_mode_filtered(
    inputs: &[PackageModuleInput],
    entry: &str,
    caps: &[String],
    budget: FrontBudget,
    scenario: &crate::source::age_component::ComponentScenario,
    runtime_state: bool,
    runtime_filter: &crate::source::age_package::WidgetRuntimeFilter,
) -> Result<PackagedAge, PackageDiagnostic> {
    let mut collected: Vec<PackagedAgeComponent> = Vec::new();
    let mut widget_refs = crate::source::age_package::AgeWidgetRefs::new();
    let mut runtime_components = Vec::new();
    let bound = bind_packages_face_with(
        inputs,
        entry,
        caps,
        budget,
        Faces::Age,
        scenario,
        Some(AgeBindingOutput {
            components: &mut collected,
            widget_refs: &mut widget_refs,
            runtime_components: runtime_state.then_some(&mut runtime_components),
            runtime_filter,
        }),
        None,
        None,
    )?;
    let sources = bound
        .segments
        .iter()
        .map(|s| crate::source::age_package::AgeModuleSource {
            key: unit_key(&s.package, &s.module),
            source_len: s.source.len(),
            flat_start: s.start,
        })
        .collect();
    Ok(PackagedAge {
        grammar_id: bound.grammar_id.clone(),
        bound,
        age_components: collected,
        sources,
        widget_refs,
        runtime_components,
    })
}

/// PLAN-981：`age-package` 面绑定的产物（绑定图 + 每模块 AGE 候选 + 源事实）。
pub struct PackagedAge {
    pub bound: BoundPackages,
    pub age_components: Vec<PackagedAgeComponent>,
    pub sources: Vec<crate::source::age_package::AgeModuleSource>,
    pub grammar_id: String,
    pub(crate) widget_refs: crate::source::age_package::AgeWidgetRefs,
    pub(crate) runtime_components: Vec<crate::source::age_package::AgeWidgetRuntimeComponent>,
}

struct AgeBindingOutput<'a> {
    components: &'a mut Vec<PackagedAgeComponent>,
    widget_refs: &'a mut crate::source::age_package::AgeWidgetRefs,
    runtime_components: Option<&'a mut Vec<crate::source::age_package::AgeWidgetRuntimeComponent>>,
    runtime_filter: &'a crate::source::age_package::WidgetRuntimeFilter,
}

/// PLAN-981：一个模块里的 AGE 组件候选（未受信）+ 其隐藏求值函数名。
pub struct PackagedAgeComponent {
    pub module: String,
    pub node: crate::source::age_component::ComponentNode,
    pub(crate) module_imports: Vec<PackageImport>,
    /// 文本叶的 (隐藏函数源名, 原模块内 span)，与 `node.view.texts` 同序。
    pub text_fns: Vec<(String, Span)>,
    /// PLAN-981 B-W1（IF-981-PROOF-AV）：场景属性值函数的登记事实（按发射序）。
    pub scene_fns: Vec<crate::source::age_package::AgeSceneValueFn>,
}

fn bind_packages_face(
    inputs: &[PackageModuleInput],
    entry: &str,
    caps: &[String],
    budget: FrontBudget,
    face: Faces,
) -> Result<BoundPackages, PackageDiagnostic> {
    bind_packages_face_with(
        inputs,
        entry,
        caps,
        budget,
        face,
        &crate::source::age_component::ComponentScenario {
            instances: 0,
            ops: Vec::new(),
        },
        None,
        None,
        None,
    )
}

/// PLAN-981：包面的三态（plain / aggregates / age）。
#[derive(Clone, Copy, PartialEq, Eq)]
enum Faces {
    Plain,
    Auto,
    Aggregates,
    /// PLAN-972：装配 aggregates 线（aggregates 全表面 + ct 装配项）。
    AggregatesCt,
    Age,
}

#[allow(clippy::too_many_arguments)]
fn bind_packages_face_with(
    inputs: &[PackageModuleInput],
    entry: &str,
    caps: &[String],
    budget: FrontBudget,
    face: Faces,
    scenario: &crate::source::age_component::ComponentScenario,
    mut age_out: Option<AgeBindingOutput<'_>>,
    context: Option<&super::PackageAssemblyContext>,
    generated_types: Option<(&BTreeMap<String, TypeWord>, &[&str])>,
) -> Result<BoundPackages, PackageDiagnostic> {
    let zero = Span { start: 0, end: 0 };
    let mut units = BTreeMap::new();
    let mut component_manifests = BTreeSet::new();
    let mut total = 0usize;
    let mut age_stores = BTreeMap::new();
    let mut age_modules = BTreeSet::new();
    if face == Faces::Age {
        for input in inputs {
            if input.source.len() > budget.work_bytes {
                return Err(fail(&unit_key(&input.package, &input.id), "source.resource", "module input byte budget", zero));
            }
            let key = unit_key(&input.package, &input.id);
            age_modules.insert(key.clone());
            if !declares_age_store(input) {
                continue;
            }
            let stores = crate::source::cst::parse_age_store_declarations(&input.source, budget)
                .map_err(|mut diagnostics| PackageDiagnostic {
                    module: key.clone(),
                    function: None,
                    diagnostic: diagnostics.remove(0),
                })?;
            if !stores.is_empty() {
                age_stores.insert(key, stores);
            }
        }
    }
    let skip_static_scenario_fns = age_out.as_ref().is_some_and(|out| {
        out.runtime_components.is_some()
            && matches!(
                out.runtime_filter,
                crate::source::age_package::WidgetRuntimeFilter::LazyStartup { .. }
                    | crate::source::age_package::WidgetRuntimeFilter::SingleHandler { .. }
            )
    });
    for input in inputs {
        // PLAN-1043：provider 层只走装配入口（显式上下文/选择/身份）。
        if input.provider.is_some() {
            return Err(fail(
                &unit_key(&input.package, &input.id),
                "source.assembly.context",
                "a provider implementation layer requires bind_packages_assembled (explicit backend/provider/target context)",
                zero,
            ));
        }
        let key = unit_key(&input.package, &input.id);
        total = total
            .checked_add(input.source.len())
            .ok_or_else(|| fail(&key, "source.resource", "module input byte budget", zero))?;
        if total > budget.work_bytes {
            return Err(fail(
                &key,
                "source.resource",
                "module input byte budget",
                zero,
            ));
        }
        if !valid_package(&input.package)
            || !valid_version(&input.version)
            || !valid_module_id(&input.id, face)
            || units.contains_key(&key)
            || component_manifests.contains(&key)
        {
            return Err(fail(
                &key,
                "source.module-identity",
                "invalid or duplicate package/module identity",
                zero,
            ));
        }
        // PLAN-945：包名 `std` 保留给冻结公共标准库切片。
        let age_json = face == Faces::Age && super::stdlib::is_frozen_age_json_module(input);
        let auto_std = face == Faces::Auto && super::stdlib::is_frozen_auto_std_module(input);
        let in_face = caps.iter().any(|c| c == super::IN_CAPABILITY);
        if input.package == super::stdlib::STDLIB_PACKAGE
            && !super::stdlib::is_frozen_std_module(&input.id, &input.version, &input.source)
            && !age_json
            && !auto_std
            && !(face == Faces::Auto
                && in_face
                && super::stdlib::is_frozen_std_assembled_module(
                    &input.id,
                    &input.version,
                    &input.source,
                    input
                        .provider
                        .as_ref()
                        .map(|l| (&l.kind, l.source.as_str())),
                ))
            && !(face == Faces::Auto
                && in_face
                && super::stdlib::is_frozen_std_sys_module(
                    &input.id,
                    &input.version,
                    &input.source,
                ))
        {
            return Err(fail(
                &key,
                super::stdlib::STDLIB_RESERVED,
                "package name `std` is reserved for the frozen ACE stdlib slice (PLAN-945)",
                zero,
            ));
        }
        if face == Faces::Age && input.is_component_manifest() {
            component_manifests.insert(key);
            continue;
        }
        // PLAN-981（W1 跨模块实例身份）：本模块在**包级组件声明序**里的起始
        // 下标 = 之前模块已收的候选数（多模块 node 序号不撞号）。
        let node_base = age_out.as_ref().map_or(0, |out| out.components.len());
        // PLAN-981：AGE 面的解析要带消费者场景（实例数/定向事件），故按面
        // 直接调用而不是取函数指针（其它面的参数面保持不变）。
        let parsed = match face {
            Faces::Aggregates => parse_package_source_aggregates(&input.source, caps, budget),
            Faces::AggregatesCt => parse_package_source_aggregates_ct(&input.source, caps, budget),
            Faces::Age if age_json => parse_package_source(&input.source, caps, budget),
            Faces::Age => {
                parse_package_source_age_with_style_dependencies(
                    &input.source,
                    caps,
                    budget,
                    scenario,
                    node_base,
                    input.package != split_key(entry).0,
                    Some(super::AgeStoreImports {
                        package: &input.package,
                        module_key: &key,
                        modules: &age_modules,
                        stores: &age_stores,
                        projection_errors: None,
                        view_data_overrides: age_out
                            .as_ref()
                            .and_then(|out| out.runtime_filter.view_data_overrides()),
                        model_data_hints: age_out
                            .as_ref()
                            .and_then(|out| out.runtime_filter.model_data_hints()),
                        frozen_built_lists: age_out
                            .as_ref()
                            .and_then(|out| out.runtime_filter.frozen_built_lists()),
                    }),
                    skip_static_scenario_fns,
                )
            }
            Faces::Plain => parse_package_source(&input.source, caps, budget),
            Faces::Auto if generated_types.is_some() => {
                crate::source::cst::parse_packages_front_generated_world(&input.source, budget)
            }
            Faces::Auto => crate::source::cst::parse_packages_front_auto(&input.source, budget),
        };
        let mut syntax = parsed.map_err(|mut ds| PackageDiagnostic {
            module: key.clone(),
            function: None,
            diagnostic: ds.remove(0),
        })?;
        if let Some((tables, float_locals)) = generated_types {
            fold_generated_startup(&key, &mut syntax.program)?;
            bind_generated_tables(&key, &mut syntax.program, tables)?;
            bind_generated_float_locals(&key, &mut syntax.program, float_locals)?;
        }
        // PLAN-981：本模块的 AGE 候选（未受信）+ 其隐藏函数源名，收进产物。
        if let Some(out) = age_out.as_mut() {
            for (node, text_fns, scene_fns) in &syntax.age_components {
                out.components.push(PackagedAgeComponent {
                    module: key.clone(),
                    node: node.clone(),
                    module_imports: syntax.imports.clone(),
                    text_fns: text_fns.clone(),
                    scene_fns: scene_fns.clone(),
                });
            }
        }
        units.insert(key, syntax);
    }
    // PLAN-1097 T-03b: complete inferred AGE signatures package-wide. A
    // return that calls a function declared in another unit needs that unit's
    // concrete result; the per-unit parse only leaves the `Inferred` marker.
    if face == Faces::Age {
        // Fixed point: a unit's inferred result can feed another unit's
        // completion (016's `days` calls `build_month_grid`), so refresh the
        // cross-unit seed and retry while the Inferred count drops.
        let mut last_error: Option<PackageDiagnostic> = None;
        for _round in 0..(units.len() * 2 + 2) {
            let mut seed: BTreeMap<String, TypeAnn> = BTreeMap::new();
            for syntax in units.values() {
                for item in &syntax.program.items {
                    if let Item::Fn(function) = item {
                        if function.ret.kind != TypeRef::Inferred
                            && !matches!(function.ret.kind, TypeRef::Builtin(TypeWord::Void))
                        {
                            seed.entry(function.name.name.clone())
                                .or_insert_with(|| function.ret.clone());
                        }
                    }
                }
            }
            let before = inferred_signature_count(&units);
            let mut round_error = None;
            for (key, syntax) in units.iter_mut() {
                if !needs_signature_completion(&syntax.program) {
                    continue;
                }
                if let Err(mut ds) =
                    crate::source::infer::complete_with_seed(&mut syntax.program, &seed)
                {
                    round_error = Some(PackageDiagnostic {
                        module: key.clone(),
                        function: None,
                        diagnostic: ds.remove(0),
                    });
                }
            }
            let after = inferred_signature_count(&units);
            let had_round_error = round_error.is_some();
            if let Some(error) = round_error {
                last_error = Some(error);
            }
            if after == 0 {
                // A completion error is fatal even if the pass left the
                // program concrete enough to count zero slots (partial write).
                if !had_round_error {
                    last_error = None;
                }
                break;
            }
            if after >= before {
                if last_error.is_none() {
                    if let Some((module, name)) = first_inferred_signature(&units) {
                        last_error = Some(PackageDiagnostic {
                            module,
                            function: None,
                            diagnostic: crate::atom_text::Diagnostic::new(
                                crate::atom_text::Stage::Bind,
                                "source.inference",
                                format!(
                                    "the return type of `{name}` cannot be inferred from its body"
                                ),
                                zero,
                            ),
                        });
                    }
                }
                break;
            }
        }
        if let Some(error) = last_error {
            return Err(error);
        }
    }
    // PLAN-1097 T-03b: page-only computed evaluators may carry an inferred
    // return that names a record from a sibling unit. The AC event lane drops
    // those evaluators after binding, so a unit-local copy of the declaration
    // is enough for the bind; the capability keeps this off the AV lane.
    if face == Faces::Age
        && caps.iter().any(|cap| cap == super::PAGE_ONLY_TYPE_BRIDGE_CAPABILITY)
    {
        let mut declarations: BTreeMap<String, TypeItem> = BTreeMap::new();
        for syntax in units.values() {
            for item in &syntax.program.items {
                if let Item::Type(ty) = item {
                    declarations.entry(ty.name.name.clone()).or_insert_with(|| ty.clone());
                }
            }
        }
        for syntax in units.values_mut() {
            let mut declared: BTreeSet<String> = syntax
                .program
                .items
                .iter()
                .filter_map(|item| match item {
                    Item::Type(ty) => Some(ty.name.name.clone()),
                    _ => None,
                })
                .collect();
            // A name the unit already imports is visible through the import
            // map; a local copy would be a duplicate declaration.
            let imported: BTreeSet<String> = syntax
                .imports
                .iter()
                .map(|import| import.bound_name().to_string())
                .collect();
            let mut needed: BTreeSet<String> = BTreeSet::new();
            for item in &syntax.program.items {
                if let Item::Fn(function) = item {
                    if function.name.name.starts_with(crate::source::age_package::AGE_PACKAGE_HIDDEN_PREFIX) {
                        collect_record_names(&function.ret, &mut needed);
                        for param in &function.params {
                            collect_record_names(&param.ty, &mut needed);
                        }
                    }
                }
            }
            for name in needed {
                if declared.contains(&name) || imported.contains(&name) {
                    continue;
                }
                let Some(ty) = declarations.get(&name) else {
                    continue;
                };
                let ready = ty
                    .fields
                    .iter()
                    .all(|field| type_item_names(&field.ty).iter().all(|dep| declared.contains(dep)));
                if ready {
                    syntax.program.items.push(Item::Type(ty.clone()));
                    declared.insert(name);
                }
            }
        }
    }
    if let Some(out) = age_out.as_ref() {
        let mut dir_pkgs: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
        for component in out.components.iter() {
            for pkg_import in &component.node.package_imports {
                if let Some(directory) = pkg_import
                    .directory
                    .rsplit(['/', '\\'])
                    .find(|part| !part.is_empty())
                {
                    dir_pkgs
                        .entry(directory.to_string())
                        .or_default()
                        .insert(pkg_import.package.name.clone());
                }
            }
        }
        let unit_keys: BTreeSet<String> = units.keys().cloned().collect();
        let resolve_inherited_target = |owner: &str, path: &[String]| -> Option<(String, String)> {
            let (owner_pkg, _) = split_key(owner);
            match path.len() {
                2 => Some((unit_key(owner_pkg, &path[0]), path[1].clone())),
                n if n >= 3 => {
                    let sym = path[n - 1].clone();
                    let cross_key = unit_key(&path[0], &path[1..n - 1].join("."));
                    if unit_keys.contains(&cross_key) {
                        return Some((cross_key, sym));
                    }
                    let intra_key = unit_key(owner_pkg, &path[..n - 1].join("."));
                    if unit_keys.contains(&intra_key) {
                        return Some((intra_key, sym));
                    }
                    if n == 3 {
                        if let Some(pkgs) = dir_pkgs.get(&path[0]) {
                            let mut matches = pkgs
                                .iter()
                                .map(|pkg| unit_key(pkg, &path[1]))
                                .filter(|k| unit_keys.contains(k));
                            if let Some(first) = matches.next() {
                                if matches.all(|other| other == first) {
                                    return Some((first, sym));
                                }
                            }
                        }
                    }
                    None
                }
                _ => None,
            }
        };
        // Each imported Store hands its consumer the referenced imports of its
        // own unit (a Store that calls backend functions keeps them reachable).
        let referenced_imports = |store: &super::super::age_component::ImportedStore| {
            units.get(&store.module).map(|provider| {
                provider.imports.iter()
                    .filter(|import| provider.referenced.contains(import.bound_name()))
                    .cloned().collect::<Vec<_>>()
            })
        };
        let inherited = out.components.iter()
            .flat_map(|component| component.node.imported_stores.iter().map(move |store| (store, component)))
            .filter_map(|(store, component)| {
                referenced_imports(store).map(|imports| (component.module.clone(), store.clone(), imports))
            })
            .collect::<Vec<_>>();
        for (module, store, inherited_imports) in inherited {
            let existing_targets: BTreeMap<String, Option<(String, String)>> = {
                let unit = units.get(&module).expect("checked Store consumer module");
                unit.imports
                    .iter()
                    .map(|existing| {
                        (
                            existing.bound_name().to_owned(),
                            resolve_inherited_target(&module, &existing.path),
                        )
                    })
                    .collect()
            };
            let unit = units.get_mut(&module).expect("checked Store consumer module");
            let (_, provider) = split_key(&store.module);
            unit.imports.retain(|import| !matches!(import.path.as_slice(), [unit, name]
                if unit == provider && name == &store.name));
            for import in inherited_imports {
                // PLAN-1135: a consumer may already hold the declaration itself (a host
                // prep inlines the Store's record imports into the page and blanks its
                // own import line); that copy serves, and a second import would be a
                // duplicate declaration of the name.
                let inlined = |item: &Item| match item {
                    Item::Fn(f) => f.name.name == import.bound_name(),
                    Item::Type(t) => t.name.name == import.bound_name(),
                    _ => false,
                };
                if unit.program.items.iter().any(&inlined) {
                    unit.referenced.insert(import.bound_name().to_owned());
                    continue;
                }
                if let Some(existing) = unit.imports.iter().find(|existing| existing.bound_name() == import.bound_name()) {
                    let same_resolved = matches!(
                        (
                            existing_targets.get(existing.bound_name()).and_then(|t| t.as_ref()),
                            resolve_inherited_target(&store.module, &import.path).as_ref(),
                        ),
                        (Some(a), Some(b)) if a == b
                    );
                    let same_target = same_resolved
                        || existing.path == import.path
                        || (existing.path.len() >= 2
                            && import.path.len() >= 2
                            && (existing.path.ends_with(&import.path)
                                || import.path.ends_with(&existing.path)));
                    if !same_target {
                        return Err(fail(&module, "source.age.store-import",
                            format!("Store dependency `{}` conflicts with an import in this widget", import.bound_name()),
                            existing.span));
                    }
                } else {
                    unit.imports.push(import.clone());
                }
                unit.referenced.insert(import.bound_name().to_owned());
            }
        }
        // PLAN-111: an application may declare several Stores and bind only
        // some of them in one page (023's login page uses the auth Store
        // alone while the article Store unit is still in the package). A
        // package that binds no Store at all keeps rejecting every unused one.
        let binds_any_store = out
            .components
            .iter()
            .any(|component| !component.node.imported_stores.is_empty());
        for (module, stores) in &age_stores {
            if binds_any_store {
                continue;
            }
            if !out.components.iter().any(|component| component.module == *module
                || component
                    .node
                    .imported_stores
                    .iter()
                    .any(|store| store.module == *module))
            {
                return Err(fail(module, "source.age.component-unsupported",
                    format!("store `{}` has no checked widget consumer", stores[0].name.name), stores[0].span));
            }
        }
        if !scenario.ops.is_empty() && out.components.iter().any(|component| !component.node.imported_stores.is_empty()) {
            return Err(fail(entry, "source.age.store-runtime",
                "shared Stores require a live widget session for events", zero));
        }
    }
    let mut augmented = Vec::new();
    if face == Faces::Age
        && units.iter().any(|(key, unit)| needs_age_math(key, unit, &units))
    {
        let math = super::stdlib::age_math_input();
        let syntax = parse_package_source_age(&math.source, caps, budget, scenario, 0)
            .map_err(|mut ds| PackageDiagnostic {
                module: super::stdlib::AGE_MATH_MODULE.into(),
                function: None,
                diagnostic: ds.remove(0),
            })?;
        let key = super::stdlib::AGE_MATH_MODULE;
        total = total.checked_add(math.source.len()).filter(|total| *total <= budget.work_bytes)
            .ok_or_else(|| fail(key, "source.resource", "module input byte budget", zero))?;
        units.insert(key.into(), syntax);
        augmented.push(math);
    }
    if face == Faces::Age
        && units.iter().any(|(key, unit)| needs_age_math3d(key, unit, &units))
    {
        let math3d = super::stdlib::age_math3d_input();
        let syntax = parse_package_source_age(&math3d.source, caps, budget, scenario, 0)
            .map_err(|mut ds| PackageDiagnostic {
                module: super::stdlib::AGE_MATH3D_MODULE.into(),
                function: None,
                diagnostic: ds.remove(0),
            })?;
        let key = super::stdlib::AGE_MATH3D_MODULE;
        total = total.checked_add(math3d.source.len()).filter(|total| *total <= budget.work_bytes)
            .ok_or_else(|| fail(key, "source.resource", "module input byte budget", zero))?;
        units.insert(key.into(), syntax);
        augmented.push(math3d);
    }
    if face == Faces::Age
        && !units.contains_key("std::json")
        && units.values().any(|unit| unit.imports.iter().any(|import| {
            matches!(import.path.as_slice(), [package, module, ..] if package == "std" && module == "json")
                && (import.reexport || unit.referenced.contains(import.bound_name()) || import.path.len() == 2)
        }))
    {
        let json = super::stdlib::age_json_input();
        let key = unit_key(&json.package, &json.id);
        if total.checked_add(json.source.len()).is_none_or(|total| total > budget.work_bytes) {
            return Err(fail(&key, "source.resource", "module input byte budget", zero));
        }
        let syntax = parse_package_source(&json.source, caps, budget)
            .map_err(|mut diagnostics| PackageDiagnostic {
                module: key.clone(),
                function: None,
                diagnostic: diagnostics.remove(0),
            })?;
        units.insert(key, syntax);
        augmented.push(json);
    }
    if face == Faces::Auto
        && !units.contains_key("std::json")
        && units.values().any(|unit| {
            unit.imports.iter().any(|import| {
                matches!(import.path.as_slice(), [pkg, mod_name, ..] if pkg == "std" && mod_name == "json")
            }) || unit.program.items.iter().any(|item| {
                matches!(
                    item,
                    Item::Type(t) if t.conforms.iter().any(|c| c.name.name == "JsonEncodable")
                )
            })
        })
    {
        let json = super::stdlib::auto_json_input();
        let key = unit_key(&json.package, &json.id);
        total = total
            .checked_add(json.source.len())
            .filter(|total| *total <= budget.work_bytes)
            .ok_or_else(|| fail(&key, "source.resource", "module input byte budget", zero))?;
        let syntax = crate::source::cst::parse_packages_front_auto(&json.source, budget).map_err(
            |mut diagnostics| PackageDiagnostic {
                module: key.clone(),
                function: None,
                diagnostic: diagnostics.remove(0),
            },
        )?;
        units.insert(key, syntax);
        augmented.push(json);
    }
    if face == Faces::Auto
        && !units.contains_key("std::csv")
        && units.values().any(|unit| {
            unit.imports.iter().any(|import| {
                matches!(import.path.as_slice(), [pkg, mod_name, ..] if pkg == "std" && mod_name == "csv")
                    || matches!(import.path.as_slice(), [pkg, s1, s2, ..] if pkg == "std" && s1 == "encoding" && s2 == "csv")
            })
        })
    {
        let csv = super::stdlib::auto_csv_input();
        let key = unit_key(&csv.package, &csv.id);
        let _ = total
            .checked_add(csv.source.len())
            .filter(|total| *total <= budget.work_bytes)
            .ok_or_else(|| fail(&key, "source.resource", "module input byte budget", zero))?;
        let syntax = crate::source::cst::parse_packages_front_auto(&csv.source, budget).map_err(
            |mut diagnostics| PackageDiagnostic {
                module: key.clone(),
                function: None,
                diagnostic: diagnostics.remove(0),
            },
        )?;
        units.insert(key, syntax);
        augmented.push(csv);
    }
    let inputs = if augmented.is_empty() {
        inputs
    } else {
        augmented.splice(0..0, inputs.iter().cloned());
        &augmented
    };
    // PLAN-981（W1 跨模块实例身份，2026-11-18 第六批）：场景 `Send`/`SendArgs`
    // 的**声明级**核对（arity/载荷域）在**包级**一次做——`ForNode{node}` 的
    // 下标是包级组件声明序（`age_out` 的 push 次序 = 输入模块序 × 模块内声明
    // 序）。逐模块做会误拒跨模块定向（UI058 T-05 实测：两模块各一个 node 时
    // `ForNode{1}` 报 "package declares 1 component(s)"）。
    if let Some(out) = age_out.as_mut() {
        let single_handler_mode = matches!(
            out.runtime_filter,
            crate::source::age_package::WidgetRuntimeFilter::SingleHandler { .. }
        );
        let available_packages = inputs.iter().map(|unit| unit.package.as_str()).collect();
        let view_data_overrides = out.runtime_filter.view_data_overrides();
        let model_data_hints = out.runtime_filter.model_data_hints();
        let frozen_built_lists = out.runtime_filter.frozen_built_lists();
        let sites = crate::source::age_package::widget_lists::bind(
            out.components,
            &mut units,
            entry,
            scenario,
            &available_packages,
            &age_modules,
            &age_stores,
            view_data_overrides,
            model_data_hints,
            frozen_built_lists,
        )?;
        if !single_handler_mode {
            if out.runtime_components.is_some() {
                crate::source::age_package::text_input::bind(out.components);
                // PLAN-1176: synthesize checked handlers for inline view event
                // lambdas (`oninput: () => { ... }`, `onclick: () => { ... }`)
                // before `bind_widget_packages` and `add_widget_runtime_state`.
                for component in out.components.iter_mut() {
                    crate::source::age_component::synthesize_view_lambda_handlers(&mut component.node);
                }
            }
            if let Some(d) = check_scenario_dispatch_declarations(out.components, scenario) {
                return Err(d);
            }
            let skip_static_views = matches!(
                out.runtime_filter,
                crate::source::age_package::WidgetRuntimeFilter::LazyStartup { .. }
            );
            *out.widget_refs = crate::source::age_package::bind_widget_packages(
                out.components, &mut units, entry, scenario, &sites, &available_packages, skip_static_views,
            )?;
        }
        if let Some(runtime) = out.runtime_components.as_mut() {
            **runtime = crate::source::age_package::add_widget_runtime_state(
                out.components,
                &mut units,
                out.widget_refs,
                entry,
                out.runtime_filter,
            )?;
        }
        match out.runtime_filter {
            crate::source::age_package::WidgetRuntimeFilter::EagerAll => {}
            crate::source::age_package::WidgetRuntimeFilter::LazyStartup { eager_handlers, .. } => {
                // Prune `text_fns` (`__age_p_hidden_<digits>`) and `hv_*` check fns for runtime
                // components (`runtime_view_*` and `runtime_handler_*` already cover checked
                // verification; `LivePackage` never invokes static text/hv check functions).
                let runtime_nodes: BTreeSet<usize> = out
                    .runtime_components
                    .as_ref()
                    .iter()
                    .flat_map(|v| v.iter().map(|r| r.node))
                    .collect();
                let mut drop_fns: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
                for (node_index, component) in out.components.iter_mut().enumerate() {
                    let is_runtime = runtime_nodes.contains(&node_index);
                    let key = (component.module.clone(), component.node.name.name.clone());
                    let keep = eager_handlers.get(&key);
                    let set = drop_fns.entry(component.module.clone()).or_default();
                    if is_runtime {
                        for (fn_name, _) in component.text_fns.drain(..) {
                            set.insert(fn_name);
                        }
                    }
                    for (hi, h) in component.node.handlers.iter().enumerate() {
                        if is_runtime || (!h.msg.starts_with("__") && !keep.is_some_and(|k| k.contains(&h.msg))) {
                            set.insert(format!(
                                "{}{}_{}",
                                crate::source::age_package::AGE_PACKAGE_HANDLER_PREFIX,
                                node_index,
                                hi
                            ));
                        }
                    }
                }
                for (mod_key, names) in drop_fns {
                    if let Some(unit) = units.get_mut(&mod_key) {
                        unit.program.items.retain(|item| {
                            !matches!(item, Item::Fn(f) if names.contains(&f.name.name))
                        });
                    }
                }
            }
            crate::source::age_package::WidgetRuntimeFilter::SingleHandler { .. } => {
                out.widget_refs.clear();
                for comp in out.components.iter_mut() {
                    comp.text_fns.clear();
                    comp.scene_fns.clear();
                    comp.node.view.scene_components.clear();
                }
                let hidden = crate::source::age_package::AGE_PACKAGE_HIDDEN_PREFIX;
                let keep_prefixes = [
                    format!("{hidden}runtime_handler_"),
                    format!("{hidden}runtime_model_"),
                ];
                for unit in units.values_mut() {
                    unit.program.items.retain(|item| match item {
                        Item::Fn(f) if f.name.name.starts_with("__age_state_") => false,
                        Item::Fn(f) if f.name.name.starts_with(hidden) => keep_prefixes
                            .iter()
                            .any(|p| f.name.name.starts_with(p)),
                        _ => true,
                    });
                }
            }
        }
    }
    let source_inputs;
    let inputs = if component_manifests.is_empty() {
        inputs
    } else {
        source_inputs = inputs.iter().filter(|input| !input.is_component_manifest()).cloned().collect::<Vec<_>>();
        &source_inputs
    };
    if matches!(face, Faces::Aggregates) {
        bind_package_syntax_aggregates(inputs, entry, caps, budget, units)
    } else if matches!(face, Faces::Age | Faces::Auto) {
        bind_package_syntax_inner(
            inputs,
            entry,
            caps,
            budget,
            units,
            BTreeMap::new(),
            context,
            face,
            age_out.as_mut().map(|out| &mut *out.components),
            None,
        )
    } else {
        bind_package_syntax(inputs, entry, caps, budget, units)
    }
}

/// A trusted numeric generator can interleave a literal overwrite with its
/// module declarations. The ordinary front door projects the remaining
/// declarations as a script tail. Restore the package shape after checking
/// that folding the overwrite cannot change any initializer evaluation.
fn fold_generated_startup(module: &str, program: &mut Program) -> Result<(), PackageDiagnostic> {
    if let Some(index) = program
        .items
        .iter()
        .position(|item| matches!(item, Item::Fn(function) if function.script))
    {
        let Item::Fn(mut script) = program.items.remove(index) else {
            unreachable!();
        };
        let failure = |span| {
            fail(
                module,
                "source.generated-startup",
                "expected declarations and literal startup overwrites in a generated world",
                span,
            )
        };
        fn independent(value: &Expr) -> bool {
            match &value.kind {
                ExprKind::IntLit(_) | ExprKind::BoolLit(_) | ExprKind::TypedLit { .. } => true,
                ExprKind::ArrayLit(values) => values.iter().all(independent),
                _ => false,
            }
        }
        for item in &program.items {
            match item {
                Item::Store(store) if !independent(&store.value) => return Err(failure(store.span)),
                Item::Const(item) if !independent(&item.value) => return Err(failure(item.span)),
                _ => {}
            }
        }
        let mut stores: BTreeMap<String, usize> = program
            .items
            .iter()
            .enumerate()
            .filter_map(|(index, item)| match item {
                Item::Store(store) => Some((store.name.name.clone(), index)),
                _ => None,
            })
            .collect();
        for stmt in std::mem::take(&mut script.body.stmts) {
            match stmt {
                Stmt::Let {
                    name,
                    ann,
                    mutable: true,
                    value,
                    span,
                    ..
                } if independent(&value) => {
                    if stores.insert(name.name.clone(), program.items.len()).is_some() {
                        return Err(failure(span));
                    }
                    let ty = ann.unwrap_or(TypeAnn {
                        kind: TypeRef::Inferred,
                        span: name.span,
                    });
                    program.items.push(Item::Store(StoreItem { name, ty, value, span }));
                }
                Stmt::Assign { target, value, span }
                    if target.path.is_empty() && matches!(value.kind, ExprKind::IntLit(_)) =>
                {
                    let Some(&index) = stores.get(&target.base.name) else {
                        return Err(failure(span));
                    };
                    let Item::Store(store) = &mut program.items[index] else {
                        unreachable!();
                    };
                    if !matches!(store.value.kind, ExprKind::IntLit(_)) {
                        return Err(failure(span));
                    }
                    store.value = value;
                }
                Stmt::NestedFn { item }
                    if item.name.name != "main" || item.body.stmts.is_empty() =>
                {
                    program.items.push(Item::Fn(item));
                }
                other => return Err(failure(stmt_span(&other))),
            }
        }
    }
    // Hoist helper functions emitted inside `app_update` by the frozen PLAN-035
    // presentation3d generator (e.g. `sfx_play`, `ah_pose`, `ah_closeout`),
    // keeping original spans so cross-function calls bind without rewriting
    // frozen world bytes.
    let mut hoisted = Vec::new();
    for item in &mut program.items {
        if let Item::Fn(function) = item {
            if function.name.name == "app_update" {
                let mut kept = Vec::with_capacity(function.body.stmts.len());
                for stmt in std::mem::take(&mut function.body.stmts) {
                    match stmt {
                        Stmt::NestedFn { item: nested }
                            if nested.name.name != "main" && nested.name.name != "app_update" =>
                        {
                            hoisted.push(Item::Fn(nested));
                        }
                        other => kept.push(other),
                    }
                }
                function.body.stmts = kept;
            }
        }
    }
    program.items.extend(hoisted);
    Ok(())
}

/// Rewrite legacy generated-world `return 0` early exits inside an
/// implicit-void function to unit returns without altering explicit return
/// types or non-zero return values.
fn normalize_generated_void_returns(block: &mut Block) {
    for stmt in &mut block.stmts {
        match stmt {
            Stmt::Return { value, .. } if matches!(value.kind, ExprKind::IntLit(0)) => {
                value.kind = ExprKind::TupleLit(Vec::new());
            }
            Stmt::If { then, els, .. } => {
                normalize_generated_void_returns(then);
                if let Some(els) = els {
                    normalize_generated_void_returns(els);
                }
            }
            Stmt::While { body, .. }
            | Stmt::Loop { body, .. }
            | Stmt::ForIn { body, .. }
            | Stmt::Hold { body, .. } => normalize_generated_void_returns(body),
            _ => {}
        }
    }
}

fn bind_generated_tables(
    module: &str,
    program: &mut Program,
    tables: &BTreeMap<String, TypeWord>,
) -> Result<(), PackageDiagnostic> {
    let mut declared = BTreeSet::new();
    for item in &mut program.items {
        let Item::Store(store) = item else {
            continue;
        };
        let Some(&element) = tables.get(&store.name.name) else {
            continue;
        };
        let empty_rows = match &store.value.kind {
            ExprKind::ArrayLit(values) => values
                .iter()
                .all(|row| matches!(&row.kind, ExprKind::ArrayLit(values) if values.is_empty())),
            _ => false,
        };
        if !matches!(store.ty.kind, TypeRef::Inferred)
            || !empty_rows
            || !declared.insert(store.name.name.clone())
        {
            return Err(fail(
                module,
                "source.generated-tables",
                format!("expected one untyped empty list or rows for {}", store.name.name),
                store.span,
            ));
        }
        let row_type = generated_list_type(element, store.value.span);
        let ExprKind::ArrayLit(rows) = &mut store.value.kind else {
            unreachable!("validated managed table initializer");
        };
        if rows.is_empty() {
            store.ty = row_type;
            type_empty_list(&mut store.value, &store.ty);
        } else {
            for row in rows {
                type_empty_list(row, &row_type);
            }
            store.ty = generated_list_of(row_type, store.value.span);
        }
    }
    // Function-qualified entries bind an outer local in that function only.
    // Nested declarations and same-named locals in other functions keep their own types.
    for (key, &element) in tables {
        let Some((owner, local)) = key.split_once("::") else {
            continue;
        };
        let Some(body) = program.items.iter_mut().find_map(|item| match item {
            Item::Fn(function) if function.name.name == owner => Some(&mut function.body),
            _ => None,
        }) else {
            continue;
        };
        for stmt in &mut body.stmts {
            let Stmt::Let {
                name,
                ann,
                mutable,
                value,
                span,
                ..
            } = stmt
            else {
                continue;
            };
            if name.name != local {
                continue;
            }
            if !*mutable
                || ann.is_some()
                || !matches!(&value.kind, ExprKind::ArrayLit(values) if values.is_empty())
                || !declared.insert(key.clone())
            {
                return Err(fail(
                    module,
                    "source.generated-tables",
                    format!("expected one untyped empty local for {key}"),
                    *span,
                ));
            }
            let ty = generated_list_type(element, value.span);
            type_empty_list(value, &ty);
            *ann = Some(ty);
        }
    }
    if let Some(missing) = tables.keys().find(|name| !declared.contains(*name)) {
        return Err(fail(
            module,
            "source.generated-tables",
            format!("missing managed table {missing}"),
            Span { start: 0, end: 0 },
        ));
    }
    Ok(())
}

fn generated_list_type(element: TypeWord, span: Span) -> TypeAnn {
    generated_list_of(
        TypeAnn {
            kind: TypeRef::Builtin(element),
            span,
        },
        span,
    )
}

fn generated_list_of(element: TypeAnn, span: Span) -> TypeAnn {
    TypeAnn {
        kind: TypeRef::Generic {
            name: Ident {
                name: "List".into(),
                span,
            },
            args: vec![element],
        },
        span,
    }
}

fn bind_generated_float_locals(
    module: &str,
    program: &mut Program,
    locals: &[&str],
) -> Result<(), PackageDiagnostic> {
    for selector in locals {
        let target = selector.split_once("::").and_then(|(owner, local)| {
            program.items.iter_mut().find_map(|item| match item {
                Item::Fn(function) if function.name.name == owner => {
                    function.body.stmts.iter_mut().find(|stmt| matches!(
                        stmt, Stmt::Let { name, .. } if name.name == local
                    ))
                }
                _ => None,
            })
        });
        let Some(Stmt::Let {
            ann,
            mutable: true,
            span,
            ..
        }) = target else {
            return Err(fail(
                module,
                "source.generated-locals",
                format!("missing mutable local {selector}"),
                Span { start: 0, end: 0 },
            ));
        };
        if ann.is_some() {
            return Err(fail(
                module,
                "source.generated-locals",
                format!("expected untyped local {selector}"),
                *span,
            ));
        }
        *ann = Some(TypeAnn {
            kind: TypeRef::Builtin(TypeWord::Float),
            span: *span,
        });
    }
    Ok(())
}

fn type_empty_list(value: &mut Expr, ty: &TypeAnn) {
    let TypeRef::Generic { name, args } = &ty.kind else {
        return;
    };
    if name.name != "List" || !matches!(&value.kind, ExprKind::ArrayLit(values) if values.is_empty()) {
        return;
    }
    let span = value.span;
    value.kind = ExprKind::MethodCall {
        recv: Box::new(Expr {
            kind: ExprKind::GenericType {
                name: name.clone(),
                args: args.clone(),
            },
            span,
        }),
        name: Ident {
            name: "new".into(),
            span,
        },
        args: Vec::new(),
        instance: None,
    };
}

fn age_style_literals(units: &BTreeMap<String, PackageSyntax>) -> BTreeMap<String, String> {
    let mut styles = BTreeMap::new();
    for (key, unit) in units {
        let (package, module) = split_key(key);
        for (name, literal) in &unit.age_literal_styles {
            styles.insert(global_symbol(package, module, name), literal.clone());
        }
    }
    styles
}

fn bind_age_view_styles(
    components: &mut [PackagedAgeComponent],
    units: &mut BTreeMap<String, PackageSyntax>,
    bindings: &BTreeMap<String, BTreeMap<String, BoundImport>>,
    styles: &BTreeMap<String, String>,
) -> Result<(), PackageDiagnostic> {
    for component in components {
        let module = &component.module;
        let unit = units.get_mut(module).expect("component module in package");
        let imports = unit.imports.iter()
            .map(|import| import.bound_name().to_owned())
            .collect();
        let mut literals = BTreeMap::new();
        for (name, binding) in &bindings[module] {
            if binding.is_const {
                if let Some(literal) = styles.get(&binding.symbol) {
                    literals.insert(name.clone(), literal.clone());
                }
            }
        }
        crate::source::cst::bind_age_style_imports(&mut component.node, &literals, &imports)
            .map_err(|diagnostic| PackageDiagnostic { module: module.clone(), function: None, diagnostic })?;
        let (node, _, _) = unit.age_components.iter_mut()
            .find(|(node, _, _)| node.span == component.node.span)
            .expect("same projected component in bound package");
        node.view.tree.clone_from(&component.node.view.tree);
    }
    Ok(())
}

fn needs_age_math(
    key: &str,
    unit: &PackageSyntax,
    units: &BTreeMap<String, PackageSyntax>,
) -> bool {
    key != super::stdlib::AGE_MATH_MODULE
        && unit.referenced.contains("math")
        && !unit.imports.iter().any(|import| import.bound_name() == "math")
        && !unit.declarations.contains_key("math")
        && !units.contains_key(&unit_key(split_key(key).0, "math"))
}

fn needs_age_math3d(
    key: &str,
    unit: &PackageSyntax,
    units: &BTreeMap<String, PackageSyntax>,
) -> bool {
    let uses_explicit_std = unit.imports.iter().any(|import| {
        import.path.len() >= 2
            && import.path[0] == super::stdlib::STDLIB_PACKAGE
            && import.path[1] == "age_math3d"
    });
    let uses_instanced_mesh = unit.age_components.iter().any(|component| {
        component
            .0
            .view
            .scene_components
            .iter()
            .any(|row| row.kind == "instancedMesh")
    });
    let uses_implicit = (unit.referenced.contains("math3d") || uses_instanced_mesh)
        && !unit.imports.iter().any(|import| import.bound_name() == "math3d")
        && !unit.declarations.contains_key("math3d")
        && !units.contains_key(&unit_key(split_key(key).0, "math3d"));
    key != super::stdlib::AGE_MATH3D_MODULE && (uses_explicit_std || uses_implicit)
}

/// PLAN-981（W1 跨模块实例身份，2026-11-18 第六批）：场景定向事件的**包级**
/// 声明级核对。
///
/// `collected` = 包级组件声明序（跨模块）。规则（R66-1 语义保留）：
/// - 只对**真的处理该消息**的 node 判定（无 model 的 node 不进
///   `instance_stmts`，此守卫兜住它们的 arity/unsupported 域拒）；
/// - `ForNode{node}` 越界 ⇒ `source.age.component-scenario` 具名拒，报**包内**
///   组件数（不是某个模块的局部数字）；
/// - 未包裹的 `Send`/`SendArgs` 沿用"对每个组件重放"的旧语义，逐个核。
fn check_scenario_dispatch_declarations(
    collected: &[PackagedAgeComponent],
    scenario: &crate::source::age_component::ComponentScenario,
) -> Option<PackageDiagnostic> {
    use crate::source::age_component::ScenarioOp;
    for op in &scenario.ops {
        let inner = op.inner();
        if !matches!(inner, ScenarioOp::Send { .. } | ScenarioOp::SendArgs { .. }) {
            continue;
        }
        let scoped: Vec<usize> = match op.node_scope() {
            Some(want) => {
                if want >= collected.len() {
                    let anchor = collected
                        .first()
                        .map(|c| c.node.span)
                        .unwrap_or(Span { start: 0, end: 0 });
                    let module = collected
                        .first()
                        .map(|c| c.module.clone())
                        .unwrap_or_else(|| "?".to_string());
                    return Some(PackageDiagnostic {
                        module,
                        function: None,
                        diagnostic: crate::source::age_h0::text_diag(
                            "source.age.component-scenario",
                            format!(
                                "the scenario targets node {want} but the package declares {} component(s)",
                                collected.len()
                            ),
                            anchor,
                        ),
                    });
                }
                vec![want]
            }
            None => (0..collected.len()).collect(),
        };
        for ni in scoped {
            let c = &collected[ni];
            if !c.node.handlers.iter().any(|h| h.msg == inner.msg()) {
                continue;
            }
            if let Err(ds) = crate::source::age_component::check_event_dispatch(&c.node, inner) {
                if let Some(d) = ds.into_iter().next() {
                    return Some(PackageDiagnostic {
                        module: c.module.clone(),
                        function: None,
                        diagnostic: d,
                    });
                }
            }
        }
    }
    None
}

/// 冷/恢复共用的绑定：源/语法/能力身份先重验，再绑名字。
/// PLAN-1043：无装配上下文的旧面（provider/#in/spec 需求在装配入口拒绝）。
pub fn bind_package_syntax(
    inputs: &[PackageModuleInput],
    entry: &str,
    caps: &[String],
    budget: FrontBudget,
    units: BTreeMap<String, PackageSyntax>,
) -> Result<BoundPackages, PackageDiagnostic> {
    bind_package_syntax_inner(
        inputs,
        entry,
        caps,
        budget,
        units,
        BTreeMap::new(),
        None,
        Faces::Plain,
        None,
        None,
    )
}

/// PLAN-946（T-02）：aggregates 域的恢复/共享绑定（units 已按
/// packages-aggregates 裁剪解析；grammar-id 按 aggregates 裁剪核验）。
pub fn bind_package_syntax_aggregates(
    inputs: &[PackageModuleInput],
    entry: &str,
    caps: &[String],
    budget: FrontBudget,
    units: BTreeMap<String, PackageSyntax>,
) -> Result<BoundPackages, PackageDiagnostic> {
    bind_package_syntax_inner(
        inputs,
        entry,
        caps,
        budget,
        units,
        BTreeMap::new(),
        None,
        Faces::Aggregates,
        None,
        None,
    )
}

/// PLAN-1043（T-04）：装配绑定入口（公共+所选实现+#in 求值）；冷/恢复共用。
pub fn bind_package_syntax_assembled(
    inputs: &[PackageModuleInput],
    entry: &str,
    caps: &[String],
    budget: FrontBudget,
    units: BTreeMap<String, PackageSyntax>,
    impls: BTreeMap<String, PackageImplSyntax>,
    ctx: &super::provider_sources::PackageAssemblyContext,
) -> Result<BoundPackages, PackageDiagnostic> {
    bind_package_syntax_inner(
        inputs,
        entry,
        caps,
        budget,
        units,
        impls,
        Some(ctx),
        Faces::Plain,
        None,
        None,
    )
}

/// 一个模块的已解析实现层（kind + 源 + 语法）。
#[derive(Clone, Debug)]
pub struct PackageImplSyntax {
    pub layer: PackageImplLayer,
    pub syntax: PackageSyntax,
}

#[allow(clippy::too_many_arguments)]
fn bind_package_syntax_inner(
    inputs: &[PackageModuleInput],
    entry: &str,
    caps: &[String],
    budget: FrontBudget,
    mut units: BTreeMap<String, PackageSyntax>,
    impls: BTreeMap<String, PackageImplSyntax>,
    ctx: Option<&super::provider_sources::PackageAssemblyContext>,
    face: Faces,
    age_out: Option<&mut Vec<PackagedAgeComponent>>,
    foreign: Option<&ace_foreign_contract::manual::AdmittedForeign>,
) -> Result<BoundPackages, PackageDiagnostic> {
    let zero = Span { start: 0, end: 0 };
    if !caps.iter().any(|c| c == PACKAGES_CAPABILITY)
        || caps
            .iter()
            .any(|c| c == crate::source::modules::MODULES_CAPABILITY)
    {
        return Err(fail(
            entry,
            "source.module-capability",
            "package module capability mismatch",
            zero,
        ));
    }
    // PLAN-1043：IN 能力线用 packages-ct 裁剪（grammar-id 与 plain 分域）。
    // PLAN-946（T-02）：aggregates 线用 packages-aggregates 裁剪（同理分域）。
    // PLAN-972（T-02）：装配 aggregates 线用 packages-aggregates-ct 裁剪
    //（aggregates 全表面 + ct 装配项 + 闭包类型注解/字面量）。
    let in_face = caps.iter().any(|c| c == super::IN_CAPABILITY);
    // PLAN-972/981 resync：`aggregates` 线含装配 ct 线（Walker 的 aggregates/asm_lane 位）。
    let aggregates = matches!(face, Faces::Aggregates | Faces::AggregatesCt);
    let grammar = if face == Faces::Auto {
        crate::source::cst::auto_packages_grammar()
    } else if in_face && aggregates {
        super::packages_aggregates_ct_grammar()
    } else if in_face {
        super::packages_ct_grammar()
    } else if matches!(face, Faces::Aggregates) {
        super::packages_aggregates_grammar()
    } else if matches!(face, Faces::Age) {
        // PLAN-981：AGE 包面的 grammar 身份是 `age-package` 裁剪（在仍走
        // `bind_package_syntax` 的冷/恢复路径上同样必须对上）。
        super::packages_age_grammar()
    } else {
        packages_grammar()
    }
    .map_err(|e| fail(entry, "source.infra", e, zero))?;
    let grammar_id = format!("{}", grammar.program().identity.grammar_id.0);
    let mut sources = BTreeMap::new();
    let mut versions = BTreeMap::new();
    let mut bytes = 0usize;
    for input in inputs {
        let key = unit_key(&input.package, &input.id);
        bytes = bytes
            .checked_add(input.source.len())
            .ok_or_else(|| fail(&key, "source.resource", "module input byte budget", zero))?;
        if bytes > budget.work_bytes {
            return Err(fail(
                &key,
                "source.resource",
                "module input byte budget",
                zero,
            ));
        }
        if !valid_package(&input.package)
            || !valid_version(&input.version)
            || !valid_module_id(&input.id, face)
            || sources.contains_key(&key)
        {
            return Err(fail(
                &key,
                "source.module-identity",
                "invalid or duplicate package/module identity",
                zero,
            ));
        }
        // PLAN-945：恢复路径同守 `std` 冻结身份（与冷路径同一拒绝）。
        // PLAN-972（T-02）：装配 aggregates 线另认装配标准库集的冻结身份
        //（同包名 lane 分离；仓外来源两线都不认）。
        let age_json = face == Faces::Age && super::stdlib::is_frozen_age_json_module(input);
        let auto_std = face == Faces::Auto && super::stdlib::is_frozen_auto_std_module(input);
        if input.package == super::stdlib::STDLIB_PACKAGE
            && !super::stdlib::is_frozen_std_module(&input.id, &input.version, &input.source)
            && !age_json
            && !auto_std
            && !((aggregates || face == Faces::Auto)
                && in_face
                && super::stdlib::is_frozen_std_assembled_module(
                    &input.id,
                    &input.version,
                    &input.source,
                    input
                        .provider
                        .as_ref()
                        .map(|l| (&l.kind, l.source.as_str())),
                ))
            // PLAN-973：系统库装配集冻结身份（同包名 lane 分离）。
            && !super::stdlib::is_frozen_std_sys_module(
                &input.id,
                &input.version,
                &input.source,
            )
            && !(face == Faces::Age
                && (super::stdlib::is_age_math_input(input)
                    || super::stdlib::is_age_math3d_input(input)))
        {
            return Err(fail(
                &key,
                super::stdlib::STDLIB_RESERVED,
                "package name `std` is reserved for the frozen ACE stdlib slice (PLAN-945/972)",
                zero,
            ));
        }
        let u = units
            .get(&key)
            .ok_or_else(|| fail(&key, "source.module-missing", "source unit absent", zero))?;
        let json_grammar_id = if age_json {
            let grammar = packages_grammar().map_err(|e| fail(&key, "source.infra", e, zero))?;
            Some(format!("{}", grammar.program().identity.grammar_id.0))
        } else {
            None
        };
        if u.source_hash != crate::runtime_contract::sha256_hex(input.source.as_bytes())
            || u.grammar_id.as_str() != json_grammar_id.as_deref().unwrap_or(&grammar_id)
        {
            return Err(fail(
                &key,
                "source.module-stale",
                "source/grammar identity mismatch",
                zero,
            ));
        }
        // PLAN-1043：实现层身份重验（kind/源字节/语法哈希；std 冻结面不带层）。
        if let Some(layer) = &input.provider {
            let is = impls.get(&key).ok_or_else(|| {
                fail(
                    &key,
                    "source.module-missing",
                    "provider layer syntax absent",
                    zero,
                )
            })?;
            if is.layer.kind != layer.kind
                || is.layer.source != layer.source
                || is.syntax.source_hash
                    != crate::runtime_contract::sha256_hex(layer.source.as_bytes())
            {
                return Err(fail(
                    &key,
                    "source.module-stale",
                    "provider layer identity mismatch",
                    zero,
                ));
            }
            // PLAN-945：plain 冻结切片永不带层。装配标准库集的实现层已由
            // 上方 PLAN-972 装配身份逐字节核验（现集纯 Auto 无候选 → 带层
            // 即拒；有候选的模块按嵌入候选内容核）。
            if input.package == super::stdlib::STDLIB_PACKAGE
                && super::stdlib::is_frozen_std_module(&input.id, &input.version, &input.source)
            {
                return Err(fail(
                    &key,
                    super::stdlib::STDLIB_RESERVED,
                    "the frozen stdlib slice carries no provider layers",
                    zero,
                ));
            }
        }
        sources.insert(key.clone(), input.source.clone());
        versions.insert(key, input.version.clone());
    }
    if units.len() != sources.len() {
        return Err(fail(
            entry,
            "source.module-identity",
            "extraneous projected module",
            zero,
        ));
    }
    if !units.contains_key(entry) {
        return Err(fail(
            entry,
            "source.module-missing",
            "entry module absent",
            zero,
        ));
    }

    // ---- PLAN-1043（T-04）：装配——#in 求值 + 公共/所选实现语义合并 ----
    // （每文件独立 CST/span；impl 项按 impl 段偏移预平移，walk 的统一模块
    // 偏移随后落在正确的扁平坐标上。）
    let mut impl_sources: BTreeMap<String, PackageImplLayer> = BTreeMap::new();
    {
        let mut merged_units: BTreeMap<String, PackageSyntax> = BTreeMap::new();
        let keys: Vec<String> = units.keys().cloned().collect();
        for key in keys {
            let unit = units.get(&key).expect("unit key").clone();
            let impl_syntax = impls.get(&key).cloned();
            if let Some(is) = &impl_syntax {
                impl_sources.insert(key.clone(), is.layer.clone());
            }
            let assembled = assemble_unit(&key, unit, impl_syntax, ctx, entry)?;
            merged_units.insert(key, assembled);
        }
        units = merged_units;
    }

    let mut record_rounds = record_rounds::Rounds::default();
    if face == Faces::Auto {
        for (key, unit) in &mut units {
            record_rounds.declare(key, unit, caps)?;
        }
    }

    // ---- 声明清单与重名拒绝（fn/type/const/store 共享模块命名空间）----
    let mut decls: BTreeMap<String, UnitDecls> = BTreeMap::new();
    for (key, unit) in &units {
        let mut d = UnitDecls {
            fns: BTreeMap::new(),
            types: BTreeMap::new(),
            specs: BTreeMap::new(),
            consts: BTreeMap::new(),
            stores: BTreeMap::new(),
        };
        let mut all: BTreeMap<String, Span> = BTreeMap::new();
        for (name, diagnostic) in &unit.age_deferred_styles {
            if unit.imports.iter().any(|import| import.bound_name() == name) {
                return Err(fail(
                    key,
                    "source.module-duplicate-declaration",
                    format!("duplicate declaration `{name}`"),
                    diagnostic.span,
                ));
            }
            all.insert(name.clone(), diagnostic.span);
        }
        for item in &unit.program.items {
            let (name, span) = match item {
                Item::Fn(f) => {
                    if face == Faces::Auto && f.script && key != entry {
                        return Err(fail(
                            key,
                            "source.module-script",
                            "only the entry module may have executable script statements",
                            f.span,
                        ));
                    }
                    (f.name.clone(), f.name.span)
                }
                Item::Type(t) => (t.name.clone(), t.name.span),
                Item::Const(c) => (c.name.clone(), c.name.span),
                Item::Store(v) => (v.name.clone(), v.name.span),
                // PLAN-968: task declarations belong to the single-module
                // scheduler face; package modules reject them by name.
                Item::Task(t) => {
                    return Err(fail(
                        key,
                        "source.module-surface",
                        format!(
                            "`task` declarations are not part of the package module surface (found task `{}`)",
                            t.name.name
                        ),
                        t.name.span,
                    ));
                }
                Item::Enum(en) if face == Faces::Auto => (en.name.clone(), en.name.span),
                Item::Enum(en) => {
                    return Err(fail(
                        key,
                        "source.module-surface",
                        "enum declarations belong to the collections surface (PLAN-962)",
                        en.name.span,
                    ))
                }
                // PLAN-967 F0: the frontdoor is not a named declaration.
                Item::UseRs(_) => continue,
                // PLAN-1026: same as use.rs — the py frontdoor is not a named
                // package declaration.
                Item::UsePy(_) => continue,
                // PLAN-1095: the node declaration is a domain fact consumed
                // by the age producer; the package binding skips it (no
                // ordinary symbol to declare or rewrite).
                Item::Node(_) | Item::ExternType(_) => continue,
            };
            if all.insert(name.name.clone(), span).is_some()
                || unit.imports.iter().any(|i| i.bound_name() == name.name)
            {
                return Err(fail(
                    key,
                    "source.module-duplicate-declaration",
                    format!("duplicate declaration `{}`", name.name),
                    span,
                ));
            }
            match item {
                Item::Fn(_) => d.fns.insert(name.name, span),
                Item::Type(_) | Item::Enum(_) => d.types.insert(name.name, span),
                Item::Const(_) => d.consts.insert(name.name, span),
                Item::Store(_) => d.stores.insert(name.name, span),
                Item::UseRs(_) | Item::UsePy(_) | Item::Task(_) => unreachable!(),
                Item::Node(_) | Item::ExternType(_) => None,
            };
        }
        for spec in &unit.specs {
            if all.insert(spec.name.name.clone(), spec.name.span).is_some()
                || unit.imports.iter().any(|i| i.bound_name() == spec.name.name)
            {
                return Err(fail(
                    key,
                    "source.module-duplicate-declaration",
                    format!("duplicate declaration `{}`", spec.name.name),
                    spec.name.span,
                ));
            }
            d.specs.insert(spec.name.name.clone(), spec.name.span);
        }
        decls.insert(key.clone(), d);
    }

    // Component projects may spell function imports using the directory
    // named by their widget package declaration. Scope that spelling to
    // the declaring module and to siblings within the imported package.
    let mut directory_packages: BTreeMap<(&str, &str), BTreeSet<&str>> = BTreeMap::new();
    if face == Faces::Age {
        for (key, unit) in &units {
            for (node, _, _) in &unit.age_components {
                for import in &node.package_imports {
                    let Some(directory) = import
                        .directory
                        .rsplit(['/', '\\'])
                        .find(|part| !part.is_empty())
                    else {
                        continue;
                    };
                    let package = import.package.name.as_str();
                    for scope in [key.as_str(), split_key(key).0, package] {
                        directory_packages
                            .entry((scope, directory))
                            .or_default()
                            .insert(package);
                    }
                }
            }
        }
    }

    // ---- 路径解析与公共可见性（含重导出链；V-02 私有重导出拒绝）----
    let resolve_path =
        |owner: &str, path: &[String], span: Span| -> Result<(String, String), PackageDiagnostic> {
            let (owner_pkg, owner_mod) = split_key(owner);
            if path.first().map(|s| s.as_str()) == Some("super") {
                let Some(cands) = resolve_super_candidates(owner_mod, path) else {
                    return Err(fail(
                        owner,
                        "source.module-path",
                        format!("invalid `super` module path `{}` from `{owner}`", path.join(".")),
                        span,
                    ));
                };
                let mut matched: Vec<(String, String)> = Vec::new();
                for cand in cands {
                    if cand.len() < 2 {
                        continue;
                    }
                    let target_key = unit_key(owner_pkg, &cand[..cand.len() - 1].join("."));
                    if units.contains_key(&target_key)
                        && !matched.iter().any(|(k, _)| k == &target_key)
                    {
                        matched.push((target_key, cand[cand.len() - 1].clone()));
                    }
                }
                return match matched.len() {
                    0 => Err(fail(
                        owner,
                        "source.module-missing",
                        format!("unknown module `{}`", path[..path.len() - 1].join(".")),
                        span,
                    )),
                    1 => Ok(matched.remove(0)),
                    _ => Err(fail(
                        owner,
                        "source.module-path-ambiguous",
                        format!(
                            "relative import `{}` matches multiple modules ({}, {})",
                            path.join("."),
                            matched[0].0,
                            matched[1].0
                        ),
                        span,
                    )),
                };
            }
            let (mut target_key, item) = match path.len() {
                2 => (unit_key(owner_pkg, &path[0]), path[1].clone()),
                4 if face == Faces::Auto
                    && path[0] == super::stdlib::STDLIB_PACKAGE
                    && path[1] == "encoding"
                    && path[2] == "csv" =>
                {
                    (unit_key(&path[0], "csv"), path[3].clone())
                }
                n if n >= 3 => {
                    // PLAN-1188（T-03）：跨包 `pkg.mod[.sub].item` 与本包层级
                    // `dir.mod[.sub].item` 显式消歧：`std` 保留给冻结标准库，
                    // 其余若两者同时命中具名拒 `source.module-path-ambiguous`。
                    let cross_key = unit_key(&path[0], &path[1..n - 1].join("."));
                    let intra_key = unit_key(owner_pkg, &path[..n - 1].join("."));
                    let item = path[n - 1].clone();
                    let chosen = if path[0] == super::stdlib::STDLIB_PACKAGE {
                        cross_key
                    } else {
                        let has_cross = units.contains_key(&cross_key);
                        let has_intra = units.contains_key(&intra_key);
                        if has_cross && has_intra && cross_key != intra_key {
                            return Err(fail(
                                owner,
                                "source.module-path-ambiguous",
                                format!(
                                    "import path `{}` matches both external package `{}` and local module `{}`",
                                    path.join("."),
                                    cross_key,
                                    intra_key
                                ),
                                span,
                            ));
                        } else if has_cross {
                            cross_key
                        } else if has_intra {
                            intra_key
                        } else if n >= 4 && !matches!(face, Faces::Auto | Faces::Age) {
                            return Err(fail(
                                owner,
                                "source.module-path",
                                "module paths are `mod.item` or `pkg.mod.item`",
                                span,
                            ));
                        } else {
                            cross_key
                        }
                    };
                    (chosen, item)
                }
                _ => {
                    return Err(fail(
                        owner,
                        "source.module-path",
                        "module paths are `mod.item`, `dir.mod.item`, or `pkg.mod.item`",
                        span,
                    ))
                }
            };
            if path.len() == 3 && !units.contains_key(&target_key) {
                let qualifier = path[0].as_str();
                let local = directory_packages.get(&(owner, qualifier));
                let siblings = directory_packages.get(&(owner_pkg, qualifier));
                let mut packages = local
                    .into_iter()
                    .flatten()
                    .chain(siblings.into_iter().flatten());
                if let Some(package) = packages.next() {
                    if packages.any(|other| other != package) {
                        return Err(fail(
                            owner,
                            "source.module-path-ambiguous",
                            format!("component package directory `{qualifier}` has multiple names"),
                            span,
                        ));
                    }
                    target_key = unit_key(package, &path[1]);
                }
            }
            if !units.contains_key(&target_key) {
                return Err(fail(
                    owner,
                    "source.module-missing",
                    format!("unknown module `{}`", path[..path.len() - 1].join(".")),
                    span,
                ));
            }
            Ok((target_key, item))
        };
    let public_target = |owner: &str,
                         target_key: &str,
                         item: &str,
                         span: Span,
                         reexport: bool|
     -> Result<Target, PackageDiagnostic> {
        let mut seen: BTreeSet<(String, String)> = BTreeSet::new();
        let mut cursor = (target_key.to_string(), item.to_string());
        let mut blame_owner = owner.to_string();
        let mut blame_span = span;
        let mut is_reexport = reexport;
        loop {
            if !seen.insert(cursor.clone()) {
                return Err(fail(
                    owner,
                    "source.module-reexport-cycle",
                    format!("re-export cycle through `{}.{}`", cursor.0, cursor.1),
                    span,
                ));
            }
            let unit = &units[&cursor.0];
            let d = &decls[&cursor.0];
            let (pkg, module) = split_key(&cursor.0);
            let exported = unit.exports.contains(&cursor.1);
            let private_code: &'static str = if is_reexport {
                "source.module-reexport-private"
            } else {
                "source.module-private"
            };
            if let Some(diagnostic) = unit.age_deferred_styles.get(&cursor.1) {
                return Err(PackageDiagnostic {
                    module: cursor.0.clone(),
                    function: None,
                    diagnostic: diagnostic.clone(),
                });
            }
            if d.fns.contains_key(&cursor.1) {
                return if exported {
                    Ok(Target::Fn(fn_symbol(pkg, module, &cursor.1, entry)))
                } else {
                    Err(fail(
                        &blame_owner,
                        private_code,
                        format!("private function `{}.{}`", cursor.0, cursor.1),
                        blame_span,
                    ))
                };
            }
            if d.types.contains_key(&cursor.1) || d.specs.contains_key(&cursor.1) {
                return if exported {
                    Ok(Target::Type(type_symbol(pkg, module, &cursor.1)))
                } else {
                    Err(fail(
                        &blame_owner,
                        private_code,
                        format!("private type `{}.{}`", cursor.0, cursor.1),
                        blame_span,
                    ))
                };
            }
            if d.consts.contains_key(&cursor.1) {
                return if exported {
                    Ok(Target::Const(global_symbol(pkg, module, &cursor.1)))
                } else {
                    Err(fail(
                        &blame_owner,
                        private_code,
                        format!("private constant `{}.{}`", cursor.0, cursor.1),
                        blame_span,
                    ))
                };
            }
            // PLAN-981（IF-981-ORIGINAL）：AGE node 导出。**先于**通用 `exported`
            // 闸：AGE 作者面用 `node Disc` + `use shapes: Disc` 表达跨模块意愿，
            // 不需要 `pub`（g01 原源如此）。符号走 node 命名空间。
            if unit
                .age_components
                .iter()
                .any(|(n, _, _)| n.name.name == cursor.1)
            {
                return Ok(Target::Node(age_node_symbol(&cursor.0, &cursor.1)));
            }
            if d.stores.contains_key(&cursor.1) {
                return Err(fail(
                    &blame_owner,
                    private_code,
                    format!("module store `{}.{}` is private", cursor.0, cursor.1),
                    blame_span,
                ));
            }
            if let Some(re) = unit
                .imports
                .iter()
                .find(|i| i.reexport && i.bound_name() == cursor.1)
            {
                blame_owner = cursor.0.clone();
                blame_span = re.span;
                is_reexport = true;
                cursor = resolve_path(&cursor.0, &re.path, re.span)?;
                continue;
            }
            // PLAN-945：`std.math` 的 i64 公共族具名未支持（先于调用拒绝，
            // 无窄化适配）；`std` 身份保留保证未命中即冻结模块真实缺该导出。
            if let Some(reason) = super::stdlib::unwired_reason(&cursor.0, &cursor.1) {
                return Err(fail(
                    &blame_owner,
                    super::stdlib::STDLIB_UNWIRED,
                    reason,
                    blame_span,
                ));
            }
            return Err(fail(
                &blame_owner,
                "source.module-symbol",
                format!("unknown declaration `{}.{}`", cursor.0, cursor.1),
                blame_span,
            ));
        }
    };

    // ---- 导入绑定 + 模块边（仅 use/reexport；调用不构成模块边）----
    let mut binds_by_unit: BTreeMap<String, BTreeMap<String, BoundImport>> = BTreeMap::new();
    let mut edges: BTreeMap<String, BTreeSet<String>> =
        units.keys().map(|k| (k.clone(), BTreeSet::new())).collect();
    // `(unit, Store name)` of every AGE Store declaration (PLAN-111).
    let age_store_decls: BTreeSet<(String, String)> = inputs
        .iter()
        .filter(|input| face == Faces::Age && declares_age_store(input))
        .filter_map(|input| {
            crate::source::cst::parse_age_store_declarations(&input.source, budget)
                .ok()
                .map(|stores| (unit_key(&input.package, &input.id), stores))
        })
        .flat_map(|(key, stores)| stores.into_iter().map(move |store| (key.clone(), store.name.name)))
        .collect();
    let store_units: BTreeSet<String> = age_store_decls.iter().map(|(key, _)| key.clone()).collect();
    // ---- PLAN-1350: Web imports (`use.web <fn> from "<path>"`) ----
    // `Local` names become ordinary imports of their module; `Host` names
    // bind to a host-declared Web function typed in the shared resolver.
    let web_plan = crate::source::web_imports::plan_web_imports(&units, entry, face == Faces::Age)
        .map_err(|(module, diagnostic)| PackageDiagnostic {
            module,
            function: None,
            diagnostic,
        })?;
    crate::source::web_imports::set_scope_hosts(web_plan.hosts.clone());
    for (key, unit) in &units {
        let mut binds = BTreeMap::new();
        let web_imports = web_plan
            .local_imports
            .get(key)
            .map(Vec::as_slice)
            .unwrap_or(&[]);
        for i in unit.imports.iter().chain(web_imports.iter()) {
            // PLAN-980 ④-A（A3，引用驱动/惰性导入）：AGE 包面上**未被引用**的
            // 导入不解析、不建模块边、不要求目标模块在场（`use themes.themes:
            // Auto` 这类只声明不用的行）；被引用的导入仍走 eager 解析并保留全部
            // 具名拒绝（缺模块/私有/缺符号）。其它面恒 eager——`referenced` 为空
            // 集时行为与过去一致。
            if face == Faces::Age && !i.reexport && !unit.referenced.contains(i.bound_name()) {
                continue;
            }
            // PLAN-111：Store 单元引用另一个 Store（023 的 `article_store` 读
            // `AuthStore.me.token`）。Store 没有自己的模块符号——它在消费方单元
            // 绑定两个 Store 时按 Store 名改写成该单元的镜像字段。
            if face == Faces::Age
                && i.path.len() == 2
                && resolve_path(key, &i.path, i.span).is_ok_and(|(target, item)| {
                    age_store_decls.contains(&(target, item))
                })
            {
                continue;
            }
            // PLAN-1064 T-MODULE-I r2: `use demo` — the module-scope
            // import. Declares the module edge (cycle detection, cold
            // identity); members stay qualified `demo.item` through the
            // existing module_prefix/cross_call visibility path.
            // PLAN-117（U05 031 真语料）：AGE 包面的 `use std.json` 同为
            // 模块导入——`std` 是保留标准库包名，两段路径必为跨包
            // [pkg, module]（与 resolve_path 的包内成员语义区分）。
            let module_import = i.path.len() == 1
                || (face == Faces::Age
                    && i.path.len() == 2
                    && i.path[0] == super::stdlib::STDLIB_PACKAGE);
            if module_import {
                let target_key = if i.path.len() == 1 {
                    unit_key(&split_key(key).0, &i.path[0])
                } else {
                    unit_key(&i.path[0], &i.path[1])
                };
                if target_key == *key {
                    return Err(fail(
                        key,
                        "source.module-path",
                        "a module cannot import from itself",
                        i.span,
                    ));
                }
                if !units.contains_key(&target_key) {
                    return Err(fail(
                        key,
                        "source.module-missing",
                        format!("unknown module `{}`", i.path[0]),
                        i.span,
                    ));
                }
                binds.insert(
                    i.bound_name().to_string(),
                    BoundImport {
                        symbol: target_key.clone(),
                        is_type: false,
                        is_const: false,
                        is_module: true,
                    },
                );
                edges.get_mut(key).unwrap().insert(target_key);
                continue;
            }
            // PLAN-1131 (r2): the legacy `use auto.result` names the module
            // (no member list), like `use std.json`.
            if face == Faces::Auto
                && i.path.len() == 2
                && i.path[0] == "auto"
                && i.path[1] == "result"
            {
                let target_key = unit_key(&i.path[0], &i.path[1]);
                if units.contains_key(&target_key) {
                    binds.insert(
                        i.bound_name().to_string(),
                        BoundImport {
                            symbol: target_key.clone(),
                            is_type: false,
                            is_const: false,
                            is_module: true,
                        },
                    );
                    edges.get_mut(key).unwrap().insert(target_key);
                    continue;
                }
            }
            if face == Faces::Auto
                && ((i.path.len() == 2
                    && i.path[0] == super::stdlib::STDLIB_PACKAGE
                    && matches!(i.path[1].as_str(), "json" | "csv" | "env"))
                    || (i.path.len() == 3
                        && i.path[0] == super::stdlib::STDLIB_PACKAGE
                        && i.path[1] == "encoding"
                        && i.path[2] == "csv"))
            {
                let mod_id = i.path.last().expect("non-empty path");
                let target_key = unit_key(&i.path[0], mod_id);
                if units.contains_key(&target_key) {
                    binds.insert(
                        i.bound_name().to_string(),
                        BoundImport {
                            symbol: target_key.clone(),
                            is_type: false,
                            is_const: false,
                            is_module: true,
                        },
                    );
                    edges.get_mut(key).unwrap().insert(target_key);
                    continue;
                }
            }
            // PLAN-1188（T-03）：层级模块导入（`use tools.registry`、`use super.errors`）
            // 与条目导入消歧：若同时命中一个完整子模块与另一个模块的既有成员，具名拒。
            let module_has_member = |target_key: &str, item: &str| -> bool {
                let Some(d) = decls.get(target_key) else {
                    return false;
                };
                let Some(u) = units.get(target_key) else {
                    return false;
                };
                d.fns.contains_key(item)
                    || d.types.contains_key(item)
                    || d.specs.contains_key(item)
                    || d.consts.contains_key(item)
                    || d.stores.contains_key(item)
                    || u.imports
                        .iter()
                        .any(|imp| imp.reexport && imp.bound_name() == item)
                    || u.age_components
                        .iter()
                        .any(|(n, _, _)| n.name.name == item)
                    || u.age_deferred_styles.contains_key(item)
            };
            if i.path.first().map(|s| s.as_str()) == Some("super") {
                let (owner_pkg, owner_mod) = split_key(key);
                let Some(cands) = resolve_super_candidates(owner_mod, &i.path) else {
                    return Err(fail(
                        key,
                        "source.module-path",
                        format!(
                            "invalid `super` module path `{}` from `{key}`",
                            i.path.join(".")
                        ),
                        i.span,
                    ));
                };
                let mut mod_matches: Vec<String> = Vec::new();
                for cand in &cands {
                    let candidate_key = unit_key(owner_pkg, &cand.join("."));
                    if units.contains_key(&candidate_key) && !mod_matches.contains(&candidate_key) {
                        mod_matches.push(candidate_key);
                    }
                }
                let item_matches = resolve_path(key, &i.path, i.span)
                    .ok()
                    .is_some_and(|(tk, item)| module_has_member(&tk, &item));
                if !mod_matches.is_empty() {
                    if mod_matches.len() > 1 || item_matches {
                        return Err(fail(
                            key,
                            "source.module-path-ambiguous",
                            format!("relative import `{}` is ambiguous", i.path.join(".")),
                            i.span,
                        ));
                    }
                    if i.reexport {
                        return Err(fail(
                            key,
                            "source.module-path",
                            "a whole module cannot be re-exported; re-export its items",
                            i.span,
                        ));
                    }
                    let target_key = mod_matches.remove(0);
                    if target_key == *key {
                        return Err(fail(
                            key,
                            "source.module-path",
                            "a module cannot import from itself",
                            i.span,
                        ));
                    }
                    binds.insert(
                        i.bound_name().to_string(),
                        BoundImport {
                            symbol: target_key.clone(),
                            is_type: false,
                            is_const: false,
                            is_module: true,
                        },
                    );
                    edges.get_mut(key).unwrap().insert(target_key);
                    continue;
                }
            }
            if i.path.len() >= 2 && i.path[0] != super::stdlib::STDLIB_PACKAGE {
                let (owner_pkg, _) = split_key(key);
                let intra_mod = unit_key(owner_pkg, &i.path.join("."));
                if units.contains_key(&intra_mod) {
                    let item_matches = resolve_path(key, &i.path, i.span)
                        .ok()
                        .is_some_and(|(tk, item)| module_has_member(&tk, &item));
                    if item_matches {
                        return Err(fail(
                            key,
                            "source.module-path-ambiguous",
                            format!(
                                "import `{}` matches both local module `{}` and a module member",
                                i.path.join("."),
                                intra_mod
                            ),
                            i.span,
                        ));
                    }
                    if i.reexport {
                        return Err(fail(
                            key,
                            "source.module-path",
                            "a whole module cannot be re-exported; re-export its items",
                            i.span,
                        ));
                    }
                    if intra_mod == *key {
                        return Err(fail(
                            key,
                            "source.module-path",
                            "a module cannot import from itself",
                            i.span,
                        ));
                    }
                    binds.insert(
                        i.bound_name().to_string(),
                        BoundImport {
                            symbol: intra_mod.clone(),
                            is_type: false,
                            is_const: false,
                            is_module: true,
                        },
                    );
                    edges.get_mut(key).unwrap().insert(intra_mod);
                    continue;
                }
            }
            let (target_key, item) = resolve_path(key, &i.path, i.span)?;
            if target_key == *key {
                return Err(fail(
                    key,
                    "source.module-path",
                    "a module cannot import from itself",
                    i.span,
                ));
            }
            let target = public_target(key, &target_key, &item, i.span, i.reexport)?;
            let b = match target {
                Target::Fn(s) => BoundImport {
                    symbol: s,
                    is_type: false,
                    is_const: false,
                    is_module: false,
                },
                Target::Type(s) => BoundImport {
                    symbol: s,
                    is_type: true,
                    is_const: false,
                    is_module: false,
                },
                Target::Const(s) => BoundImport {
                    symbol: s,
                    is_type: false,
                    is_const: true,
                    is_module: false,
                },
                // AGE node 导入：带符号但**不是**值/类型。
                Target::Node(s) => BoundImport {
                    symbol: s,
                    is_type: false,
                    is_const: false,
                    is_module: false,
                },
            };
            // A resolved type-only import on the ordinary Auto face cannot
            // order module initialization. Record layout and global value
            // dependency checks still run on the fully bound package.
            if face != Faces::Auto || !b.is_type {
                edges.get_mut(key).unwrap().insert(target_key);
            }
            binds.insert(i.bound_name().to_string(), b);
        }
        if face == Faces::Age && needs_age_math(key, unit, &units) {
            let target = super::stdlib::AGE_MATH_MODULE.to_string();
            binds.insert(
                "math".into(),
                BoundImport {
                    symbol: target.clone(),
                    is_type: false,
                    is_const: false,
                    is_module: true,
                },
            );
            edges.get_mut(key).unwrap().insert(target);
        }
        if face == Faces::Age
            && (unit.referenced.contains("math3d")
                || unit.age_components.iter().any(|component| {
                    component
                        .0
                        .view
                        .scene_components
                        .iter()
                        .any(|row| row.kind == "instancedMesh")
                }))
            && !unit.imports.iter().any(|import| import.bound_name() == "math3d")
            && !unit.declarations.contains_key("math3d")
            && !units.contains_key(&unit_key(split_key(key).0, "math3d"))
        {
            let target = super::stdlib::AGE_MATH3D_MODULE.to_string();
            binds.insert(
                "math3d".into(),
                BoundImport {
                    symbol: target.clone(),
                    is_type: false,
                    is_const: false,
                    is_module: true,
                },
            );
            edges.get_mut(key).unwrap().insert(target);
        }
        // PLAN-1350: host-resolved Web functions bind like imported ones.
        if let Some(web_binds) = web_plan.binds.get(key) {
            for (name, symbol) in web_binds {
                binds.insert(
                    name.clone(),
                    BoundImport {
                        symbol: symbol.clone(),
                        is_type: false,
                        is_const: false,
                        is_module: false,
                    },
                );
            }
        }
        binds_by_unit.insert(key.clone(), binds);
    }
    for (key, unit) in &units {
        let mut widget_types = Vec::new();
        for (alias, (source, name)) in &unit.age_widget_record_types {
            let (package, module) = split_key(source);
            let symbol = if decls[source].types.contains_key(&name.name) {
                type_symbol(package, module, &name.name)
            } else if let Some(binding) = binds_by_unit[source].get(&name.name).filter(|binding| binding.is_type) {
                binding.symbol.clone()
            } else if let [(owner, _)] = decls
                .iter()
                .filter(|(owner, declarations)| {
                    declarations.types.contains_key(&name.name) && units[*owner].exports.contains(&name.name)
                })
                .collect::<Vec<_>>()
                .as_slice()
            {
                // PLAN-111: a Store names a record it does not import (023's
                // `var me User` while it only imports the backend functions).
                // One public declaration of that name in the package binds it.
                let (package, module) = split_key(owner);
                type_symbol(package, module, &name.name)
            } else if let [(owner, _)] = decls
                .iter()
                .filter(|(owner, declarations)| {
                    declarations.types.contains_key(&name.name)
                        && edges
                            .get(source)
                            .is_some_and(|deps| deps.contains(*owner))
                })
                .collect::<Vec<_>>()
                .as_slice()
            {
                // PLAN-1190（treeview/filetree 真语料 `flatten_tree(...) -> List<TreeRow>`）：
                // 导出函数返回其所在模块的非 pub 记录型时，直接导入该模块的 widget
                // 单元按该导入模块绑定唯一记录符号。
                let (package, module) = split_key(owner);
                type_symbol(package, module, &name.name)
            } else {
                return Err(fail(source, "source.module-symbol", format!("unknown type `{}`", name.name), name.span));
            };
            widget_types.push((alias.clone(), BoundImport {
                symbol, is_type: true, is_const: false, is_module: false,
            }));
        }
        binds_by_unit.get_mut(key).expect("module imports were bound").extend(widget_types);
    }
    let styles = if let Some(components) = age_out {
        let styles = age_style_literals(&units);
        bind_age_view_styles(components, &mut units, &binds_by_unit, &styles)?;
        styles
    } else {
        BTreeMap::new()
    };
    {
        let mut pending = edges;
        while !pending.is_empty() {
            let leaves: BTreeSet<_> = pending
                .iter()
                .filter(|(_, deps)| deps.is_empty())
                .map(|(k, _)| k.clone())
                .collect();
            if leaves.is_empty() {
                return Err(fail(
                    entry,
                    "source.module-cycle",
                    "cyclic module dependency",
                    zero,
                ));
            }
            pending.retain(|k, _| !leaves.contains(k));
            for deps in pending.values_mut() {
                deps.retain(|k| !leaves.contains(k));
            }
        }
    }

    // ---- 全局表（所有模块先登记，再改写体）----
    let mut globals: BTreeMap<String, GlobalDecl> = BTreeMap::new();
    for (key, unit) in &units {
        let (pkg, module) = split_key(key);
        for item in &unit.program.items {
            let (name, ty, mutable, span, init) = match item {
                Item::Const(c) => (&c.name, &c.ty, false, c.name.span, Some(&c.value)),
                Item::Store(v) => (&v.name, &v.ty, true, v.name.span, Some(&v.value)),
                _ => continue,
            };
            globals.insert(
                global_symbol(pkg, module, &name.name),
                GlobalDecl {
                    package: pkg.into(),
                    module: module.into(),
                    name: name.name.clone(),
                    ty: ty.clone(),
                    mutable,
                    span,
                    init: init.cloned(),
                },
            );
        }
    }

    // ---- 体改写（名字 mangle、限定调用/常量读取、全局 get/set）----
    let mut program_items: Vec<Item> = Vec::new();
    let mut all_specs: Vec<crate::source::ast::SpecDecl> = Vec::new();
    let mut spec_origins: BTreeMap<String, (String, String, String)> = BTreeMap::new();
    let mut segments: Vec<PackageSegment> = Vec::new();
    let mut origins: BTreeMap<String, (String, String, String)> = BTreeMap::new();
    let mut type_origins: BTreeMap<String, (String, String, String)> = BTreeMap::new();
    let mut references: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    let mut global_reads: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    let mut binding_walks: BTreeSet<String> = BTreeSet::new();
    // 模块内需初始化的全局符号（按声明序）。值体直接从扁平程序的 const/store
    // 项取——记录模板单态化会改写这些值（`Point<int> { .. }` 换实例名），
    // 早先克隆的副本会漏改。
    let mut initializers: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let mut offset = 0usize;
    let mut identity = format!("{PACKAGES_BINDING_VERSION}:{}:{entry}\n", entry.len());
    let result_grammar_id = units[entry].grammar_id.clone();
    let admit_meta = face == Faces::Auto
        && caps
            .iter()
            .any(|cap| cap == crate::source::META_CAPABILITY);
    // PLAN-1150: the shell host builtins pass through to the resolver only
    // when the embedder requested `shell.host/1` — the same gate the resolver
    // applies. Off, an undefined `exit`/`system` keeps this binder's own
    // rejection, as it did before the catalog existed.
    let shell_host = caps
        .iter()
        .any(|cap| cap == crate::source::shell_ops::SHELL_HOST_CAPABILITY);
    let mut use_rs_seen: Option<(String, String)> = None;
    for (key, unit) in &units {
        let (pkg, module) = split_key(key);
        identity.push_str(&format!(
            "{}:{}:{}:{}:{}:{}:{}\n",
            pkg.len(),
            pkg,
            versions[key].len(),
            versions[key],
            module.len(),
            module,
            crate::runtime_contract::sha256_hex(sources[key].as_bytes())
        ));
        if unit.grammar_id != result_grammar_id {
            identity.push_str(&format!("module-grammar:{}\n", unit.grammar_id));
        }
        // PLAN-1043：装配身份进模块行（实现层 kind+sha、候选存在集、ctx）。
        if let Some(layer) = impl_sources.get(key) {
            identity.push_str(&format!(
                "impl:{}:{}\n",
                layer.kind.label(),
                crate::runtime_contract::sha256_hex(layer.source.as_bytes())
            ));
        }
        if let Some(ctx) = ctx {
            identity.push_str(&format!(
                "ctx:{}:{}\n",
                super::provider_sources::PROVIDER_SOURCE_SCHEMA,
                ctx.identity()
            ));
            identity.push_str(&format!(
                "sys:{}:{}\n",
                super::SYS_FACTS_SCHEMA,
                ctx.sys_facts()
                    .iter()
                    .map(|(k, v)| format!("{k}={v}"))
                    .collect::<Vec<_>>()
                    .join(",")
            ));
        }
        let mut walker = Walker {
            key,
            entry,
            units: &units,
            decls: &decls,
            binds: &binds_by_unit[key],
            all_binds: &binds_by_unit,
            globals: &globals,
            styles: &styles,
            current_owner: String::new(),
            refs: &mut references,
            global_reads: &mut global_reads,
            work: 0,
            depth: 0,
            set_counter: 0,
            tyvars: BTreeSet::new(),
            // PLAN-105 T-02（U03 真语料 013）：AGE 包面同样把 `List<T>` 当作
            // 内建参数化名义类型（`[]T` 注解投影为 `List<T>`），否则报
            // `unknown type `List``。
            aggregates: aggregates || face == Faces::Auto || face == Faces::Age,
            asm_lane: (in_face && aggregates) || face == Faces::Auto,
            auto_language: face == Faces::Auto,
            generated_world: face == Faces::Auto
                && caps.iter().any(|cap| cap == GENERATED_WORLD_CAPABILITY),
            age: face == Faces::Age,
            shell_host,
            foreign: foreign.filter(|_| {
                unit.program.items.iter().any(|i| matches!(i, Item::UseRs(_)))
            }),
        };
        let mut inits: Vec<String> = Vec::new();
        for item in &unit.program.items {
            match item {
                // PLAN-967 F0: package modules do not carry the
                // single-module use.rs frontdoor; a named rejection beats
                // silently dropping the import.
                // PLAN-968: package modules never carry task declarations.
                Item::Task(t) => {
                    return Err(fail(
                        key,
                        "source.module-surface",
                        format!(
                            "`task` declarations are not part of the package module surface (found task `{}`)",
                            t.name.name
                        ),
                        t.name.span,
                    ));
                }
                Item::UseRs(u) => {
                    let Some(f) = foreign else {
                        return Err(fail(
                            key,
                            "source.use-rs.surface",
                            "the use.rs import belongs to the single-module source surface, not package modules",
                            u.span,
                        ));
                    };
                    let family_prefix = if u.lang == "c" { "c/" } else { "rust/" };
                    if u.provider.name != f.manifest().provider
                        || !f.manifest().facts.logical.starts_with(family_prefix)
                    {
                        return Err(fail(
                            key,
                            "source.use-rs.provider",
                            format!(
                                "`use.{} {}` does not match the admitted provider `{}` (family `{}`)",
                                u.lang,
                                u.provider.name,
                                f.manifest().provider,
                                f.manifest().facts.logical
                            ),
                            u.provider.span,
                        ));
                    }
                    if let Some((prev_lang, prev_prov)) = &use_rs_seen {
                        if prev_lang != &u.lang || prev_prov != &u.provider.name {
                            return Err(fail(
                                key,
                                "source.use-rs.duplicate",
                                "at most one `use.rs`/`use.c` provider is allowed per package",
                                u.span,
                            ));
                        }
                    } else {
                        use_rs_seen = Some((u.lang.clone(), u.provider.name.clone()));
                        let delta = offset;
                        program_items.push(shift_item(Item::UseRs(u.clone()), delta));
                    }
                }
                Item::UsePy(u) => {
                    return Err(fail(
                        key,
                        "source.use-py.surface",
                        "the use.py import belongs to the single-module source surface, not package modules",
                        u.span,
                    ))
                }
                // PLAN-1095: a node declaration is allowed in an ordinary
                // Auto package module (domain fact; no ordinary symbols).
                Item::Node(_) | Item::ExternType(_) => {}
                Item::Fn(original) => {
                    if admit_meta
                        && crate::source::meta_intrinsic(&original.name.name).is_some()
                    {
                        return Err(fail(
                            key,
                            "source.cte.meta-name-conflict",
                            format!(
                                "`{}` is a protected compile-time metadata query",
                                original.name.name
                            ),
                            original.name.span,
                        ));
                    }
                    if !walker.auto_language {
                        if let Some(tp) = original.type_params.first() {
                            return Err(fail(
                                key,
                                "source.module-templates",
                                "template functions in package modules close in PLAN-963",
                                tp.name.span,
                            ));
                        }
                    }
                    let owner = fn_symbol(pkg, module, &original.name.name, entry);
                    let mut f = original.clone();
                    walker.current_owner = owner.clone();
                    walker.walk_fn(&mut f)?;
                    binding_walks.insert(owner.clone());
                    origins.insert(
                        owner.clone(),
                        (pkg.into(), module.into(), f.name.name.clone()),
                    );
                    f.name.name = owner;
                    shift_fn(&mut f, offset);
                    program_items.push(Item::Fn(f));
                }
                Item::Type(original) => {
                    let owner = type_symbol(pkg, module, &original.name.name);
                    record_rounds.bind(&owner, &walker, offset)?;
                    let mut t = original.clone();
                    // PLAN-963（V-G06）：记录模板（`pub type Point<T>`）保留到扁平
                    // 程序级单态化；成员里的 `T` 只在本模板范围内是合法类型变量。
                    let saved_tyvars = std::mem::take(&mut walker.tyvars);
                    walker.tyvars = t.type_params.iter().map(|p| p.name.name.clone()).collect();
                    for tp in &mut t.type_params {
                        if let Some(bound) = &mut tp.bound {
                            if !(walker.auto_language && bound.name == "JsonEncodable") {
                                bound.name = walker.type_name(bound)?;
                            }
                        }
                    }
                    for conform in &mut t.conforms {
                        if !(walker.auto_language && conform.name.name == "JsonEncodable") {
                            conform.name.name = walker.type_name(&conform.name)?;
                        }
                        for arg in &mut conform.args {
                            walker.walk_ann(arg)?;
                        }
                        for (_, assoc_ty) in &mut conform.assoc {
                            walker.walk_ann(assoc_ty)?;
                        }
                    }
                    for fd in &mut t.fields {
                        walker.walk_ann(&mut fd.ty)?;
                    }
                    for m in &mut t.methods {
                        if !walker.auto_language {
                            if let Some(tp) = m.type_params.first() {
                                return Err(fail(
                                    key,
                                    "source.module-templates",
                                    "template methods in package modules close in PLAN-963",
                                    tp.name.span,
                                ));
                            }
                        }
                        let m_owner = format!("{owner}.{}", m.name.name);
                        walker.current_owner = m_owner.clone();
                        walker.walk_fn(m)?;
                        binding_walks.insert(m_owner.clone());
                        origins.insert(
                            m_owner,
                            (
                                pkg.into(),
                                module.into(),
                                format!("{}.{}", original.name.name, m.name.name),
                            ),
                        );
                        m.owner = Some(Ident {
                            name: owner.clone(),
                            span: t.name.span,
                        });
                    }
                    walker.tyvars = saved_tyvars;
                    type_origins.insert(
                        owner.clone(),
                        (pkg.into(), module.into(), t.name.name.clone()),
                    );
                    t.name.name = owner;
                    shift_type(&mut t, offset);
                    program_items.push(Item::Type(t));
                }
                Item::Const(c) => {
                    let sym = global_symbol(pkg, module, &c.name.name);
                    let mut item = c.clone();
                    walker.current_owner = sym.clone();
                    walker.walk_ann(&mut item.ty)?;
                    walker.walk_expr(&mut item.value, &BTreeSet::new())?;
                    inits.push(sym.clone());
                    // 声明项保留在扁平程序中：resolve 据其注册
                    // `module.global.get/set:` 伪签名（值体不在该层解析——
                    // 初始化已移入 init 函数）。
                    item.name.name = sym;
                    sh(&mut item.name.span, offset);
                    shift_ann(&mut item.ty, offset);
                    shift_expr(&mut item.value, offset);
                    item.span.start += offset;
                    item.span.end += offset;
                    program_items.push(Item::Const(item));
                }
                Item::Store(v) => {
                    let sym = global_symbol(pkg, module, &v.name.name);
                    let mut item = v.clone();
                    walker.current_owner = sym.clone();
                    walker.walk_ann(&mut item.ty)?;
                    walker.walk_expr(&mut item.value, &BTreeSet::new())?;
                    inits.push(sym.clone());
                    item.name.name = sym;
                    sh(&mut item.name.span, offset);
                    shift_ann(&mut item.ty, offset);
                    shift_expr(&mut item.value, offset);
                    item.span.start += offset;
                    item.span.end += offset;
                    program_items.push(Item::Store(item));
                }
                Item::Enum(original) => {
                    let owner = type_symbol(pkg, module, &original.name.name);
                    let mut item = original.clone();
                    let saved_tyvars = std::mem::take(&mut walker.tyvars);
                    walker.tyvars = item.type_params.iter().map(|p| p.name.name.clone()).collect();
                    walker.current_owner.clone_from(&owner);
                    for arm in &mut item.arms {
                        if let Some(payload) = &mut arm.payload {
                            walker.walk_ann(payload)?;
                            shift_ann(payload, offset);
                        }
                        for (name, annotation) in &mut arm.fields {
                            walker.walk_ann(annotation)?;
                            sh(&mut name.span, offset);
                            shift_ann(annotation, offset);
                        }
                        sh(&mut arm.name.span, offset);
                        sh(&mut arm.span, offset);
                    }
                    for method in &mut item.methods {
                        let symbol = format!("{owner}.{}", method.name.name);
                        walker.current_owner.clone_from(&symbol);
                        walker.walk_fn(method)?;
                        binding_walks.insert(symbol.clone());
                        origins.insert(
                            symbol,
                            (pkg.into(), module.into(), format!("{}.{}", original.name.name, method.name.name)),
                        );
                        method.owner = Some(Ident {
                            name: owner.clone(),
                            span: original.name.span,
                        });
                        shift_fn(method, offset);
                    }
                    walker.tyvars = saved_tyvars;
                    type_origins.insert(owner.clone(), (pkg.into(), module.into(), original.name.name.clone()));
                    item.name.name = owner;
                    sh(&mut item.name.span, offset);
                    sh(&mut item.span, offset);
                    program_items.push(Item::Enum(item));
                }
            }
        }
        for spec_decl in &unit.specs {
            let owner = type_symbol(pkg, module, &spec_decl.name.name);
            let orig_name = spec_decl.name.name.clone();
            let mut spec = spec_decl.clone();
            let saved_tyvars = std::mem::take(&mut walker.tyvars);
            walker.tyvars = spec.type_params.iter().map(|p| p.name.clone()).collect();
            walker.tyvars.extend(spec.assoc.iter().map(|a| a.name.clone()));
            for sup in &mut spec.supers {
                sup.name = walker.type_name(sup)?;
            }
            for m in &mut spec.methods {
                let m_owner = format!("{owner}.{}", m.name.name);
                walker.current_owner = m_owner;
                walker.walk_ann(&mut m.ret)?;
                for p in &mut m.params {
                    walker.walk_ann(&mut p.ty)?;
                }
                if let Some(body) = &mut m.body {
                    let mut locals: BTreeSet<String> =
                        m.params.iter().map(|p| p.name.name.clone()).collect();
                    locals.insert("self".into());
                    walker.walk_block(body, locals)?;
                }
            }
            walker.tyvars = saved_tyvars;
            spec_origins.insert(owner.clone(), (pkg.into(), module.into(), orig_name));
            spec.name.name = owner;
            shift_spec(&mut spec, offset);
            all_specs.push(spec);
        }
        drop(walker);
        if !inits.is_empty() {
            initializers.insert(key.clone(), inits);
        }
        segments.push(PackageSegment {
            package: pkg.into(),
            module: module.into(),
            source: sources[key].clone(),
            start: offset,
        });
        offset += sources[key].len() + 1;
        // PLAN-1043：实现层独立段（locate 按 pos 反查归位到实现文件坐标）。
        if let Some(layer) = impl_sources.get(key) {
            segments.push(PackageSegment {
                package: pkg.into(),
                module: module.into(),
                source: layer.source.clone(),
                start: offset,
            });
            offset += layer.source.len() + 1;
        }
    }

    record_rounds.finish(
        &mut program_items,
        &segments,
        &type_origins,
        &mut origins,
        &mut binding_walks,
    )?;

    // ---- PLAN-963（V-G06）：扁平程序级记录模板单态化 ----
    // 记录模板（`pub type Point<T>`）跨模块共用：各模块绑定期已把使用点的
    // `Point<int>` mangle 成「模板符号 + 实参」，此处按模板合成具体实例（实例
    // 符号由已 mangle 的模板符号派生，天然区分两包同名模板），并把实例成员
    // 归属与源位置补登记。const/store 的值体与注解同在本程序内，一并改写。
    let (mono_diags, mono_origins) = crate::source::cst::monomorphize_package_program_with_specs(
        &mut program_items,
        &all_specs,
        face == Faces::Auto,
    );
    if let Some(d) = mono_diags
        .into_iter()
        .min_by_key(|d| (d.span.start, d.span.end))
    {
        return Err(locate_flat(&segments, d));
    }
    // 模板项已随单态化移除：成员归属改指向实例（否则方法 owner 悬空），
    // 源位置按模板源名登记；模板自己的 type_origins 条目随后清理。
    for item in program_items.iter_mut() {
        let Item::Type(t) = item else { continue };
        let Some(template) = mono_origins.get(&t.name.name).cloned() else {
            continue;
        };
        let Some((pkg, module, tpl_name)) = type_origins.get(&template).cloned() else {
            continue;
        };
        let inst = t.name.name.clone();
        type_origins.insert(
            inst.clone(),
            (pkg.clone(), module.clone(), tpl_name.clone()),
        );
        for m in t.methods.iter_mut() {
            m.owner = Some(Ident {
                name: inst.clone(),
                span: t.name.span,
            });
            origins.insert(
                format!("{inst}.{}", m.name.name),
                (
                    pkg.clone(),
                    module.clone(),
                    format!("{tpl_name}.{}", m.name.name),
                ),
            );
        }
    }
    {
        let live: BTreeSet<String> = program_items
            .iter()
            .filter_map(|i| match i {
                Item::Type(t) => Some(t.name.name.clone()),
                Item::Enum(e) => Some(e.name.name.clone()),
                _ => None,
            })
            .collect();
        type_origins.retain(|k, _| live.contains(k));
    }
    if face == Faces::Auto && !all_specs.is_empty() {
        let spec_diags = crate::source::cst::apply_package_specs(&mut program_items, &all_specs);
        if let Some(d) = spec_diags
            .into_iter()
            .min_by_key(|d| (d.span.start, d.span.end))
        {
            return Err(locate_flat(&segments, d));
        }
        for item in &program_items {
            match item {
                Item::Enum(en) if en.spec_witnesses => {
                    if let Some((pkg, module, short)) = spec_origins.get(&en.name.name).cloned() {
                        type_origins.insert(
                            en.name.name.clone(),
                            (pkg.clone(), module.clone(), short.clone()),
                        );
                        for m in &en.methods {
                            origins.insert(
                                format!("{}.{}", en.name.name, m.name.name),
                                (pkg.clone(), module.clone(), format!("{short}.{}", m.name.name)),
                            );
                        }
                    }
                }
                Item::Type(t) => {
                    if let Some((pkg, module, short)) = type_origins.get(&t.name.name).cloned() {
                        for m in &t.methods {
                            origins
                                .entry(format!("{}.{}", t.name.name, m.name.name))
                                .or_insert_with(|| {
                                    (pkg.clone(), module.clone(), format!("{short}.{}", m.name.name))
                                });
                        }
                    }
                }
                _ => {}
            }
        }
    }

    // ---- 值初始化图：g 依赖 h 当 g 的初始化（经被调函数传递）读 h ----
    let reads_closure = |start: &str| -> BTreeSet<String> {
        let mut out: BTreeSet<String> = BTreeSet::new();
        let mut seen: BTreeSet<String> = BTreeSet::new();
        let mut stack = vec![start.to_string()];
        while let Some(n) = stack.pop() {
            if !seen.insert(n.clone()) {
                continue;
            }
            if let Some(r) = global_reads.get(&n) {
                out.extend(r.iter().cloned());
            }
            if let Some(calls) = references.get(&n) {
                for c in calls {
                    stack.push(c.clone());
                }
            }
        }
        out
    };
    let mut deps: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for g in globals.keys() {
        let mut d = reads_closure(g);
        d.remove(g);
        d.retain(|h| globals.contains_key(h));
        deps.insert(g.clone(), d);
    }
    let mut init_order: Vec<String> = Vec::new();
    {
        let mut pending = deps;
        while !pending.is_empty() {
            let ready: Vec<String> = pending
                .iter()
                .filter(|(_, d)| d.is_empty())
                .map(|(g, _)| g.clone())
                .collect();
            if ready.is_empty() {
                // 环成员具名（稳定序）；span 指向首成员声明。
                let members: Vec<String> = pending.keys().cloned().collect();
                let names: Vec<String> = members
                    .iter()
                    .map(|s| {
                        globals
                            .get(s)
                            .map(|g| format!("{}::{}.{}", g.package, g.module, g.name))
                            .unwrap_or_else(|| s.clone())
                    })
                    .collect();
                let first = globals.get(&members[0]).expect("pending global");
                return Err(fail(
                    &unit_key(&first.package, &first.module),
                    "source.module-init-cycle",
                    format!("value initialization cycle: {}", names.join(" -> ")),
                    first.span,
                ));
            }
            for g in &ready {
                init_order.push(g.clone());
                pending.remove(g);
            }
            for d in pending.values_mut() {
                for g in &ready {
                    d.remove(g);
                }
            }
        }
    }

    // ---- 模块初始化序与 init 函数合成（set 调用按初始化总序）----
    let mut module_init_order: Vec<String> = Vec::new();
    for g in &init_order {
        let info = &globals[g];
        let key = unit_key(&info.package, &info.module);
        if !module_init_order.contains(&key) {
            module_init_order.push(key);
        }
    }
    // 跨模块依赖要求：若模块 A 的某全局依赖模块 B 的全局，B 的 init 函数先
    // 跑；但 A 的 init 函数内的 set 序按 init_order——仍需保证 A 内所有依赖
    // B 的全局在 B init 之后——由 module_init_order（按首次出现）保证：
    // 首次出现的模块其首个 ready 全局的依赖均已就绪，但该模块后续全局若依赖
    // 更后模块，则 init 函数整体序会错。因此当模块交错时按"全局总序分段"：
    // 每个模块的 init 函数包含其全部全局，模块序取其**最晚**依赖模块之后。
    // 实现：按 init_order 迭代，模块的秩 = 其全局在 init_order 中的最大位置。
    {
        let mut rank: BTreeMap<String, usize> = BTreeMap::new();
        for (pos, g) in init_order.iter().enumerate() {
            let info = &globals[g];
            let key = unit_key(&info.package, &info.module);
            rank.insert(key, pos);
        }
        module_init_order.sort_by_key(|k| rank[k]);
        // 一致性核：按该模块序逐全局重放，任一全局的依赖须已初始化；若违反
        // （模块内交错依赖无法用单 init 函数满足），具名拒绝。
        let mut done: BTreeSet<String> = BTreeSet::new();
        for key in &module_init_order {
            let (pkg, module) = split_key(key);
            let mine: Vec<&String> = init_order
                .iter()
                .filter(|g| {
                    let i = &globals[*g];
                    i.package == pkg && i.module == module
                })
                .collect();
            for g in &mine {
                let mut d = reads_closure(g);
                d.remove(*g);
                d.retain(|h| globals.contains_key(h));
                for h in &d {
                    if !done.contains(h) && !mine.contains(&h) {
                        let gi = &globals[*g];
                        return Err(fail(
                            key,
                            "source.module-init-order",
                            format!(
                                "module `{key}` cannot initialize as one unit: `{}` needs `{}` from a module initialized later",
                                gi.name,
                                globals.get(h).map(|x| format!("{}::{}.{}", x.package, x.module, x.name)).unwrap_or_default()
                            ),
                            gi.span,
                        ));
                    }
                }
            }
            for g in mine {
                done.insert(g.clone());
            }
        }
    }
    let mut module_init_fns: BTreeMap<String, String> = BTreeMap::new();
    // 值体取自扁平程序的 const/store 项（已随段平移、已过记录模板单态化）。
    let init_values: BTreeMap<String, Expr> = program_items
        .iter()
        .filter_map(|i| match i {
            Item::Const(c) => Some((c.name.name.clone(), c.value.clone())),
            Item::Store(v) => Some((v.name.name.clone(), v.value.clone())),
            _ => None,
        })
        .collect();
    for key in &module_init_order {
        let (pkg, module) = split_key(key);
        let Some(inits) = initializers.remove(key) else {
            continue;
        };
        let start = segments
            .iter()
            .find(|s| unit_key(&s.package, &s.module) == *key)
            .map(|s| s.start)
            .unwrap_or(0);
        let owner = init_symbol(pkg, module);
        let mut by_sym: BTreeMap<String, Expr> = inits
            .into_iter()
            .filter_map(|s| init_values.get(&s).cloned().map(|v| (s, v)))
            .collect();
        let mut stmts: Vec<Stmt> = Vec::new();
        let mut init_span: Option<Span> = None;
        for g in &init_order {
            let Some(value) = by_sym.remove(g) else {
                continue;
            };
            let decl = &globals[g];
            let span = Span {
                start: decl.span.start + start,
                end: decl.span.end + start,
            };
            init_span = Some(init_span.map_or(span, |s| s.join(span)));
            // 值体已随扁平段平移，这里不再二次平移。
            stmts.push(Stmt::Let {
                kw: span,
                name: Ident {
                    name: format!("__init{}", stmts.len()),
                    span,
                },
                ann: None,
                mutable: false,
                value: Expr {
                    kind: ExprKind::Call {
                        callee: Ident {
                            name: format!("{GLOBAL_SET_PREFIX}{g}"),
                            span,
                        },
                        args: vec![Arg::Pos(value)],
                    },
                    span,
                },
                span,
            });
            // init 函数的调用/读取边 = 各初始化伪 owner 的并集（供 query 事实）。
            let calls = references.get(g).cloned().unwrap_or_default();
            references.entry(owner.clone()).or_default().extend(calls);
            let reads = global_reads.get(g).cloned().unwrap_or_default();
            global_reads.entry(owner.clone()).or_default().extend(reads);
        }
        let span = init_span.unwrap_or(Span { start, end: start });
        stmts.push(Stmt::Return {
            value: Expr {
                kind: ExprKind::IntLit(0),
                span,
            },
            span,
        });
        references.entry(owner.clone()).or_default();
        global_reads.entry(owner.clone()).or_default();
        origins.insert(owner.clone(), (pkg.into(), module.into(), "__init".into()));
        binding_walks.insert(owner.clone());
        program_items.push(Item::Fn(FnItem {
            name: Ident {
                name: owner.clone(),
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
        }));
        module_init_fns.insert(key.clone(), owner);
    }

    Ok(BoundPackages {
        entry: entry.into(),
        capabilities: caps
            .iter()
            .cloned()
            .collect::<BTreeSet<_>>()
            .into_iter()
            .collect(),
        program: Program {
            items: program_items,
        },
        units,
        segments,
        origins,
        type_origins,
        globals,
        references,
        global_reads,
        init_order,
        module_init_order,
        module_init_fns,
        binding_walks,
        input_hash: crate::runtime_contract::sha256_hex(identity.as_bytes()),
        grammar_id: result_grammar_id,
    })
}

// ---- span 平移（扁平坐标）----
fn sh(span: &mut Span, offset: usize) {
    span.start += offset;
    span.end += offset;
}
fn shift_ann(ann: &mut TypeAnn, offset: usize) {
    sh(&mut ann.span, offset);
    match &mut ann.kind {
        // PLAN-1080：Inferred 无坐标载荷。
        TypeRef::Inferred => {}
        TypeRef::Builtin(_) => {}
        TypeRef::TyVar(i) | TypeRef::Record(i) => sh(&mut i.span, offset),
        TypeRef::Optional(inner) | TypeRef::ResultBang(inner) | TypeRef::Stream(inner) => {
            shift_ann(inner, offset)
        }
        TypeRef::FixedArr { elem, .. } => shift_ann(elem, offset),
        // PLAN-962：tuple 类型界平移。
        TypeRef::Tuple(args) => {
            for a in args {
                shift_ann(a, offset);
            }
        }
        TypeRef::Generic { name, args } => {
            sh(&mut name.span, offset);
            for a in args {
                shift_ann(a, offset);
            }
        }
        TypeRef::Function { params, result } => {
            for p in params {
                shift_ann(p, offset);
            }
            shift_ann(result, offset);
        }
    }
}
pub(crate) fn shift_fn(f: &mut FnItem, offset: usize) {
    sh(&mut f.name.span, offset);
    sh(&mut f.span, offset);
    if let Some(span) = &mut f.test_attribute {
        sh(span, offset);
    }
    for tp in &mut f.type_params {
        sh(&mut tp.name.span, offset);
        if let Some(b) = &mut tp.bound {
            sh(&mut b.span, offset);
        }
    }
    for p in &mut f.params {
        sh(&mut p.name.span, offset);
        shift_ann(&mut p.ty, offset);
        sh(&mut p.span, offset);
    }
    shift_ann(&mut f.ret, offset);
    if let Some(o) = &mut f.owner {
        sh(&mut o.span, offset);
    }
    shift_block(&mut f.body, offset);
}
fn shift_type(t: &mut TypeItem, offset: usize) {
    sh(&mut t.name.span, offset);
    sh(&mut t.span, offset);
    for tp in &mut t.type_params {
        sh(&mut tp.name.span, offset);
        if let Some(b) = &mut tp.bound {
            sh(&mut b.span, offset);
        }
    }
    for c in &mut t.conforms {
        sh(&mut c.name.span, offset);
        for a in &mut c.args {
            shift_ann(a, offset);
        }
        for (id, a) in &mut c.assoc {
            sh(&mut id.span, offset);
            shift_ann(a, offset);
        }
    }
    for fd in &mut t.fields {
        sh(&mut fd.name.span, offset);
        shift_ann(&mut fd.ty, offset);
        sh(&mut fd.span, offset);
    }
    for m in &mut t.methods {
        shift_fn(m, offset);
    }
}
fn shift_spec(s: &mut crate::source::ast::SpecDecl, offset: usize) {
    sh(&mut s.name.span, offset);
    sh(&mut s.span, offset);
    for tp in &mut s.type_params {
        sh(&mut tp.span, offset);
    }
    for sup in &mut s.supers {
        sh(&mut sup.span, offset);
    }
    for a in &mut s.assoc {
        sh(&mut a.span, offset);
    }
    for m in &mut s.methods {
        sh(&mut m.name.span, offset);
        sh(&mut m.span, offset);
        for p in &mut m.params {
            sh(&mut p.name.span, offset);
            shift_ann(&mut p.ty, offset);
            if let Some(default) = &mut p.default {
                shift_expr(default, offset);
            }
            sh(&mut p.span, offset);
        }
        shift_ann(&mut m.ret, offset);
        if let Some(body) = &mut m.body {
            shift_block(body, offset);
        }
    }
}
fn shift_block(b: &mut Block, offset: usize) {
    sh(&mut b.span, offset);
    for s in &mut b.stmts {
        shift_stmt(s, offset);
    }
}
fn shift_stmt(s: &mut Stmt, offset: usize) {
    match s {
        // PLAN-962：索引赋值 span/内部平移。
        Stmt::IndexAssign(ia) => {
            sh(&mut ia.base.span, offset);
            shift_expr(&mut ia.index, offset);
            shift_expr(&mut ia.value, offset);
            sh(&mut ia.span, offset);
        }
        // PLAN-1082：place 链赋值平移。
        Stmt::PlaceAssign(pa) => {
            sh(&mut pa.base.span, offset);
            for st in &mut pa.steps {
                match st {
                    PlaceStep::Field(f) => sh(&mut f.span, offset),
                    PlaceStep::Index(ix) => shift_expr(ix, offset),
                }
            }
            shift_expr(&mut pa.value, offset);
            sh(&mut pa.span, offset);
        }
        // PLAN-1081：嵌套 fn 项平移（名/体内语句/span）。
        Stmt::NestedFn { item } => {
            shift_fn(item, offset);
        }
        // PLAN-962：tuple 解构平移。
        Stmt::LetDestruct { names, value, span } => {
            for n in names {
                sh(&mut n.span, offset);
            }
            shift_expr(value, offset);
            sh(span, offset);
        }
        // PLAN-962 (T-08)：hold 平移。
        Stmt::Hold {
            name,
            bind,
            body,
            span,
        } => {
            sh(&mut name.span, offset);
            sh(&mut bind.span, offset);
            shift_block(body, offset);
            sh(span, offset);
        }
        Stmt::ExprStmt { value, span } | Stmt::Return { value, span } => {
            shift_expr(value, offset);
            sh(span, offset);
        }
        Stmt::Let {
            kw,
            name,
            ann,
            value,
            span,
            ..
        } => {
            sh(kw, offset);
            sh(&mut name.span, offset);
            if let Some(a) = ann {
                shift_ann(a, offset);
            }
            shift_expr(value, offset);
            sh(span, offset);
        }
        Stmt::VarUninit {
            kw,
            name,
            ann,
            span,
        } => {
            sh(kw, offset);
            sh(&mut name.span, offset);
            shift_ann(ann, offset);
            sh(span, offset);
        }
        Stmt::Assign {
            target,
            value,
            span,
        } => {
            sh(&mut target.base.span, offset);
            for p in &mut target.path {
                sh(&mut p.span, offset);
            }
            shift_expr(value, offset);
            sh(span, offset);
        }
        Stmt::If {
            cond,
            then,
            els,
            span,
        } => {
            shift_expr(cond, offset);
            shift_block(then, offset);
            if let Some(e) = els {
                shift_block(e, offset);
            }
            sh(span, offset);
        }
        Stmt::While { cond, body, span } => {
            shift_expr(cond, offset);
            shift_block(body, offset);
            sh(span, offset);
        }
        Stmt::Loop { body, span } => {
            shift_block(body, offset);
            sh(span, offset);
        }
        Stmt::Break { span } | Stmt::Continue { span } => sh(span, offset),
        Stmt::IsMatch {
            scrutinee,
            arms,
            span,
        } => {
            sh(&mut scrutinee.span, offset);
            for a in arms {
                if let Some(q) = &mut a.qual {
                    sh(&mut q.span, offset);
                }
                sh(&mut a.pattern.span, offset);
                if let Some(b) = &mut a.binding {
                    sh(&mut b.span, offset);
                }
                shift_block(&mut a.body, offset);
                sh(&mut a.span, offset);
            }
            sh(span, offset);
        }
        Stmt::ForIn {
            var,
            value,
            iter,
            body,
            span,
        } => {
            sh(&mut var.span, offset);
            if let Some(v) = value {
                sh(&mut v.span, offset);
            }
            shift_expr(iter, offset);
            shift_block(body, offset);
            sh(span, offset);
        }
        Stmt::Yield { value, span } => {
            shift_expr(value, offset);
            sh(span, offset);
        }
        Stmt::AggIsMatch {
            scrutinee,
            arms,
            span,
        } => {
            shift_expr(scrutinee, offset);
            for a in arms {
                if let MatchPattern::Variant {
                    qual,
                    name,
                    bindings,
                } = &mut a.pat
                {
                    if let Some(q) = qual {
                        sh(&mut q.span, offset);
                    }
                    sh(&mut name.span, offset);
                    for b in bindings {
                        sh(&mut b.span, offset);
                    }
                }
                match &mut a.body {
                    AggArmBody::Block(b) => shift_block(b, offset),
                    AggArmBody::Expr(e) => shift_expr(e, offset),
                }
                sh(&mut a.span, offset);
            }
            sh(span, offset);
        }
        Stmt::Try {
            body,
            catch,
            finally,
            span,
        } => {
            shift_block(body, offset);
            if let Some(c) = catch {
                if let Some(b) = &mut c.bind {
                    sh(&mut b.span, offset);
                }
                shift_block(&mut c.body, offset);
                sh(&mut c.span, offset);
            }
            if let Some(f) = finally {
                shift_block(f, offset);
            }
            sh(span, offset);
        }
        // PLAN-1094：`with <expr> [as <name>] { body }` 平移。
        Stmt::With {
            expr,
            bind,
            body,
            span,
        } => {
            shift_expr(expr, offset);
            if let Some(b) = bind {
                sh(&mut b.span, offset);
            }
            shift_block(body, offset);
            sh(span, offset);
        }
        // PLAN-966（T-02）：语句级 CT 平移（谓词表达式 span + 体内语句）。
        Stmt::HashIf {
            cond,
            then,
            els,
            span,
        } => {
            shift_ct_expr(cond, offset);
            shift_block(then, offset);
            if let Some(e) = els {
                shift_block(e, offset);
            }
            sh(span, offset);
        }
        Stmt::HashFor {
            var,
            start,
            end,
            body,
            span,
        } => {
            sh(&mut var.span, offset);
            shift_ct_expr(start, offset);
            shift_ct_expr(end, offset);
            shift_block(body, offset);
            sh(span, offset);
        }
        Stmt::HashIs {
            scrutinee,
            arms,
            span,
        } => {
            shift_ct_expr(scrutinee, offset);
            for a in arms.iter_mut() {
                if let Some(p) = &mut a.pattern {
                    shift_ct_expr(p, offset);
                }
                shift_block(&mut a.body, offset);
                sh(&mut a.span, offset);
            }
            sh(span, offset);
        }
    }
}
/// PLAN-966（T-02）：CT 标量表达式的 span 平移。
fn shift_ct_expr(e: &mut CtExpr, offset: usize) {
    match e {
        CtExpr::Int(_) | CtExpr::Bool(_) => {}
        CtExpr::Ref { span, .. } => sh(span, offset),
        CtExpr::Bin { lhs, rhs, span, .. } => {
            shift_ct_expr(lhs, offset);
            shift_ct_expr(rhs, offset);
            sh(span, offset);
        }
    }
}
fn shift_arg(a: &mut Arg, offset: usize) {
    match a {
        Arg::Pos(e) | Arg::MovePos(e) => shift_expr(e, offset),
        Arg::Named { name, value, span } => {
            sh(&mut name.span, offset);
            shift_expr(value, offset);
            sh(span, offset);
        }
    }
}
fn shift_expr(e: &mut Expr, offset: usize) {
    sh(&mut e.span, offset);
    match &mut e.kind {
        // PLAN-968：await/go 操作数同步平移。
        ExprKind::Await(inner) | ExprKind::Go(inner) => {
            shift_expr(inner, offset);
        }
        // PLAN-117（U05 029 真语料）：if 表达式各段同步平移。
        ExprKind::If {
            cond,
            then,
            else_chain,
            els,
            ..
        } => {
            shift_expr(cond, offset);
            shift_expr(then, offset);
            for (c, t) in else_chain {
                shift_expr(c, offset);
                shift_expr(t, offset);
            }
            if let Some(e) = els {
                shift_expr(e, offset);
            }
        }
        // PLAN-962：范围界同步平移。
        ExprKind::Range { start, end, .. } => {
            shift_expr(start, offset);
            shift_expr(end, offset);
        }
        ExprKind::ArrayConditionalElem { cond, value } => {
            shift_expr(cond, offset);
            shift_expr(value, offset);
        }
        // PLAN-962：数组字面量/索引同步平移。
        ExprKind::ArrayLit(elems) => {
            for e in elems {
                shift_expr(e, offset);
            }
        }
        // PLAN-962：tuple 字面量同步平移。
        ExprKind::TupleLit(elems) => {
            for e in elems {
                shift_expr(e, offset);
            }
        }
        // PLAN-962 (T-08)：grid 单元平移。
        ExprKind::GridLit { cols, rows } => {
            for c in cols {
                sh(&mut c.span, offset);
            }
            for row in rows {
                for e in row {
                    shift_expr(e, offset);
                }
            }
        }
        ExprKind::Index { base, index } => {
            shift_expr(base, offset);
            shift_expr(index, offset);
        }
        ExprKind::PySlice { base, bounds } => {
            shift_expr(base, offset);
            for bound in bounds.iter_mut().flatten() {
                shift_expr(bound, offset);
            }
        }
        ExprKind::IntLit(_)
        | ExprKind::BoolLit(_)
        | ExprKind::StrLit(_)
        | ExprKind::CharLit(_)
        | ExprKind::TypeWordArg(_)
        // PLAN-961: a typed literal is a leaf.
        | ExprKind::TypedLit { .. } => {}
        ExprKind::Var(i) | ExprKind::MutArg { name: i } | ExprKind::ViewArg { name: i } => {
            sh(&mut i.span, offset)
        }
        ExprKind::Call { callee, args } => {
            sh(&mut callee.span, offset);
            for a in args {
                shift_arg(a, offset);
            }
        }
        // PLAN-963（T-04）：值实参调用（值实参 span 同步平移）。
        ExprKind::ConstCall {
            callee,
            types,
            consts,
            args,
        } => {
            sh(&mut callee.span, offset);
            for ty in types {
                shift_ann(ty, offset);
            }
            for c in consts.iter_mut() {
                sh(&mut c.span, offset);
            }
            for a in args {
                shift_arg(a, offset);
            }
        }
        ExprKind::CallValue { callee, args } => {
            shift_expr(callee, offset);
            for a in args {
                shift_arg(a, offset);
            }
        }
        ExprKind::Binary { lhs, rhs, .. } => {
            shift_expr(lhs, offset);
            shift_expr(rhs, offset);
        }
        ExprKind::Unary { operand, .. } => shift_expr(operand, offset),
        ExprKind::Method { recv, name, args } => {
            shift_expr(recv, offset);
            sh(&mut name.span, offset);
            for a in args {
                shift_arg(a, offset);
            }
        }
        ExprKind::MethodCall { recv, name, args, instance } => {
            if let Some(instance) = instance {
                for ty in &mut instance.types {
                    shift_ann(ty, offset);
                }
                for c in &mut instance.consts {
                    sh(&mut c.span, offset);
                }
            }
            shift_expr(recv, offset);
            sh(&mut name.span, offset);
            for a in args {
                shift_arg(a, offset);
            }
        }
        ExprKind::Field { base, name } => {
            shift_expr(base, offset);
            sh(&mut name.span, offset);
        }
        ExprKind::CtorNamed { ty, fields, .. } => {
            sh(&mut ty.span, offset);
            for f in fields {
                sh(&mut f.name.span, offset);
                shift_expr(&mut f.value, offset);
                sh(&mut f.span, offset);
            }
        }
        ExprKind::GenericType { name, args } => {
            sh(&mut name.span, offset);
            for a in args {
                shift_ann(a, offset);
            }
        }
        ExprKind::HashExpr { expr } => shift_expr(expr, offset),
        ExprKind::Closure { params, result, body, .. } => {
            if let Some(result) = result {
                shift_ann(result, offset);
            }
            for p in params {
                sh(&mut p.name.span, offset);
                shift_ann(&mut p.ty, offset);
                sh(&mut p.span, offset);
            }
            match body.as_mut() {
                ClosureBody::Expr(e) => shift_expr(e, offset),
                ClosureBody::Block(b) => shift_block(b, offset),
            }
        }
        // PLAN-964: object literal fields shift; nil is a leaf; text
        // display shifts its operand.
        ExprKind::ObjectLit { fields } => {
            for f in fields {
                sh(&mut f.span, offset);
                shift_expr(&mut f.value, offset);
            }
        }
        ExprKind::NilLit => {}
        ExprKind::TextDisplay(inner) | ExprKind::Propagate { inner } => shift_expr(inner, offset),
        ExprKind::UnwrapOr { inner, fallback } => {
            shift_expr(inner, offset);
            shift_expr(fallback, offset);
        }
        ExprKind::IsExpr { scrutinee, arms } => {
            shift_expr(scrutinee, offset);
            for a in arms {
                if let MatchPattern::Variant { qual, name, bindings } = &mut a.pat {
                    if let Some(q) = qual {
                        sh(&mut q.span, offset);
                    }
                    sh(&mut name.span, offset);
                    for b in bindings {
                        sh(&mut b.span, offset);
                    }
                }
                match &mut a.body {
                    AggArmBody::Block(b) => shift_block(b, offset),
                    AggArmBody::Expr(e) => shift_expr(e, offset),
                }
                sh(&mut a.span, offset);
            }
        }
    }
}

/// 体改写器：局部/导入/类型/模块可见集决定名字解析；全局读写改写为
/// `module.global.get/set:<sym>` 调用形态。语句走显式帧，表达式递归带
/// 显式深度预算（具名 `source.resource`）。
struct Walker<'a> {
    key: &'a str,
    entry: &'a str,
    units: &'a BTreeMap<String, PackageSyntax>,
    decls: &'a BTreeMap<String, UnitDecls>,
    binds: &'a BTreeMap<String, BoundImport>,
    all_binds: &'a BTreeMap<String, BTreeMap<String, BoundImport>>,
    globals: &'a BTreeMap<String, GlobalDecl>,
    /// 当前改写项的符号（fn / `type.method` / 全局伪 owner）。
    current_owner: String,
    refs: &'a mut BTreeMap<String, BTreeSet<String>>,
    global_reads: &'a mut BTreeMap<String, BTreeSet<String>>,
    styles: &'a BTreeMap<String, String>,
    work: usize,
    depth: usize,
    /// 合成 `let __setN` 名计数（每模块单调）。
    set_counter: usize,
    /// PLAN-963（V-G06）：当前正在改写的记录模板的类型参数名——只有这些裸
    /// ident 在模板成员里投影为 `TyVar` 并被允许通过绑定层。
    tyvars: BTreeSet<String>,
    /// PLAN-946（T-02）：aggregates 面——集合族语句（for-in/is）、`?T` 可选
    /// 类型位与 `List<T>` 接收原子按 962 域放行（plain/ct 面保持具名拒绝）。
    aggregates: bool,
    /// PLAN-972（T-02）：装配 aggregates 面（packages-aggregates-ct）——闭包
    /// 类型注解（参数/结果位）与闭包字面量按 972 域放行（其余面保持
    /// PLAN-964 的具名拒绝）。
    asm_lane: bool,
    auto_language: bool,
    generated_world: bool,
    age: bool,
    /// PLAN-1150：嵌入方请求了 `shell.host/1`——Shell 宿主内建（`system`、
    /// `exit` 等裸名）才在包体透传给 resolver；关闭时沿用绑定层自己的
    /// `unknown function` 拒绝（目录存在之前的行为）。
    shell_host: bool,
    foreign: Option<&'a ace_foreign_contract::manual::AdmittedForeign>,
}

const WALK_WORK_BUDGET: usize = 1 << 22;
const WALK_DEPTH_BUDGET: usize = 2_000;

impl<'a> Walker<'a> {
    fn pkg(&self) -> &'a str {
        split_key(self.key).0
    }
    fn module(&self) -> &'a str {
        split_key(self.key).1
    }
    fn my_decls(&self) -> &'a UnitDecls {
        &self.decls[self.key]
    }

    /// Calls projected from an imported Store belong to that Store's module,
    /// even if the consumer happens to declare a function of the same name.
    /// A transitive import may share an anchor. Never guess its lexical owner.
    fn store_helper(&self, callee: &Ident) -> Result<Option<String>, PackageDiagnostic> {
        if !self.age {
            return Ok(None);
        }
        let anchor = (callee.span.start, callee.span.end);
        let Some(owners) = self.units[self.key].age_store_owners.get(&anchor) else {
            return Ok(None);
        };
        let Some(owner) = owners.iter().find(|key| {
            self.decls.get(*key).is_some_and(|unit| unit.fns.contains_key(&callee.name))
        }) else {
            return Ok(None);
        };
        if owners.len() != 1 {
            return Err(fail(
                self.key,
                "source.age.store-import",
                format!("ambiguous Store origin for helper `{}`", callee.name),
                callee.span,
            ));
        }
        let (package, module) = split_key(owner);
        Ok(Some(fn_symbol(package, module, &callee.name, self.entry)))
    }

    fn budget(&mut self, span: Span) -> Result<(), PackageDiagnostic> {
        self.work += 1;
        if self.work > WALK_WORK_BUDGET || self.depth > WALK_DEPTH_BUDGET {
            return Err(fail(
                self.key,
                "source.resource",
                "module binding work budget",
                span,
            ));
        }
        Ok(())
    }
    fn record_call(&mut self, target: &str) {
        self.refs
            .entry(self.current_owner.clone())
            .or_default()
            .insert(target.to_string());
    }
    fn record_read(&mut self, sym: &str) {
        self.global_reads
            .entry(self.current_owner.clone())
            .or_default()
            .insert(sym.to_string());
    }

    /// 同包裸模块名 -> 模块键（跨包形以 `pkg.mod` 两段在调用处识别）。
    fn same_package_module(&self, name: &str) -> Option<String> {
        let k = unit_key(self.pkg(), name);
        self.units.contains_key(&k).then_some(k)
    }
    fn is_package_name(&self, name: &str) -> bool {
        self.units.keys().any(|k| split_key(k).0 == name)
    }

    fn walk_fn(&mut self, f: &mut FnItem) -> Result<(), PackageDiagnostic> {
        self.refs.entry(self.current_owner.clone()).or_default();
        self.global_reads
            .entry(self.current_owner.clone())
            .or_default();
        let enclosing_tyvars = self.tyvars.clone();
        self.tyvars.extend(f.type_params.iter().filter_map(|p| {
            (p.kind == TypeParamKind::Type).then(|| p.name.name.clone())
        }));
        if self.generated_world && matches!(f.ret.kind, TypeRef::Inferred) {
            f.ret.kind = TypeRef::Builtin(TypeWord::Void);
            normalize_generated_void_returns(&mut f.body);
        }
        self.walk_ann(&mut f.ret)?;
        for p in &mut f.params {
            self.walk_ann(&mut p.ty)?;
        }
        let mut locals: BTreeSet<String> = f.params.iter().map(|p| p.name.name.clone()).collect();
        locals.extend(f.type_params.iter().filter_map(|p| {
            (p.kind == TypeParamKind::Const).then(|| p.name.name.clone())
        }));
        if f.receiver.is_instance() {
            locals.insert("self".into());
        }
        let result = self.walk_block(&mut f.body, locals);
        self.tyvars = enclosing_tyvars;
        result
    }

    fn walk_ann(&mut self, ann: &mut TypeAnn) -> Result<(), PackageDiagnostic> {
        match &mut ann.kind {
            // PLAN-1080：Inferred 无嵌套名（Auto 单文件面不走包绑定）。
            TypeRef::Inferred => Ok(()),
            // PLAN-962：tuple 类型界递归。
            TypeRef::Tuple(args) => {
                for a in args {
                    self.walk_ann(a)?;
                }
                Ok(())
            }
            TypeRef::Builtin(_) => Ok(()),
            TypeRef::Record(name) => {
                let mangled = self.type_name(name)?;
                name.name = mangled;
                Ok(())
            }
            // PLAN-963（V-G06）：记录模板成员里的类型变量只在声明自己的模板内
            // 合法；实例化（替换 + 去模板）由扁平程序的单态化完成。裸模块里
            // 未声明的 `T` 仍具名拒，不当未知类型静默放过。
            TypeRef::TyVar(name) => {
                if self.tyvars.contains(&name.name) {
                    Ok(())
                } else {
                    Err(fail(
                        self.key,
                        "source.module-templates",
                        format!(
                            "type variable `{}` is not declared by the enclosing template",
                            name.name
                        ),
                        ann.span,
                    ))
                }
            }
            // PLAN-963（V-G06）：泛型类型应用 `Point<int>`——基名按符号 mangle，
            // 实参递归 mangle；实例化在扁平程序级单态化里完成（跨模块共享身份）。
            TypeRef::Generic { name, args } => {
                let mangled = self.type_name(name)?;
                name.name = mangled;
                for a in args.iter_mut() {
                    self.walk_ann(a)?;
                }
                Ok(())
            }
            // PLAN-946（T-02）：aggregates 面按 962 域放行 `?T`（Option）类型
            // 位；函数/Result!/Stream 类型仍属后续包（plain/ct 面具名拒）。
            TypeRef::Optional(inner) if self.aggregates || self.age => {
                self.walk_ann(inner)?;
                Ok(())
            }
            // PLAN-972（T-02）：装配 aggregates 面放行函数类型注解
            // `fn(T..) -> R`（HOF 公共算法的参数/结果位）；其余面保持
            // PLAN-964 的具名拒绝。
            TypeRef::Function { params, result } if self.asm_lane => {
                for p in params.iter_mut() {
                    self.walk_ann(p)?;
                }
                self.walk_ann(result)?;
                Ok(())
            }
            TypeRef::Stream(inner) if self.auto_language => self.walk_ann(inner),
            TypeRef::FixedArr { elem, .. } => self.walk_ann(elem),
            TypeRef::Optional(_)
            | TypeRef::ResultBang(_)
            | TypeRef::Stream(_)
            | TypeRef::Function { .. } => Err(fail(
                self.key,
                "source.module-surface",
                "optional/function types belong to later packages (PLAN-962..965)",
                ann.span,
            )),
        }
    }

    /// 类型名解析：本模块类型 > 导入类型。
    fn type_name(&self, name: &Ident) -> Result<String, PackageDiagnostic> {
        // PLAN-946（T-02）：aggregates 面的内建参数化名义类型（`List`/
        // `Result`，PLAN-928 域）不是模块符号——保持原名交 resolver（其
        // 域校验在后；plain/ct 面仍不可达，Generic 在 walk 层已具名拒）。
        if (self.aggregates && matches!(name.name.as_str(), "List" | "Result"))
            || (self.auto_language && name.name == "Iter")
        {
            return Ok(name.name.clone());
        }
        if self.age
            && (name.name == "List"
                || name.name == "Val"
                || name.name == crate::source::resolve::INFERRED_OBJECT_TYPE)
        {
            return Ok(name.name.clone());
        }
        // PLAN-1134（T-02）：AGE 两面的 `~T` 投影成 `Future<T>` 文档类型；答案
        // 不是模块符号（resolver 按内置名义类型定型），保持原名。
        if self.age && name.name == "Future" {
            return Ok(name.name.clone());
        }
        // PLAN-1188（T-06）：`mod.Type` / `dir.mod.Type` 模块限定类型名
        // （仅 auto_language 面；覆盖类型注解、`List<mod.Type>`、`?mod.Type`
        // 与 `mod.Enum.Arm` 模式限定符）。
        if self.auto_language || (self.age && name.name.starts_with("math3d.")) {
            if let Some((mod_part, type_part)) = name.name.rsplit_once('.') {
                let segs: Vec<&str> = mod_part.split('.').collect();
                if let Some(target_key) = self.resolve_module_segments(&segs, name.span)? {
                    return self.cross_type(&target_key, type_part, name.span);
                }
                return Err(fail(
                    self.key,
                    "source.module-symbol",
                    format!("unknown module `{mod_part}` for type `{}`", name.name),
                    name.span,
                ));
            }
        }
        if self.my_decls().types.contains_key(&name.name)
            || self.my_decls().specs.contains_key(&name.name)
        {
            return Ok(type_symbol(self.pkg(), self.module(), &name.name));
        }
        // PLAN-981：AGE typed 端口是内建领域类型——不是模块符号，保持原名交
        // resolver（与上面 aggregates 的内建名义类型同一处理）。
        if crate::source::age_resources::is_port_type(&name.name)
            || matches!(
                name.name.as_str(),
                crate::source::sched_desugar::ACTOR_PAYLOAD_TYPE
                    | crate::source::resolve::INFERRED_OBJECT_TYPE
                    | "dynamic"
            )
        {
            return Ok(name.name.clone());
        }
        if let Some(b) = self.binds.get(&name.name) {
            return if b.is_type {
                Ok(b.symbol.clone())
            } else {
                Err(fail(
                    self.key,
                    "source.module-symbol",
                    format!("`{}` is not a type", name.name),
                    name.span,
                ))
            };
        }
        // PLAN-1131 (r2): the legacy standard-library container names are
        // builtin nominal types on the ordinary language face too — not
        // module symbols. The name reaches the resolver, which binds it to
        // the grafted migration record; a type a module declares or imports
        // under the same name resolved above and keeps winning.
        if self.auto_language && crate::source::adapter::is_migration_type_name(&name.name) {
            return Ok(name.name.clone());
        }
        if !self.auto_language {
            // PLAN-111: a unit may name a record it does not import (023's
            // Store declares `var me User` while importing only backend
            // functions). One public declaration of that name in the package
            // binds it; a second one leaves the name unresolved.
            let owners = self
                .decls
                .iter()
                .filter(|(owner, declarations)| {
                    declarations.types.contains_key(&name.name)
                        && self.units.get(*owner).is_some_and(|unit| unit.exports.contains(&name.name))
                })
                .map(|(owner, _)| owner.clone())
                .collect::<Vec<_>>();
            if let [owner] = owners.as_slice() {
                let (package, module) = split_key(owner);
                return Ok(type_symbol(package, module, &name.name));
            }
            // PLAN-1190（treeview/filetree 真语料 `flatten_tree(...) -> List<TreeRow>`）：
            // 仅当包内没有同名的 pub 声明（不覆盖 PLAN-111 的多 pub 歧义拒绝）且
            // 直接导入的模块导出函数返回该模块内部记录型时，按该直接导入模块
            // 绑定唯一记录符号（避免误报 `unknown type TreeRow`）。
            if owners.is_empty() {
                let imported_stems: BTreeSet<String> = self
                    .units
                    .get(self.key)
                    .into_iter()
                    .flat_map(|unit| unit.imports.iter())
                    .filter_map(|imp| {
                        let mod_parts = imp.path.get(..imp.path.len().saturating_sub(1))?;
                        if mod_parts.is_empty() {
                            None
                        } else {
                            Some(mod_parts.join("."))
                        }
                    })
                    .collect();
                let imported_owners = self
                    .decls
                    .iter()
                    .filter(|(owner, declarations)| {
                        if !declarations.types.contains_key(&name.name) {
                            return false;
                        }
                        let (pkg, module) = split_key(owner);
                        imported_stems.contains(module)
                            || imported_stems.contains(&format!("{pkg}.{module}"))
                    })
                    .map(|(owner, _)| owner.clone())
                    .collect::<Vec<_>>();
                if let [owner] = imported_owners.as_slice() {
                    let (package, module) = split_key(owner);
                    return Ok(type_symbol(package, module, &name.name));
                }
                let same_pkg_owners: Vec<_> = imported_owners
                    .iter()
                    .filter(|owner| split_key(owner).0 == self.pkg())
                    .cloned()
                    .collect();
                if let [owner] = same_pkg_owners.as_slice() {
                    let (package, module) = split_key(owner);
                    return Ok(type_symbol(package, module, &name.name));
                }
            }
        }
        if name.name == "Map" {
            return Ok(name.name.clone());
        }
        // PLAN-1347: `Slice<T>` is the builtin read-only slice parameter
        // type on the ordinary language face — not a module symbol. The
        // name reaches the resolver, which owns its rules.
        if self.auto_language && name.name == "Slice" {
            return Ok(name.name.clone());
        }
        Err(fail(
            self.key,
            "source.module-symbol",
            format!("unknown type `{}`", name.name),
            name.span,
        ))
    }
    fn is_type_name(&self, name: &str) -> bool {
        self.my_decls().types.contains_key(name)
            || self.my_decls().specs.contains_key(name)
            || self.binds.get(name).is_some_and(|b| b.is_type)
            // PLAN-981：AGE typed 端口（`Material2D`/`Mesh2D`）是内建领域类型，
            // 既非本模块声明也非导入；按内建类型词同等待遇。
            || crate::source::age_resources::is_port_type(name)
            || matches!(
                name,
                crate::source::sched_desugar::ACTOR_PAYLOAD_TYPE
                    | crate::source::resolve::INFERRED_OBJECT_TYPE
                    | "dynamic"
                    | "Map"
            )
    }
    /// 裸全局名 -> 全局符号（本模块 const/store，或导入常量）。
    fn global_of(&self, name: &str) -> Option<String> {
        let d = self.my_decls();
        if d.consts.contains_key(name) || d.stores.contains_key(name) {
            return Some(global_symbol(self.pkg(), self.module(), name));
        }
        self.binds
            .get(name)
            .filter(|b| b.is_const)
            .map(|b| b.symbol.clone())
    }

    fn generated_list_store(&self, base: &Ident, locals: &BTreeSet<String>) -> Option<String> {
        if !self.generated_world || locals.contains(&base.name) {
            return None;
        }
        let symbol = self.global_of(&base.name)?;
        let declaration = self.globals.get(&symbol)?;
        let is_list = matches!(&declaration.ty.kind, TypeRef::Generic { name, .. } if name.name == "List")
            || declaration
                .init
                .as_ref()
                .is_some_and(|init| matches!(init.kind, ExprKind::ArrayLit(_)));
        (declaration.mutable && is_list).then_some(symbol)
    }

    fn generated_list_update(
        &mut self,
        symbol: String,
        name_span: Span,
        span: Span,
        operation: impl FnOnce(Ident) -> Stmt,
    ) -> Stmt {
        self.record_read(&symbol);
        self.set_counter += 1;
        // The block keeps the temporary list and its checked write local
        // to the assignment. Colon names cannot collide with source names.
        let local = Ident {
            name: format!("generated:list:{}", self.set_counter),
            span: name_span,
        };
        let write = Ident {
            name: format!("generated:write:{}", self.set_counter),
            span: name_span,
        };
        let call = |prefix: &str, args| Expr {
            kind: ExprKind::Call {
                callee: Ident {
                    name: format!("{prefix}{symbol}"),
                    span: name_span,
                },
                args,
            },
            span,
        };
        Stmt::If {
            cond: Expr {
                kind: ExprKind::BoolLit(true),
                span,
            },
            then: Block {
                stmts: vec![
                    Stmt::Let {
                        kw: name_span,
                        name: local.clone(),
                        ann: None,
                        mutable: true,
                        value: call(GLOBAL_GET_PREFIX, Vec::new()),
                        span,
                    },
                    operation(local.clone()),
                    Stmt::Let {
                        kw: name_span,
                        name: write,
                        ann: None,
                        mutable: false,
                        value: call(
                            GLOBAL_SET_PREFIX,
                            vec![Arg::Pos(Expr {
                                kind: ExprKind::Var(local),
                                span,
                            })],
                        ),
                        span,
                    },
                ],
                span,
            },
            els: None,
            span,
        }
    }

    fn bind_generated_row_assignment(
        &self,
        symbol: &str,
        value: &mut Expr,
        locals: &BTreeSet<String>,
    ) {
        let Some(global) = self.globals.get(symbol) else {
            return;
        };
        let TypeRef::Generic { name, args } = &global.ty.kind else {
            return;
        };
        let [row] = args.as_slice() else {
            return;
        };
        if name.name != "List"
            || !matches!(&row.kind, TypeRef::Generic { name, .. } if name.name == "List")
        {
            return;
        }
        type_empty_list(value, row);
        if matches!(&value.kind, ExprKind::Var(ident) if locals.contains(&ident.name)) {
            let span = value.span;
            value.kind = ExprKind::MethodCall {
                recv: Box::new(value.clone()),
                name: Ident {
                    name: "move".into(),
                    span,
                },
                args: Vec::new(),
                instance: None,
            };
        }
    }

    fn generated_list_push(
        &mut self,
        value: &mut Expr,
        span: Span,
        locals: &BTreeSet<String>,
    ) -> Result<Option<Stmt>, PackageDiagnostic> {
        let ExprKind::MethodCall {
            recv,
            name,
            args,
            instance: None,
        } = &mut value.kind
        else {
            return Ok(None);
        };
        let ExprKind::Var(base) = &recv.kind else {
            return Ok(None);
        };
        if name.name != "push" {
            return Ok(None);
        }
        let Some(symbol) = self.generated_list_store(base, locals) else {
            return Ok(None);
        };
        let receiver_span = base.span;
        self.walk_args(args, locals)?;
        let name = name.clone();
        let args = std::mem::take(args);
        Ok(Some(self.generated_list_update(
            symbol,
            receiver_span,
            span,
            |local| Stmt::ExprStmt {
                value: Expr {
                    kind: ExprKind::MethodCall {
                        recv: Box::new(Expr {
                            kind: ExprKind::Var(local),
                            span: receiver_span,
                        }),
                        name,
                        args,
                        instance: None,
                    },
                    span,
                },
                span,
            },
        )))
    }

    fn walk_block(
        &mut self,
        b: &mut Block,
        locals: BTreeSet<String>,
    ) -> Result<(), PackageDiagnostic> {
        // 显式帧（块与其后续语句共享扩展后的局部集）。
        struct Frame<'b> {
            stmts: &'b mut [Stmt],
            locals: BTreeSet<String>,
        }
        let mut stack: Vec<Frame> = vec![Frame {
            stmts: b.stmts.as_mut_slice(),
            locals,
        }];
        while let Some(frame) = stack.pop() {
            let Frame { stmts, locals } = frame;
            let Some((s, rest)) = stmts.split_first_mut() else {
                continue;
            };
            self.budget(stmt_span(s))?;
            let mut next_locals = locals.clone();
            match s {
                // PLAN-962：索引赋值走读（base 是既有局部）。
                Stmt::IndexAssign(ia) => {
                    let store = self.generated_list_store(&ia.base, &locals);
                    if let Some(symbol) = &store {
                        self.bind_generated_row_assignment(symbol, &mut ia.value, &locals);
                    }
                    self.walk_expr(&mut ia.index, &locals)?;
                    self.walk_expr(&mut ia.value, &locals)?;
                    if let Some(symbol) = store {
                        *s = self.generated_list_update(
                            symbol,
                            ia.base.span,
                            ia.span,
                            |local| Stmt::IndexAssign(IndexAssign {
                                base: local,
                                index: ia.index.clone(),
                                value: ia.value.clone(),
                                span: ia.span,
                            }),
                        );
                    }
                }
                // PLAN-1082：place 链赋值走读（base 是既有局部）。
                Stmt::PlaceAssign(pa) => {
                    let store = self.generated_list_store(&pa.base, &locals);
                    if let (Some(symbol), PlaceOp::Set, [PlaceStep::Index(_)]) =
                        (&store, pa.op, pa.steps.as_slice())
                    {
                        self.bind_generated_row_assignment(symbol, &mut pa.value, &locals);
                    }
                    for st in &mut pa.steps {
                        if let PlaceStep::Index(ix) = st {
                            self.walk_expr(ix, &locals)?;
                        }
                    }
                    self.walk_expr(&mut pa.value, &locals)?;
                    if let (PlaceOp::Set, [PlaceStep::Index(index)]) = (pa.op, pa.steps.as_slice()) {
                        if let Some(symbol) = store {
                            *s = self.generated_list_update(
                                symbol,
                                pa.base.span,
                                pa.span,
                                |local| Stmt::IndexAssign(IndexAssign {
                                    base: local,
                                    index: index.clone(),
                                    value: pa.value.clone(),
                                    span: pa.span,
                                }),
                            );
                        }
                    }
                }
                // PLAN-1081：嵌套 fn 项是独立函数单元（Auto 面专用；包
                // 面不可达），本包走读不进入其内部。
                Stmt::NestedFn { .. } => {}
                // PLAN-962：tuple 解构走读（新绑定名入后续局部集）。
                Stmt::LetDestruct { names, value, .. } => {
                    self.walk_expr(value, &locals)?;
                    for n in names {
                        next_locals.insert(n.name.clone());
                    }
                }
                // PLAN-962 (T-08)：hold——体内走读（绑定名块内可见；体由
                // 外层帧栈继续走读，别名在此仅记账）。
                // PLAN-966（T-02）：语句级 CT 必须在装配期折叠（本走读之前）；
                // 残留在绑定阶段即实现错误——具名拒，不静默忽略。
                Stmt::HashIf { span, .. }
                | Stmt::HashFor { span, .. }
                | Stmt::HashIs { span, .. } => {
                    return Err(fail(
                        self.key,
                        "source.cte.unfolded",
                        "a compile-time statement reached module binding without being folded",
                        *span,
                    ));
                }
                Stmt::Hold { bind, .. } => {
                    next_locals.insert(bind.name.clone());
                }
                Stmt::Let {
                    name, ann, value, ..
                } => {
                    if let Some(a) = ann {
                        self.walk_ann(a)?;
                    }
                    self.walk_expr(value, &locals)?;
                    next_locals.insert(name.name.clone());
                }
                Stmt::VarUninit { name, ann, .. } => {
                    self.walk_ann(ann)?;
                    next_locals.insert(name.name.clone());
                }
                Stmt::Assign {
                    target,
                    value,
                    span,
                } => {
                    if !locals.contains(&target.base.name) {
                        if let Some(sym) = self.global_of(&target.base.name) {
                            if !target.path.is_empty() {
                                return Err(fail(
                                    self.key,
                                    "source.module-store-path",
                                    "path assignment to a module store is not part of the packages surface",
                                    target.base.span,
                                ));
                            }
                            if !self.globals.get(&sym).is_some_and(|g| g.mutable) {
                                return Err(fail(
                                    self.key,
                                    "source.module-const-assign",
                                    format!("cannot assign to constant `{}`", target.base.name),
                                    target.base.span,
                                ));
                            }
                            let mut v = std::mem::replace(
                                value,
                                Expr {
                                    kind: ExprKind::IntLit(0),
                                    span: *span,
                                },
                            );
                            if self.generated_world {
                                if let Some(global) = self.globals.get(&sym) {
                                    type_empty_list(&mut v, &global.ty);
                                }
                            }
                            self.walk_expr(&mut v, &locals)?;
                            let span = *span;
                            let name_span = target.base.span;
                            // 存储写绑定为合成 let（set 产 0）：所有域都有 let 语句形，
                            // 不依赖 effect-statement 形式。
                            self.set_counter += 1;
                            *s = Stmt::Let {
                                kw: name_span,
                                name: Ident {
                                    name: format!("__set{}", self.set_counter),
                                    span: name_span,
                                },
                                ann: None,
                                mutable: false,
                                value: Expr {
                                    kind: ExprKind::Call {
                                        callee: Ident {
                                            name: format!("{GLOBAL_SET_PREFIX}{sym}"),
                                            span: name_span,
                                        },
                                        args: vec![Arg::Pos(v)],
                                    },
                                    span,
                                },
                                span,
                            };
                            stack.push(Frame {
                                stmts: rest,
                                locals: next_locals,
                            });
                            continue;
                        }
                        // 非局部、非全局：保留给 resolver（其未知名诊断）。
                    }
                    self.walk_expr(value, &locals)?;
                }
                Stmt::ExprStmt { value, span } => {
                    if let Some(push) = self.generated_list_push(value, *span, &locals)? {
                        *s = push;
                    } else {
                        self.walk_expr(value, &locals)?;
                    }
                }
                Stmt::Return { value, .. } => {
                    self.walk_expr(value, &locals)?;
                }
                Stmt::If {
                    cond, then, els, ..
                } => {
                    if self.generated_world {
                        if let ExprKind::IntLit(value @ (0 | 1)) = cond.kind {
                            cond.kind = ExprKind::BoolLit(value == 1);
                        }
                    }
                    self.walk_expr(cond, &locals)?;
                    stack.push(Frame {
                        stmts: rest,
                        locals: next_locals,
                    });
                    if let Some(e) = els {
                        stack.push(Frame {
                            stmts: e.stmts.as_mut_slice(),
                            locals: locals.clone(),
                        });
                    }
                    stack.push(Frame {
                        stmts: then.stmts.as_mut_slice(),
                        locals,
                    });
                    continue;
                }
                Stmt::While { cond, body, .. } => {
                    self.walk_expr(cond, &locals)?;
                    stack.push(Frame {
                        stmts: rest,
                        locals: next_locals,
                    });
                    stack.push(Frame {
                        stmts: body.stmts.as_mut_slice(),
                        locals,
                    });
                    continue;
                }
                Stmt::Loop { body, .. } => {
                    stack.push(Frame {
                        stmts: rest,
                        locals: next_locals,
                    });
                    stack.push(Frame {
                        stmts: body.stmts.as_mut_slice(),
                        locals,
                    });
                    continue;
                }
                Stmt::Break { .. } | Stmt::Continue { .. } => {}
                // PLAN-946（T-02）：aggregates 面按 962 域放行 `is`/`for in`
                // （臂负载/迭代变量是臂体/循环体的新局部； scrutinee/iter
                // 按表达式走引用记录）。plain/ct 面保持 962 具名拒绝。
                Stmt::IsMatch { arms, span, .. } if self.aggregates => {
                    stack.push(Frame {
                        stmts: rest,
                        locals: next_locals,
                    });
                    for arm in arms.iter_mut() {
                        let mut arm_locals = locals.clone();
                        if let Some(b) = &arm.binding {
                            arm_locals.insert(b.name.clone());
                        }
                        stack.push(Frame {
                            stmts: arm.body.stmts.as_mut_slice(),
                            locals: arm_locals,
                        });
                    }
                    continue;
                }
                Stmt::ForIn {
                    var, iter, body, ..
                } if self.aggregates || self.age => {
                    self.walk_expr(iter, &locals)?;
                    stack.push(Frame {
                        stmts: rest,
                        locals: next_locals,
                    });
                    let mut loop_locals = locals;
                    loop_locals.insert(var.name.clone());
                    stack.push(Frame {
                        stmts: body.stmts.as_mut_slice(),
                        locals: loop_locals,
                    });
                    continue;
                }
                Stmt::Try {
                    body,
                    catch,
                    finally,
                    ..
                } if self.auto_language || self.age => {
                    stack.push(Frame {
                        stmts: rest,
                        locals: next_locals.clone(),
                    });
                    if let Some(finally) = finally {
                        stack.push(Frame {
                            stmts: &mut finally.stmts,
                            locals: next_locals.clone(),
                        });
                    }
                    if let Some(catch) = catch {
                        let mut locals = next_locals.clone();
                        if let Some(bind) = &catch.bind {
                            locals.insert(bind.name.clone());
                        }
                        stack.push(Frame {
                            stmts: &mut catch.body.stmts,
                            locals,
                        });
                    }
                    stack.push(Frame {
                        stmts: &mut body.stmts,
                        locals: next_locals,
                    });
                    continue;
                }
                Stmt::Yield { value, .. } if self.auto_language => {
                    self.walk_expr(value, &locals)?;
                }
                Stmt::With {
                    expr, bind, body, ..
                } if self.auto_language => {
                    self.walk_expr(expr, &locals)?;
                    let mut with_locals = next_locals.clone();
                    if let Some(b) = bind {
                        with_locals.insert(b.name.clone());
                    }
                    stack.push(Frame {
                        stmts: rest,
                        locals: with_locals.clone(),
                    });
                    stack.push(Frame {
                        stmts: &mut body.stmts,
                        locals: with_locals,
                    });
                    continue;
                }
                Stmt::AggIsMatch {
                    scrutinee, arms, ..
                } if self.auto_language => {
                    self.walk_expr(scrutinee, &locals)?;
                    for arm in arms {
                        let arm_locals = self.walk_match_pattern(&mut arm.pat, &locals)?;
                        if let Some(guard) = &mut arm.guard {
                            self.walk_expr(guard, &arm_locals)?;
                        }
                        match &mut arm.body {
                            AggArmBody::Expr(value) => self.walk_expr(value, &arm_locals)?,
                            AggArmBody::Block(block) => self.walk_block(block, arm_locals)?,
                        }
                    }
                }
                Stmt::IsMatch { span, .. }
                | Stmt::ForIn { span, .. }
                | Stmt::AggIsMatch { span, .. }
                | Stmt::Try { span, .. }
                | Stmt::Yield { span, .. }
                | Stmt::With { span, .. } => {
                    return Err(fail(
                        self.key,
                        "source.module-surface",
                        "`is`/`for in`/`try`/`yield` belong to the collections/aggregates surface",
                        *span,
                    ))
                }
            }
            stack.push(Frame {
                stmts: rest,
                locals: next_locals,
            });
        }
        Ok(())
    }

    fn walk_arg(
        &mut self,
        a: &mut Arg,
        locals: &BTreeSet<String>,
    ) -> Result<(), PackageDiagnostic> {
        match a {
            Arg::Pos(v) | Arg::MovePos(v) | Arg::Named { value: v, .. } => {
                self.walk_expr(v, locals)
            }
        }
    }
    fn walk_args(
        &mut self,
        args: &mut [Arg],
        locals: &BTreeSet<String>,
    ) -> Result<(), PackageDiagnostic> {
        for a in args {
            self.walk_arg(a, locals)?;
        }
        Ok(())
    }

    fn walk_expr(
        &mut self,
        e: &mut Expr,
        locals: &BTreeSet<String>,
    ) -> Result<(), PackageDiagnostic> {
        self.depth += 1;
        self.budget(e.span)?;
        let r = self.walk_expr_inner(e, locals);
        self.depth -= 1;
        r
    }

    fn walk_expr_inner(
        &mut self,
        e: &mut Expr,
        locals: &BTreeSet<String>,
    ) -> Result<(), PackageDiagnostic> {
        let span = e.span;
        match &mut e.kind {
            // PLAN-968：await/go 递归走读。
            ExprKind::Await(inner) | ExprKind::Go(inner) => self.walk_expr_inner(inner, locals),
            // PLAN-117（U05 029 真语料）：if 表达式各段递归走读。
            ExprKind::If {
                cond,
                then,
                else_chain,
                els,
                ..
            } => {
                self.walk_expr_inner(cond, locals)?;
                self.walk_expr_inner(then, locals)?;
                for (c, t) in else_chain {
                    self.walk_expr_inner(c, locals)?;
                    self.walk_expr_inner(t, locals)?;
                }
                if let Some(e) = els {
                    self.walk_expr_inner(e, locals)?;
                }
                Ok(())
            }
            // PLAN-962：范围界递归走读。
            ExprKind::Range { start, end, .. } => {
                self.walk_expr_inner(start, locals)?;
                self.walk_expr_inner(end, locals)
            }
            ExprKind::ArrayConditionalElem { cond, value } => {
                self.walk_expr_inner(cond, locals)?;
                self.walk_expr_inner(value, locals)
            }
            // PLAN-962：数组字面量/索引递归走读。
            ExprKind::ArrayLit(elems) => {
                for e in elems {
                    self.walk_expr_inner(e, locals)?;
                }
                Ok(())
            }
            // PLAN-962：tuple 字面量递归走读。
            ExprKind::TupleLit(elems) => {
                for e in elems {
                    self.walk_expr_inner(e, locals)?;
                }
                Ok(())
            }
            // PLAN-962 (T-08)：grid 单元递归走读。
            ExprKind::GridLit { rows, .. } => {
                for row in rows {
                    for e in row {
                        self.walk_expr_inner(e, locals)?;
                    }
                }
                Ok(())
            }
            ExprKind::Index { base, index } => {
                self.walk_expr_inner(base, locals)?;
                self.walk_expr_inner(index, locals)
            }
            ExprKind::PySlice { base, bounds } => {
                self.walk_expr_inner(base, locals)?;
                for bound in bounds.iter_mut().flatten() {
                    self.walk_expr_inner(bound, locals)?;
                }
                Ok(())
            }
            ExprKind::IntLit(_)
            | ExprKind::BoolLit(_)
            | ExprKind::StrLit(_)
            | ExprKind::CharLit(_)
            | ExprKind::TypeWordArg(_)
            // PLAN-961: a typed literal is a leaf.
            | ExprKind::TypedLit { .. } => Ok(()),
            ExprKind::Var(v) => {
                if locals.contains(&v.name) {
                    return Ok(());
                }
                if let Some(sym) = self.global_of(&v.name) {
                    // Generated view functions carry the same bound style
                    // literals as the authored view tree.
                    if let Some(literal) = self.styles.get(&sym) {
                        e.kind = ExprKind::StrLit(literal.clone());
                        return Ok(());
                    }
                    self.record_read(&sym);
                    let vspan = v.span;
                    e.kind = ExprKind::Call {
                        callee: Ident {
                            name: format!("{GLOBAL_GET_PREFIX}{sym}"),
                            span: vspan,
                        },
                        args: Vec::new(),
                    };
                    return Ok(());
                }
                if self.my_decls().fns.contains_key(&v.name) {
                    if self.auto_language && v.name != "main" {
                        // PLAN-1095 (T-02): the ordinary Auto package face
                        // admits a local free fn item in value position as a
                        // checked FUNCTION VALUE (the same zero-capture
                        // CreateClosure lane as the single-source face,
                        // PLAN-1081 T-02). Rewrite to the module symbol so
                        // the shared resolver keeps the true identity; other
                        // faces keep the frozen PLAN-964 rejection.
                        let sym = fn_symbol(self.pkg(), self.module(), &v.name, self.entry);
                        self.record_read(&sym);
                        v.name = sym;
                        return Ok(());
                    }
                    return Err(fail(
                        self.key,
                        "source.module-symbol",
                        format!(
                            "function `{}` is not a value (function values close in PLAN-964)",
                            v.name
                        ),
                        v.span,
                    ));
                }
                if let Some(b) = self.binds.get(&v.name) {
                    if !b.is_type {
                        return Err(fail(
                            self.key,
                            "source.module-symbol",
                            format!("imported function `{}` is not a value", v.name),
                            v.span,
                        ));
                    }
                }
                // PLAN-1188（T-05）：限定变体构造 `Enum.Variant[..]` 的基名是
                // 类型名——enum 项已改名为包符号，基名必须同样 mangle（与上方
                // 方法调用分支的 `Type.static_fn()` 同一处理），否则共享
                // resolver 以 `no local named` 拒绝。局部变量/类型变量不在此列。
                if self.is_type_name(&v.name) && !self.tyvars.contains(&v.name) {
                    v.name = self.type_name(v)?;
                }
                // 类型名作值、未知名：交 resolver 给出其诊断。
                Ok(())
            }
            ExprKind::Call { callee, args } => {
                if !locals.contains(&callee.name) {
                    if let Some(sym) = self.store_helper(callee)? {
                        self.record_call(&sym);
                        callee.name = sym;
                    } else if self.my_decls().fns.contains_key(&callee.name) {
                        let sym = fn_symbol(self.pkg(), self.module(), &callee.name, self.entry);
                        self.record_call(&sym);
                        callee.name = sym;
                    } else if let Some(b) = self.binds.get(&callee.name) {
                        if b.is_module {
                            return Err(fail(
                                self.key,
                                "source.module-symbol",
                                format!(
                                    "`{}` is a module namespace; call its members as `{}.<fn>`",
                                    callee.name, callee.name
                                ),
                                callee.span,
                            ));
                        }
                        if b.is_const {
                            return Err(fail(
                                self.key,
                                "source.module-symbol",
                                format!("constant `{}` is not callable", callee.name),
                                callee.span,
                            ));
                        }
                        if b.is_type && !self.auto_language {
                            return Err(fail(
                                self.key,
                                "source.module-symbol",
                                format!(
                                    "type `{}` is not callable; construct it with `{{ ... }}`",
                                    callee.name
                                ),
                                callee.span,
                            ));
                        }
                        let sym = b.symbol.clone();
                        if !b.is_type {
                            self.record_call(&sym);
                        }
                        callee.name = sym;
                    } else if let Some(symbol) = self.global_of(&callee.name) {
                        if !self.auto_language {
                            return Err(fail(
                                self.key,
                                "source.module-symbol",
                                format!("`{}` is a module global, not a function", callee.name),
                                callee.span,
                            ));
                        }
                        self.record_read(&symbol);
                        let callee = Expr {
                            span: callee.span,
                            kind: ExprKind::Call {
                                callee: Ident {
                                    name: format!("{GLOBAL_GET_PREFIX}{symbol}"),
                                    span: callee.span,
                                },
                                args: Vec::new(),
                            },
                        };
                        self.walk_args(args, locals)?;
                        e.kind = ExprKind::CallValue {
                            callee: Box::new(callee),
                            args: std::mem::take(args),
                        };
                        return Ok(());
                    } else if self.is_type_name(&callee.name) {
                        // 位置构造 `Pair(1, true)`：resolver 路由为 record 构造。
                        let sym = self.type_name(&Ident {
                            name: callee.name.clone(),
                            span: callee.span,
                        })?;
                        callee.name = sym;
                    } else if crate::source::platform_io::is_reserved_name(&callee.name) {
                        // PLAN-1041: 平台保留名（io_write_some_slice 等）在包体里
                        // 原样透传给 resolver（其按 profile/能力绑定为平台内在
                        // 调用）；绑定层不改写符号。
                    } else if crate::source::console::is_reserved_name(&callee.name) {
                        // PLAN-982（Q-982-2 第二步）: console 拼写（print/
                        // eprint/say）在包体原样透传给 resolver（其按 profile
                        // 绑定为 console 内在调用——同 PLAN-1041 平台保留名
                        // 纪律）。
                    } else if crate::source::widget_host_ops::is_bare_callee(&callee.name) {
                        // PLAN-120（T-14）：受检控件内建（`code_editor_*`、
                        // `console_*` 等）在包体原样透传给 resolver；其按老化
                        // profile 与目录绑定为宿主内在调用，绑定层不改写符号。
                    } else if self.shell_host
                        && crate::source::shell_ops::is_bare_callee(&callee.name)
                    {
                        // PLAN-1150：Shell 宿主内建（`system`、`shell_query`
                        // 等）仅在嵌入方请求了 `shell.host/1` 时才在包体原样
                        // 透传给 resolver（脚本自己的同名定义已在上方命中，
                        // 所以这里只剩未定义的裸调用）；resolver 按目录绑定
                        // 为宿主内在调用。能力位关闭时不走此分支：这些名字
                        // 太普通，未定义时仍由绑定层按 `unknown function`
                        // 拒绝。绑定层不改写符号。
                    } else if self.foreign.is_some_and(|f| f.declaration_digest(&callee.name).is_some()) {
                        // PLAN-1247 T-03: opt-in package-level use.rs/use.c foreign callee passes
                        // through unmangled for resolve_aggregates_with_foreign.
                    } else if self.auto_language && matches!(callee.name.as_str(), "mark_a" | "mark_b" | "take" | "__fstr") {
                        // Capability admission remains the shared resolver's job.
                    } else if self.auto_language && matches!(callee.name.as_str(), "assert" | "assert_eq") {
                        // The ordinary resolver binds assertion operands and effects.
                    } else if self.auto_language && crate::source::meta_intrinsic(&callee.name).is_some() {
                        // A metadata selector is a scoped type name; the shared
                        // resolver owns arity, argument kinds and CT admission.
                        if let Some(Arg::Pos(Expr { kind: ExprKind::Var(name), .. })) = args.first_mut() {
                            if !self.tyvars.contains(&name.name) && self.is_type_name(&name.name) {
                                name.name = self.type_name(name)?;
                            }
                        }
                        return Ok(());
                    } else if self.auto_language && matches!(callee.name.as_str(), "fail" | "rethrow") {
                        // The shared resolver owns language-error binding and
                        // checks that rethrow is inside a catch body.
                    } else if self.age && callee.name == "__fstr" {
                        // The AGE formatter also uses the shared resolver.
                    } else if self.aggregates
                        && matches!(callee.name.as_str(), "Some" | "None" | "Ok" | "Err")
                    {
                        // PLAN-946（T-02）：内建变体构造（Option/Result 域，
                        // PLAN-864/962）原样透传给 resolver；绑定层不改写符号
                        //（plain/ct 面不可达——Generic/Optional 已在其 walk 层拒）。
                    } else if callee.name == "__fstr" {
                        // PLAN-105 T-02（U03 真语料 012）：f-string 脱糖生成物
                        // （`f"…"` → `__fstr(…)`）不是包符号——由 resolver 的
                        // builtin 展平器接管；绑定层不改写符号。
                    } else {
                        return Err(fail(
                            self.key,
                            "source.module-symbol",
                            format!("unknown function `{}`", callee.name),
                            callee.span,
                        ));
                    }
                }
                self.walk_args(args, locals)
            }
            ExprKind::CallValue { callee, args } if self.auto_language => {
                self.walk_expr(callee, locals)?;
                self.walk_args(args, locals)
            }
            ExprKind::CallValue { .. } => Err(fail(
                self.key,
                "source.module-surface",
                "indirect calls belong to the closures surface (PLAN-964)",
                span,
            )),
            ExprKind::ConstCall {
                callee,
                types,
                args,
                ..
            } if self.auto_language => {
                for ty in types {
                    self.walk_ann(ty)?;
                }
                // Bind the declaration before instance selection. Unlike an
                // ordinary call, an explicit template call cannot target a local,
                // a constructor, a global or an intrinsic.
                let symbol = if locals.contains(&callee.name) {
                    None
                } else if self.my_decls().fns.contains_key(&callee.name) {
                    Some(fn_symbol(self.pkg(), self.module(), &callee.name, self.entry))
                } else {
                    self.binds.get(&callee.name)
                        .filter(|b| !b.is_module && !b.is_const && !b.is_type)
                        .map(|b| b.symbol.clone())
                };
                let Some(symbol) = symbol else {
                    return Err(fail(self.key, "source.instances-unsupported",
                        format!("`{}` is not a visible function template", callee.name), callee.span));
                };
                self.record_call(&symbol);
                callee.name = symbol;
                self.walk_args(args, locals)
            }
            ExprKind::ConstCall { .. } => Err(fail(
                self.key,
                "source.module-surface",
                "value-argument calls belong to the instances surface (PLAN-963)",
                span,
            )),
            ExprKind::Binary { lhs, rhs, .. } => {
                self.walk_expr(lhs, locals)?;
                self.walk_expr(rhs, locals)
            }
            ExprKind::Unary { operand, .. } => self.walk_expr(operand, locals),
            ExprKind::Method { recv, name, args } => {
                if self.auto_language && name.name == "move" && args.is_empty() {
                    if let ExprKind::Var(id) = &recv.kind {
                        if let Some(symbol) = (!locals.contains(&id.name))
                            .then(|| self.global_of(&id.name))
                            .flatten()
                        {
                            if !self.globals[&symbol].mutable {
                                return Err(fail(self.key, "source.module-const-move",
                                    format!("cannot move out of the module constant `{}`", id.name), span));
                            }
                            self.record_read(&symbol);
                            e.kind = ExprKind::Call {
                                callee: Ident { name: format!("{GLOBAL_TAKE_PREFIX}{symbol}"), span },
                                args: Vec::new(),
                            };
                            return Ok(());
                        }
                    }
                }
                // 文本内建方法：接收者改写、方法名由 resolver 按接收者类型绑定。
                self.walk_expr(recv, locals)?;
                self.walk_args(args, locals)
            }
            ExprKind::MethodCall { recv, name, args, instance } => {
                if let Some(explicit) = instance.as_mut() {
                    for ty in &mut explicit.types {
                        self.walk_ann(ty)?;
                    }
                }
                // `mod.item(..)` / `dir.mod.item(..)` / `pkg.mod.item(..)` -> 裸调用；
                // 类型静态调用 mangle；其余为实例方法。
                if let Some((target_key, head_span)) = self.module_prefix(recv, locals)? {
                    // PLAN-1190 (T-04b): on the AGE package face, `math.round`
                    // binds to the checked pure f64 intrinsic `auto.math.round.v1`
                    // in resolve.rs; the rest of `std::age_math` stays on the
                    // pure-Auto graft.
                    if self.age
                        && target_key == super::stdlib::AGE_MATH_MODULE
                        && name.name == "round"
                        && instance.is_none()
                    {
                        return self.walk_args(args, locals);
                    }
                    if self.auto_language && self.is_cross_type(&target_key, &name.name) {
                        // PLAN-1188（T-06）：`mod.Type(args)` 位置构造。
                        let sym = self.cross_type(&target_key, &name.name, name.span)?;
                        let mut taken = std::mem::take(args);
                        self.walk_args(&mut taken, locals)?;
                        let callee = Ident {
                            name: sym,
                            span: head_span.join(name.span),
                        };
                        e.kind = match instance.take() {
                            Some(explicit) => ExprKind::ConstCall {
                                callee,
                                types: explicit.types,
                                consts: explicit.consts,
                                args: taken,
                            },
                            None => ExprKind::Call { callee, args: taken },
                        };
                        return Ok(());
                    }
                    let sym = self.cross_call(&target_key, &name.name, name.span)?;
                    self.record_call(&sym);
                    let mut taken = std::mem::take(args);
                    self.walk_args(&mut taken, locals)?;
                    let callee = Ident {
                        name: sym,
                        span: head_span.join(name.span),
                    };
                    e.kind = match instance.take() {
                        Some(explicit) => ExprKind::ConstCall {
                            callee,
                            types: explicit.types,
                            consts: explicit.consts,
                            args: taken,
                        },
                        None => ExprKind::Call { callee, args: taken },
                    };
                    return Ok(());
                }
                // PLAN-1188（T-06）：`mod.Type.static_fn(..)` / `mod.Enum.Variant(..)`。
                if self.auto_language {
                    if let ExprKind::Field {
                        base: mod_base,
                        name: ty_ident,
                    } = &recv.kind
                    {
                        if let Some((target_key, head_span)) =
                            self.module_prefix(mod_base, locals)?
                        {
                            if self.is_cross_type(&target_key, &ty_ident.name) {
                                let sym =
                                    self.cross_type(&target_key, &ty_ident.name, ty_ident.span)?;
                                let ty_span = head_span.join(ty_ident.span);
                                **recv = Expr {
                                    span: ty_span,
                                    kind: ExprKind::Var(Ident {
                                        name: sym,
                                        span: ty_span,
                                    }),
                                };
                                return self.walk_args(args, locals);
                            }
                        }
                    }
                }
                if let ExprKind::Var(base) = &mut recv.kind {
                    if !locals.contains(&base.name) && self.is_type_name(&base.name) {
                        let mangled = self.type_name(base)?;
                        base.name = mangled;
                        return self.walk_args(args, locals);
                    }
                }
                self.walk_expr(recv, locals)?;
                self.walk_args(args, locals)
            }
            ExprKind::Field { base, name } => {
                // `mod.CONST` / `dir.mod.CONST` / `pkg.mod.CONST` 常量读取；局部记录字段保留。
                if let Some((target_key, head_span)) = self.module_prefix(base, locals)? {
                    let sym = self.cross_const(&target_key, &name.name, name.span)?;
                    if let Some(literal) = self.styles.get(&sym) {
                        e.kind = ExprKind::StrLit(literal.clone());
                        return Ok(());
                    }
                    self.record_read(&sym);
                    e.kind = ExprKind::Call {
                        callee: Ident {
                            name: format!("{GLOBAL_GET_PREFIX}{sym}"),
                            span: head_span.join(name.span),
                        },
                        args: Vec::new(),
                    };
                    return Ok(());
                }
                // PLAN-1188（T-06）：`mod.Enum.UnitVariant` 无载荷变体构造。
                if self.auto_language {
                    if let ExprKind::Field {
                        base: mod_base,
                        name: ty_ident,
                    } = &base.kind
                    {
                        if let Some((target_key, head_span)) =
                            self.module_prefix(mod_base, locals)?
                        {
                            if self.is_cross_type(&target_key, &ty_ident.name) {
                                let sym =
                                    self.cross_type(&target_key, &ty_ident.name, ty_ident.span)?;
                                let ty_span = head_span.join(ty_ident.span);
                                **base = Expr {
                                    span: ty_span,
                                    kind: ExprKind::Var(Ident {
                                        name: sym,
                                        span: ty_span,
                                    }),
                                };
                                return Ok(());
                            }
                        }
                    }
                }
                self.walk_expr(base, locals)
            }
            ExprKind::CtorNamed {
                ty,
                args,
                fields,
            } => {
                // PLAN-963（V-G06）：显式类型实参构造 `Point<int> { .. }`——
                // 基名按符号 mangle，实参递归 mangle；实例解析（模板登记 +
                // 实例合成 + 换名）由扁平程序级单态化完成。
                let mangled = self.type_name(ty)?;
                ty.name = mangled;
                for a in args.iter_mut() {
                    self.walk_ann(a)?;
                }
                for f in fields {
                    self.walk_expr(&mut f.value, locals)?;
                }
                Ok(())
            }
            ExprKind::MutArg { .. } | ExprKind::ViewArg { .. } => Err(fail(
                self.key,
                "source.module-surface",
                "`.mut` arguments are outside the packages surface (PLAN-962)",
                span,
            )),
            // PLAN-946（T-02）：aggregates 面按 962 域放行 `List<T>.member`
            // 接收原子（基名按符号 mangle，实参递归；plain/ct 面保持具名拒）。
            ExprKind::GenericType { name, args }
                if self.aggregates || (self.age && name.name == "List") =>
            {
                let mangled = self.type_name(name)?;
                name.name = mangled;
                for a in args.iter_mut() {
                    self.walk_ann(a)?;
                }
                Ok(())
            }
            ExprKind::GenericType { .. } => Err(fail(
                self.key,
                "source.module-surface",
                "parameterized types belong to the collections surface (PLAN-962)",
                span,
            )),
            ExprKind::HashExpr { expr } if self.auto_language => self.walk_expr(expr, locals),
            ExprKind::HashExpr { .. } => Err(fail(
                self.key,
                "source.module-surface",
                "compile-time expressions belong to the CT surface (PLAN-966)",
                span,
            )),
            // PLAN-972（T-02）：装配 aggregates 面放行闭包字面量（参数注解 +
            // 体按同一走读纪律；捕获分析归 resolve，与单模块闭包面同一后端）；
            // 其余面保持 PLAN-964 的具名拒绝。
            ExprKind::Closure { params, result, body, .. } if self.asm_lane => {
                if let Some(result) = result {
                    self.walk_ann(result)?;
                }
                let mut closure_locals = locals.clone();
                for p in params.iter_mut() {
                    self.walk_ann(&mut p.ty)?;
                    closure_locals.insert(p.name.name.clone());
                }
                match body.as_mut() {
                    ClosureBody::Expr(e) => self.walk_expr(e, &closure_locals),
                    ClosureBody::Block(b) => self.walk_block(b, closure_locals),
                }
            }
            ExprKind::Closure { .. } => Err(fail(
                self.key,
                "source.module-surface",
                "closures belong to the closures surface (PLAN-964)",
                span,
            )),
            // PLAN-964: object literals walk their values; nil is a leaf;
            // text display walks its operand (packages surface owns none
            // of these — the arms keep the walk total).
            ExprKind::ObjectLit { fields } => {
                for f in fields {
                    self.walk_expr(&mut f.value, locals)?;
                }
                Ok(())
            }
            ExprKind::NilLit => Ok(()),
            ExprKind::TextDisplay(inner) | ExprKind::Propagate { inner } => {
                self.walk_expr(inner, locals)
            }
            ExprKind::UnwrapOr { inner, fallback } => {
                self.walk_expr(inner, locals)?;
                self.walk_expr(fallback, locals)
            }
            ExprKind::IsExpr { scrutinee, arms } => {
                self.walk_expr(scrutinee, locals)?;
                for a in arms {
                    let inner_locals = if self.auto_language {
                        self.walk_match_pattern(&mut a.pat, locals)?
                    } else {
                        let mut names = locals.clone();
                        if let MatchPattern::Variant { bindings, .. } = &a.pat {
                            names.extend(bindings.iter().map(|binding| binding.name.clone()));
                        }
                        names
                    };
                    if let Some(guard) = &mut a.guard {
                        self.walk_expr(guard, &inner_locals)?;
                    }
                    match &mut a.body {
                        AggArmBody::Block(b) => self.walk_block(b, inner_locals)?,
                        AggArmBody::Expr(e) => self.walk_expr(e, &inner_locals)?,
                    }
                }
                Ok(())
            }
        }
    }

    fn walk_match_pattern(
        &self,
        pattern: &mut MatchPattern,
        locals: &BTreeSet<String>,
    ) -> Result<BTreeSet<String>, PackageDiagnostic> {
        let mut arm_locals = locals.clone();
        if let MatchPattern::Variant { qual, bindings, .. } = pattern {
            if let Some(qualifier) = qual {
                qualifier.name = self.type_name(qualifier)?;
            }
            arm_locals.extend(bindings.iter().map(|binding| binding.name.clone()));
        }
        Ok(arm_locals)
    }

    /// 识别模块前缀形状：`Var(mod)`（同包或已导入嵌套模块别名）、`Field{...}`
    /// （同包层级 `dir.mod` 或跨包 `pkg.mod[.sub]`）。
    /// 局部名、类型名、全局名优先于模块名；跨包与本包层级同时命中具名拒。
    fn module_prefix(
        &self,
        recv: &Expr,
        locals: &BTreeSet<String>,
    ) -> Result<Option<(String, Span)>, PackageDiagnostic> {
        let mut chain: Vec<(&str, Span)> = Vec::new();
        let mut cursor = recv;
        loop {
            match &cursor.kind {
                ExprKind::Var(id) => {
                    chain.push((id.name.as_str(), id.span));
                    break;
                }
                ExprKind::Field { base, name } => {
                    chain.push((name.name.as_str(), name.span));
                    cursor = base;
                }
                _ => return Ok(None),
            }
        }
        chain.reverse();
        let (head, head_span) = chain[0];
        if locals.contains(head) || self.is_type_name(head) || self.global_of(head).is_some() {
            return Ok(None);
        }
        let names: Vec<&str> = chain.iter().map(|(s, _)| *s).collect();
        Ok(self
            .resolve_module_segments(&names, head_span)?
            .map(|k| (k, head_span)))
    }

    fn resolve_module_segments(
        &self,
        names: &[&str],
        head_span: Span,
    ) -> Result<Option<String>, PackageDiagnostic> {
        let Some(&head) = names.first() else {
            return Ok(None);
        };
        if names.len() == 1 {
            return Ok(self
                .binds
                .get(head)
                .filter(|binding| binding.is_module)
                .map(|binding| binding.symbol.clone())
                .or_else(|| self.same_package_module(head)));
        }
        let cross_key = self
            .is_package_name(names[0])
            .then(|| unit_key(names[0], &names[1..].join(".")))
            .filter(|k| self.units.contains_key(k));
        let intra_key =
            Some(unit_key(self.pkg(), &names.join("."))).filter(|k| self.units.contains_key(k));
        if names[0] == super::stdlib::STDLIB_PACKAGE {
            return Ok(cross_key);
        }
        if let (Some(c), Some(i)) = (&cross_key, &intra_key) {
            if c != i {
                return Err(fail(
                    self.key,
                    "source.module-path-ambiguous",
                    format!(
                        "qualified module `{}` matches both external package `{c}` and local module `{i}`",
                        names.join(".")
                    ),
                    head_span,
                ));
            }
        }
        Ok(cross_key.or(intra_key))
    }

    fn is_cross_type(&self, target: &str, item: &str) -> bool {
        if self.decls[target].types.contains_key(item) {
            return true;
        }
        self.units[target]
            .imports
            .iter()
            .any(|i| i.reexport && i.bound_name() == item)
            && self
                .all_binds
                .get(target)
                .and_then(|m| m.get(item))
                .is_some_and(|b| b.is_type)
    }

    fn cross_type(
        &self,
        target: &str,
        item: &str,
        span: Span,
    ) -> Result<String, PackageDiagnostic> {
        let d = &self.decls[target];
        let (pkg, module) = split_key(target);
        if d.types.contains_key(item) || d.specs.contains_key(item) {
            if self.units[target].exports.contains(item) || target == self.key {
                return Ok(type_symbol(pkg, module, item));
            }
            return Err(fail(
                self.key,
                "source.module-private",
                format!("private type `{target}.{item}`"),
                span,
            ));
        }
        if self.units[target]
            .imports
            .iter()
            .any(|i| i.reexport && i.bound_name() == item)
        {
            if let Some(bound) = self.all_binds.get(target).and_then(|m| m.get(item)) {
                if bound.is_type {
                    return Ok(bound.symbol.clone());
                }
                return Err(fail(
                    self.key,
                    "source.module-symbol",
                    format!("re-exported `{target}.{item}` is not a type"),
                    span,
                ));
            }
        }
        Err(fail(
            self.key,
            "source.module-symbol",
            format!("unknown type `{target}.{item}`"),
            span,
        ))
    }

    fn cross_call(
        &self,
        target: &str,
        item: &str,
        span: Span,
    ) -> Result<String, PackageDiagnostic> {
        let d = &self.decls[target];
        let (pkg, module) = split_key(target);
        if d.fns.contains_key(item) {
            if self.units[target].exports.contains(item) || target == self.key {
                return Ok(fn_symbol(pkg, module, item, self.entry));
            }
            return Err(fail(
                self.key,
                "source.module-private",
                format!("private function `{target}.{item}`"),
                span,
            ));
        }
        if d.consts.contains_key(item) || d.stores.contains_key(item) {
            return Err(fail(
                self.key,
                "source.module-symbol",
                format!("`{target}.{item}` is a module global, not a function"),
                span,
            ));
        }
        if d.types.contains_key(item) {
            return Err(fail(
                self.key,
                "source.module-symbol",
                format!("type `{target}.{item}` is not callable"),
                span,
            ));
        }
        // 重导出项经绑定表解析（可见性与环已在导入绑定期核验）。
        if self.units[target]
            .imports
            .iter()
            .any(|i| i.reexport && i.bound_name() == item)
        {
            if let Some(bound) = self.all_binds.get(target).and_then(|m| m.get(item)) {
                if !bound.is_type && !bound.is_const && !bound.is_module {
                    return Ok(bound.symbol.clone());
                }
                return Err(fail(
                    self.key,
                    "source.module-symbol",
                    format!("re-exported `{target}.{item}` is not a callable function"),
                    span,
                ));
            }
        }
        // PLAN-945：`std.math` i64 公共族的具名未支持（限定调用同样先拒）。
        if let Some(reason) = super::stdlib::unwired_reason(target, item) {
            return Err(fail(self.key, super::stdlib::STDLIB_UNWIRED, reason, span));
        }
        Err(fail(
            self.key,
            "source.module-symbol",
            format!("unknown function `{target}.{item}`"),
            span,
        ))
    }

    fn cross_const(
        &self,
        target: &str,
        item: &str,
        span: Span,
    ) -> Result<String, PackageDiagnostic> {
        let d = &self.decls[target];
        let (pkg, module) = split_key(target);
        if d.consts.contains_key(item) {
            if self.units[target].exports.contains(item) || target == self.key {
                return Ok(global_symbol(pkg, module, item));
            }
            return Err(fail(
                self.key,
                "source.module-private",
                format!("private constant `{target}.{item}`"),
                span,
            ));
        }
        if d.stores.contains_key(item) {
            return Err(fail(
                self.key,
                "source.module-private",
                format!("module store `{target}.{item}` is private"),
                span,
            ));
        }
        if self.units[target]
            .imports
            .iter()
            .any(|i| i.reexport && i.bound_name() == item)
        {
            if let Some(bound) = self.all_binds.get(target).and_then(|m| m.get(item)) {
                if bound.is_const {
                    return Ok(bound.symbol.clone());
                }
                return Err(fail(
                    self.key,
                    "source.module-symbol",
                    format!("re-exported `{target}.{item}` is not a constant"),
                    span,
                ));
            }
        }
        // PLAN-945：`std.math` i64 公共族限定值引用同样具名未支持。
        if let Some(reason) = super::stdlib::unwired_reason(target, item) {
            return Err(fail(self.key, super::stdlib::STDLIB_UNWIRED, reason, span));
        }
        Err(fail(
            self.key,
            "source.module-symbol",
            format!("unknown constant `{target}.{item}`"),
            span,
        ))
    }
}

fn stmt_span(s: &Stmt) -> Span {
    match s {
        // PLAN-1081：嵌套 fn 项。
        Stmt::NestedFn { item } => item.span,
        // PLAN-962 (T-08)：hold。
        Stmt::Hold { span, .. } => *span,
        Stmt::ExprStmt { span, .. }
        | Stmt::Let { span, .. }
        | Stmt::VarUninit { span, .. }
        | Stmt::Assign { span, .. }
        | Stmt::Return { span, .. }
        | Stmt::If { span, .. }
        | Stmt::While { span, .. }
        | Stmt::Loop { span, .. }
        | Stmt::Break { span }
        | Stmt::Continue { span }
        | Stmt::IsMatch { span, .. }
        | Stmt::ForIn { span, .. }
        | Stmt::AggIsMatch { span, .. }
        | Stmt::Try { span, .. }
        | Stmt::Yield { span, .. }
        | Stmt::With { span, .. } => *span,
        // PLAN-966（T-02）：语句级 CT 的语句 span。
        Stmt::HashIf { span, .. } | Stmt::HashFor { span, .. } | Stmt::HashIs { span, .. } => *span,
        // PLAN-1082：place 链赋值。
        Stmt::PlaceAssign(pa) => pa.span,
        // PLAN-962：索引赋值。
        Stmt::IndexAssign(ia) => ia.span,
        // PLAN-962：tuple 解构。
        Stmt::LetDestruct { span, .. } => *span,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn input(package: &str, id: &str, source: &str) -> PackageModuleInput {
        PackageModuleInput {
            package: package.into(),
            version: "1.0.0".into(),
            id: id.into(),
            source: source.into(),
            provider: None,
        }
    }
    fn bind(
        inputs: &[PackageModuleInput],
        entry: &str,
    ) -> Result<BoundPackages, PackageDiagnostic> {
        bind_packages(
            inputs,
            entry,
            &[PACKAGES_CAPABILITY.into()],
            FrontBudget::WORK_OWNED_64MIB,
        )
    }

    /// PLAN-1188（T-03）：层级模块面运行在普通语言包面（`auto-packages` 裁剪）。
    fn bind_auto(
        inputs: &[PackageModuleInput],
        entry: &str,
    ) -> Result<BoundPackages, PackageDiagnostic> {
        bind_packages_auto(
            inputs,
            entry,
            &[PACKAGES_CAPABILITY.into()],
            FrontBudget::WORK_OWNED_64MIB,
        )
    }

    /// PLAN-1188（T-03）：层级模块闭包——`tools.registry`/`relay.registry` 同叶不同目录
    /// 各自独立；空 `mod.at` 与纯重导出 `mod.at` 为合法单元；`use super.x`、
    /// `use runtime`（模块导入）、`pub use super.a.Y`（重导出）与限定重导出访问均绑定。
    #[test]
    fn plan1188_nested_modules_super_imports_and_reexport_units_bind() {
        let inputs = [
            input("app", "errors", "pub fn msg() int { return 7 }"),
            // 空目录入口（`runtime/mod.at` 与 `tools/mod.at` 0 字节）。
            input("app", "runtime", ""),
            input("app", "tools", ""),
            input(
                "app",
                "runtime.agent",
                "use super.errors\npub type Agent { n int }\npub fn make() Agent { return Agent { n: errors.msg() } }",
            ),
            // 纯重导出目录入口（`relay/mod.at` 只含 `pub use`）。
            // 语义取自原工程：目录入口里的 `super.X` 指同目录兄弟模块 `relay.X`。
            input(
                "app",
                "relay",
                "pub use super.flow.gate\npub use super.flow.GateType",
            ),
            input(
                "app",
                "relay.flow",
                "pub type GateType { v int }\npub fn gate() int { return 5 }",
            ),
            // 同叶不同目录：tools.registry 与 relay.registry 互不遮蔽。
            input("app", "tools.registry", "pub fn reg() int { return 3 }"),
            input("app", "relay.registry", "pub fn reg() int { return 4 }"),
            input(
                "app",
                "tools.bash",
                "use super.errors\npub fn run() int { return errors.msg() }",
            ),
            input(
                "app",
                "main",
                "use relay: GateType\nuse runtime.agent: Agent, make\nuse tools.registry\nuse tools.bash: run\nfn main() int { let a = make()\n return a.n + registry.reg() + run() }",
            ),
        ];
        let bound = bind_auto(&inputs, "app::main").expect("nested package binds");
        // 符号：平铺 id 保持 `m{len}_{mod}`，点分 id 走 `mh{len}_{hex}`，不冲突。
        assert!(bound.origins.contains_key("p3_appm6_errors_msg"));
        let reg_syms: Vec<&String> = bound
            .origins
            .keys()
            .filter(|k| k.ends_with("_reg"))
            .collect();
        assert_eq!(reg_syms.len(), 2, "two distinct `reg` symbols: {reg_syms:?}");
        assert_ne!(reg_syms[0], reg_syms[1]);
        // 模块键保留层级身份（空 `runtime`/`tools` 与纯重导出 `relay` 均为合法单元）。
        for key in [
            "app::tools",
            "app::tools.registry",
            "app::relay",
            "app::relay.flow",
            "app::relay.registry",
            "app::runtime",
            "app::runtime.agent",
        ] {
            assert!(bound.units.contains_key(key), "missing unit {key}");
        }
        // `main` 的 `use relay: GateType` 经重导出链解析到 `relay.flow` 的类型符号。
        let gate_types = bound
            .type_origins
            .keys()
            .filter(|k| k.ends_with("_GateType"))
            .count();
        assert_eq!(gate_types, 1, "exactly one GateType type symbol");
    }

    /// PLAN-1188（T-03）：`use a.b` 同时命中本包层级模块与另一模块成员 ⇒ 具名拒
    /// `source.module-path-ambiguous`；根模块的 `super` 与越层 `super` 具名拒
    /// `source.module-path`。
    #[test]
    fn plan1188_nested_module_paths_reject_ambiguity_and_bad_super() {
        // `use tools.registry` 可解析为模块 `app::tools.registry`；但若同时存在
        // 模块 `app::tools` 的导出函数 `registry` 则歧义。
        let ambiguous = [
            input("app", "tools", "pub fn registry() int { return 1 }"),
            input("app", "tools.registry", "pub fn reg() int { return 2 }"),
            input("app", "main", "use tools.registry\nfn main() int { return 1 }"),
        ];
        let e = bind_auto(&ambiguous, "app::main").unwrap_err();
        assert_eq!(e.diagnostic.code, "source.module-path-ambiguous", "{e:?}");

        let root_super = [
            input("app", "errors", "pub fn msg() int { return 1 }"),
            input("app", "main", "use super.errors\nfn main() int { return 1 }"),
        ];
        let e = bind_auto(&root_super, "app::main").unwrap_err();
        assert_eq!(e.diagnostic.code, "source.module-path", "{e:?}");

        // 多重 super 越出根层。
        let too_deep = [
            input("app", "tools.bash", "pub fn run() int { return 1 }"),
            input("app", "tools.grep", "use super.super.nowhere\nfn main() int { return 1 }"),
        ];
        let e = bind_auto(&too_deep, "app::tools.grep").unwrap_err();
        assert_eq!(e.diagnostic.code, "source.module-path", "{e:?}");

        // 3 段路径 `lib.util.t` 同时命中跨包模块 `lib::util` 与本包嵌套模块
        // `app::lib.util` ⇒ 具名拒歧义（本包与跨包各有一个 `t`）。
        let cross_vs_intra = [
            input("lib", "util", "pub fn t() int { return 1 }"),
            input("app", "lib.util", "pub fn t() int { return 2 }"),
            input("app", "main", "use lib.util.t\nfn main() int { return 1 }"),
        ];
        let e = bind_auto(&cross_vs_intra, "app::main").unwrap_err();
        assert_eq!(e.diagnostic.code, "source.module-path-ambiguous", "{e:?}");

        // 仅跨包存在 `lib::util` 时照常解析（无歧义），不误拒。
        let cross_only = [
            input("lib", "util", "pub fn t() int { return 1 }"),
            input("app", "main", "use lib.util.t\nfn main() int { return t() }"),
        ];
        assert!(bind_auto(&cross_only, "app::main").is_ok());
    }

    /// PLAN-1188（T-03）：限定访问重导出（`relay.gate()`）沿绑定表解析，
    /// 不再以"unsupported"拒绝；私有目标的可见性拒绝保持。
    #[test]
    fn plan1188_qualified_access_through_reexport_units_resolves() {
        let inputs = [
            input("app", "relay.flow", "pub type GateType { v int }\npub fn gate() int { return 5 }"),
            input("app", "relay", "pub use super.flow.gate\npub use super.flow.GateType"),
            input(
                "app",
                "main",
                "use relay\nfn main() int { return relay.gate() }",
            ),
        ];
        let bound = bind_auto(&inputs, "app::main").expect("qualified re-export binds");
        let main_fn = bound
            .program
            .items
            .iter()
            .find_map(|i| match i {
                Item::Fn(f) if f.name.name == "main" => Some(f),
                _ => None,
            })
            .expect("main");
        let calls = crate::source::packages::binding::tests::collect_call_names(&main_fn.body);
        assert!(
            calls
                .iter()
                .any(|c| c.ends_with("_gate") && c.starts_with("p3_app")),
            "qualified re-export call rewrites to the relay.flow symbol: {calls:?}"
        );

        // 私有目标不能经重导出暴露：仍以 source.module-reexport-private 拒绝。
        let private = [
            input("app", "relay.flow", "fn secret() int { return 9 }"),
            input("app", "relay", "pub use super.flow.secret"),
            input("app", "main", "use relay\nfn main() int { return relay.secret() }"),
        ];
        let e = bind_auto(&private, "app::main").unwrap_err();
        assert_eq!(e.diagnostic.code, "source.module-reexport-private", "{e:?}");

        // 限定访问私有函数仍以 source.module-private 拒绝。
        let private_qual = [
            input("app", "relay.flow", "fn secret() int { return 9 }"),
            input(
                "app",
                "main",
                "use relay.flow\nfn main() int { return flow.secret() }",
            ),
        ];
        let e = bind_auto(&private_qual, "app::main").unwrap_err();
        assert_eq!(e.diagnostic.code, "source.module-private", "{e:?}");
    }

    /// PLAN-1188（T-04）：`auto-packages` 统一承接反引号 FStr、`f"..."`、`pub enum`
    /// 多载荷 `str`、空格/逗号分隔 `is` 解构、`var x str`、`mut fn`、`[]T` 及 `?str` 字段；
    /// 畸形 FStr 保留精确原 span，冻结 `packages-modules` 面仍拒绝反引号。
    #[test]
    fn plan1188_auto_packages_backtick_fstr_enum_mut_and_str_storage_bind() {
        let inputs = [
            input(
                "app",
                "errors",
                "pub enum ApiError {\n    Http str\n    Api(uint, str, bool)\n}\npub fn fmt_err(e ApiError) str {\n    is e {\n        ApiError.Http(msg) -> return f\"Http: $msg\",\n        ApiError.Api(code msg retry) -> return `{\"code\":${code},\"msg\":\"${msg}\"}`\n    }\n    return \"\"\n}\n",
            ),
            input(
                "app",
                "state",
                "pub type Counter {\n    label str\n    note ?str\n    items List<str>\n    mut fn set_label(s str) void {\n        self.label = s\n    }\n}\n",
            ),
            input(
                "app",
                "main",
                "use errors: ApiError, fmt_err\nuse state: Counter\nfn main() int {\n    var msg str = fmt_err(ApiError.Http(\"ok\"))\n    var items List<str> = [\"a\", \"b\"]\n    let json = `{\"m\":\"${msg}\",\"n\":${items.len()}}`\n    return json.len()\n}\n",
            ),
        ];
        let bound = bind_auto(&inputs, "app::main").expect("auto-packages T-04 shapes bind");
        assert!(bound.origins.contains_key("p3_appm6_errors_fmt_err"));
        assert!(bound.type_origins.contains_key("t3_appm6_errors_ApiError"));
        assert!(bound.type_origins.contains_key("t3_appm5_state_Counter"));

        // 畸形反引号 FStr 在包前门报 source.fstr-syntax 且保留原 span。
        let bad_src = "fn main() int {\n    let s = `unterminated ${x}\n    return 0\n}\n";
        let bad = [input("app", "main", bad_src)];
        let e = bind_auto(&bad, "app::main").unwrap_err();
        assert_eq!(e.diagnostic.code, "source.fstr-syntax", "{e:?}");
        assert_eq!(e.diagnostic.span.start, bad_src.find('`').unwrap());

        // 冻结 packages-modules 面仍以 source.lex 拒绝反引号（零泄漏）。
        let frozen = [input("app", "main", "fn main() int { let s = `hi`\n return 0 }")];
        let e = bind(&frozen, "app::main").unwrap_err();
        assert_eq!(e.diagnostic.code, "source.lex", "{e:?}");
    }

    /// 收集函数体内全部裸调用名（测试助手）。
    fn collect_call_names(block: &Block) -> Vec<String> {
        fn walk(e: &Expr, out: &mut Vec<String>) {
            match &e.kind {
                ExprKind::Call { callee, args } => {
                    out.push(callee.name.clone());
                    for a in args {
                        if let Arg::Pos(x) = a {
                            walk(x, out);
                        }
                    }
                }
                ExprKind::Binary { lhs, rhs, .. } => {
                    walk(lhs, out);
                    walk(rhs, out);
                }
                _ => {}
            }
        }
        let mut out = Vec::new();
        for s in &block.stmts {
            match s {
                Stmt::Return { value, .. } | Stmt::ExprStmt { value, .. } => walk(value, &mut out),
                Stmt::Let { value, .. } => walk(value, &mut out),
                _ => {}
            }
        }
        out
    }

    #[test]
    fn generated_world_binds_module_list_updates_without_rewriting_shadows() {
        let source = input(
            "app",
            "main",
            "var table = [0, 0]\nfn event() {\nif 1 { table[0] = 1 }\nvar table = [0, 0]\ntable[1] = 2\n}",
        );
        let base_caps = [PACKAGES_CAPABILITY.to_owned()];
        let generated_caps = [
            PACKAGES_CAPABILITY.to_owned(),
            GENERATED_WORLD_CAPABILITY.to_owned(),
        ];
        for (caps, generated) in [(&base_caps[..], false), (&generated_caps[..], true)] {
            let bound = bind_packages_auto(
                std::slice::from_ref(&source),
                "app::main",
                caps,
                FrontBudget::WORK_OWNED_64MIB,
            )
            .unwrap();
            let event = fn_symbol("app", "main", "event", "app::main");
            let function = bound
                .program
                .items
                .iter()
                .find_map(|item| match item {
                    Item::Fn(function) if function.name.name == event => Some(function),
                    _ => None,
                })
                .unwrap();
            let [Stmt::If { cond, then, .. }, Stmt::Let { .. }, shadow] =
                function.body.stmts.as_slice()
            else {
                panic!("unexpected generated event: {function:?}");
            };
            assert_eq!(matches!(function.ret.kind, TypeRef::Builtin(TypeWord::Void)), generated);
            assert_eq!(matches!(cond.kind, ExprKind::BoolLit(true)), generated);
            assert_eq!(matches!(then.stmts.as_slice(), [Stmt::If { .. }]), generated);
            assert!(matches!(shadow, Stmt::PlaceAssign(_) | Stmt::IndexAssign(_)));
        }
    }

    #[test]
    fn generated_world_types_push_and_index_write_on_the_same_module_list() {
        let source = input(
            "app", "main",
            "var table List<int> = List<int>.new()\nfn add(n int) { table.push(n) }\nfn main() int { add(10); table[0] = 11; return table[0] }",
        );
        let caps = [PACKAGES_CAPABILITY, GENERATED_WORLD_CAPABILITY].map(str::to_owned);
        let bound = bind_packages_auto(
            &[source],
            "app::main",
            &caps,
            FrontBudget::WORK_OWNED_64MIB,
        )
        .unwrap();
        let resolved = crate::source::adapter::resolve_auto_package(&bound.program, &caps).unwrap();
        crate::source::typecheck_with(&resolved, crate::source::SourceProfile::Auto).unwrap();
    }

    #[test]
    fn generated_world_declares_and_resets_managed_empty_lists() {
        let source = input("app", "main", "var table=[]\nfn main() float {\nlet n = table.len()\ntable=[]\ntable.push(n * 1.5)\nreturn table[0]\n}");
        let caps = [PACKAGES_CAPABILITY, GENERATED_WORLD_CAPABILITY].map(str::to_owned);
        let tables = BTreeMap::from([("table".to_owned(), TypeWord::Float)]);
        let bound = bind_generated_world(
            source.clone(), "app::main", &caps, FrontBudget::WORK_OWNED_64MIB, &tables,
        )
        .unwrap();
        let resolved = crate::source::adapter::resolve_auto_package(&bound.program, &caps).unwrap();
        crate::source::typecheck_with(&resolved, crate::source::SourceProfile::Auto).unwrap();
        let other = BTreeMap::from([("absent".to_owned(), TypeWord::Float)]);
        let error = bind_generated_world(
            source, "app::main", &caps, FrontBudget::WORK_OWNED_64MIB, &other,
        )
        .unwrap_err();
        assert_eq!(error.diagnostic.code, "source.generated-tables");
    }

    #[test]
    fn generated_world_keeps_fractional_movement_in_a_declared_scalar_local() {
        let source = input("app", "main", "fn axis(right int, left int) float {\nvar x = (right-left)\nvar scale = 0.70710678\nx = (x * scale)\nreturn x\n}\nfn main() float { return axis(1,0) }");
        let caps = [PACKAGES_CAPABILITY, GENERATED_WORLD_CAPABILITY].map(str::to_owned);
        let bind = |selector: &[&str]| {
            bind_generated_world_with_locals(
                source.clone(), "app::main", &caps, FrontBudget::WORK_OWNED_64MIB,
                &BTreeMap::new(), selector,
            )
        };
        let check = |bound: BoundPackages| {
            let resolved = crate::source::adapter::resolve_auto_package(&bound.program, &caps).unwrap();
            crate::source::typecheck_with(&resolved, crate::source::SourceProfile::Auto)
        };
        check(bind(&["axis::x"]).unwrap()).unwrap();
        assert!(check(bind(&[]).unwrap()).is_err());
        let missing = bind(&["main::x"]).unwrap_err();
        assert_eq!(missing.diagnostic.code, "source.generated-locals");
        let duplicate = bind(&["axis::x", "axis::x"]).unwrap_err();
        assert_eq!(duplicate.diagnostic.code, "source.generated-locals");
    }

    #[test]
    fn generated_world_hoists_app_update_helpers_and_void_zero_returns() {
        let source = input(
            "app",
            "main",
            "var r_ord=0\nfn main_lifetick(dt float) {\nif (r_ord != 0) {\nreturn 0\n}\nsfx_play(1)\n}\nfn app_update(dt float) {\nmain_lifetick(dt)\nfn sfx_play(c int) {\nr_ord = r_ord + c\n}\n}\n",
        );
        let caps = [PACKAGES_CAPABILITY, GENERATED_WORLD_CAPABILITY].map(str::to_owned);
        let bound = bind_generated_world(
            source.clone(),
            "app::main",
            &caps,
            FrontBudget::WORK_OWNED_64MIB,
            &BTreeMap::new(),
        )
        .unwrap();
        let resolved = crate::source::adapter::resolve_auto_package(&bound.program, &caps).unwrap();
        crate::source::typecheck_with(&resolved, crate::source::SourceProfile::Auto).unwrap();
        let parts = crate::source::adapter::emit_resolved_packages_parts_profile(
            &resolved,
            &bound,
            "packages",
            crate::source::SourceProfile::Auto,
        )
        .unwrap();
        crate::verify::verify_auto_language(parts.bundle).unwrap();

        // Negative control 1: non-zero `return 1` in an implicit-void function
        // is NOT rewritten and still fails verification with type-mismatch.
        let bad_ret = input(
            "app",
            "main",
            "fn tick() {\nif 1 {\nreturn 1\n}\n}\nfn app_update(dt float) { tick() }\n",
        );
        let bound_bad = bind_generated_world(
            bad_ret,
            "app::main",
            &caps,
            FrontBudget::WORK_OWNED_64MIB,
            &BTreeMap::new(),
        )
        .unwrap();
        let resolved_bad =
            crate::source::adapter::resolve_auto_package(&bound_bad.program, &caps).unwrap();
        let parts_bad = crate::source::adapter::emit_resolved_packages_parts_profile(
            &resolved_bad,
            &bound_bad,
            "packages",
            crate::source::SourceProfile::Auto,
        )
        .unwrap();
        assert!(
            crate::verify::verify_auto_language(parts_bad.bundle).is_err(),
            "non-zero return in implicit-void function must stay rejected"
        );

        // Negative control 2: ordinary packages without GENERATED_WORLD_CAPABILITY
        // never hoist helpers out of `app_update`.
        let plain_caps = [PACKAGES_CAPABILITY].map(str::to_owned);
        let plain_err = bind_packages_auto(
            &[source],
            "app::main",
            &plain_caps,
            FrontBudget::WORK_OWNED_64MIB,
        )
        .unwrap_err();
        assert_eq!(plain_err.diagnostic.code, "source.module-symbol");
    }

    #[test]
    fn generated_world_types_an_empty_list_in_its_named_function() {
        let source = input(
            "app",
            "main",
            "fn contacts() int {\n var rows = []\n rows.push(7)\n return rows[0]\n}\nfn main() float { let rows = [1.5]; return rows[0] + contacts() }",
        );
        let caps = [PACKAGES_CAPABILITY, GENERATED_WORLD_CAPABILITY].map(str::to_owned);
        let bind = |selector: &str| {
            bind_generated_world(
                source.clone(),
                "app::main",
                &caps,
                FrontBudget::WORK_OWNED_64MIB,
                &BTreeMap::from([(selector.to_owned(), TypeWord::Int)]),
            )
        };
        let bound = bind("contacts::rows").unwrap();
        let resolved = crate::source::adapter::resolve_auto_package(&bound.program, &caps).unwrap();
        crate::source::typecheck_with(&resolved, crate::source::SourceProfile::Auto).unwrap();
        for selector in ["rows", "main::rows", "missing::rows"] {
            assert_eq!(bind(selector).unwrap_err().diagnostic.code, "source.generated-tables");
        }
    }

    #[test]
    fn generated_world_preserves_ignored_scalar_call_effects() {
        use crate::source::resolve::{RExprKind, RStmt};
        let source = "var calls = 0\nfn note(n int) int { calls = calls + n; return calls }\nfn app_start() {\n note(1)\n note(2) * 1.0\n}\nfn main() { app_start() }";
        let caps = [PACKAGES_CAPABILITY, GENERATED_WORLD_CAPABILITY].map(str::to_owned);
        let bound = bind_generated_world(
            input("app", "main", source),
            "app::main",
            &caps,
            FrontBudget::WORK_OWNED_64MIB,
            &BTreeMap::new(),
        )
        .unwrap();
        let resolved = crate::source::adapter::resolve_auto_package(&bound.program, &caps).unwrap();
        let name = fn_symbol("app", "main", "app_start", "app::main");
        let start = resolved.fns.iter().find(|function| function.name == name).unwrap();
        assert!(start.body.stmts.iter().any(|stmt| matches!(
            stmt, RStmt::Let { value, .. } if matches!(value.kind, RExprKind::CallFn { .. })
        )));
        assert!(start.body.stmts.iter().any(|stmt| matches!(
            stmt, RStmt::Let { value, .. } if matches!(value.kind, RExprKind::Binary { .. })
        )));
    }

    #[test]
    fn generated_world_folds_literal_startup_overrides() {
        let caps = [PACKAGES_CAPABILITY, GENERATED_WORLD_CAPABILITY].map(str::to_owned);
        let bind = |text| {
            bind_generated_world(
                input("app", "main", text),
                "app::main",
                &caps,
                FrontBudget::WORK_OWNED_64MIB,
                &BTreeMap::new(),
            )
        };
        let bound = bind(
            "var mode = 0\nmode = 1\nvar suffix = 2\nfn value() int { return mode + suffix }\nfn main() {}",
        )
        .unwrap();
        let items = &bound.units["app::main"].program.items;
        assert!(items.iter().any(|item| matches!(
            item,
            Item::Store(store) if store.name.name == "mode" && matches!(store.value.kind, ExprKind::IntLit(1))
        )));
        let resolved = crate::source::adapter::resolve_auto_package(&bound.program, &caps).unwrap();
        crate::source::typecheck_with(&resolved, crate::source::SourceProfile::Auto).unwrap();
        let error = bind(
            "var mode = 0\nvar captured = mode\nmode = 1\nfn main() {}",
        )
        .unwrap_err();
        assert_eq!(error.diagnostic.code, "source.generated-startup");
    }

    #[test]
    fn generated_world_can_bind_legacy_move_as_a_local() {
        let text = "fn main() int {\nvar move = 4\nif true { move = move + 1 }\nreturn move\n}";
        let source = input("app", "main", text);
        let caps = [PACKAGES_CAPABILITY, GENERATED_WORLD_CAPABILITY].map(str::to_owned);
        let bound = bind_generated_world(
            source.clone(),
            "app::main",
            &caps,
            FrontBudget::WORK_OWNED_64MIB,
            &BTreeMap::new(),
        )
        .unwrap();
        let resolved = crate::source::adapter::resolve_auto_package(&bound.program, &caps).unwrap();
        crate::source::typecheck_with(&resolved, crate::source::SourceProfile::Auto).unwrap();
        assert!(
            bind_packages_auto(&[source], "app::main", &caps, FrontBudget::WORK_OWNED_64MIB)
                .is_err()
        );
    }

    #[test]
    fn auto_packages_distinguishes_list_iteration_from_named_range_bounds() {
        let source = input(
            "app",
            "main",
            "fn main() int {\nvar total = 0\nlet count = 3\nlet values = [10, 20]\nfor i in 0..count { total = total + i }\nfor value in values { total = total + value }\nreturn total\n}",
        );
        let caps = [PACKAGES_CAPABILITY.to_owned()];
        let bound = bind_packages_auto(
            &[source],
            "app::main",
            &caps,
            FrontBudget::WORK_OWNED_64MIB,
        )
        .unwrap();
        let resolved = crate::source::adapter::resolve_auto_package(&bound.program, &caps).unwrap();
        crate::source::typecheck_with(&resolved, crate::source::SourceProfile::Auto).unwrap();
    }

    #[test]
    fn auto_packages_types_an_early_empty_return_as_unit() {
        let caps = [PACKAGES_CAPABILITY.to_owned()];
        let check = |text| {
            let source = input("app", "main", text);
            let bound = bind_packages_auto(
                &[source],
                "app::main",
                &caps,
                FrontBudget::WORK_OWNED_64MIB,
            )
            .unwrap();
            let resolved = crate::source::adapter::resolve_auto_package(&bound.program, &caps)?;
            crate::source::typecheck_with(&resolved, crate::source::SourceProfile::Auto)
        };
        check("var total = 0\nfn maybe_add(skip bool) {\nif skip { return }\ntotal = total + 1\n}\nfn main() int { maybe_add(true); return total }").unwrap();
        assert!(check("fn main() int { return }").is_err());
    }

    /// PLAN-1150: the shell host catalog takes part in the package face only
    /// when the embedder requested `shell.host/1`. Its callees are bare,
    /// ordinary-looking names, so with the capability off an undefined
    /// `exit`/`system` keeps the binder's own rejection — the behaviour from
    /// before the catalog existed. With it on the call is passed through to
    /// the shared resolver, which binds it by the catalog.
    #[test]
    fn shell_host_bare_calls_in_a_package_body_follow_the_capability() {
        let app = |source: &str| input("app", "main", source);
        let budget = FrontBudget::WORK_OWNED_64MIB;
        for source in [
            "fn main() int { exit(3)\n return 1 }",
            "fn main() int { system(\"echo hi\")\n return 1 }",
        ] {
            let off = bind_packages_auto(
                &[app(source)],
                "app::main",
                &[PACKAGES_CAPABILITY.into()],
                budget,
            )
            .unwrap_err();
            assert_eq!(
                off.diagnostic.code,
                "source.module-symbol",
                "{source:?}: {off:?}"
            );
        }
        let on = bind_packages_auto(
            &[app("fn main() int { exit(3)\n return 1 }")],
            "app::main",
            &[
                PACKAGES_CAPABILITY.into(),
                crate::source::shell_ops::SHELL_HOST_CAPABILITY.into(),
            ],
            budget,
        );
        assert!(on.is_ok(), "{on:?}");
    }

    #[test]
    fn age_json_is_loaded_by_a_bare_module_import() {
        let use_json = |source| input("app", "main", source);
        let bind_age = |inputs: &[PackageModuleInput]| {
            bind_packages_age(
                inputs,
                "app::main",
                &[PACKAGES_CAPABILITY.into()],
                FrontBudget::WORK_OWNED_64MIB,
                &crate::source::age_component::ComponentScenario {
                    instances: 0,
                    ops: Vec::new(),
                },
            )
        };
        // 裸模块导入 `use std.json`（非成员导入）：装配必须发生，否则
        // 绑定器在 imports 循环报 unknown module std。
        let used = use_json(
            r#"use std.json
widget App {
    msg { Init }
    view { col { text "h" {} } }
    on { .Init -> { } }
}"#,
        );
        let result = bind_age(&[used]).unwrap();
        assert!(result.bound.units.contains_key("std::json"));
    }

    #[test]
    fn age_json_is_loaded_by_a_referenced_import_and_uses_the_frozen_source() {
        let use_json = |source| input("app", "main", source);
        let bind_age = |inputs: &[PackageModuleInput]| {
            bind_packages_age(
                inputs,
                "app::main",
                &[PACKAGES_CAPABILITY.into()],
                FrontBudget::WORK_OWNED_64MIB,
                &crate::source::age_component::ComponentScenario {
                    instances: 0,
                    ops: Vec::new(),
                },
            )
        };
        let unused = use_json("use std.json.json_is_valid\nfn main() int { return 1 }");
        let result = bind_age(&[unused]).unwrap();
        assert!(!result.bound.units.contains_key("std::json"));

        let used = use_json(r#"use std.json.json_is_valid
fn main() int {
    if json_is_valid("{}") { return 1 }
    return 0
}"#);
        let result = bind_age(&[used.clone()]).unwrap();
        assert!(result.bound.units.contains_key("std::json"));
        assert!(result.sources.iter().any(|source| source.key == "std::json"));
        assert_eq!(result.grammar_id, result.bound.units["app::main"].grammar_id);
        crate::source::age_package::compile_age_package(
            &[used.clone()],
            "app::main",
            crate::source::age_h0::LegacyWidgetAlias::Accept,
            &[PACKAGES_CAPABILITY.into()],
        ).expect("typecheck and verify the frozen codec in an AGE package");

        let spoofed = input("std", "json", "pub fn json_is_valid(s str) bool { return true }");
        let error = bind_age(&[used, spoofed]).err().expect("reject forged std::json");
        assert_eq!(error.diagnostic.code, super::super::stdlib::STDLIB_RESERVED);
    }

    #[test]
    fn packages_bind_aliases_reexports_types_consts_and_stores() {
        let b = bind(
            &[
                input("lib", "geo", "pub type Point { x int\n y int\n fn sum() int { return .x + .y } }\npub const ORIGIN int = 0\npub fn make(x int, y int) Point { return Point { x: x, y: y } }"),
                input("lib", "facade", "pub use lib.geo.make as mk\npub use lib.geo.Point\nfn hidden() int { return 1 }"),
                input("app", "main", "use lib.facade.mk\nuse lib.facade.Point\nvar count int = 0\nconst BASE int = lib.geo.ORIGIN + 1\npub fn bump() int { count = count + 1\n return count }\nfn main() int { let p = mk(1, 2)\n let n = bump()\n return p.sum() + BASE + count + n }"),
            ],
            "app::main",
        )
        .unwrap();
        // fn/type symbols are package+module qualified; entry main stays `main`.
        assert!(b.origins.contains_key("main"));
        assert!(b.origins.contains_key("p3_libm3_geo_make"));
        assert!(b.type_origins.contains_key("t3_libm3_geo_Point"));
        // globals: two in app::main, one in lib::geo; BASE depends on ORIGIN.
        assert_eq!(b.globals.len(), 3);
        let pos = |s: &str| b.init_order.iter().position(|g| g == s).unwrap();
        assert!(pos("g3_libm3_geo_ORIGIN") < pos("g3_appm4_main_BASE"));
        assert_eq!(
            b.module_init_order,
            vec!["lib::geo".to_string(), "app::main".to_string()]
        );
        assert_eq!(b.module_init_fns["app::main"], "i3_appm4_main");
        // store write rewritten to a set call; reads to get calls.
        let bump = b
            .program
            .items
            .iter()
            .find_map(|i| match i {
                Item::Fn(f) if f.name.name == "p3_appm4_main_bump" => Some(f),
                _ => None,
            })
            .unwrap();
        let Stmt::Let { value, .. } = &bump.body.stmts[0] else {
            panic!("set stmt")
        };
        let ExprKind::Call { callee, .. } = &value.kind else {
            panic!("set call")
        };
        assert_eq!(callee.name, "module.global.set:g3_appm4_main_count");
        assert_eq!(
            b.global_reads["p3_appm4_main_bump"],
            BTreeSet::from(["g3_appm4_main_count".to_string()])
        );
        // main references the aliased cross-package maker.
        assert!(b.references["main"].contains("p3_libm3_geo_make"));
        // every bound symbol relocates to a real source span
        for item in &b.program.items {
            if let Item::Fn(f) = item {
                assert!(b.is_char_boundary(f.name.span.start), "{}", f.name.name);
            }
        }
        // input order / host relocation does not change identity (V-05)
        let b2 = bind(
            &[
                input("app", "main", "use lib.facade.mk\nuse lib.facade.Point\nvar count int = 0\nconst BASE int = lib.geo.ORIGIN + 1\npub fn bump() int { count = count + 1\n return count }\nfn main() int { let p = mk(1, 2)\n let n = bump()\n return p.sum() + BASE + count + n }"),
                input("lib", "facade", "pub use lib.geo.make as mk\npub use lib.geo.Point\nfn hidden() int { return 1 }"),
                input("lib", "geo", "pub type Point { x int\n y int\n fn sum() int { return .x + .y } }\npub const ORIGIN int = 0\npub fn make(x int, y int) Point { return Point { x: x, y: y } }"),
            ],
            "app::main",
        )
        .unwrap();
        assert_eq!(b.input_hash, b2.input_hash);
        // a different package version is a different identity
        let mut v2 = input("lib", "geo", "pub type Point { x int\n y int\n fn sum() int { return .x + .y } }\npub const ORIGIN int = 0\npub fn make(x int, y int) Point { return Point { x: x, y: y } }");
        v2.version = "1.0.1".into();
        let b3 = bind(
            &[
                v2,
                input("lib", "facade", "pub use lib.geo.make as mk\npub use lib.geo.Point\nfn hidden() int { return 1 }"),
                input("app", "main", "use lib.facade.mk\nuse lib.facade.Point\nvar count int = 0\nconst BASE int = lib.geo.ORIGIN + 1\npub fn bump() int { count = count + 1\n return count }\nfn main() int { let p = mk(1, 2)\n let n = bump()\n return p.sum() + BASE + count + n }"),
            ],
            "app::main",
        )
        .unwrap();
        assert_ne!(b.input_hash, b3.input_hash);
    }

    #[test]
    fn packages_monomorphize_record_templates_across_modules_963() {
        // V-G06：模板声明在 lib、实例化在 app（跨模块）；同一实参只合成一个
        // 实例（模板符号派生），实例方法归属实例而非已移除的模板。
        let b = bind(
            &[
                input(
                    "lib",
                    "geo",
                    "pub type Point<T> { x T\n fn get() T { return .x } }\npub fn mk(v int) Point<int> { return Point { x: v } }",
                ),
                input(
                    "app",
                    "main",
                    "use lib.geo.Point\nuse lib.geo.mk\nfn main() int { let q Point<int> = Point { x: 2 }\n let r Point<int> = mk(40)\n return q.get() + r.get() }",
                ),
            ],
            "app::main",
        )
        .unwrap();
        let types: Vec<&String> = b
            .program
            .items
            .iter()
            .filter_map(|i| match i {
                Item::Type(t) => Some(&t.name.name),
                _ => None,
            })
            .collect();
        assert_eq!(types, vec!["t3_libm3_geo_Point_int"], "{types:?}");
        let inst = b
            .program
            .items
            .iter()
            .find_map(|i| match i {
                Item::Type(t) => Some(t),
                _ => None,
            })
            .unwrap();
        assert!(inst.type_params.is_empty());
        assert_eq!(inst.fields.len(), 1);
        assert_eq!(
            inst.methods[0].owner.as_ref().map(|o| o.name.as_str()),
            Some("t3_libm3_geo_Point_int")
        );
        assert_eq!(
            b.type_origins["t3_libm3_geo_Point_int"].2,
            "Point".to_string()
        );
        assert!(b.origins.contains_key("t3_libm3_geo_Point_int.get"));
    }

    #[test]
    fn packages_keep_same_named_templates_of_different_packages_apart_963() {
        // V-G06：两个包各有 `Point<T>`，实例符号由各自模板符号派生，不串。
        let b = bind(
            &[
                input("lib", "geo", "pub type Point<T> { x T }\npub fn origin() int { let p Point<int> = Point { x: 40 }\n return p.x }"),
                input("alt", "geo", "pub type Point<T> { y T }\npub fn other() int { let p Point<int> = Point { y: 2 }\n return p.y }"),
                input("app", "main", "use lib.geo.origin\nuse alt.geo.other\nfn main() int { return origin() + other() }"),
            ],
            "app::main",
        )
        .unwrap();
        let mut types: Vec<String> = b
            .program
            .items
            .iter()
            .filter_map(|i| match i {
                Item::Type(t) => Some(t.name.name.clone()),
                _ => None,
            })
            .collect();
        types.sort();
        assert_eq!(
            types,
            vec![
                "t3_altm3_geo_Point_int".to_string(),
                "t3_libm3_geo_Point_int".to_string()
            ]
        );
    }

    #[test]
    fn packages_reject_wrong_template_arguments_by_module_963() {
        // V-G06：实参个数不符 → 具名拒，且诊断归到出错模块的源坐标。
        let e = bind(
            &[
                input(
                    "lib",
                    "geo",
                    "pub type Point<T> { x T }",
                ),
                input(
                    "app",
                    "main",
                    "use lib.geo.Point\nfn main() int { let p Point<int, bool> = Point { x: 1 }\n return p.x }",
                ),
            ],
            "app::main",
        )
        .unwrap_err();
        assert_eq!(e.module, "app::main", "{e:?}");
        assert_eq!(e.diagnostic.code, "source.unsupported");
        assert!(
            e.diagnostic.message.contains("type argument"),
            "{}",
            e.diagnostic.message
        );
    }

    #[test]
    fn packages_reject_undeclared_type_variables_in_modules_963() {
        // V-G06：非模板里的 `T` 不静默当未知类型放过（具名拒）。
        let e = bind(
            &[input(
                "app",
                "main",
                "pub fn f(x T) int { return 1 }\nfn main() int { return 0 }",
            )],
            "app::main",
        )
        .unwrap_err();
        assert_eq!(e.diagnostic.code, "source.module-symbol", "{e:?}");
        assert!(
            e.diagnostic.message.contains("unknown type `T`"),
            "{}",
            e.diagnostic.message
        );
        // 模板内声明过的类型变量则放行（由包内单态化替换）。
        let b = bind(
            &[input(
                "app",
                "main",
                "pub type Point<T> { x T }\nfn main() int { let p Point<int> = Point { x: 1 }\n return p.x }",
            )],
            "app::main",
        );
        assert!(b.is_ok(), "{b:?}");
    }

    #[test]
    fn packages_reject_private_reexport_init_cycles_and_keep_recursion() {
        // V-02: re-exporting a private type is rejected by name.
        let e = bind(
            &[
                input(
                    "lib",
                    "geo",
                    "type Secret { x int }\npub fn f() int { return 1 }",
                ),
                input(
                    "app",
                    "main",
                    "pub use lib.geo.Secret\nfn main() int { return 1 }",
                ),
            ],
            "app::main",
        )
        .unwrap_err();
        assert_eq!(e.diagnostic.code, "source.module-reexport-private", "{e:?}");
        // V-06: value initialization cycle is named with its members.
        let e = bind(
            &[input(
                "app",
                "main",
                "const A int = B + 1\nconst B int = A + 1\nfn main() int { return A }",
            )],
            "app::main",
        )
        .unwrap_err();
        assert_eq!(e.diagnostic.code, "source.module-init-cycle");
        assert!(
            e.diagnostic.message.contains("app::main.A"),
            "{}",
            e.diagnostic.message
        );
        // indirect cycle through a function is also a cycle
        let e = bind(
            &[input(
                "app",
                "main",
                "const A int = f()\nconst B int = A\nfn f() int { return B }\nfn main() int { return A }",
            )],
            "app::main",
        )
        .unwrap_err();
        assert_eq!(e.diagnostic.code, "source.module-init-cycle");
        // function mutual recursion across modules is legal (not a module cycle)
        let b = bind(
            &[
                input("app", "a", "use app.b.even\npub fn odd(n int) int { if n == 0 { return 0 }\n return even(n - 1) }"),
                input("app", "b", "pub fn even(n int) int { if n == 0 { return 1 }\n return app.a.odd(n - 1) }"),
                input("app", "main", "use app.a.odd\nfn main() int { return odd(5) }"),
            ],
            "app::main",
        );
        // note: `use app.b.even` from a and `app.a.odd` from b is a USE edge only from a -> b;
        // b's qualified call does not add a module edge, so the graph stays acyclic.
        assert!(b.is_ok(), "{b:?}");
        // but a use-edge cycle is still rejected
        let e = bind(
            &[
                input(
                    "app",
                    "a",
                    "use app.b.even\npub fn odd() int { return even() }",
                ),
                input(
                    "app",
                    "b",
                    "use app.a.odd\npub fn even() int { return odd() }",
                ),
                input(
                    "app",
                    "main",
                    "use app.a.odd\nfn main() int { return odd() }",
                ),
            ],
            "app::main",
        )
        .unwrap_err();
        assert_eq!(e.diagnostic.code, "source.module-cycle");
    }

    #[test]
    fn packages_reject_private_access_const_assign_store_export_and_templates() {
        for (lib, app, code) in [
            (
                "fn hidden() int { return 1 }",
                "fn main() int { return lib.x.hidden() }",
                "source.module-private",
            ),
            (
                "pub const K int = 1",
                "fn main() int { return lib.x.K() }",
                "source.module-symbol",
            ),
            (
                "var s int = 1\npub fn f() int { return s }",
                "use lib.x.s\nfn main() int { return s }",
                "source.module-private",
            ),
            (
                "pub const K int = 1",
                "use lib.x.K\nfn main() int { K = 2\n return K }",
                "source.module-const-assign",
            ),
            (
                "pub fn f<T>(x T) T { return x }",
                "fn main() int { return 1 }",
                "source.module-templates",
            ),
            (
                "pub fn f() int { return 1 }",
                "use lib.x.f\nfn main() int { return f }",
                "source.module-symbol",
            ),
            (
                "pub fn f() int { return 1 }",
                "use lib.x.f.g\nfn main() int { return 1 }",
                "source.module-path",
            ),
            (
                "pub fn f() int { return 1 }",
                "use lib.x.f\nfn f() int { return 2 }\nfn main() int { return f() }",
                "source.module-duplicate-declaration",
            ),
        ] {
            let e = bind(
                &[input("lib", "x", lib), input("app", "main", app)],
                "app::main",
            )
            .unwrap_err();
            assert_eq!(e.diagnostic.code, code, "{lib} / {app}: {e:?}");
        }
        // same-name private symbols in two packages stay isolated (V-01)
        let b = bind(
            &[
                input(
                    "one",
                    "m",
                    "fn helper() int { return 1 }\npub fn get() int { return helper() }",
                ),
                input(
                    "two",
                    "m",
                    "fn helper() int { return 2 }\npub fn get() int { return helper() }",
                ),
                input(
                    "app",
                    "main",
                    "fn main() int { return one.m.get() + two.m.get() }",
                ),
            ],
            "app::main",
        )
        .unwrap();
        assert!(b.origins.contains_key("p3_onem1_m_helper"));
        assert!(b.origins.contains_key("p3_twom1_m_helper"));
        assert_eq!(
            b.references["p3_onem1_m_get"],
            BTreeSet::from(["p3_onem1_m_helper".to_string()])
        );
        assert_eq!(
            b.references["p3_twom1_m_get"],
            BTreeSet::from(["p3_twom1_m_helper".to_string()])
        );
    }

    /// PLAN-945：冻结 stdlib 包的身份保留与 i64 公共族具名未支持。
    #[test]
    fn std_package_identity_is_reserved_and_i64_family_is_named_unwired() {
        // 合法：真实冻结切片 + 消费者正常绑定。
        let mut inputs = super::super::stdlib::stdlib_inputs();
        inputs.push(input(
            "app",
            "main",
            "use std.math.square
use std.text.byte_len
fn main() int { return square(3) + byte_len(\"A中😀\") }",
        ));
        let b = bind(&inputs, "app::main").unwrap();
        assert!(b.origins.contains_key("p3_stdm4_math_square"));
        assert!(b.origins.contains_key("p3_stdm4_text_byte_len"));

        // V-03 负控：`use std.math.min` 先于调用具名拒绝（i64 公共 API）。
        // （先给完整冻结切片，再触具名未支持；部分/伪造 `std` 输入在下面
        // 的身份保留腿单独覆盖。）
        let mut full = super::super::stdlib::stdlib_inputs();
        full.push(input(
            "app",
            "main",
            "use std.math.min
fn main() int { return min(1, 2) }",
        ));
        let e = bind(&full, "app::main").unwrap_err();
        assert_eq!(
            e.diagnostic.code, "ace.stdlib-unwired",
            "{}",
            e.diagnostic.message
        );
        assert!(
            e.diagnostic.message.contains("i64"),
            "{}",
            e.diagnostic.message
        );

        // 限定调用同样具名拒绝（无需 use）。
        let mut full = super::super::stdlib::stdlib_inputs();
        full.push(input(
            "app",
            "main",
            "fn main() int { return std.math.abs(-5) }",
        ));
        let e = bind(&full, "app::main").unwrap_err();
        assert_eq!(e.diagnostic.code, "ace.stdlib-unwired");

        // 身份保留：非逐字节同源的 `std` 输入直接拒绝。
        let e = bind(
            &[
                input(
                    "std",
                    "math",
                    "pub fn square(x int) int { return x * x + 1 }",
                ),
                input("app", "main", "fn main() int { return 1 }"),
            ],
            "app::main",
        )
        .unwrap_err();
        assert_eq!(e.diagnostic.code, "ace.stdlib-reserved");

        // 用户自有 min 不受影响（自有包名/自有签名）。
        let b = bind(
            &[input(
                "app",
                "main",
                "fn min(a int, b int) int { if (a < b) { return a }
 return b }
fn main() int { return min(3, 5) }",
            )],
            "app::main",
        )
        .unwrap();
        assert!(b.origins.contains_key("p3_appm4_main_min"));

        // 普通拼写错误仍走 source.module-symbol（非 i64 族不冒具名）。
        let mut full = super::super::stdlib::stdlib_inputs();
        full.push(input(
            "app",
            "main",
            "use std.math.squre
fn main() int { return 1 }",
        ));
        let e = bind(&full, "app::main").unwrap_err();
        assert_eq!(e.diagnostic.code, "source.module-symbol");
    }

    /// PLAN-1366 (T-02 / V-01, V-02, V-05): stateless same-name modules across
    /// packages bind to distinct `unit_key`/`fn_symbol` keys regardless of input
    /// order; indirect private re-exports and fake private `JsonEncodable` specs
    /// fail with their declaring module identity while adjacent public items work.
    #[test]
    fn plan1366_stateless_package_identity_and_visibility_controls() {
        assert_eq!(unit_key("one", "values"), "one::values");
        assert_eq!(unit_key("two", "values"), "two::values");
        assert_eq!(
            fn_symbol("one", "values", "val", "app::main"),
            "p3_onem6_values_val"
        );
        assert_eq!(
            fn_symbol("two", "values", "val", "app::main"),
            "p3_twom6_values_val"
        );

        let inputs = vec![
            input("one", "values", "pub fn val() int { return 4 }"),
            input("two", "values", "pub fn val() int { return 2 }"),
            input(
                "app",
                "main",
                "use one.values.val as first\nuse two.values.val as second\nfn main() int { return first() * 10 + second() }",
            ),
        ];
        let b1 = bind(&inputs, "app::main").unwrap();
        let mut reversed = inputs.clone();
        reversed.reverse();
        let b2 = bind(&reversed, "app::main").unwrap();
        assert_eq!(b1.input_hash, b2.input_hash);
        assert_eq!(
            b1.origins.get("p3_onem6_values_val"),
            Some(&("one".into(), "values".into(), "val".into()))
        );
        assert_eq!(
            b1.origins.get("p3_twom6_values_val"),
            Some(&("two".into(), "values".into(), "val".into()))
        );

        // Indirect private re-export through an alias is rejected as
        // `source.module-reexport-private` on the facade module, never falling
        // back to `std` or `app::main`.
        let e = bind(
            &[
                input("lib", "inner", "fn hidden() int { return 9 }"),
                input("mid", "facade", "pub use lib.inner.hidden as exposed"),
                input(
                    "app",
                    "main",
                    "use mid.facade.exposed\nfn main() int { return exposed() }",
                ),
            ],
            "app::main",
        )
        .unwrap_err();
        assert_eq!(e.diagnostic.code, "source.module-reexport-private", "{e:?}");
        assert_eq!(e.module, "mid::facade");

        let e_sorted = bind(
            &[
                input("lib", "inner", "fn hidden() int { return 9 }"),
                input("a_mid", "facade", "pub use lib.inner.hidden as exposed"),
                input(
                    "app",
                    "main",
                    "use a_mid.facade.exposed\nfn main() int { return exposed() }",
                ),
            ],
            "app::main",
        )
        .unwrap_err();
        assert_eq!(e_sorted.diagnostic.code, e.diagnostic.code);
        assert_eq!(e_sorted.module, "a_mid::facade");

        // User-private `spec JsonEncodable` in `fake::json` cannot be imported
        // on the ordinary Auto face (`source.module-private` anchored at `app::main`
        // naming `fake::json.JsonEncodable`), while adjacent `pub type Helper` binds.
        let fake_priv = bind_auto(
            &[
                input(
                    "fake",
                    "json",
                    "spec JsonEncodable {\n    fn json_encode() Str\n}\npub type Helper {\n    x int\n}",
                ),
                input(
                    "app",
                    "main",
                    "use fake.json.JsonEncodable\nfn main() int { return 1 }",
                ),
            ],
            "app::main",
        )
        .unwrap_err();
        assert_eq!(fake_priv.diagnostic.code, "source.module-private", "{fake_priv:?}");
        assert!(
            fake_priv.diagnostic.message.contains("fake::json.JsonEncodable"),
            "{fake_priv:?}"
        );
        assert_eq!(fake_priv.module, "app::main");
        assert!(fake_priv.diagnostic.span.start < fake_priv.diagnostic.span.end);

        let fake_adj = bind_auto(
            &[
                input(
                    "fake",
                    "json",
                    "spec JsonEncodable {\n    fn json_encode() Str\n}\npub type Helper {\n    x int\n}",
                ),
                input(
                    "app",
                    "main",
                    "use fake.json.Helper\nfn main() int {\n    let h = Helper { x: 42 }\n    return h.x\n}",
                ),
            ],
            "app::main",
        )
        .unwrap();
        assert!(fake_adj.type_origins.contains_key("t4_fakem4_json_Helper"));

        // Minimal package with only one needed `pub` export: stripping `pub`
        // rejects only that item (`source.module-private`), leaving adjacent
        // `pub` declarations unaffected.
        let stripped = bind_auto(
            &[
                input(
                    "app",
                    "model",
                    "type Item {\n    qty int\n}\npub fn ok() int { return 42 }",
                ),
                input(
                    "app",
                    "main",
                    "use model.Item\nuse model.ok\nfn main() int { return ok() }",
                ),
            ],
            "app::main",
        )
        .unwrap_err();
        assert_eq!(stripped.diagnostic.code, "source.module-private", "{stripped:?}");
        assert!(stripped.diagnostic.message.contains("app::model.Item"), "{stripped:?}");

        let adj_only = bind_auto(
            &[
                input(
                    "app",
                    "model",
                    "type Item {\n    qty int\n}\npub fn ok() int { return 42 }",
                ),
                input(
                    "app",
                    "main",
                    "use model.ok\nfn main() int { return ok() }",
                ),
            ],
            "app::main",
        )
        .unwrap();
        assert!(adj_only.origins.contains_key("p3_appm5_model_ok"));
    }
}

// ---------------------------------------------------------------------------
// PLAN-1043（T-02/T-03/T-04）：provider 装配入口 + `#in` 求值 + 语义合并
// ---------------------------------------------------------------------------

/// PLAN-1043（T-04）：装配绑定冷入口——公共源 + 所选实现层 + 显式上下文。
/// 选择/相容/存在性由宿主经 [`select_provider_source`] 完成后以
/// `input.provider` 传入；此处重验选择与 ctx 一致（不信任手工拼装）。
#[allow(clippy::too_many_arguments)]
pub fn bind_packages_assembled(
    inputs: &[PackageModuleInput],
    entry: &str,
    caps: &[String],
    budget: FrontBudget,
    ctx: &super::provider_sources::PackageAssemblyContext,
) -> Result<BoundPackages, PackageDiagnostic> {
    let zero = Span { start: 0, end: 0 };
    if !caps.iter().any(|c| c == super::IN_CAPABILITY) {
        return Err(fail(
            entry,
            "source.assembly.context",
            "assembled packages require the ac.source.cte.in/v1 capability",
            zero,
        ));
    }
    let mut units = BTreeMap::new();
    let mut impls: BTreeMap<String, PackageImplSyntax> = BTreeMap::new();
    let mut total = 0usize;
    for input in inputs {
        let key = unit_key(&input.package, &input.id);
        let layer_len = input.provider.as_ref().map(|l| l.source.len()).unwrap_or(0);
        total = total
            .checked_add(input.source.len() + layer_len)
            .ok_or_else(|| fail(&key, "source.resource", "module input byte budget", zero))?;
        if total > budget.work_bytes {
            return Err(fail(
                &key,
                "source.resource",
                "module input byte budget",
                zero,
            ));
        }
        if !valid_package(&input.package)
            || !valid_version(&input.version)
            || !valid_id(&input.id)
            || units.contains_key(&key)
        {
            return Err(fail(
                &key,
                "source.module-identity",
                "invalid or duplicate package/module identity",
                zero,
            ));
        }
        // PLAN-945：包名 `std` 保留给冻结公共标准库切片（冻结面不带层）。
        if input.package == super::stdlib::STDLIB_PACKAGE
            && (!super::stdlib::is_frozen_std_module(&input.id, &input.version, &input.source)
                || input.provider.is_some())
        {
            return Err(fail(
                &key,
                super::stdlib::STDLIB_RESERVED,
                "package name `std` is reserved for the frozen ACE stdlib slice (PLAN-945)",
                zero,
            ));
        }
        let syntax = parse_package_source(&input.source, caps, budget).map_err(|mut ds| {
            PackageDiagnostic {
                module: key.clone(),
                function: None,
                diagnostic: ds.remove(0),
            }
        })?;
        if let Some(layer) = &input.provider {
            let isyntax = parse_package_source(&layer.source, caps, budget).map_err(|mut ds| {
                PackageDiagnostic {
                    module: key.clone(),
                    function: None,
                    diagnostic: ds.remove(0),
                }
            })?;
            impls.insert(
                key.clone(),
                PackageImplSyntax {
                    layer: layer.clone(),
                    syntax: isyntax,
                },
            );
        }
        units.insert(key, syntax);
    }
    bind_package_syntax_assembled(inputs, entry, caps, budget, units, impls, ctx)
}

/// PLAN-972（T-02）：装配 aggregates 域的包绑定入口（公共+所选实现+#in
/// 求值，全部模块以 packages-aggregates-ct 裁剪解析）。`std` 只认冻结身份
/// （plain 切片无层，或装配标准库集含层逐字节核）；冷/恢复共用。
pub fn bind_packages_assembled_aggregates(
    inputs: &[PackageModuleInput],
    entry: &str,
    caps: &[String],
    budget: FrontBudget,
    ctx: &super::provider_sources::PackageAssemblyContext,
) -> Result<BoundPackages, PackageDiagnostic> {
    bind_packages_assembled_aggregates_inner(inputs, entry, caps, budget, ctx, None)
}

/// PLAN-1247 T-03: opt-in package-level `use.rs` / `use.c` binding entrypoint
/// with an explicitly admitted `AdmittedForeign` provider.
pub fn bind_packages_assembled_aggregates_with_foreign(
    inputs: &[PackageModuleInput],
    entry: &str,
    caps: &[String],
    budget: FrontBudget,
    ctx: &super::provider_sources::PackageAssemblyContext,
    foreign: &ace_foreign_contract::manual::AdmittedForeign,
) -> Result<BoundPackages, PackageDiagnostic> {
    bind_packages_assembled_aggregates_inner(inputs, entry, caps, budget, ctx, Some(foreign))
}

fn extract_foreign_use_headers(src: &str) -> (String, Vec<crate::source::ast::UseRsItem>) {
    let mut sanitized = String::with_capacity(src.len());
    let mut items = Vec::new();
    let mut offset = 0usize;
    for chunk in src.split_inclusive('\n') {
        let (body, eol) = if let Some(b) = chunk.strip_suffix("\r\n") {
            (b, "\r\n")
        } else if let Some(b) = chunk.strip_suffix('\n') {
            (b, "\n")
        } else {
            (chunk, "")
        };
        let lead_ws = body.len() - body.trim_start().len();
        let trimmed = body.trim();
        let parsed = if let Some(rest) = trimmed.strip_prefix("use.rs ") {
            Some(("rs", rest.trim()))
        } else if let Some(rest) = trimmed.strip_prefix("use.c ") {
            Some(("c", rest.trim()))
        } else {
            None
        };
        if let Some((lang, rest)) = parsed {
            if !rest.is_empty() && !rest.chars().any(char::is_whitespace) {
                let name = rest
                    .trim_start_matches('<')
                    .trim_end_matches('>')
                    .trim()
                    .to_string();
                let prov_rel = body.rfind(rest).unwrap_or(lead_ws);
                let prov_start = offset + prov_rel;
                let prov_end = prov_start + rest.len();
                items.push(crate::source::ast::UseRsItem {
                    lang: lang.to_string(),
                    provider: Ident {
                        name,
                        span: Span {
                            start: prov_start,
                            end: prov_end,
                        },
                    },
                    span: Span {
                        start: offset + lead_ws,
                        end: offset + lead_ws + trimmed.len(),
                    },
                });
                for _ in 0..body.len() {
                    sanitized.push(' ');
                }
                sanitized.push_str(eol);
                offset += chunk.len();
                continue;
            }
        }
        sanitized.push_str(chunk);
        offset += chunk.len();
    }
    (sanitized, items)
}

fn bind_packages_assembled_aggregates_inner(
    inputs: &[PackageModuleInput],
    entry: &str,
    caps: &[String],
    budget: FrontBudget,
    ctx: &super::provider_sources::PackageAssemblyContext,
    foreign: Option<&ace_foreign_contract::manual::AdmittedForeign>,
) -> Result<BoundPackages, PackageDiagnostic> {
    let zero = Span { start: 0, end: 0 };
    if !caps.iter().any(|c| c == super::IN_CAPABILITY) {
        return Err(fail(
            entry,
            "source.assembly.context",
            "assembled packages require the ac.source.cte.in/v1 capability",
            zero,
        ));
    }
    let mut units = BTreeMap::new();
    let mut impls: BTreeMap<String, PackageImplSyntax> = BTreeMap::new();
    let mut total = 0usize;
    for input in inputs {
        let key = unit_key(&input.package, &input.id);
        let layer_len = input.provider.as_ref().map(|l| l.source.len()).unwrap_or(0);
        total = total
            .checked_add(input.source.len() + layer_len)
            .ok_or_else(|| fail(&key, "source.resource", "module input byte budget", zero))?;
        if total > budget.work_bytes {
            return Err(fail(
                &key,
                "source.resource",
                "module input byte budget",
                zero,
            ));
        }
        if !valid_package(&input.package)
            || !valid_version(&input.version)
            || !valid_id(&input.id)
            || units.contains_key(&key)
        {
            return Err(fail(
                &key,
                "source.module-identity",
                "invalid or duplicate package/module identity",
                zero,
            ));
        }
        // PLAN-945/972：`std` 保留——本线认 plain 冻结切片（无层）或装配
        // 标准库集冻结身份（含层逐字节核）；仓外来源拒绝。
        if input.package == super::stdlib::STDLIB_PACKAGE
            && !(input.provider.is_none()
                && super::stdlib::is_frozen_std_module(&input.id, &input.version, &input.source))
            && !super::stdlib::is_frozen_std_assembled_module(
                &input.id,
                &input.version,
                &input.source,
                input
                    .provider
                    .as_ref()
                    .map(|l| (&l.kind, l.source.as_str())),
            )
            // PLAN-973：系统库装配集（同包名 lane 分离；仓外来源拒绝）。
            && !super::stdlib::is_frozen_std_sys_module(
                &input.id,
                &input.version,
                &input.source,
            )
        {
            return Err(fail(
                &key,
                super::stdlib::STDLIB_RESERVED,
                "package name `std` is reserved for the frozen ACE stdlib identities (PLAN-945/972)",
                zero,
            ));
        }
        let syntax = if foreign.is_some() {
            let (sanitized, foreign_uses) = extract_foreign_use_headers(&input.source);
            let mut s = super::parse_package_source_aggregates_ct(&sanitized, caps, budget)
                .map_err(|mut ds| PackageDiagnostic {
                    module: key.clone(),
                    function: None,
                    diagnostic: ds.remove(0),
                })?;
            if !foreign_uses.is_empty() {
                s.program
                    .items
                    .splice(0..0, foreign_uses.into_iter().map(Item::UseRs));
                s.source_hash = crate::runtime_contract::sha256_hex(input.source.as_bytes());
            }
            s
        } else if input.package == super::stdlib::STDLIB_PACKAGE && input.provider.is_none() {
            type FrozenStdKey = (String, String, String, Vec<String>, usize, usize);
            thread_local! {
                static FROZEN_STD_SYNTAX_CACHE: std::cell::RefCell<
                    std::collections::HashMap<FrozenStdKey, PackageSyntax>,
                > = std::cell::RefCell::new(std::collections::HashMap::new());
            }
            let cache_key: FrozenStdKey = (
                input.id.clone(),
                input.version.clone(),
                crate::runtime_contract::sha256_hex(input.source.as_bytes()),
                caps.to_vec(),
                budget.work_bytes,
                budget.max_parse_depth,
            );
            let cached = FROZEN_STD_SYNTAX_CACHE.with(|c| c.borrow().get(&cache_key).cloned());
            if let Some(s) = cached {
                s
            } else {
                let parsed = super::parse_package_source_aggregates_ct(&input.source, caps, budget)
                    .map_err(|mut ds| PackageDiagnostic {
                        module: key.clone(),
                        function: None,
                        diagnostic: ds.remove(0),
                    })?;
                FROZEN_STD_SYNTAX_CACHE.with(|c| {
                    c.borrow_mut().insert(cache_key, parsed.clone());
                });
                parsed
            }
        } else {
            super::parse_package_source_aggregates_ct(&input.source, caps, budget).map_err(
                |mut ds| PackageDiagnostic {
                    module: key.clone(),
                    function: None,
                    diagnostic: ds.remove(0),
                },
            )?
        };
        if let Some(layer) = &input.provider {
            let isyntax = super::parse_package_source_aggregates_ct(&layer.source, caps, budget)
                .map_err(|mut ds| PackageDiagnostic {
                    module: key.clone(),
                    function: None,
                    diagnostic: ds.remove(0),
                })?;
            impls.insert(
                key.clone(),
                PackageImplSyntax {
                    layer: layer.clone(),
                    syntax: isyntax,
                },
            );
        }
        units.insert(key, syntax);
    }
    bind_package_syntax_assembled_aggregates_inner(
        inputs, entry, caps, budget, units, impls, ctx, foreign,
    )
}

/// PLAN-972（T-02）：装配 aggregates 线的已解析输入绑定（恢复/再编译共用；
/// 与 [`bind_package_syntax_assembled`] 同一装配语义，aggregates 裁剪面）。
pub fn bind_package_syntax_assembled_aggregates(
    inputs: &[PackageModuleInput],
    entry: &str,
    caps: &[String],
    budget: FrontBudget,
    units: BTreeMap<String, PackageSyntax>,
    impls: BTreeMap<String, PackageImplSyntax>,
    ctx: &super::provider_sources::PackageAssemblyContext,
) -> Result<BoundPackages, PackageDiagnostic> {
    bind_package_syntax_assembled_aggregates_inner(
        inputs, entry, caps, budget, units, impls, ctx, None,
    )
}

fn bind_package_syntax_assembled_aggregates_inner(
    inputs: &[PackageModuleInput],
    entry: &str,
    caps: &[String],
    budget: FrontBudget,
    units: BTreeMap<String, PackageSyntax>,
    impls: BTreeMap<String, PackageImplSyntax>,
    ctx: &super::provider_sources::PackageAssemblyContext,
    foreign: Option<&ace_foreign_contract::manual::AdmittedForeign>,
) -> Result<BoundPackages, PackageDiagnostic> {
    let mut bound = bind_package_syntax_inner(
        inputs,
        entry,
        caps,
        budget,
        units,
        impls,
        Some(ctx),
        Faces::AggregatesCt,
        None,
        foreign,
    )?;
    omit_unrequested_wide_conversions(&mut bound);
    Ok(bound)
}

// Some assembled consumers lower every function, including declarations
// the application never calls. Link the AV wide conversion family only
// when the resolved package graph imports or references it.
fn omit_unrequested_wide_conversions(bound: &mut BoundPackages) {
    use super::stdlib::STDLIB_PACKAGE;

    let module = unit_key(STDLIB_PACKAGE, "conv");
    if bound.entry == module || !bound.units.contains_key(&module) {
        return;
    }

    const NAMES: [&str; 3] = ["parse_u64", "from_u64", "digits_of_u64"];
    let symbols = NAMES.map(|name| fn_symbol(STDLIB_PACKAGE, "conv", name, &bound.entry));
    let referenced = bound.references.iter().any(|(owner, targets)| {
        !symbols.contains(owner) && symbols.iter().any(|symbol| targets.contains(symbol))
    });
    let imported = bound.units.values().flat_map(|unit| &unit.imports).any(|import| {
        matches!(import.path.as_slice(), [package, module, name]
            if package == STDLIB_PACKAGE && module == "conv" && NAMES.contains(&name.as_str()))
    });
    if referenced || imported {
        return;
    }

    bound
        .program
        .items
        .retain(|item| !matches!(item, Item::Fn(function) if symbols.contains(&function.name.name)));
    for symbol in symbols {
        bound.origins.remove(&symbol);
        bound.references.remove(&symbol);
        bound.global_reads.remove(&symbol);
        bound.binding_walks.remove(&symbol);
    }
}

/// 编译期标量值（与 source-cte `CtValue` 同域：i32/bool）。
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum CtVal {
    I32(i32),
    Bool(bool),
}

/// `#in` 求值的落位产物（按源序收集；槽位由调用方回插）。
#[derive(Default)]
struct CtLanded {
    imports: Vec<PackageImport>,
    decls: Vec<(Item, bool)>,
    requires: Vec<PackageRequire>,
}

/// 绑定名重复诊断（首个重复对；无重复 → None）。
fn duplicate_import_diag(key: &str, imports: &[PackageImport]) -> Option<PackageDiagnostic> {
    let mut seen: BTreeSet<&str> = BTreeSet::new();
    for i in imports {
        let name = i.bound_name();
        if !seen.insert(name) {
            return Some(fail(
                key,
                "source.module-duplicate-import",
                format!("duplicate imported name `{name}`"),
                i.span,
            ));
        }
    }
    None
}

/// 一个模块的语义装配：#in 求值（公共/实现两文件的 ct_ins）→ 公共 bodyless
/// 需求由实现同签名 fn 填充 → 实现私有 helper 保留 → 导入/导出/声明面更新。
/// 每文件 span/CST 独立保留；实现项按实现段偏移预平移（walk 的统一模块
/// 偏移随后正确落位）。重复实现/签名不符/缺实现/未选臂错误均在此具名拒。
#[allow(clippy::too_many_lines)]
fn assemble_unit(
    key: &str,
    public: PackageSyntax,
    impl_syntax: Option<PackageImplSyntax>,
    ctx: Option<&super::provider_sources::PackageAssemblyContext>,
    _entry: &str,
) -> Result<PackageSyntax, PackageDiagnostic> {
    let zero = Span { start: 0, end: 0 };
    let needs_ctx = !public.requires.is_empty()
        || !public.ct_items.is_empty()
        || impl_syntax
            .as_ref()
            .is_some_and(|i| !i.syntax.requires.is_empty() || !i.syntax.ct_items.is_empty())
        || impl_syntax.is_some();
    if needs_ctx && ctx.is_none() {
        return Err(fail(
            key,
            "source.assembly.context",
            "`#in`/`pub spec fn`/provider layers require an explicit assembly context (backend/provider/target)",
            zero,
        ));
    }
    // 选择一致性重验（impl 层必须在 ctx 的选择下唯一可推导）。
    if let (Some(is), Some(ctx)) = (&impl_syntax, ctx) {
        let module = split_key(key).1;
        let empty = BTreeSet::new();
        let candidates = ctx.available.get(module).unwrap_or(&empty);
        let sel = super::provider_sources::select_provider_source(
            module,
            candidates,
            ctx.backend,
            ctx.provider,
            ctx.target,
        )
        .map_err(|e| fail(key, e.code(), e.message(), zero))?;
        if sel.provider != Some(is.layer.kind) {
            return Err(fail(
                key,
                "assembly.provider-selection-mismatch",
                format!(
                    "the selected implementation layer `{}` does not match the context selection for this module",
                    is.layer.kind.label()
                ),
                zero,
            ));
        }
    }

    let facts = ctx.map(|c| c.sys_facts()).unwrap_or_default();
    // 公共文件项位 CT 选择求值 + 槽位回插（`#in` 与独立 `#if/#is/#for`）。
    let mut items = public.program.items;
    let mut imports = public.imports.clone();
    let mut landed_requires = Vec::new();
    let mut extra = 0usize;
    for ct_item in &public.ct_items {
        let landed = eval_ct_item(key, ct_item, &facts, &BTreeMap::new())?;
        let at = (ct_item.decl_slot + extra).min(items.len());
        let n = landed.decls.len();
        items.splice(at..at, landed.decls.into_iter().map(|(i, _)| i));
        extra += n;
        let imp_at = ct_item.import_slot.min(imports.len());
        imports.splice(imp_at..imp_at, landed.imports.clone());
        landed_requires.extend(landed.requires);
    }
    // R1（复审修复）：#in 落位 use 与公共/其他落位 use 的绑定名全局去重
    // ——含公共 use 位于 #in 之后的对撞（投影期只查 plain-vs-plain）。
    if let Some(d) = duplicate_import_diag(key, &imports) {
        return Err(d);
    }
    let mut all_requires = public.requires.clone();
    all_requires.extend(landed_requires);

    // 实现文件：#in 求值（同事实）+ 项/导入提取 + 段偏移预平移。
    let mut impl_items: Vec<Item> = Vec::new();
    let mut impl_imports: Vec<PackageImport> = Vec::new();
    if let Some(is) = &impl_syntax {
        let delta = public.pieces.first().map(|p| p.source.len()).unwrap_or(0) + 1;
        // Only the public source's annotations survive provider assembly.
        // Do not silently erase a generator on a provider implementation.
        if let Some(attr) = is
            .syntax
            .source_metadata
            .annotations
            .iter()
            .find(|a| crate::source::cst::is_record_transform(&a.kind))
        {
            return Err(fail(
                key,
                "source.attribute-position",
                "record generation requires the ordinary module source",
                attr.span,
            ));
        }
        let mut iitems = is.syntax.program.items.clone();
        let mut iimports = is.syntax.imports.clone();
        let mut iextra = 0usize;
        for ct_item in &is.syntax.ct_items {
            let landed = eval_ct_item(key, ct_item, &facts, &BTreeMap::new())?;
            let at = (ct_item.decl_slot + iextra).min(iitems.len());
            let n = landed.decls.len();
            iitems.splice(at..at, landed.decls.into_iter().map(|(i, _)| i));
            iextra += n;
            let imp_at = ct_item.import_slot.min(iimports.len());
            iimports.splice(imp_at..imp_at, landed.imports.clone());
            if let Some(d) = duplicate_import_diag(key, &iimports) {
                return Err(d);
            }
            if !landed.requires.is_empty() {
                return Err(fail(
                    key,
                    "source.assembly.impl-item",
                    "implementation layers cannot declare further `pub spec fn` requirements",
                    landed.requires[0].span,
                ));
            }
        }
        if !is.syntax.requires.is_empty() {
            return Err(fail(
                key,
                "source.assembly.impl-item",
                "implementation layers cannot declare `pub spec fn` requirements",
                is.syntax.requires[0].span,
            ));
        }
        for item in iitems {
            impl_items.push(shift_item(item, delta));
        }
        impl_imports = iimports;
    }

    // ---- 需求填充/重复实现/私有 helper ----
    let mut unfilled: BTreeMap<String, PackageRequire> = all_requires
        .iter()
        .map(|r| (r.name.clone(), r.clone()))
        .collect();
    let public_fn_names: BTreeSet<String> = items
        .iter()
        .filter_map(|i| match i {
            Item::Fn(f) => Some(f.name.name.clone()),
            _ => None,
        })
        .collect();
    let mut exports = public.exports.clone();
    let mut type_exports = public.type_exports.clone();
    let mut const_exports = public.const_exports.clone();
    let mut declarations = public.declarations.clone();
    for item in impl_items.iter() {
        match item {
            // PLAN-967 F0: impl segments never carry the frontdoor item.
            // PLAN-968: nor task declarations (single-module scheduler face).
            Item::UseRs(_) | Item::UsePy(_) | Item::Task(_) | Item::Node(_) | Item::ExternType(_) => {}
            Item::Fn(f) => {
                let name = f.name.name.clone();
                if let Some(req) = unfilled.remove(&name) {
                    if !require_signature_matches(&req, f) {
                        return Err(fail(
                            key,
                            "source.assembly.signature",
                            format!(
                                "implementation of `{name}` does not match the public declaration (arity/param types/modes/return)"
                            ),
                            req.span,
                        ));
                    }
                    exports.insert(name.clone());
                    declarations.insert(name, f.name.span);
                } else if public_fn_names.contains(&name) {
                    return Err(fail(
                        key,
                        "source.assembly.duplicate-implementation",
                        format!("`{name}` already has a body in the public source; the implementation layer cannot provide a second one"),
                        f.name.span,
                    ));
                }
                // 其余 = 模块私有 helper（模块内可见，不入导出面）。
            }
            Item::Type(_) | Item::Const(_) | Item::Store(_) => {
                return Err(fail(
                    key,
                    "source.assembly.impl-item",
                    "implementation layers carry function bodies and private helpers only (types/constants stay in the public source)",
                    zero,
                ));
            }
            Item::Enum(_) => unreachable!("enum rejected in packages binding"),
        }
    }
    if !unfilled.is_empty() {
        let (name, req) = unfilled
            .iter()
            .next()
            .map(|(k, v)| (k.clone(), v.clone()))
            .expect("non-empty unfilled set");
        let provider_note = match (&impl_syntax, ctx) {
            (Some(is), _) => format!(
                "the selected `{}` source provides no matching body",
                is.layer.kind.label()
            ),
            (None, Some(c)) => format!(
                "no provider implementation layer was selected (context: backend {}, provider {})",
                c.backend.label(),
                c.provider.label()
            ),
            (None, None) => "no provider implementation layer was selected".to_string(),
        };
        return Err(fail(
            key,
            "source.assembly.missing-implementation",
            format!("public operation `{name}` has no implementation: {provider_note}"),
            req.span,
        ));
    }

    // ---- 项位 CT 选择落位声明导出面回填（需求填充之外：落位的 pub fn/type/const）。
    {
        // 重放公共 ct_items 落位声明（求值已做过；此处只需导出面/声明表登记，
        // 走同一求值保持一致性）。
        for ct_item in &public.ct_items {
            if let Ok(landed) = eval_ct_item(key, ct_item, &facts, &BTreeMap::new()) {
                for (item, is_pub) in landed.decls {
                    if !is_pub {
                        continue;
                    }
                    match &item {
                        Item::Fn(f) => {
                            exports.insert(f.name.name.clone());
                            declarations.insert(f.name.name.clone(), f.name.span);
                        }
                        Item::Type(t) => {
                            exports.insert(t.name.name.clone());
                            type_exports.insert(t.name.name.clone());
                            declarations.insert(t.name.name.clone(), t.name.span);
                        }
                        Item::Const(c) => {
                            exports.insert(c.name.name.clone());
                            const_exports.insert(c.name.name.clone());
                            declarations.insert(c.name.name.clone(), c.name.span);
                        }
                        _ => {}
                    }
                }
                for imp in landed.imports {
                    if imp.reexport {
                        exports.insert(imp.bound_name().to_string());
                    }
                }
            }
        }
    }

    // ---- 导入合并（#in 落位已在 imports；实现层导入追加 + 重名拒）。
    let mut bound_names: BTreeSet<String> =
        imports.iter().map(|i| i.bound_name().to_string()).collect();
    for imp in &impl_imports {
        let bound = imp.bound_name().to_string();
        if !bound_names.insert(bound.clone()) {
            return Err(fail(
                key,
                "source.module-duplicate-import",
                format!("duplicate imported name `{bound}`"),
                imp.span,
            ));
        }
        if imp.reexport {
            exports.insert(bound);
        }
        imports.push(imp.clone());
    }

    // 实现项追加到模块项集合（已按段偏移预平移；walk 统一再加模块偏移）。
    items.extend(impl_items);

    let mut pieces = public.pieces.clone();
    let mut source_hash = public.source_hash.clone();
    if let Some(is) = &impl_syntax {
        pieces.extend(is.syntax.pieces.clone());
        source_hash = crate::runtime_contract::sha256_hex(
            format!(
                "{}|{}|{}",
                public.source_hash,
                is.layer.kind.label(),
                is.syntax.source_hash
            )
            .as_bytes(),
        );
    }
    // PLAN-966（T-02）：语句级 CT 折叠——显式目标事实在装配上下文可得，
    // 未选分支不落任何语句；折叠后 resolve/HIR 只见普通语句。
    let mut program = Program { items };
    expand_ct_statements(key, &mut program, &facts)?;
    Ok(PackageSyntax {
        program,
        specs: public.specs.clone(),
        source_metadata: public.source_metadata.clone(),
        exports,
        type_exports,
        spec_exports: public.spec_exports.clone(),
        const_exports,
        imports,
        // PLAN-980 ④-A：装配路径沿用源前门产出的引用集（否则 AGE 面的惰性
        // 导入判定在此被清空——实测 binds 全空、跨模块 helper 变 unknown）。
        referenced: public.referenced.clone(),
        age_literal_styles: public.age_literal_styles.clone(),
        age_deferred_styles: public.age_deferred_styles.clone(),
        age_widget_record_types: public.age_widget_record_types.clone(),
        age_store_owners: public.age_store_owners.clone(),
        grammar_id: public.grammar_id.clone(),
        source_hash,
        pieces,
        declarations,
        // PLAN-1350: Web imports ride through assembly like the AGE candidates.
        web_imports: public.web_imports.clone(),
        requires: all_requires,
        ct_items: public.ct_items.clone(),
        // PLAN-981：AGE 领域候选随公共模块源一起穿过装配（实现层不带领域行）。
        age_components: public.age_components.clone(),
    })
}

/// 需求签名域（T-01 冻结）：参数个数 + 逐位类型 + mode + 返回类型。
/// 参数名不入合同（实现可用不同参数名）。
fn require_signature_matches(req: &PackageRequire, f: &FnItem) -> bool {
    req.params.len() == f.params.len()
        && req
            .params
            .iter()
            .zip(&f.params)
            .all(|(a, b)| a.mode == b.mode && a.ty.kind == b.ty.kind)
        && req.ret.kind == f.ret.kind
}

/// 一个项位 CT 选择的绑定期求值：`#in` 建立 namespace 上下文后求值其
/// tail；独立 `#if/#is/#for` 以 `sys` 显式目标事实为谓词域，复用同一
/// expr/arm/stmt 求值器（`#in sys` 块内同域同语义）。未选分支不落任何
/// 内容（其语法检查在投影期已完成）。
fn eval_ct_item(
    key: &str,
    ct_item: &super::PackageCtItem,
    facts: &BTreeMap<String, i32>,
    env: &BTreeMap<String, i32>,
) -> Result<CtLanded, PackageDiagnostic> {
    use super::CtItemKind;
    match &ct_item.kind {
        CtItemKind::In { namespace, tail } => {
            eval_ct_in(key, namespace, ct_item.span, tail, facts, env)
        }
        CtItemKind::If { cond, then, els } => {
            let mut landed = CtLanded::default();
            eval_if(
                key,
                cond,
                then,
                els.as_deref(),
                super::SYS_NAMESPACE,
                facts,
                env,
                &mut landed,
            )?;
            Ok(landed)
        }
        CtItemKind::Is { scrutinee, arms } => {
            let mut landed = CtLanded::default();
            eval_is(
                key,
                scrutinee,
                arms,
                super::SYS_NAMESPACE,
                facts,
                env,
                &mut landed,
            )?;
            Ok(landed)
        }
        CtItemKind::For {
            var,
            start,
            end,
            body,
        } => {
            let mut landed = CtLanded::default();
            eval_for(
                key,
                var,
                start,
                end,
                body,
                super::SYS_NAMESPACE,
                facts,
                env,
                ct_item.span,
                &mut landed,
            )?;
            Ok(landed)
        }
    }
}

/// 一个 `#in` 项的绑定期求值：namespace 检查 → 表达式折叠（i32/bool 事实）
/// → 臂选择（等值重复诊断/首匹配）→ 声明/use/需求落位。未选分支不落任何
/// 内容（其语法检查在投影期已完成）。
fn eval_ct_in(
    key: &str,
    namespace: &str,
    span: Span,
    tail: &super::CtInTail,
    facts: &BTreeMap<String, i32>,
    env: &BTreeMap<String, i32>,
) -> Result<CtLanded, PackageDiagnostic> {
    if namespace != super::SYS_NAMESPACE {
        return Err(fail(
            key,
            "source.cte.in-namespace",
            format!(
                "unknown compile-time namespace `{namespace}` (registered: `{}`)",
                super::SYS_NAMESPACE
            ),
            span,
        ));
    }
    let namespace = super::SYS_NAMESPACE;
    let mut landed = CtLanded::default();
    match tail {
        super::CtInTail::Is { scrutinee, arms } => {
            eval_is(key, scrutinee, arms, namespace, facts, env, &mut landed)?;
        }
        super::CtInTail::Block(stmts) => {
            eval_stmts(key, stmts, namespace, facts, env, &mut landed)?;
        }
    }
    Ok(landed)
}

fn eval_stmts(
    key: &str,
    stmts: &[CtInStmt],
    namespace: &str,
    facts: &BTreeMap<String, i32>,
    env: &BTreeMap<String, i32>,
    landed: &mut CtLanded,
) -> Result<(), PackageDiagnostic> {
    for stmt in stmts {
        eval_stmt(key, stmt, namespace, facts, env, landed)?;
    }
    Ok(())
}

fn eval_stmt(
    key: &str,
    stmt: &CtInStmt,
    namespace: &str,
    facts: &BTreeMap<String, i32>,
    env: &BTreeMap<String, i32>,
    landed: &mut CtLanded,
) -> Result<(), PackageDiagnostic> {
    match stmt {
        CtInStmt::Is {
            scrutinee, arms, ..
        } => eval_is(key, scrutinee, arms, namespace, facts, env, landed),
        CtInStmt::If {
            cond, then, els, ..
        } => eval_if(
            key,
            cond,
            then,
            els.as_deref(),
            namespace,
            facts,
            env,
            landed,
        ),
        CtInStmt::For {
            var,
            start,
            end,
            body,
            span,
        } => eval_for(
            key, var, start, end, body, namespace, facts, env, *span, landed,
        ),
        CtInStmt::Use(u) => {
            landed.imports.extend(expand_ct_use(u));
            Ok(())
        }
        CtInStmt::Decl { item, public } => {
            landed.decls.push((item.clone(), *public));
            Ok(())
        }
        CtInStmt::Require(r) => {
            landed.requires.push(r.clone());
            Ok(())
        }
    }
}

/// 编译期 `for` 的迭代上限（项位与语句级共用同一常量，禁止第二份）。
const CT_FOR_MAX_ITER: i64 = 1024;

/// 共享：`if` 条件求值（必须是 CT bool；非 bool 具名拒）。
fn ct_condition(
    key: &str,
    cond: &super::CtExpr,
    namespace: &str,
    facts: &BTreeMap<String, i32>,
    env: &BTreeMap<String, i32>,
) -> Result<bool, PackageDiagnostic> {
    match eval_ct_expr(key, cond, namespace, facts, env)? {
        CtVal::Bool(b) => Ok(b),
        CtVal::I32(_) => Err(fail(
            key,
            "source.cte.in-type",
            "a compile-time `if` condition must be a bool",
            cond.span(),
        )),
    }
}

/// 共享：`for` 计数域（i32）+ 预算（`CT_FOR_MAX_ITER`，越界用语句/range span 具名拒）。
fn ct_for_bounds(
    key: &str,
    start: &super::CtExpr,
    end: &super::CtExpr,
    namespace: &str,
    facts: &BTreeMap<String, i32>,
    env: &BTreeMap<String, i32>,
    span: Span,
) -> Result<(i32, i32), PackageDiagnostic> {
    let s = expect_i32(
        key,
        &eval_ct_expr(key, start, namespace, facts, env)?,
        start,
    )?;
    let e = expect_i32(key, &eval_ct_expr(key, end, namespace, facts, env)?, end)?;
    let count = e.saturating_sub(s).max(0);
    if i64::from(count) > CT_FOR_MAX_ITER {
        return Err(fail(
            key,
            "source.cte.in-budget",
            format!("a compile-time `for` is bounded to {CT_FOR_MAX_ITER} iterations here"),
            span,
        ));
    }
    Ok((s, e))
}

/// 共享：`#is` 选臂（值相等 + `else` 必须末位 + 等值重复臂先于选择具名拒）。
/// `patterns[i] = None` 表示 `else`；返回选中臂下标（无匹配且无 else 时为 None）。
fn choose_ct_arm(
    key: &str,
    target: &CtVal,
    patterns: &[Option<&super::CtExpr>],
    spans: &[Span],
    namespace: &str,
    facts: &BTreeMap<String, i32>,
    env: &BTreeMap<String, i32>,
) -> Result<Option<usize>, PackageDiagnostic> {
    let mut else_at: Option<usize> = None;
    let mut values: Vec<Option<CtVal>> = Vec::with_capacity(patterns.len());
    for (i, p) in patterns.iter().enumerate() {
        match p {
            None => {
                if else_at.is_some() {
                    return Err(fail(
                        key,
                        "source.cte.duplicate-arm",
                        "a compile-time `is` accepts at most one `else` arm",
                        spans[i],
                    ));
                }
                if i + 1 != patterns.len() {
                    return Err(fail(
                        key,
                        "source.cte.else-position",
                        "the `else` arm must be the last arm",
                        spans[i],
                    ));
                }
                else_at = Some(i);
                values.push(None);
            }
            Some(p) => {
                let v = eval_ct_expr(key, p, namespace, facts, env)?;
                if let Some(prev) = (0..i).find(|&j| values[j].as_ref() == Some(&v)) {
                    return Err(fail(
                        key,
                        "source.cte.duplicate-arm",
                        format!(
                            "arms at {} and {} resolve to the same value; equal-value arms are ambiguous",
                            spans[prev].start, spans[i].start
                        ),
                        spans[i],
                    ));
                }
                values.push(Some(v));
            }
        }
    }
    for (i, v) in values.iter().enumerate() {
        if v.as_ref() == Some(target) {
            return Ok(Some(i));
        }
    }
    Ok(else_at)
}

/// `if` 条件：bool 事实折叠 → 选中分支语句求值（非 bool 具名拒）。
#[allow(clippy::too_many_arguments)]
fn eval_if(
    key: &str,
    cond: &super::CtExpr,
    then: &[CtInStmt],
    els: Option<&[CtInStmt]>,
    namespace: &str,
    facts: &BTreeMap<String, i32>,
    env: &BTreeMap<String, i32>,
    landed: &mut CtLanded,
) -> Result<(), PackageDiagnostic> {
    if ct_condition(key, cond, namespace, facts, env)? {
        eval_stmts(key, then, namespace, facts, env, landed)
    } else {
        match els {
            Some(e) => eval_stmts(key, e, namespace, facts, env, landed),
            None => Ok(()),
        }
    }
}

/// `for` 编译期计数迭代（预算 `CT_FOR_MAX_ITER`；var 在体内 CT 域可见）。
#[allow(clippy::too_many_arguments)]
fn eval_for(
    key: &str,
    var: &str,
    start: &super::CtExpr,
    end: &super::CtExpr,
    body: &[CtInStmt],
    namespace: &str,
    facts: &BTreeMap<String, i32>,
    env: &BTreeMap<String, i32>,
    span: Span,
    landed: &mut CtLanded,
) -> Result<(), PackageDiagnostic> {
    let (s, e) = ct_for_bounds(key, start, end, namespace, facts, env, span)?;
    for i in s..e {
        let mut inner = env.clone();
        inner.insert(var.to_string(), i);
        eval_stmts(key, body, namespace, facts, &inner, landed)?;
    }
    Ok(())
}

/// PLAN-966（T-02）：语句级 CT 的装配期折叠。`#if/#for/#is` 按显式目标事实
/// 展开为普通语句：未选分支不落语句、`#for` 按 i32 计数重复（预算 1024）、
/// `#is` 按值相等选臂（`else` 为兜底）。循环变量只进入 CT 谓词域（运行时
/// 引用仍是普通未定义名，同旧实现）。折叠后的 AST 不再含 CT 语句变体。
pub(crate) fn assemble_standalone_auto(
    program: &mut Program,
    selections: &[super::PackageCtItem],
    context: &super::provider_sources::PackageAssemblyContext,
) -> Result<(), Diagnostic> {
    let facts = context.sys_facts();
    for selection in selections {
        let landed = eval_ct_item("", selection, &facts, &BTreeMap::new())
            .map_err(|error| error.diagnostic)?;
        if let Some(import) = landed.imports.first() {
            return Err(Diagnostic::new(
                Stage::Bind,
                "source.module-missing",
                "a selected package import needs an Auto project",
                import.span,
            ));
        }
        if let Some(requirement) = landed.requires.first() {
            return Err(Diagnostic::new(
                Stage::Bind,
                "source.assembly.context",
                "a selected provider requirement needs an assembled Auto project",
                requirement.span,
            ));
        }
        let at = program
            .items
            .partition_point(|item| item.span().start < selection.span.start);
        program
            .items
            .splice(at..at, landed.decls.into_iter().map(|(item, _)| item));
    }
    expand_ct_statements("", program, &facts).map_err(|error| error.diagnostic)
}

fn expand_ct_statements(
    key: &str,
    program: &mut Program,
    facts: &BTreeMap<String, i32>,
) -> Result<(), PackageDiagnostic> {
    let env = BTreeMap::new();
    for item in &mut program.items {
        match item {
            Item::Fn(f) => expand_ct_block(key, &mut f.body, facts, &env)?,
            Item::Type(t) => {
                for m in &mut t.methods {
                    expand_ct_block(key, &mut m.body, facts, &env)?;
                }
            }
            _ => {}
        }
    }
    Ok(())
}

fn expand_ct_block(
    key: &str,
    block: &mut Block,
    facts: &BTreeMap<String, i32>,
    env: &BTreeMap<String, i32>,
) -> Result<(), PackageDiagnostic> {
    let stmts = std::mem::take(&mut block.stmts);
    block.stmts = expand_ct_stmts(key, stmts, facts, env)?;
    Ok(())
}

fn expand_ct_stmts(
    key: &str,
    stmts: Vec<Stmt>,
    facts: &BTreeMap<String, i32>,
    env: &BTreeMap<String, i32>,
) -> Result<Vec<Stmt>, PackageDiagnostic> {
    let mut out: Vec<Stmt> = Vec::with_capacity(stmts.len());
    for s in stmts {
        match s {
            Stmt::HashIf {
                cond,
                mut then,
                els,
                ..
            } => {
                // 与项位 `#in { if }` 同一条件求值（单一实现）。
                if ct_condition(key, &cond, super::SYS_NAMESPACE, facts, env)? {
                    expand_ct_block(key, &mut then, facts, env)?;
                    out.extend(std::mem::take(&mut then.stmts));
                } else if let Some(mut e) = els {
                    expand_ct_block(key, &mut e, facts, env)?;
                    out.extend(std::mem::take(&mut e.stmts));
                }
            }
            Stmt::HashFor {
                var,
                start,
                end,
                body,
                span,
            } => {
                // 与项位 `#in { for }` 同一预算/计数域（单一常量）。
                let (s0, e0) =
                    ct_for_bounds(key, &start, &end, super::SYS_NAMESPACE, facts, env, span)?;
                for i in s0..e0 {
                    let mut inner = env.clone();
                    inner.insert(var.name.clone(), i);
                    let expanded = expand_ct_stmts(key, body.stmts.clone(), facts, &inner)?;
                    out.extend(expanded);
                }
            }
            Stmt::HashIs {
                scrutinee, arms, ..
            } => {
                // 与项位 `#in { is }` 同一选臂器（等值重复/else 末位规则一致）。
                let target = eval_ct_expr(key, &scrutinee, super::SYS_NAMESPACE, facts, env)?;
                let patterns: Vec<Option<&super::CtExpr>> =
                    arms.iter().map(|a| a.pattern.as_ref()).collect();
                let spans: Vec<Span> = arms.iter().map(|a| a.span).collect();
                let chosen = choose_ct_arm(
                    key,
                    &target,
                    &patterns,
                    &spans,
                    super::SYS_NAMESPACE,
                    facts,
                    env,
                )?;
                if let Some(idx) = chosen {
                    let mut b = arms[idx].body.clone();
                    expand_ct_block(key, &mut b, facts, env)?;
                    out.extend(std::mem::take(&mut b.stmts));
                }
            }
            other => out.push(expand_ct_nested(key, other, facts, env)?),
        }
    }
    Ok(out)
}

/// 普通语句的体内折叠（块内可嵌套 CT 语句）。
fn expand_ct_nested(
    key: &str,
    s: Stmt,
    facts: &BTreeMap<String, i32>,
    env: &BTreeMap<String, i32>,
) -> Result<Stmt, PackageDiagnostic> {
    Ok(match s {
        Stmt::If {
            cond,
            mut then,
            els,
            span,
        } => {
            expand_ct_block(key, &mut then, facts, env)?;
            let mut els = els;
            if let Some(b) = els.as_mut() {
                expand_ct_block(key, b, facts, env)?;
            }
            Stmt::If {
                cond,
                then,
                els,
                span,
            }
        }
        Stmt::While {
            cond,
            mut body,
            span,
        } => {
            expand_ct_block(key, &mut body, facts, env)?;
            Stmt::While { cond, body, span }
        }
        Stmt::Loop { mut body, span } => {
            expand_ct_block(key, &mut body, facts, env)?;
            Stmt::Loop { body, span }
        }
        Stmt::ForIn {
            var,
            value,
            iter,
            mut body,
            span,
        } => {
            expand_ct_block(key, &mut body, facts, env)?;
            Stmt::ForIn {
                var,
                value,
                iter,
                body,
                span,
            }
        }
        Stmt::Hold {
            name,
            bind,
            mut body,
            span,
        } => {
            expand_ct_block(key, &mut body, facts, env)?;
            Stmt::Hold {
                name,
                bind,
                body,
                span,
            }
        }
        Stmt::IsMatch {
            scrutinee,
            mut arms,
            span,
        } => {
            for a in &mut arms {
                expand_ct_block(key, &mut a.body, facts, env)?;
            }
            Stmt::IsMatch {
                scrutinee,
                arms,
                span,
            }
        }
        Stmt::AggIsMatch {
            scrutinee,
            mut arms,
            span,
        } => {
            for a in &mut arms {
                if let AggArmBody::Block(b) = &mut a.body {
                    expand_ct_block(key, b, facts, env)?;
                }
            }
            Stmt::AggIsMatch {
                scrutinee,
                arms,
                span,
            }
        }
        Stmt::Try {
            mut body,
            catch,
            finally,
            span,
        } => {
            expand_ct_block(key, &mut body, facts, env)?;
            let mut catch = catch;
            if let Some(c) = catch.as_mut() {
                expand_ct_block(key, &mut c.body, facts, env)?;
            }
            let mut finally = finally;
            if let Some(f) = finally.as_mut() {
                expand_ct_block(key, f, facts, env)?;
            }
            Stmt::Try {
                body,
                catch,
                finally,
                span,
            }
        }
        other => other,
    })
}

/// 符号表形 use 展开为逐符号导入（`use m: a, b` ≡ `use m.a` + `use m.b`）。
fn expand_ct_use(u: &CtUse) -> Vec<PackageImport> {
    match &u.syms {
        None => vec![PackageImport {
            path: u.path.clone(),
            alias: u.alias.clone(),
            reexport: u.reexport,
            span: u.span,
        }],
        Some(syms) => syms
            .iter()
            .map(|s| {
                let mut path = u.path.clone();
                path.push(s.clone());
                PackageImport {
                    path,
                    alias: None,
                    reexport: u.reexport,
                    span: u.span,
                }
            })
            .collect(),
    }
}

fn eval_is(
    key: &str,
    scrutinee: &CtExpr,
    arms: &[CtInArm],
    namespace: &str,
    facts: &BTreeMap<String, i32>,
    env: &BTreeMap<String, i32>,
    landed: &mut CtLanded,
) -> Result<(), PackageDiagnostic> {
    let value = eval_ct_expr(key, scrutinee, namespace, facts, env)?;
    // 项位 `#is` 的匹配域是平台判别值（i32）；bool  scrutinee 保持原有具名拒。
    let _ = expect_i32(key, &value, scrutinee)?;
    // 限定/未知成员校验 + 模式值解析（与语句级共用同一选臂器）。
    let mut patterns: Vec<Option<CtExpr>> = Vec::with_capacity(arms.len());
    let mut spans: Vec<Span> = Vec::with_capacity(arms.len());
    for arm in arms {
        if let Some(q) = &arm.qual {
            if q != namespace {
                return Err(fail(
                    key,
                    "source.cte.in-namespace",
                    format!("arm qualifier `{q}` does not match the `#in {namespace}` namespace"),
                    arm.span,
                ));
            }
        }
        let v = *facts.get(&arm.pattern).ok_or_else(|| {
            fail(
                key,
                "source.cte.in-name",
                format!("unknown namespace constant `{}.{}`", namespace, arm.pattern),
                arm.span,
            )
        })?;
        patterns.push(Some(CtExpr::Int(v)));
        spans.push(arm.span);
    }
    let borrowed: Vec<Option<&CtExpr>> = patterns.iter().map(Option::as_ref).collect();
    let chosen = choose_ct_arm(key, &value, &borrowed, &spans, namespace, facts, env)?;
    let Some(idx) = chosen else {
        return Ok(());
    };
    match &arms[idx].body {
        CtArmBody::Use(u) => {
            landed.imports.extend(expand_ct_use(u));
            Ok(())
        }
        CtArmBody::Block(stmts) => eval_stmts(key, stmts, namespace, facts, env, landed),
    }
}

fn expect_i32(key: &str, v: &CtVal, at: &CtExpr) -> Result<i32, PackageDiagnostic> {
    match v {
        CtVal::I32(x) => Ok(*x),
        CtVal::Bool(_) => Err(fail(
            key,
            "source.cte.in-type",
            "compile-time `is` matching uses the i32 platform-discriminant domain",
            at.span(),
        )),
    }
}

fn eval_ct_expr(
    key: &str,
    e: &CtExpr,
    namespace: &str,
    facts: &BTreeMap<String, i32>,
    env: &BTreeMap<String, i32>,
) -> Result<CtVal, PackageDiagnostic> {
    match e {
        CtExpr::Int(v) => Ok(CtVal::I32(*v)),
        CtExpr::Bool(b) => Ok(CtVal::Bool(*b)),
        CtExpr::Ref { head, member, span } => match member {
            None => {
                if let Some(v) = env.get(head) {
                    return Ok(CtVal::I32(*v));
                }
                facts.get(head).map(|v| CtVal::I32(*v)).ok_or_else(|| {
                    fail(
                        key,
                        "source.cte.in-name",
                        format!("unknown namespace member `{head}` in `{namespace}`"),
                        *span,
                    )
                })
            }
            Some(m) => {
                if head != namespace {
                    return Err(fail(
                            key,
                            "source.cte.in-namespace",
                            format!("qualified name `{head}.{m}` does not match the `#in {namespace}` namespace"),
                            *span,
                        ));
                }
                facts.get(m).map(|v| CtVal::I32(*v)).ok_or_else(|| {
                    fail(
                        key,
                        "source.cte.in-name",
                        format!("unknown namespace member `{namespace}.{m}`"),
                        *span,
                    )
                })
            }
        },
        CtExpr::Bin { op, lhs, rhs, span } => {
            let l = eval_ct_expr(key, lhs, namespace, facts, env)?;
            let r = eval_ct_expr(key, rhs, namespace, facts, env)?;
            use crate::source::packages::CtBinOp as O;
            let type_err = || {
                fail(
                    key,
                    "source.cte.in-type",
                    "compile-time operators need i32 operands for comparisons and bool operands for `&&`/`||`",
                    *span,
                )
            };
            Ok(match op {
                O::And => match (l, r) {
                    (CtVal::Bool(a), CtVal::Bool(b)) => CtVal::Bool(a && b),
                    _ => return Err(type_err()),
                },
                O::Or => match (l, r) {
                    (CtVal::Bool(a), CtVal::Bool(b)) => CtVal::Bool(a || b),
                    _ => return Err(type_err()),
                },
                O::Eq | O::Ne => {
                    let b = match (l, r) {
                        (CtVal::I32(a), CtVal::I32(b2)) => a == b2,
                        (CtVal::Bool(a), CtVal::Bool(b2)) => a == b2,
                        _ => return Err(type_err()),
                    };
                    CtVal::Bool(if matches!(op, O::Eq) { b } else { !b })
                }
                O::Lt | O::Le | O::Gt | O::Ge => match (l, r) {
                    (CtVal::I32(a), CtVal::I32(b2)) => CtVal::Bool(match op {
                        O::Lt => a < b2,
                        O::Le => a <= b2,
                        O::Gt => a > b2,
                        O::Ge => a >= b2,
                        _ => unreachable!(),
                    }),
                    _ => return Err(type_err()),
                },
            })
        }
    }
}

/// 项级 span 平移（实现项按实现段偏移预平移；复用既有 per-kind 平移）。
fn shift_item(item: Item, offset: usize) -> Item {
    match item {
        // PLAN-968: task declarations never reach package shifting in
        // practice; the arm keeps spans/defaults/hooks/arms correct anyway.
        Item::Task(mut t) => {
            sh(&mut t.span, offset);
            for f in &mut t.fields {
                sh(&mut f.span, offset);
                shift_expr(&mut f.default, offset);
            }
            if let Some(h) = &mut t.start {
                shift_fn(h, offset);
            }
            if let Some(h) = &mut t.stop {
                shift_fn(h, offset);
            }
            for arm in &mut t.arms {
                sh(&mut arm.span, offset);
                shift_block(&mut arm.body, offset);
            }
            Item::Task(t)
        }
        Item::Fn(mut f) => {
            shift_fn(&mut f, offset);
            Item::Fn(f)
        }
        Item::Type(mut t) => {
            shift_type(&mut t, offset);
            Item::Type(t)
        }
        Item::Const(mut c) => {
            sh(&mut c.name.span, offset);
            shift_ann(&mut c.ty, offset);
            shift_expr(&mut c.value, offset);
            c.span.start += offset;
            c.span.end += offset;
            Item::Const(c)
        }
        Item::Store(mut v) => {
            sh(&mut v.name.span, offset);
            shift_ann(&mut v.ty, offset);
            shift_expr(&mut v.value, offset);
            v.span.start += offset;
            v.span.end += offset;
            Item::Store(v)
        }
        Item::Enum(e) => Item::Enum(e),
        Item::UseRs(mut u) => {
            u.provider.span.start += offset;
            u.provider.span.end += offset;
            u.span.start += offset;
            u.span.end += offset;
            Item::UseRs(u)
        }
        Item::UsePy(mut u) => {
            for m in u.module.iter_mut() {
                m.span.start += offset;
                m.span.end += offset;
            }
            for m in u.members.iter_mut() {
                m.span.start += offset;
                m.span.end += offset;
            }
            u.span.start += offset;
            u.span.end += offset;
            Item::UsePy(u)
        }
        // PLAN-1095: the node declaration shifts by its span + name.
        Item::Node(mut n) => {
            n.name.span.start += offset;
            n.name.span.end += offset;
            n.span.start += offset;
            n.span.end += offset;
            Item::Node(n)
        }
        Item::ExternType(mut et) => {
            et.name.span.start += offset;
            et.name.span.end += offset;
            et.span.start += offset;
            et.span.end += offset;
            Item::ExternType(et)
        }
    }
}

#[cfg(test)]
mod plan1043_tests {
    use super::*;
    use crate::source::packages::provider_sources::{
        AssemblyBackend, PackageAssemblyContext, ProviderChoice, ProviderKind, TargetOs,
    };
    use crate::source::packages::{IN_CAPABILITY, PACKAGES_CAPABILITY};

    fn caps() -> Vec<String> {
        vec![PACKAGES_CAPABILITY.to_string(), IN_CAPABILITY.to_string()]
    }

    const DEMO_PUBLIC: &str =
        "pub spec fn provider_id() int\npub fn common(x int) int { return x + 100 }";
    const DEMO_AT: &str = "fn provider_id() int { return 1 }";
    const DEMO_C: &str = "fn provider_id() int { return 2 }";
    const DEMO_RS: &str = "fn provider_id() int { return 3 }";
    const WINIO: &str = "pub fn plat() int { return 10 }";
    const LNXIO: &str = "pub fn plat() int { return 20 }";
    const DEMO_LATE: &str = "pub fn late() int { return 5 }
pub fn chosen() int { return 6 }";

    fn app_with_in(platform_src: &str) -> String {
        format!(
            "use demo.provider_id\nuse demo.common\nuse demo.late\n#in sys is current {{\n    Windows -> {platform_src}\n    Linux -> use lnxio.plat\n}}\nfn main() int {{ return provider_id() + common(1) + plat() + late() }}"
        )
    }

    const APP_MAIN: &str = "use demo.provider_id\nuse demo.common\nuse demo.late\n#in sys is current {\n    Windows -> use winio.plat\n    Linux -> use lnxio.plat\n}\n#in sys {\n    is current {\n        Windows -> { pub fn bonus() int { return 7 } }\n        Linux -> { pub fn bonus() int { return 8 } }\n    }\n    if current == Linux {\n        pub fn extra() int { return 50 }\n    } else {\n        pub fn extra() int { return 60 }\n    }\n    for i in 0..3 {\n        if i == 2 {\n            use demo.chosen\n        }\n    }\n}\nfn main() int { return provider_id() + common(1) + plat() + late() + bonus() + extra() }";

    fn input(id: &str, source: &str, provider: Option<PackageImplLayer>) -> PackageModuleInput {
        PackageModuleInput {
            package: "app".into(),
            version: "1.0.0".into(),
            id: id.into(),
            source: source.into(),
            provider,
        }
    }

    fn ctx(
        backend: AssemblyBackend,
        provider: ProviderChoice,
        target: TargetOs,
    ) -> PackageAssemblyContext {
        let mut c = PackageAssemblyContext::new(backend, provider, target);
        let mut kinds = std::collections::BTreeSet::new();
        kinds.insert(ProviderKind::At);
        kinds.insert(ProviderKind::C);
        kinds.insert(ProviderKind::Rs);
        kinds.insert(ProviderKind::Py);
        c.available.insert("demo".into(), kinds);
        c
    }

    fn bind_ok(inputs: Vec<PackageModuleInput>, c: &PackageAssemblyContext) -> BoundPackages {
        bind_packages_assembled(
            &inputs,
            "app::main",
            &caps(),
            FrontBudget::WORK_OWNED_64MIB,
            c,
        )
        .expect("assembled bind")
    }

    fn bind_err(inputs: Vec<PackageModuleInput>, c: &PackageAssemblyContext) -> PackageDiagnostic {
        bind_packages_assembled(
            &inputs,
            "app::main",
            &caps(),
            FrontBudget::WORK_OWNED_64MIB,
            c,
        )
        .expect_err("expected named rejection")
    }

    #[test]
    fn asm01_provider_selection_fills_the_unique_body_and_exports_it() {
        // AV × Auto → at 层（唯一 body；公共 API 不变）。
        let c = ctx(AssemblyBackend::Av, ProviderChoice::Auto, TargetOs::Windows);
        let bound = bind_ok(
            vec![
                input(
                    "main",
                    "use demo.provider_id\nfn main() int { return provider_id() }",
                    None,
                ),
                input(
                    "demo",
                    DEMO_PUBLIC,
                    Some(PackageImplLayer {
                        kind: ProviderKind::At,
                        source: DEMO_AT.into(),
                    }),
                ),
            ],
            &c,
        );
        let demo = &bound.units["app::demo"];
        assert!(
            demo.exports.contains("provider_id"),
            "filled op exported: {:?}",
            demo.exports
        );
        assert!(demo.exports.contains("common"));
        assert!(
            demo.declarations.contains_key("provider_id"),
            "filled op registered for diagnostics"
        );
        let owner = fn_symbol("app", "demo", "provider_id", "app::main");
        assert!(bound
            .program
            .items
            .iter()
            .any(|i| matches!(i, Item::Fn(f) if f.name.name == owner)));

        // AV × 显式 c → c 层。
        let c = ctx(
            AssemblyBackend::Av,
            ProviderChoice::Kind(ProviderKind::C),
            TargetOs::Windows,
        );
        bind_ok(
            vec![
                input(
                    "main",
                    "use demo.provider_id\nfn main() int { return provider_id() }",
                    None,
                ),
                input(
                    "demo",
                    DEMO_PUBLIC,
                    Some(PackageImplLayer {
                        kind: ProviderKind::C,
                        source: DEMO_C.into(),
                    }),
                ),
            ],
            &c,
        );
        // A2C × c 合法；A2R × c 拒（相容表）。
        let c = ctx(
            AssemblyBackend::A2C,
            ProviderChoice::Kind(ProviderKind::C),
            TargetOs::Linux,
        );
        bind_ok(
            vec![
                input(
                    "main",
                    "use demo.provider_id\nfn main() int { return provider_id() }",
                    None,
                ),
                input(
                    "demo",
                    DEMO_PUBLIC,
                    Some(PackageImplLayer {
                        kind: ProviderKind::C,
                        source: DEMO_C.into(),
                    }),
                ),
            ],
            &c,
        );
        let c = ctx(
            AssemblyBackend::A2R,
            ProviderChoice::Kind(ProviderKind::C),
            TargetOs::Linux,
        );
        let e = bind_err(
            vec![
                input(
                    "main",
                    "use demo.provider_id\nfn main() int { return provider_id() }",
                    None,
                ),
                input(
                    "demo",
                    DEMO_PUBLIC,
                    Some(PackageImplLayer {
                        kind: ProviderKind::C,
                        source: DEMO_C.into(),
                    }),
                ),
            ],
            &c,
        );
        assert_eq!(e.diagnostic.code, "assembly.provider-backend", "{e:?}");

        // 层与 ctx 选择不一致（手拼输入不可绕过）。
        let c = ctx(AssemblyBackend::Av, ProviderChoice::Auto, TargetOs::Windows);
        let e = bind_err(
            vec![
                input(
                    "main",
                    "use demo.provider_id\nfn main() int { return provider_id() }",
                    None,
                ),
                input(
                    "demo",
                    DEMO_PUBLIC,
                    Some(PackageImplLayer {
                        kind: ProviderKind::Rs,
                        source: DEMO_RS.into(),
                    }),
                ),
            ],
            &c,
        );
        assert_eq!(
            e.diagnostic.code, "assembly.provider-selection-mismatch",
            "{e:?}"
        );
    }

    #[test]
    fn asm01_duplicate_implementation_and_signature_drift_reject_before_any_call() {
        let c = ctx(AssemblyBackend::Av, ProviderChoice::Auto, TargetOs::Windows);
        // 公共 bodied + 实现同名 → 重复实现。
        let e = bind_err(
            vec![
                input("main", "fn main() int { return 0 }", None),
                input(
                    "demo",
                    "pub fn op() int { return 1 }",
                    Some(PackageImplLayer {
                        kind: ProviderKind::At,
                        source: "fn op() int { return 2 }".into(),
                    }),
                ),
            ],
            &c,
        );
        assert_eq!(
            e.diagnostic.code, "source.assembly.duplicate-implementation",
            "{e:?}"
        );
        // 签名漂移（参数类型不符）。
        let e = bind_err(
            vec![
                input("main", "fn main() int { return 0 }", None),
                input(
                    "demo",
                    "pub spec fn op(x int) int",
                    Some(PackageImplLayer {
                        kind: ProviderKind::At,
                        source: "fn op(x bool) int { return 2 }".into(),
                    }),
                ),
            ],
            &c,
        );
        assert_eq!(e.diagnostic.code, "source.assembly.signature", "{e:?}");
        // 实现层私有 helper 合法；实现层声明 type 拒。
        bind_ok(
            vec![
                input(
                    "main",
                    "use demo.provider_id\nfn main() int { return provider_id() }",
                    None,
                ),
                input(
                    "demo",
                    DEMO_PUBLIC,
                    Some(PackageImplLayer {
                        kind: ProviderKind::At,
                        source: "fn provider_id() int { return helper() }\nfn helper() int { return 11 }"
                            .into(),
                    }),
                ),
            ],
            &c,
        );
        let e = bind_err(
            vec![
                input("main", "fn main() int { return 0 }", None),
                input(
                    "demo",
                    DEMO_PUBLIC,
                    Some(PackageImplLayer {
                        kind: ProviderKind::At,
                        source: "fn provider_id() int { return 1 }\ntype T { x int }".into(),
                    }),
                ),
            ],
            &c,
        );
        assert_eq!(e.diagnostic.code, "source.assembly.impl-item", "{e:?}");
    }

    #[test]
    fn asm01_missing_implementation_is_named_per_selected_source() {
        let c = ctx(AssemblyBackend::Av, ProviderChoice::Auto, TargetOs::Windows);
        // 无层 + 有需求 → 具名拒（缺实现）。
        let e = bind_err(
            vec![
                input("main", "fn main() int { return 0 }", None),
                input("demo", DEMO_PUBLIC, None),
            ],
            &c,
        );
        assert_eq!(
            e.diagnostic.code, "source.assembly.missing-implementation",
            "{e:?}"
        );
        assert!(e.diagnostic.message.contains("provider_id"), "{e:?}");
        // 纯公共体（无需求）无层合法。
        bind_ok(
            vec![
                input(
                    "main",
                    "use demo.common\nfn main() int { return common(1) }",
                    None,
                ),
                input("demo", "pub fn common(x int) int { return x }", None),
            ],
            &c,
        );
    }

    #[test]
    fn asm02_in_single_and_block_forms_land_uses_and_decls() {
        let c = ctx(AssemblyBackend::Av, ProviderChoice::Auto, TargetOs::Windows);
        let bound = bind_ok(
            vec![
                input("main", APP_MAIN, None),
                input(
                    "demo",
                    &format!("{DEMO_PUBLIC}\n{DEMO_LATE}"),
                    Some(PackageImplLayer {
                        kind: ProviderKind::At,
                        source: DEMO_AT.into(),
                    }),
                ),
                input("winio", WINIO, None),
            ],
            &c,
        );
        let main = &bound.units["app::main"];
        // 选中 Windows 臂：winio.plat 导入、lnxio 未绑定（未选模块不在闭包）。
        assert!(
            main.imports
                .iter()
                .any(|i| i.path == vec!["winio".to_string(), "plat".into()]),
            "{:?}",
            main.imports
        );
        assert!(!main
            .imports
            .iter()
            .any(|i| i.path.first().map(|s| s.as_str()) == Some("lnxio")));
        // #in 落位公共声明（bonus/extra）与 for-condition 命中的 use（demo.picked）。
        assert!(
            main.exports.contains("bonus") && main.exports.contains("extra"),
            "{:?}",
            main.exports
        );
        assert!(
            main.imports
                .iter()
                .any(|i| i.path.last().map(|s| s.as_str()) == Some("chosen")),
            "{:?}",
            main.imports
        );
        // 落位声明进入扁平程序。
        for name in ["bonus", "extra"] {
            let sym = fn_symbol("app", "main", name, "app::main");
            assert!(
                bound
                    .program
                    .items
                    .iter()
                    .any(|i| matches!(i, Item::Fn(f) if f.name.name == sym)),
                "{name} landed"
            );
        }
        assert!(bound
            .origins
            .contains_key(&fn_symbol("app", "main", "main", "app::main")));
    }

    #[test]
    fn asm02_qualified_namespace_and_boolean_forms_stay_in_domain() {
        let c = ctx(AssemblyBackend::Av, ProviderChoice::Auto, TargetOs::Windows);
        // 完整限定形 `is sys.current { sys.Windows -> ... }`。
        let src = "#in sys is sys.current {\n    sys.Windows -> use winio.plat\n    sys.Linux -> use lnxio.plat\n}\nfn main() int { return plat() }";
        let bound = bind_ok(
            vec![input("main", src, None), input("winio", WINIO, None)],
            &c,
        );
        assert!(bound.units["app::main"]
            .imports
            .iter()
            .any(|i| i.path.last().map(|s| s.as_str()) == Some("plat")));
        // 域外：非 bool 条件 / 未知成员 / 未知 namespace。
        let e = bind_err(
            vec![
                input(
                    "main",
                    "#in sys {\n    if current {\n        use winio.plat\n    }\n}\nfn main() int { return plat() }",
                    None,
                ),
                input("winio", WINIO, None),
            ],
            &c,
        );
        assert_eq!(e.diagnostic.code, "source.cte.in-type", "{e:?}");
        let e = bind_err(
            vec![
                input(
                    "main",
                    "#in sys is mystery {\n    Windows -> use winio.plat\n}\nfn main() int { return plat() }",
                    None,
                ),
                input("winio", WINIO, None),
            ],
            &c,
        );
        assert_eq!(e.diagnostic.code, "source.cte.in-name", "{e:?}");
        let e = bind_err(
            vec![input(
                "main",
                "#in other is current {\n    Windows -> use winio.plat\n}\nfn main() int { return 0 }",
                None,
            )],
            &c,
        );
        assert_eq!(e.diagnostic.code, "source.cte.in-namespace", "{e:?}");
        // 限定名前缀与 namespace 不一致。
        let e = bind_err(
            vec![input(
                "main",
                "#in sys is current {\n    other.Windows -> use winio.plat\n}\nfn main() int { return 0 }",
                None,
            )],
            &c,
        );
        assert_eq!(e.diagnostic.code, "source.cte.in-namespace", "{e:?}");
    }

    #[test]
    fn asm03_target_axis_selects_and_unselected_sdk_stays_unbound() {
        // Windows 宿主编 Linux 目标：必须选 Linux 臂（V-09 目标轴）。
        let c = ctx(AssemblyBackend::Av, ProviderChoice::Auto, TargetOs::Linux);
        let app = app_with_in("use winio.plat");
        // 只有 winio（Linux 臂的 lnxio 缺席）→ 选中 lnxio → 具名拒。
        let demo = input(
            "demo",
            &format!("{DEMO_PUBLIC}\n{DEMO_LATE}"),
            Some(PackageImplLayer {
                kind: ProviderKind::At,
                source: DEMO_AT.into(),
            }),
        );
        let e = bind_err(
            vec![
                input("main", &app, None),
                demo.clone(),
                input("winio", WINIO, None),
            ],
            &c,
        );
        assert_eq!(e.diagnostic.code, "source.module-missing", "{e:?}");
        // 只有 lnxio：Linux 目标成功、winio（未选）从未绑定。
        let bound = bind_ok(
            vec![
                input("main", &app, None),
                demo.clone(),
                input("lnxio", LNXIO, None),
            ],
            &c,
        );
        let imports = &bound.units["app::main"].imports;
        assert!(
            imports
                .iter()
                .any(|i| i.path.first().map(|s| s.as_str()) == Some("lnxio")),
            "{imports:?}"
        );
        assert!(!imports
            .iter()
            .any(|i| i.path.first().map(|s| s.as_str()) == Some("winio")));
        // 同一源在 Windows 目标下选 Windows 臂（未选 lnxio 不绑定）。
        let c2 = ctx(AssemblyBackend::Av, ProviderChoice::Auto, TargetOs::Windows);
        let bound = bind_ok(
            vec![input("main", &app, None), demo, input("winio", WINIO, None)],
            &c2,
        );
        assert!(bound.units["app::main"].imports.iter().any(|i| i
            .path
            .first()
            .map(|s| s.as_str())
            == Some("winio")));
        // target 变化即身份变化（ASM-04 在 store 面细测）。
        let files = |demo: PackageModuleInput| {
            vec![
                input("main", &app, None),
                demo,
                input("winio", WINIO, None),
                input("lnxio", LNXIO, None),
            ]
        };
        let demo2 = input(
            "demo",
            &format!("{DEMO_PUBLIC}\n{DEMO_LATE}"),
            Some(PackageImplLayer {
                kind: ProviderKind::At,
                source: DEMO_AT.into(),
            }),
        );
        let h1 = bind_ok(files(demo2.clone()), &c).input_hash;
        let h2 = bind_ok(files(demo2), &c2).input_hash;
        assert_ne!(h1, h2, "target participates in the assembly identity");
    }

    #[test]
    fn asm03_platform_table_negatives() {
        let c = ctx(AssemblyBackend::Av, ProviderChoice::Auto, TargetOs::Windows);
        // 等值重复臂。
        let e = bind_err(
            vec![
                input(
                    "main",
                    "#in sys is current {\n    Windows -> use winio.plat\n    Windows -> use lnxio.plat\n}\nfn main() int { return plat() }",
                    None,
                ),
                input("winio", WINIO, None),
                input("lnxio", LNXIO, None),
            ],
            &c,
        );
        assert_eq!(e.diagnostic.code, "source.cte.duplicate-arm", "{e:?}");
        // 无匹配且该操作是必需实现 → 装配具名拒（不改一般 #is 空展开规则）。
        let e = bind_err(
            vec![
                input(
                    "main",
                    "use demo.provider_id\n#in sys is current {\n    Mac -> use winio.plat\n}\nfn main() int { return provider_id() }",
                    None,
                ),
                input("demo", DEMO_PUBLIC, None),
            ],
            &c,
        );
        assert_eq!(
            e.diagnostic.code, "source.assembly.missing-implementation",
            "{e:?}"
        );
        // 无匹配但无必需缺口 → 合法（空展开维持一般规则）。
        bind_ok(
            vec![input(
                "main",
                "#in sys is current {\n    Mac -> use winio.plat\n}\nfn main() int { return 0 }",
                None,
            )],
            &c,
        );
        // 未选分支的坏语义不进绑定（absent 模块缺席但未被选中）。
        bind_ok(
            vec![
                input(
                    "main",
                    "#in sys is current {\n    Windows -> use winio.plat\n    Linux -> use absent_never_bound.plat\n}\nfn main() int { return plat() }",
                    None,
                ),
                input("winio", WINIO, None),
            ],
            &c,
        );
        // 选中分支缺模块 → 具名拒。
        let e = bind_err(
            vec![input(
                "main",
                "#in sys is current {\n    Windows -> use absent.plat\n    Linux -> use lnxio.plat\n}\nfn main() int { return 0 }",
                None,
            )],
            &c,
        );
        assert_eq!(e.diagnostic.code, "source.module-missing", "{e:?}");
    }

    #[test]
    fn asm03_runtime_object_or_plain_in_is_not_a_ct_namespace() {
        let c = ctx(AssemblyBackend::Av, ProviderChoice::Auto, TargetOs::Windows);
        // `#in` 后跟运行时调用形 scrutinee → 语法面拒（ct 表达式无调用形）。
        let parse = parse_package_source(
            "#in sys is main() { Windows -> use winio.plat }\nfn main() int { return 0 }",
            &caps(),
            FrontBudget::WORK_OWNED_64MIB,
        );
        assert!(
            parse.is_err(),
            "call-shaped scrutinee must stay outside the CT grammar"
        );
        // 裸 `in`（无 #）不构成命名空间上下文。
        let parse = parse_package_source(
            "in sys is current { Windows -> use winio.plat }\nfn main() int { return 0 }",
            &caps(),
            FrontBudget::WORK_OWNED_64MIB,
        );
        assert!(parse.is_err(), "bare `in` is not a compile-time namespace");
        // 无 IN 能力：`#` 保持原拒绝面（plain packages 裁剪）。
        let parse = parse_package_source(
            "#in sys is current { Windows -> use winio.plat }",
            &[PACKAGES_CAPABILITY.to_string()],
            FrontBudget::WORK_OWNED_64MIB,
        );
        assert!(parse.is_err(), "plain packages face keeps rejecting `#`");
        // host 事实另名存在（不参与选择）。
        let src = "#in sys {\n    if host == current {\n        pub fn on_host_target() int { return 1 }\n    }\n}\nfn main() int { return on_host_target() }";
        let bound = bind_ok(vec![input("main", src, None)], &c);
        assert!(bound.units["app::main"].exports.contains("on_host_target"));
    }

    #[test]
    fn asm06_impl_body_error_locates_into_the_implementation_file() {
        // 实现文件体内的语义错误（类型错用）经扁平坐标 locate 归位到
        // 实现文件段——span 落在实现源内、模块键正确。
        use crate::source::packages::provider_sources::PackageAssemblyContext;
        let c = ctx(AssemblyBackend::Av, ProviderChoice::Auto, TargetOs::Windows);
        let impl_src = "fn provider_id() int { return \"x\" }";
        let inputs = vec![
            input("main", "fn main() int { return 0 }", None),
            input(
                "demo",
                DEMO_PUBLIC,
                Some(PackageImplLayer {
                    kind: ProviderKind::At,
                    source: impl_src.into(),
                }),
            ),
        ];
        // 绑定本身成功（类型错在 resolve 段）；用 locate 直接验证实现段归位：
        let bound = bind_ok(inputs, &c);
        let flat = bound
            .program
            .items
            .iter()
            .find_map(|i| match i {
                Item::Fn(f) if f.name.name.ends_with("provider_id") => Some(f.body.span),
                _ => None,
            })
            .expect("impl fn in flat program");
        let d = crate::atom_text::Diagnostic::new(
            crate::atom_text::Stage::Verify,
            "probe",
            "impl-body probe",
            flat,
        );
        let located = bound.locate(d);
        assert_eq!(located.module, "app::demo");
        // locate() 已归位到实现文件的局部坐标。
        let local = located.diagnostic.span.start;
        assert!(
            local <= impl_src.len(),
            "span must land inside the implementation file, local={local} impl_len={}",
            impl_src.len()
        );
    }

    #[test]
    fn r1_repro_landed_use_must_not_silently_shadow_a_plain_import() {
        let c = ctx(AssemblyBackend::Av, ProviderChoice::Auto, TargetOs::Windows);
        // `plat` 同时被公共 use 与 #in 选中 use 绑定 —— 必须具名拒（无声覆盖=反例）。
        let src = "use winio.plat
#in sys is current {
    Windows -> use lnxio.plat
    Linux -> use lnxio.plat
}
fn main() int { return plat() }";
        match bind_packages_assembled(
            &[
                input("main", src, None),
                input("winio", WINIO, None),
                input("lnxio", LNXIO, None),
            ],
            "app::main",
            &caps(),
            FrontBudget::WORK_OWNED_64MIB,
            &c,
        ) {
            Ok(_) => panic!("landed use must not silently shadow a plain import"),
            Err(e) => {
                assert_eq!(e.diagnostic.code, "source.module-duplicate-import", "{e:?}");
            }
        }
        // 反向变体：公共 use 位于 #in 之后（投影期 plain-only 检查的盲区）。
        let src2 = "#in sys is current {
    Windows -> use lnxio.plat
    Linux -> use lnxio.plat
}
use winio.plat
fn main() int { return plat() }";
        // 注：含 use 的 #in 须在声明区前，但 plain use 在其后仍属导入区。
        let e2 = bind_packages_assembled(
            &[
                input("main", src2, None),
                input("winio", WINIO, None),
                input("lnxio", LNXIO, None),
            ],
            "app::main",
            &caps(),
            FrontBudget::WORK_OWNED_64MIB,
            &c,
        )
        .expect_err("plain-after-#in collision must be named too");
        assert_eq!(
            e2.diagnostic.code, "source.module-duplicate-import",
            "{e2:?}"
        );
    }

    #[test]
    fn asm06_diagnostics_locate_in_the_owning_file() {
        let c = ctx(AssemblyBackend::Av, ProviderChoice::Auto, TargetOs::Windows);
        // 实现文件签名漂移：模块键正确、span 落在公共文件需求声明处。
        let e = bind_err(
            vec![
                input("main", "fn main() int { return 0 }", None),
                input(
                    "demo",
                    DEMO_PUBLIC,
                    Some(PackageImplLayer {
                        kind: ProviderKind::At,
                        source: "fn provider_id() bool { return true }".into(),
                    }),
                ),
            ],
            &c,
        );
        assert_eq!(e.module, "app::demo", "{e:?}");
        // #in 臂错误的 span 归属本模块源内。
        let src = "#in sys is current {\n    Windows -> use winio.plat\n    Windows -> use winio.plat\n}\nfn main() int { return 0 }";
        let e = bind_err(vec![input("main", src, None)], &c);
        assert_eq!(e.module, "app::main", "{e:?}");
        assert!(e.diagnostic.span.start <= src.len());
    }
}
#[cfg(test)]
mod plan966_tests {
    use super::*;
    use crate::source::packages::provider_sources::{
        AssemblyBackend, PackageAssemblyContext, ProviderChoice, TargetOs,
    };
    use crate::source::packages::{IN_CAPABILITY, PACKAGES_CAPABILITY};

    fn caps() -> Vec<String> {
        vec![PACKAGES_CAPABILITY.to_string(), IN_CAPABILITY.to_string()]
    }

    const WINIO: &str = "pub fn plat() int { return 10 }";
    const LNXIO: &str = "pub fn plat() int { return 20 }";

    fn input(id: &str, source: &str) -> PackageModuleInput {
        PackageModuleInput {
            package: "app".into(),
            version: "1.0.0".into(),
            id: id.into(),
            source: source.into(),
            provider: None,
        }
    }

    fn ctx(target: TargetOs) -> PackageAssemblyContext {
        PackageAssemblyContext::new(AssemblyBackend::Av, ProviderChoice::Auto, target)
    }

    fn bind_with(main: &str, target: TargetOs) -> Result<BoundPackages, PackageDiagnostic> {
        bind_packages_assembled(
            &[
                input("main", main),
                input("winio", WINIO),
                input("lnxio", LNXIO),
            ],
            "app::main",
            &caps(),
            FrontBudget::WORK_OWNED_64MIB,
            &ctx(target),
        )
    }

    fn bind_ok(main: &str, target: TargetOs) -> BoundPackages {
        bind_with(main, target).expect("assembled bind")
    }

    fn bind_err(main: &str, target: TargetOs) -> PackageDiagnostic {
        bind_with(main, target).expect_err("expected named rejection")
    }

    fn imported(bound: &BoundPackages) -> Vec<String> {
        bound.units["app::main"]
            .imports
            .iter()
            .map(|i| i.path.join("."))
            .collect()
    }

    // PLAN-966 T-02/V-DETAIL-01：无 namespace 的项级 `#if` 按显式目标事实
    // 选择导入；未选分支不落 import，选中者进入本模块绑定域。
    #[test]
    fn p966_ct_if_item_selects_imports_by_target() {
        let src = "#if sys.current == sys.Windows {\n    use winio.plat\n} else {\n    use lnxio.plat\n}\nfn main() int { return plat() }";
        let win = bind_ok(src, TargetOs::Windows);
        assert_eq!(imported(&win), vec!["winio.plat".to_string()]);
        assert!(win.references["main"].contains(&fn_symbol("app", "winio", "plat", "app::main")));
        let lnx = bind_ok(src, TargetOs::Linux);
        assert_eq!(imported(&lnx), vec!["lnxio.plat".to_string()]);
        assert!(lnx.references["main"].contains(&fn_symbol("app", "lnxio", "plat", "app::main")));
        // 未选分支的 import 不在本目标绑定域。
        assert!(!lnx.references["main"].contains(&fn_symbol("app", "winio", "plat", "app::main")));
    }

    // PLAN-966 T-02/V-DETAIL-01：项级 `#is` 选择声明臂；等值重复臂先于选择
    // 具名拒（平台选择表歧义）。
    #[test]
    fn p966_ct_is_item_selects_declarations_and_rejects_duplicate_arms() {
        let src = "#is sys.current {\n    Windows -> { pub fn bonus() int { return 7 } }\n    Linux -> { pub fn bonus() int { return 8 } }\n}\nfn main() int { return bonus() }";
        let win = bind_ok(src, TargetOs::Windows);
        let unit = &win.units["app::main"];
        assert!(unit.exports.contains("bonus"), "{:?}", unit.exports);
        let owner = fn_symbol("app", "main", "bonus", "app::main");
        assert!(win
            .program
            .items
            .iter()
            .any(|i| matches!(i, Item::Fn(f) if f.name.name == owner)));
        assert!(win.references["main"].contains(&owner));
        let lnx = bind_ok(src, TargetOs::Linux);
        assert_eq!(
            lnx.units["app::main"].exports,
            win.units["app::main"].exports
        );

        let dup = "#is sys.current {\n    Windows -> use winio.plat\n    Windows -> use lnxio.plat\n}\nfn main() int { return 0 }";
        let e = bind_err(dup, TargetOs::Windows);
        assert_eq!(e.diagnostic.code, "source.cte.duplicate-arm", "{e:?}");
    }

    // PLAN-966 T-02/V-04：项级 `#for` 用循环变量展开语句（嵌套 if 选择不同
    // 声明）；越界循环按预算具名拒，修下一编辑可恢复。
    #[test]
    fn p966_ct_for_item_expands_with_loop_var_and_budget() {
        let src = "#for i in 0..2 {\n    if i == 0 {\n        pub fn first() int { return 1 }\n    } else {\n        pub fn second() int { return 2 }\n    }\n}\nfn main() int { return first() + second() }";
        let bound = bind_ok(src, TargetOs::Windows);
        let unit = &bound.units["app::main"];
        assert!(unit.exports.contains("first"), "{:?}", unit.exports);
        assert!(unit.exports.contains("second"), "{:?}", unit.exports);
        assert_eq!(
            bound.references["main"],
            BTreeSet::from([
                fn_symbol("app", "main", "first", "app::main"),
                fn_symbol("app", "main", "second", "app::main"),
            ])
        );

        let over = "#for i in 0..2000 {\n}\nfn main() int { return 0 }";
        let e = bind_err(over, TargetOs::Windows);
        assert_eq!(e.diagnostic.code, "source.cte.in-budget", "{e:?}");
        // 预算诊断落在真实范围 span（旧实现 start.join(end) 会退化为 0..0）。
        assert!(
            e.diagnostic.span.end > e.diagnostic.span.start,
            "{:?}",
            e.diagnostic.span
        );
        // 修复后同一来源可恢复（无半展开残留）。
        let fixed = "#for i in 0..1 {\n}\nfn main() int { return 0 }";
        assert!(bind_with(fixed, TargetOs::Windows).is_ok());
    }

    // PLAN-966 T-02/V-DETAIL-02：非法近邻在正确阶段具名拒——非 bool 条件、
    // 未知事实成员、未知 namespace。
    #[test]
    fn p966_ct_item_illegal_neighbours_are_named() {
        let e = bind_err(
            "#if sys.current {\n    pub fn a() int { return 1 }\n}\nfn main() int { return 0 }",
            TargetOs::Windows,
        );
        assert_eq!(e.diagnostic.code, "source.cte.in-type", "{e:?}");
        let e = bind_err(
            "#is sys.current {\n    Windows7 -> use winio.plat\n}\nfn main() int { return 0 }",
            TargetOs::Windows,
        );
        assert_eq!(e.diagnostic.code, "source.cte.in-name", "{e:?}");
        let e = bind_err(
            "#in os is current {\n    Windows -> use winio.plat\n}\nfn main() int { return 0 }",
            TargetOs::Windows,
        );
        assert_eq!(e.diagnostic.code, "source.cte.in-namespace", "{e:?}");
    }

    fn main_assign_ints(bound: &BoundPackages) -> Vec<i32> {
        let main = bound
            .program
            .items
            .iter()
            .find_map(|i| match i {
                Item::Fn(f) if f.name.name == "main" => Some(f),
                _ => None,
            })
            .expect("entry fn main");
        main.body
            .stmts
            .iter()
            .filter_map(|s| match s {
                Stmt::Assign { value, .. } => match &value.kind {
                    ExprKind::IntLit(v) => Some(*v),
                    _ => None,
                },
                _ => None,
            })
            .collect()
    }

    // PLAN-966 T-02/V-05：语句级 `#if` 按显式目标事实折叠——未选分支不落
    // 任何语句（不是运行期 if），选中分支语句进入普通 AST。
    #[test]
    fn p966_statement_ct_if_folds_by_target() {
        let src = "fn main() int { var x int = 0\n#if sys.current == sys.Windows { x = 10 } else { x = 20 }\nreturn x }";
        assert_eq!(main_assign_ints(&bind_ok(src, TargetOs::Windows)), vec![10]);
        assert_eq!(main_assign_ints(&bind_ok(src, TargetOs::Linux)), vec![20]);
        // 非 bool 条件具名拒（不被静默当运行期条件）。
        let e = bind_err(
            "fn main() int { var x int = 0\n#if sys.current { x = 1 }\nreturn x }",
            TargetOs::Windows,
        );
        assert_eq!(e.diagnostic.code, "source.cte.in-type", "{e:?}");
    }

    // PLAN-966 T-02：宏调用 `#name(args)` 是语句位调用糖——按本模块函数/导入
    // 解析（未知宏为具名未定义错误，不静默吞；命名实参不在本面）。
    #[test]
    fn p966_macro_call_projects_to_same_named_function_call() {
        let src = "fn debug(x int) int { return x + 1 }\nfn main() int { #debug(41)\nreturn 0 }";
        let bound = bind_ok(src, TargetOs::Windows);
        let main = bound
            .program
            .items
            .iter()
            .find_map(|i| match i {
                Item::Fn(f) if f.name.name == "main" => Some(f),
                _ => None,
            })
            .expect("main");
        let Stmt::Let {
            name: local,
            value,
            ann,
            ..
        } = &main.body.stmts[0]
        else {
            panic!("macro call must project as the hygienic local binding");
        };
        assert!(local.name.starts_with("__ace_macro_"), "{:?}", local.name);
        assert!(ann.is_none());
        let ExprKind::Call { callee, args } = &value.kind else {
            panic!("macro call must project as a plain call");
        };
        assert_eq!(callee.name, fn_symbol("app", "main", "debug", "app::main"));
        assert_eq!(args.len(), 1);
        assert!(bound.references["main"].contains(&fn_symbol("app", "main", "debug", "app::main")));
    }

    #[test]
    fn p966_macro_call_unknown_and_named_args_are_named() {
        // 未知宏 / 不可解析名字：具名未定义（不再像旧 VM 那样静默忽略）。
        let e = bind_err(
            "fn main() int { #frobnicate(1)\nreturn 0 }",
            TargetOs::Windows,
        );
        assert_eq!(e.diagnostic.code, "source.module-symbol", "{e:?}");
        // 命名实参不在宏面。
        let e = bind_err(
            "fn debug(x int) int { return x }\nfn main() int { #debug(x: 1)\nreturn 0 }",
            TargetOs::Windows,
        );
        assert_eq!(e.diagnostic.code, "source.cte.macro-args", "{e:?}");
        // 调用者局部同名不静默捕获为其它函数：宏名与普通调用同域解析——被
        // 局部遮蔽时绑定层不改写符号（下游按普通调用诊断），也不暗中改绑到
        // 模块函数（见 §5 宏合同的具名限制）。
        let bound = bind_ok(
            "fn main() int { let debug int = 1\n#debug(2)\nreturn 0 }",
            TargetOs::Windows,
        );
        let main = bound
            .program
            .items
            .iter()
            .find_map(|i| match i {
                Item::Fn(f) if f.name.name == "main" => Some(f),
                _ => None,
            })
            .expect("main");
        let Stmt::Let { value, .. } = &main.body.stmts[1] else {
            panic!("macro call statement");
        };
        let ExprKind::Call { callee, .. } = &value.kind else {
            panic!("macro call shape");
        };
        assert_eq!(callee.name, "debug", "shadowed macro name is not rebound");
        assert!(
            bound.references["main"].is_empty(),
            "no silent capture of the module function"
        );
    }

    // PLAN-966 T-10：生成面覆盖函数/类型/常量与导入（跨目标选择），不只函数。
    #[test]
    fn p966_ct_generated_types_and_consts_by_target() {
        let src = "#is sys.current {\n    Windows -> { pub const K int = 10\n pub type T { v int } }\n    Linux -> { pub const K int = 20\n pub type T { v int } }\n}\nfn main() int { let t T = T { v: K }\n return t.v }";
        for (target, want) in [(TargetOs::Windows, 10), (TargetOs::Linux, 20)] {
            let bound = bind_ok(src, target);
            let unit = &bound.units["app::main"];
            assert!(unit.exports.contains("K"), "{:?}", unit.exports);
            assert!(unit.exports.contains("T"), "{:?}", unit.exports);
            let consts: Vec<i32> = bound
                .program
                .items
                .iter()
                .filter_map(|i| match i {
                    Item::Const(c) => match &c.value.kind {
                        ExprKind::IntLit(v) => Some(*v),
                        _ => None,
                    },
                    _ => None,
                })
                .collect();
            assert!(consts.contains(&want), "const {want} selected: {consts:?}");
            assert_eq!(
                bound
                    .program
                    .items
                    .iter()
                    .filter(|i| matches!(i, Item::Type(_)))
                    .count(),
                1
            );
        }
    }

    // PLAN-966 T-09/V-09：未选分支只保 Text 阶段语法检查（语法坏仍报）；
    // 未选平台的模块缺失不阻本目标绑定；选中平台缺模块具名拒。
    #[test]
    fn p966_v09_unselected_branch_rules() {
        // 未选分支语法坏：目标 Windows 仍必须报 Text 阶段语法错误。
        let e = bind_err(
            "#is sys.current {\n    Windows -> use winio.plat\n    Linux -> { fn broken( }\n}\nfn main() int { return plat() }",
            TargetOs::Windows,
        );
        assert!(e.diagnostic.stage == crate::atom_text::Stage::Text, "{e:?}");
        // 未选平台模块缺失不阻绑定：Linux 目标只需 lnxio。
        let files = vec![
            input("main", "#is sys.current {\n    Windows -> use winio.plat\n    Linux -> use lnxio.plat\n}\nfn main() int { return plat() }"),
            input("lnxio", LNXIO),
        ];
        let bound = bind_packages_assembled(
            &files,
            "app::main",
            &caps(),
            FrontBudget::WORK_OWNED_64MIB,
            &ctx(TargetOs::Linux),
        )
        .expect("the unselected platform module missing must not block");
        assert_eq!(imported(&bound), vec!["lnxio.plat".to_string()]);
        // 选中平台模块缺失 → 具名拒（不静默回落另一臂）。
        let e = bind_packages_assembled(
            &files,
            "app::main",
            &caps(),
            FrontBudget::WORK_OWNED_64MIB,
            &ctx(TargetOs::Windows),
        )
        .expect_err("the selected platform module missing must be named");
        assert_eq!(e.diagnostic.code, "source.module-missing", "{e:?}");
    }

    // PLAN-966 T-02/RV-02：bool 字面量谓词在三种形态真的可用（语句位/项位/
    // #in 内），并覆盖 `#is` 的 bool 模式臂。
    #[test]
    fn p966_ct_bool_literal_predicates() {
        let s = "fn main() int { var x int = 0\n#if true { x = 1 } else { x = 2 }\nreturn x }";
        assert_eq!(main_assign_ints(&bind_ok(s, TargetOs::Windows)), vec![1]);
        let s = "fn main() int { var x int = 0\n#if false { x = 1 } else { x = 2 }\nreturn x }";
        assert_eq!(main_assign_ints(&bind_ok(s, TargetOs::Windows)), vec![2]);
        let s = "#if false { pub fn a() int { return 1 } } else { pub fn b() int { return 2 } }\nfn main() int { return b() }";
        let b = bind_ok(s, TargetOs::Windows);
        assert!(
            b.units["app::main"].exports.contains("b"),
            "{:?}",
            b.units["app::main"].exports
        );
        let s = "#in sys { if true { pub fn c() int { return 3 } } }\nfn main() int { return c() }";
        assert!(bind_ok(s, TargetOs::Windows).units["app::main"]
            .exports
            .contains("c"));
        let s = "fn main() int { var x int = 0\n#is true { true -> { x = 4 } false -> { x = 5 } }\nreturn x }";
        assert_eq!(main_assign_ints(&bind_ok(s, TargetOs::Windows)), vec![4]);
    }

    // PLAN-966 RV-09a/RV-07：越域字面量与非目标事实成员都在文本/绑定阶段具名拒。
    #[test]
    fn p966_ct_domain_and_fact_boundaries_are_named() {
        let e = bind_err(
            "fn main() int { var x int = 0\n#if sys.current == 99999999999 { x = 1 }\nreturn x }",
            TargetOs::Windows,
        );
        assert_eq!(e.diagnostic.code, "source.cte.in-domain", "{e:?}");
        // arch/env/ABI 无显式目标输入 → 未注册成员具名拒（不静默默认）。
        let e = bind_err(
            "fn main() int { var x int = 0\n#if sys.arch == 1 { x = 1 }\nreturn x }",
            TargetOs::Windows,
        );
        assert_eq!(e.diagnostic.code, "source.cte.in-name", "{e:?}");
        let e = bind_err(
            "fn main() int { var x int = 0\n#if sys.env == 1 { x = 1 }\nreturn x }",
            TargetOs::Windows,
        );
        assert_eq!(e.diagnostic.code, "source.cte.in-name", "{e:?}");
    }

    // PLAN-966 AC-IN：`#in` 选中的导入与同模块宏调用共存；选中臂随目标切换。
    #[test]
    fn p966_in_namespace_combines_with_macro() {
        let src = "#in sys is current {\n    Windows -> use winio.plat\n    Linux -> use lnxio.plat\n}\nfn debug(v int) int { return v + 1 }\nfn main() int { #debug(plat())\n return plat() }";
        let win = bind_ok(src, TargetOs::Windows);
        assert!(win.references["main"].contains(&fn_symbol("app", "winio", "plat", "app::main")));
        assert!(win.references["main"].contains(&fn_symbol("app", "main", "debug", "app::main")));
        let lnx = bind_ok(src, TargetOs::Linux);
        assert!(lnx.references["main"].contains(&fn_symbol("app", "lnxio", "plat", "app::main")));
        assert!(!lnx.references["main"].contains(&fn_symbol("app", "winio", "plat", "app::main")));
    }

    // PLAN-966 T-02/V-04：语句级 `#for` 展开为重复语句；越预算具名拒且
    // 修正后同源可恢复（无半展开残留）。
    #[test]
    fn p966_statement_ct_for_unrolls_and_budget_rejects() {
        let src = "fn main() int { var x int = 0\n#for i in 0..3 { x = x + 1 }\nreturn x }";
        let bound = bind_ok(src, TargetOs::Windows);
        let main = bound
            .program
            .items
            .iter()
            .find_map(|i| match i {
                Item::Fn(f) if f.name.name == "main" => Some(f),
                _ => None,
            })
            .expect("main");
        let assigns = main
            .body
            .stmts
            .iter()
            .filter(|s| matches!(s, Stmt::Assign { .. }))
            .count();
        assert_eq!(assigns, 3, "unrolled to three statements");
        let over = "fn main() int { var x int = 0\n#for i in 0..2000 { x = x + 1 }\nreturn x }";
        let e = bind_err(over, TargetOs::Windows);
        assert_eq!(e.diagnostic.code, "source.cte.in-budget", "{e:?}");
        // 语句位预算诊断用 `#for` 语句 span（非 0..0）。
        assert!(e.diagnostic.span.start > 0, "{:?}", e.diagnostic.span);
        let fixed = "fn main() int { var x int = 0\n#for i in 0..1 { x = x + 1 }\nreturn x }";
        assert!(bind_with(fixed, TargetOs::Windows).is_ok());
    }

    // PLAN-966 T-02：语句级 `#is` 按值相等选臂（`->`/`=>` 都接受、else 兜底、
    // 整型模式与事实模式同域）。
    #[test]
    fn p966_statement_ct_is_selects_arm() {
        let src = "fn main() int { var x int = 0\n#is sys.current { Windows -> { x = 1 } Linux => { x = 2 } else -> { x = 3 } }\nreturn x }";
        assert_eq!(main_assign_ints(&bind_ok(src, TargetOs::Windows)), vec![1]);
        assert_eq!(main_assign_ints(&bind_ok(src, TargetOs::Linux)), vec![2]);
        let ints =
            "fn main() int { var x int = 0\n#is 7 { 7 -> { x = 4 } else -> { x = 5 } }\nreturn x }";
        assert_eq!(main_assign_ints(&bind_ok(ints, TargetOs::Windows)), vec![4]);
        // 语句级与项位走同一选臂器：等值重复臂/`else` 末位规则一致（RV-03/F-02）。
        let dup = "fn main() int { var x int = 0\n#is sys.current { Windows -> { x = 1 } Windows -> { x = 2 } }\nreturn x }";
        let e = bind_err(dup, TargetOs::Windows);
        assert_eq!(e.diagnostic.code, "source.cte.duplicate-arm", "{e:?}");
        let late_else = "fn main() int { var x int = 0\n#is sys.current { else -> { x = 1 } Windows -> { x = 2 } }\nreturn x }";
        let e = bind_err(late_else, TargetOs::Windows);
        assert_eq!(e.diagnostic.code, "source.cte.else-position", "{e:?}");
    }

    // PLAN-966 T-02/V-04：嵌套 CT（#for 体内 #if 用循环变量）按环境逐轮折叠。
    #[test]
    fn p966_statement_ct_nested_env_threads_loop_var() {
        let src = "fn main() int { var x int = 0\n#for i in 0..2 { #if i == 0 { x = 1 } else { x = 2 } }\nreturn x }";
        assert_eq!(
            main_assign_ints(&bind_ok(src, TargetOs::Windows)),
            vec![1, 2]
        );
    }
}

/// PLAN-1097 T-03b: a unit still carrying an `Inferred` signature slot.
fn needs_signature_completion(program: &Program) -> bool {
    program.items.iter().any(|item| match item {
        Item::Fn(function) => {
            function.ret.kind == TypeRef::Inferred
                || function
                    .params
                    .iter()
                    .any(|param| param.ty.kind == TypeRef::Inferred)
        }
        _ => false,
    })
}

/// How many `Inferred` signature slots remain across the units.
fn inferred_signature_count(units: &BTreeMap<String, PackageSyntax>) -> usize {
    units
        .values()
        .flat_map(|syntax| syntax.program.items.iter())
        .map(|item| match item {
            Item::Fn(function) => {
                usize::from(function.ret.kind == TypeRef::Inferred)
                    + function
                        .params
                        .iter()
                        .filter(|param| param.ty.kind == TypeRef::Inferred)
                        .count()
            }
            _ => 0,
        })
        .sum()
}

/// The first unit/fn that still carries an `Inferred` signature slot.
fn first_inferred_signature(units: &BTreeMap<String, PackageSyntax>) -> Option<(String, String)> {
    for (key, syntax) in units {
        for item in &syntax.program.items {
            if let Item::Fn(function) = item {
                if function.ret.kind == TypeRef::Inferred
                    || function
                        .params
                        .iter()
                        .any(|param| param.ty.kind == TypeRef::Inferred)
                {
                    return Some((key.clone(), function.name.name.clone()));
                }
            }
        }
    }
    None
}

/// PLAN-1097 T-03b: record names referenced by one type annotation.
fn collect_record_names(ann: &TypeAnn, out: &mut BTreeSet<String>) {
    match &ann.kind {
        TypeRef::Record(name) => {
            out.insert(name.name.clone());
        }
        TypeRef::Generic { args, .. } | TypeRef::Tuple(args) => {
            for arg in args {
                collect_record_names(arg, out);
            }
        }
        TypeRef::Optional(inner) => collect_record_names(inner, out),
        _ => {}
    }
}

fn type_item_names(ann: &TypeAnn) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    collect_record_names(ann, &mut out);
    out
}
