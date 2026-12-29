//! 统一前门：typed 请求/结果、语法程序缓存、显式预算与兼容桥。

use super::kinds::SourceKinds;
use super::project;
use crate::atom_text::Diagnostic;
use crate::source::ast::{FnItem, Program, Receiver};
use crate::source::SourceProfile;
use ace_syntax_runtime::cst::CstTree;
use ace_syntax_runtime::lexer::CompiledScanner;
use ace_syntax_runtime::parse::{parse_snapshot, parse_snapshot_with_ctx, ParseOutput};
use ace_syntax_runtime::program::{Budget, GrammarProgram};
use ace_syntax_runtime::snapshot::{PageStore, Snapshot};
use std::sync::OnceLock;

/// 共享语法源（单文件单规则源；身份 = 裁剪后 canonical bytes 的 GrammarId）。
pub const AUTO_SOURCE_GRAMMAR: &str = include_str!("../../../../../grammars/auto-source.at");

/// PLAN-014/017 pilot: first Grammar Overlay extracted from `auto-source.at`.
pub const AUTO_FILE_MODE_OVERLAY: &str =
    include_str!("../../../../../grammars/overlays/auto-file-mode.at");

/// PLAN-018 T-04: configuration document Grammar Overlay extracted from `auto-source.at`.
pub const AUTO_CONFIG_OVERLAY: &str =
    include_str!("../../../../../grammars/overlays/auto-config.at");

fn compile_auto_source_profile(
    slug: &str,
) -> Result<GrammarProgram, Vec<ace_syntax_grammar::CompileDiag>> {
    if matches!(slug, "auto" | "auto-packages" | "aac") {
        ace_syntax_grammar::compile_profile_overlay(
            AUTO_SOURCE_GRAMMAR,
            Some(slug),
            &[AUTO_FILE_MODE_OVERLAY],
        )
    } else if slug == "config-document" {
        ace_syntax_grammar::compile_profile_overlay(
            AUTO_SOURCE_GRAMMAR,
            Some(slug),
            &[AUTO_CONFIG_OVERLAY],
        )
    } else {
        ace_syntax_grammar::compile_profile(AUTO_SOURCE_GRAMMAR, slug)
    }
}

/// profile 能力清单版本：语法语义/能力/映射面变更必须换键（计划 §5.2）。
/// 与 `auto-source.at` 的 revision、grammar-id 一同进入前端结果身份。
/// PLAN-936（T-04）：`ac-source-front/3` —— 新增 `scalar-ct` 裁剪面与
/// `ac.source.cte.scalar/v1` 显式能力（`#{ expr }` CT 需求原子）。
/// PLAN-935（T-02）：`ac-source-front/2` —— 新增 `scalar-instances` 裁剪面
/// 与 `ac.source.instances.scalar/v1` 显式能力（fn `<T>`/类型位裸 ident）。
// PLAN-941 r2: condition/body braces are distinct from record constructors.
pub const FRONT_CAPS_VERSION: &str = "ac-source-front/4";

/// 前端显式预算（V-09：不得沿 `Budget::default()` 的 256MiB work_bytes 冒
/// 64MiB 档授权；各消费门按原适用域显式传入）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FrontBudget {
    /// 解析工作集上限（syntax 流式档 ≤64MiB 的调用方须显式给 ≤64MiB）。
    pub work_bytes: usize,
    /// 最大解析深度（可配置资源额度，不是语言 unsupported）。
    pub max_parse_depth: usize,
}

impl FrontBudget {
    /// 64MiB work-owned 档的显式上限（原 787 流式固定负载授权）。
    pub const WORK_OWNED_64MIB: FrontBudget = FrontBudget {
        work_bytes: 64 << 20,
        max_parse_depth: 1 << 20,
    };
}

impl From<FrontBudget> for Budget {
    fn from(b: FrontBudget) -> Budget {
        Budget {
            max_parse_depth: b.max_parse_depth,
            work_bytes: b.work_bytes,
        }
    }
}

/// 入口种类（§5.4：完整模块、free fn、方法等 kind 不是四套语法实现）。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FrontKind {
    /// 整个源码模块（冷编译前门）。
    WholeModule,
    /// 授权区间内的单个**自由函数**片段（旧 `parse_function_fragment`
    /// 合同：free-only、完整消耗、绝对 span；区间须有序/在界/UTF-8 边界）。
    FreeFnFragment { range: std::ops::Range<usize> },
    /// 方法片段：owner/receiver 来自请求上下文（不拼假 free fn——receiver
    /// 与求值序由真实 owner 决定；旧调用方在 929 迁移到此入口）。
    MethodFragment {
        range: std::ops::Range<usize>,
        owner: String,
        receiver: Receiver,
    },
}

/// 逻辑结果（§5.4 typed 接缝：成功/源码诊断/资源耗尽/stale-foreign/基础设施）。
pub enum FrontOutcome {
    /// 严格投影成功：语法 AST + 语法事实（无损 CST/身份）。不铸 Checked——
    /// 名称/类型/资源仍由 resolve/typecheck 决定。
    Ok(FrontOk),
    /// 源码诊断（stage/code/span/message 保真，顺序 = 旧首个事实序）。
    Diag(Vec<Diagnostic>),
    /// 资源耗尽（`RtError::ResourceExhausted` 穿过投影仍是资源态，不是
    /// `source.*` 语法拒绝；预算不足是资源态，不是语言不支持）。
    ResourceExhausted { what: &'static str, limit: usize },
    /// 请求与当前语法/快照身份不符（片段授权路径；T-07 接实际 producer）。
    StaleForeign(String),
    /// 基础设施失败（语法装载/裁剪失败、快照读写失败——不是源码问题）。
    Infra(String),
}

impl std::fmt::Debug for FrontOutcome {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            FrontOutcome::Ok(ok) => write!(
                f,
                "Ok(grammar={}, caps={}, items={})",
                ok.grammar_id,
                ok.caps_version,
                ok.program.items.len()
            ),
            FrontOutcome::Diag(ds) => write!(f, "Diag({ds:?})"),
            FrontOutcome::ResourceExhausted { what, limit } => {
                write!(f, "ResourceExhausted({what}, {limit})")
            }
            FrontOutcome::StaleForeign(m) => write!(f, "StaleForeign({m})"),
            FrontOutcome::Infra(m) => write!(f, "Infra({m})"),
        }
    }
}

pub struct FrontOk {
    pub program: Program,
    pub source_metadata: super::SourceMetadata,
    pub grammar_id: String,
    pub caps_version: &'static str,
    pub snapshot_len: usize,
    /// 无损 CST（后续会话/持久化消费；恢复不携带 trusted 标志）。
    pub cst: CstTree,
    /// PLAN-979：领域候选（未受信；只有 AGE 领域 profile 有内容）。通用
    /// profile 恒为空——领域声明不进入普通 AST，必须经领域前门消费。
    pub age_nodes: Vec<crate::source::age_h0::AgeNodeItem>,
    /// PLAN-979 T-03：组件面候选（未受信；只有 age-component profile 有内容）。
    pub component_nodes: Vec<crate::source::age_component::ComponentNode>,
    /// PLAN-105 T-02：模块级 `store` 声明的结构候选（可能来自没有 node 的单元）。
    pub component_stores: Vec<crate::source::age_component::ComponentStore>,
}

/// PLAN-979：槽位限定拼写的事实源（真实快照字节；本 crate 不复制源）。
pub(crate) struct SnapshotTokenText<'s> {
    pub(super) snap: &'s Snapshot,
}

impl<'s> ace_syntax_runtime::parse::CtxTokenText for SnapshotTokenText<'s> {
    fn token_equals(&self, start: u64, end: u64, want: &str) -> bool {
        self.snap
            .read_bytes(start, end)
            .map(|b| b == want.as_bytes())
            .unwrap_or(false)
    }
}

/// 统一入口逻辑请求（§5.4：绑定 profile/能力版本/入口 kind/预算；profile
/// 是来源合同，不从后端名/文件名/源码内容猜）。
pub struct FrontRequest<'s> {
    pub src: &'s str,
    pub profile: SourceProfile,
    pub kind: FrontKind,
    pub budget: FrontBudget,
}

pub fn profile_slug(profile: SourceProfile) -> &'static str {
    match profile {
        SourceProfile::Core => "core",
        SourceProfile::Scalar => "scalar",
        SourceProfile::Text => "text",
        SourceProfile::Record => "record",
        SourceProfile::TextRecord => "text-record",
        SourceProfile::EntryUnit => "entry-unit",
        // PLAN-979 T-03：组件面（age-h0 的同源异裁剪）。
        SourceProfile::AgeComponent => "age-component",
        // PLAN-981: the AGE package trim (package modules ∪ AGE components).
        SourceProfile::AgePackage => "age-package",
        SourceProfile::HostConsole => "host-console",
        // PLAN-928 T-02/T-03：闭包/集合两面经统一前门（差分全集与冷入口
        // 切换由 T-04/T-07 冻结）。
        SourceProfile::Closures => "closures",
        SourceProfile::Collections => "collections",
        // PLAN-961：数值面 slug。
        SourceProfile::Numeric => "numeric",
        // PLAN-962：聚合面 slug。
        SourceProfile::Aggregates => "aggregates",
        // PLAN-968：调度器面 slug（聚合超集 + task actor 面）。
        SourceProfile::Scheduler => "scheduler",
        // PLAN-1078：Auto 面 slug（aggregates 面身份）。
        SourceProfile::Auto => "auto",
        // PLAN-979：AGE 领域面 slug（Schema 数据键，非产品名）。
        SourceProfile::AgeH0 => "age-h0",
        // PLAN-982（B-CONFIG-I）：配置文档面 slug（grammar 裁剪名；不与产品名混用）。
        SourceProfile::ConfigDocument => "config-document",
    }
}

/// PLAN-928（T-09）：slug → profile 反向映射（清单解码侧的 profile 合法
/// 性校验——未知 slug 在消费前拒绝，V-08）。
pub fn profile_from_slug(slug: &str) -> Option<SourceProfile> {
    Some(match slug {
        "core" => SourceProfile::Core,
        "scalar" => SourceProfile::Scalar,
        "text" => SourceProfile::Text,
        "record" => SourceProfile::Record,
        "text-record" => SourceProfile::TextRecord,
        "entry-unit" => SourceProfile::EntryUnit,
        "host-console" => SourceProfile::HostConsole,
        "closures" => SourceProfile::Closures,
        "collections" => SourceProfile::Collections,
        // PLAN-961：数值面 slug 反向映射。
        "numeric" => SourceProfile::Numeric,
        "aggregates" => SourceProfile::Aggregates,
        // PLAN-1078: the Auto slug round-trip.
        "auto" => SourceProfile::Auto,
        "age-h0" => SourceProfile::AgeH0,
        // PLAN-981: AGE package slug round-trip.
        "age-package" => SourceProfile::AgePackage,
        // PLAN-982（B-CONFIG-I）：配置文档面 slug 反向映射。
        "config-document" => SourceProfile::ConfigDocument,
        _ => return None,
    })
}

pub struct CachedGrammar {
    program: GrammarProgram,
    scanner: CompiledScanner,
    kinds: SourceKinds,
}

impl CachedGrammar {
    /// PLAN-929（T-03）：共享语法程序访问器——常驻/暖路径消费同一份
    /// profile 裁剪编译产物（不另建第二语法栈）。经 `profile_grammar`
    /// 取得的 `&'static CachedGrammar` 上借用即进程级存活。
    pub fn program(&self) -> &GrammarProgram {
        &self.program
    }
    /// PLAN-929（T-03）：共享扫描器访问器（同上）。
    pub fn scanner(&self) -> &CompiledScanner {
        &self.scanner
    }
}

static GRAMMARS: OnceLock<[OnceLock<CachedGrammar>; 17]> = OnceLock::new();

/// PLAN-935（T-02）：`scalar-instances` 裁剪程序（scalar 全表面 + 有限模板
/// 面）。独立缓存槽：plain profile 程序逐字节不变，grammar-id 自然隔离。
static INSTANCES_GRAMMAR: OnceLock<OnceLock<CachedGrammar>> = OnceLock::new();

/// PLAN-936（T-04）：`scalar-ct` 裁剪程序（scalar-instances 全表面 +
/// `#{ expr }` CT 需求原子）。独立缓存槽，同上隔离。
static CT_GRAMMAR: OnceLock<OnceLock<CachedGrammar>> = OnceLock::new();

/// PLAN-936：启用有限 CT 表达式面的显式能力。调用方携带本能力时统一前门
/// 以 `scalar-ct` 裁剪编译（该面包含模板表面——CT 可作用于模板实例）；
/// 未携带 → `#` 不是词面 → 原语法拒绝面不变。
pub const CT_CAPABILITY: &str = "ac.source.cte.scalar/v1";

/// scalar-ct 裁剪编译并缓存（进程内一次）。
pub fn ct_grammar() -> Result<&'static CachedGrammar, String> {
    let slot = CT_GRAMMAR.get_or_init(|| Default::default());
    if let Some(g) = slot.get() {
        return Ok(g);
    }
    let program =
        ace_syntax_grammar::compile_profile(AUTO_SOURCE_GRAMMAR, "scalar-ct").map_err(|diags| {
            format!(
                "auto-source grammar failed to compile for `scalar-ct`: {:?}",
                diags
            )
        })?;
    let scanner =
        CompiledScanner::compile(&program).map_err(|e| format!("scanner compile: {e}"))?;
    let kinds = SourceKinds::from_program(&program).map_err(|missing| {
        format!("auto-source grammar for `scalar-ct` lacks required kinds: {missing:?}")
    })?;
    let cached = CachedGrammar {
        program,
        scanner,
        kinds,
    };
    let _ = slot.set(cached);
    Ok(slot.get().expect("just set"))
}

/// PLAN-935：启用有限模板面的显式能力（T-02 冻结字面量）。调用方在其
/// capabilities 中携带本能力时，统一前门以 `scalar-instances` 裁剪编译；
/// 未携带 → plain scalar 裁剪，`<T>`/裸 ident 维持原语法拒绝面。
pub const INSTANCES_CAPABILITY: &str = "ac.source.instances.scalar/v1";

/// scalar-instances 裁剪编译并缓存（进程内一次）。
pub fn instances_grammar() -> Result<&'static CachedGrammar, String> {
    capability_grammar(&INSTANCES_GRAMMAR, "scalar-instances")
}

/// PLAN-963（T-02）：`record-instances` 裁剪程序（record 全表面 + 有限模板
/// 面）。独立缓存槽：plain record 程序逐字节不变，grammar-id 自然隔离。
static RECORD_INSTANCES_GRAMMAR: OnceLock<OnceLock<CachedGrammar>> = OnceLock::new();

/// record-instances 裁剪编译并缓存（进程内一次）。
pub fn record_instances_grammar() -> Result<&'static CachedGrammar, String> {
    capability_grammar(&RECORD_INSTANCES_GRAMMAR, "record-instances")
}

/// PLAN-963（T-02）：`text-record-instances`（文本+记录+模板面）独立缓存槽。
static TEXT_RECORD_INSTANCES_GRAMMAR: OnceLock<OnceLock<CachedGrammar>> = OnceLock::new();

/// text-record-instances 裁剪编译并缓存（进程内一次）。
pub fn text_record_instances_grammar() -> Result<&'static CachedGrammar, String> {
    capability_grammar(&TEXT_RECORD_INSTANCES_GRAMMAR, "text-record-instances")
}

static MODULES_GRAMMAR: OnceLock<OnceLock<CachedGrammar>> = OnceLock::new();
pub(crate) fn module_grammar() -> Result<&'static CachedGrammar, String> {
    capability_grammar(&MODULES_GRAMMAR, "scalar-modules")
}

static PACKAGES_GRAMMAR: OnceLock<OnceLock<CachedGrammar>> = OnceLock::new();
/// PLAN-960（T-02）：完整模块包面裁剪编译并缓存（进程内一次）。旧
/// `scalar-modules` 裁剪与 GrammarId 不受影响。
pub fn packages_grammar() -> Result<&'static CachedGrammar, String> {
    capability_grammar(&PACKAGES_GRAMMAR, "packages-modules")
}

/// PLAN-1043（T-03）：`packages-ct` 裁剪程序（packages-modules 全表面 +
/// `#in`/`pub spec fn`/单行 use 符号表）。独立缓存槽：plain
/// packages-modules 程序逐字节不变，grammar-id 自然隔离。
static PACKAGES_CT_GRAMMAR: OnceLock<OnceLock<CachedGrammar>> = OnceLock::new();

/// packages-ct 裁剪编译并缓存（进程内一次）。
pub fn packages_ct_grammar() -> Result<&'static CachedGrammar, String> {
    capability_grammar(&PACKAGES_CT_GRAMMAR, "packages-ct")
}

/// PLAN-946（T-02）：`packages-aggregates` 裁剪程序（packages-modules 全表面
/// + 集合族最小语句面）。独立缓存槽：plain packages-modules/packages-ct
/// 程序逐字节不变，grammar-id 自然隔离。
static PACKAGES_AGGREGATES_GRAMMAR: OnceLock<OnceLock<CachedGrammar>> = OnceLock::new();

/// packages-aggregates 裁剪编译并缓存（进程内一次）。
pub fn packages_aggregates_grammar() -> Result<&'static CachedGrammar, String> {
    capability_grammar(&PACKAGES_AGGREGATES_GRAMMAR, "packages-aggregates")
}

/// PLAN-981（IF-981-MODULE）：`age-package` 裁剪程序（packages-modules 全表面
/// ∪ AGE 组件面）。独立缓存槽：其它三个包面与三个 AGE 面的裁剪字节不变，
/// grammar-id 自然隔离。
static PACKAGES_AGE_GRAMMAR: OnceLock<OnceLock<CachedGrammar>> = OnceLock::new();

/// age-package 裁剪编译并缓存（进程内一次）。
pub fn packages_age_grammar() -> Result<&'static CachedGrammar, String> {
    capability_grammar(&PACKAGES_AGE_GRAMMAR, "age-package")
}

/// PLAN-972（T-02）：`packages-aggregates-ct` 裁剪程序（packages-aggregates
/// 全表面 + packages-ct 装配项 + `fn(T..) -> R` 闭包类型注解/闭包字面量）。
/// 独立缓存槽：plain packages-modules/packages-ct/packages-aggregates 程序
/// 逐字节不变，grammar-id 自然隔离。
static PACKAGES_AGGREGATES_CT_GRAMMAR: OnceLock<OnceLock<CachedGrammar>> = OnceLock::new();

/// packages-aggregates-ct 裁剪编译并缓存（进程内一次）。
pub fn packages_aggregates_ct_grammar() -> Result<&'static CachedGrammar, String> {
    capability_grammar(&PACKAGES_AGGREGATES_CT_GRAMMAR, "packages-aggregates-ct")
}

static AUTO_PACKAGES_GRAMMAR: OnceLock<OnceLock<CachedGrammar>> = OnceLock::new();

pub(crate) fn auto_packages_grammar() -> Result<&'static CachedGrammar, String> {
    capability_grammar(&AUTO_PACKAGES_GRAMMAR, "auto-packages")
}

pub(crate) fn parse_packages_front_auto(
    src: &str,
    budget: FrontBudget,
) -> Result<crate::source::packages::PackageSyntax, Vec<Diagnostic>> {
    parse_packages_front_auto_with_imports(src, budget, false)
}

pub(crate) fn parse_packages_front_auto_with_imports(
    src: &str,
    budget: FrontBudget,
    allow_late_imports: bool,
) -> Result<crate::source::packages::PackageSyntax, Vec<Diagnostic>> {
    parse_packages_with(
        PackagesFace::Auto { allow_late_imports },
        src,
        budget,
        &crate::source::age_component::ComponentScenario {
            instances: 0,
            ops: Vec::new(),
        },
        0,
    )
}

/// Older numeric generators used a local named move before the ownership
/// keyword was reserved. Retain its lexical scope and source bytes.
pub(crate) fn parse_packages_front_generated_world(
    src: &str,
    budget: FrontBudget,
) -> Result<crate::source::packages::PackageSyntax, Vec<Diagnostic>> {
    if !src.contains("move") {
        return parse_packages_front_auto(src, budget);
    }
    let cached = auto_packages_grammar().map_err(infra_err)?;
    let pages = std::rc::Rc::new(PageStore::new());
    let snap = Snapshot::from_text(&pages, src);
    let mut lexed = ace_syntax_runtime::lexer::lex_all(&cached.program, &cached.scanner, &snap)
        .map_err(package_parse_error)?;
    if !bind_generated_move_alias(cached, &mut lexed.tokens) {
        return parse_packages_front_auto(src, budget);
    }
    crate::source::parser::note_tokenize(crate::atom_text::Span {
        start: 0,
        end: src.len(),
    });
    crate::body_work::record_whole(crate::body_work::Stage::WholeParse);
    let context = SnapshotTokenText { snap: &snap };
    let parsed = ace_syntax_runtime::parse::parse_tokens_with_context(
        &cached.program,
        lexed.tokens,
        lexed.diags,
        &Budget::from(budget),
        &context,
    )
    .map_err(package_parse_error)?;
    project_packages_front_with_widget_lists(
        src,
        vec![parsed.tree],
        Some(parsed.tokens),
        PackagesFace::Auto { allow_late_imports: false },
        &crate::source::age_component::ComponentScenario {
            instances: 0,
            ops: Vec::new(),
        },
        0,
        None,
        None,
    )
}

fn bind_generated_move_alias(
    cached: &CachedGrammar,
    tokens: &mut [ace_syntax_runtime::lexer::Token],
) -> bool {
    use ace_syntax_runtime::program::TOKEN_KIND_BASE;
    let trivia: std::collections::BTreeSet<_> = cached
        .program
        .scanner
        .rules
        .iter()
        .filter(|rule| rule.trivia)
        .map(|rule| rule.token)
        .collect();
    let k = &cached.kinds;
    let mut scopes = vec![false];
    let mut active = 0;
    let mut previous = None;
    let mut changed = false;
    for index in 0..tokens.len() {
        let token = tokens[index];
        if trivia.contains(&token.token) {
            continue;
        }
        let kind = TOKEN_KIND_BASE + token.token;
        if kind == k.tok_lbrace {
            scopes.push(false);
        } else if kind == k.tok_rbrace && scopes.len() > 1 {
            active -= usize::from(scopes.pop().unwrap_or(false));
        } else if kind == k.tok_r_move {
            let next = tokens[index + 1..]
                .iter()
                .find(|next| !trivia.contains(&next.token));
            let next_kind = next.map(|next| TOKEN_KIND_BASE + next.token);
            let declaration = previous == Some(k.tok_var) && next_kind == Some(k.tok_assign);
            if declaration {
                if let Some(declared) = scopes.last_mut() {
                    active += usize::from(!*declared);
                    *declared = true;
                }
            }
            let ownership_prefix = next.is_some_and(|next| next.line == token.line)
                && next_kind == Some(k.tok_ident);
            if declaration || (active > 0 && previous != Some(k.tok_dot) && !ownership_prefix) {
                tokens[index].token = k.tok_ident - TOKEN_KIND_BASE;
                changed = true;
            }
        }
        previous = Some(kind);
    }
    changed
}

fn capability_grammar(
    cell: &'static OnceLock<OnceLock<CachedGrammar>>,
    slug: &str,
) -> Result<&'static CachedGrammar, String> {
    let slot = cell.get_or_init(OnceLock::new);
    if let Some(g) = slot.get() {
        return Ok(g);
    }
    let program = compile_auto_source_profile(slug)
        .map_err(|d| format!("auto-source grammar `{slug}`: {d:?}"))?;
    let scanner = CompiledScanner::compile(&program).map_err(|e| format!("scanner: {e}"))?;
    let kinds = SourceKinds::from_program(&program)
        .map_err(|e| format!("auto-source grammar `{slug}` missing kinds: {e:?}"))?;
    let _ = slot.set(CachedGrammar {
        program,
        scanner,
        kinds,
    });
    Ok(slot.get().expect("just set"))
}

/// PLAN-950: the module grammar uses the same scanner, parser and strict
/// projection as every source profile. Metadata is read from CST fields,
/// never reconstructed by token stripping or source concatenation.
pub(crate) fn parse_module_front(
    src: &str,
    budget: FrontBudget,
) -> Result<crate::source::modules::ModuleSyntax, Vec<Diagnostic>> {
    parse_module_syntax_range(src, budget, true)
}
pub(crate) fn parse_module_fragment(
    src: &str,
    budget: FrontBudget,
) -> Result<crate::source::modules::ModuleSyntax, Vec<Diagnostic>> {
    parse_module_syntax_range(src, budget, false)
}

/// PLAN-960（T-02）：packages-module 前门（与 950 模块前门同一严格投影；
/// items 以 TextRecord 域投影，模块元数据从 CST 字段读取）。
pub(crate) fn parse_packages_front(
    src: &str,
    budget: FrontBudget,
) -> Result<crate::source::packages::PackageSyntax, Vec<Diagnostic>> {
    parse_packages_with(
        PackagesFace::Modules,
        src,
        budget,
        &crate::source::age_component::ComponentScenario {
            instances: 0,
            ops: Vec::new(),
        },
        0,
    )
}

/// PLAN-1043（T-03）：packages-ct 前门（`ac.source.cte.in/v1` 能力线；
/// `#in`/`pub spec fn` 面的同一严格投影）。
pub(crate) fn parse_packages_front_ct(
    src: &str,
    budget: FrontBudget,
) -> Result<crate::source::packages::PackageSyntax, Vec<Diagnostic>> {
    parse_packages_with(
        PackagesFace::Ct,
        src,
        budget,
        &crate::source::age_component::ComponentScenario {
            instances: 0,
            ops: Vec::new(),
        },
        0,
    )
}

/// PLAN-946（T-02）：packages-aggregates 前门（PLAN-962 `av.aggregates/1`
/// 准入的 aggregates packages 线；packages-modules 全表面 + 集合族最小
/// 语句面 for-in/is + `?T` 可选类型位 + `List<T>.member` 接收原子）。
pub(crate) fn parse_packages_front_aggregates(
    src: &str,
    budget: FrontBudget,
) -> Result<crate::source::packages::PackageSyntax, Vec<Diagnostic>> {
    parse_packages_with(
        PackagesFace::Aggregates,
        src,
        budget,
        &crate::source::age_component::ComponentScenario {
            instances: 0,
            ops: Vec::new(),
        },
        0,
    )
}

/// PLAN-981（IF-981-MODULE）：`age-package` 前门（包模块图 ∪ AGE 组件）。
/// `node_base` = 本模块在**包级组件声明序**里的起始下标（多模块身份）。
pub(crate) fn parse_packages_front_age(
    src: &str,
    budget: FrontBudget,
    scenario: &crate::source::age_component::ComponentScenario,
    node_base: usize,
    defer_styles: bool,
    store_imports: Option<crate::source::packages::AgeStoreImports<'_>>,
) -> Result<crate::source::packages::PackageSyntax, Vec<Diagnostic>> {
    parse_packages_front_age_with(
        src,
        budget,
        scenario,
        node_base,
        defer_styles,
        store_imports,
        false,
    )
}

