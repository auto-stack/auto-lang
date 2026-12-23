//! 规则程序执行器：显式工作栈（无原生深递归）+ 配置驱动 Pratt + 声明级恢复。
//!
//! - ordered-choice 回溯：alt 失败恢复光标试下一 alt；规则失败按 `recover`
//!   标志走同步点恢复（吃进 error 叶到 sync ∪ first(rule)，产出 missing）；
//! - List 步（ListPlain/ListNewline）：项间分隔 token 跳过；干净失败（0 消费）
//!   时若当前 token 既不能开始下一项也不能开始后续步骤 → 垃圾跳过
//!   （error 叶）后继续——"坏声明后合法声明仍可查询"；
//! - 换行策略（NewlinePolicy，generic 旋钮）：语句分隔/运算符同行/锚定
//!   primary/callee 同行/括号内自由——全部由语法包配置驱动，无语言分支；
//! - 左递归/零前进递归运行期防御（编译期已拒，此处兜底）。
//!
//! 节点构建期间一律使用**绝对**跨度（decl=0），声明完成时统一相对化
//! （origin = 声明首字节）并回写 decl 索引——增量复用免改后缀。

use crate::cst::{
    CstBlock, CstNode, CstTree, DeclUnit, SynDiag, CST_BLOCK_NODES, FLAG_ERROR, FLAG_MISSING,
    FLAG_TRIVIA, NO_FIELD, UNGRAFTED_DECL,
};
use crate::lexer::{CompiledScanner, LexDiag, ScanCheckpoint, Token};
use crate::program::*;
use crate::snapshot::Snapshot;
use std::{collections::BTreeMap, rc::Rc};

#[derive(Clone, Debug)]
pub struct ParseOutput {
    pub tree: CstTree,
    pub tokens: Vec<Token>,
    pub lex_diags: Vec<LexDiag>,
    /// 实际发生的声明嫁接次数（共享采纳；≠候选数——候选命中才算）。
    pub grafted_decls: usize,
}

pub fn parse_snapshot(
    p: &GrammarProgram,
    cs: &CompiledScanner,
    snap: &Snapshot,
    budget: &Budget,
) -> Result<ParseOutput, RtError> {
    parse_snapshot_with_ctx(p, cs, snap, budget, None)
}

/// PLAN-979 T-H0-I：槽位拼写的事实源（上下文名称步只在有真实字节时成立）。
///
/// 语法程序本身只声明 `spelling`/`token`/`role`；解析时用本 trait 取该 token
/// 覆盖区间的原始字节做逐字节比较，因此词法面不变（`view` 仍是 `ident`），
/// 只有声明为 `CtxName` 的槽位才把拼写解释成结构名。
pub trait CtxTokenText {
    fn token_equals(&self, start: u64, end: u64, want: &str) -> bool;
}

pub(crate) struct SnapshotTokenText<'a>(pub &'a Snapshot);

impl CtxTokenText for SnapshotTokenText<'_> {
    fn token_equals(&self, start: u64, end: u64, want: &str) -> bool {
        self.0
            .read_bytes(start, end)
            .is_ok_and(|b| b == want.as_bytes())
    }
}

/// 带槽位拼写事实源的冷解析（统一前门的 AGE/领域 profile 走本入口）。
pub fn parse_snapshot_with_ctx<'t>(
    p: &GrammarProgram,
    cs: &CompiledScanner,
    snap: &Snapshot,
    budget: &Budget,
    ctx_text: Option<&'t dyn CtxTokenText>,
) -> Result<ParseOutput, RtError> {
    Ok(parse_snapshot_measured(p, cs, snap, budget, ctx_text)?.0)
}

pub(crate) fn parse_snapshot_measured(
    p: &GrammarProgram,
    cs: &CompiledScanner,
    snap: &Snapshot,
    budget: &Budget,
    ctx_text: Option<&dyn CtxTokenText>,
) -> Result<(ParseOutput, u64), RtError> {
    if !cs.has_line_text_alternatives() {
        let lex = crate::lexer::lex_all(p, cs, snap)?;
        let out = parse_tokens_full(p, lex.tokens, lex.diags, budget, None, ctx_text)?;
        return Ok((out, lex.scanned_bytes));
    }

    // A colliding literal starts as an ordinary token. Only reaching the
    // grammar's raw-text terminal enables the competing scanner rule there.
    // Re-scan from a clean state so quotes and comments inside raw text cannot
    // hide the closing delimiter or introduce diagnostics beyond the slot.
    let mut slots = BTreeMap::new();
    let mut replay_bytes = 0u64;
    let mut scanned = 0u64;
    let cp = ScanCheckpoint {
        offset: 0,
        mode: 0,
        mid: None,
        line: 1,
    };
    loop {
        let lex = crate::lexer::lex_with_slots(p, cs, snap, cp, Some(&slots))?;
        scanned = scanned.saturating_add(lex.scanned_bytes);
        let first = FirstSets::compute(p)?;
        let mut m = Machine::new(p, lex.tokens, lex.diags, first, budget, None, ctx_text)?;
        m.line_text_scanner = Some(cs);
        m.run()?;
        let Some((offset, raw)) = m.line_text_request else {
            return Ok((m.into_output()?, scanned));
        };
        if slots.insert(offset, raw).is_some() {
            return Err(RtError::InvalidProgram(
                "line text alternative did not resolve".into(),
            ));
        }
        replay_bytes = replay_bytes.saturating_add(snap.len());
        if replay_bytes > budget.work_bytes as u64 {
            return Err(RtError::ResourceExhausted {
                what: "line text replay bytes",
                limit: budget.work_bytes,
            });
        }
    }
}

/// `None` means lexical interpretation changed and the splice must be retried
/// from the source with the raw-text slot resolved.
pub(crate) fn parse_ordinary_edit(
    p: &GrammarProgram,
    cs: &CompiledScanner,
    snap: &Snapshot,
    toks: Vec<Token>,
    budget: &Budget,
    graft: Option<GraftInput<'_>>,
) -> Result<Option<ParseOutput>, RtError> {
    let ctx = SnapshotTokenText(snap);
    let first = FirstSets::compute(p)?;
    let mut m = Machine::new(p, toks, Vec::new(), first, budget, graft, Some(&ctx))?;
    m.line_text_scanner = Some(cs);
    m.run()?;
    if m.line_text_request.is_some() {
        return Ok(None);
    }
    Ok(Some(m.into_output()?))
}

/// 词法已就绪（增量路径复用）时的解析入口。
pub fn parse_tokens(
    p: &GrammarProgram,
    toks: Vec<Token>,
    lex_diags: Vec<LexDiag>,
    budget: &Budget,
) -> Result<ParseOutput, RtError> {
    parse_tokens_with_graft(p, toks, lex_diags, budget, None)
}

pub fn parse_tokens_with_context(
    p: &GrammarProgram,
    toks: Vec<Token>,
    lex_diags: Vec<LexDiag>,
    budget: &Budget,
    context: &dyn CtxTokenText,
) -> Result<ParseOutput, RtError> {
    parse_tokens_full(p, toks, lex_diags, budget, None, Some(context))
}

/// 嫁接候选：旧声明子树（**整块共享采纳**——不复制节点；相对跨度零改写）。
pub struct GraftCandidate {
    pub decl: crate::cst::DeclUnit,
    /// 子树覆盖的旧 token 范围 [tok_lo, tok_hi)（含 leading trivia）。
    pub tok_lo: usize,
    pub tok_hi: usize,
}

/// Schema v2 容器元素级 `@reuse` 候选（POD 节点拷贝 + `+ shift`）。
#[derive(Clone, Copy, Debug)]
pub struct ReuseCandidate {
    pub unit: crate::cst::ReuseUnit,
    pub tok_lo: usize,
    pub tok_hi: usize,
}

/// 嫁接输入：对齐区 token 映射 + 候选声明。
pub struct GraftInput<'a> {
    pub old_tree: &'a CstTree,
    /// 新 token ≥ new_base 与旧 token ≥ old_base 一一对齐。
    pub new_base: usize,
    pub old_base: usize,
    /// 未变前缀（checkpoint 前）：新/旧 token 下标一一相同（F787-R1-04——
    /// 前缀声明同样整块共享，不静默重解析）。
    pub prefix_len: usize,
    /// 旧 token 下标（单元首 token，含 trivia）→ 候选。
    pub candidates: std::collections::HashMap<usize, GraftCandidate>,
    /// 容器元素级 `@reuse` 候选：(rule, old_tok_idx) → 候选。
    pub reuse_candidates: std::collections::HashMap<(RuleId, usize), ReuseCandidate>,
    /// 位移表：[(edit.end, delta)]；origin >= edit.end 的候选平移 delta。
    pub shifts: Vec<(u64, i64)>,
}

impl<'a> GraftInput<'a> {
    pub fn shift_for(&self, origin: u64) -> i64 {
        self.shifts
            .iter()
            .filter(|(end, _)| origin >= *end)
            .map(|(_, d)| *d)
            .sum()
    }
}

impl<'a> GraftInput<'a> {
    fn old_index_of(&self, new_idx: usize) -> Option<usize> {
        if new_idx >= self.new_base {
            Some(self.old_base + (new_idx - self.new_base))
        } else if new_idx < self.prefix_len {
            Some(new_idx)
        } else {
            None
        }
    }
}

/// 带嫁接的解析：顶层 List 尝试声明项时，若当前位置对齐一个未受影响旧声明，
/// 直接拷贝其子树并跳过其 token（真实复用；不重扫/不重解析）。
pub fn parse_tokens_with_graft(
    p: &GrammarProgram,
    toks: Vec<Token>,
    lex_diags: Vec<LexDiag>,
    budget: &Budget,
    graft: Option<GraftInput<'_>>,
) -> Result<ParseOutput, RtError> {
    parse_tokens_full(p, toks, lex_diags, budget, graft, None)
}

pub(crate) fn parse_tokens_full<'t>(
    p: &GrammarProgram,
    toks: Vec<Token>,
    lex_diags: Vec<LexDiag>,
    budget: &Budget,
    graft: Option<GraftInput<'_>>,
    ctx_text: Option<&'t dyn CtxTokenText>,
) -> Result<ParseOutput, RtError> {
    let first = FirstSets::compute(p)?;
    let mut m = Machine::new(p, toks, lex_diags, first, budget, graft, ctx_text)?;
    m.run()?;
    m.into_output()
}

/// 规则 first 集与可空性（运行期一次计算；编译期校验复用同算法）。
pub struct FirstSets {
    pub first: Vec<Vec<bool>>, // rule -> token id -> bool
    pub nullable: Vec<bool>,
}

impl FirstSets {
    pub fn compute(p: &GrammarProgram) -> Result<FirstSets, RtError> {
        // PLAN-1029（ADM-02）：引用命名空间在 FirstSets/parse 授信前准入
        // （TokenId/RuleId 各归各表；坏 primary/call_args 等此前会在
        // first[prim]/Machine 的直接索引处 panic）。
        p.validate_references()?;
        let n = p.rules.len();
        let nt = p.tokens.len();
        let mut first = vec![vec![false; nt]; n];
        let mut nullable = vec![false; n];
        let mut changed = true;
        let mut guard = 0;
        while changed {
            guard += 1;
            if guard > n * n + n + 8 {
                return Err(RtError::InvalidProgram(
                    "first-set fixpoint did not converge".into(),
                ));
            }
            changed = false;
            for ri in 0..n {
                for alt in &p.rules[ri].alts {
                    let mut all_nullable = true;
                    for s in &alt.steps {
                        let step_nullable_by_repeat = matches!(
                            s.repeat,
                            Repeat::Optional
                                | Repeat::ZeroOrMore
                                | Repeat::ListPlain
                                | Repeat::ListNewline
                        );
                        match s.atom {
                            Atom::Tok(t) | Atom::TokAdjacent(t) => {
                                if (t as usize) < nt {
                                    if !first[ri][t as usize] {
                                        first[ri][t as usize] = true;
                                        changed = true;
                                    }
                                } else {
                                    return Err(RtError::InvalidProgram(format!(
                                        "rule `{}` references unknown token #{t}",
                                        p.rules[ri].name
                                    )));
                                }
                                if !step_nullable_by_repeat {
                                    all_nullable = false;
                                }
                            }
                            Atom::Rule(r) => {
                                if (r as usize) >= n {
                                    return Err(RtError::InvalidProgram(format!(
                                        "rule `{}` references unknown rule #{r}",
                                        p.rules[ri].name
                                    )));
                                }
                                for t in 0..nt {
                                    if first[r as usize][t] && !first[ri][t] {
                                        first[ri][t] = true;
                                        changed = true;
                                    }
                                }
                                if !nullable[r as usize] && !step_nullable_by_repeat {
                                    all_nullable = false;
                                }
                            }
                            Atom::Pratt(x) => {
                                if (x as usize) >= p.pratt.len() {
                                    return Err(RtError::InvalidProgram(format!(
                                        "rule `{}` references unknown pratt #{x}",
                                        p.rules[ri].name
                                    )));
                                }
                                let prim = p.pratt[x as usize].primary as usize;
                                for t in 0..nt {
                                    if first[prim][t] && !first[ri][t] {
                                        first[ri][t] = true;
                                        changed = true;
                                    }
                                }
                                if !nullable[prim] && !step_nullable_by_repeat {
                                    all_nullable = false;
                                }
                            }
                            Atom::CtxName(c) => {
                                let spec = p.ctx_name(c).ok_or_else(|| {
                                    RtError::InvalidProgram(format!(
                                        "rule `{}` references unknown ctx-name #{c}",
                                        p.rules[ri].name
                                    ))
                                })?;
                                if (spec.token as usize) >= nt {
                                    return Err(RtError::InvalidProgram(format!(
                                        "ctx-name `{}` references unknown token #{}",
                                        spec.name, spec.token
                                    )));
                                }
                                if !first[ri][spec.token as usize] {
                                    first[ri][spec.token as usize] = true;
                                    changed = true;
                                }
                                if !step_nullable_by_repeat {
                                    all_nullable = false;
                                }
                            }
                        }
                        if !all_nullable {
                            break;
                        }
                    }
                    if all_nullable && !nullable[ri] {
                        nullable[ri] = true;
                        changed = true;
                    }
                }
            }
        }
        Ok(FirstSets { first, nullable })
    }

    pub fn starts(&self, rule: RuleId, tok: TokenId) -> bool {
        self.first
            .get(rule as usize)
            .and_then(|f| f.get(tok as usize))
            .copied()
            .unwrap_or(false)
    }
}

#[derive(Clone)]
struct Save {
    i: usize,
    /// pending trivia 的**内容**（D-927-1：仅存长度会在 drain/重填后错位
    /// ——restore 截断保留的是当前前缀；而按位置重算又混淆 (i,∅) 与
    /// (i,pending) 两个合法态——EOF 尾随 trivia 双挂。内容通常 0-2 项，
    /// clone 零分配）。
    pending: Vec<u32>,
    last_line: u32,
    bracket: u32,
    decls: usize,
    reuse_units_len: usize,
    reparsed_reuse_units: usize,
    /// 未括号 primary 锚行（restore 保锚：alt 回退不得丢行纪律——e18 差分：
    /// `a ||` 后行操作数经 alt 回退后仍须拒绝）。
    expr_anchor: Option<u32>,
    /// 规则步 same-line：子规则首个 token 须与前一消费 token 同行（旧
    /// anchored(Unary)——一元操作数跨行拒绝）。
    same_line_pending: bool,
}