pub(crate) fn parse_packages_front_age_with(
    src: &str,
    budget: FrontBudget,
    scenario: &crate::source::age_component::ComponentScenario,
    node_base: usize,
    defer_styles: bool,
    store_imports: Option<crate::source::packages::AgeStoreImports<'_>>,
    skip_static_scenario_fns: bool,
) -> Result<crate::source::packages::PackageSyntax, Vec<Diagnostic>> {
    parse_packages_with_stores_mode(
        PackagesFace::Age { defer_styles },
        src,
        budget,
        scenario,
        node_base,
        store_imports,
        skip_static_scenario_fns,
    )
}

/// PLAN-972（T-02）：packages-aggregates-ct 前门（装配 aggregates 线；
/// `ac.source.cte.in/v1` + `av.aggregates/1` 双准入，`#in`/`pub spec fn`/
/// 闭包类型注解面的同一严格投影）。
pub(crate) fn parse_packages_front_aggregates_ct(
    src: &str,
    budget: FrontBudget,
) -> Result<crate::source::packages::PackageSyntax, Vec<Diagnostic>> {
    parse_packages_with(
        PackagesFace::AggregatesCt,
        src,
        budget,
        &crate::source::age_component::ComponentScenario {
            instances: 0,
            ops: Vec::new(),
        },
        0,
    )
}

/// 包面前门的三种裁剪面（旧布尔 `ct_face` 的结构化形态）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum PackagesFace {
    /// packages-modules（旧 `false`）。
    Modules,
    Auto { allow_late_imports: bool },
    /// packages-ct（PLAN-1043；旧 `true`）。
    Ct,
    /// packages-aggregates（PLAN-946；ct 专属规则在本面裁剪缺席→不可达）。
    Aggregates,
    /// PLAN-981（IF-981-MODULE）：`age-package` —— 包模块面 ∪ AGE 组件面。
    /// 与其它三面的差别只有两点：解析用该裁剪，且本面额外投影 AGE 候选。
    Age { defer_styles: bool },
    /// packages-aggregates-ct（PLAN-972；aggregates 全表面 + ct 装配项 +
    /// 闭包类型注解/字面量——std 装配标准库的承载面）。
    AggregatesCt,
}

impl PackagesFace {
    fn grammar(&self) -> Result<&'static CachedGrammar, String> {
        match self {
            PackagesFace::Modules => packages_grammar(),
            PackagesFace::Auto { .. } => auto_packages_grammar(),
            PackagesFace::Ct => packages_ct_grammar(),
            PackagesFace::Aggregates => packages_aggregates_grammar(),
            PackagesFace::Age { .. } => packages_age_grammar(),
            PackagesFace::AggregatesCt => packages_aggregates_ct_grammar(),
        }
    }
    fn ct_face(&self) -> bool {
        matches!(
            self,
            PackagesFace::Ct | PackagesFace::AggregatesCt | PackagesFace::Auto { .. }
        )
    }
    /// PLAN-972（T-02）：aggregates 域投影（集合族语句/`?T`/闭包类型形状按
    /// 962 域投影）；plain/ct 面保持 TextRecord。
    fn aggregates_proj(&self) -> bool {
        matches!(self, PackagesFace::Aggregates | PackagesFace::AggregatesCt)
    }
}

fn infra_err(e: String) -> Vec<Diagnostic> {
    vec![Diagnostic::new(
        crate::atom_text::Stage::Text,
        "source.infra",
        e,
        crate::atom_text::Span { start: 0, end: 0 },
    )]
}

fn parse_packages_with(
    face: PackagesFace,
    src: &str,
    budget: FrontBudget,
    scenario: &crate::source::age_component::ComponentScenario,
    node_base: usize,
) -> Result<crate::source::packages::PackageSyntax, Vec<Diagnostic>> {
    parse_packages_with_stores(face, src, budget, scenario, node_base, None)
}

/// PLAN-1131: the byte ranges of the string and char literals of an
/// ordinary Auto source, by the Auto grammar's own scanner (comments,
/// escapes and multi-line literals handled by the grammar). `None` when the
/// scan fails: callers then change nothing and let the parser's diagnostic
/// answer.
pub(crate) fn auto_literal_spans(src: &str) -> Option<Vec<crate::atom_text::Span>> {
    let cached = profile_grammar(SourceProfile::Auto).ok()?;
    let pages = std::rc::Rc::new(PageStore::new());
    let snap = Snapshot::from_text(&pages, src);
    let scanned = ace_syntax_runtime::lexer::lex_all(&cached.program, &cached.scanner, &snap).ok()?;
    let mut spans = Vec::new();
    for token in scanned.tokens {
        let start = usize::try_from(token.start).ok()?;
        let end = usize::try_from(token.end).ok()?;
        let Some(text) = src.get(start..end) else {
            continue;
        };
        if text.starts_with('"') || text.starts_with('\'') {
            spans.push(crate::atom_text::Span { start, end });
        }
    }
    Some(spans)
}

fn parse_packages_with_stores(
    face: PackagesFace,
    src: &str,
    budget: FrontBudget,
    scenario: &crate::source::age_component::ComponentScenario,
    node_base: usize,
    store_imports: Option<crate::source::packages::AgeStoreImports<'_>>,
) -> Result<crate::source::packages::PackageSyntax, Vec<Diagnostic>> {
    parse_packages_with_stores_mode(face, src, budget, scenario, node_base, store_imports, false)
}

fn parse_packages_with_stores_mode(
    face: PackagesFace,
    src: &str,
    budget: FrontBudget,
    scenario: &crate::source::age_component::ComponentScenario,
    node_base: usize,
    store_imports: Option<crate::source::packages::AgeStoreImports<'_>>,
    skip_static_scenario_fns: bool,
) -> Result<crate::source::packages::PackageSyntax, Vec<Diagnostic>> {
    let cached = face.grammar().map_err(infra_err)?;
    let (parsed_src, rewrites) = match face {
        PackagesFace::Auto { .. } => crate::source::fstr::desugar_fstrings_auto(src).map_err(|err| {
            vec![Diagnostic::new(
                crate::atom_text::Stage::Text,
                "source.fstr-syntax",
                err.message,
                err.span,
            )]
        })?,
        PackagesFace::Age { .. } => crate::source::fstr::desugar_backticks_age(src).map_err(|err| {
            vec![Diagnostic::new(
                crate::atom_text::Stage::Text,
                "source.fstr-syntax",
                err.message,
                err.span,
            )]
        })?,
        PackagesFace::Modules
        | PackagesFace::Ct
        | PackagesFace::Aggregates
        | PackagesFace::AggregatesCt => (src.to_string(), Vec::new()),
    };
    let pages = std::rc::Rc::new(PageStore::new());
    let snap = Snapshot::from_text(&pages, &parsed_src);
    let parsed = parse_package_tree(face, cached, &snap, parsed_src.len(), budget).map_err(
        |mut diags| {
            if !rewrites.is_empty() {
                for d in &mut diags {
                    d.span = crate::source::fstr::restore_span(&rewrites, d.span);
                }
            }
            diags
        },
    )?;
    let mut syntax = project_packages_front_with_widget_lists_mode(
        &parsed_src,
        vec![parsed.tree],
        Some(parsed.tokens),
        face,
        scenario,
        node_base,
        None,
        store_imports,
        skip_static_scenario_fns,
    )
    .map_err(|mut diags| {
        if !rewrites.is_empty() {
            for d in &mut diags {
                d.span = crate::source::fstr::restore_span(&rewrites, d.span);
            }
        }
        diags
    })?;
    if !rewrites.is_empty() {
        let restore = |span| crate::source::fstr::restore_span(&rewrites, span);
        syntax.source_hash = crate::runtime_contract::sha256_hex(src.as_bytes());
        for span in [
            &mut syntax.source_metadata.pragmas.script,
            &mut syntax.source_metadata.pragmas.rust,
        ] {
            *span = span.map(restore);
        }
        for annotation in &mut syntax.source_metadata.annotations {
            annotation.span = restore(annotation.span);
            annotation.owner_span = restore(annotation.owner_span);
            if let super::SourceAnnotationKind::Rust { arguments, .. } = &mut annotation.kind {
                *arguments = arguments.map(restore);
            }
        }
    }
    Ok(syntax)
}

pub(crate) fn parse_age_store_declarations(
    src: &str,
    budget: FrontBudget,
) -> Result<Vec<crate::source::age_component::ComponentStore>, Vec<Diagnostic>> {
    let face = PackagesFace::Age { defer_styles: true };
    let cached = face.grammar().map_err(infra_err)?;
    let (parsed_src, rewrites) = crate::source::fstr::desugar_backticks_age(src).map_err(|err| {
        vec![Diagnostic::new(
            crate::atom_text::Stage::Text,
            "source.fstr-syntax",
            err.message,
            err.span,
        )]
    })?;
    let restore_diags = |mut diags: Vec<Diagnostic>| {
        if !rewrites.is_empty() {
            for d in &mut diags {
                d.span = crate::source::fstr::restore_span(&rewrites, d.span);
            }
        }
        diags
    };
    let pages = std::rc::Rc::new(PageStore::new());
    let snap = Snapshot::from_text(&pages, &parsed_src);
    let parsed = parse_package_tree(face, cached, &snap, parsed_src.len(), budget)
        .map_err(&restore_diags)?;
    if parsed.tree.has_error_nodes() {
        project::project_program_deferring_templates(
            &cached.program, &cached.kinds, &parsed.tree, &snap, SourceProfile::TextRecord, true,
        )
        .map_err(|diags| {
            let diags = refine_age_package_syntax_diag(cached, &parsed.tree, &snap, diags);
            restore_diags(diags)
        })?;
    }
    let mut stores = project::project_component_stores(
        &cached.program, &cached.kinds, &parsed.tree, &snap, SourceProfile::AgePackage,
    )
    .map_err(&restore_diags)?;
    // PLAN-111：记录本单元的 `use <module>: <symbol>` 边——Store 单元读另一个
    // Store 时（023 的 `article_store` 读 `AuthStore.me.token`），消费方要沿
    // 这些边把依赖 Store 一并绑定。符号是否真是 Store 由消费方用包作用域判定。
    if !stores.is_empty() {
        let rule_kind = |name: &str| {
            cached
                .program
                .rules
                .iter()
                .position(|r| r.name == name)
                .map(|i| ace_syntax_runtime::program::RULE_KIND_BASE + i as u32)
        };
        let field_of = |n, name: &str| {
            cached
                .program
                .field_id(name)
                .and_then(|f| parsed.tree.field_child(n, f))
        };
        let spelling = |n| {
            let (a, b) = parsed.tree.abs_range(n);
            snap.read_str(a, b).expect("CST source range")
        };
        let use_sym = rule_kind("age-use-sym-item");
        let use_sym_tail = rule_kind("age-use-sym-tail");
        let mut imports: Vec<(String, String)> = Vec::new();
        for declaration in &parsed.tree.decls {
            let mut node = declaration.node;
            if parsed.tree.kind(node) == cached.kinds.item {
                let Some(child) = parsed.tree.children(node).into_iter().find(|&child| {
                    parsed.tree.node(child).flags & ace_syntax_runtime::cst::FLAG_TRIVIA == 0
                }) else {
                    continue;
                };
                node = child;
            }
            if Some(parsed.tree.kind(node)) != use_sym {
                continue;
            }
            let Some(module) = field_of(node, "module") else {
                continue;
            };
            let module = spelling(module);
            let Some(head) = field_of(node, "head") else {
                continue;
            };
            let names = std::iter::once(head).chain(
                parsed
                    .tree
                    .children(node)
                    .into_iter()
                    .filter(|&child| Some(parsed.tree.kind(child)) == use_sym_tail)
                    .filter_map(|child| field_of(child, "sym")),
            );
            for symbol in names {
                let pair = (module.clone(), spelling(symbol));
                if !imports.contains(&pair) {
                    imports.push(pair);
                }
            }
        }
        for store in &mut stores {
            store.imports = imports.clone();
        }
    }
    if !stores.is_empty() && src.contains("Env") && src.contains("track") {
        let (program, _) = project::project_program_deferring_templates(
            &cached.program, &cached.kinds, &parsed.tree, &snap, SourceProfile::TextRecord, true,
        )?;
        if unshadowed_package_env(cached, &parsed.tree, &snap, &program) {
            for store in &mut stores {
                crate::source::age_component::specialize_legacy_vm_store(store, &mut Vec::new());
            }
        }
    }
    Ok(stores)
}

fn unshadowed_package_env(
    cached: &CachedGrammar,
    tree: &CstTree,
    snapshot: &Snapshot,
    program: &Program,
) -> bool {
    use crate::source::ast::Item;
    let declares_env = program.items.iter().any(|item| {
        let name = match item {
            Item::Fn(value) => &value.name,
            Item::Type(value) => &value.name,
            Item::Const(value) => &value.name,
            Item::Store(value) => &value.name,
            _ => return false,
        };
        name.name == "Env"
    });
    if declares_env {
        return false;
    }
    let import_kinds: Vec<_> = cached.program.rules.iter().enumerate()
        .filter(|(_, rule)| matches!(rule.name.as_str(),
            "use-item-p" | "age-use-sym-item" | "age-use-module-item"))
        .map(|(index, _)| ace_syntax_runtime::program::RULE_KIND_BASE + index as u32)
        .collect();
    let mut pending = vec![(tree.root, false)];
    while let Some((node, in_import)) = pending.pop() {
        let kind = tree.kind(node);
        let in_import = in_import || import_kinds.contains(&kind);
        if in_import && kind == cached.kinds.tok_ident {
            let (start, end) = tree.abs_range(node);
            if snapshot.read_str(start, end).is_ok_and(|name| name == "Env") {
                return false;
            }
        }
        pending.extend(tree.children(node).into_iter().map(|node| (node, in_import)));
    }
    true
}

fn anchor_imported_store(
    store: &mut crate::source::age_component::ComponentStore,
    anchor: crate::atom_text::Span,
) {
    use crate::atom_text::Span;
    use crate::source::age_component::{ComponentAssign, ComponentStmt};
    use super::shift::{anchor_expr, anchor_type};

    fn assign(assignment: &mut ComponentAssign, anchor: Span) {
        assignment.span = anchor;
        anchor_expr(&mut assignment.rhs, anchor);
    }

    fn visit(stmts: &mut [ComponentStmt], anchor: Span) {
        for stmt in stmts {
            let span = match stmt {
                ComponentStmt::Assign(assignment) => {
                    assign(assignment, anchor);
                    continue;
                }
                ComponentStmt::Let { name, ann, value, span, .. } => {
                    name.span = anchor;
                    if let Some(ty) = ann {
                        anchor_type(ty, anchor);
                    }
                    anchor_expr(value, anchor);
                    span
                }
                ComponentStmt::AssignLocal { name, value, span } => {
                    name.span = anchor;
                    anchor_expr(value, anchor);
                    span
                }
                ComponentStmt::For { name, iter, body, span } => {
                    name.span = anchor;
                    anchor_expr(iter, anchor);
                    visit(body, anchor);
                    span
                }
                ComponentStmt::While { cond, body, span } => {
                    anchor_expr(cond, anchor);
                    visit(body, anchor);
                    span
                }
                ComponentStmt::If { cond, then, els, span } => {
                    anchor_expr(cond, anchor);
                    visit(then, anchor);
                    if let Some(els) = els {
                        visit(els, anchor);
                    }
                    span
                }
                ComponentStmt::Try { body, catch, span } => {
                    visit(body, anchor);
                    visit(catch, anchor);
                    span
                }
                ComponentStmt::Send { args, span, .. } => {
                    for arg in args {
                        anchor_expr(arg, anchor);
                    }
                    span
                }
                ComponentStmt::Navigate { destination: None, span }
                | ComponentStmt::Return { value: None, span }
                | ComponentStmt::Break { span }
                | ComponentStmt::Continue { span } => span,
                ComponentStmt::Effect { value, span }
                | ComponentStmt::Call { call: value, span }
                | ComponentStmt::Focus { target: value, span }
                | ComponentStmt::Return { value: Some(value), span }
                | ComponentStmt::Navigate { destination: Some(value), span } => {
                    anchor_expr(value, anchor);
                    span
                }
            };
            *span = anchor;
        }
    }

    // The imported body is checked in the consumer. Use its import site
    // as the source anchor rather than indexing provider bytes into it.
    store.span = anchor;
    store.name.span = anchor;
    for field in &mut store.fields {
        field.span = anchor;
        field.ty_span = anchor;
        if let Some(ty) = &mut field.collection_type {
            anchor_type(ty, anchor);
        }
        anchor_expr(&mut field.init, anchor);
    }
    for message in &mut store.messages {
        message.span = anchor;
    }
    for handler in &mut store.handlers {
        handler.span = anchor;
        for (_, span) in &mut handler.params {
            *span = anchor;
        }
        for (_, span) in handler.param_annotations.iter_mut().flatten() {
            *span = anchor;
        }
        for call in &mut handler.channel_calls {
            call.span = anchor;
            for arg in &mut call.args {
                anchor_expr(arg, anchor);
            }
        }
        for assignment in &mut handler.assigns {
            assign(assignment, anchor);
        }
        visit(&mut handler.stmts, anchor);
    }
}

fn parse_package_tree(
    face: PackagesFace,
    cached: &CachedGrammar,
    snap: &Snapshot,
    source_len: usize,
    budget: FrontBudget,
) -> Result<ace_syntax_runtime::parse::ParseOutput, Vec<Diagnostic>> {
    use crate::atom_text::Span;
    crate::source::parser::note_tokenize(Span {
        start: 0,
        end: source_len,
    });
    crate::body_work::record_whole(crate::body_work::Stage::WholeParse);
    // PLAN-981：`age-package` 裁剪带 `contextual` 槽位（`node`/`model`/`on`…），
    // 解析必须拿到**真实快照字节**才能识别限定拼写；其它包面无该表，走原
    // 无上下文入口（字节与诊断面不变）。
    let ctx_text = SnapshotTokenText { snap };
    if matches!(face, PackagesFace::Age { .. } | PackagesFace::Auto { .. }) {
        parse_snapshot_with_ctx(
            &cached.program,
            &cached.scanner,
            snap,
            &Budget::from(budget),
            Some(&ctx_text),
        )
    } else {
        parse_snapshot(
            &cached.program,
            &cached.scanner,
            snap,
            &Budget::from(budget),
        )
    }
    .map_err(package_parse_error)
}

fn package_parse_error(error: ace_syntax_runtime::program::RtError) -> Vec<Diagnostic> {
    use crate::atom_text::{Span, Stage};
    let (code, message) = match error {
        ace_syntax_runtime::program::RtError::ResourceExhausted { what, limit } => (
            "source.resource",
            format!("resource exhausted: {what} (limit {limit})"),
        ),
        other => ("source.infra", format!("parse: {other}")),
    };
    vec![Diagnostic::new(Stage::Text, code, message, Span { start: 0, end: 0 })]
}
fn parse_module_syntax_range(
    src: &str,
    budget: FrontBudget,
    whole: bool,
) -> Result<crate::source::modules::ModuleSyntax, Vec<Diagnostic>> {
    use crate::atom_text::{Span, Stage};
    let err = |code, message: String, span| vec![Diagnostic::new(Stage::Text, code, message, span)];
    let zero = Span { start: 0, end: 0 };
    let cached = capability_grammar(&MODULES_GRAMMAR, "scalar-modules")
        .map_err(|e| err("source.infra", e, zero))?;
    crate::source::parser::note_tokenize(Span {
        start: 0,
        end: src.len(),
    });
    if whole {
        crate::body_work::record_whole(crate::body_work::Stage::WholeParse);
    }
    let pages = std::rc::Rc::new(PageStore::new());
    let snap = Snapshot::from_text(&pages, src);
    let parsed = parse_snapshot(
        &cached.program,
        &cached.scanner,
        &snap,
        &Budget::from(budget),
    )
    .map_err(|e| match e {
        ace_syntax_runtime::program::RtError::ResourceExhausted { what, limit } => err(
            "source.resource",
            format!("resource exhausted: {what} (limit {limit})"),
            zero,
        ),
        other => err("source.infra", format!("parse: {other}"), zero),
    })?;
    let result = project_module_front(src, vec![parsed.tree], Some(parsed.tokens))?;
    for item in &result.program.items {
        if let crate::source::ast::Item::Fn(f) = item {
            crate::source::parser::note_parse(&f.name.name);
        }
    }
    Ok(result)
}

pub(crate) fn project_module_front(
    src: &str,
    trees: Vec<CstTree>,
    tokens: Option<Vec<ace_syntax_runtime::lexer::Token>>,
) -> Result<crate::source::modules::ModuleSyntax, Vec<Diagnostic>> {
    use crate::atom_text::{Span, Stage};
    use crate::source::modules::{DeclarationPlacement, Import, ModuleSyntax, SyntaxPiece};
    let err = |code, message: String, span| vec![Diagnostic::new(Stage::Text, code, message, span)];
    let cached = module_grammar().map_err(|e| err("source.infra", e, Span { start: 0, end: 0 }))?;
    let pages = std::rc::Rc::new(PageStore::new());
    let snap = Snapshot::from_text(&pages, src);
    let rule = |name: &str| {
        cached
            .program
            .rules
            .iter()
            .position(|r| r.name == name)
            .map(|i| ace_syntax_runtime::program::RULE_KIND_BASE + i as u32)
    };
    let field = |tree: &CstTree, n, name: &str| {
        cached
            .program
            .field_id(name)
            .and_then(|f| tree.field_child(n, f))
    };
    let text = |tree: &CstTree, n| {
        let (a, b) = tree.abs_range(n);
        snap.read_str(a, b).expect("CST source range")
    };
    let mut declarations = std::collections::BTreeMap::new();
    let mut exports = std::collections::BTreeSet::new();
    let mut imports = Vec::new();
    let mut saw_fn = false;
    let mut items = Vec::new();
    for tree in &trees {
        let program = project::project_program(
            &cached.program,
            &cached.kinds,
            tree,
            &snap,
            SourceProfile::Scalar,
        )?;
        items.extend(program.items);
        for d in &tree.decls {
            let node = if tree.kind(d.node) == cached.kinds.item {
                tree.children(d.node)
                    .into_iter()
                    .find(|&c| tree.node(c).flags & ace_syntax_runtime::cst::FLAG_TRIVIA == 0)
                    .unwrap_or(d.node)
            } else {
                d.node
            };
            if Some(tree.kind(node)) == rule("use-item") {
                let (a, b) = tree.abs_range(node);
                let span = Span {
                    start: a as usize,
                    end: b as usize,
                };
                if saw_fn {
                    return Err(err(
                        "source.module-import-order",
                        "imports must precede functions".into(),
                        span,
                    ));
                }
                let module = text(tree, field(tree, node, "module").expect("module field"));
                let name = text(tree, field(tree, node, "import").expect("import field"));
                if imports.iter().any(|i: &Import| i.name == name) {
                    return Err(err(
                        "source.module-duplicate-import",
                        format!("duplicate imported name `{name}`"),
                        span,
                    ));
                }
                imports.push(Import { module, name, span });
            } else if Some(tree.kind(node)) == rule("public-fn") {
                saw_fn = true;
                let function = field(tree, node, "function").expect("public function");
                let tail = tree
                    .children(function)
                    .into_iter()
                    .find(|&n| tree.kind(n) == cached.kinds.fn_tail)
                    .expect("fn tail");
                let name = text(tree, field(tree, tail, "name").expect("fn name"));
                let (start, end) = tree.abs_range(node);
                declarations.insert(
                    name.clone(),
                    Span {
                        start: start as usize,
                        end: end as usize,
                    },
                );
                exports.insert(name);
            } else if tree.kind(node) == cached.kinds.fn_item {
                saw_fn = true;
                let tail = tree
                    .children(node)
                    .into_iter()
                    .find(|&n| tree.kind(n) == cached.kinds.fn_tail)
                    .expect("fn tail");
                let name = text(tree, field(tree, tail, "name").expect("fn name"));
                let (start, end) = tree.abs_range(node);
                declarations.insert(
                    name,
                    Span {
                        start: start as usize,
                        end: end as usize,
                    },
                );
            }
        }
    }
    Ok(ModuleSyntax {
        program: crate::source::ast::Program { items },
        exports,
        imports,
        grammar_id: format!("{}", cached.program.identity.grammar_id.0),
        source_hash: crate::runtime_contract::sha256_hex(src.as_bytes()),
        pieces: trees
            .into_iter()
            .map(|tree| {
                let placements = tree
                    .decls
                    .iter()
                    .enumerate()
                    .map(|(index, d)| {
                        let (start, end) = tree.abs_range(d.node);
                        let span = Span {
                            start: start as usize,
                            end: end as usize,
                        };
                        DeclarationPlacement {
                            index,
                            mint: span,
                            current: span,
                        }
                    })
                    .collect();
                SyntaxPiece {
                    source: std::rc::Rc::from(src),
                    tree: Some(tree),
                    tokens: tokens.clone(),
                    placements,
                    stored_cst: None,
                }
            })
            .collect(),
        declarations,
    })
}

/// PLAN-960（T-02）：packages-module 元数据投影——items 以 TextRecord 域
/// 走统一投影器（type/fn/const/var 项 + str/ctor/方法表达式），导入/重导出/
/// 可见性事实从 CST 字段读取，绝不靠剥 token 或拼源重建。
/// PLAN-1043（T-03）：`ct_face` = packages-ct 裁剪（`ac.source.cte.in/v1`
/// 能力线）——额外投影 `#in` 编译期命名空间上下文（结构保持到绑定期按
/// 事实求值）与 `pub spec fn` 需求声明；plain 面 `ct_face=false` 时这些
/// 规则不在裁剪内，行为逐字节不变。
pub(crate) fn project_packages_front(
    src: &str,
    trees: Vec<CstTree>,
    tokens: Option<Vec<ace_syntax_runtime::lexer::Token>>,
    face: PackagesFace,
    scenario: &crate::source::age_component::ComponentScenario,
    // PLAN-981（W1 跨模块实例身份）：**包级**组件基址——本模块的 node 序号从
    // 它开始编号（多模块时逐模块局部序号会让两模块的 node 0 撞号：发射的
    // `__age_state_n<k>_…` 与读回/AV 的包级序号对不上，UI058 T-05 实测）。
    node_base: usize,
) -> Result<crate::source::packages::PackageSyntax, Vec<Diagnostic>> {
    project_packages_front_with_widget_lists(src, trees, tokens, face, scenario, node_base, None, None)
}