#[derive(Clone, Copy, PartialEq)]
enum Wait {
    None,
    OnceStep,
    Optional,
    RepItem { kind: u8 }, // 0=ZeroOrMore 1=ListPlain 2=ListNewline
}

#[derive(Clone, Copy, PartialEq)]
enum FrameKind {
    Rule,
    Pratt { table: PrattId },
}

enum PrattStage {
    WantPrimary { anchor: Option<u32> },
    WantOp,
    WantArgs { callee: u32, open_leaf: u32 },
    WantClose { callee: u32, open_leaf: u32 },
    Done { node: u32 },
}

struct Frame {
    kind: FrameKind,
    rule: RuleId,
    alt: usize, // usize::MAX = 左递归哨兵（立即失败）
    step: usize,
    children: Vec<(u32, u32)>,
    save: Save,       // alt 入口（回溯）
    frame_save: Save, // frame 入口
    consumed_any: bool,
    /// PLAN-927 cut：本 alt 已消费 cut 步 token——失败不再回退备选。
    committed: bool,
    /// 本帧消费过 cut（供成功路径向机级闩锁传播）。
    cut_here: bool,
    wait: Wait,
    list_started: bool,
    /// RepItem 迭代起点完整状态：item 失败回滚到迭代起点（非 alt 入口！）；
    /// 成功后零前进 → 结束 List。
    rep_save: Option<Save>,
    /// Optional 步起点状态：item 失败回滚到步起点（非 alt 入口）。
    opt_save: Option<Save>,
    /// 帧进入时的覆盖起点（含 pending 前导 trivia）——声明单元 origin 用。
    cover_from: u64,
    pushed_active: bool,
    is_decl_frame: bool,
    // pratt 状态
    pratt_vals: Vec<u32>,
    pratt_ops: Vec<(u8, Assoc, u32, u32, Vec<u32>)>, // (binding, assoc, op leaf, op token, op 前导 trivia 叶)
    pratt_stage: PrattStage,
    pratt_field: u32,
    /// 调用后缀 open 括号前导 trivia（close 时并入 Call 孩子）。
    pratt_extra: Vec<u32>,
    /// postfix-tail 规则已压出、等待交付（WantOp 入口拦截包装）。
    pratt_tail_wait: bool,
    /// 本操作数的 postfix-tail 已耗尽（零步交付）——防重入循环。
    pratt_tail_done: bool,
    node_start: usize,
    /// PLAN-1060：失败备忘命中时的重放值——本帧应立即彻底失败，
    /// 并沿用原失败帧的"是否消费过 token"（Some(true)=消费过）。
    fail_fast: Option<bool>,
}

impl Frame {
    fn is_pratt(&self) -> bool {
        matches!(self.kind, FrameKind::Pratt { .. })
    }
    fn pratt_stage_variant(&self) -> &'static str {
        match self.pratt_stage {
            PrattStage::WantPrimary { .. } => "WantPrimary",
            PrattStage::WantOp => "WantOp",
            PrattStage::WantArgs { .. } => "WantArgs",
            PrattStage::WantClose { .. } => "WantClose",
            PrattStage::Done { .. } => "Done",
        }
    }
}

/// 开放块构建器（封块前可变；声明边界才封块——声明子树永不跨块）。
struct OpenBlock {
    nodes: Vec<CstNode>,
    edges: Vec<u32>,
    fields: Vec<u32>,
    /// 本块内已完成声明的树级下标（封块时并入 block_decl）。
    decls: Vec<u32>,
}

struct Machine<'p, 'a, 't> {
    p: &'p GrammarProgram,
    graft: Option<GraftInput<'a>>,
    /// PLAN-979：上下文名称槽的字节事实源（None = 无；命中槽位即失败关闭）。
    ctx_text: Option<&'t dyn CtxTokenText>,
    /// PLAN-979：失败关闭前的诊断候选（槽位拼写 + 构造级 expect 标签）。
    /// (声明深度, 诊断) —— 深度优先定位最内层构造。
    hints: Vec<(usize, SynDiag)>,
    ctx_missing: bool,
    line_text_scanner: Option<&'p CompiledScanner>,
    line_text_request: Option<(u64, TokenId)>,
    toks: Vec<Token>,
    lex_diags: Vec<LexDiag>,
    i: usize,
    pending: Vec<u32>,
    last_line: u32,
    bracket: u32,
    expr_anchor: Option<u32>,
    /// 规则步 same-line：子规则首个 token 须与前一消费 token 同行（旧
    /// anchored(Unary)——一元操作数跨行拒绝）。
    same_line_pending: bool,
    // ---- 分块 arena（F787-R1-04：不可变共享内容块 + 长度目录）----
    /// 已封块（新建或从旧树采纳共享的 `Rc`）。
    blocks: Vec<Rc<CstBlock>>,
    /// 长度目录：与 blocks 平行，块 b 全局 id 基址（升序追加）。
    bases: Vec<u32>,
    /// 与 blocks 平行：块内声明序号 → 树级 decls 下标（UNGRAFTED_DECL=洞）。
    block_decl: Vec<Vec<u32>>,
    /// 当前开放块（尚未入 blocks）。
    open: OpenBlock,
    /// 开放块全局 id 基址。
    open_base: u32,
    /// 全局 id 前沿 = 已封节点总数。
    frontier: u32,
    /// 旧树块下标 → 本机 blocks 槽位（采纳去重）。
    adopted: std::collections::HashMap<u32, usize>,
    /// 根孩子目录（根节点跨块时；finish 组装进 root_edges）。
    pending_root_edges: Vec<(u32, u32)>,
    /// 实际嫁接（共享采纳）次数。
    graft_count: usize,
    reuse_count: usize,
    diags: Vec<SynDiag>,
    decls: Vec<DeclUnit>,
    reuse_units: Vec<crate::cst::ReuseUnit>,
    reparsed_reuse_units: usize,
    root_node: Option<u32>,
    trivia_tok: Vec<bool>,
    open_toks: Vec<bool>,
    close_toks: Vec<bool>,
    op_binding: Vec<i8>,
    first: FirstSets,
    budget: Budget,
    /// PLAN-927 cut 提交深度：cut 步消费时记录当前栈深。深度 ≤ 该值的
    /// 帧（cut 时刻已在解析中的选择点）失败时**不换备选**——复刻旧手写
    /// parser 在 `ident {` 后的无回溯提交；之后新开的帧（提交域内的子
    /// 构造，如字段值里的 ctor-vs-ident 选择）照常回退。cut 帧成功时清零。
    cut_depth: usize,
    stack: Vec<Frame>,
    active_rules: Vec<(RuleId, usize)>,
    /// PLAN-1060 失败备忘：`(rule, 入口 token 位置, same-line 位, 括号闩)` →
    /// 该规则帧原地彻底失败时"是否消费过 token"。只记录**无恢复、无节点、
    /// 无诊断**的彻底失败（恢复路径与左递归哨兵不记录），因此重放等价于
    /// 在同一 (rule, i, 上下文) 立即失败：消除同一后缀被反复重解析导致的
    /// 近指数行为（未闭合深括号输入）。
    fail_memo: std::collections::HashMap<(u32, u32, bool, u32), bool>,
}

impl<'p, 'a, 't> Machine<'p, 'a, 't> {
    fn new(
        p: &'p GrammarProgram,
        toks: Vec<Token>,
        lex_diags: Vec<LexDiag>,
        first: FirstSets,
        budget: &Budget,
        graft: Option<GraftInput<'a>>,
        ctx_text: Option<&'t dyn CtxTokenText>,
    ) -> Result<Self, RtError> {
        let mut trivia_tok = vec![false; p.tokens.len()];
        for r in &p.scanner.rules {
            if (r.token as usize) < p.tokens.len() {
                trivia_tok[r.token as usize] = r.trivia;
            }
        }
        let mut open_toks = vec![false; p.tokens.len()];
        let mut close_toks = vec![false; p.tokens.len()];
        let mut op_binding = vec![-1i8; p.tokens.len()];
        for t in &p.pratt {
            if let Some(o) = t.group_open {
                open_toks[o as usize] = true;
            }
            if let Some(c) = t.group_close {
                close_toks[c as usize] = true;
            }
            if let Some(cp) = &t.call_paren {
                open_toks[cp.open as usize] = true;
                close_toks[cp.close as usize] = true;
            }
            for op in &t.ops {
                if op.binding == 0 || op.binding > 100 {
                    return Err(RtError::InvalidProgram(format!(
                        "pratt op `{}` binding {} out of (0,100]",
                        p.token_name(op.op),
                        op.binding
                    )));
                }
                op_binding[op.op as usize] = op.binding as i8;
            }
        }
        let mut m = Machine {
            cut_depth: 0,
            p,
            graft,
            ctx_text,
            ctx_missing: false,
            line_text_scanner: None,
            line_text_request: None,
            hints: Vec::new(),
            toks,
            lex_diags,
            i: 0,
            pending: Vec::new(),
            last_line: 1,
            bracket: 0,
            expr_anchor: None,
            same_line_pending: false,
            blocks: Vec::new(),
            bases: Vec::new(),
            block_decl: Vec::new(),
            open: OpenBlock {
                nodes: Vec::new(),
                edges: Vec::new(),
                fields: Vec::new(),
                decls: Vec::new(),
            },
            open_base: 0,
            frontier: 0,
            adopted: std::collections::HashMap::new(),
            pending_root_edges: Vec::new(),
            graft_count: 0,
            reuse_count: 0,
            diags: Vec::new(),
            decls: Vec::new(),
            reuse_units: Vec::new(),
            reparsed_reuse_units: 0,
            root_node: None,
            trivia_tok,
            open_toks,
            close_toks,
            op_binding,
            first,
            budget: *budget,
            stack: Vec::new(),
            active_rules: Vec::new(),
            fail_memo: std::collections::HashMap::new(),
        };
        m.push_rule(p.start, NO_FIELD, false);
        Ok(m)
    }

    // ---- 分块 arena 原语 ----

    /// 全局 id → 节点（构建期：开放块 + 已封块统一寻址）。
    fn m_node(&self, g: u32) -> &CstNode {
        let off = g as i64 - self.open_base as i64;
        if off >= 0 && (off as usize) < self.open.nodes.len() {
            &self.open.nodes[off as usize]
        } else {
            let b = self.bases.partition_point(|&base| base <= g) - 1;
            let blk = &self.blocks[b];
            &blk.nodes[(g - self.bases[b]) as usize]
        }
    }

    /// 封当前开放块（仅在声明边界调用）；返回新开放块基址。封块即
    /// shrink_to_fit（F787-R4-04：倍增容量松弛是真实驻留——流式构建的
    /// 每块瞬态按实际字节计，不按分配上界）。
    fn seal_open(&mut self) {
        if !self.open.nodes.is_empty() {
            let mut ob = std::mem::replace(
                &mut self.open,
                OpenBlock {
                    nodes: Vec::new(),
                    edges: Vec::new(),
                    fields: Vec::new(),
                    decls: Vec::new(),
                },
            );
            ob.nodes.shrink_to_fit();
            ob.edges.shrink_to_fit();
            ob.fields.shrink_to_fit();
            self.blocks.push(Rc::new(CstBlock {
                nodes: ob.nodes,
                edges: ob.edges,
                fields: ob.fields,
            }));
            self.bases.push(self.open_base);
            self.block_decl.push(ob.decls);
            self.frontier = self.open_base + self.blocks.last().unwrap().nodes.len() as u32;
            self.open_base = self.frontier;
        }
    }

    /// 采纳旧树块（Rc 共享，零节点复制）；去重。返回本机 blocks 槽位。
    fn ensure_adopted(&mut self, old_tree: &CstTree, old_block: u32) -> usize {
        if let Some(&slot) = self.adopted.get(&old_block) {
            return slot;
        }
        self.seal_open();
        let slot = self.blocks.len();
        self.blocks
            .push(old_tree.blocks[old_block as usize].clone());
        self.bases.push(self.frontier);
        let n_decl_slots = old_tree.block_decl[old_block as usize].len();
        self.block_decl.push(vec![UNGRAFTED_DECL; n_decl_slots]);
        self.frontier += self.blocks[slot].nodes.len() as u32;
        self.open_base = self.frontier;
        self.adopted.insert(old_block, slot);
        slot
    }

    /// 嫁接：**共享采纳**旧声明子树所在块（F787-R1-04：不做逐节点复制）+
    /// 跳过其 token。origin 按编辑位移平移（相对跨度零改写）。
    fn perform_graft(
        &mut self,
        decl: crate::cst::DeclUnit,
        tok_lo: usize,
        tok_hi: usize,
        shift: i64,
        field: u32,
    ) {
        let old_tree: &CstTree = match self.graft.as_ref() {
            Some(g) => g.old_tree,
            None => return,
        };
        let (ob, root_local) = old_tree.block_and_local(decl.node);
        let (_, lo_local) = old_tree.block_and_local(decl.node_lo);
        let slot = self.ensure_adopted(old_tree, ob);
        let new_base = self.bases[slot];
        let new_node = new_base + root_local;
        // 块内声明序号是块内在恰（共享块不重写）：旧树根节点 decl 字段直接沿用。
        let ordinal = old_tree.blocks[ob as usize].nodes[root_local as usize].decl;
        let bd = &mut self.block_decl[slot];
        if ordinal as usize > bd.len() {
            bd.resize(ordinal as usize, UNGRAFTED_DECL);
        }
        bd[(ordinal - 1) as usize] = self.decls.len() as u32;
        let new_origin = (decl.origin as i64 + shift) as u64;
        self.decls.push(crate::cst::DeclUnit {
            origin: new_origin,
            node: new_node,
            node_lo: new_base + lo_local,
        });
        // 跳过该单元的 token（对齐区数量不变）；pending（leading trivia）随子树丢弃。
        let cur_new = if self.pending.is_empty() {
            self.i
        } else {
            self.pending[0] as usize
        };
        let skip = tok_hi - tok_lo;
        self.i = (cur_new + skip).min(self.toks.len());
        self.pending.clear();
        if self.i > 0 {
            self.last_line = self.toks[self.i - 1].line;
        }
        let top = self.stack.last_mut().unwrap();
        top.children.push((new_node, field));
        top.list_started = true;
        top.consumed_any = true;
        self.graft_count += 1;
    }