pub(crate) fn project_packages_front_with_widget_lists(
    src: &str,
    trees: Vec<CstTree>,
    tokens: Option<Vec<ace_syntax_runtime::lexer::Token>>,
    face: PackagesFace,
    scenario: &crate::source::age_component::ComponentScenario,
    node_base: usize,
    widget_lists: Option<&crate::source::age_package::widget_lists::WidgetListProjection>,
    store_imports: Option<crate::source::packages::AgeStoreImports<'_>>,
) -> Result<crate::source::packages::PackageSyntax, Vec<Diagnostic>> {
    project_packages_front_with_widget_lists_mode(
        src,
        trees,
        tokens,
        face,
        scenario,
        node_base,
        widget_lists,
        store_imports,
        false,
    )
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn project_packages_front_with_widget_lists_mode(
    src: &str,
    trees: Vec<CstTree>,
    tokens: Option<Vec<ace_syntax_runtime::lexer::Token>>,
    face: PackagesFace,
    scenario: &crate::source::age_component::ComponentScenario,
    node_base: usize,
    widget_lists: Option<&crate::source::age_package::widget_lists::WidgetListProjection>,
    store_imports: Option<crate::source::packages::AgeStoreImports<'_>>,
    skip_static_scenario_fns: bool,
) -> Result<crate::source::packages::PackageSyntax, Vec<Diagnostic>> {
    use crate::atom_text::{Span, Stage};
    use crate::source::packages::{PackageImport, PackageSyntax};
    let err = |code, message: String, span| vec![Diagnostic::new(Stage::Text, code, message, span)];
    let ct_face = face.ct_face();
    let face_is_auto = matches!(face, PackagesFace::Auto { .. });
    let requires_import_prefix = !matches!(face, PackagesFace::Auto { allow_late_imports: true });
    let cached = face
        .grammar()
        .map_err(|e| err("source.infra", e, Span { start: 0, end: 0 }))?;
    let pages = std::rc::Rc::new(PageStore::new());
    let snap = Snapshot::from_text(&pages, src);
    let rule = |name: &str| {
        cached
            .program
            .rules
            .iter()
            .position(|r| r.name == name)
            .map(|i| ace_syntax_runtime::program::RULE_KIND_BASE + i as u32)
    };
    let field = |tree: &CstTree, n, name: &str| {
        cached
            .program
            .field_id(name)
            .and_then(|f| tree.field_child(n, f))
    };
    let text = |tree: &CstTree, n| {
        let (a, b) = tree.abs_range(n);
        snap.read_str(a, b).expect("CST source range")
    };
    let use_item_p = rule("use-item-p");
    let use_tail_p = rule("use-tail-p");
    let auto_use_tail_p = rule("auto-use-tail-p");
    let auto_use_super_item = rule("auto-use-super-item");
    let auto_use_super_sym = rule("auto-use-super-sym-item");
    let use_alias = rule("use-alias");
    // PLAN-1350：`use.web <fn>[, <fn>] from "<path>"`（仅 age-package 裁剪存在）。
    let age_use_web_fn = rule("age-use-web-fn-item");
    let age_use_web_fn_tail = rule("age-use-web-fn-tail");
    let tok_r_super = cached
        .program
        .tokens
        .iter()
        .position(|t| t.name == "r-super")
        .map(|i| ace_syntax_runtime::program::TOKEN_KIND_BASE + i as u32);
    let public_item = rule("public-item");
    let const_item = rule("const-item");
    let var_item = rule("var-item");
    let auto_var_item = rule("auto-var-item");
    // PLAN-981（IF-981-REF）：`pub node Foo {..}` —— 公共 node 声明的导出面。
    let age_pub_node = rule("age-pub-node-item");
    // PLAN-981（IF-981-ORIGINAL）：模块级 `let` 与符号表导入。
    let age_let_item = rule("age-let-item");
    let age_use_sym = rule("age-use-sym-item");
    let age_use_sym_tail = rule("age-use-sym-tail");
    // PLAN-980 ④-A：`use <module>.<name>: a, b` 点分成员导入（包面此前零投影）。
    let age_use_module = rule("age-use-module-item");
    let age_use_import_tail = rule("age-use-import-tail");
    // PLAN-980 P3：`style NAME [(params)] = <text>`（仅 age-package；str const/fn 糖）。
    let style_item = rule("style-item");
    let style_param = rule("style-param");
    let style_param_ty_ann = rule("style-param-ty-ann");
    let style_param_default = rule("style-param-default");
    // PLAN-1043（T-03）/PLAN-966（T-02）：项位 CT 选择/需求规则 id（仅
    // packages-ct 裁剪存在；plain 面全 None → 分支不可达，行为不变）。
    let fn_require_p = rule("fn-require-p");
    let ct_item = rule("ct-item");
    let in_use_rule = rule("in-use");
    // public-item 的 `body` 字段指向 public-body 分派节点；实体是其首个非 trivia 孩子。
    let public_body = |tree: &CstTree, node: u32| -> Option<u32> {
        field(tree, node, "body").and_then(|b| {
            tree.children(b)
                .into_iter()
                .find(|&c| tree.node(c).flags & ace_syntax_runtime::cst::FLAG_TRIVIA == 0)
        })
    };
    // 收集 use-path 节点内按源序排列的全部 ident / super 叶（head + 各 seg）。
    let path_segments = |tree: &CstTree, path_node: u32| -> Vec<String> {
        let mut idents: Vec<(u64, String)> = Vec::new();
        let mut stack = vec![path_node];
        while let Some(n) = stack.pop() {
            let k = tree.kind(n);
            if k == cached.kinds.tok_ident || Some(k) == tok_r_super {
                let (a, _) = tree.abs_range(n);
                idents.push((a, text(tree, n)));
            }
            for c in tree.children(n).into_iter().rev() {
                stack.push(c);
            }
        }
        idents.sort_by(|a, b| a.0.cmp(&b.0));
        idents.into_iter().map(|(_, s)| s).collect()
    };
    let mut declarations = std::collections::BTreeMap::new();
    let mut exports = std::collections::BTreeSet::new();
    let mut type_exports = std::collections::BTreeSet::new();
    let mut spec_exports = std::collections::BTreeSet::new();
    let mut const_exports = std::collections::BTreeSet::new();
    let mut imports = Vec::new();
    // PLAN-980 ④-A：导入项自身的 span（引用集要把导入拼写排除在外）。
    let mut import_spans: Vec<(usize, usize)> = Vec::new();
    let mut store_import_modules = std::collections::BTreeMap::new();
    let mut age_store_owners = std::collections::BTreeMap::new();
    let mut inactive_hosts = Vec::new();
    // PLAN-980 P3：style 字面量表（用法投影期替换用）与待解析的 ident 复制。
    let mut style_lits: std::collections::BTreeMap<String, String> =
        std::collections::BTreeMap::new();
    let mut style_copies: Vec<(String, String, Span, bool)> = Vec::new();
    let mut blocked_style_calls = std::collections::BTreeSet::new();
    let mut age_deferred_styles = std::collections::BTreeMap::new();
    let mut requires = Vec::new();
    let mut ct_items = Vec::new();
    // PLAN-981：本模块的 AGE 领域候选（仅 age-package 面有内容）。
    let mut age_components = Vec::new();
    let mut saw_decl = false;
    let mut items = Vec::new();
    let mut specs = Vec::new();
    let mut source_metadata = super::SourceMetadata::default();
    let mut web_imports = Vec::new();
    let node_span = |tree: &CstTree, n| {
        let (start, end) = tree.abs_range(n);
        crate::atom_text::Span {
            start: start as usize,
            end: end as usize,
        }
    };
    for tree in &trees {
        // PLAN-963（V-G06）：模块级记录模板推迟到扁平程序后统单态化——跨模块
        // 使用点必须命中同一实例符号（包/模块身份已进符号）。
        // PLAN-946（T-02）：aggregates 面按 Aggregates 域投影（集合族语句/
        // 表达式语句/`?T` 形状按 962 域投影）；plain/ct 面保持 TextRecord。
        // PLAN-972（T-02）：packages-aggregates-ct 同按 Aggregates 域投影
        //（其 #in 落位声明共享同一域）。
        let proj_profile = if face_is_auto {
            SourceProfile::Auto
        } else if face.aggregates_proj() {
            SourceProfile::Aggregates
        } else {
            SourceProfile::TextRecord
        };
        let (program, metadata, tree_specs) = if super::lex::collect_leaves(tree).is_empty()
            && !tree.has_error_nodes()
        {
            // PLAN-1188（T-03）：空包模块（0 字节 / 仅空白或注释的目录入口 `mod.at`）
            // 在包前门合法，投影为空项列表；单文件非包前门仍保持原空文件拒绝合同。
            (
                crate::source::ast::Program { items: Vec::new() },
                super::SourceMetadata::default(),
                Vec::new(),
            )
        } else {
            project::project_program_deferring_templates_with_specs(
                &cached.program,
                &cached.kinds,
                tree,
                &snap,
                proj_profile,
                // PLAN-981：AGE 作者面（age-package 裁剪）——浮点字面量等合法。
                matches!(face, PackagesFace::Age { .. }),
            )
            .map_err(|diags| {
                if matches!(face, PackagesFace::Age { .. }) {
                    refine_age_package_syntax_diag(cached, tree, &snap, diags)
                } else {
                    diags
                }
            })?
        };
        source_metadata
            .pragmas
            .merge(metadata.pragmas)
            .map_err(|diagnostic| vec![diagnostic])?;
        source_metadata.annotations.extend(metadata.annotations);
        source_metadata
            .projected_type_names
            .extend(metadata.projected_type_names);
        let payload_records: Vec<_> = if matches!(face, PackagesFace::Age { .. }) {
            program.items.iter().filter_map(|item| match item {
                crate::source::ast::Item::Type(record) if record.type_params.is_empty() => {
                    Some(record.name.name.clone())
                }
                _ => None,
            }).collect()
        } else {
            Vec::new()
        };
        let specializes_legacy_vm = matches!(face, PackagesFace::Age { .. })
            && src.contains("Env") && src.contains("track")
            && unshadowed_package_env(cached, tree, &snap, &program);
        items.extend(program.items);
        specs.extend(tree_specs);
        // PLAN-981（IF-981-MODULE）：AGE 领域候选从**同一次** CST 里投影，
        // 与普通包项并排记录（结构名按 Schema 的 role 归属，不按拼写猜）。
        // PLAN-1350：Web 函数导入是包侧事实（不进 program.items）。名字、路径与
        // 源位置原样记录；绑定由宿主在包绑定前经 `AgeWebImports` 供给。
        if let Some(kind_web) = age_use_web_fn {
            let mut stack = vec![tree.root];
            let mut nodes = Vec::new();
            while let Some(n) = stack.pop() {
                if tree.kind(n) == kind_web {
                    nodes.push(n);
                    continue;
                }
                for c in tree.children(n) {
                    stack.push(c);
                }
            }
            nodes.sort_by_key(|&n| tree.abs_range(n).0);
            let nontrivia = |n: u32| {
                tree.children(n)
                    .into_iter()
                    .filter(|&c| tree.node(c).flags & ace_syntax_runtime::cst::FLAG_TRIVIA == 0)
                    .collect::<Vec<_>>()
            };
            for node in nodes {
                let (kw_start, _) = tree.abs_range(node);
                let kind_leaf = field(tree, node, "kind").expect("use.web kind");
                let spelled = text(tree, kind_leaf);
                let kids = nontrivia(node);
                let path_leaf = kids.last().copied().expect("use.web path literal");
                let from_leaf = kids[kids.len() - 2];
                if spelled != "web" || text(tree, from_leaf) != "from" {
                    let (a, b) = tree.abs_range(node);
                    return Err(err(
                        "source.use-web.syntax",
                        format!(
                            "`use.{spelled}` is not the Web function import; the spelling is `use.web <fn>[, <fn>] from \"<path>\"`"
                        ),
                        Span { start: a as usize, end: b as usize },
                    ));
                }
                let (pa, pb) = tree.abs_range(path_leaf);
                let mut path = text(tree, path_leaf);
                if path.starts_with('"') && path.ends_with('"') && path.len() >= 2 {
                    path = path[1..path.len() - 1].to_string();
                }
                let head_leaf = field(tree, node, "head").expect("use.web head");
                let ident_at = |leaf: u32| {
                    let (a, b) = tree.abs_range(leaf);
                    crate::source::ast::Ident {
                        name: text(tree, leaf),
                        span: Span { start: a as usize, end: b as usize },
                    }
                };
                let mut syms = vec![ident_at(head_leaf)];
                for c in &kids[1..] {
                    if Some(tree.kind(*c)) != age_use_web_fn_tail {
                        continue;
                    }
                    syms.push(ident_at(field(tree, *c, "name").expect("use.web name")));
                }
                web_imports.push(crate::source::ast::UseWebItem {
                    syms,
                    path,
                    path_span: Span { start: pa as usize + 1, end: pb as usize - 1 },
                    span: Span {
                        start: kw_start as usize,
                        end: pb as usize,
                    },
                });
            }
        }
        // 只有 `age-package` 裁剪存在 `age-node-c-item` 规则，其余面保持空集。
        //
        // 每条文本叶随即脱糖成**普通隐藏函数**并进本模块 items —— 这样共享
        // 绑定器会像对待普通函数一样给它 mangle 符号/平移 span/走唯一 verify，
        // 领域层不另建求值路径。
        if matches!(face, PackagesFace::Age { .. }) {
            let mut nodes = project::project_component_nodes(
                &cached.program,
                &cached.kinds,
                tree,
                &snap,
                SourceProfile::AgePackage,
                widget_lists,
                store_imports.as_ref(),
            )?;
            // PLAN-105 T-02（U03 真语料 013/015，S1）：**同源 store 声明 → 组件内联**
            // ——字段加前缀、`.store.<f>` 改写为前缀字段、`store.<Msg>()` → 前缀消息
            // 函数（与组件面 `compile_age_component` 同一条变换）。
            let mut stores = project::project_component_stores(
                &cached.program,
                &cached.kinds,
                tree,
                &snap,
                SourceProfile::AgePackage,
            )?;
            if specializes_legacy_vm {
                for store in &mut stores {
                    crate::source::age_component::specialize_legacy_vm_store(store, &mut inactive_hosts);
                }
            }
            let mut imported: Vec<(String, crate::source::age_component::ComponentStore)> = Vec::new();
            if let Some(scope) = &store_imports {
                for declaration in &tree.decls {
                    let mut node = declaration.node;
                    if tree.kind(node) == cached.kinds.item {
                        let Some(child) = tree.children(node).into_iter().find(|&child| {
                            tree.node(child).flags & ace_syntax_runtime::cst::FLAG_TRIVIA == 0
                        }) else { continue };
                        node = child;
                    }
                    if Some(tree.kind(node)) != age_use_sym {
                        continue;
                    }
                    let module = text(tree, field(tree, node, "module").expect("use module"));
                    let head = field(tree, node, "head").expect("use head");
                    let names = std::iter::once(head).chain(tree.children(node).into_iter()
                        .filter(|&child| Some(tree.kind(child)) == age_use_sym_tail)
                        .filter_map(|child| field(tree, child, "sym")));
                    for symbol in names {
                        let name = text(tree, symbol);
                        let Some((key, store)) = scope.resolve(&module, &name).map_err(|message| {
                            err("source.age.store-import", message, node_span(tree, symbol))
                        })? else {
                            continue;
                        };
                        if imported.iter().any(|(_, seen)| seen.name.name == store.name.name)
                            || stores.iter().any(|seen| seen.name.name == store.name.name)
                        {
                            return Err(err("source.age.store-import",
                                "an AGE unit may bind each Store at most once".into(), node_span(tree, symbol)));
                        }
                        let mut store = store.clone();
                        // A single use can select multiple Stores. Their symbol
                        // spans are distinct and contain no consumer expressions.
                        anchor_imported_store(&mut store, node_span(tree, symbol));
                        let (_, owner_module) = key.split_once("::").expect("qualified Store module");
                        store_import_modules.insert(tree.abs_range(symbol).0, owner_module.to_string());
                        imported.push((key, store));
                    }
                }
            }
            // PLAN-111：绑定一个 Store 也要绑定**它自己读的** Store——023 的
            // `ArticleStore` handler 读 `AuthStore.me.token`，而 home 页只
            // `use article_store: ArticleStore`。沿 Store 单元记录的 use 边求
            // 闭包；解析不到的符号不是 Store（函数/类型导入），跳过。
            if !imported.is_empty() {
                if let Some(scope) = &store_imports {
                    let mut cursor = 0;
                    while cursor < imported.len() {
                        let dependencies = imported[cursor].1.imports.clone();
                        let anchor = imported[cursor].1.span;
                        cursor += 1;
                        for (module, symbol) in dependencies {
                            if imported.iter().any(|(_, seen)| seen.name.name == symbol)
                                || stores.iter().any(|seen| seen.name.name == symbol)
                            {
                                continue;
                            }
                            let Ok(Some((key, provider))) = scope.resolve(&module, &symbol) else {
                                continue;
                            };
                            if imported.iter().any(|(seen, _)| *seen == key) {
                                continue;
                            }
                            let mut store = provider.clone();
                            anchor_imported_store(&mut store, anchor);
                            imported.push((key, store));
                        }
                    }
                }
            }
            if !imported.is_empty() {
                for (owner, store) in &imported {
                    age_store_owners
                        .entry((store.span.start, store.span.end))
                        .or_insert_with(std::collections::BTreeSet::new)
                        .insert(owner.clone());
                }
                for widget in &mut nodes {
                    for (module, store) in &imported {
                        widget.payload_records.extend(store.messages.iter().flat_map(|message| message.payload.iter().cloned()));
                        widget.imported_stores.push(crate::source::age_component::ImportedStore {
                            module: module.clone(), name: store.name.name.clone(), fields: Vec::new(),
                        });
                        widget.stores.push(store.clone());
                        // PLAN-120（T-14）：无 `msg` 块的 legacy widget——`.Msg(i) ->
                        // { store.Msg(i) } 的载荷按 store 声明回填（缺省 `str` 会让
                        // store 体里的 `.tabs[i]` 报 index-type）。
                        crate::source::age_component::bind_store_delegation_payloads(widget, store);
                    }
                    for store in &stores {
                        // 同源 store 与导入 store 并存时按名去重后再追加。
                        if !widget.stores.iter().any(|seen| seen.name.name == store.name.name) {
                            widget.stores.push(store.clone());
                        }
                    }
                    let prev_items = items.len();
                    crate::source::age_component::inline_store_decl_with_helpers(widget, &mut items)?;
                    for item in &items[prev_items..] {
                        if let crate::source::ast::Item::Fn(f) = item {
                            declarations.insert(f.name.name.clone(), f.name.span);
                        }
                    }
                }
            } else if let Some(first) = nodes.first_mut() {
                // PLAN-119：**同源前置 store** 已由投影归到首个 node，这里追加
                // 会把它算成两条（`inline_store_decl` 的 `len() > 1` 具名拒——
                // 038 Minesweeper 实证：prepared 源仅 1 条 `store` 声明仍报
                // `multiple store declarations per node`）。按名去重后再追加。
                for store in stores.drain(..) {
                    if !first.stores.iter().any(|seen| seen.name.name == store.name.name) {
                        first.stores.push(store);
                    }
                }
                let prev_items = items.len();
                crate::source::age_component::inline_store_decl_with_helpers(first, &mut items)?;
                for item in &items[prev_items..] {
                    if let crate::source::ast::Item::Fn(f) = item {
                        declarations.insert(f.name.name.clone(), f.name.span);
                    }
                }
            }
            // PLAN-981（W1 跨模块实例身份，2026-11-18 第六批）：场景的
            // `Send`/`SendArgs` **声明级**核对（arity/载荷域）移到包级一次核
            // ——`ForNode{node}` 的下标是**包级组件声明序**，在逐模块循环里用
            // 本模块的 nodes 索引会误拒跨模块定向（UI058 T-05 实测：两模块各
            // 一个 node 时 `ForNode{1}` 报 "package declares 1 component(s)"）。
            // 逐 node 的**执行**脱糖本来就用包级 `node_index`（`instance_stmts`
            // 按 `op.node_scope()` 过滤），故这里删掉局部预检不影响语义。
            for mut node in nodes {
                if specializes_legacy_vm {
                    crate::source::age_component::specialize_legacy_vm_guards(&mut node, &mut inactive_hosts);
                }
                node.payload_records.extend(payload_records.iter().cloned());
                // The checked interaction contract carries Vec3 by value. Admit
                // its nominal type here so scenario desugaring can emit an
                // ordinary typed value; package binding still resolves the
                // author's Vec3 declaration/import and the constructor fields.
                if node.messages.iter().any(|message| {
                    crate::source::age_resources::is_raycast_message(&message.name)
                        && message.payload.iter().any(|ty| ty == "Vec3")
                }) && node.view.scene_components.iter().any(|row| {
                    row.kind == "cameraController3d"
                        || (crate::source::age_resources::supports_pickable(&row.kind)
                            && row.attrs.iter().any(|attr| attr.key == "pickable"))
                }) {
                    node.payload_records.push("Vec3".into());
                }
                crate::source::age_component::inline_package_handler_computed_members(&mut node)?;
                // PLAN-1097 T-03b: the single-source path inlines computed
                // members into text leaves and view items
                // (`inline_computed_members`); the package path only did the
                // handlers, so `text .month_label` kept a `self.month_label`
                // read in the event lane (016).
                crate::source::age_component::inline_computed_members(&mut node)?;
                // PLAN-1190（026）：在 handler 中被写或按对象行迭代的 view-data 列表
                // 升格为可变 `List` model 字段；其余只读 view-data 仍走 PLAN-1153 局部物化。
                let extra_vd = store_imports
                    .as_ref()
                    .and_then(|stores| stores.view_data_override(&node.name.name));
                crate::source::age_component::materialize_mutable_view_data_lists(&mut node, extra_vd);
                // PLAN-1153（026）：handler 里非待定面的 view-data 读解析到物化局部。
                crate::source::age_component::rewrite_package_handler_view_data_reads(&mut node);
                if !node.fields.iter().any(|field| field.name == "store") {
                    if let Some(span) = node.handlers.iter().find_map(|handler| {
                        crate::source::age_component::stmt_refs_store(&handler.stmts)
                    }) {
                        return Err(err(
                            "source.age.component-unsupported",
                            "model has no field `store`. Declare the store in the same package unit."
                                .to_string(),
                            span,
                        ));
                    }
                }
                items.extend(node.inferred_records.iter().cloned().map(crate::source::ast::Item::Type));
                for param in &node.params {
                    use crate::source::ast::{ExprKind, TypeRef, TypeWord};

                    let Some(default) = &param.default else {
                        continue;
                    };
                    let supported = node.legacy_widget
                        && match param.ty.as_str() {
                            "List" => match (&param.collection_type, &default.kind) {
                                (None, _) => crate::source::age_package::legacy_widget_default_list_element(default).is_some(),
                                (Some(ann), ExprKind::ArrayLit(items)) => {
                                    let text_elements = matches!(&ann.kind, TypeRef::Generic { args, .. }
                                        if matches!(args.as_slice(), [element]
                                            if matches!(element.kind, TypeRef::Builtin(TypeWord::Str | TypeWord::StrOwned))));
                                    !text_elements || items.iter().all(|item| matches!(item.kind, ExprKind::StrLit(_)))
                                }
                                _ => false,
                            },
                            "str" | "Str" => matches!(default.kind, ExprKind::StrLit(_)),
                            "bool" => matches!(default.kind, ExprKind::BoolLit(_)),
                            "int" | "i32" => matches!(default.kind, ExprKind::IntLit(_)),
                            // PLAN-117（U05 031 真语料）：`zoom: float = 1.0` 等
                            // 标量默认（image_viewport 头参）——浮点字面量在 AGE
                            // 面投影为 TypedLit{F32/F64}（含整数默认的合法宽松）。
                            "float" | "f32" => matches!(
                                default.kind,
                                ExprKind::TypedLit { ty: crate::source::ast::TypeWord::Float | crate::source::ast::TypeWord::Double | crate::source::ast::TypeWord::F64, .. } | ExprKind::IntLit(_)
                            ),
                            _ => false,
                        };
                    if !supported {
                        return Err(err(
                            "source.age.widget-param-default",
                            format!(
                                "unsupported default for widget parameter `{}` of type `{}`",
                                param.name, param.ty
                            ),
                            default.span,
                        ));
                    }
                }
                // R64-4：包内节点下标——多 node 同名字段的状态函数需要它消歧。
                let node_index = node_base + age_components.len();
                let behavior_start = items.len();
                let mut text_fns = Vec::new();
                // PLAN-981 B-W1（IF-981-PROOF-AV）：场景属性值函数的登记事实
                //（AV 观察通道的入口；与发射的 `{prefix}scene_*` 函数同序）。
                let mut scene_fns: Vec<crate::source::age_package::AgeSceneValueFn> = Vec::new();
                // PLAN-981 B-W1（IF-981-PARAMS-B）：未派发 handler 的声明语义
                // 检查函数（check_value 闭包独占 items 期间先收集，最后统一入列）。
                let mut handler_check_items: Vec<crate::source::ast::Item> = Vec::new();
                // PLAN-981：把场景里的 `Tick` 归一到本 node 实际声明的生命周期
                // 消息拼写（`Life.Tick` 优先），再交给共享脱糖/检查。
                let node_scenario =
                    crate::source::age_package::resolve_tick_spelling(scenario, &node);
                // `model` 字段：按场景实例数脱糖成普通状态函数
                // `__age_state_<i>_<field>()`（init + 该实例的定向 ops + 返回）。
                // 静态面（`instances == 0`）仍生成**实例 0** 的状态，否则文本叶里的
                // 字段引用没有绑定——"静态"只表示不额外复制实例，不等于没有 model。
                let state_instances = if node_scenario.instances == 0 {
                    1
                } else {
                    node_scenario.instances
                };
                if !skip_static_scenario_fns {
                for inst in 0..state_instances {
                    let mut initializer_checked = false;
                    for f in &node.fields {
                        // Bracket-annotated component lists are internal to the
                        // view and handlers. Explicit package List types also have
                        // checked state functions for view expressions and loops.
                        //
                        // PLAN-116（U05 030 `playlist.at`）：**动态**列表拼写
                        // `[]T`（`var groups []str = []`）与 `List<T>` 同值域，
                        // 同样需要一条视图可调的具名访问器——否则子 widget 的
                        // live_view（`evaluate_widget_view` 只传 inputs）在
                        // `for g in .groups` 处无通道可调。定长 `[N]T` 仍不发。
                        let ty_text = f.ty.trim_start();
                        if ty_text.starts_with('[') && !ty_text.starts_with("[]") {
                            continue;
                        }
                        // One complete initializer still binds every field in
                        // declaration order. Only the final observation differs.
                        let ret = crate::source::age_component::model_type(f, true)?;
                        // The package binder still needs every typed getter for
                        // computed and view references. Register declarations
                        // only for siblings discarded before HIR projection.
                        let signature_only = initializer_checked
                            && crate::source::age_package::single_initializer_body();
                        initializer_checked = true;
                        let stmts = if signature_only {
                            Vec::new()
                        } else {
                            let mut stmts = match crate::source::age_component::instance_stmts(
                                inst,
                                node_index,
                                &node,
                                &node_scenario,
                                &std::collections::HashMap::new(),
                                true,
                            ) {
                                Ok(s) => s,
                                Err(ds) => return Err(ds),
                            };
                            stmts.push(crate::source::ast::Stmt::Return {
                                value: crate::source::ast::Expr {
                                    span: f.span,
                                    kind: crate::source::ast::ExprKind::Var(
                                        crate::source::ast::Ident {
                                            name: crate::source::age_component::local_name(
                                                inst, &f.name,
                                            ),
                                            span: f.span,
                                        },
                                    ),
                                },
                                span: f.span,
                            });
                            stmts
                        };
                        items.push(crate::source::ast::Item::Fn(crate::source::ast::FnItem {
                            name: crate::source::ast::Ident {
                                name: crate::source::age_component::state_fn_name_at(
                                    node_index, inst, &f.name,
                                ),
                                span: f.span,
                            },
                            type_params: Vec::new(),
                            params: Vec::new(),
                            ret,
                            body: crate::source::ast::Block {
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
                }
                }
                let mut scoped_items: Vec<crate::source::ast::Item> = Vec::new();
                let mut event_items: Vec<crate::source::ast::Item> = Vec::new();
                // 文本叶：每个实例一份求值函数（字段引用 → 该实例状态函数调用）。
                // 静态面同样按实例 0 生成（与上面的状态函数一致：有 model 就有状态，
                // "静态"只表示不复制实例，不表示叶可以无绑定地脱离 model）。
                let view_option_guards = crate::source::age_package::view_option_guards(&node);
                if !skip_static_scenario_fns {
                for inst in 0..state_instances {
                    let binding = crate::source::age_component::FieldBinding::state_at(
                        node_index, inst, &node,
                    );
                    for member in node.members.iter().filter(|member| member.role == "computed") {
                        if let Some(value) = &member.value {
                            // PLAN-1153（026）：实参里的 view-data 读按原字面量内联。
                            let inlined = crate::source::age_package::inline_view_data_reads(&node, value);
                            let value = inlined.as_ref().unwrap_or(value);
                            let bound = crate::source::age_component::rename_expr(value, binding, &node.fields)?;
                            let name = crate::source::age_package::computed_fn_name_at(
                                node_index, inst, &member.name,
                            );
                            items.push(crate::source::age_package::computed_fn(name, bound));
                        }
                    }
                    for leaf in &node.view.texts {
                        let name = format!(
                            "{}{}_{}",
                            crate::source::age_package::AGE_PACKAGE_HIDDEN_PREFIX,
                            age_components.len(),
                            text_fns.len()
                        );
                        let bound = match crate::source::age_component::rename_expr(
                            &leaf.expr,
                            binding,
                            &node.fields,
                        ) {
                            Ok(b) => b,
                            Err(ds) => return Err(ds),
                        };
                        // PLAN-105 T-02（U03）：int 文本叶走 TextDisplay。
                        let mut text = crate::source::age_package::hidden_fn(
                                &name,
                                &bound,
                                leaf.expr.span,
                                crate::source::age_component::text_leaf_is_int_field(
                                    &leaf.expr,
                                    &node.fields,
                                ) || crate::source::age_component::text_leaf_is_int_param(
                                    &leaf.expr,
                                    &node.params,
                                ),
                            );
                        let body = std::mem::take(&mut text.body.stmts);
                        text.body.stmts = crate::source::age_package::wrap_view_option_guards(
                            body, &view_option_guards, leaf.expr.span, |cond| {
                                crate::source::age_component::rename_expr(cond, binding, &node.fields)
                            },
                        )?;
                        // The flat projection has no visibility result.
                        // A conditional text evaluator has an empty inactive value.
                        if matches!(text.body.stmts.first(), Some(crate::source::ast::Stmt::If { .. })) {
                            let span = leaf.expr.span;
                            text.body.stmts.push(crate::source::ast::Stmt::Return {
                                value: crate::source::ast::Expr {
                                    span, kind: crate::source::ast::ExprKind::StrLit(String::new()),
                                },
                                span,
                            });
                        }
                        items.push(crate::source::ast::Item::Fn(text));
                        text_fns.push((name, leaf.span));
                    }
                }
                }
                // B-LANGUAGE-I（R59-3）：`design` / 成员槽位的**值表达式**也必须进
                // 唯一 verify。此前只投影形状，于是 `design { theme: nosuch_ident }`、
                // `computed { double => count + "x" }` 之类的非法输入被静默接受；
                // 现在按文本叶同一机制生成检查函数（`let` 绑定 + 定值返回），
                // 名字解析/类型/可见性都由共享检查判定，诊断落回作者 span。
                {
                    let component_index = age_components.len();
                    let mut value_fns = 0usize;
                    let mut check_value = |expr: &crate::source::ast::Expr, loops: &[&crate::source::age_component::ComponentViewFor]| -> Result<(), Vec<Diagnostic>> {
                        let name = format!(
                            "{}val_{}_{}",
                            crate::source::age_package::AGE_PACKAGE_HIDDEN_PREFIX,
                            component_index,
                            value_fns
                        );
                        value_fns += 1;
                        items.push(crate::source::ast::Item::Fn(
                            crate::source::age_package::hidden_value_fn(
                                &name, &node, node_index, expr, loops, &view_option_guards,
                            )?,
                        ));
                        Ok(())
                    };
                    if !skip_static_scenario_fns {
                    for d in &node.design {
                        if let Some(v) = &d.value {
                            check_value(v, &[])?;
                        }
                    }
                    // R60-4：`if` 形态的条件/分支同样进唯一 verify。
                    for d in &node.design {
                        for part in [&d.then_value, &d.else_value] {
                            if let Some(v) = part {
                                check_value(v, &[])?;
                            }
                        }
                        // R61-3：条件必须能当 bool 用——用 `!cond` 把它放进布尔
                        // 位置（`!` 只接受 bool），诊断落在条件表达式上。
                        if let Some(cond) = &d.cond {
                            let neg = crate::source::ast::Expr {
                                span: cond.span,
                                kind: crate::source::ast::ExprKind::Unary {
                                    op: crate::source::ast::UnaryOp::Not,
                                    operand: Box::new(cond.clone()),
                                },
                            };
                            check_value(&neg, &[])?;
                        }
                    }
                    for m in &node.members {
                        if let Some(v) = &m.value {
                            if m.role == "timer" {
                                use crate::source::ast::{BinOp, Expr, ExprKind};
                                check_value(&Expr {
                                    kind: ExprKind::Binary {
                                        op: BinOp::And,
                                        lhs: Box::new(v.clone()),
                                        rhs: Box::new(Expr { kind: ExprKind::BoolLit(true), span: v.span }),
                                    },
                                    span: v.span,
                                }, &[])?;
                            } else if m.role != "computed" {
                                // The per-instance computed function already
                                // checks this value and provides it to the view.
                                check_value(v, &[])?;
                            }
                        }
                    }
                    // R61-4：view 元素/属性行里的表达式（属性值、内联 lambda 赋值）
                    // 同样进唯一 verify——`class: nosuch_ident` 不能静默通过。
                    // PLAN-981（B-LANGUAGE-V，980/A 真实源）：`onclick: .Msg` 这类
                    // **事件绑定**是事实，不是值表达式——`.Msg` 不是 `self` 字段引用，
                    // 不能送进值 verify（否则整源报 `no local named self`）。
                    fn event_binding_msg<'a>(
                        en: &'a crate::source::age_component::ComponentViewEntry,
                        msgs: &[String],
                    ) -> Option<&'a str> {
                        if !en.is_event {
                            return None;
                        }
                        match &en.value {
                            crate::source::age_component::ComponentEntryValue::Expr(
                                crate::source::ast::Expr {
                                    kind: crate::source::ast::ExprKind::Field { base, name },
                                    ..
                                },
                            ) if matches!(
                                base.kind,
                                crate::source::ast::ExprKind::Var(ref v) if v.name == "self"
                            ) =>
                            {
                                msgs.iter()
                                    .find(|m| **m == name.name)
                                    .map(|_| name.name.as_str())
                            }
                            _ => None,
                        }
                    }

                    // PLAN-980 lambda-if 刀：lambda 体 if 条件表达式入绑定
                    // 验证（镜像 view 条件节点 Cond 的条件入列；赋值 RHS 已
                    // 由深平铺 assigns 覆盖）。
                    fn push_stmt_conds<'a>(
                        stmts: &'a [crate::source::age_component::ComponentStmt],
                        emit: &mut impl FnMut(&'a crate::source::ast::Expr),
                    ) {
                        use crate::source::age_component::ComponentStmt;
                        for st in stmts {
                            if let ComponentStmt::If {
                                cond, then, els, ..
                            } = st
                            {
                                emit(cond);
                                push_stmt_conds(then, emit);
                                if let Some(e) = els {
                                    push_stmt_conds(e, emit);
                                }
                            }
                        }
                    }
                    use crate::source::age_component::{
                        ComponentViewDataField, ComponentViewFor,
                    };
                    use crate::source::age_package::ScopedViewCheck;
                    use crate::source::ast::Expr;

                    #[derive(Default)]
                    struct ViewChecks<'a> {
                        plain: Vec<ScopedViewCheck<'a>>,
                        scoped: Vec<(ScopedViewCheck<'a>, Vec<&'a ComponentViewFor>)>,
                    }
                    impl<'a> ViewChecks<'a> {
                        fn push(&mut self, check: ScopedViewCheck<'a>, loops: &[&'a ComponentViewFor]) {
                            if !loops.is_empty() {
                                self.scoped.push((check, loops.to_vec()));
                            } else if matches!(check, ScopedViewCheck::Value(_)
                                | ScopedViewCheck::Condition(_) | ScopedViewCheck::Key(_))
                            {
                                self.plain.push(check);
                            }
                        }
                    }
                    fn collect_item_exprs<'a>(
                        items: &'a [crate::source::age_component::ComponentViewItem],
                        msgs: &[String],
                        view_data: &[ComponentViewDataField],
                        loops: &mut Vec<&'a ComponentViewFor>,
                        inert: bool,
                        checks: &mut ViewChecks<'a>,
                    ) -> Result<(), Vec<Diagnostic>> {
                        use crate::source::age_component::{ComponentClassPart, ComponentEntryValue, ComponentViewItem};
                        use crate::source::ast::{Expr, ExprKind};
                        for it in items {
                            match it {
                                ComponentViewItem::Text(text) => {
                                    checks.push(ScopedViewCheck::Text(&text.expr), loops);
                                }
                                ComponentViewItem::Element(e) => {
                                    if let Some(l) = &e.label {
                                        // PLAN-1153：惰性循环体内没有循环作用域，label 不进检查。
                                        let check = if inert {
                                            continue;
                                        } else if loops.is_empty() {
                                            ScopedViewCheck::Value(l)
                                        } else {
                                            ScopedViewCheck::Text(l)
                                        };
                                        checks.push(check, loops);
                                    }
                                    collect_item_exprs(&e.items, msgs, view_data, loops, inert, checks)?;
                                }
                                ComponentViewItem::For(f) => {
                                    let data_name = match &f.iter.kind {
                                        ExprKind::Var(id) => Some(&id.name),
                                        ExprKind::Field { base, name }
                                            if matches!(&base.kind, ExprKind::Var(id) if id.name == "self") =>
                                                Some(&name.name),
                                        _ => None,
                                    };
                                    let static_data = inert || (loops.is_empty() && data_name
                                        .is_some_and(|name| view_data.iter().any(|field| &field.name == name)));
                                    if static_data {
                                        collect_item_exprs(&f.items, msgs, view_data, loops, true, checks)?;
                                    } else {
                                        loops.push(f);
                                        checks.push(ScopedViewCheck::Iteration, loops);
                                        if let Some(key) = &f.key {
                                            checks.push(ScopedViewCheck::Key(key), loops);
                                        }
                                        collect_item_exprs(&f.items, msgs, view_data, loops, false, checks)?;
                                        loops.pop();
                                    }
                                }
                                // PLAN-980 view-if：条件表达式入绑定验证 +
                                // 双子树照走。
                                ComponentViewItem::Cond(c) => {
                                    // PLAN-1153（026 真语料）：view-data 字面量循环体按惰性游走，不带循环作用域；
                                    // 体内引用循环变量的表达式不能当普通检查压入（会以 `no local named` 拒）。
                                    if !inert {
                                        checks.push(ScopedViewCheck::Condition(&c.cond), loops);
                                    }
                                    collect_item_exprs(&c.then_items, msgs, view_data, loops, inert, checks)?;
                                    collect_item_exprs(&c.else_items, msgs, view_data, loops, inert, checks)?;
                                }
                                ComponentViewItem::Entry(en) => {
                                    if inert || event_binding_msg(en, msgs).is_some() || en.message_call().is_some() {
                                        continue;
                                    }
                                    match &en.value {
                                        // A text-list prop carries authored text values. Check
                                        // those values without lowering the list as a scalar.
                                        ComponentEntryValue::Expr(Expr {
                                            kind: ExprKind::ArrayLit(items),
                                            ..
                                        }) if !en.is_event => {
                                            // PLAN-113（026 真语料）：文字列表属性
                                            // 除全文本外也收**全整数**列表
                                            //（`pageSizes: [10, 25, 50]` 分页容量候选）；
                                            // 混合 str/int 或其它类型保持拒（p114
                                            // 契约：文字列表属性=同质字面量）。
                                            let homogeneous =
                                                items.iter().all(|i| matches!(i.kind, ExprKind::StrLit(_)))
                                                    || items.iter().all(|i| matches!(i.kind, ExprKind::IntLit(_)))
                                                    || items.iter().all(|i| matches!(i.kind, ExprKind::ObjectLit { .. }));
                                            if !homogeneous {
                                                let item = items
                                                    .iter()
                                                    .find(|i| !matches!(i.kind, ExprKind::StrLit(_)))
                                                    .unwrap_or(&items[0]);
                                                return Err(vec![crate::source::age_h0::text_diag(
                                                    "source.age.view-list",
                                                    "a literal view property list requires homogeneous text (or integer) values",
                                                    item.span,
                                                )]);
                                            }
                                            for value in items {
                                                checks.push(ScopedViewCheck::Value(value), loops);
                                            }
                                        }
                                        ComponentEntryValue::Expr(x) => {
                                            let kind = match en.key.as_str() {
                                                "key" => ScopedViewCheck::Key(x),
                                                "text" | "label" | "placeholder" | "class" | "style" | "d" | "fill" | "stroke"
                                                    if !loops.is_empty() => ScopedViewCheck::Text(x),
                                                _ => ScopedViewCheck::Value(x),
                                            };
                                            checks.push(kind, loops);
                                        }
                                        ComponentEntryValue::Lambda { assigns, stmts, .. } => {
                                            for a in assigns {
                                                checks.push(ScopedViewCheck::Value(&a.rhs), loops);
                                            }
                                            let mut conditions = Vec::new();
                                            push_stmt_conds(stmts, &mut |cond| conditions.push(cond));
                                            for cond in conditions {
                                                checks.push(ScopedViewCheck::Condition(cond), loops);
                                            }
                                        }
                                        // PLAN-1072 刀B：条件样式 cond 入绑定
                                        // 验证（两臂为字面量/替换后字面量）。
                                        // PLAN-106：else-if 链臂 cond 一并入列。
                                        ComponentEntryValue::If {
                                            cond,
                                            else_chain,
                                            ..
                                        } => {
                                            checks.push(ScopedViewCheck::Condition(cond), loops);
                                            for (c, _) in else_chain {
                                                checks.push(ScopedViewCheck::Condition(c), loops);
                                            }
                                        }
                                        ComponentEntryValue::ClassList(parts) => {
                                            if !matches!(en.key.as_str(), "style" | "class") {
                                                return Err(vec![crate::source::age_h0::text_diag(
                                                    "source.age.class-list",
                                                    "a conditional class list requires a style or class property",
                                                    en.span,
                                                )]);
                                            }
                                            for part in parts {
                                                match part {
                                                    ComponentClassPart::Value(value) => checks.push(ScopedViewCheck::Value(value), loops),
                                                    ComponentClassPart::If { cond, then_value, else_value } => {
                                                        checks.push(ScopedViewCheck::Condition(cond), loops);
                                                        checks.push(ScopedViewCheck::Value(then_value), loops);
                                                        checks.push(ScopedViewCheck::Value(else_value), loops);
                                                    }
                                                }
                                            }
                                        }
                                        ComponentEntryValue::ChildEvent(_) => {}
                                    }
                                }
                            }
                        }
                        Ok(())
                    }
                    let declared_msgs: Vec<String> =
                        node.messages.iter().map(|m| m.name.clone()).collect();
                    let mut checks = ViewChecks::default();
                    for tree in std::iter::once(node.view.tree.as_slice())
                        .chain(node.view.named_trees.iter().map(|(_, items)| items.as_slice()))
                    {
                        collect_item_exprs(
                            tree, &declared_msgs, &node.view_data, &mut Vec::new(), false,
                            &mut checks,
                        )?;
                    }
                    for check in checks.plain {
                        match check {
                            ScopedViewCheck::Condition(expr) => {
                                let negated = Expr {
                                    span: expr.span,
                                    kind: crate::source::ast::ExprKind::Unary {
                                        op: crate::source::ast::UnaryOp::Not,
                                        operand: Box::new(expr.clone()),
                                    },
                                };
                                check_value(&negated, &[])?;
                            }
                            ScopedViewCheck::Value(expr) | ScopedViewCheck::Key(expr) => check_value(expr, &[])?,
                            _ => unreachable!("plain view checks are values, conditions, or keys"),
                        }
                    }
                    let scoped_items_cur = checks.scoped.into_iter().enumerate().map(|(index, (value, loops))| {
                        let symbol = format!(
                            "{}view_{}_{}",
                            crate::source::age_package::AGE_PACKAGE_HIDDEN_PREFIX,
                            component_index, index,
                        );
                        crate::source::age_package::check_scoped_view_value(
                            symbol, &node, node_index, &loops, value, &view_option_guards,
                        )
                    }).collect::<Result<Vec<_>, _>>()?;
                    scoped_items.extend(scoped_items_cur);
                    let mut event_index = 0;
                    for tree in std::iter::once(node.view.tree.as_slice())
                        .chain(node.view.named_trees.iter().map(|(_, items)| items.as_slice()))
                    {
                        crate::source::age_package::walk_view_message_calls(
                            tree,
                            "",
                            &mut Vec::new(),
                            &mut |element_tag, entry, loops| {
                                let symbol = format!(
                                    "{}event_{}_{}",
                                    crate::source::age_package::AGE_PACKAGE_HIDDEN_PREFIX,
                                    component_index,
                                    event_index,
                                );
                                event_index += 1;
                                if let Some(item) = crate::source::age_package::check_view_message_call(
                                    symbol, &node, node_index, element_tag, entry, loops,
                                )? {
                                    event_items.push(item);
                                }
                                Ok(())
                            },
                        )?;
                    }
                } // if !skip_static_scenario_fns (view / state checks)
                    // R59-3 尾项：lifecycle/watch 体内语句——RHS 进唯一 verify，LHS 字段
                    // 必须是本 node 的 model 字段（否则具名拒绝，不静默写不存在的字段）。
                    // R65-3：widget 形 handler 必须指向本 node 声明的消息（未声明的
                    // legacy 回调由 project.rs `admit_legacy_widget_handlers` 在投影
                    // 时按组件面同律合成——026 `on { .DbToggle(id) -> }` 真语料）。
                    for h in &node.handlers {
                        if h.from_widget && !node.messages.iter().any(|m| m.name == h.msg) {
                            return Err(vec![crate::source::age_h0::text_diag(
                                "source.age.msg-unknown",
                                format!(
                                    "handler `{}` names a message that no `msg` block declares \
                                     in this node",
                                    h.msg
                                ),
                                h.span,
                            )]);
                        }
                    }
                    crate::source::age_component::check_handler_bindings(&node)?;
                    // PLAN-981 B-W1（IF-981-PARAMS-B）：每个 handler 铸一个隐藏
                    // 检查函数（形参 = 真函数参数，载荷类型来自声明拼写）——
                    // **未派发**的 handler 也按原声明语义进唯一 verify。名字在
                    // 包隐藏前缀下取**独立子族**（`hv_`），不与文本/值函数撞名。
                    if !skip_static_scenario_fns {
                        for hi in 0..node.handlers.len() {
                            match crate::source::age_component::handler_check_fn(
                                &node,
                                node_index,
                                hi,
                                crate::source::age_package::AGE_PACKAGE_HANDLER_PREFIX,
                                true,
                            ) {
                                Some(Ok(item)) => handler_check_items.push(item),
                                Some(Err(ds)) => return Err(ds),
                                None => {}
                            }
                        }
                    }
                    // R61-2：`watch` 的每个源必须是本 node 的 model 字段。
                    for m in &node.members {
                        // R62-2：诊断落在**源 token** 上；修饰形只检查头字段。
                        for (source, source_span) in m.sources.iter().zip(m.source_spans.iter()) {
                            let head = source.split('.').next().unwrap_or(source);
                            let is_property = m.watch_body.is_some()
                                && crate::source::age_package::widget_value_params(&node).iter()
                                    .any(|parameter| parameter.name == head
                                        && crate::source::age_package::widget_prop_type(parameter).is_some());
                            if !is_property && !node.fields.iter().any(|f| f.name == head) {
                                return Err(vec![crate::source::age_h0::text_diag(
                                    "source.age.member-field",
                                    format!(
                                        "`{source}` is not a model field or value property of this node; \
                                         the `{}` member watches it",
                                        m.role
                                    ),
                                    *source_span,
                                )]);
                            }
                        }
                    }
                    if !skip_static_scenario_fns {
                        for (index, m) in node.members.iter().enumerate() {
                            if m.watch_body.is_some() {
                                handler_check_items.push(crate::source::age_component::watch_check_fn(
                                    &node, node_index, index, "__age_p_hidden_wv_", m,
                                )?);
                                continue;
                            }
                            for (field, rhs) in &m.stmts {
                                if !node.fields.iter().any(|f| f.name == *field) {
                                    return Err(vec![crate::source::age_h0::text_diag(
                                        "source.age.member-field",
                                        format!(
                                            "`{field}` is not a `model` field of this node; \
                                             the `{}` member assigns it",
                                            m.role
                                        ),
                                        rhs.span,
                                    )]);
                                }
                                check_value(rhs, &[])?;
                            }
                        }
                    } else {
                        for m in &node.members {
                            if m.watch_body.is_none() {
                                for (field, rhs) in &m.stmts {
                                    if !node.fields.iter().any(|f| f.name == *field) {
                                        return Err(vec![crate::source::age_h0::text_diag(
                                            "source.age.member-field",
                                            format!(
                                                "`{field}` is not a `model` field of this node; \
                                                 the `{}` member assigns it",
                                                m.role
                                            ),
                                            rhs.span,
                                        )]);
                                    }
                                }
                            }
                        }
                    }
                    items.extend(handler_check_items);
                    items.extend(event_items);
                    items.extend(scoped_items);
                }
                crate::source::age_component::check_handler_bindings(&node)?; // PLAN-981（IF-981-ORIGINAL）：场景属性值降级成普通求值函数，
                  // 与文本叶同一机制——共享 verify 检查它，领域行引用其 def id。
                  // 不另建求值器，也不把手写数值当常量。
                let widget_inputs = crate::source::age_package::widget_input_params(&node);
                for item in &mut items[behavior_start..] {
                    if let crate::source::ast::Item::Fn(function) = item {
                        function.params.splice(..0, widget_inputs.iter().cloned());
                    }
                }
                let reads_model_pose = crate::source::age_package::has_extended_model_pose(&node);
                for (si, scene) in node.view.scene_components.iter().enumerate() {
                    let has_model_pose = reads_model_pose
                        && scene.kind == "model3d"
                        && scene.attrs.iter().any(|attr| attr.key == "model");
                    // PLAN-981：属性名在**一行内必须唯一**。此前重复键被静默接受，
                    // 后值覆盖前值、零诊断——写两遍 `kind:` 的作者得不到任何反馈。
                    let mut seen_keys: std::collections::BTreeMap<&str, Span> =
                        std::collections::BTreeMap::new();
                    for attr in &scene.attrs {
                        if let Some(first) = seen_keys.insert(attr.key.as_str(), attr.span) {
                            let msg = format!(
                                "attribute `{}` is written twice on `{}` (first at byte {}, \
                                 again at byte {})",
                                attr.key, scene.name, first.start, attr.span.start
                            );
                            return Err(vec![crate::source::age_h0::text_diag(
                                if crate::source::age_resources::is_opaque_pbr_row(&scene.kind) {
                                    "source.age.pbr-unsupported"
                                } else {
                                    "source.age.scene-attr-duplicate"
                                },
                                msg,
                                attr.span,
                            )]);
                        }
                    }
                    for (ai, attr) in scene.attrs.iter().enumerate() {
                        let name = format!(
                            "{}scene_{}_{}_{}",
                            crate::source::age_package::AGE_PACKAGE_HIDDEN_PREFIX,
                            age_components.len(),
                            si,
                            ai
                        );
                        // PLAN-981（IF-981-ORIGINAL）：按**属性类别**校验，而不是
                        // 把所有值塞进同一个值函数：
                        //  - `kind:` 是冻结几何符号（circle/quad）→ 查符号表；
                        //  - `material:`/`tint:` 是具名资源引用 → 查导入/声明事实；
                        //  - 其余是普通 Auto 值 → 降级成函数交共享 verify。
                        // 该场景行是不是 2D 叶（`shape2d`）——决定 `kind:` 是否适用。
                        let is_2d_leaf = scene.kind == "shape2d";
                        // 3D 叶种类必须属于冻结集合（`cylinder3d`/`model3d`/`group3d`）；
                        // 2D 场景只允许 `shape2d`（以及 `Disc` 这类组件实例名）。
                        if !matches!(scene.kind.as_str(), "shape2d" | "group2d" | "tilemap")
                            && !scene
                                .kind
                                .chars()
                                .next()
                                .is_some_and(|c| c.is_ascii_uppercase())
                            && !crate::source::age_resources::is_3d_element(&scene.kind)
                        {
                            return Err(vec![crate::source::age_h0::text_diag(
                                "source.age.scene-element",
                                format!(
                                    "`{}` is not an AGE scene element (2D: `shape2d` or a \
                                     component name; 3D: cylinder3d/model3d/group3d)",
                                    scene.kind
                                ),
                                scene.span,
                            )]);
                        }
                        // 属性必须**适用于**该元素（`yaw:` 不属 shape2d 等）。
                        if !crate::source::age_resources::attr_applies_to(
                            scene.kind.as_str(),
                            attr.key.as_str(),
                        ) {
                            return Err(vec![crate::source::age_h0::text_diag(
                                if crate::source::age_resources::is_opaque_pbr_row(&scene.kind) {
                                    "source.age.pbr-unsupported"
                                } else {
                                    "source.age.scene-attr"
                                },
                                format!("`{}` does not apply to `{}`", attr.key, scene.kind),
                                attr.span,
                            )]);
                        }
                        use crate::source::age_resources::AttrValueKind;
                        // 组件实例的属性名就是该 node 声明的**参数名**，作者自定，
                        // 无法在 `attr_value_kind` 的扁平表里穷举。故实例上的未知键
                        // 按普通值处理；`shape2d` / 3D 元素仍只接受已知属性。
                        let is_component_instance =
                            !crate::source::age_resources::is_3d_element(scene.kind.as_str())
                                && !matches!(scene.kind.as_str(), "shape2d" | "group2d" | "tilemap");
                        let kind = match crate::source::age_resources::scene_attr_value_kind(
                            &scene.kind,
                            &attr.key,
                        ) {
                            Some(AttrValueKind::Value) if has_model_pose => {
                                crate::source::age_package::model_pose_value_kind(attr)
                                    .unwrap_or(AttrValueKind::Value)
                            }
                            Some(k) => k,
                            None if is_component_instance => {
                                crate::source::age_resources::AttrValueKind::Value
                            }
                            None => {
                                return Err(vec![crate::source::age_h0::text_diag(
                                    "source.age.scene-attr",
                                    format!(
                                        "`{}` is not an AGE 2D scene attribute (expected \
                                         kind/position/size/material/visible, or x/y/diameter/tint)",
                                        attr.key
                                    ),
                                    attr.span,
                                )]);
                            }
                        };
                        match kind {
                            AttrValueKind::GeometryKind => {
                                // `kind:` 只属于 **2D** 叶（`shape2d`）——规范里
                                // `view-2d` 的叶是 `shape2d { kind: circle|quad }`，
                                // 而 `view-3d` 的叶种类是元素名本身（`cylinder3d`
                                // 等），没有 `kind` 属性。两套符号表不可互套。
                                if !is_2d_leaf {
                                    return Err(vec![crate::source::age_h0::text_diag(
                                        "source.age.scene-attr",
                                        format!(
                                            "`kind` is a `shape2d` (view-2d) attribute; \
                                             `{elem}` declares its kind by its element name",
                                            elem = scene.kind
                                        ),
                                        attr.span,
                                    )]);
                                }
                                let spelled = match &attr.value.kind {
                                    crate::source::ast::ExprKind::Var(id) => id.name.clone(),
                                    _ => String::new(),
                                };
                                if !crate::source::age_resources::is_geometry_kind(&spelled) {
                                    return Err(vec![crate::source::age_h0::text_diag(
                                        "source.age.scene-kind",
                                        format!(
                                            "`kind` must be one of the frozen AGE geometry \
                                             symbols (circle/quad), got `{spelled}`"
                                        ),
                                        attr.value.span,
                                    )]);
                                }
                            }
                            AttrValueKind::Layer => {
                                // PLAN-981（G1，2026-11-18 裁定）：`layer: render-only`
                                // ——冻结符号行（专用文法臂已保证值是单 token；
                                // 组件实例/3D 上的 `layer:` 也落本臂并按元素拒）。
                                // 语义：该行可见但**不进碰撞候选集**（typed 事实进
                                // `AgeSceneRow.layer`；`cpu` 面同步 Symbol）。
                                if !is_2d_leaf {
                                    return Err(vec![crate::source::age_h0::text_diag(
                                        "source.age.scene-attr",
                                        format!(
                                            "`layer` is a `shape2d` (view-2d) attribute; it does \
                                             not apply to `{}`",
                                            scene.kind
                                        ),
                                        attr.span,
                                    )]);
                                }
                                let spelled = match &attr.value.kind {
                                    crate::source::ast::ExprKind::Var(id) => id.name.clone(),
                                    _ => String::new(),
                                };
                                if spelled
                                    != crate::source::age_resources::AGE_ROW_LAYER_RENDER_ONLY
                                {
                                    return Err(vec![crate::source::age_h0::text_diag(
                                        "source.age.scene-layer",
                                        format!(
                                            "`layer` accepts one frozen symbol `render-only` \
                                             (visible, not a collision candidate), got `{spelled}`"
                                        ),
                                        attr.value.span,
                                    )]);
                                }
                            }
                            AttrValueKind::ResourceRef => {
                                // 具名资源引用：值必须是**引用形状**（不是字面量/任意
                                // 表达式）。名字是否存在、是否可见——本层**不能**担保
                                // （实测：不存在的 `tint: no_such_resource` 曾静默通过）。
                                // 故把引用**降级成求值函数**，由共享 resolver/binder 按
                                // 960 的导入/可见性规则真正解析符号；这里只拒绝非引用形状。
                                let literal = matches!(
                                    &attr.value.kind,
                                    crate::source::ast::ExprKind::IntLit(_)
                                        | crate::source::ast::ExprKind::BoolLit(_)
                                        | crate::source::ast::ExprKind::StrLit(_)
                                        | crate::source::ast::ExprKind::TupleLit(_)
                                        | crate::source::ast::ExprKind::Unary { .. }
                                        | crate::source::ast::ExprKind::Binary { .. }
                                );
                                if literal {
                                    return Err(vec![crate::source::age_h0::text_diag(
                                        "source.age.scene-resource",
                                        format!(
                                            "`{}` must name a resource (`resources.<symbol>`), \
                                             not a literal or computed value",
                                            attr.key
                                        ),
                                        attr.value.span,
                                    )]);
                                }
                                // 引用的**存在性/可见性/端口类型**由前门用 binder 事实
                                // 裁定（`age_package::check_scene_resource_refs`）；这里
                                // 不伪造值类型，也不降级成函数（目标声明决定其类型）。
                            }
                            AttrValueKind::TileMapScalar => {}
                            AttrValueKind::PbrMaterialRef => {}
                            AttrValueKind::PhysicsLiteral
                            | AttrValueKind::EffectsLiteral
                            | AttrValueKind::LargeSceneLiteral
                            | AttrValueKind::ComputeShaderLiteral
                            | AttrValueKind::AdvancedSimLiteral
                            | AttrValueKind::SplatLiteral => {}
                            AttrValueKind::PbrFloat | AttrValueKind::PbrVec3 | AttrValueKind::PbrIndex
                            | AttrValueKind::ClipText | AttrValueKind::ClipFlag
                            | AttrValueKind::ClipFloat | AttrValueKind::ClipIndex => {
                                let evaluators = crate::source::age_package::stateful_scene_value_functions(
                                    &node, node_index, state_instances, scene, attr, kind, &name,
                                )?;
                                for (value, function) in evaluators {
                                    scene_fns.push(value);
                                    items.push(crate::source::ast::Item::Fn(function));
                                }
                            }
                            AttrValueKind::ProceduralKind
                            | AttrValueKind::ProceduralFloat
                            | AttrValueKind::ProceduralInt
                            | AttrValueKind::ProceduralBool
                            | AttrValueKind::ProceduralVec3
                            | AttrValueKind::ProceduralColor
                            | AttrValueKind::ProceduralTransformFn => {
                                let evaluators =
                                    crate::source::age_package::procedural_scene_value_functions(
                                        &node, node_index, state_instances, scene, attr, kind,
                                        &name,
                                    )?;
                                for (value, function) in evaluators {
                                    scene_fns.push(value);
                                    items.push(crate::source::ast::Item::Fn(function));
                                }
                            }
                            AttrValueKind::LightingEnvKind
                            | AttrValueKind::LightingFogMode
                            | AttrValueKind::LightingFloat
                            | AttrValueKind::InteractionBool
                            | AttrValueKind::InteractionLiteral
                            | AttrValueKind::InteractionTarget
                            | AttrValueKind::LightingVec3 => {
                                let evaluators =
                                    crate::source::age_package::lighting_env_scene_value_functions(
                                        &node, node_index, state_instances, scene, attr, kind,
                                        &name,
                                    )?;
                                for (value, function) in evaluators {
                                    scene_fns.push(value);
                                    items.push(crate::source::ast::Item::Fn(function));
                                }
                            }
                            AttrValueKind::PostFxFloat
                            | AttrValueKind::PostFxBool
                            | AttrValueKind::PostFxString => {
                                let evaluators =
                                    crate::source::age_package::postfx_scene_value_functions(
                                        &node, node_index, state_instances, scene, attr, kind,
                                        &name,
                                    )?;
                                for (value, function) in evaluators {
                                    scene_fns.push(value);
                                    items.push(crate::source::ast::Item::Fn(function));
                                }
                            }
                            AttrValueKind::SceneAssetSelection
                                if !matches!(&attr.value.kind, crate::source::ast::ExprKind::StrLit(_)) =>
                            {
                                return Err(vec![crate::source::age_h0::text_diag(
                                    "source.age.scene-asset-instance",
                                    "instance requires a nonempty literal node label",
                                    attr.value.span,
                                )]);
                            }
                            AttrValueKind::Value | AttrValueKind::SceneAssetSelection => {
                                match crate::source::age_package::hidden_fns_scene_value(
                                    &name,
                                    &attr.value,
                                    attr.span,
                                    &node.params,
                                ) {
                                    Some(fs) => {
                                        // PLAN-981 B-W1：按发射序登记 (row, attr,
                                        // 分量, 函数名, 形参数)——元组属性逐分量。
                                        let is_tuple = matches!(
                                            &attr.value.kind,
                                            crate::source::ast::ExprKind::TupleLit(_)
                                        );
                                        for (ci, f) in fs.iter().enumerate() {
                                            scene_fns.push(
                                                crate::source::age_package::AgeSceneValueFn {
                                                    row: scene.name.clone(),
                                                    attr: attr.key.clone(),
                                                    component: is_tuple.then_some(ci),
                                                    fn_name: f.name.name.clone(),
                                                    params: f.params.len(),
                                                    pbr_instance: None,
                                                },
                                            );
                                        }
                                        items.extend(
                                            fs.into_iter().map(crate::source::ast::Item::Fn),
                                        )
                                    }
                                    None => {
                                        return Err(vec![crate::source::age_h0::text_diag(
                                            "source.age.scene-value",
                                            format!(
                                                "scene attribute `{}` has a value shape this \
                                                 slice cannot type yet",
                                                attr.key
                                            ),
                                            attr.span,
                                        )]);
                                    }
                                }
                            }
                        }
                    }
                }
                age_components.push((node, text_fns, scene_fns));
            }
        }
        // PLAN-1043（T-03）：#in 结构投影器（共享同一声明子树投影引擎）。
        let mut in_face = ct_face.then(|| InFace {
            cached,
            snap: &snap,
            tree,
            proj: project::in_decl_projector(
                &cached.program,
                &cached.kinds,
                tree,
                &snap,
                proj_profile,
            ),
        });
        for d in &tree.decls {
            let node = if tree.kind(d.node) == cached.kinds.item {
                tree.children(d.node)
                    .into_iter()
                    .find(|&c| tree.node(c).flags & ace_syntax_runtime::cst::FLAG_TRIVIA == 0)
                    .unwrap_or(d.node)
            } else {
                d.node
            };
            let node = match project::attributed_owner(&cached.program, tree, node) {
                Some(owner) if project::attribute_targets_av(&cached.program, tree, &snap, node) => owner,
                Some(_) => continue,
                None => node,
            };
            let kind = tree.kind(node);
            // PLAN-980 P3（981 回签 (a)(c)(d)）：`style` 声明 = str const/fn 糖。
            // 裸 `style-item` 与其 `pub` 包装都归这里；默认值/插值/跨名引用具名拒。
            let style_node: Option<(u32, bool)> = if Some(kind) == style_item {
                Some((node, false))
            } else if Some(kind) == public_item {
                public_body(tree, node)
                    .and_then(|b| (Some(tree.kind(b)) == style_item).then_some((b, true)))
            } else {
                None
            };
            if let Some((st, is_pub)) = style_node {
                saw_decl = true;
                let name_leaf = field(tree, st, "name").expect("style name");
                let name = text(tree, name_leaf);
                let name_span = node_span(tree, name_leaf);
                let item_span = node_span(tree, node);
                let value_node = field(tree, st, "value").expect("style value");
                let value_span = node_span(tree, value_node);
                let value = project::project_expr_node(
                    &cached.program,
                    &cached.kinds,
                    tree,
                    &snap,
                    proj_profile,
                    value_node,
                );
                // A local conditional recipe remains a typed function. Its call in
                // the view must keep the actual expression (including Store reads)
                // so the selected branch changes whenever the model changes.
                let conditional = matches!(&value.kind, crate::source::ast::ExprKind::If { .. });
                let mut params: Vec<crate::source::ast::Param> = Vec::new();
                let mut recipe_problem = None;
                if let Some(pnode) = field(tree, st, "params") {
                    let mut found: Vec<u32> = Vec::new();
                    let mut stack = vec![pnode];
                    while let Some(n) = stack.pop() {
                        if Some(tree.kind(n)) == style_param {
                            found.push(n);
                        }
                        for c in tree.children(n) {
                            stack.push(c);
                        }
                    }
                    found.sort_by_key(|&n| tree.abs_range(n).0);
                    for sp in found {
                        let pname = text(tree, field(tree, sp, "name").expect("style param name"));
                        let pspan = node_span(tree, field(tree, sp, "name").expect("style param"));
                        let default_node = tree
                            .children(sp)
                            .into_iter()
                            .find(|&c| Some(tree.kind(c)) == style_param_default)
                            .and_then(|d| field(tree, d, "default"));
                        let ty_word = tree
                            .children(sp)
                            .into_iter()
                            .find(|&c| Some(tree.kind(c)) == style_param_ty_ann)
                            .and_then(|t| field(tree, t, "ty"))
                            .and_then(|t| field(tree, t, "word"))
                            .map(|w| text(tree, w));
                        let boolean = conditional && ty_word.as_deref() == Some("bool");
                        let mut default = None;
                        if let Some(def) = default_node {
                            if boolean {
                                let expr = project::project_expr_node(
                                    &cached.program,
                                    &cached.kinds,
                                    tree,
                                    &snap,
                                    proj_profile,
                                    def,
                                );
                                if !matches!(expr.kind, crate::source::ast::ExprKind::BoolLit(_)) {
                                    return Err(err(
                                        "source.age.style-defaults",
                                        format!("style parameter `{pname}` requires a boolean literal default"),
                                        node_span(tree, def),
                                    ));
                                }
                                default = Some(Box::new(expr));
                            } else {
                                let dspan = node_span(tree, def);
                                let diagnostic = Diagnostic::new(
                                    Stage::Text,
                                    "source.age.style-defaults",
                                    format!(
                                        "style recipe `{name}` declares an unsupported default value for parameter `{pname}`"
                                    ),
                                    dspan,
                                );
                                if !is_pub || !matches!(face, PackagesFace::Age { defer_styles: true }) {
                                    return Err(vec![diagnostic]);
                                }
                                recipe_problem.get_or_insert(diagnostic);
                            }
                        }
                        let ty = match ty_word.as_deref() {
                            Some("bool") if boolean => crate::source::ast::TypeWord::Bool,
                            None | Some("str") => crate::source::ast::TypeWord::Str,
                            Some(other) => {
                                return Err(err(
                                    "source.age.style-param",
                                    format!(
                                        "style parameter `{pname}` has type `{other}`; expected `str` or a conditional `bool` parameter"
                                    ),
                                    pspan,
                                ))
                            }
                        };
                        params.push(crate::source::ast::Param {
                            name: crate::source::ast::Ident {
                                name: pname,
                                span: pspan,
                            },
                            ty: crate::source::ast::TypeAnn {
                                kind: crate::source::ast::TypeRef::Builtin(ty),
                                span: pspan,
                            },
                            mode: crate::source::ast::ParamMode::Default,
                            default,
                            span: pspan,
                        });
                    }
                }
                if !conditional || params.is_empty() || !params.iter().all(|param| {
                    matches!(param.ty.kind, crate::source::ast::TypeRef::Builtin(crate::source::ast::TypeWord::Bool))
                }) {
                    blocked_style_calls.insert(name.clone());
                }
                if !params.is_empty() && matches!(&value.kind,
                    crate::source::ast::ExprKind::StrLit(lit) if lit.contains('{'))
                {
                    let diagnostic = Diagnostic::new(
                        Stage::Text,
                        "source.age.style-interp",
                        format!("style recipe `{name}` uses unsupported parameter interpolation"),
                        value_span,
                    );
                    if !is_pub || !matches!(face, PackagesFace::Age { defer_styles: true }) {
                        return Err(vec![diagnostic]);
                    }
                    recipe_problem.get_or_insert(diagnostic);
                }
                if let Some(diagnostic) = recipe_problem {
                    declarations.insert(name.clone(), item_span);
                    exports.insert(name.clone());
                    if age_deferred_styles.insert(name.clone(), diagnostic).is_some() {
                        return Err(err(
                            "source.module-duplicate-declaration",
                            format!("duplicate declaration `{name}`"),
                            name_span,
                        ));
                    }
                    continue;
                }
                // 零参 ident 复制（引用另一条本地 style 字面量）——延后解析，允许前向。
                if params.is_empty() {
                    if let crate::source::ast::ExprKind::Var(target) = &value.kind {
                        style_copies.push((name.clone(), target.name.clone(), value_span, is_pub));
                        continue;
                    }
                    if let crate::source::ast::ExprKind::Call { callee, .. } = &value.kind {
                        return Err(err(
                            "source.age.style-call",
                            format!(
                                "style `{name} = {}(…)` is a named pending surface in this slice \
                                 (parameterised style calls are not folded)",
                                callee.name
                            ),
                            value_span,
                        ));
                    }
                    if let crate::source::ast::ExprKind::StrLit(lit) = &value.kind {
                        style_lits.insert(name.clone(), lit.clone());
                    }
                    items.push(crate::source::ast::Item::Const(
                        crate::source::ast::ConstItem {
                            name: crate::source::ast::Ident {
                                name: name.clone(),
                                span: name_span,
                            },
                            ty: crate::source::ast::TypeAnn {
                                kind: crate::source::ast::TypeRef::Builtin(
                                    crate::source::ast::TypeWord::StrOwned,
                                ),
                                span: name_span,
                            },
                            value,
                            span: item_span,
                        },
                    ));
                } else {
                    items.push(crate::source::ast::Item::Fn(crate::source::ast::FnItem {
                        name: crate::source::ast::Ident {
                            name: name.clone(),
                            span: name_span,
                        },
                        type_params: Vec::new(),
                        params,
                        ret: crate::source::ast::TypeAnn {
                            kind: crate::source::ast::TypeRef::Builtin(
                                crate::source::ast::TypeWord::StrOwned,
                            ),
                            span: name_span,
                        },
                        body: crate::source::ast::Block {
                            stmts: vec![crate::source::ast::Stmt::Return {
                                value,
                                span: value_span,
                            }],
                            span: value_span,
                        },
                        span: item_span,
                        receiver: crate::source::ast::Receiver::Free,
                        owner: None,
                        script: false,
                        proto: false,
                        test_attribute: None,
                    }));
                }
                declarations.insert(name.clone(), item_span);
                if is_pub {
                    exports.insert(name);
                }
                continue;
            }
            // PLAN-1043（T-03）/PLAN-966（T-02）：项位编译期选择（`#in` 与
            // 独立 `#if/#is/#for`）——结构保持进 ct_items；含任何 use 的项属
            // 导入位（须在声明区前），只含声明的项视作声明项。
            if Some(kind) == ct_item {
                let span = node_span(tree, node);
                let has_use = subtree_has_kind(tree, node, in_use_rule);
                if has_use && saw_decl {
                    return Err(err(
                        "source.module-import-order",
                        "imports must precede declarations".into(),
                        span,
                    ));
                }
                if !has_use {
                    saw_decl = true;
                }
                let Some(face) = in_face.as_mut() else {
                    return Err(err(
                        "source.infra",
                        "compile-time items require the packages-ct face".into(),
                        span,
                    ));
                };
                let kind = face.ct_item_wrapper(node).map_err(|d| vec![d])?;
                ct_items.push(crate::source::packages::PackageCtItem {
                    kind,
                    span,
                    decl_slot: if face_is_auto {
                        items.partition_point(|item| item.span().start < span.start)
                    } else {
                        items.len()
                    },
                    import_slot: imports.len(),
                });
                continue;
            }
            // use 项（含 public-item 内的 use 尾）——路径/别名字段读取。
            // PLAN-981（IF-981-ORIGINAL）：`use mod: a, b` → 每个符号一条
            // 与 `use mod.a` **同义**的绑定（同一命名空间、同一可见性规则）。
            if Some(kind) == age_use_sym {
                if saw_decl && requires_import_prefix {
                    return Err(err(
                        "source.module-import-order",
                        "imports must precede declarations".into(),
                        node_span(tree, node),
                    ));
                }
                let module = text(tree, field(tree, node, "module").expect("use module"));
                let mut syms: Vec<(String, u64)> = Vec::new();
                let head = field(tree, node, "head").expect("use sym head");
                let (ha, _) = tree.abs_range(head);
                syms.push((text(tree, head), ha));
                for c in tree.children(node) {
                    if Some(tree.kind(c)) != age_use_sym_tail {
                        continue;
                    }
                    let leaf = field(tree, c, "sym").expect("use sym");
                    let (a, _) = tree.abs_range(leaf);
                    syms.push((text(tree, leaf), a));
                }
                for (sym, at) in syms {
                    let span = Span {
                        start: at as usize,
                        end: at as usize + sym.len(),
                    };
                    if imports
                        .iter()
                        .any(|i: &PackageImport| i.bound_name() == sym)
                    {
                        return Err(err(
                            "source.module-duplicate-import",
                            format!("duplicate imported name `{sym}`"),
                            span,
                        ));
                    }
                    imports.push(PackageImport {
                        path: vec![store_import_modules.remove(&at).unwrap_or_else(|| module.clone()), sym],
                        alias: None,
                        reexport: false,
                        span,
                    });
                }
                import_spans.push({
                    let (a, b) = tree.abs_range(node);
                    (a as usize, b as usize)
                });
            }
            // PLAN-980 ④-A：点分成员导入 `use <module>.<name>: a, b` —— 逐符号
            // 落成 3 段路径 [module, name, sym]（与包面 `use pkg.mod: a, b` 同义）。
            // 此前包面**没有任何投影分支**（解析后零事实）。
            if Some(kind) == age_use_module {
                if saw_decl && requires_import_prefix {
                    return Err(err(
                        "source.module-import-order",
                        "imports must precede declarations".into(),
                        node_span(tree, node),
                    ));
                }
                let module = text(tree, field(tree, node, "module").expect("use module"));
                let name = text(tree, field(tree, node, "name").expect("use member"));
                // PLAN-120（T-14）：`use bps.navigation.filetree.tree_util: …`
                // 的模块路径可多于两段——点分余段（`use-seg`）按源序接在
                // [package, module] 之后，投影成同一条点分模块路径。
                let mut module_path = vec![module, name];
                let use_seg = rule("use-seg");
                for child in tree.children(node) {
                    if Some(tree.kind(child)) != use_seg {
                        continue;
                    }
                    if let Some(seg) = field(tree, child, "seg") {
                        module_path.push(text(tree, seg));
                    }
                }
                let mut syms: Vec<(String, u64)> = Vec::new();
                if let Some(head) = field(tree, node, "import") {
                    let (a, _) = tree.abs_range(head);
                    syms.push((text(tree, head), a));
                }
                for c in tree.children(node) {
                    if Some(tree.kind(c)) != age_use_import_tail {
                        continue;
                    }
                    if let Some(leaf) = field(tree, c, "import") {
                        let (a, _) = tree.abs_range(leaf);
                        syms.push((text(tree, leaf), a));
                    }
                }
                for (sym, at) in syms {
                    let span = Span {
                        start: at as usize,
                        end: at as usize + sym.len(),
                    };
                    if imports
                        .iter()
                        .any(|i: &PackageImport| i.bound_name() == sym)
                    {
                        return Err(err(
                            "source.module-duplicate-import",
                            format!("duplicate imported name `{sym}`"),
                            span,
                        ));
                    }
                    let mut path = module_path.clone();
                    path.push(sym);
                    imports.push(PackageImport {
                        path,
                        alias: None,
                        reexport: false,
                        span,
                    });
                }
                import_spans.push({
                    let (a, b) = tree.abs_range(node);
                    (a as usize, b as usize)
                });
            }
            if Some(kind) == auto_use_super_sym {
                if saw_decl && requires_import_prefix {
                    return Err(err(
                        "source.module-import-order",
                        "imports must precede declarations".into(),
                        node_span(tree, node),
                    ));
                }
                let path_node = field(tree, node, "path").expect("use super path");
                let module_path = path_segments(tree, path_node);
                let mut syms: Vec<(String, u64)> = Vec::new();
                if let Some(head) = field(tree, node, "import") {
                    let (a, _) = tree.abs_range(head);
                    syms.push((text(tree, head), a));
                }
                for c in tree.children(node) {
                    if Some(tree.kind(c)) != age_use_import_tail {
                        continue;
                    }
                    if let Some(leaf) = field(tree, c, "import") {
                        let (a, _) = tree.abs_range(leaf);
                        syms.push((text(tree, leaf), a));
                    }
                }
                for (sym, at) in syms {
                    let span = Span {
                        start: at as usize,
                        end: at as usize + sym.len(),
                    };
                    if imports
                        .iter()
                        .any(|i: &PackageImport| i.bound_name() == sym)
                    {
                        return Err(err(
                            "source.module-duplicate-import",
                            format!("duplicate imported name `{sym}`"),
                            span,
                        ));
                    }
                    let mut path = module_path.clone();
                    path.push(sym);
                    imports.push(PackageImport {
                        path,
                        alias: None,
                        reexport: false,
                        span,
                    });
                }
                import_spans.push({
                    let (a, b) = tree.abs_range(node);
                    (a as usize, b as usize)
                });
            }
            let use_node = if Some(kind) == use_item_p || Some(kind) == auto_use_super_item {
                Some(node)
            } else if Some(kind) == public_item {
                public_body(tree, node).filter(|&b| {
                    Some(tree.kind(b)) == use_tail_p || Some(tree.kind(b)) == auto_use_tail_p
                })
            } else {
                None
            };
            if let Some(use_node) = use_node {
                let span = node_span(tree, node);
                if saw_decl && requires_import_prefix {
                    return Err(err(
                        "source.module-import-order",
                        "imports must precede declarations".into(),
                        span,
                    ));
                }
                let path_node = field(tree, use_node, "path").expect("use path");
                let path = path_segments(tree, path_node);
                // `as x` 住在 use-alias 子节点内（非直接字段）。
                let alias = tree
                    .children(use_node)
                    .into_iter()
                    .find(|&c| Some(tree.kind(c)) == use_alias)
                    .and_then(|a| field(tree, a, "alias"))
                    .map(|a| text(tree, a));
                let reexport = Some(kind) == public_item;
                let bound = alias
                    .clone()
                    .unwrap_or_else(|| path.last().cloned().unwrap_or_default());
                // PLAN-1064 T-MODULE-I r2: a ONE-segment path is the
                // module-scope import (`use demo` — declares the module
                // dependency edge; members stay qualified `demo.item`).
                // Re-exporting a whole module is a named rejection.
                if path.is_empty() {
                    return Err(err(
                        "source.module-path",
                        "module paths need at least `module` or `module.item`".into(),
                        span,
                    ));
                }
                if path.len() == 1 && reexport {
                    return Err(err(
                        "source.module-path",
                        "a whole module cannot be re-exported; re-export its items".into(),
                        span,
                    ));
                }
                if imports
                    .iter()
                    .any(|i: &PackageImport| i.bound_name() == bound)
                {
                    return Err(err(
                        "source.module-duplicate-import",
                        format!("duplicate imported name `{bound}`"),
                        span,
                    ));
                }
                if reexport {
                    // 重导出别名进入本模块公共面（下游 `use mod.alias` 可见）。
                    exports.insert(bound.clone());
                }
                imports.push(PackageImport {
                    path,
                    alias,
                    reexport,
                    span,
                });
                import_spans.push((span.start, span.end));
            } else if Some(kind) == public_item {
                saw_decl = true;
                let body = public_body(tree, node).expect("public body");
                let bkind = tree.kind(body);
                // PLAN-1043（T-02）：`pub spec fn` 需求声明（bodyless；只记
                // requires 清单，不进 items——body 由所选 provider 实现填充）。
                if Some(bkind) == fn_require_p {
                    let Some(face) = in_face.as_mut() else {
                        return Err(err(
                            "source.infra",
                            "`pub spec fn` requires the packages-ct face".into(),
                            node_span(tree, node),
                        ));
                    };
                    let require = face.require(body).map_err(|d| vec![d])?;
                    requires.push(require);
                    continue;
                }
                let (name, name_field) = if bkind == cached.kinds.fn_item {
                    let tail = tree
                        .children(body)
                        .into_iter()
                        .find(|&n| tree.kind(n) == cached.kinds.fn_tail)
                        .expect("fn tail");
                    (
                        text(tree, field(tree, tail, "name").expect("fn name")),
                        None,
                    )
                } else if bkind == cached.kinds.type_item.unwrap_or(u32::MAX) {
                    (
                        text(tree, field(tree, body, "name").expect("type name")),
                        Some("type"),
                    )
                } else if bkind == cached.kinds.spec_item.unwrap_or(u32::MAX) {
                    (
                        text(tree, field(tree, body, "name").expect("spec name")),
                        Some("spec"),
                    )
                } else {
                    (
                        text(tree, field(tree, body, "name").expect("const name")),
                        Some("const"),
                    )
                };
                declarations.insert(name.clone(), node_span(tree, node));
                exports.insert(name.clone());
                match name_field {
                    Some("type") => {
                        type_exports.insert(name);
                    }
                    Some("spec") => {
                        type_exports.insert(name.clone());
                        spec_exports.insert(name);
                    }
                    Some("const") => {
                        const_exports.insert(name);
                    }
                    _ => {}
                }
            } else if Some(kind) == age_pub_node {
                // PLAN-981（IF-981-REF）：`pub node Foo` 进本模块**公共面**，别的
                // 模块才能按 node 名引用其实例。可见性语义沿用 960 的 exports。
                saw_decl = true;
                let name = text(tree, field(tree, node, "name").expect("pub node name"));
                exports.insert(name.clone());
                declarations.insert(name, node_span(tree, node));
            } else if Some(kind) == age_let_item {
                // PLAN-981（IF-981-ORIGINAL）：`let name = expr` 是**不可变**模块
                // 绑定，语义等同 `const`（同初始化序、同跨模块 get）。资源模块靠
                // 这些名字对外供给，故进公共面；可见性仍由共享 binder 裁定。
                saw_decl = true;
                let name = text(tree, field(tree, node, "name").expect("let name"));
                exports.insert(name.clone());
                const_exports.insert(name.clone());
                declarations.insert(name, node_span(tree, node));
            } else if Some(kind) == const_item
                || Some(kind) == var_item
                || Some(kind) == auto_var_item
            {
                saw_decl = true;
                let name = text(tree, field(tree, node, "name").expect("global name"));
                declarations.insert(name, node_span(tree, node));
            } else if kind == cached.kinds.fn_item {
                saw_decl = true;
                let tail = tree
                    .children(node)
                    .into_iter()
                    .find(|&n| tree.kind(n) == cached.kinds.fn_tail)
                    .expect("fn tail");
                let name = text(tree, field(tree, tail, "name").expect("fn name"));
                declarations.insert(name, node_span(tree, node));
            } else if kind == cached.kinds.type_item.unwrap_or(u32::MAX)
                || kind == cached.kinds.spec_item.unwrap_or(u32::MAX)
            {
                saw_decl = true;
                let name = text(tree, field(tree, node, "name").expect("type or spec name"));
                declarations.insert(name, node_span(tree, node));
            }
        }
    }
    // PLAN-980 P3：零参 ident 复制（本地字面量）延后解析；跨模块/非字面量具名拒。
    for (name, target, span, is_pub) in style_copies {
        let Some(lit) = style_lits.get(&target).cloned() else {
            return Err(err(
                "source.age.style-call",
                format!(
                    "style `{name}` copies `{target}`, which is not a literal style declared in                      this module; imported/non-literal style references are a named pending                      surface in this slice"
                ),
                span,
            ));
        };
        items.push(crate::source::ast::Item::Const(
            crate::source::ast::ConstItem {
                name: crate::source::ast::Ident {
                    name: name.clone(),
                    span,
                },
                ty: crate::source::ast::TypeAnn {
                    kind: crate::source::ast::TypeRef::Builtin(
                        crate::source::ast::TypeWord::StrOwned,
                    ),
                    span,
                },
                value: crate::source::ast::Expr {
                    kind: crate::source::ast::ExprKind::StrLit(lit),
                    span,
                },
                span,
            },
        ));
        declarations.insert(name.clone(), span);
        if is_pub {
            exports.insert(name);
        }
    }
    // Resolve local style declarations now. Package imports are resolved after
    // the shared binder has checked their targets and visibility.
    // Reject unsupported recipes by their projected callee, without
    // interpreting the spelling of a view expression as source code.
    let mut import_names: std::collections::BTreeSet<String> =
        imports.iter().map(|i| i.bound_name().to_string()).collect();
    import_names.extend(blocked_style_calls);
    for (node, _texts, _scene) in &mut age_components {
        if let Err(d) =
            replace_style_in_items(&mut node.view.tree, &style_lits, &import_names, StyleScope::PackageModule)
        {
            return Err(vec![d]);
        }
    }
    // PLAN-980 ④-A：引用驱动（惰性）导入的**引用集**——本模块源里出现在导入项
    // 之外的标识符拼写（注释/字符串/导入项自身不计）。AGE 面用它跳过未被引用的
    // 导入（例如只声明不用的 `use themes.themes: Auto`），其它面保持 eager 语义。
    let mut referenced: std::collections::BTreeSet<String> = std::collections::BTreeSet::new();
    for tree in &trees {
        tree.for_each_leaf(|s, e, _k, is_error| {
            if is_error {
                return;
            }
            let (a, b) = (s as usize, e as usize);
            if import_spans.iter().any(|(x, y)| a >= *x && b <= *y) {
                return;
            }
            if inactive_hosts.iter().any(|span| a >= span.start && b <= span.end) {
                return;
            }
            if let Ok(spelled) = snap.read_str(s, e) {
                let ident = !spelled.is_empty()
                    && spelled
                        .chars()
                        .all(|c| c.is_ascii_alphanumeric() || c == '_')
                    && spelled
                        .chars()
                        .next()
                        .is_some_and(|c| c.is_ascii_alphabetic() || c == '_');
                if ident {
                    referenced.insert(spelled);
                }
            }
        });
    }
    // PLAN-981（W1 跨模块实例身份，2026-11-18 第六批）：场景 `Send`/`SendArgs`
    // 的**声明级**核对（arity/载荷域）不在本函数做——本函数是**逐模块**的，
    // 而 `ForNode{node}` 的下标是**包级组件声明序**（在逐模块用本模块 nodes
    // 索引会误拒跨模块定向）。该核对移到绑定器的包级聚合点
    // （`bind_packages_face_with`：`age_out` 收齐后一次核）。
    // 逐 node 的**执行**脱糖本来就用包级 `node_index`（`instance_stmts` 按
    // `op.node_scope()` 过滤），故这里不再需要局部预检。
    Ok(PackageSyntax {
        program: crate::source::ast::Program { items },
        specs,
        source_metadata,
        exports,
        type_exports,
        spec_exports,
        const_exports,
        imports,
        referenced,
        age_literal_styles: style_lits,
        age_deferred_styles,
        web_imports,
        age_widget_record_types: Default::default(),
        age_store_owners,
        grammar_id: format!("{}", cached.program.identity.grammar_id.0),
        source_hash: crate::runtime_contract::sha256_hex(src.as_bytes()),
        pieces: trees
            .into_iter()
            .map(|tree| {
                let placements = tree
                    .decls
                    .iter()
                    .enumerate()
                    .map(|(index, d)| {
                        let (start, end) = tree.abs_range(d.node);
                        let span = Span {
                            start: start as usize,
                            end: end as usize,
                        };
                        crate::source::modules::DeclarationPlacement {
                            index,
                            mint: span,
                            current: span,
                        }
                    })
                    .collect();
                crate::source::modules::SyntaxPiece {
                    source: std::rc::Rc::from(src),
                    tree: Some(tree),
                    tokens: tokens.clone(),
                    placements,
                    stored_cst: None,
                }
            })
            .collect(),
        declarations,
        requires,
        ct_items,
        age_components,
    })
}

/// 子树内是否存在指定 rule kind 的节点（迭代）。
fn subtree_has_kind(tree: &CstTree, node: u32, kind: Option<u32>) -> bool {
    let Some(kind) = kind else {
        return false;
    };
    let mut stack = vec![node];
    while let Some(n) = stack.pop() {
        if tree.kind(n) == kind {
            return true;
        }
        for c in tree.children(n).into_iter().rev() {
            stack.push(c);
        }
    }
    false
}

/// PLAN-1043（T-03）：`#in` 结构投影面（packages-ct）——按 CST 字段读取
/// namespace/is/if/for/use 与声明子树（声明复用统一投影引擎），结构保持
/// 进 [`crate::source::packages::PackageCtIn`]；求值归绑定。
struct InFace<'a> {
    cached: &'a CachedGrammar,
    snap: &'a Snapshot,
    tree: &'a CstTree,
    proj: project::InDeclProjector<'a>,
}