    /// Schema v2 容器元素级 `@reuse`：显式栈迭代拷贝 POD 子树并平移 `start + shift`。
    fn perform_reuse_copy(
        &mut self,
        cand: ReuseCandidate,
        shift: i64,
        field: u32,
    ) -> bool {
        let old_tree: &CstTree = match self.graft.as_ref() {
            Some(g) => g.old_tree,
            None => return false,
        };
        if cand.unit.node == old_tree.root {
            return false;
        }
        let mut dfs: Vec<(u32, bool)> = vec![(cand.unit.node, false)];
        let mut built: Vec<u32> = Vec::new();
        while let Some((old_id, expanded)) = dfs.pop() {
            if !expanded {
                dfs.push((old_id, true));
                let kids = old_tree.children(old_id);
                for &c in kids.iter().rev() {
                    dfs.push((c, false));
                }
            } else {
                let old_nd = old_tree.node(old_id);
                let n_kids = old_nd.child_count as usize;
                let old_fields = old_tree.child_fields(old_id);
                let first_child = self.open.edges.len() as u32;
                let drain_start = built.len() - n_kids;
                for (k, new_c_id) in built.drain(drain_start..).enumerate() {
                    let cf = old_fields.get(k).copied().unwrap_or(NO_FIELD);
                    self.open.edges.push(new_c_id - self.open_base);
                    self.open.fields.push(cf);
                }
                let (old_abs_s, _) = old_tree.abs_range(old_id);
                let new_start = (old_abs_s as i64 + shift).max(0) as u32;
                let new_global = self.open_base + self.open.nodes.len() as u32;
                self.open.nodes.push(CstNode {
                    kind: old_nd.kind,
                    start: new_start,
                    len: old_nd.len,
                    first_child,
                    child_count: old_nd.child_count,
                    expected: old_nd.expected,
                    flags: old_nd.flags,
                    decl: 0,
                });
                built.push(new_global);
            }
        }
        let Some(new_root) = built.pop() else {
            return false;
        };
        let new_origin = (cand.unit.origin as i64 + shift).max(0) as u64;
        self.reuse_units.push(crate::cst::ReuseUnit {
            rule: cand.unit.rule,
            origin: new_origin,
            node: new_root,
        });
        let cur_new = if self.pending.is_empty() {
            self.i
        } else {
            self.pending[0] as usize
        };
        let skip = cand.tok_hi.saturating_sub(cand.tok_lo);
        self.i = (cur_new + skip).min(self.toks.len());
        self.pending.clear();
        if self.i > 0 {
            self.last_line = self.toks[self.i - 1].line;
        }
        let top = self.stack.last_mut().unwrap();
        top.children.push((new_root, field));
        top.consumed_any = true;
        let w = top.wait;
        top.wait = Wait::None;
        match w {
            Wait::None | Wait::OnceStep | Wait::Optional => {
                top.step += 1;
            }
            Wait::RepItem { .. } => {
                let no_progress = top
                    .rep_save
                    .as_ref()
                    .map(|m| m.i == self.i)
                    .unwrap_or(true);
                if no_progress {
                    top.step += 1;
                } else {
                    top.list_started = true;
                }
            }
        }
        self.reuse_count += 1;
        true
    }

    fn save(&self) -> Save {
        Save {
            i: self.i,
            pending: self.pending.clone(),
            last_line: self.last_line,
            bracket: self.bracket,
            decls: self.decls.len(),
            reuse_units_len: self.reuse_units.len(),
            reparsed_reuse_units: self.reparsed_reuse_units,
            expr_anchor: self.expr_anchor,
            same_line_pending: self.same_line_pending,
        }
    }

    fn restore(&mut self, s: Save) {
        self.i = s.i;
        // D-927-1 修复：精确恢复 pending 内容（旧长度截断错位；位置重算
        // 混淆合法的空/非空两态）。
        self.pending = s.pending.clone();
        self.last_line = s.last_line;
        self.bracket = s.bracket;
        self.decls.truncate(s.decls);
        self.reuse_units.truncate(s.reuse_units_len);
        self.reparsed_reuse_units = s.reparsed_reuse_units;
        self.expr_anchor = s.expr_anchor;
        self.same_line_pending = s.same_line_pending;
    }

    fn push_rule(&mut self, rule: RuleId, field: u32, force_sentinel: bool) {
        let left_rec = force_sentinel
            || self
                .active_rules
                .iter()
                .any(|&(r, i)| r == rule && i == self.i);
        if left_rec {
            if !force_sentinel {
                self.diag(
                    format!(
                        "rule `{}` recurses without consuming input (left recursion)",
                        self.p.rule_name(rule)
                    ),
                    0,
                    0,
                );
            }
            let save = self.save();
            self.stack.push(Frame {
                kind: FrameKind::Rule,
                rule,
                alt: usize::MAX,
                step: 0,
                children: Vec::new(),
                save: save.clone(),
                frame_save: save,
                consumed_any: false,
                committed: false,
                cut_here: false,
                wait: Wait::None,
                list_started: false,
                rep_save: None,
                opt_save: None,
                cover_from: 0,
                pushed_active: false,
                is_decl_frame: false,
                pratt_vals: Vec::new(),
                pratt_ops: Vec::new(),
                pratt_stage: PrattStage::WantPrimary { anchor: None },
                pratt_field: field,
                pratt_extra: Vec::new(),
                pratt_tail_wait: false,
                pratt_tail_done: false,
                node_start: self.open.nodes.len(),
                fail_fast: None,
            });
            return;
        }
        self.active_rules.push((rule, self.i));
        let save = self.save();
        // PLAN-1060：同 (rule, 入口位置, 上下文) 曾彻底失败 → 直接重放失败，
        // 不再重解析同一后缀（未闭合深结构近指数的根因）。
        let fail_fast = if self.cut_depth > 0 && self.stack.len() <= self.cut_depth {
            None
        } else {
            self.fail_memo
                .get(&(rule, self.i as u32, self.same_line_pending, self.bracket))
                .copied()
        };
        let is_decl = self.stack.len() == 1;
        // 覆盖起点：pending 首个 trivia（前导）或当前 token。
        let cover_from = if let Some(&p0) = self.pending.first() {
            self.toks[p0 as usize].start
        } else {
            self.toks.get(self.i).map(|t| t.start).unwrap_or(0)
        };
        if is_decl {
            let cur_new = if self.pending.is_empty() {
                self.i
            } else {
                self.pending[0] as usize
            };
            let hit = self.graft.as_ref().and_then(|gi| {
                let old_idx = gi.old_index_of(cur_new)?;
                gi.candidates
                    .get(&old_idx)
                    .map(|c| (c.decl, c.tok_lo, c.tok_hi, gi.shift_for(c.decl.origin)))
            });
            if let Some((decl, tok_lo, tok_hi, shift)) = hit {
                self.perform_graft(decl, tok_lo, tok_hi, shift, field);
                return;
            }
        } else if rule != self.p.start && self.p.rules[rule as usize].reuse {
            let cur_new = if self.pending.is_empty() {
                self.i
            } else {
                self.pending[0] as usize
            };
            let hit = self.graft.as_ref().and_then(|gi| {
                let old_idx = gi.old_index_of(cur_new)?;
                gi.reuse_candidates
                    .get(&(rule, old_idx))
                    .map(|&c| (c, gi.shift_for(c.unit.origin)))
            });
            if let Some((cand, shift)) = hit {
                if self.perform_reuse_copy(cand, shift, field) {
                    return;
                }
            }
        }
        self.stack.push(Frame {
            kind: FrameKind::Rule,
            rule,
            alt: 0,
            step: 0,
            children: Vec::new(),
            save: save.clone(),
            frame_save: save,
            consumed_any: false,
            committed: false,
            cut_here: false,
            wait: Wait::None,
            list_started: false,
            rep_save: None,
            opt_save: None,
            cover_from,
            pushed_active: true,
            is_decl_frame: is_decl,
            pratt_vals: Vec::new(),
            pratt_ops: Vec::new(),
            pratt_stage: PrattStage::WantPrimary { anchor: None },
            pratt_field: field,
            pratt_extra: Vec::new(),
            pratt_tail_wait: false,
            pratt_tail_done: false,
            node_start: self.open.nodes.len(),
            fail_fast,
        });
    }

    fn push_pratt(&mut self, table: PrattId, field: u32) {
        let save = self.save();
        self.stack.push(Frame {
            kind: FrameKind::Pratt { table },
            rule: u32::MAX,
            alt: 0,
            step: 0,
            children: Vec::new(),
            save: save.clone(),
            frame_save: save,
            consumed_any: false,
            committed: false,
            cut_here: false,
            wait: Wait::None,
            list_started: false,
            rep_save: None,
            opt_save: None,
            cover_from: 0,
            pushed_active: false,
            is_decl_frame: false,
            pratt_vals: Vec::new(),
            pratt_ops: Vec::new(),
            pratt_stage: PrattStage::WantPrimary { anchor: None },
            pratt_field: field,
            pratt_extra: Vec::new(),
            pratt_tail_wait: false,
            pratt_tail_done: false,
            node_start: self.open.nodes.len(),
            fail_fast: None,
        });
    }

    fn peek(&mut self) -> Option<Token> {
        while self.i < self.toks.len() {
            let t = &self.toks[self.i];
            let is_trivia = t.token != u32::MAX
                && self
                    .trivia_tok
                    .get(t.token as usize)
                    .copied()
                    .unwrap_or(false);
            if is_trivia {
                self.pending.push(self.i as u32);
                self.i += 1;
            } else {
                return Some(*t);
            }
        }
        None
    }

    /// PLAN-979：上下文名称槽是否命中（token id 相同且拼写逐字节相等）。
    /// 没有字节事实源时置失败关闭标志（`parse_tokens_full` 报受控错误）。
    fn ctx_matches(&mut self, c: CtxNameId) -> bool {
        let Some(pk) = self.peek() else {
            return false;
        };
        if self.ctx_text.is_none() {
            // 缺字节事实源：语法程序声明了槽位拼写却无法判定 → 失败关闭。
            if self
                .p
                .ctx_name(c)
                .map(|spec| spec.token == pk.token)
                .unwrap_or(false)
            {
                self.ctx_missing = true;
            }
            return false;
        }
        let hit = self.ctx_name_matches_token(c, pk);
        if !hit {
            // 槽位拒绝的真实事实（保原 span 的诊断候选；解析成功时丢弃，
            // 避免合法回溯留下假诊断）。报告条件：token 看起来是名字，或
            // 失败发生在**已开始**的构造内（祖先已消费 token，例如
            // `node Hello { }` 的 view 槽位在 `}` 处）——后者不制造噪声，
            // 因为普通 `fn` 项在 AGE 分支的首步就失败、祖先未消费。
            if let Some(spec) = self.p.ctx_name(c) {
                if (self.token_is_name_like(pk.token) || self.ancestor_consumed())
                    && !self.inside_list_item_attempt_with_items()
                {
                    let msg = format!(
                        "expected `{}` at the declared `{}` slot",
                        spec.spelling, spec.role
                    );
                    self.hint(SynDiag {
                        message: msg,
                        start: pk.start,
                        end: pk.end,
                    });
                }
            }
        }
        hit
    }

    /// 除栈顶帧外，是否有已消费 token 的祖先帧（"构造已开始"判定）。
    fn ancestor_consumed(&self) -> bool {
        // 同上：按入口游标判定（子规则消费也算）。
        self.stack
            .iter()
            .rev()
            .skip(1)
            .any(|f| !f.is_pratt() && self.i > f.save.i)
    }

    /// 当前帧是否在"已匹配过项的列表"里尝试下一个项——这种尝试失败意味着
    /// 列表自然结束，不是槽位错误（避免把列表收尾误报成 expected 组件）。
    fn inside_list_item_attempt_with_items(&self) -> bool {
        let n = self.stack.len();
        if n < 2 {
            return false;
        }
        let parent = &self.stack[n - 2];
        !parent.is_pratt() && parent.list_started && matches!(parent.wait, Wait::RepItem { .. })
    }

    /// 名字形 token（`ident` 或保留字词面）——仅供上下文槽诊断使用。
    fn token_is_name_like(&self, token: TokenId) -> bool {
        self.p
            .tokens
            .get(token as usize)
            .is_some_and(|spec| spec.name == "ident" || spec.name.starts_with("r-"))
    }

    fn hint(&mut self, d: SynDiag) {
        let depth = self.stack.len();
        if let Some(slot) = self
            .hints
            .iter_mut()
            .find(|(_, h)| h.start == d.start && h.end == d.end && h.message == d.message)
        {
            if depth > slot.0 {
                slot.0 = depth;
            }
            return;
        }
        self.hints.push((depth, d));
    }

    fn ctx_name_matches_token(&self, c: CtxNameId, tok: Token) -> bool {
        let Some(spec) = self.p.ctx_name(c) else {
            return false;
        };
        if spec.token != tok.token {
            return false;
        }
        match self.ctx_text {
            Some(text) => text.token_equals(tok.start, tok.end, &spec.spelling),
            None => false,
        }
    }

    /// 某个原子步能否由 `tok` 开始（含上下文名称槽的拼写判定）。
    fn atom_starts(&self, atom: Atom, tok: Token) -> bool {
        match atom {
            Atom::Tok(t) => t == tok.token,
            Atom::TokAdjacent(t) => t == tok.token && self.adjacent_to_previous(tok),
            Atom::Rule(r) => self.first.starts(r, tok.token),
            Atom::Pratt(x) => self
                .first
                .starts(self.p.pratt[x as usize].primary, tok.token),
            Atom::CtxName(c) => self.ctx_name_matches_token(c, tok),
        }
    }

    fn adjacent_to_previous(&self, token: Token) -> bool {
        self.pending.is_empty()
            && self
                .i
                .checked_sub(1)
                .and_then(|i| self.toks.get(i))
                .is_some_and(|previous| previous.end == token.start)
    }

    /// 消费当前非 trivia token；pending trivia flush 到栈顶 frame。
    fn consume(&mut self) -> Result<Token, ()> {
        let t = match self.peek() {
            Some(t) => t,
            None => return Err(()),
        };
        if let Some(anchor) = self.expr_anchor {
            if self.bracket == 0 && t.line != anchor {
                return Err(());
            }
            self.expr_anchor = None;
        }
        if self.same_line_pending {
            if self.p.newline.significant && self.bracket == 0 && t.line != self.last_line {
                return Err(());
            }
            self.same_line_pending = false;
        }
        if !self.pending.is_empty() {
            let trivia: Vec<u32> = self.pending.drain(..).collect();
            let mut leaves = Vec::with_capacity(trivia.len());
            for ti in trivia {
                let tok = self.toks[ti as usize];
                leaves.push(self.alloc_leaf(&tok, FLAG_TRIVIA));
            }
            let top = self.stack.last_mut().unwrap();
            for node in leaves {
                top.children.push((node, NO_FIELD));
            }
        }
        if self
            .open_toks
            .get(t.token as usize)
            .copied()
            .unwrap_or(false)
        {
            self.bracket += 1;
        }
        if self
            .close_toks
            .get(t.token as usize)
            .copied()
            .unwrap_or(false)
            && self.bracket > 0
        {
            self.bracket -= 1;
        }
        self.last_line = t.line;
        self.i += 1;
        self.stack.last_mut().unwrap().consumed_any = true;
        let node = self.alloc_leaf(&t, 0);
        let top = self.stack.last_mut().unwrap();
        top.children.push((node, NO_FIELD));
        Ok(t)
    }

    fn consume_same_line(&mut self, same_line: bool) -> Result<Token, ()> {
        if same_line && self.p.newline.significant && self.bracket == 0 {
            if let Some(t) = self.peek() {
                if t.line != self.last_line {
                    return Err(());
                }
            }
        }
        self.consume()
    }

    fn alloc_leaf(&mut self, t: &Token, extra_flags: u8) -> u32 {
        let kind = if t.token == u32::MAX {
            KIND_ERROR
        } else {
            TOKEN_KIND_BASE + t.token
        };
        let flags = if t.error { FLAG_ERROR } else { 0 } | extra_flags;
        let local = self.open.nodes.len() as u32;
        self.open.nodes.push(CstNode {
            kind,
            start: t.start as u32,
            len: (t.end - t.start) as u32,
            first_child: 0,
            child_count: 0,
            expected: 0,
            flags,
            decl: 0,
        });
        self.open_base + local
    }