impl<'a> InFace<'a> {
    fn rule(&self, name: &str) -> Option<u32> {
        self.cached
            .program
            .rules
            .iter()
            .position(|r| r.name == name)
            .map(|i| ace_syntax_runtime::program::RULE_KIND_BASE + i as u32)
    }
    fn field(&self, n: u32, name: &str) -> Option<u32> {
        self.cached
            .program
            .field_id(name)
            .and_then(|f| self.tree.field_child(n, f))
    }
    fn text(&self, n: u32) -> String {
        let (a, b) = self.tree.abs_range(n);
        self.snap.read_str(a, b).expect("CST source range")
    }
    fn span_of(&self, n: u32) -> crate::atom_text::Span {
        let (start, end) = self.tree.abs_range(n);
        crate::atom_text::Span {
            start: start as usize,
            end: end as usize,
        }
    }
    fn nontrivia(&self, n: u32) -> Vec<u32> {
        self.tree
            .children(n)
            .into_iter()
            .filter(|&c| self.tree.node(c).flags & ace_syntax_runtime::cst::FLAG_TRIVIA == 0)
            .collect()
    }

    /// 一个节点命中的规则名（`ct-item` 分派 wrapper 用；非规则节点返回空）。
    fn rule_of(&self, n: u32) -> &str {
        let k = self.tree.kind(n);
        let idx = k.wrapping_sub(ace_syntax_runtime::program::RULE_KIND_BASE) as usize;
        self.cached
            .program
            .rules
            .get(idx)
            .map(|r| r.name.as_str())
            .unwrap_or("")
    }