    /// 组装节点（构建期跨度为绝对；min/max 由孩子推导；空集 → 零宽）。
    /// 孩子跨块（只有根：嫁接采纳块/已封块的孩子）→ 树级 `root_edges`
    /// 目录，节点块内置零；否则边为开放块局部下标。
    ///
    /// 零宽坐标合同（F787-R5-01）：空产生式/无位置孩子给出**当前解析光标**
    /// （peek 起点，否则上一 token 终点）上的零宽节点——start 是真实坐标，
    /// 不是 0 占位。准入父子约束据此区分合法 epsilon 与坏跨度；父语义 span
    /// 仍不吸收零宽 epsilon（与 MISSING 占位不同——后者携带 FLAG_MISSING）。
    fn alloc_node(
        &mut self,
        kind: u32,
        children: Vec<(u32, u32)>,
        missing: Option<u32>,
        err: bool,
    ) -> u32 {
        let cross = children.iter().any(|&(c, _)| c < self.open_base);
        let mut min_start = u64::MAX;
        let mut max_end = 0u64;
        for &(c, _) in &children {
            let nd = *self.m_node(c);
            if nd.flags & FLAG_TRIVIA != 0 {
                continue; // 语义 span 不含 trivia（无损覆盖由孩子序列承担）
            }
            // 有位置贡献：非零宽 / 有结构孩子 / MISSING 占位。
            // 零宽 epsilon（空产生式）不扩展父语义 span。
            if nd.len > 0 || nd.child_count > 0 || (nd.flags & FLAG_MISSING != 0) {
                let s = nd.start as u64;
                let e = s + nd.len as u64;
                min_start = min_start.min(s);
                max_end = max_end.max(e);
            }
        }
        let (start, len) = if min_start == u64::MAX {
            // 空产生式：放在**已消费 token 终点**（即父内解析光标），零宽但
            // 坐标真实（F787-R5-01）。用上一 token 终点而非下一 token 起点——
            // 后者可能落到下一声明，越出父语义 span。不用 peek()（会把 trivia
            // 推进 pending）。
            let cur = self
                .pending
                .first()
                .map(|&p| p as usize)
                .unwrap_or(self.i);
            let pos = cur
                .checked_sub(1)
                .and_then(|j| self.toks.get(j))
                .map(|t| t.end)
                .or_else(|| self.toks.get(cur).map(|t| t.start))
                .unwrap_or(0);
            (pos as u32, 0)
        } else {
            ((min_start) as u32, (max_end - min_start) as u32)
        };
        let flags =
            if err { FLAG_ERROR } else { 0 } | if missing.is_some() { FLAG_MISSING } else { 0 };
        let local = self.open.nodes.len() as u32;
        let id = self.open_base + local;
        if cross {
            self.pending_root_edges.extend(children.iter().cloned());
            self.open.nodes.push(CstNode {
                kind,
                start,
                len,
                first_child: 0,
                child_count: 0,
                expected: missing.unwrap_or(0),
                flags,
                decl: 0,
            });
        } else {
            let first_child = self.open.edges.len() as u32;
            for (c, f) in children {
                self.open.edges.push(c - self.open_base);
                self.open.fields.push(f);
            }
            self.open.nodes.push(CstNode {
                kind,
                start,
                len,
                first_child,
                child_count: self.open.edges.len() as u32 - first_child,
                expected: missing.unwrap_or(0),
                flags,
                decl: 0,
            });
        }
        id
    }

    fn diag(&mut self, msg: String, start: u64, end: u64) {
        self.diags.push(SynDiag {
            message: msg,
            start,
            end,
        });
    }

    fn into_output(mut self) -> Result<ParseOutput, RtError> {
        if self.ctx_missing {
            return Err(RtError::InvalidProgram(
                "contextual-name step requires a token text source".into(),
            ));
        }
        let tree = self.finish();
        // F787-R4-04 accounts for the capacity actually retained by the token stream.
        self.toks.shrink_to_fit();
        Ok(ParseOutput {
            tree,
            tokens: self.toks,
            lex_diags: self.lex_diags,
            grafted_decls: self.graft_count + self.reuse_count,
        })
    }

    fn run(&mut self) -> Result<(), RtError> {
        let mut steps: u64 = 0;
        let trace = std::env::var("AC787_TRACE").is_ok();
        let cap: u64 = std::env::var("AC787_TRACE_CAP")
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(u64::MAX);
        loop {
            steps += 1;
            if self.stack.is_empty() || self.line_text_request.is_some() {
                return Ok(());
            }
            if trace && steps <= cap {
                let f = self.stack.last().unwrap();
                let st = if f.is_pratt() {
                    format!(
                        "pratt {:?} vals={:?} ops={:?}",
                        f.pratt_stage_variant(),
                        f.pratt_vals,
                        f.pratt_ops.iter().map(|o| (o.0, o.3)).collect::<Vec<_>>()
                    )
                } else {
                    format!("r{} a{} s{}", f.rule, f.alt, f.step)
                };
                let pk = self
                    .toks
                    .get(self.i)
                    .map(|t| (t.token, t.start, t.line))
                    .unwrap_or((u32::MAX, u64::MAX, 0));
                eprintln!(
                    "#{steps} {} i={} pk={:?} last_line={} bracket={} stack={} nodes={}",
                    st,
                    self.i,
                    pk,
                    self.last_line,
                    self.bracket,
                    self.stack.len(),
                    self.frontier
                );
            }
            if trace && steps > cap {
                return Err(RtError::InvalidProgram("trace cap".into()));
            }
            if (steps == 1 || steps & 0xFFFF == 0) && self.mem_estimate() > self.budget.work_bytes {
                return Err(RtError::ResourceExhausted {
                    what: "parse work bytes",
                    limit: self.budget.work_bytes,
                });
            }
            if self.stack.last().unwrap().is_pratt() {
                self.step_pratt()?;
            } else {
                self.step_rule()?;
            }
        }
    }

    fn mem_estimate(&self) -> usize {
        self.frontier as usize * std::mem::size_of::<CstNode>()
            + self.open.edges.len() * 8
            + self.toks.len() * std::mem::size_of::<Token>()
    }

    fn step_rule(&mut self) -> Result<(), RtError> {
        if self.stack.len() > self.budget.max_parse_depth {
            return Err(RtError::ResourceExhausted {
                what: "parse depth",
                limit: self.budget.max_parse_depth,
            });
        }
        if let Some(consumed) = self.stack.last_mut().unwrap().fail_fast.take() {
            self.stack.last_mut().unwrap().consumed_any = consumed;
            self.handle_frame_failure();
            return Ok(());
        }
        let sentinel = self.stack.last().unwrap().alt == usize::MAX;
        if sentinel {
            self.handle_frame_failure();
            return Ok(());
        }
        let (rule, step_len, step_idx) = {
            let f = self.stack.last().unwrap();
            let r = &self.p.rules[f.rule as usize];
            (f.rule, r.alts[f.alt].steps.len(), f.step)
        };
        if step_idx >= step_len {
            self.handle_frame_success();
            return Ok(());
        }
        let step = self.p.rules[rule as usize].alts[self.stack.last().unwrap().alt].steps[step_idx]
            .clone();
        let field = step.field.unwrap_or(NO_FIELD);

        match step.repeat {
            Repeat::Once => match step.atom {
                Atom::Tok(expected) | Atom::TokAdjacent(expected) => {
                    let pk = self.peek();
                    let m = pk.is_some_and(|pk| self.atom_starts(step.atom, pk));
                    if !m {
                        if let (Atom::Tok(_), Some(pk), Some(scanner)) =
                            (step.atom, pk, self.line_text_scanner)
                        {
                            if !pk.error
                                && (!step.same_line
                                    || !self.p.newline.significant
                                    || self.bracket > 0
                                    || pk.line == self.last_line)
                                && scanner.line_text_alternative(expected, pk.token)
                            {
                                self.line_text_request = Some((pk.start, expected));
                                return Ok(());
                            }
                        }
                        self.fail_alt();
                        return Ok(());
                    }
                    match self.consume_same_line(step.same_line) {
                        Ok(_) => {
                            let f = self.stack.last_mut().unwrap();
                            let n = f.children.len();
                            f.children[n - 1].1 = field;
                            if step.cut {
                                f.committed = true;
                                f.cut_here = true;
                            }
                            f.step += 1;
                            if step.cut {
                                // 提交深度 = 当前栈深（含本帧）。
                                self.cut_depth = self.stack.len();
                            }
                        }
                        Err(()) => self.fail_alt(),
                    }
                }
                Atom::CtxName(c) => {
                    // PLAN-979：槽位限定拼写——token id 相同还不够，须逐字节
                    // 等于声明的 spelling（词法面不变，`let view = 1` 不受影响）。
                    if !self.ctx_matches(c) {
                        self.fail_alt();
                        return Ok(());
                    }
                    match self.consume_same_line(step.same_line) {
                        Ok(_) => {
                            let f = self.stack.last_mut().unwrap();
                            let n = f.children.len();
                            f.children[n - 1].1 = field;
                            if step.cut {
                                f.committed = true;
                                f.cut_here = true;
                            }
                            f.step += 1;
                            if step.cut {
                                self.cut_depth = self.stack.len();
                            }
                        }
                        Err(()) => self.fail_alt(),
                    }
                }
                Atom::Rule(r) => {
                    if (r as usize) >= self.p.rules.len() {
                        self.diag(format!("unknown rule #{r}"), 0, 0);
                        self.fail_alt();
                        return Ok(());
                    }
                    if step.same_line {
                        self.same_line_pending = true;
                    }
                    self.stack.last_mut().unwrap().wait = Wait::OnceStep;
                    self.push_rule(r, field, false);
                }
                Atom::Pratt(x) => {
                    if (x as usize) >= self.p.pratt.len() {
                        self.fail_alt();
                        return Ok(());
                    }
                    // PLAN-116 follow-up: `pratt(..., same-line: true)` must
                    // actually constrain the FIRST token like a rule reference
                    // does. Without this the value parser happily crossed a
                    // newline: `return` followed by a dot-led statement
                    // (`.n = 1`) parsed `.n` as the return VALUE, then failed
                    // on `= 1` and took the whole handler body down with it.
                    if step.same_line {
                        self.same_line_pending = true;
                    }
                    self.push_pratt(x, field);
                }
            },
            Repeat::Optional => match step.atom {
                Atom::Rule(r) => {
                    let sv = self.save();
                    let f = self.stack.last_mut().unwrap();
                    f.wait = Wait::Optional;
                    f.opt_save = Some(sv);
                    self.push_rule(r, field, false);
                }
                Atom::CtxName(c) => {
                    if self.ctx_matches(c) {
                        match self.consume_same_line(step.same_line) {
                            Ok(_) => {
                                let f = self.stack.last_mut().unwrap();
                                let n = f.children.len();
                                f.children[n - 1].1 = field;
                                f.step += 1;
                            }
                            Err(()) => self.fail_alt(),
                        }
                    } else {
                        self.stack.last_mut().unwrap().step += 1;
                    }
                }
                Atom::Tok(_) | Atom::TokAdjacent(_) => {
                    let m = self
                        .peek()
                        .is_some_and(|pk| self.atom_starts(step.atom, pk));
                    if m {
                        match self.consume_same_line(step.same_line) {
                            Ok(_) => {
                                let f = self.stack.last_mut().unwrap();
                                let n = f.children.len();
                                f.children[n - 1].1 = field;
                                f.step += 1;
                            }
                            Err(()) => self.fail_alt(),
                        }
                    } else {
                        self.stack.last_mut().unwrap().step += 1;
                    }
                }
                Atom::Pratt(x) => {
                    let sv = self.save();
                    let f = self.stack.last_mut().unwrap();
                    f.wait = Wait::Optional;
                    f.opt_save = Some(sv);
                    // Same-line constraint on an optional pratt step: the
                    // save/restore pair carries the pending flag, so a
                    // rejected value leaves the alternation clean.
                    if step.same_line {
                        self.same_line_pending = true;
                    }
                    self.push_pratt(x, field);
                }
            },
            Repeat::ZeroOrMore | Repeat::ListPlain | Repeat::ListNewline => {
                let kind: u8 = match step.repeat {
                    Repeat::ZeroOrMore => 0,
                    Repeat::ListPlain => 1,
                    _ => 2,
                };
                if kind >= 1 {
                    // 分隔 token 消费（仅 sep_consume=`;`；`}` 是边界不消费，
                    // 留给块规则的右括号步骤）。
                    let mut consumed_sep = false;
                    loop {
                        match self.peek() {
                            Some(pk) if self.p.newline.sep_consume.contains(&pk.token) => {
                                if self.consume().is_err() {
                                    self.fail_alt();
                                    return Ok(());
                                }
                                consumed_sep = true;
                            }
                            _ => break,
                        }
                    }
                    // ListNewline：第二项起需 `;`（已消费）/`}`/换行 分隔——
                    // 已消费分隔符即满足（`; x` 同行合法）。PLAN-117（U05 029
                    // 真语料）：语句级 `;` 收尾（push/pop 的 opt semi）同样满足
                    // 分隔——`for u < hn { used.push(false); u = u + 1 }` 单行
                    // 多语句（否则第二句被误判「第二项需分隔」直接结束）。
                    if kind == 2
                        && self.stack.last().unwrap().list_started
                        && self.p.newline.significant
                        && self.bracket == 0
                        && !consumed_sep
                        && !self.last_significant_is_sep()
                    {
                        if let Some(pk) = self.peek() {
                            let stmt_end = self.p.newline.stmt_end.contains(&pk.token);
                            if !(stmt_end || pk.line > self.last_line) {
                                self.end_list_step();
                                return Ok(());
                            }
                        }
                    }
                }
                // 干净失败前的"垃圾跳过"判定：仅顶层声明列表（root frame）启用；
                // 嵌套列表干净失败 = 列表结束，由外层规则/恢复机制接管——
                // 否则会把合法的列表终结符（如 `)`）误吃为垃圾。
                if self.stack.len() == 1
                    && !matches!(step.repeat, Repeat::ListNewline if self.stack.last().unwrap().list_started && false)
                {
                    if let Some(pk) = self.peek() {
                        let can_start_item = self.atom_starts(step.atom, pk);
                        if !can_start_item && !self.continuation_can_start(rule, step_idx, pk.token)
                        {
                            // 垃圾：作为 error 叶吃进（逐 token），直到能开始 item/后续/EOF。
                            let mut ate = 0u32;
                            loop {
                                match self.peek() {
                                    Some(pk2) => {
                                        let starts = self.atom_starts(step.atom, pk2);
                                        if starts
                                            || self
                                                .continuation_can_start(rule, step_idx, pk2.token)
                                        {
                                            break;
                                        }
                                        if self.consume().is_err() {
                                            break;
                                        }
                                        let leaf = self
                                            .stack
                                            .last_mut()
                                            .unwrap()
                                            .children
                                            .pop()
                                            .unwrap()
                                            .0;
                                        let (ls, le) = {
                                            let nd = *self.m_node(leaf);
                                            (nd.start as u64, nd.start as u64 + nd.len as u64)
                                        };
                                        let node = self.alloc_node(
                                            KIND_ERROR,
                                            vec![(leaf, NO_FIELD)],
                                            None,
                                            true,
                                        );
                                        self.stack
                                            .last_mut()
                                            .unwrap()
                                            .children
                                            .push((node, NO_FIELD));
                                        self.diag(
                                            "skipped unexpected token at top level".into(),
                                            ls,
                                            le,
                                        );
                                        ate += 1;
                                    }
                                    None => break,
                                }
                            }
                            if ate > 0 {
                                let f = self.stack.last_mut().unwrap();
                                f.list_started = true;
                                return Ok(()); // 重新进入本步（现在可开始 item 或 EOF）
                            }
                            // 未吃到（peek 已可开始后续）→ List 结束。
                            self.end_list_step();
                            return Ok(());
                        }
                    }
                }
                // 尝试 item。
                match step.atom {
                    Atom::Rule(r) => {
                        let sv = self.save();
                        let f = self.stack.last_mut().unwrap();
                        f.wait = Wait::RepItem { kind };
                        f.rep_save = Some(sv);
                        self.push_rule(r, field, false);
                    }
                    Atom::CtxName(c) => {
                        if self.ctx_matches(c) {
                            match self.consume_same_line(step.same_line) {
                                Ok(_) => {
                                    let f = self.stack.last_mut().unwrap();
                                    let n = f.children.len();
                                    f.children[n - 1].1 = field;
                                    f.list_started = true;
                                }
                                Err(()) => self.fail_alt(),
                            }
                        } else {
                            self.end_list_step();
                        }
                    }
                    Atom::Tok(_) | Atom::TokAdjacent(_) => {
                        let m = self
                            .peek()
                            .is_some_and(|pk| self.atom_starts(step.atom, pk));
                        if m {
                            match self.consume_same_line(step.same_line) {
                                Ok(_) => {
                                    let f = self.stack.last_mut().unwrap();
                                    let n = f.children.len();
                                    f.children[n - 1].1 = field;
                                    f.list_started = true;
                                }
                                Err(()) => self.fail_alt(),
                            }
                        } else {
                            self.end_list_step();
                        }
                    }
                    Atom::Pratt(x) => {
                        let sv = self.save();
                        let f = self.stack.last_mut().unwrap();
                        f.wait = Wait::RepItem { kind };
                        f.rep_save = Some(sv);
                        // Repeat-item pratt steps honour `same-line` too.
                        if step.same_line {
                            self.same_line_pending = true;
                        }
                        self.push_pratt(x, field);
                    }
                }
            }
        }
        Ok(())
    }