    fn ct_item_wrapper(
        &mut self,
        node: u32,
    ) -> Result<crate::source::packages::CtItemKind, Diagnostic> {
        let inner = self
            .nontrivia(node)
            .into_iter()
            .find(|&child| {
                matches!(
                    self.rule_of(child),
                    "in-item" | "ct-if-item" | "ct-is-item" | "ct-for-item"
                )
            })
            .unwrap_or(node);
        self.ct_item(inner)
    }

    /// PLAN-966（T-02）：一项位编译期选择（ct-item 的分派实体）→ 形态。
    fn ct_item(&mut self, node: u32) -> Result<crate::source::packages::CtItemKind, Diagnostic> {
        use crate::source::packages::CtItemKind;
        let kind = self.tree.kind(node);
        if Some(kind) == self.rule("in-item") {
            let (namespace, tail) = self.in_item(node)?;
            return Ok(CtItemKind::In { namespace, tail });
        }
        if Some(kind) == self.rule("ct-if-item") {
            let cond = self.ct_expr_field(node, "cond")?;
            let then = self.block(self.field(node, "then").expect("then block"))?;
            let els = self
                .nontrivia(node)
                .into_iter()
                .find(|&c| Some(self.tree.kind(c)) == self.rule("in-else"))
                .and_then(|e| self.field(e, "body"))
                .map(|b| self.block(b))
                .transpose()?;
            return Ok(CtItemKind::If { cond, then, els });
        }
        if Some(kind) == self.rule("ct-is-item") {
            let scrutinee = self.ct_expr_field(node, "scrutinee")?;
            let in_arm = self.rule("in-arm").expect("in-arm");
            let mut arms = Vec::new();
            for a in self
                .nontrivia(node)
                .into_iter()
                .filter(|&c| self.tree.kind(c) == in_arm)
            {
                arms.push(self.arm(a)?);
            }
            return Ok(CtItemKind::Is { scrutinee, arms });
        }
        if Some(kind) == self.rule("ct-for-item") {
            let var = self.text(self.field(node, "var").expect("for var"));
            let iter = self.field(node, "iter").expect("for iter");
            let (start, end) = self.range_bounds(iter)?;
            let body = self.block(self.field(node, "body").expect("for body"))?;
            return Ok(CtItemKind::For {
                var,
                start,
                end,
                body,
            });
        }
        Err(self.diag(
            "source.cte.in-stmt",
            "unsupported compile-time item form".into(),
            self.span_of(node),
        ))
    }

    fn diag(&self, code: &'static str, msg: String, span: crate::atom_text::Span) -> Diagnostic {
        Diagnostic::new(crate::atom_text::Stage::Text, code, msg, span)
    }

    /// `pub spec fn` 需求签名（fn-require-p 节点）。
    fn require(
        &mut self,
        node: u32,
    ) -> Result<crate::source::packages::PackageRequire, Diagnostic> {
        let (name, params, ret) = self.proj.require(node);
        if let Some(d) = self.proj.first_diag() {
            return Err(d);
        }
        Ok(crate::source::packages::PackageRequire {
            name: name.name.clone(),
            params,
            ret,
            span: name.span,
        })
    }

    /// 一个 `#in` 项（in-item 节点）→ 结构（槽位由调用方回填）。
    fn in_item(
        &mut self,
        node: u32,
    ) -> Result<(String, crate::source::packages::CtInTail), Diagnostic> {
        let namespace = self.text(self.field(node, "namespace").expect("#in namespace"));
        let tail_node = self.field(node, "tail").expect("#in tail");
        let inner = self
            .nontrivia(tail_node)
            .into_iter()
            .find(|&c| self.tree.child_count(c) > 0)
            .expect("in-tail dispatch");
        let in_is = self.rule("in-is").expect("packages-ct carries in-is");
        let tail = if self.tree.kind(inner) == in_is {
            let scrutinee = self.ct_expr_field(inner, "scrutinee")?;
            let in_arm = self.rule("in-arm").expect("in-arm");
            let mut arms = Vec::new();
            for a in self
                .nontrivia(inner)
                .into_iter()
                .filter(|&c| self.tree.kind(c) == in_arm)
            {
                arms.push(self.arm(a)?);
            }
            crate::source::packages::CtInTail::Is { scrutinee, arms }
        } else {
            crate::source::packages::CtInTail::Block(self.block(inner)?)
        };
        Ok((namespace, tail))
    }

    fn arm(&mut self, node: u32) -> Result<crate::source::packages::CtInArm, Diagnostic> {
        let pattern = self.text(self.field(node, "pattern").expect("arm pattern"));
        let qual = self
            .nontrivia(node)
            .into_iter()
            .find(|&c| Some(self.tree.kind(c)) == self.rule("in-arm-qual"))
            .and_then(|q| self.field(q, "qual"))
            .map(|q| self.text(q));
        let body_node = self.field(node, "body").expect("arm body");
        let inner = self
            .nontrivia(body_node)
            .into_iter()
            .find(|&c| self.tree.child_count(c) > 0)
            .expect("arm body dispatch");
        let body = if Some(self.tree.kind(inner)) == self.rule("in-use") {
            crate::source::packages::CtArmBody::Use(self.ct_use(inner, false)?)
        } else {
            crate::source::packages::CtArmBody::Block(self.block(inner)?)
        };
        Ok(crate::source::packages::CtInArm {
            qual,
            pattern,
            span: self.span_of(node),
            body,
        })
    }

    /// in-block 节点 → 语句列表（list-nl 源序）。
    fn block(&mut self, node: u32) -> Result<Vec<crate::source::packages::CtInStmt>, Diagnostic> {
        let in_stmt = self.rule("in-stmt").expect("in-stmt");
        let mut out = Vec::new();
        for c in self.nontrivia(node) {
            if self.tree.kind(c) == in_stmt {
                // in-stmt 的分派实体是其首个非 trivia 孩子。
                let inner = self
                    .nontrivia(c)
                    .into_iter()
                    .find(|&g| self.tree.child_count(g) > 0)
                    .unwrap_or(c);
                out.push(self.stmt(inner)?);
            }
        }
        Ok(out)
    }

    fn ct_expr_field(
        &mut self,
        node: u32,
        field: &str,
    ) -> Result<crate::source::packages::CtExpr, Diagnostic> {
        let n = self
            .field(node, field)
            .unwrap_or_else(|| panic!("field `{field}` on node kind {}", node));
        self.ct_expr(n)
    }

    /// in-ct-expr 规则节点 → pratt 结果 → CtExpr。
    fn ct_expr(&mut self, node: u32) -> Result<crate::source::packages::CtExpr, Diagnostic> {
        let inner = self
            .nontrivia(node)
            .into_iter()
            .find(|&c| self.tree.child_count(c) > 0)
            .unwrap_or(node);
        self.ct_expr_node(inner)
    }

    fn ct_expr_node(&mut self, node: u32) -> Result<crate::source::packages::CtExpr, Diagnostic> {
        use crate::source::packages::{CtBinOp, CtExpr};
        let kind = self.tree.kind(node);
        let k = &self.cached.kinds;
        let op = if kind == k.op_eq {
            Some(CtBinOp::Eq)
        } else if kind == k.op_ne {
            Some(CtBinOp::Ne)
        } else if kind == k.op_lt {
            Some(CtBinOp::Lt)
        } else if kind == k.op_le {
            Some(CtBinOp::Le)
        } else if kind == k.op_gt {
            Some(CtBinOp::Gt)
        } else if kind == k.op_ge {
            Some(CtBinOp::Ge)
        } else if kind == k.op_andand {
            Some(CtBinOp::And)
        } else if kind == k.op_oror {
            Some(CtBinOp::Or)
        } else {
            None
        };
        if let Some(op) = op {
            let kids = self.nontrivia(node);
            if kids.len() < 2 {
                return Err(self.diag(
                    "source.cte.in-expr",
                    "a compile-time comparison needs exactly two operands".into(),
                    self.span_of(node),
                ));
            }
            // 操作数取首/末孩子（算子叶可居中——与通用表达式投影同形）。
            let lhs = self.ct_expr_node(kids[0])?;
            let rhs = self.ct_expr_node(kids[kids.len() - 1])?;
            let span = lhs.span().join(rhs.span());
            return Ok(CtExpr::Bin {
                op,
                lhs: Box::new(lhs),
                rhs: Box::new(rhs),
                span,
            });
        }
        // primary：in-ct-unary 包 int-literal/true/false/ns-ref。取首个非
        // trivia 孩子（bool 字面量是 token 叶，不能按"有孩子"过滤）。
        let inner = if Some(kind) == self.rule("in-ct-unary") {
            self.nontrivia(node).into_iter().next().ok_or_else(|| {
                self.diag(
                    "source.cte.in-expr",
                    "expected a compile-time expression".into(),
                    self.span_of(node),
                )
            })?
        } else {
            node
        };
        let ik = self.tree.kind(inner);
        if ik == self.cached.kinds.int_literal {
            let mut value = String::new();
            let mut stack = vec![inner];
            while let Some(c) = stack.pop() {
                if self.tree.kind(c) == self.cached.kinds.tok_minus {
                    value.push('-');
                }
                if self.tree.kind(c) == self.cached.kinds.tok_int_lit {
                    value.push_str(&self.text(c));
                }
                for g in self.nontrivia(c).into_iter().rev() {
                    stack.push(g);
                }
            }
            let v: i32 = value.parse().map_err(|_| {
                self.diag(
                    "source.cte.in-domain",
                    format!("`{value}` is outside the i32 compile-time domain"),
                    self.span_of(inner),
                )
            })?;
            return Ok(CtExpr::Int(v));
        }
        if ik == self.cached.kinds.tok_true {
            return Ok(CtExpr::Bool(true));
        }
        if ik == self.cached.kinds.tok_false {
            return Ok(CtExpr::Bool(false));
        }
        if Some(ik) == self.rule("ns-ref") {
            let head = self.field(inner, "head").expect("ns head");
            let member = self.field(inner, "member");
            return Ok(CtExpr::Ref {
                head: self.text(head),
                member: member.map(|m| self.text(m)),
                span: self.span_of(inner),
            });
        }
        Err(self.diag(
            "source.cte.in-expr",
            "compile-time expressions accept int/bool literals and namespace names only".into(),
            self.span_of(inner),
        ))
    }

    /// in-range 界限：分解形（start/end 字段）或融合单 token（`0..3` 被
    /// affix-num 连续字符集吞成一个词——按 `..` 拆分；负界与复杂表达式用
    /// 分解形书写）。
    fn range_bounds(
        &mut self,
        iter: u32,
    ) -> Result<
        (
            crate::source::packages::CtExpr,
            crate::source::packages::CtExpr,
        ),
        Diagnostic,
    > {
        use crate::source::packages::CtExpr;
        if let Some(both) = self.field(iter, "both") {
            let lit = self.field(both, "lit").expect("range lit");
            let text = self.text(lit);
            let span = self.span_of(lit);
            let (a, b) = text.split_once("..").ok_or_else(|| {
                self.diag(
                    "source.cte.in-expr",
                    format!("`{text}` is not a compile-time range"),
                    span,
                )
            })?;
            if a.is_empty() || b.is_empty() || b.contains("..") {
                return Err(self.diag(
                    "source.cte.in-expr",
                    format!("`{text}` is not a compile-time range"),
                    span,
                ));
            }
            let atom = |t: &str, off: usize| -> CtExpr {
                match t.parse::<i32>() {
                    Ok(v) => CtExpr::Int(v),
                    Err(_) => CtExpr::Ref {
                        head: t.to_string(),
                        member: None,
                        span: crate::atom_text::Span {
                            start: span.start + off,
                            end: span.start + off + t.len(),
                        },
                    },
                }
            };
            return Ok((atom(a, 0), atom(b, a.len() + 2)));
        }
        let start = self.ct_expr_field(iter, "start")?;
        let end = self.ct_expr_field(iter, "end")?;
        Ok((start, end))
    }

    /// 单行/块内 use（in-use 节点；reexport = `pub use` 形）。
    fn ct_use(
        &mut self,
        node: u32,
        reexport: bool,
    ) -> Result<crate::source::packages::CtUse, Diagnostic> {
        let path_node = self.field(node, "path").expect("use path");
        let path = self.ident_seq(path_node);
        if path.len() < 2 {
            return Err(self.diag(
                "source.module-path",
                "module paths need at least `module.item`".into(),
                self.span_of(node),
            ));
        }
        let syms = self
            .nontrivia(node)
            .into_iter()
            .find(|&c| Some(self.tree.kind(c)) == self.rule("in-use-syms"))
            .map(|s| self.ident_seq(s));
        let alias = self
            .nontrivia(node)
            .into_iter()
            .find(|&c| Some(self.tree.kind(c)) == self.rule("use-alias"))
            .and_then(|a| self.field(a, "alias"))
            .map(|a| self.text(a));
        if syms.is_some() && alias.is_some() {
            return Err(self.diag(
                "source.module-import-form",
                "a symbol-list import cannot also carry an `as` alias".into(),
                self.span_of(node),
            ));
        }
        Ok(crate::source::packages::CtUse {
            path,
            syms,
            alias,
            reexport,
            span: self.span_of(node),
        })
    }

    /// 子树内按源序收集全部 ident 叶。
    fn ident_seq(&self, node: u32) -> Vec<String> {
        let mut idents: Vec<(u64, String)> = Vec::new();
        let mut stack = vec![node];
        while let Some(n) = stack.pop() {
            if self.tree.kind(n) == self.cached.kinds.tok_ident {
                let (a, _) = self.tree.abs_range(n);
                idents.push((a, self.text(n)));
            }
            for c in self.nontrivia(n).into_iter().rev() {
                stack.push(c);
            }
        }
        idents.sort_by(|a, b| a.0.cmp(&b.0));
        idents.into_iter().map(|(_, s)| s).collect()
    }

    /// 一条 in-stmt（分派实体节点）。
    fn stmt(&mut self, node: u32) -> Result<crate::source::packages::CtInStmt, Diagnostic> {
        use crate::source::packages::CtInStmt;
        let kind = self.tree.kind(node);
        if Some(kind) == self.rule("in-is") {
            let scrutinee = self.ct_expr_field(node, "scrutinee")?;
            let in_arm = self.rule("in-arm").expect("in-arm");
            let mut arms = Vec::new();
            for a in self
                .nontrivia(node)
                .into_iter()
                .filter(|&c| self.tree.kind(c) == in_arm)
            {
                arms.push(self.arm(a)?);
            }
            return Ok(CtInStmt::Is {
                scrutinee,
                arms,
                span: self.span_of(node),
            });
        }
        if Some(kind) == self.rule("in-if") {
            let cond = self.ct_expr_field(node, "cond")?;
            let then = self.block(self.field(node, "then").expect("then block"))?;
            let els = self
                .nontrivia(node)
                .into_iter()
                .find(|&c| Some(self.tree.kind(c)) == self.rule("in-else"))
                .and_then(|e| self.field(e, "body"))
                .map(|b| self.block(b))
                .transpose()?;
            return Ok(CtInStmt::If {
                cond,
                then,
                els,
                span: self.span_of(node),
            });
        }
        if Some(kind) == self.rule("in-for") {
            let var = self.text(self.field(node, "var").expect("for var"));
            let iter = self.field(node, "iter").expect("for iter");
            let (start, end) = self.range_bounds(iter)?;
            let body = self.block(self.field(node, "body").expect("for body"))?;
            return Ok(CtInStmt::For {
                var,
                start,
                end,
                body,
                span: self.span_of(node),
            });
        }
        if Some(kind) == self.rule("in-use") {
            return Ok(CtInStmt::Use(self.ct_use(node, false)?));
        }
        // 声明：fn/type/const/var 直书或 pub 壳。
        let (decl_node, public) = self.decl_target(node)?;
        let dk = self.tree.kind(decl_node);
        let item = if dk == self.cached.kinds.fn_item {
            crate::source::ast::Item::Fn(self.proj.fn_item(decl_node))
        } else if Some(dk) == self.cached.kinds.type_item {
            if self.proj.is_type_alias(decl_node) {
                return Err(self.diag(
                    "source.cte.in-decl",
                    "type aliases inside `#in` are not part of this surface".into(),
                    self.span_of(decl_node),
                ));
            }
            crate::source::ast::Item::Type(self.proj.type_item(decl_node))
        } else if Some(dk) == self.rule("const-item") {
            self.proj.global_item(decl_node, false)
        } else if Some(dk) == self.rule("var-item") {
            self.proj.global_item(decl_node, true)
        } else if Some(dk) == self.rule("fn-require-p") {
            return Ok(CtInStmt::Require(self.require(decl_node)?));
        } else if Some(dk) == self.rule("use-tail-p") {
            return Ok(CtInStmt::Use(self.ct_use(decl_node, true)?));
        } else {
            return Err(self.diag(
                "source.cte.in-stmt",
                "only `is`/`if`/`for`/`use`/declarations may appear inside `#in`".into(),
                self.span_of(node),
            ));
        };
        if let Some(d) = self.proj.first_diag() {
            return Err(d);
        }
        Ok(CtInStmt::Decl { item, public })
    }