    /// 当前 alt 中 List 步之后是否还有能以 `tok` 开始的步骤（含 nullable 穿透）。
    fn continuation_can_start(&self, rule: RuleId, from_step: usize, tok: TokenId) -> bool {
        let steps = &self.p.rules[rule as usize].alts[self.stack.last().unwrap().alt].steps;
        let mut si = from_step + 1;
        while si < steps.len() {
            let s = &steps[si];
            let starts = match s.atom {
                Atom::Tok(t) | Atom::TokAdjacent(t) => t == tok,
                Atom::Rule(r) => self.first.starts(r, tok),
                Atom::Pratt(x) => self.first.starts(self.p.pratt[x as usize].primary, tok),
                // 无字节比对（仅 token id）：仅用于"垃圾跳过"判定，保守即可。
                Atom::CtxName(c) => self
                    .p
                    .ctx_name(c)
                    .map(|spec| spec.token == tok)
                    .unwrap_or(false),
            };
            if starts {
                return true;
            }
            // 该步可空 → 继续看后续。
            let nullable_step = match s.atom {
                Atom::Tok(_) | Atom::TokAdjacent(_) | Atom::CtxName(_) => false,
                Atom::Rule(r) => self.first.nullable[r as usize],
                Atom::Pratt(_) => false,
            };
            if !nullable_step
                && !matches!(
                    s.repeat,
                    Repeat::Optional | Repeat::ZeroOrMore | Repeat::ListPlain | Repeat::ListNewline
                )
            {
                return false;
            }
            si += 1;
        }
        false // alt 末尾（EOF/外层接管）
    }

    /// PLAN-117（U05 029 真语料）：当前光标前的最后一个非 trivia token 是否
    /// 是分隔符（`;`）——语句级 `;` 收尾（如 push/pop 的 opt semi）被语句
    /// 消费后，list-nl 的分隔检查看不到它，但列表分隔语义已满足。
    fn last_significant_is_sep(&self) -> bool {
        if self.i == 0 {
            return false;
        }
        let mut j = self.i;
        while j > 0 {
            let t = &self.toks[j - 1];
            let is_trivia = t.token != u32::MAX
                && self
                    .trivia_tok
                    .get(t.token as usize)
                    .copied()
                    .unwrap_or(false);
            if !is_trivia {
                return self.p.newline.sep_consume.contains(&t.token);
            }
            j -= 1;
        }
        false
    }

    fn end_list_step(&mut self) {
        if self.stack.len() == 1 && self.peek().is_none() {
            // EOF：仅根帧 flush 尾部 trivia；嵌套声明/规则不吞噬 EOF 尾随 trivia。
            let trivia: Vec<u32> = self.pending.drain(..).collect();
            if !trivia.is_empty() {
                let mut leaves = Vec::with_capacity(trivia.len());
                for ti in trivia {
                    let tok = self.toks[ti as usize];
                    leaves.push(self.alloc_leaf(&tok, FLAG_TRIVIA));
                }
                let top = self.stack.last_mut().unwrap();
                for node in leaves {
                    top.children.push((node, NO_FIELD));
                }
            }
        }
        let f = self.stack.last_mut().unwrap();
        // PLAN-117（U05 029 真语料）：列表结束须重置 `list_started`——同一
        // 规则帧内的第二个列表步骤（`try { … } catch { … }` 的 catch 体）
        // 否则把第一项误判为"第二项需分隔"直接结束，catch 体永不解析。
        f.list_started = false;
        f.step += 1;
    }

    fn fail_alt(&mut self) {
        // PLAN-927 cut：已消费 cut 步的 alt 失败 = 提交点已过——不回退到
        // 后续备选（复刻旧手写 parser 的无回溯提交；恢复/上抛走失败路径）。
        let (has_next, committed) = {
            let f = self.stack.last().unwrap();
            (
                f.alt + 1 < self.p.rules[f.rule as usize].alts.len(),
                f.committed,
            )
        };
        let frozen = self.cut_depth > 0 && self.stack.len() <= self.cut_depth;
        if has_next && !committed && !frozen {
            self.advance_alt();
        } else {
            self.handle_frame_failure();
        }
    }

    /// 子帧失败信号分派到当前顶帧（wait 语义）。
    /// `child_consumed`：失败子帧是否消费过 token——归入本帧（分派包装规则
    /// 自身不 consume；不传播则其恢复永不触发）。
    /// 返回 true = 本帧也失败（继续 unwind 上抛）；false = 已消化（停止）。
    /// Pratt 帧失败由统一迭代 unwind 处理（禁止递归级联：V-12）。
    fn dispatch_child_failure(&mut self, child_consumed: bool) -> bool {
        self.record_expect_hint();
        if self.stack.last().unwrap().is_pratt() {
            return true; // pratt 帧自身失败 → 上抛
        }
        if child_consumed {
            self.stack.last_mut().unwrap().consumed_any = true;
        }
        let w = self.stack.last().unwrap().wait;
        self.stack.last_mut().unwrap().wait = Wait::None;
        match w {
            Wait::None | Wait::OnceStep => {
                // 尝试下一 alt；耗尽 → 本帧失败上抛。
                let has_next = {
                    let f = self.stack.last().unwrap();
                    f.alt + 1 < self.p.rules[f.rule as usize].alts.len()
                };
                if has_next {
                    self.advance_alt();
                    false
                } else {
                    true
                }
            }
            Wait::Optional => {
                let s = self
                    .stack
                    .last()
                    .unwrap()
                    .opt_save
                    .clone()
                    .unwrap_or_else(|| self.stack.last().unwrap().save.clone());
                self.restore(s);
                self.stack.last_mut().unwrap().step += 1;
                false
            }
            Wait::RepItem { .. } => {
                // 回滚到迭代起点（不是 alt 入口：已成功的前序迭代不回滚）。
                let s = self
                    .stack
                    .last()
                    .unwrap()
                    .rep_save
                    .clone()
                    .unwrap_or_else(|| self.stack.last().unwrap().save.clone());
                self.restore(s);
                self.end_list_step();
                false
            }
        }
    }

    /// alt 推进（原 fail_alt 的有下一 alt 分支）。
    fn advance_alt(&mut self) {
        let s = self.stack.last().unwrap().save.clone();
        self.restore(s);
        // PLAN-928（T-09）：失败 alt 的部分子女必须随回退丢弃——否则同首
        // token 备选重消费后叶重复（无损重建破坏；collections 的 enum-arm
        // plain 臂与 postfix `.mut`/`.move` 备选实测暴露）。光标 restore 与
        // 子女清空合起来才是完整的有序选择回退语义。
        self.stack.last_mut().unwrap().children.clear();
        let now = self.save();
        let f = self.stack.last_mut().unwrap();
        f.alt += 1;
        f.step = 0;
        // consumed_any 不重置：恢复触发语义 = 本规则任一次尝试曾消费（部分匹配）。
        f.save = now;
    }

    /// 帧失败：恢复 / 迭代上抛（一次一层，禁止递归级联——V-12 深嵌套失败
    /// 路径同样不允许原生深递归）。
    /// PLAN-979：构造级诊断候选——规则带 `expect` 标签且失败发生在已开始的
    /// 构造内时，记录"当前 token 处的意外输入"（原 span；EOF 用零宽尾位）。
    /// 只有整次解析失败时才并入 tree.diags（合法回溯不留假诊断）。
    fn record_expect_hint(&mut self) {
        // "构造已开始" = 该帧入口之后已消费过 token（含子规则消费——子规则成功
        // 消费不会回填父帧的 consumed_any，故比较入口游标）。
        let (rule, started, alt, step) = match self.stack.last() {
            Some(f) if !f.is_pratt() => (f.rule, self.i > f.save.i, f.alt, f.step),
            _ => return,
        };
        // 若失败发生在该规则的**首个 CtxName 槽位**上，槽位 hint 更精确——
        // 不重复报构造级消息（避免同一 token 上两条竞争诊断抢位）。
        if step == 0 {
            if let Some(first) = self.p.rules[rule as usize]
                .alts
                .get(alt)
                .and_then(|a| a.steps.first())
            {
                if matches!(first.atom, Atom::CtxName(_)) && !started {
                    return;
                }
            }
        }
        let started = started
            || self
                .stack
                .iter()
                .any(|f| !f.is_pratt() && self.i > f.save.i);
        if !started {
            return;
        }
        // "零项列表后的定界符失败"是项自身失败的产物（列表回滚到项起点）：
        // 真正的原因在更深层的项 hint 里，这里不重复报。
        if step > 0 {
            if let Some(steps) = self.p.rules[rule as usize].alts.get(alt).map(|a| &a.steps) {
                if matches!(steps[step].atom, Atom::Tok(_) | Atom::TokAdjacent(_))
                    && matches!(
                        steps[step - 1].repeat,
                        Repeat::ListPlain | Repeat::ListNewline
                    )
                    && !self.stack.last().map(|f| f.list_started).unwrap_or(false)
                {
                    return;
                }
            }
        }
        let Some(label) = self.p.rule_expect(rule).map(|s| s.to_string()) else {
            return;
        };
        let (start, end) = match self.peek() {
            Some(pk) => (pk.start, pk.end),
            None => {
                let end = self.toks.last().map(|t| t.end).unwrap_or(0);
                (end, end)
            }
        };
        self.hint(SynDiag {
            message: format!("unexpected token in {label}"),
            start,
            end,
        });
    }

    fn handle_frame_failure(&mut self) {
        self.record_expect_hint();
        loop {
            let (rule, frame_save, consumed, recover, field, pushed_active, _is_pratt) = {
                let f = self.stack.last().unwrap();
                (
                    f.rule,
                    f.frame_save.clone(),
                    f.consumed_any,
                    if f.is_pratt() {
                        false
                    } else {
                        self.p.rules[f.rule as usize].recover
                    },
                    f.pratt_field,
                    f.pushed_active,
                    f.is_pratt(),
                )
            };
            let recover_base = frame_save.clone();
            self.restore(frame_save);
            if recover && consumed {
                // 覆盖语义：restore 把光标放回规则入口，恢复循环从入口**重新消费**
                // 到停点。帧入口光标已越过 leading trivia（List peek 预跳）——从旧流
                // 回扫重建其叶子；mid trivia 由循环内 peek/consume 自然重建
                // （restore 只能截断 pending 长度、不能还原内容，禁止依赖过期缓冲）。
                self.pending.clear();
                let mut err_leaves: Vec<(u32, u32)> = Vec::new();
                {
                    let mut t = recover_base.i;
                    let mut lead: Vec<usize> = Vec::new();
                    while t > 0 {
                        let prev = &self.toks[t - 1];
                        let is_triv = prev.token != u32::MAX
                            && self
                                .trivia_tok
                                .get(prev.token as usize)
                                .copied()
                                .unwrap_or(false);
                        if is_triv {
                            lead.push(t - 1);
                            t -= 1;
                        } else {
                            break;
                        }
                    }
                    lead.reverse();
                    for ti in lead {
                        let tok = self.toks[ti];
                        err_leaves.push((self.alloc_leaf(&tok, FLAG_TRIVIA), NO_FIELD));
                    }
                }
                let mut loop_ate_token = 0usize;
                loop {
                    let pk = match self.peek() {
                        Some(pk) => pk,
                        None => break,
                    };
                    if self.p.recovery.sync.contains(&pk.token) {
                        break;
                    }
                    // first(rule) 停点必须在恢复循环内消费 ≥1 个 token（前导 trivia
                    // flush 不算）：失败的声明首 token 往往就是规则起始符。
                    if loop_ate_token > 0 && self.first.starts(rule, pk.token) {
                        break;
                    }
                    let before = self.stack.last().unwrap().children.len();
                    if self.consume().is_err() {
                        break;
                    }
                    let appended: Vec<(u32, u32)> = self
                        .stack
                        .last_mut()
                        .unwrap()
                        .children
                        .drain(before..)
                        .collect();
                    loop_ate_token += 1;
                    err_leaves.extend(appended);
                }
                let (start_abs, end_abs) = if err_leaves.is_empty() {
                    let p = self.peek().map(|t| t.start).unwrap_or(0);
                    (p, p)
                } else {
                    let l = err_leaves[0].0;
                    let s = self.m_node(l).start as u64;
                    let last = *err_leaves.last().unwrap();
                    let nd = *self.m_node(last.0);
                    (s, nd.start as u64 + nd.len as u64)
                };
                let missing = {
                    let m = CstNode {
                        kind: KIND_MISSING,
                        start: start_abs as u32,
                        len: 0,
                        first_child: 0,
                        child_count: 0,
                        expected: self.p.rule_kind(rule),
                        flags: FLAG_MISSING,
                        decl: 0,
                    };
                    self.open.nodes.push(m);
                    self.open_base + (self.open.nodes.len() - 1) as u32
                };
                let mut kids = vec![(missing, NO_FIELD)];
                kids.extend(err_leaves);
                let node = self.alloc_node(self.p.rule_kind(rule), kids, None, true);
                self.diag(
                    format!("recovered at malformed `{}`", self.p.rule_name(rule)),
                    start_abs,
                    end_abs,
                );
                self.complete_frame_success(node, field);
                return;
            }
            // PLAN-1060：记录彻底失败（无恢复节点、无诊断）。左递归哨兵
            // (pushed_active=false) 与 cut 冻结提交不记录——它们不是该
            // (rule, i) 的真值。恢复分支此前已 return，不会到这里。
            if pushed_active && !(self.cut_depth > 0 && self.stack.len() <= self.cut_depth) {
                // 有界记忆：超上限即清空（清空只损失加速，不影响判定）。
                if self.fail_memo.len() >= 1_000_000 {
                    self.fail_memo.clear();
                }
                self.fail_memo.insert(
                    (rule, self.i as u32, self.same_line_pending, self.bracket),
                    consumed,
                );
            }
            if pushed_active {
                self.active_rules.pop();
            }
            self.stack.pop();
            match self.stack.last_mut() {
                None => {
                    self.root_failure_wrap();
                    return;
                }
                Some(_) => {
                    if self.dispatch_child_failure(consumed) {
                        continue; // 父帧也失败 → 迭代上抛
                    }
                    return;
                }
            }
        }
    }