    /// 声明分派：直书项 → 自身；public-item 壳 → 内层实体 + public=true。
    fn decl_target(&mut self, node: u32) -> Result<(u32, bool), Diagnostic> {
        let kind = self.tree.kind(node);
        if kind == self.cached.kinds.fn_item
            || Some(kind) == self.cached.kinds.type_item
            || Some(kind) == self.rule("const-item")
            || Some(kind) == self.rule("var-item")
        {
            return Ok((node, false));
        }
        if Some(kind) == self.rule("public-item") {
            let body = self.field(node, "body").expect("public body field");
            let inner = self
                .nontrivia(body)
                .into_iter()
                .find(|&c| self.tree.child_count(c) > 0)
                .ok_or_else(|| {
                    self.diag(
                        "source.cte.in-stmt",
                        "unsupported public item inside `#in`".into(),
                        self.span_of(node),
                    )
                })?;
            let ik = self.tree.kind(inner);
            if ik == self.cached.kinds.fn_item
                || Some(ik) == self.cached.kinds.type_item
                || Some(ik) == self.rule("const-item")
                || Some(ik) == self.rule("fn-require-p")
                || Some(ik) == self.rule("use-tail-p")
            {
                return Ok((inner, true));
            }
            return Err(self.diag(
                "source.cte.in-stmt",
                "unsupported public item inside `#in`".into(),
                self.span_of(node),
            ));
        }
        Err(self.diag(
            "source.cte.in-stmt",
            "only `is`/`if`/`for`/`use`/declarations may appear inside `#in`".into(),
            self.span_of(node),
        ))
    }
}

/// 裁剪编译并缓存 profile 专属语法程序（每 profile 一次；进程内复用，
/// 跨进程恢复按 grammar-id 从 store 装载，不重复编译）。
pub fn profile_grammar(profile: SourceProfile) -> Result<&'static CachedGrammar, String> {
    let idx = match profile {
        SourceProfile::Core => 0,
        SourceProfile::Scalar => 1,
        SourceProfile::Text => 2,
        SourceProfile::Record => 3,
        SourceProfile::TextRecord => 4,
        SourceProfile::EntryUnit => 5,
        SourceProfile::HostConsole => 6,
        SourceProfile::Closures => 7,
        SourceProfile::Collections => 8,
        // PLAN-961：数值面槽位。
        SourceProfile::Numeric => 9,
        // PLAN-962：聚合面槽位。
        SourceProfile::Aggregates => 10,
        // PLAN-979：AGE 领域面槽位。
        SourceProfile::AgeH0 => 11,
        // PLAN-979 T-03：组件面槽位。
        SourceProfile::AgeComponent => 12,
        // PLAN-981：AGE 包面槽位（包模块图 ∪ AGE 组件）。
        SourceProfile::AgePackage => 14,
        // PLAN-968：调度器面槽位。
        SourceProfile::Scheduler => 13,
        // PLAN-982（B-CONFIG-I）：配置文档面槽位（既有 15 个 profile 的裁剪
        // 字节与 GrammarId 不受本槽影响）。
        SourceProfile::ConfigDocument => 15,
        // PLAN-1078：Auto 面槽位（aggregates 面身份）。
        SourceProfile::Auto => 16,
    };
    let slots = GRAMMARS.get_or_init(|| Default::default());
    // 先试读（快路径无锁竞争）；未命中再写入。
    if let Some(g) = slots[idx].get() {
        return Ok(g);
    }
    let program = compile_auto_source_profile(profile_slug(profile)).map_err(|diags| {
        format!(
            "auto-source grammar failed to compile for `{}`: {:?}",
            profile_slug(profile),
            diags
        )
    })?;
    let scanner =
        CompiledScanner::compile(&program).map_err(|e| format!("scanner compile: {e}"))?;
    let kinds = SourceKinds::from_program(&program).map_err(|missing| {
        format!(
            "auto-source grammar for `{}` lacks required kinds: {missing:?}",
            profile_slug(profile)
        )
    })?;
    let cached = CachedGrammar {
        program,
        scanner,
        kinds,
    };
    let slot = &slots[idx];
    let _ = slot.set(cached);
    Ok(slot.get().expect("just set"))
}

/// 预热某 profile 的语法程序缓存（进程级一次编译——调用方在**请求时钟
/// 之外**先行预热，首请求不为编译付预算；幂等）。
pub fn warm_profile(profile: SourceProfile) {
    let _ = profile_grammar(profile);
}

/// 统一入口：共享 scanner/规则程序产无损 CST → 严格投影 → typed 结果。
/// 片段 kind 走 [`parse_fragment_front`]（同语法/同投影/同预算，区间授权
/// 与绝对 span 平移）。
pub fn parse_front(req: FrontRequest) -> FrontOutcome {
    let FrontRequest {
        src,
        profile,
        kind,
        budget,
    } = req;
    // PLAN-979 F2 / PLAN-981：AGE 领域 profile（H0、组件面、**包面**）只经各自的
    // 领域前门消费；通用入口（含片段入口，它们没有槽位拼写的事实源）一律具名拒绝。
    //
    // 复审 M5：`domain_profile_refusal` 早已包含 `AgePackage`，但**这里的 matches!
    // 没同步**——于是通用入口对 `age-package` 返回 `Ok`（零项目、零领域行），
    // 而 `age_package.rs` 里那个专门的 `age_package_refusal` **零调用**、是死代码。
    // 现在两者一致：入口拒绝，且拒绝理由指向正确的前门。
    if matches!(
        profile,
        SourceProfile::AgeH0 | SourceProfile::AgeComponent | SourceProfile::AgePackage
    ) {
        if let Some(d) = crate::source::age_h0::domain_profile_refusal(profile, src.len()) {
            return FrontOutcome::Diag(vec![d]);
        }
    }
    // PLAN-982（B-CONFIG-I）：配置文档行只经其文档前门消费（通用投影无法表示
    // 文档行——具名拒绝，而不是静默丢弃）。
    if let Some(d) = crate::source::config_document::config_profile_refusal(profile, src.len()) {
        return FrontOutcome::Diag(vec![d]);
    }
    match kind {
        FrontKind::WholeModule => parse_whole_module(src, profile, budget),
        FrontKind::FreeFnFragment { range } => {
            parse_fragment_front(src, profile, budget, &range, None, Receiver::Free)
        }
        FrontKind::MethodFragment {
            range,
            owner,
            receiver,
        } => parse_fragment_front(
            src,
            profile,
            budget,
            &range,
            Some((owner, receiver)),
            receiver,
        ),
    }
}

/// PLAN-935（T-02）：能力感知统一入口。capabilities 携带
/// [`INSTANCES_CAPABILITY`] 且 profile 为 Scalar 时以 `scalar-instances`
/// 裁剪解析（fn `<T>` + 类型位裸 ident 合法，投影产出
/// `FnItem::type_params`/`TypeRef::TyVar`）；PLAN-963（T-02）同一能力在
/// Record 面上以 `record-instances` 裁剪（record 全表面 + 模板面）；其余
/// 组合与 [`parse_front`] 逐字节同面（无能力仍原拒绝）。片段 kind 在
/// instances 面不支持（增量片段合同仍走 plain 面——模板函数编辑的增量
/// 路径由 T-07 冻结）。
pub fn parse_front_with_caps(req: FrontRequest, capabilities: &[String]) -> FrontOutcome {
    // PLAN-936（T-04）：CT 能力优先——scalar-ct 面包含 scalar-instances 全
    // 表面（CT 可作用于模板实例），不与 instances 面叠加选择。
    let ct =
        capabilities.iter().any(|c| c == CT_CAPABILITY) && req.profile == SourceProfile::Scalar;
    let instances = !ct
        && capabilities.iter().any(|c| c == INSTANCES_CAPABILITY)
        && req.profile == SourceProfile::Scalar;
    // PLAN-963（T-02）：同一实例能力在 Record 面上以 `record-instances`
    // 裁剪解析（record 全表面 + fn `<T>`）；其他 profile 组合维持原面。
    let record_instances = !ct
        && !instances
        && capabilities.iter().any(|c| c == INSTANCES_CAPABILITY)
        && req.profile == SourceProfile::Record;
    // PLAN-963（T-02）：文本+记录面上的同一实例能力（文本实参的泛型函数）。
    let text_record_instances = !ct
        && !instances
        && !record_instances
        && capabilities.iter().any(|c| c == INSTANCES_CAPABILITY)
        && req.profile == SourceProfile::TextRecord;
    if !instances && !ct && !record_instances && !text_record_instances {
        return parse_front(req);
    }
    if !matches!(req.kind, FrontKind::WholeModule) {
        return parse_front(req);
    }
    let FrontRequest {
        src,
        budget,
        profile,
        ..
    } = req;
    let cached = match if ct {
        ct_grammar()
    } else if record_instances {
        record_instances_grammar()
    } else if text_record_instances {
        text_record_instances_grammar()
    } else {
        instances_grammar()
    } {
        Ok(c) => c,
        Err(e) => return FrontOutcome::Infra(e),
    };
    let store = std::rc::Rc::new(PageStore::new());
    let snap = Snapshot::from_text(&store, src);
    let ParseOutput {
        tree,
        tokens: _,
        lex_diags: _,
        grafted_decls: _,
    } = match parse_snapshot(
        &cached.program,
        &cached.scanner,
        &snap,
        &Budget::from(budget),
    ) {
        Ok(o) => o,
        Err(ace_syntax_runtime::program::RtError::ResourceExhausted { what, limit }) => {
            return FrontOutcome::ResourceExhausted { what, limit };
        }
        Err(e) => return FrontOutcome::Infra(format!("parse: {e}")),
    };
    match project::project_program_with_caps(
        &cached.program,
        &cached.kinds,
        &tree,
        &snap,
        profile,
        ct,
        // PLAN-963（T-04）：实例面（scalar/record/text-record + 能力）是
        // `<const N>` 与 `generic-call` 的唯一成立面。
        instances || record_instances || text_record_instances,
        // PLAN-963（V-G06）：记录面就地单态化（模块/包面走上面的推迟入口）。
        false,
        // PLAN-981：整模块入口不属于 AGE 作者面。
        false,
    ) {
        Ok((program, source_metadata)) => FrontOutcome::Ok(FrontOk {
            program,
            source_metadata,
            grammar_id: format!("{}", cached.program.identity.grammar_id.0),
            caps_version: FRONT_CAPS_VERSION,
            snapshot_len: src.len(),
            cst: tree,
            age_nodes: Vec::new(),
            component_nodes: Vec::new(),
            component_stores: Vec::new(),
        }),
        Err(diags) => FrontOutcome::Diag(diags),
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum StyleScope {
    Component,
    PackageModule,
    PackageClosure,
}

pub(crate) fn bind_age_style_imports(
    node: &mut crate::source::age_component::ComponentNode,
    literals: &std::collections::BTreeMap<String, String>,
    imports: &std::collections::BTreeSet<String>,
) -> Result<(), Diagnostic> {
    replace_style_in_items(&mut node.view.tree, literals, imports, StyleScope::PackageClosure)
}

fn replace_style_in_entry_expr(
    e: &mut crate::source::ast::Expr,
    entry_key: &str,
    lits: &std::collections::BTreeMap<String, String>,
    imports: &std::collections::BTreeSet<String>,
    scope: StyleScope,
) -> Result<(), crate::atom_text::Diagnostic> {
    match &e.kind {
        crate::source::ast::ExprKind::Var(id) => {
            if let Some(lit) = lits.get(&id.name) {
                e.kind = crate::source::ast::ExprKind::StrLit(lit.clone());
            } else if imports.contains(&id.name) && scope != StyleScope::PackageModule {
                return Err(crate::atom_text::Diagnostic::new(
                    crate::atom_text::Stage::Text,
                    "source.age.style-call",
                    format!(
                        "style reference `{}` does not resolve to a public literal style",
                        id.name
                    ),
                    e.span,
                ));
            } else if scope == StyleScope::Component && entry_key == "style" {
                // PLAN-1072 刀A：组件面具名拒（fail-closed——
                // 条目值惰性，但不留静默未解析 ident；限定
                // `style` 键——其它键的裸 ident 值不属 style 面）。
                return Err(crate::atom_text::Diagnostic::new(
                    crate::atom_text::Stage::Text,
                    "source.age.style-call",
                    format!(
                        "style reference `{}` does not resolve to a style declared \
                         in this module; undeclared style references are a named \
                         pending surface in this slice",
                        id.name
                    ),
                    e.span,
                ));
            }
        }
        crate::source::ast::ExprKind::Call { callee, .. } => {
            // PLAN-1097 T-03b: only a `style` entry is the style surface. An
            // imported function call in another entry (a `for` iterable, a
            // computed value inlined into the tree) is an ordinary call and
            // must not be reported as a pending style call.
            if lits.contains_key(&callee.name)
                || (entry_key == "style" && imports.contains(&callee.name))
                || (scope == StyleScope::Component && entry_key == "style")
            {
                return Err(crate::atom_text::Diagnostic::new(
                    crate::atom_text::Stage::Text,
                    "source.age.style-call",
                    format!(
                        "style call `{}(…)` is a named pending surface in this \
                         slice (parameterised style calls are not folded)",
                        callee.name
                    ),
                    e.span,
                ));
            }
        }
        _ => {}
    }
    Ok(())
}

/// Carry literal style values into the view without introducing a runtime read.
fn replace_style_in_items(
    items: &mut [crate::source::age_component::ComponentViewItem],
    lits: &std::collections::BTreeMap<String, String>,
    imports: &std::collections::BTreeSet<String>,
    scope: StyleScope,
) -> Result<(), crate::atom_text::Diagnostic> {
    use crate::source::age_component::{ComponentEntryValue, ComponentViewItem};
    for it in items.iter_mut() {
        match it {
            // PLAN-1072 刀B：style 字面量替换进循环子树。
            ComponentViewItem::For(f) => {
                replace_style_in_items(&mut f.items, lits, imports, scope)?
            }
            // PLAN-980 view-if：style 字面量替换进条件双子树。
            ComponentViewItem::Cond(c) => {
                replace_style_in_items(&mut c.then_items, lits, imports, scope)?;
                replace_style_in_items(&mut c.else_items, lits, imports, scope)?;
            }
            ComponentViewItem::Element(el) => {
                replace_style_in_items(&mut el.items, lits, imports, scope)?
            }
            ComponentViewItem::Entry(en) => match &mut en.value {
                ComponentEntryValue::If {
                    then_value,
                    else_chain,
                    else_value,
                    ..
                } => {
                    // PLAN-1072 刀B / T-04：条件样式两臂与 Expr 值共享同一 fail-closed 检查。
                    replace_style_in_entry_expr(
                        then_value,
                        &en.key,
                        lits,
                        imports,
                        scope,
                    )?;
                    // PLAN-106：else-if 链臂值同样过替换检查。
                    for (_, value) in else_chain {
                        replace_style_in_entry_expr(
                            value,
                            &en.key,
                            lits,
                            imports,
                            scope,
                        )?;
                    }
                    replace_style_in_entry_expr(
                        else_value,
                        &en.key,
                        lits,
                        imports,
                        scope,
                    )?;
                }
                ComponentEntryValue::Expr(e) => {
                    replace_style_in_entry_expr(e, &en.key, lits, imports, scope)?;
                }
                ComponentEntryValue::Lambda { .. }
                | ComponentEntryValue::ClassList(_)
                | ComponentEntryValue::ChildEvent(_) => {}
            },
            ComponentViewItem::Text(_) => {}
        }
    }
    Ok(())
}

/// PLAN-1072 刀A：组件面 `style` 声明 = **惰性视图数据**（981 r18 会签 (c)3
/// 投影期字面量替换路径——非 const 面：不产 Item::Const/Fn、不进 resolve/
/// ModuleGlobalsPlan，981 会签三锁条件不触发）。收集本模块 style 字面量表
/// 并替换 view 内 `style: NAME` ident 引用；重名沿包面 (c)1 同码，导入引用/
/// 带参调用/不可折叠值沿包面 style-call 族具名拒；未声明名引用 fail-closed
/// 具名拒（条目值惰性，不留静默未解析 ident）。参数化/pub 声明是包面专属
///（组件面 style-params 步骤 profile 门控缺席=文法层边界）。
fn apply_component_face_styles(
    cached: &CachedGrammar,
    tree: &CstTree,
    snap: &Snapshot,
    nodes: &mut [crate::source::age_component::ComponentNode],
) -> Result<(), Vec<Diagnostic>> {
    let rule = |name: &str| {
        cached
            .program
            .rules
            .iter()
            .position(|r| r.name == name)
            .map(|i| ace_syntax_runtime::program::RULE_KIND_BASE + i as u32)
    };
    let style_item = match rule("style-item") {
        Some(k) => k,
        None => return Ok(()),
    };
    let node_span = |tree: &CstTree, n| {
        let (start, end) = tree.abs_range(n);
        crate::atom_text::Span {
            start: start as usize,
            end: end as usize,
        }
    };
    let field = |tree: &CstTree, n, name: &str| {
        cached
            .program
            .field_id(name)
            .and_then(|f| tree.field_child(n, f))
    };
    let text = |tree: &CstTree, n| {
        let (a, b) = tree.abs_range(n);
        snap.read_str(a, b).expect("CST source range")
    };
    // 源序收集 style 声明节点 + 组件面导入名（age-use-module-item 的成员）。
    let mut style_nodes: Vec<(u64, u32)> = Vec::new();
    let mut imports: std::collections::BTreeSet<String> = std::collections::BTreeSet::new();
    let age_use_module = rule("age-use-module-item");
    let age_use_import_tail = rule("age-use-import-tail");
    let mut stack = vec![tree.root];
    while let Some(n) = stack.pop() {
        if tree.kind(n) == style_item {
            let (a, _) = tree.abs_range(n);
            style_nodes.push((a, n));
        }
        if Some(tree.kind(n)) == age_use_module {
            if let Some(im) = field(tree, n, "import") {
                imports.insert(text(tree, im));
            }
            for c in tree.children(n) {
                if Some(tree.kind(c)) == age_use_import_tail {
                    if let Some(im) = field(tree, c, "import") {
                        imports.insert(text(tree, im));
                    }
                }
            }
        }
        for c in tree.children(n).into_iter().rev() {
            stack.push(c);
        }
    }
    if style_nodes.is_empty() {
        // 零 style 声明也要走替换/拒绝走查——`style: ghost`（未声明名）与
        // 导入名引用在无声明源里同样 fail-closed 具名拒。
        for node in nodes.iter_mut() {
            if let Err(d) = replace_style_in_items(
                &mut node.view.tree,
                &std::collections::BTreeMap::new(),
                &imports,
                StyleScope::Component,
            ) {
                return Err(vec![d]);
            }
        }
        return Ok(());
    }
    style_nodes.sort_by_key(|(a, _)| *a);
    let mut lits: std::collections::BTreeMap<String, String> = std::collections::BTreeMap::new();
    let mut spans: std::collections::BTreeMap<String, crate::atom_text::Span> =
        std::collections::BTreeMap::new();
    let mut copies: Vec<(String, String, crate::atom_text::Span)> = Vec::new();
    for (_, st) in &style_nodes {
        let name_leaf = field(tree, *st, "name").expect("style name");
        let name = text(tree, name_leaf);
        let value_node = field(tree, *st, "value").expect("style value");
        let value_span = node_span(tree, value_node);
        let value = project::project_expr_node(
            &cached.program,
            &cached.kinds,
            tree,
            snap,
            SourceProfile::AgeComponent,
            value_node,
        );
        match &value.kind {
            crate::source::ast::ExprKind::StrLit(lit) => {
                if lits.insert(name.clone(), lit.clone()).is_some() {
                    return Err(vec![Diagnostic::new(
                        crate::atom_text::Stage::Text,
                        "source.module-duplicate-declaration",
                        format!(
                            "style `{name}` is declared more than once in this module \
                             (component-face style declarations share the module style table)"
                        ),
                        spans.get(&name).copied().unwrap_or(value_span),
                    )]);
                }
                spans.insert(name, node_span(tree, name_leaf));
            }
            // 零参 ident 复制（本地字面量）——延后解析，允许前向（包面同形）。
            crate::source::ast::ExprKind::Var(target) => {
                copies.push((name.clone(), target.name.clone(), value_span));
            }
            crate::source::ast::ExprKind::Call { callee, .. } => {
                return Err(vec![Diagnostic::new(
                    crate::atom_text::Stage::Text,
                    "source.age.style-call",
                    format!(
                        "style `{name} = {}(…)` is a named pending surface in this slice \
                         (parameterised style calls are not folded; parameterised styles are a \
                         package-face form)",
                        callee.name
                    ),
                    value_span,
                )]);
            }
            _other => {
                return Err(vec![Diagnostic::new(
                    crate::atom_text::Stage::Text,
                    "source.age.style-call",
                    format!(
                        "style `{name}` has a value that does not fold to a string literal on \
                         the component face in this slice"
                    ),
                    value_span,
                )]);
            }
        }
    }
    for (name, target, span) in copies {
        let Some(lit) = lits.get(&target).cloned() else {
            return Err(vec![Diagnostic::new(
                crate::atom_text::Stage::Text,
                "source.age.style-call",
                format!(
                    "style `{name}` copies `{target}`, which is not a literal style declared in \
                     this module; imported/non-literal style references are a named pending \
                     surface in this slice"
                ),
                span,
            )]);
        };
        if lits.insert(name.clone(), lit).is_some() {
            return Err(vec![Diagnostic::new(
                crate::atom_text::Stage::Text,
                "source.module-duplicate-declaration",
                format!(
                    "style `{name}` is declared more than once in this module \
                     (component-face style declarations share the module style table)"
                ),
                span,
            )]);
        }
    }
    for node in nodes.iter_mut() {
        if let Err(d) = replace_style_in_items(&mut node.view.tree, &lits, &imports, StyleScope::Component) {
            return Err(vec![d]);
        }
    }
    Ok(())
}

fn refine_age_package_syntax_diag(
    cached: &CachedGrammar,
    tree: &CstTree,
    snap: &Snapshot,
    diags: Vec<Diagnostic>,
) -> Vec<Diagnostic> {
    if diags
        .iter()
        .any(|d| d.code == super::lex::UNTERMINATED_BLOCK_COMMENT)
    {
        return diags;
    }
    let has_fallback = diags.iter().any(|d| {
        d.code == "source.syntax"
            && (d.message.contains("expected `fn`, found `widget`")
                || d.message.contains("expected `fn`, found `store`")
                || d.message.contains("expected `fn`, found `node`"))
    });
    if !has_fallback {
        return diags;
    }
    let pick_furthest = |pred: &dyn Fn(&ace_syntax_runtime::cst::SynDiag) -> bool| {
        let mut best: Option<&ace_syntax_runtime::cst::SynDiag> = None;
        for h in tree.diags.iter().filter(|d| pred(d)) {
            if best.is_none_or(|b| h.start > b.start) {
                best = Some(h);
            }
        }
        best
    };
    let best = pick_furthest(&|d| {
        d.message.starts_with("unexpected token in ")
            && !d.message.contains("bare element tag")
            && !d.message.contains("a node instance ")
            && !d.message.contains("view-data list assignment")
    })
    .or_else(|| {
        pick_furthest(&|d| {
            d.message.starts_with("unexpected token in ") && !d.message.contains("bare element tag")
        })
    })
    .or_else(|| {
        pick_furthest(&|d| {
            d.message.starts_with("expected `")
                && d.message.contains("slot")
                && !d.message.contains("the declared `format-prefix` slot")
                && !d.message.contains("the declared `bare-tag` slot")
                && !d.message.contains("the declared `list-pop` slot")
        })
    })
    .or_else(|| pick_furthest(&|d| d.message.starts_with("unexpected token in ")));
    let hint = best.map(|h| {
        Diagnostic::new(
            crate::atom_text::Stage::Text,
            "source.syntax",
            h.message.clone(),
            crate::atom_text::Span {
                start: h.start as usize,
                end: h.end as usize,
            },
        )
    });
    if let Some(hint) = hint {
        let head_starts: Vec<&str> = cached
            .program
            .ctx_names
            .iter()
            .filter(|n| n.role == "node")
            .map(|n| n.spelling.as_str())
            .collect();
        let mut node_head_start: Option<usize> = None;
        tree.for_each_leaf(|s, e, _k, is_error| {
            if node_head_start.is_none() && is_error {
                if let Ok(text) = snap.read_str(s, e) {
                    if head_starts.contains(&text.as_str()) || text == "store" {
                        node_head_start = Some(s as usize);
                    }
                }
            }
        });
        let competing = match node_head_start {
            Some(head) => diags.iter().any(|d| d.span.start < head),
            None => false,
        };
        if !competing {
            return vec![hint];
        }
    }
    diags
}

fn prefer_age_syntax_hint(
    cached: &CachedGrammar,
    tree: &CstTree,
    snap: &Snapshot,
    diags: Vec<Diagnostic>,
) -> Vec<Diagnostic> {
    if diags
        .iter()
        .any(|d| d.code == super::lex::UNTERMINATED_BLOCK_COMMENT)
    {
        return diags;
    }
    let hint = tree
        .diags
        .iter()
        .filter(|d| {
            (d.message.starts_with("expected `") && d.message.contains("slot"))
                || d.message.starts_with("unexpected token in ")
        })
        // tree.diags 里的 hint 已按 (深度, 构造级优先, 位置) 排好
        // ——取第一条即最精确的领域诊断。
        .next()
        .map(|h| {
            // 裸标签闭集（PLAN-1068 T-12 起为 contextual name）在每个
            // 元素位都被试探；它的槽位拒就是"裸标签"构造本身的结构
            // 拒（T-12 前该规则 expect 产出的是 structure hint），
            // 按原合同归 structure，不冒充声明头槽位错。
            let bare_tag_slot = h.message.contains("the declared `bare-tag` slot");
            let code = if h.message.contains("slot") && !bare_tag_slot {
                "source.age.slot"
            } else {
                "source.age.structure"
            };
            Diagnostic::new(
                crate::atom_text::Stage::Text,
                code,
                h.message.clone(),
                crate::atom_text::Span {
                    start: h.start as usize,
                    end: h.end as usize,
                },
            )
        });
    if let Some(hint) = hint {
        // AGE 只信"声明的头之前"的共享诊断作为更早错误（F6：
        // 不吞更早的真实错误）。头之后/之内的通用 token 游走
        // 诊断（"expected fn"/"skipped unexpected token"）是
        // 同一失败区的回滚产物，由领域 hint 取代。
        let head_starts: Vec<&str> = cached
            .program
            .ctx_names
            .iter()
            .filter(|n| n.role == "node")
            .map(|n| n.spelling.as_str())
            .collect();
        let mut node_head_start: Option<usize> = None;
        // 叶序扫描：回滚后的声明头是**错误叶**——只认错误叶，
        // 这样前面合法函数里叫 `node`/`widget` 的标识符不会被
        // 误当成领域声明头（F9）。
        tree.for_each_leaf(|s, e, _k, is_error| {
            if node_head_start.is_none() && is_error {
                if let Ok(text) = snap.read_str(s, e) {
                    if head_starts.contains(&text.as_str()) || text == "store" {
                        node_head_start = Some(s as usize);
                    }
                }
            }
        });
        let competing = match node_head_start {
            Some(head) => diags.iter().any(|d| d.span.start < head),
            None => false,
        };
        if !competing {
            return vec![hint];
        }
    }
    diags
}

/// PLAN-979：crate 内部领域入口（仅 AGE 领域前门使用）。公共 [`parse_front`]
/// 拒绝领域 profile——这样任何通用消费者都不可能把领域声明静默丢掉。
pub(crate) fn parse_domain_whole_module(
    src: &str,
    profile: SourceProfile,
    budget: FrontBudget,
) -> FrontOutcome {
    debug_assert!(matches!(
        profile,
        SourceProfile::AgeH0 | SourceProfile::AgeComponent
    ));
    parse_whole_module(src, profile, budget)
}

/// PLAN-982（B-CONFIG-I E2）：配置文档前门（crate 内部；公共 [`parse_front`]
/// 对 config-document profile 具名拒绝）。与其它前门共用同一 scanner/快照/预算
/// 管线；差别只在投影：`cfg-*` 规则 → 文档候选（不是通用 Program）。
pub(crate) fn parse_config_document_front(
    src: &str,
    budget: FrontBudget,
) -> Result<crate::source::config_document::ConfigDocumentSyntax, Vec<Diagnostic>> {
    let profile = SourceProfile::ConfigDocument;
    let cached = match profile_grammar(profile) {
        Ok(c) => c,
        Err(e) => return Err(infra_err(e)),
    };
    crate::source::parser::note_tokenize(crate::atom_text::Span {
        start: 0,
        end: src.len(),
    });
    crate::body_work::record_whole(crate::body_work::Stage::WholeParse);
    let store = std::rc::Rc::new(PageStore::new());
    let snap = Snapshot::from_text(&store, src);
    let ctx_text = SnapshotTokenText { snap: &snap };
    let ParseOutput {
        tree,
        tokens: _,
        lex_diags: _,
        grafted_decls: _,
    } = match parse_snapshot_with_ctx(
        &cached.program,
        &cached.scanner,
        &snap,
        &Budget::from(budget),
        Some(&ctx_text),
    ) {
        Ok(o) => o,
        Err(ace_syntax_runtime::program::RtError::ResourceExhausted { what, limit }) => {
            return Err(vec![Diagnostic::new(
                crate::atom_text::Stage::Text,
                "source.resource",
                format!("resource exhausted: {what} (limit {limit})"),
                crate::atom_text::Span {
                    start: 0,
                    end: src.len(),
                },
            )])
        }
        Err(e) => return Err(infra_err(format!("parse: {e}"))),
    };
    let grammar_id = format!("{}", cached.program.identity.grammar_id.0);
    let input_hash = format!("{:016x}", super::units::content_sha(src.as_bytes()));
    project::project_config_document(
        &cached.program,
        &cached.kinds,
        &tree,
        &snap,
        profile,
        grammar_id,
        input_hash,
    )
}

fn parse_whole_module(src: &str, profile: SourceProfile, budget: FrontBudget) -> FrontOutcome {
    let cached = match profile_grammar(profile) {
        Ok(c) => c,
        Err(e) => return FrontOutcome::Infra(e),
    };
    let store = std::rc::Rc::new(PageStore::new());
    let snap = Snapshot::from_text(&store, src);
    let ctx_text = SnapshotTokenText { snap: &snap };
    let ParseOutput {
        tree,
        tokens: _,
        lex_diags: _,
        grafted_decls: _,
    } = match parse_snapshot_with_ctx(
        &cached.program,
        &cached.scanner,
        &snap,
        &Budget::from(budget),
        Some(&ctx_text),
    ) {
        Ok(o) => o,
        Err(ace_syntax_runtime::program::RtError::ResourceExhausted { what, limit }) => {
            return FrontOutcome::ResourceExhausted { what, limit };
        }
        Err(e) => return FrontOutcome::Infra(format!("parse: {e}")),
    };
    let (mut program, source_metadata) =
        match project::project_program_with_pragmas(&cached.program, &cached.kinds, &tree, &snap, profile) {
            Ok(projected) => projected,
            Err(diags) => {
                // PLAN-979：槽位/结构拒绝是比"首个 token 期望"更精确的结构
                // 事实（例如 `node` 已消费、`view` 槽位遇到 `panel`）——领域
                // profile 上优先报它，保原 span；但**不吞更早的错误**（F6：
                // 只有 hint 不晚于共享投影的最早诊断时才取代它）。普通 profile
                // 的既有首诊断序不变。
                if matches!(
                    profile,
                    SourceProfile::AgeH0 | SourceProfile::AgeComponent
                ) {
                    return FrontOutcome::Diag(prefer_age_syntax_hint(cached, &tree, &snap, diags));
                }
                return FrontOutcome::Diag(diags);
            }
        };
    if profile.is_auto_language() && src.contains('#') {
        let mut face = InFace {
            cached,
            snap: &snap,
            tree: &tree,
            proj: project::in_decl_projector(&cached.program, &cached.kinds, &tree, &snap, profile),
        };
        let ct_item = face.rule("ct-item");
        let mut selections = Vec::new();
        for decl in &tree.decls {
            let node = if tree.kind(decl.node) == cached.kinds.item {
                face.nontrivia(decl.node)
                    .into_iter()
                    .next()
                    .unwrap_or(decl.node)
            } else {
                decl.node
            };
            if Some(tree.kind(node)) != ct_item {
                continue;
            }
            let kind = match face.ct_item_wrapper(node) {
                Ok(kind) => kind,
                Err(error) => return FrontOutcome::Diag(vec![error]),
            };
            selections.push(crate::source::packages::PackageCtItem {
                kind,
                span: face.span_of(node),
                decl_slot: 0,
                import_slot: 0,
            });
        }
        let context = crate::source::packages::PackageAssemblyContext::local_av();
        if let Err(error) =
            crate::source::packages::assemble_standalone_auto(&mut program, &selections, &context)
        {
            return FrontOutcome::Diag(vec![error]);
        }
    }
    // PLAN-979：AGE 领域 profile 额外投影未受信领域候选（结构 + 原 span）。
    let mut age_nodes = Vec::new();
    let mut component_nodes = Vec::new();
    let mut component_stores = Vec::new();
    if profile == SourceProfile::AgeH0 {
        match project::project_age_nodes(&cached.program, &cached.kinds, &tree, &snap, profile) {
            Ok(nodes) => age_nodes = nodes,
            Err(diags) => return FrontOutcome::Diag(diags),
        }
    } else if profile == SourceProfile::AgeComponent {
        match project::project_component_nodes(
            &cached.program,
            &cached.kinds,
            &tree,
            &snap,
            profile,
            None,
            None,
        ) {
            Ok(mut nodes) => {
                // PLAN-1072 刀A：组件面 style 惰性视图数据 + 投影期字面量
                // 替换（style 声明在 program 投影层跳过——项目循环的领域前门
                // 单独投影注释同源）。
                if let Err(ds) = apply_component_face_styles(cached, &tree, &snap, &mut nodes) {
                    return FrontOutcome::Diag(ds);
                }
                component_nodes = nodes;
            }
            Err(diags) => return FrontOutcome::Diag(diags),
        }
        // PLAN-105 T-02：同一裁剪面的模块级 store 声明（store 单元可以没有
        // node——独立收集，供包面/组件面消费方具名拒或接线）。
        match project::project_component_stores(
            &cached.program,
            &cached.kinds,
            &tree,
            &snap,
            profile,
        ) {
            Ok(stores) => component_stores = stores,
            Err(diags) => return FrontOutcome::Diag(diags),
        }
    }
    FrontOutcome::Ok(FrontOk {
        program,
        source_metadata,
        grammar_id: format!("{}", cached.program.identity.grammar_id.0),
        caps_version: FRONT_CAPS_VERSION,
        snapshot_len: src.len(),
        cst: tree,
        age_nodes,
        component_nodes,
        component_stores,
    })
}

/// 旧签名兼容桥（§5.1：`parse_program_with` 保兼容返回类型，七 profile
/// 路由至通用 CST）。typed 分类由 [`parse_front`] 承载；本桥只作单诊断投影。
pub fn parse_program_via_cst(src: &str, profile: SourceProfile) -> Result<Program, Diagnostic> {
    let ok = parse_whole_front_ok(src, profile)?;
    // This bridge discards metadata and cannot check expansion capabilities.
    if let Some(attr) = ok
        .source_metadata
        .annotations
        .iter()
        .find(|a| project::is_record_transform(&a.kind))
    {
        return Err(Diagnostic::new(
            crate::atom_text::Stage::Bind,
            "source.attribute-position",
            "record generation requires a metadata-aware Auto compiler",
            attr.span,
        ));
    }
    Ok(ok.program)
}

/// Find instance syntax in the admitted CST without traversing or cloning
/// the AST of an ordinary program with no templates.
pub(crate) fn parse_auto_program_for_instances(
    src: &str,
) -> Result<(Program, bool, super::SourceMetadata), Diagnostic> {
    let profile = SourceProfile::Auto;
    let ok = parse_whole_front_ok(src, profile)?;
    let template = ok.program.has_instance_templates();
    let explicit_call = !template
        && src.contains('<')
        && profile_grammar(profile)
            .ok()
            .and_then(|cached| cached.kinds.generic_call)
            .is_some_and(|kind| {
                ok.cst
                    .blocks
                    .iter()
                    .any(|block| block.nodes.iter().any(|node| node.kind == kind))
            });
    Ok((ok.program, template || explicit_call, ok.source_metadata))
}

fn parse_whole_front_ok(src: &str, profile: SourceProfile) -> Result<FrontOk, Diagnostic> {
    match parse_front(FrontRequest {
        src,
        profile,
        kind: FrontKind::WholeModule,
        budget: FrontBudget::WORK_OWNED_64MIB,
    }) {
        FrontOutcome::Ok(ok) => Ok(ok),
        FrontOutcome::Diag(diags) => Err(super::first_diag(&diags)),
        FrontOutcome::ResourceExhausted { what, limit } => Err(Diagnostic::new(
            crate::atom_text::Stage::Text,
            "source.resource",
            format!("resource exhausted: {what} (limit {limit})"),
            crate::atom_text::Span { start: 0, end: 0 },
        )),
        FrontOutcome::StaleForeign(m) | FrontOutcome::Infra(m) => Err(Diagnostic::new(
            crate::atom_text::Stage::Text,
            "source.infra",
            m,
            crate::atom_text::Span { start: 0, end: 0 },
        )),
    }
}

/// 片段统一入口（T-07）：授权区间上的 free fn / 方法片段。同一 profile
/// 语法程序与严格投影（不是第二套语法）；区间校验/单函数/完整消耗/
/// receiver-owner 上下文按旧 `parse_function_fragment` 合同与 §5.1 方法
/// 扩展；全部 span 平移回原源绝对 UTF-8 byte 坐标。
pub fn parse_fragment_front(
    src: &str,
    profile: SourceProfile,
    budget: FrontBudget,
    range: &std::ops::Range<usize>,
    method_ctx: Option<(String, Receiver)>,
    receiver: Receiver,
) -> FrontOutcome {
    use crate::atom_text::Stage;
    // PLAN-979（评审 F2 观察）：片段入口同样拒绝领域 profile——片段不承载领域
    // 声明，且没有槽位拼写的字节事实源；只经领域前门消费整模块。
    //
    // 复审 M5 第二半：`parse_front` 的**整模块**守卫会先拦住片段请求，所以从那里
    // 永远到不了本函数；只测 `parse_front` 会让"本函数是否拒绝"成为盲区（实测：
    // 直接调用本函数在修复前返回 `Ok`）。故本函数必须自己拒绝，并有专测直接调它。
    if matches!(
        profile,
        SourceProfile::AgeH0 | SourceProfile::AgeComponent | SourceProfile::AgePackage
    ) {
        if let Some(d) = crate::source::age_h0::domain_profile_refusal(profile, src.len()) {
            return FrontOutcome::Diag(vec![d]);
        }
    }
    let frag_src = match src.get(range.clone()) {
        Some(f) => f,
        None => {
            return FrontOutcome::Diag(vec![Diagnostic::new(
                Stage::Text,
                "source.incremental-fragment",
                "fragment range must be ordered, in bounds and on UTF-8 boundaries",
                crate::atom_text::Span { start: 0, end: 0 },
            )]);
        }
    };
    let cached = match profile_grammar(profile) {
        Ok(c) => c,
        Err(e) => return FrontOutcome::Infra(e),
    };
    let store = std::rc::Rc::new(PageStore::new());
    let snap = Snapshot::from_text(&store, frag_src);
    let ParseOutput {
        tree,
        tokens: _,
        lex_diags: _,
        grafted_decls: _,
    } = match parse_snapshot(
        &cached.program,
        &cached.scanner,
        &snap,
        &Budget::from(budget),
    ) {
        Ok(o) => o,
        Err(ace_syntax_runtime::program::RtError::ResourceExhausted { what, limit }) => {
            return FrontOutcome::ResourceExhausted { what, limit };
        }
        Err(e) => return FrontOutcome::Infra(format!("parse: {e}")),
    };
    let mut program =
        match project::project_program(&cached.program, &cached.kinds, &tree, &snap, profile) {
            Ok(p) => p,
            Err(mut ds) => {
                for d in ds.iter_mut() {
                    super::shift::shift_diag(d, range.start as i64);
                }
                return FrontOutcome::Diag(ds);
            }
        };
    let span = crate::atom_text::Span {
        start: range.start,
        end: range.end,
    };
    if program.items.len() != 1 {
        return FrontOutcome::Diag(vec![Diagnostic::new(
            Stage::Text,
            "source.incremental-fragment",
            "a fragment must contain exactly one free function",
            span,
        )]);
    }
    let item = program.items.remove(0);
    let mut function = match item {
        crate::source::ast::Item::Fn(f) if !f.script => f,
        _ => {
            return FrontOutcome::Diag(vec![Diagnostic::new(
                Stage::Text,
                "source.incremental-fragment",
                "a fragment must contain one declared free function",
                span,
            )]);
        }
    };
    match method_ctx {
        None => {
            // free-fn 合同：不得是方法形状（receiver 由请求给出——free）。
            if function.receiver != Receiver::Free {
                return FrontOutcome::Diag(vec![Diagnostic::new(
                    Stage::Text,
                    "source.incremental-fragment",
                    "a fragment must contain one declared free function",
                    span,
                )]);
            }
        }
        Some((owner, _recv)) => {
            // 方法片段：owner/receiver 由请求上下文恢复（同一语法规则；
            // 区间内就是一个 `fn` 形状，receiver 不从内容猜）。
            function.receiver = receiver;
            function.owner = Some(crate::source::ast::Ident {
                name: owner,
                span: crate::atom_text::Span { start: 0, end: 0 },
            });
        }
    }
    super::shift::shift_fn_item(&mut function, range.start);
    FrontOutcome::Ok(FrontOk {
        program: Program {
            items: vec![crate::source::ast::Item::Fn(function)],
        },
        source_metadata: super::SourceMetadata::default(),
        grammar_id: format!("{}", cached.program.identity.grammar_id.0),
        caps_version: FRONT_CAPS_VERSION,
        snapshot_len: src.len(),
        cst: tree,
        // 片段入口不承载领域声明（AGE 只走 WholeModule）。
        age_nodes: Vec::new(),
        component_nodes: Vec::new(),
        component_stores: Vec::new(),
    })
}

/// 旧签名兼容桥：free fn 片段（`parse_function_fragment` 的统一前门版）。
pub fn parse_function_fragment_via_cst(
    src: &str,
    range: std::ops::Range<usize>,
    profile: SourceProfile,
) -> Result<FnItem, Diagnostic> {
    match parse_front(FrontRequest {
        src,
        profile,
        kind: FrontKind::FreeFnFragment { range },
        budget: FrontBudget::WORK_OWNED_64MIB,
    }) {
        FrontOutcome::Ok(mut ok) => match ok.program.items.remove(0) {
            crate::source::ast::Item::Fn(f) => {
                // PLAN-929（T-04）：计量保真——旧 parser 的 fn 片段路径在
                // fn_item_tail 内 note_parse；统一前门投影后按真实函数名
                // 补记（结构门按此对账"改函恰 1 次解析"）。
                crate::source::parser::note_parse(&f.name.name);
                Ok(f)
            }
            _ => Err(Diagnostic::new(
                crate::atom_text::Stage::Text,
                "source.infra",
                "fragment outcome carried no function".to_string(),
                crate::atom_text::Span { start: 0, end: 0 },
            )),
        },
        FrontOutcome::Diag(ds) => Err(super::first_diag(&ds)),
        FrontOutcome::ResourceExhausted { what, limit } => Err(Diagnostic::new(
            crate::atom_text::Stage::Text,
            "source.resource",
            format!("resource exhausted: {what} (limit {limit})"),
            crate::atom_text::Span { start: 0, end: 0 },
        )),
        FrontOutcome::StaleForeign(m) | FrontOutcome::Infra(m) => Err(Diagnostic::new(
            crate::atom_text::Stage::Text,
            "source.infra",
            m,
            crate::atom_text::Span { start: 0, end: 0 },
        )),
    }
}

/// 旧签名兼容桥：lambda 片段（`parse_closure_fragment` 的统一前门版；
/// PLAN-929 T-03——closures_fn 暖编辑的片段生产者迁移入口）。
///
/// 合同同旧入口：授权区间内恰一个 lambda 表达式、完整消耗、span 平移回
/// 原源绝对 UTF-8 byte 坐标；同一 profile 语法程序（合成宿主
/// `fn __closure_unit() int { return <fragment> }` 走整模块请求，同
/// grammar/同投影/同预算——不是第二套语法）。
pub fn parse_closure_fragment_via_cst(
    src: &str,
    range: std::ops::Range<usize>,
    profile: SourceProfile,
) -> Result<crate::source::ast::Expr, Diagnostic> {
    use crate::source::ast::{ExprKind, Item, Stmt};
    let fragment = match src.get(range.clone()) {
        Some(f) => f,
        None => {
            return Err(Diagnostic::new(
                crate::atom_text::Stage::Text,
                "source.incremental-fragment",
                "fragment range must be ordered, in bounds and on UTF-8 boundaries",
                crate::atom_text::Span { start: 0, end: 0 },
            ));
        }
    };
    let prefix = "fn __closure_unit() int {\n    return ".len();
    let wrapped = format!("fn __closure_unit() int {{\n    return {fragment}\n}}\n");
    let outcome = parse_front(FrontRequest {
        src: &wrapped,
        profile,
        kind: FrontKind::WholeModule,
        budget: FrontBudget::WORK_OWNED_64MIB,
    });
    let mut program = match outcome {
        FrontOutcome::Ok(ok) => ok.program,
        FrontOutcome::Diag(mut ds) => {
            // 诊断坐标回原源（宿主前缀内 ⇒ 片内相对 0 起点）。
            if let Some(d) = ds.first_mut() {
                let s = d.span.start.saturating_sub(prefix) + range.start;
                let e = d.span.end.saturating_sub(prefix) + range.start;
                d.span = crate::atom_text::Span {
                    start: s.min(range.end),
                    end: e.min(range.end),
                };
            }
            return Err(super::first_diag(&ds));
        }
        FrontOutcome::ResourceExhausted { what, limit } => {
            return Err(Diagnostic::new(
                crate::atom_text::Stage::Text,
                "source.resource",
                format!("resource exhausted: {what} (limit {limit})"),
                crate::atom_text::Span { start: 0, end: 0 },
            ));
        }
        FrontOutcome::StaleForeign(m) | FrontOutcome::Infra(m) => {
            return Err(Diagnostic::new(
                crate::atom_text::Stage::Text,
                "source.infra",
                m,
                crate::atom_text::Span { start: 0, end: 0 },
            ));
        }
    };
    let whole = crate::atom_text::Span {
        start: range.start,
        end: range.end,
    };
    let Some(Item::Fn(mut f)) = program.items.pop() else {
        return Err(Diagnostic::new(
            crate::atom_text::Stage::Text,
            "source.infra",
            "closure wrapper carried no fn".to_string(),
            crate::atom_text::Span { start: 0, end: 0 },
        ));
    };
    let mut stmts = std::mem::take(&mut f.body.stmts);
    if stmts.len() != 1 || !matches!(stmts[0], Stmt::Return { .. }) {
        return Err(Diagnostic::new(
            crate::atom_text::Stage::Text,
            "source.incremental-fragment",
            "a lambda fragment must contain exactly one lambda expression",
            whole,
        ));
    }
    let Some(Stmt::Return { mut value, .. }) = stmts.pop() else {
        unreachable!("checked Return above");
    };
    let is_closure = matches!(value.kind, ExprKind::Closure { .. });
    // 宿主相对 → 片内相对（−prefix）→ 原源绝对（+range.start）。
    super::units::shift_expr(&mut value, range.start as i64 - prefix as i64);
    // 完整消耗合同：闭包表达式尾必须到达片段尾（return 语法保证单表达式，
    // 但片段尾随垃圾会让投影失败——由上面的整模块诊断面覆盖）。
    if !is_closure {
        return Err(Diagnostic::new(
            crate::atom_text::Stage::Text,
            "source.incremental-fragment",
            "a lambda fragment must be a lambda expression",
            whole,
        ));
    }
    match value.kind {
        ExprKind::Closure { .. } => Ok(value),
        _ => unreachable!("checked above"),
    }
}

/// 旧签名兼容桥：方法片段（`parse_method_fragment` 的统一前门版；
/// PLAN-929 T-05——a2x-store 方法/ranged 暖编辑的片段生产者迁移入口）。
///
/// 合同同旧入口：区间内恰一个方法声明（`static fn`/`fn` 前缀——receiver
/// 由片段语法决定，owner 由调用方提供）、完整消耗、span 平移回原源绝对
/// 坐标。统一语法中 `static fn` 仅在 type 块内合法——片段经合成宿主
/// `type __method_unit { __host_field int <fragment> }` 走整模块请求（占位
/// 字段满足 record 面最少一字段约束；同 grammar/同投影/
/// 同预算），提取唯一方法成员后有符号平移回绝对坐标。
pub fn parse_method_fragment_via_cst(
    src: &str,
    range: std::ops::Range<usize>,
    profile: SourceProfile,
    owner: &str,
) -> Result<FnItem, Diagnostic> {
    let fragment = match src.get(range.clone()) {
        Some(f) => f,
        None => {
            return Err(Diagnostic::new(
                crate::atom_text::Stage::Text,
                "source.incremental-fragment",
                "fragment range must be ordered, in bounds and on UTF-8 boundaries",
                crate::atom_text::Span { start: 0, end: 0 },
            ));
        }
    };
    // receiver 形状来自片段语法（镜像类型块成员 parser：`static fn` 从
    // `static` 起、`fn` 从 `fn` 起——首词判定与 token peek 等价）。
    let mut words = fragment.split_whitespace();
    let receiver = match (words.next(), words.next()) {
        (Some("static"), Some("fn")) => Receiver::Static,
        (Some("mut"), Some("fn")) if profile.is_auto_language() => Receiver::Mut,
        (Some("fn"), _) => Receiver::View,
        _ => {
            return Err(Diagnostic::new(
                crate::atom_text::Stage::Text,
                "source.incremental-fragment",
                "a method fragment must start with `static fn` or `fn`",
                crate::atom_text::Span {
                    start: range.start,
                    end: range.end,
                },
            ));
        }
    };
    let prefix = "type __method_unit {
    __host_field int
    "
    .len();
    let wrapped = format!(
        "type __method_unit {{
    __host_field int
    {fragment}
}}
"
    );
    let outcome = parse_front(FrontRequest {
        src: &wrapped,
        profile,
        kind: FrontKind::WholeModule,
        budget: FrontBudget::WORK_OWNED_64MIB,
    });
    let mut program = match outcome {
        FrontOutcome::Ok(ok) => ok.program,
        FrontOutcome::Diag(mut ds) => {
            let delta = range.start as i64 - prefix as i64;
            for d in ds.iter_mut() {
                super::shift::shift_diag(d, delta);
            }
            return Err(super::first_diag(&ds));
        }
        FrontOutcome::ResourceExhausted { what, limit } => {
            return Err(Diagnostic::new(
                crate::atom_text::Stage::Text,
                "source.resource",
                format!("resource exhausted: {what} (limit {limit})"),
                crate::atom_text::Span { start: 0, end: 0 },
            ));
        }
        FrontOutcome::StaleForeign(m) | FrontOutcome::Infra(m) => {
            return Err(Diagnostic::new(
                crate::atom_text::Stage::Text,
                "source.infra",
                m,
                crate::atom_text::Span { start: 0, end: 0 },
            ));
        }
    };
    let whole = crate::atom_text::Span {
        start: range.start,
        end: range.end,
    };
    let Some(crate::source::ast::Item::Type(ty)) = program.items.pop() else {
        return Err(Diagnostic::new(
            crate::atom_text::Stage::Text,
            "source.infra",
            "method wrapper carried no type block".to_string(),
            crate::atom_text::Span { start: 0, end: 0 },
        ));
    };
    let mut methods = ty.methods;
    if methods.len() != 1 {
        return Err(Diagnostic::new(
            crate::atom_text::Stage::Text,
            "source.incremental-fragment",
            "a method fragment must contain exactly one method declaration",
            whole,
        ));
    }
    let mut f = methods.remove(0);
    // 宿主相对 → 片内相对（−prefix）→ 原源绝对（+range.start）。
    super::shift::shift_fn_item_signed(&mut f, range.start as i64 - prefix as i64);
    // owner 由调用方提供（同旧合同）；receiver 校验：投影按语法给出。
    if f.receiver != receiver {
        return Err(Diagnostic::new(
            crate::atom_text::Stage::Text,
            "source.infra",
            format!(
                "receiver mismatch: prefix says {receiver:?}, projection says {:?}",
                f.receiver
            ),
            crate::atom_text::Span { start: 0, end: 0 },
        ));
    }
    f.owner = Some(crate::source::ast::Ident {
        name: owner.to_string(),
        span: crate::atom_text::Span {
            start: range.start,
            end: range.start,
        },
    });
    // PLAN-929（T-05）：计量保真——按真实函数名补记解析（结构门对账）。
    crate::source::parser::note_parse(&f.name.name);
    Ok(f)
}