    fn handle_frame_success(&mut self) {
        let (rule, children, field, node_start, is_decl, cut_here) = {
            let f = self.stack.last_mut().unwrap();
            (
                f.rule,
                std::mem::take(&mut f.children),
                f.pratt_field,
                f.node_start,
                f.is_decl_frame,
                f.cut_here,
            )
        };
        if cut_here {
            // cut 帧自身成功：提交域结束，深度清零（后续构造恢复正常回退）。
            self.cut_depth = 0;
        }
        let kind = self.p.rule_kind(rule);
        let node = self.alloc_node(kind, children, None, false);
        if is_decl {
            // 声明边界成功：提交域止于本声明。
            self.cut_depth = 0;
            // 声明单元登记：相对化 [node_start..]（开放块局部区间——封块只在
            // 声明边界，声明子树必在同一块内），写块内声明序号。
            // origin 取 cover_from（**含前导 trivia**——语义 span 已排除
            // trivia，用节点自身 start 会把前导 trivia 截断错位）。
            let origin = self.stack.last().unwrap().cover_from;
            for n in &mut self.open.nodes[node_start..] {
                if n.start as u64 >= origin {
                    n.start = (n.start as u64 - origin) as u32;
                } else {
                    n.start = 0;
                }
            }
            let ordinal = self.open.decls.len() as u32 + 1;
            for n in &mut self.open.nodes[node_start..] {
                n.decl = ordinal;
            }
            self.open.decls.push(self.decls.len() as u32);
            // 声明节点保留语义相对 span（首个非 trivia 孩子 .. 尾）：
            // abs = origin + start = 语义 token 起点（如 `fn`），与 ac-core 对齐。
            self.decls.push(DeclUnit {
                origin,
                node,
                node_lo: self.open_base + node_start as u32,
            });
            // 封块阈值（仅声明边界；下一声明起换新块——增量编辑按块共享）。
            if self.open.nodes.len() >= CST_BLOCK_NODES {
                self.seal_open();
            }
        } else if rule != self.p.start
            && self.p.rules[rule as usize].reuse
            && node >= self.open_base
            && self.bracket == self.stack.last().unwrap().frame_save.bracket
        {
            let local_root = (node - self.open_base) as usize;
            let mut has_err = false;
            let mut chk = vec![local_root];
            while let Some(li) = chk.pop() {
                let nd = &self.open.nodes[li];
                if nd.flags & (FLAG_ERROR | FLAG_MISSING) != 0 {
                    has_err = true;
                    break;
                }
                let fc = nd.first_child as usize;
                let cc = nd.child_count as usize;
                for k in 0..cc {
                    chk.push(self.open.edges[fc + k] as usize);
                }
            }
            if !has_err {
                let origin = self.stack.last().unwrap().cover_from;
                self.reuse_units.push(crate::cst::ReuseUnit { rule, origin, node });
                self.reparsed_reuse_units += 1;
            }
        }
        self.complete_frame_success(node, field);
    }

    fn complete_frame_success(&mut self, node: u32, field: u32) {
        let pushed_active = self.stack.last().unwrap().pushed_active;
        let was_decl = self.stack.last().unwrap().is_decl_frame;
        let _ = was_decl;
        if pushed_active {
            self.active_rules.pop();
        }
        self.stack.pop();
        match self.stack.last_mut() {
            Some(parent) => {
                parent.children.push((node, field));
                let w = parent.wait;
                parent.wait = Wait::None;
                match w {
                    Wait::None | Wait::OnceStep | Wait::Optional => {
                        self.stack.last_mut().unwrap().step += 1;
                    }
                    Wait::RepItem { .. } => {
                        let f = self.stack.last_mut().unwrap();
                        let mark = f.rep_save.clone();
                        let no_progress = mark.map(|m| m.i == self.i).unwrap_or(true);
                        if no_progress {
                            f.step += 1;
                        } else {
                            f.list_started = true;
                        }
                    }
                }
            }
            None => {
                self.root_node = Some(node);
            }
        }
    }

    fn root_failure_wrap(&mut self) {
        let mut children: Vec<(u32, u32)> = Vec::new();
        let pending: Vec<u32> = self.pending.drain(..).collect();
        for ti in pending {
            let tok = self.toks[ti as usize];
            let n = self.alloc_leaf(&tok, FLAG_TRIVIA);
            children.push((n, NO_FIELD));
        }
        while self.i < self.toks.len() {
            let t = self.toks[self.i];
            let is_trivia = t.token != u32::MAX
                && self
                    .trivia_tok
                    .get(t.token as usize)
                    .copied()
                    .unwrap_or(false);
            let n = self.alloc_leaf(&t, if is_trivia { FLAG_TRIVIA } else { 0 });
            children.push((n, NO_FIELD));
            self.i += 1;
        }
        let end = self.toks.last().map(|t| t.end).unwrap_or(0);
        let root = self.alloc_node(self.p.rule_kind(self.p.start), children, None, true);
        self.diag("root parse failed; partial error tree".into(), 0, end);
        self.stack.clear();
        self.root_node = Some(root);
    }

    // ---- Pratt ----

    fn step_pratt(&mut self) -> Result<(), RtError> {
        let table_id = match &self.stack.last().unwrap().kind {
            FrameKind::Pratt { table } => *table,
            _ => unreachable!(),
        };
        let stage_taken;
        {
            let f = self.stack.last().unwrap();
            stage_taken = match &f.pratt_stage {
                PrattStage::WantPrimary { anchor } => PrattStage::WantPrimary { anchor: *anchor },
                PrattStage::WantOp => PrattStage::WantOp,
                PrattStage::WantArgs { callee, open_leaf } => PrattStage::WantArgs {
                    callee: *callee,
                    open_leaf: *open_leaf,
                },
                PrattStage::WantClose { callee, open_leaf } => PrattStage::WantClose {
                    callee: *callee,
                    open_leaf: *open_leaf,
                },
                PrattStage::Done { node } => PrattStage::Done { node: *node },
            };
        }
        let table = &self.p.pratt[table_id as usize];
        match stage_taken {
            PrattStage::WantPrimary { anchor } => {
                self.expr_anchor = if self.bracket == 0 && self.p.newline.significant {
                    anchor
                } else {
                    None
                };
                {
                    let f = self.stack.last_mut().unwrap();
                    f.wait = Wait::OnceStep;
                    f.pratt_stage = PrattStage::WantOp;
                    f.pratt_tail_done = false;
                }
                let prim = table.primary;
                self.push_rule(prim, NO_FIELD, false);
                Ok(())
            }
            PrattStage::WantOp => {
                // postfix-tail 交付拦截：包装栈顶操作数（调用收尾后的 `.name`
                // 续读，如 `f().len()`）。零步交付 → 操作数原样弹回并标记
                // 本操作数 tail 已耗尽（防 `f()\n.len()` 的重入循环）。
                if self.stack.last().unwrap().pratt_tail_wait {
                    let kids = {
                        let f = self.stack.last_mut().unwrap();
                        f.pratt_tail_wait = false;
                        std::mem::take(&mut f.children)
                    };
                    let operand = self.stack.last_mut().unwrap().pratt_vals.pop();
                    match (kids.first().copied(), operand) {
                        (Some((tail, _)), Some(op)) => {
                            let has_steps = self.m_node(tail).child_count > 0;
                            if has_steps {
                                let node = self.alloc_node(
                                    KIND_POSTFIX,
                                    vec![(op, NO_FIELD), (tail, NO_FIELD)],
                                    None,
                                    false,
                                );
                                self.stack.last_mut().unwrap().pratt_vals.push(node);
                            } else {
                                let f = self.stack.last_mut().unwrap();
                                f.pratt_vals.push(op);
                                f.pratt_tail_done = true;
                            }
                        }
                        (_, Some(op)) => {
                            self.stack.last_mut().unwrap().pratt_vals.push(op);
                            self.stack.last_mut().unwrap().pratt_tail_done = true;
                        }
                        _ => {}
                    }
                }
                // bootstrap：primary 交付的孩子 → vals（无条件搬移：
                // 每次 WantOp 进入时 children 应为空，滞留即丢失操作数）。
                {
                    let f = self.stack.last_mut().unwrap();
                    let kids = std::mem::take(&mut f.children);
                    for (n, _) in kids {
                        f.pratt_vals.push(n);
                    }
                }
                let pk = match self.peek() {
                    Some(pk) => pk,
                    None => {
                        self.finish_pratt();
                        return Ok(());
                    }
                };
                // 调用后缀。
                if let Some(cp) = &table.call_paren {
                    if pk.token == cp.open {
                        let ok_line =
                            !cp.callee_same_line || self.bracket > 0 || pk.line == self.last_line;
                        if ok_line {
                            let callee = match self.stack.last().unwrap().pratt_vals.last().copied()
                            {
                                Some(c) => c,
                                None => {
                                    self.fail_pratt();
                                    return Ok(());
                                }
                            };
                            if self.consume().is_err() {
                                self.fail_pratt();
                                return Ok(());
                            }
                            let (open_leaf, open_trivia) = {
                                let f = self.stack.last_mut().unwrap();
                                let mut taken = std::mem::take(&mut f.children);
                                let (l, _) = taken.pop().expect("consume pushed open leaf");
                                let triv: Vec<u32> = taken.into_iter().map(|(n, _)| n).collect();
                                (l, triv)
                            };
                            let f_open_trivia = open_trivia;
                            if let Some(args_rule) = table.call_args {
                                let f = self.stack.last_mut().unwrap();
                                f.pratt_stage = PrattStage::WantArgs { callee, open_leaf };
                                f.pratt_extra = f_open_trivia;
                                f.wait = Wait::OnceStep;
                                self.push_rule(args_rule, NO_FIELD, false);
                            } else {
                                let f = self.stack.last_mut().unwrap();
                                f.pratt_stage = PrattStage::WantClose { callee, open_leaf };
                                f.pratt_extra = f_open_trivia;
                            }
                            return Ok(());
                        }
                        // callee 不同行：表达式结束（不取调用后缀）。
                        self.finish_pratt();
                        return Ok(());
                    }
                }
                // postfix 续读：操作数（含调用收尾）之后仍可消费点后缀步
                //（`f().len()`——primary 的 postfix-expr 只覆盖 atom 起始链）。
                // 新操作数到达时清除耗尽标记（WantPrimary/close_call 各自清）。
                if let Some(tail_rule) = table.postfix_tail {
                    if !self.stack.last().unwrap().pratt_tail_done
                        && self.first.starts(tail_rule, pk.token)
                    {
                        let f = self.stack.last_mut().unwrap();
                        f.pratt_tail_wait = true;
                        f.wait = Wait::OnceStep;
                        self.push_rule(tail_rule, NO_FIELD, false);
                        return Ok(());
                    }
                }
                // 运算符。
                let b = if pk.token == u32::MAX {
                    -1
                } else {
                    self.op_binding[pk.token as usize]
                };
                if b < 0 {
                    self.finish_pratt();
                    return Ok(());
                }
                if self.p.newline.significant && self.bracket == 0 && pk.line > self.last_line {
                    // 后行运算符：表达式结束（语句层接管）。
                    self.finish_pratt();
                    return Ok(());
                }
                let op = table.ops.iter().find(|o| o.op == pk.token);
                let assoc = op.map_or(Assoc::Left, |o| o.assoc);
                let anchor_rhs = !op.is_some_and(|o| o.rhs_newline);
                loop {
                    let top = self
                        .stack
                        .last()
                        .unwrap()
                        .pratt_ops
                        .last()
                        .map(|(tb, ta, _, _, _)| (*tb, *ta));
                    match top {
                        Some((tb, tassoc)) => {
                            let reduce = match tassoc {
                                Assoc::Left => tb as i8 >= b,
                                Assoc::Right => tb as i8 > b,
                            };
                            if reduce {
                                self.reduce_one();
                            } else {
                                break;
                            }
                        }
                        None => break,
                    }
                }
                let op_tok = pk.token;
                if self.consume().is_err() {
                    self.fail_pratt();
                    return Ok(());
                }
                // 取走全部孩子：最后一个 = 运算符叶；其余 = 前导 trivia 叶
                // （必须进入归约节点，否则丢字节破坏无损）。
                let (op_leaf, trivia) = {
                    let f = self.stack.last_mut().unwrap();
                    let mut taken = std::mem::take(&mut f.children);
                    let (l, _) = taken.pop().expect("consume pushed op leaf");
                    let triv: Vec<u32> = taken.into_iter().map(|(n, _)| n).collect();
                    (l, triv)
                };
                let f = self.stack.last_mut().unwrap();
                f.pratt_ops.push((b as u8, assoc, op_leaf, op_tok, trivia));
                f.pratt_stage = PrattStage::WantPrimary {
                    anchor: anchor_rhs.then_some(self.last_line),
                };
                Ok(())
            }
            PrattStage::WantArgs { callee, open_leaf } => {
                let args_node = self.stack.last().unwrap().children.last().map(|(n, _)| *n);
                self.close_call(callee, open_leaf, args_node);
                Ok(())
            }
            PrattStage::WantClose { callee, open_leaf } => {
                self.close_call(callee, open_leaf, None);
                Ok(())
            }
            PrattStage::Done { node } => {
                let field = self.stack.last().unwrap().pratt_field;
                self.complete_frame_success(node, field);
                Ok(())
            }
        }
    }

    fn close_call(&mut self, callee: u32, open_leaf: u32, args_node: Option<u32>) {
        let close_ok = self
            .p
            .pratt
            .iter()
            .find_map(|t| t.call_paren.as_ref().map(|cp| cp))
            .and_then(|cp| self.peek().map(|pk| pk.token == cp.close));
        if close_ok != Some(true) {
            self.fail_pratt();
            return;
        }
        if self.consume().is_err() {
            self.fail_pratt();
            return;
        }
        // close 前导 trivia（args 末到 `)` 之间）+ open 前导 trivia 一并入树。
        // taken 里可能仍含 args 交付节点（kids 已按 args_node 参数拼装）——
        // 过滤首个重复引用，否则 args 子树在孩子里出现两次（字节重叠）。
        let (close_trivia, close_leaf) = {
            let f = self.stack.last_mut().unwrap();
            let mut taken = std::mem::take(&mut f.children);
            let (l, _) = taken.pop().expect("consume pushed close leaf");
            let mut rest: Vec<u32> = taken.into_iter().map(|(n, _)| n).collect();
            if let Some(a) = args_node {
                if let Some(pos) = rest.iter().position(|&n| n == a) {
                    rest.remove(pos);
                }
            }
            (rest, l)
        };
        let open_trivia = std::mem::take(&mut self.stack.last_mut().unwrap().pratt_extra);
        let mut kids = vec![(callee, NO_FIELD)];
        for t in open_trivia {
            kids.push((t, NO_FIELD));
        }
        kids.push((open_leaf, NO_FIELD));
        if let Some(a) = args_node {
            kids.push((a, NO_FIELD));
        }
        for t in close_trivia {
            kids.push((t, NO_FIELD));
        }
        kids.push((close_leaf, NO_FIELD));
        let node = self.alloc_node(KIND_CALL, kids, None, false);
        self.stack.last_mut().unwrap().pratt_tail_done = false;
        let f = self.stack.last_mut().unwrap();
        // 调用是**后缀**：仅弹出栈顶操作数（callee）替换为 call 节点；
        // clear 全部会丢掉已归约的 lhs（d07：`ac_start() + sf_ac_start()`）。
        f.pratt_vals.pop();
        f.pratt_vals.push(node);
        f.children.clear();
        f.pratt_stage = PrattStage::WantOp;
    }

    fn reduce_one(&mut self) {
        // 先弹 op——调用方 reduce 循环以 ops 递减为前进不变式；operand 不足
        // （非法中间态防御）以 missing 补位，绝不静默返回造成循环停滞。
        let popped = {
            let f = self.stack.last_mut().unwrap();
            let Some(op) = f.pratt_ops.pop() else { return };
            let rhs = f.pratt_vals.pop();
            let lhs = f.pratt_vals.pop();
            (op, lhs, rhs)
        };
        let ((_, _, op_leaf, op_tok, op_trivia), lhs, rhs) = popped;
        // missing 补位**惰性**分配：预分配会在正常归约中留下孤儿 MISSING 节点，
        // 污染 has_error_nodes（strict 投影误拒）。
        let (lhs, rhs) = match (lhs, rhs) {
            (Some(l), Some(r)) => (l, r),
            (l, r) => {
                let op_start = self.m_node(op_leaf).start;
                let m = CstNode {
                    kind: KIND_MISSING,
                    start: op_start,
                    len: 0,
                    first_child: 0,
                    child_count: 0,
                    expected: TOKEN_KIND_BASE + op_tok,
                    flags: FLAG_MISSING,
                    decl: 0,
                };
                self.open.nodes.push(m);
                let mid = self.open_base + (self.open.nodes.len() - 1) as u32;
                (l.unwrap_or(mid), r.unwrap_or(mid))
            }
        };
        let mut kids = vec![(lhs, NO_FIELD)];
        for t in op_trivia {
            kids.push((t, NO_FIELD));
        }
        kids.push((op_leaf, NO_FIELD));
        kids.push((rhs, NO_FIELD));
        let node = self.alloc_node(TOKEN_KIND_BASE + op_tok, kids, None, false);
        self.stack.last_mut().unwrap().pratt_vals.push(node);
    }

    fn finish_pratt(&mut self) {
        loop {
            let f = self.stack.last().unwrap();
            if f.pratt_ops.is_empty() || f.pratt_vals.len() < 2 {
                break;
            }
            self.reduce_one();
        }
        let node = match self.stack.last().unwrap().pratt_vals.last().copied() {
            Some(n) => n,
            None => {
                self.fail_pratt();
                return;
            }
        };
        self.stack.last_mut().unwrap().pratt_stage = PrattStage::Done { node };
    }

    /// pratt 帧失败：恢复光标、pop、并入统一迭代 unwind。
    fn fail_pratt(&mut self) {
        let frame_save = self.stack.last().unwrap().frame_save.clone();
        self.restore(frame_save);
        self.stack.pop();
        loop {
            match self.stack.last_mut() {
                None => {
                    self.root_failure_wrap();
                    return;
                }
                Some(_) => {
                    if self.dispatch_child_failure(true) {
                        // 父帧也失败：pop 它并继续（与 handle_frame_failure 同一纪律）。
                        let pushed_active = self.stack.last().unwrap().pushed_active;
                        let fs = self.stack.last().unwrap().frame_save.clone();
                        self.restore(fs);
                        if pushed_active {
                            self.active_rules.pop();
                        }
                        self.stack.pop();
                        continue;
                    }
                    return;
                }
            }
        }
    }

    fn finish(&mut self) -> CstTree {
        if self.root_node.is_none() {
            self.root_failure_wrap();
        }
        let root = self.root_node.unwrap();
        // 防御：根完成后仍有未消费 token（不应发生）→ 附加 error 叶（根目录）。
        let mut tail_edges: Vec<(u32, u32)> = Vec::new();
        let pending_tail: Vec<u32> = self.pending.drain(..).collect();
        for ti in pending_tail {
            let t = self.toks[ti as usize];
            let n = self.alloc_leaf(&t, FLAG_TRIVIA);
            tail_edges.push((n, NO_FIELD));
        }
        if self.i < self.toks.len() {
            let mut tail_error = false;
            for k in self.i..self.toks.len() {
                let t = self.toks[k];
                // 尾随未解析 token：非 trivia 标 ERROR 叶（裸叶会被投影当干净
                // 内容静默丢弃——edge#15 差分：旧 parser 在其上报告期望错误）；
                // trivia 保持 trivia 标志（无损且不进期望游走叶列）。
                let is_trivia = t.token != u32::MAX
                    && self
                        .trivia_tok
                        .get(t.token as usize)
                        .copied()
                        .unwrap_or(false);
                if !is_trivia {
                    tail_error = true;
                }
                let n = self.alloc_leaf(&t, if is_trivia { FLAG_TRIVIA } else { FLAG_ERROR });
                tail_edges.push((n, NO_FIELD));
            }
            if tail_error {
                self.diag("trailing unparsed tokens".into(), 0, 0);
            }
            // PLAN-979：本次解析失败时，把槽位拼写拒绝的真实事实（原 span）
            // 并入诊断；成功解析（合法回溯）不留假诊断。
            let failed = tail_error || !self.diags.is_empty();
            if failed {
                // 深度优先（最内层构造最精确）；同深度时构造级先于槽位级，
                // 再按位置序。只有整次解析失败才进入 tree.diags。
                let mut hints: Vec<(usize, SynDiag)> = self.hints.drain(..).collect();
                // 深度降序（最内层构造最精确）；同深度保持记录序（槽位步先于
                // 该规则的构造级失败——槽位消息更具体）。sort_by 是稳定排序。
                hints.sort_by(|a, b| b.0.cmp(&a.0));
                for (_, h) in hints {
                    if !self
                        .diags
                        .iter()
                        .any(|d| d.start == h.start && d.end == h.end && d.message == h.message)
                    {
                        self.diags.push(h);
                    }
                }
            }
            self.i = self.toks.len();
        }
        let total_len = self.toks.last().map(|t| t.end).unwrap_or(0);
        // 根节点归一化（根必在当前开放块——它是最后分配的节点）：局部边
        // （单块小树场景）合并进树级目录，节点块内置零——与持久化 manifest
        // 的 root_edges 目录同构。
        let root_local = (root - self.open_base) as usize;
        debug_assert!(
            root_local < self.open.nodes.len(),
            "root must live in the open block"
        );
        let root_local = root_local.min(self.open.nodes.len().saturating_sub(1));
        let (mut root_edges, root_decl_zero) = {
            let nd = &mut self.open.nodes[root_local];
            let mut edges = Vec::with_capacity(
                nd.child_count as usize + self.pending_root_edges.len() + tail_edges.len(),
            );
            for k in 0..nd.child_count as usize {
                let c = self.open_base + self.open.edges[nd.first_child as usize + k];
                let f = self.open.fields[nd.first_child as usize + k];
                edges.push((c, f));
            }
            nd.first_child = 0;
            nd.child_count = 0;
            (edges, nd)
        };
        let _ = root_decl_zero;
        root_edges.append(&mut self.pending_root_edges);
        root_edges.append(&mut tail_edges);
        self.open.nodes[root_local].decl = 0;
        // 封最后一块并组装树。
        self.seal_open();
        CstTree {
            blocks: std::mem::take(&mut self.blocks),
            bases: std::mem::take(&mut self.bases),
            root,
            root_edges,
            decls: std::mem::take(&mut self.decls),
            block_decl: std::mem::take(&mut self.block_decl),
            reuse_units: std::mem::take(&mut self.reuse_units),
            reparsed_reuse_units: self.reparsed_reuse_units,
            diags: std::mem::take(&mut self.diags),
            total_len,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lexer::CompiledScanner;
    use crate::snapshot::{PageStore, Snapshot};
    use crate::testkit::mini_program;
    use std::rc::Rc;

    fn parse_mini(text: &str) -> (ParseOutput, Snapshot) {
        let p = mini_program();
        let cs = CompiledScanner::compile(&p).unwrap();
        let snap = Snapshot::from_text(&Rc::new(PageStore::new()), text);
        let out = parse_snapshot(&p, &cs, &snap, &Budget::default()).unwrap();
        (out, snap)
    }

    #[test]
    fn parse_mini_valid_two_decls() {
        let (out, snap) = parse_mini("api add(a: i32, b: i32) -> i32; note \"hi\";");
        assert!(out.tree.diags.is_empty(), "{:?}", out.tree.diags);
        assert_eq!(out.tree.decls.len(), 2);
        out.tree.assert_lossless(&snap).unwrap();
    }

    #[test]
    fn parse_mini_bad_decl_recovers_and_next_decl_parses() {
        let text = "api broken( -> i32;\napi ok(x: i32) -> i32;";
        let (out, snap) = parse_mini(text);
        assert!(!out.tree.diags.is_empty());
        assert_eq!(
            out.tree.decls.len(),
            2,
            "second valid decl must still parse"
        );
        out.tree.assert_lossless(&snap).unwrap();
    }

    #[test]
    fn parse_mini_garbage_between_decls_keeps_following_decls() {
        let text = "api a(x: i32) -> i32; $$$$ api b(y: i32) -> i32;";
        let (out, snap) = parse_mini(text);
        assert!(!out.tree.diags.is_empty());
        assert_eq!(out.tree.decls.len(), 2);
        out.tree.assert_lossless(&snap).unwrap();
    }

    #[test]
    fn parse_mini_empty_and_trivia_only() {
        let (out, snap) = parse_mini("// only a comment\n");
        assert_eq!(out.tree.decls.len(), 0);
        out.tree.assert_lossless(&snap).unwrap();
    }

    #[test]
    fn parse_deep_chain_no_stack_overflow() {
        // 8000 层嵌套括号表达式（平链+嵌套代表负载；≥4096 见 depth_ 档）。
        let mut text = String::from("api t(a: i32) -> i32;");
        let n = 8000;
        text.push_str(&format!("{}1{}", "(".repeat(n), ")".repeat(n)));
        let (out, snap) = parse_mini(&text);
        out.tree.assert_lossless(&snap).unwrap();
    }

    /// PLAN-1029 ADM-02：引用命名空间准入——坏 primary 不再 panic 而是
    /// 具名 InvalidProgram；合法邻例（base Tok(0)/expr Pratt(0)，primary=0、
    /// start=1）真实解析成功；call_args/postfix_tail 按 **RuleId** 命名空间
    /// 双向核（R-1029-01）；其余 TokenId/field/mode 命名空间逐项拒绝；
    /// 合法递归 grammar 不被误拒。
    #[test]
    fn audit1029_adm_02_reference_namespaces_admitted_before_trust() {
        use crate::program::{
            Atom, NewlinePolicy, PrattOp, PrattSpec, RecoverySpec, RuleSpec, Step,
        };

        fn step(atom: Atom) -> Step {
            Step {
                atom,
                field: None,
                repeat: crate::program::Repeat::Once,
                same_line: false,
                cut: false,
            }
        }
        fn rule(name: &str, steps: Vec<Step>) -> RuleSpec {
            RuleSpec {
                name: name.into(),
                alts: vec![crate::program::Alt { steps }],
                recover: false,
                reuse: false,
            }
        }
        fn pratt(primary: u32) -> PrattSpec {
            PrattSpec {
                primary,
                ops: Vec::new(),
                group_open: None,
                group_close: None,
                call_paren: None,
                call_args: None,
                postfix_tail: None,
            }
        }
        fn prog(
            n_tok: usize,
            rules: Vec<RuleSpec>,
            pratt: Vec<PrattSpec>,
            start: u32,
        ) -> GrammarProgram {
            let n_rule = rules.len();
            GrammarProgram {
                name: "adm1029".into(),
                revision: 0,
                schema_version: 1,
                scanner: crate::program::ScannerProgram {
                    mode_names: vec!["m".into()],
                    rules: Vec::new(),
                },
                tokens: (0..n_tok)
                    .map(|i| crate::program::TokenSpec {
                        name: format!("t{i}"),
                    })
                    .collect(),
                rule_expects: vec![None; n_rule],
                rules,
                pratt,
                field_names: Vec::new(),
                ctx_names: Vec::new(),
                start,
                newline: NewlinePolicy {
                    significant: false,
                    stmt_end: Vec::new(),
                    sep_consume: Vec::new(),
                },
                recovery: RecoverySpec { sync: Vec::new() },
                outline: None,
                indent: None,
                identity: crate::identity::PackageIdentity {
                    name: String::new(),
                    grammar_id: crate::identity::GrammarId(String::new()),
                },
            }
        }

        // 单 rule + 坏 primary=1（修前 first[1] 越界 panic；修后具名拒绝）。
        let bad_primary = prog(
            1,
            vec![rule("expr", vec![step(Atom::Pratt(0))])],
            vec![pratt(1)],
            0,
        );
        match FirstSets::compute(&bad_primary) {
            Err(RtError::InvalidProgram(m)) => assert!(
                m.contains("pratt primary"),
                "bad primary must be named: {m}"
            ),
            other => panic!(
                "bad primary must be rejected, not panicked: {:?}",
                other.map_err(|e| e.to_string()).map(|_| "Ok(FirstSets)")
            ),
        }

        // 合法邻例：base=Tok(0)、expr=Pratt(0)、primary=base(0)、start=expr(1)
        // ——对单个 token0 真实解析成功（恢复 parse 入口，不只 FirstSets）。
        let legal = prog(
            1,
            vec![
                rule("base", vec![step(Atom::Tok(0))]),
                rule("expr", vec![step(Atom::Pratt(0))]),
            ],
            vec![pratt(0)],
            1,
        );
        let first = FirstSets::compute(&legal).expect("legal two-rule program");
        assert!(first.starts(1, 0), "expr starts with token 0");
        let out = parse_tokens(
            &legal,
            vec![crate::lexer::Token {
                token: 0,
                start: 0,
                end: 1,
                line: 1,
                error: false,
            }],
            Vec::new(),
            &Budget::default(),
        )
        .expect("legal neighbor must parse a single token");
        assert_eq!(out.tokens.len(), 1);
        // 只改 primary=2（越 rule 表）→ 受控拒绝、合法邻例语义不变。
        let mut bad2 = legal.clone();
        bad2.pratt[0].primary = 2;
        match FirstSets::compute(&bad2) {
            Err(RtError::InvalidProgram(m)) => assert!(m.contains("pratt primary"), "{m}"),
            other => panic!(
                "primary=2 out of 2 rules must be rejected: {:?}",
                other.map_err(|e| e.to_string()).map(|_| "Ok(FirstSets)")
            ),
        }

        // R-1029-01 双向：call_args/postfix_tail 是 RuleId 命名空间。
        let mut tokens2_rules5 = prog(2, vec![rule("r", vec![]); 5], Vec::new(), 0);
        tokens2_rules5.pratt = {
            let mut t = pratt(0);
            t.call_args = Some(4); // 4 < 5 rules、但 > 2 tokens——必须通过
            t.postfix_tail = Some(3); // 3 < 5 rules、但 > 2 tokens——必须通过
            vec![t]
        };
        assert!(
            FirstSets::compute(&tokens2_rules5).is_ok(),
            "call_args=4/postfix_tail=3 with 2 tokens / 5 rules are legal RuleIds"
        );
        let mut tokens5_rules2 = prog(5, vec![rule("r", vec![]); 2], Vec::new(), 0);
        tokens5_rules2.pratt = {
            let mut t = pratt(0);
            t.call_args = Some(4); // 4 < 5 tokens 但 ≥ 2 rules——必须拒绝
            vec![t]
        };
        match FirstSets::compute(&tokens5_rules2) {
            Err(RtError::InvalidProgram(m)) => assert!(m.contains("call_args"), "{m}"),
            other => panic!(
                "call_args=4 with only 2 rules must be rejected: {:?}",
                other.map_err(|e| e.to_string()).map(|_| "Ok(FirstSets)")
            ),
        }
        let mut tokens5_rules2b = prog(5, vec![rule("r", vec![]); 2], Vec::new(), 0);
        tokens5_rules2b.pratt = {
            let mut t = pratt(0);
            t.postfix_tail = Some(4);
            vec![t]
        };
        match FirstSets::compute(&tokens5_rules2b) {
            Err(RtError::InvalidProgram(m)) => assert!(m.contains("postfix_tail"), "{m}"),
            other => panic!(
                "postfix_tail=4 with only 2 rules must be rejected: {:?}",
                other.map_err(|e| e.to_string()).map(|_| "Ok(FirstSets)")
            ),
        }

        // 其余命名空间逐项：step Tok / step Rule / step field / scanner
        // token+mode / newline / recovery / pratt op / group_open。
        let bad_step_tok = prog(1, vec![rule("r", vec![step(Atom::Tok(5))])], Vec::new(), 0);
        match FirstSets::compute(&bad_step_tok) {
            Err(RtError::InvalidProgram(m)) => assert!(m.contains("unknown token"), "{m}"),
            other => panic!(
                "step token 5 out of 1 must be rejected: {:?}",
                other.map_err(|e| e.to_string()).map(|_| "Ok(FirstSets)")
            ),
        }
        let bad_step_rule = prog(1, vec![rule("r", vec![step(Atom::Rule(3))])], Vec::new(), 0);
        match FirstSets::compute(&bad_step_rule) {
            Err(RtError::InvalidProgram(m)) => assert!(m.contains("unknown rule"), "{m}"),
            other => panic!(
                "step rule 3 out of 1 must be rejected: {:?}",
                other.map_err(|e| e.to_string()).map(|_| "Ok(FirstSets)")
            ),
        }
        let mut bad_field = prog(1, vec![rule("r", vec![])], Vec::new(), 0);
        bad_field.rules[0].alts[0].steps.push(Step {
            field: Some(0),
            ..step(Atom::Tok(0))
        });
        match FirstSets::compute(&bad_field) {
            Err(RtError::InvalidProgram(m)) => assert!(m.contains("field"), "{m}"),
            other => panic!(
                "field 0 with empty field table must be rejected: {:?}",
                other.map_err(|e| e.to_string()).map(|_| "Ok(FirstSets)")
            ),
        }
        let mut bad_scan = prog(1, vec![rule("r", vec![])], Vec::new(), 0);
        bad_scan.scanner.rules = vec![crate::program::ScanRule {
            mode: 0,
            matcher: crate::program::Matcher::Literal("x".into()),
            token: 9,
            trivia: false,
            next_mode: 3,
        }];
        match FirstSets::compute(&bad_scan) {
            Err(RtError::InvalidProgram(m)) => assert!(m.contains("scan rule"), "{m}"),
            other => panic!(
                "scan rule token/mode out of range must be rejected: {:?}",
                other.map_err(|e| e.to_string()).map(|_| "Ok(FirstSets)")
            ),
        }
        let mut bad_newline = prog(1, vec![rule("r", vec![])], Vec::new(), 0);
        bad_newline.newline.stmt_end = vec![9];
        match FirstSets::compute(&bad_newline) {
            Err(RtError::InvalidProgram(m)) => assert!(m.contains("stmt_end"), "{m}"),
            other => panic!(
                "newline token 9 out of 1 must be rejected: {:?}",
                other.map_err(|e| e.to_string()).map(|_| "Ok(FirstSets)")
            ),
        }
        let mut bad_sync = prog(1, vec![rule("r", vec![])], Vec::new(), 0);
        bad_sync.recovery.sync = vec![9];
        match FirstSets::compute(&bad_sync) {
            Err(RtError::InvalidProgram(m)) => assert!(m.contains("sync"), "{m}"),
            other => panic!(
                "recovery token 9 out of 1 must be rejected: {:?}",
                other.map_err(|e| e.to_string()).map(|_| "Ok(FirstSets)")
            ),
        }
        let mut bad_op = prog(1, vec![rule("r", vec![])], vec![pratt(0)], 0);
        bad_op.pratt[0].ops = vec![PrattOp {
            op: 9,
            binding: 1,
            assoc: crate::program::Assoc::Left,
            rhs_newline: false,
        }];
        match FirstSets::compute(&bad_op) {
            Err(RtError::InvalidProgram(m)) => assert!(m.contains("pratt op"), "{m}"),
            other => panic!(
                "pratt op token 9 out of 1 must be rejected: {:?}",
                other.map_err(|e| e.to_string()).map(|_| "Ok(FirstSets)")
            ),
        }
        let mut bad_group = prog(1, vec![rule("r", vec![])], vec![pratt(0)], 0);
        bad_group.pratt[0].group_open = Some(9);
        match FirstSets::compute(&bad_group) {
            Err(RtError::InvalidProgram(m)) => assert!(m.contains("group_open"), "{m}"),
            other => panic!(
                "group_open 9 out of 1 must be rejected: {:?}",
                other.map_err(|e| e.to_string()).map(|_| "Ok(FirstSets)")
            ),
        }

        // 合法递归 grammar 控制：自引用 Rule(0) 不被“禁递归”式修复误拒。
        let recursive = prog(1, vec![rule("r", vec![step(Atom::Rule(0))])], Vec::new(), 0);
        assert!(
            FirstSets::compute(&recursive).is_ok(),
            "legal recursive grammar must pass admission"
        );
    }

    #[test]
    fn d1435_01_first_sets_penetrates_nullable_repeat_prefix() {
        use crate::program::{
            Alt, NewlinePolicy, RecoverySpec, Repeat, RuleSpec, ScanRule, Step,
        };
        let p = GrammarProgram {
            name: "d1435_01_first".into(),
            revision: 1,
            schema_version: 1,
            scanner: ScannerProgram {
                mode_names: vec!["code".into()],
                rules: vec![
                    ScanRule {
                        mode: 0,
                        matcher: Matcher::Charset {
                            first: {
                                let mut cs = CharSet::empty();
                                for &b in b" \t\r\n" {
                                    cs.add(b);
                                }
                                cs
                            },
                            cont: {
                                let mut cs = CharSet::empty();
                                for &b in b" \t\r\n" {
                                    cs.add(b);
                                }
                                cs
                            },
                            min_len: 1,
                        },
                        token: 0,
                        trivia: true,
                        next_mode: 0,
                    },
                    ScanRule {
                        mode: 0,
                        matcher: Matcher::Literal("pub".into()),
                        token: 1,
                        trivia: false,
                        next_mode: 0,
                    },
                    ScanRule {
                        mode: 0,
                        matcher: Matcher::Literal("fn".into()),
                        token: 2,
                        trivia: false,
                        next_mode: 0,
                    },
                    ScanRule {
                        mode: 0,
                        matcher: Matcher::Charset {
                            first: {
                                let mut cs = CharSet::empty();
                                for b in b'a'..=b'z' {
                                    cs.add(b);
                                }
                                cs
                            },
                            cont: {
                                let mut cs = CharSet::empty();
                                for b in b'a'..=b'z' {
                                    cs.add(b);
                                }
                                cs
                            },
                            min_len: 1,
                        },
                        token: 3,
                        trivia: false,
                        next_mode: 0,
                    },
                ],
            },
            tokens: vec![
                TokenSpec { name: "ws".into() },
                TokenSpec { name: "kw-pub".into() },
                TokenSpec { name: "kw-fn".into() },
                TokenSpec { name: "ident".into() },
            ],
            rules: vec![
                RuleSpec {
                    name: "program".into(),
                    alts: vec![Alt {
                        steps: vec![Step {
                            atom: Atom::Rule(1),
                            field: None,
                            repeat: Repeat::ListPlain,
                            same_line: false,
                            cut: false,
                        }],
                    }],
                    recover: false,
                    reuse: false,
                },
                RuleSpec {
                    name: "decl".into(),
                    alts: vec![Alt {
                        steps: vec![
                            Step {
                                atom: Atom::Tok(1),
                                field: None,
                                repeat: Repeat::Optional,
                                same_line: false,
                                cut: false,
                            },
                            Step {
                                atom: Atom::Tok(2),
                                field: None,
                                repeat: Repeat::Once,
                                same_line: false,
                                cut: false,
                            },
                            Step {
                                atom: Atom::Tok(3),
                                field: None,
                                repeat: Repeat::Once,
                                same_line: false,
                                cut: false,
                            },
                        ],
                    }],
                    recover: false,
                    reuse: false,
                },
                RuleSpec {
                    name: "all_opt".into(),
                    alts: vec![Alt {
                        steps: vec![
                            Step {
                                atom: Atom::Tok(1),
                                field: None,
                                repeat: Repeat::Optional,
                                same_line: false,
                                cut: false,
                            },
                            Step {
                                atom: Atom::Tok(2),
                                field: None,
                                repeat: Repeat::ZeroOrMore,
                                same_line: false,
                                cut: false,
                            },
                        ],
                    }],
                    recover: false,
                    reuse: false,
                },
            ],
            pratt: Vec::new(),
            field_names: Vec::new(),
            ctx_names: Vec::new(),
            rule_expects: vec![None; 3],
            start: 0,
            newline: NewlinePolicy {
                significant: false,
                stmt_end: Vec::new(),
                sep_consume: Vec::new(),
            },
            recovery: RecoverySpec { sync: Vec::new() },
            outline: None,
            indent: None,
            identity: crate::identity::PackageIdentity {
                name: "d1435_01_first".into(),
                grammar_id: crate::identity::GrammarId("test".into()),
            },
        };
        let first = FirstSets::compute(&p).unwrap();
        assert!(first.starts(1, 1), "decl starts with optional kw-pub");
        assert!(first.starts(1, 2), "decl must also start with kw-fn");
        assert!(!first.nullable[1]);
        assert!(first.nullable[2], "all_opt rule must be nullable");
        assert!(first.starts(2, 1));
        assert!(first.starts(2, 2));

        let cs = CompiledScanner::compile(&p).unwrap();
        let store = Rc::new(PageStore::new());
        let snap = Snapshot::from_text(&store, "fn alpha pub fn beta");
        let out = parse_snapshot(&p, &cs, &snap, &Budget::default()).unwrap();
        assert!(out.tree.diags.is_empty(), "{:?}", out.tree.diags);
        assert_eq!(out.tree.decls.len(), 2);
        out.tree.assert_lossless(&snap).unwrap();
    }

    #[test]
    fn d1435_01_empty_production_with_pending_trivia_is_lossless() {
        use crate::program::{
            Alt, NewlinePolicy, RecoverySpec, Repeat, RuleSpec, ScanRule, Step,
        };
        let mut ws = CharSet::empty();
        for &b in b" \t\r\n" {
            ws.add(b);
        }
        let mut id = CharSet::empty();
        for b in b'a'..=b'z' {
            id.add(b);
        }
        let p = GrammarProgram {
            name: "d1435_01_eps".into(),
            revision: 1,
            schema_version: 1,
            scanner: ScannerProgram {
                mode_names: vec!["code".into()],
                rules: vec![
                    ScanRule {
                        mode: 0,
                        matcher: Matcher::Charset {
                            first: ws.clone(),
                            cont: ws,
                            min_len: 1,
                        },
                        token: 0,
                        trivia: true,
                        next_mode: 0,
                    },
                    ScanRule {
                        mode: 0,
                        matcher: Matcher::Charset {
                            first: id.clone(),
                            cont: id,
                            min_len: 1,
                        },
                        token: 1,
                        trivia: false,
                        next_mode: 0,
                    },
                ],
            },
            tokens: vec![
                TokenSpec { name: "ws".into() },
                TokenSpec { name: "ident".into() },
            ],
            rules: vec![
                RuleSpec {
                    name: "program".into(),
                    alts: vec![Alt {
                        steps: vec![
                            Step {
                                atom: Atom::Rule(1),
                                field: None,
                                repeat: Repeat::Once,
                                same_line: false,
                                cut: false,
                            },
                            Step {
                                atom: Atom::Tok(1),
                                field: None,
                                repeat: Repeat::Once,
                                same_line: false,
                                cut: false,
                            },
                            Step {
                                atom: Atom::Rule(1),
                                field: None,
                                repeat: Repeat::Once,
                                same_line: false,
                                cut: false,
                            },
                            Step {
                                atom: Atom::Tok(1),
                                field: None,
                                repeat: Repeat::Once,
                                same_line: false,
                                cut: false,
                            },
                        ],
                    }],
                    recover: false,
                    reuse: false,
                },
                RuleSpec {
                    name: "eps".into(),
                    alts: vec![Alt { steps: Vec::new() }],
                    recover: false,
                    reuse: false,
                },
            ],
            pratt: Vec::new(),
            field_names: Vec::new(),
            ctx_names: Vec::new(),
            rule_expects: vec![None; 2],
            start: 0,
            newline: NewlinePolicy {
                significant: false,
                stmt_end: Vec::new(),
                sep_consume: Vec::new(),
            },
            recovery: RecoverySpec { sync: Vec::new() },
            outline: None,
            indent: None,
            identity: crate::identity::PackageIdentity {
                name: "d1435_01_eps".into(),
                grammar_id: crate::identity::GrammarId("test".into()),
            },
        };
        let cs = CompiledScanner::compile(&p).unwrap();
        let store = Rc::new(PageStore::new());
        let snap = Snapshot::from_text(&store, "  alpha   beta");
        let out = parse_snapshot(&p, &cs, &snap, &Budget::default()).unwrap();
        assert!(out.tree.diags.is_empty(), "{:?}", out.tree.diags);
        out.tree.assert_lossless(&snap).unwrap();
    }
}

