//! Wave 3 structural first-diagnostic & expectation walkers (PLAN-018 T-03).
//! Ported verbatim from crates/core/src/source/cst/project.rs for 4-tuple parity.

use ace_source_ast::diag::{Diagnostic, Span, Stage, SurfaceFact};
use ace_syntax_runtime::cst::{CstTree, FLAG_TRIVIA};

use super::kinds::Wave3Kinds;
use super::{collect_leaves, Wave3Cx};

/// 顶层不被支持的纯 ident 单词（旧 TOPLEVEL_UNSUPPORTED_WORDS 的 ident 部分）。
const TOPLEVEL_IDENT_WORDS: &[&str] = &[
    "struct", "trait", "impl", "pub", "checked", "unsafe", "macro", "import", "package",
];

pub fn structural_first_diag(cx: &Wave3Cx, tree: &CstTree) -> Option<Diagnostic> {
    use ace_syntax_runtime::cst::{FLAG_ERROR, FLAG_MISSING};
    // 候选：带内容（len>0）的 ERROR 节点优先（恢复路径在区域起点插入的
    // 零宽 MISSING 标记不携带位置事实，仅作无 ERROR 候选时的后备）。
    let mut best_err: Option<u32> = None;
    let mut best_missing: Option<u32> = None;
    let mut stack = vec![tree.root];
    while let Some(n) = stack.pop() {
        let nd = tree.node(n);
        let flags = nd.flags & (FLAG_ERROR | FLAG_MISSING);
        if flags != 0 {
            let (s, e) = tree.abs_range(n);
            if flags & FLAG_ERROR != 0 && e > s {
                let better = match best_err {
                    None => true,
                    Some(b) => (s, e) < tree.abs_range(b),
                };
                if better {
                    best_err = Some(n);
                }
            } else {
                let better = match best_missing {
                    None => true,
                    Some(b) => (s, e) < tree.abs_range(b),
                };
                if better {
                    best_missing = Some(n);
                }
            }
            continue;
        }
        for c in tree.children(n) {
            stack.push(c);
        }
    }
    let node = best_err.or(best_missing)?;
    if cx.profile.is_auto_language()
        || cx.profile.is_scheduler()
        || cx.profile.is_age_family()
        || cx.age_face
    {
        // Recovery can split a function at an async block before the retired
        // token. Search the remaining semantic leaves for the migration hint.
        let (start, _) = tree.abs_range(node);
        if let Some(leaf) = collect_leaves(tree)
            .into_iter()
            .filter(|leaf| leaf.kind == cx.k.tok_r_await && leaf.start >= start)
            .min_by_key(|leaf| leaf.start)
        {
            return Some(retired_await_diag(Span {
                start: leaf.start as usize,
                end: leaf.end as usize,
            }));
        }
    }
    // 期望序列游走（首切）：对 item/stmt 位的错误区域按旧 parser 的期望
    // 序列走叶，报告**分歧点**（旧 parser 在第一个不满足期望的 token 报错）。
    if let Some(d) = walk_expectations(cx, tree, node) {
        return Some(d);
    }
    // 消息定位用区域**首个叶**（旧 parser 在 token 上报错）；missing 节点
    // （零宽）用自身位置。
    let leaf = first_meaningful_leaf(cx, tree, node);
    let span = match leaf {
        Some(l) => cx.span_of(l),
        None => {
            let (s, e) = tree.abs_range(node);
            Span {
                start: s as usize,
                end: e as usize,
            }
        }
    };
    let mut path: Vec<u32> = Vec::new();
    if !path_to(tree, tree.root, node, &mut path) {
        return Some(Diagnostic::new(
            Stage::Text,
            "source.syntax",
            "source contains a syntax error",
            span,
        ));
    }
    let leaf = first_meaningful_leaf(cx, tree, node);
    let text = leaf.map(|l| cx.spelling(l)).unwrap_or_default();
    let kind = leaf.map(|l| tree.kind(l));
    let k = cx.k;
    let is_kw = kind.is_some_and(|g| {
        [
            k.tok_let,
            k.tok_var,
            k.tok_if,
            k.tok_else,
            k.tok_while,
            k.tok_loop,
            k.tok_break,
            k.tok_continue,
            k.tok_return,
            k.tok_true,
            k.tok_false,
            k.tok_for,
            k.tok_int_kw,
            k.tok_i32,
            k.tok_bool,
            k.tok_type_kw,
            k.tok_static,
            k.tok_mut,
            k.tok_enum_kw,
            k.tok_is,
            k.tok_in,
        ]
        .contains(&g)
    });
    let word_msg = |w: &str| {
        Diagnostic::new(
            Stage::Text,
            "source.unsupported",
            format!("`{}` is not part of this source profile", w),
            span,
        )
    };
    let at_root = (path.iter().any(|&g| g == cx.k.item)
        && !path
            .iter()
            .any(|&g| g == cx.k.script_item.unwrap_or(u32::MAX)))
        || path.len() <= 1; // 根直挂尾随 ERROR 叶（路径仅含 program kind）
    let mut in_stmt = path
        .iter()
        .any(|&g| g == cx.k.stmt || g == cx.k.block || g == cx.k.script_item.unwrap_or(u32::MAX));
    let in_expr = path.iter().any(|&g| {
        cx.k.expression_kind(g) == cx.k.expr || cx.k.expression_kind(g) == cx.k.unary_expr
    });
    if cx.profile.is_entry_unit() && !in_expr {
        // entry 面：items() 把一切非 `fn` 顶层 token 路由进脚本语句序列
        // （旧 script_item → parse_stmt_head）——顶层错误即语句位。
        in_stmt = true;
    }
    if let Some(g) = kind {
        // PLAN-984 (B-SHELL): the Auto language face takes plain `while`
        // (L-26); the other scalar-or-wider faces keep the named refusal.
        if g == cx.k.tok_while
            && cx.profile.surface_is_scalar_or_wider()
            && !cx.profile.is_auto_language()
            && in_stmt
        {
            return Some(Diagnostic::new(
                Stage::Text,
                "source.unsupported",
                "`while` is not part of this source profile; conditional loops use `for <condition> { ... }`",
                span,
            ));
        }
        if g == cx.k.tok_for && !cx.profile.surface_is_scalar_or_wider() && in_stmt {
            return Some(word_msg("for"));
        }
        if g == cx.k.tok_static && at_root {
            return Some(Diagnostic::new(
                Stage::Text,
                "source.unsupported",
                "`static` is only legal before `fn` inside a `type` block of the record profile",
                span,
            ));
        }
    }
    if kind == Some(cx.k.tok_minus) && in_expr && !cx.profile.surface_is_scalar_or_wider() {
        let end = leaf_end(cx, tree, node).max(span.end);
        return Some(Diagnostic::new(
            Stage::Text,
            "source.unsupported",
            "unary minus is only supported directly before an integer literal in this source profile",
            Span { start: span.start, end },
        ));
    }
    // 关键字：item 位 = "`X` is not part..."；stmt/script 位 = "expected
    // statement, found X"（旧 parse_stmt_head 只有 Reserved 走 unsupported）。
    if is_kw || text == "fn" {
        if in_stmt {
            let found = describe_leaf_text(cx, tree, leaf);
            return Some(Diagnostic::new(
                Stage::Text,
                "source.syntax",
                format!("expected statement, found {}", found),
                span,
            ));
        }
        if !in_expr {
            return Some(word_msg(&text));
        }
    }
    if kind == Some(cx.k.tok_r_move) || kind == Some(cx.k.tok_r_to) {
        if !in_expr {
            return Some(word_msg(&text));
        }
        return Some(Diagnostic::new(
            Stage::Text,
            "source.unsupported",
            format!("keyword `{}` cannot be used as a name", text),
            span,
        ));
    }
    // 其余保留 token（use/enum/view/...）：item 位 = "`X` is not part..."
    //（旧 items() 对 Reserved 的拒绝面）；stmt/expr 位由上方 keyword 分支
    // 与表达式游走按各自消息处理。
    if kind.is_some_and(|g| cx.k.reserved_toks.contains(&g)) && !in_stmt && !in_expr {
        return Some(word_msg(&text));
    }
    if let Some(g) = kind {
        let describe = if g == cx.k.tok_affix_num && !cx.profile.is_numeric() {
            // PLAN-961: the numeric profile's typed literals are decoded
            // in the expression walk — never a raw rejection there.
            Some("suffixed/radix/float numeric literal")
        } else if g == cx.k.tok_str_lit {
            Some("string literal")
        } else if g == cx.k.tok_char_lit {
            Some("char literal")
        } else if g == cx.k.tok_block_open {
            Some("block comment")
        } else {
            None
        };
        if let Some(desc) = describe {
            let quoted = if g == cx.k.tok_affix_num || g == cx.k.tok_block_open {
                format!("{} is not part of this source profile", desc)
            } else {
                format!("{} `{}` is not part of this source profile", desc, text)
            };
            return Some(Diagnostic::new(
                Stage::Text,
                "source.unsupported",
                quoted,
                span,
            ));
        }
    }
    if kind == Some(cx.k.tok_ident) && at_root {
        if TOPLEVEL_IDENT_WORDS.contains(&text.as_str()) {
            return Some(word_msg(&text));
        }
        return Some(Diagnostic::new(
            Stage::Text,
            "source.syntax",
            format!("expected `fn`, found `{}`", text),
            span,
        ));
    }
    let found = describe_leaf_text(cx, tree, leaf);
    if in_stmt || in_expr {
        return Some(Diagnostic::new(
            Stage::Text,
            "source.syntax",
            format!("expected statement, found {}", found),
            span,
        ));
    }
    Some(Diagnostic::new(
        Stage::Text,
        "source.syntax",
        format!("expected `fn`, found {}", found),
        span,
    ))
}

fn leaf_end(_cx: &Wave3Cx, tree: &CstTree, node: u32) -> usize {
    let leaves = collect_leaves(tree);
    let (s, _) = tree.abs_range(node);
    let mut best: Option<usize> = None;
    for l in &leaves {
        if l.start >= s + 1 {
            best = Some(l.end as usize);
            break;
        }
    }
    best.unwrap_or(s as usize)
}

// ---------------------------------------------------------------- 期望序列游走
//
// 错误区域的叶序列按旧 parser 的期望顺序游走：第一个不满足期望的叶 =
// 旧首错位置。这是**诊断映射**（CST 叶事实 → 旧消息），不是第二份语法
// 实现——接受/拒绝决定仍由规则程序与投影能力层做。

/// 错误区域内的非 trivia 叶（文档序，含 error 叶）。
fn region_leaves(cx: &Wave3Cx, tree: &CstTree, node: u32) -> Vec<(u32, u32, String)> {
    let mut out = Vec::new();
    let mut stack = vec![node];
    // 先收集再排序（迭代下降）。
    let mut all: Vec<u32> = Vec::new();
    while let Some(n) = stack.pop() {
        let nd = tree.node(n);
        if nd.flags & FLAG_TRIVIA != 0 {
            continue;
        }
        if nd.child_count == 0 {
            // 恢复标记（零宽 MISSING 叶）不携带源码字节——跳过。
            let (s, e) = tree.abs_range(n);
            if e > s {
                all.push(n);
            }
            continue;
        }
        let kids = tree.children(n);
        for c in kids.into_iter().rev() {
            stack.push(c);
        }
    }
    all.sort_by_key(|&n| tree.abs_range(n).0);
    for n in all {
        out.push((n, tree.kind(n), cx.spelling(n)));
    }
    out
}

/// 全树非 trivia 叶（根的孩子经树级 root_edges 目录起种）。
fn tree_leaves(cx: &Wave3Cx, tree: &CstTree) -> Vec<(u32, u32, String)> {
    let mut out = Vec::new();
    let mut stack = tree.children(tree.root);
    let mut all: Vec<u32> = Vec::new();
    while let Some(n) = stack.pop() {
        let nd = tree.node(n);
        if nd.flags & FLAG_TRIVIA != 0 {
            continue;
        }
        if nd.child_count == 0 {
            let (s, e) = tree.abs_range(n);
            if e > s {
                all.push(n);
            }
            continue;
        }
        let kids = tree.children(n);
        for c in kids.into_iter().rev() {
            stack.push(c);
        }
    }
    all.sort_by_key(|&n| tree.abs_range(n).0);
    for n in all {
        out.push((n, tree.kind(n), cx.spelling(n)));
    }
    out
}

fn walk_expectations(cx: &Wave3Cx, tree: &CstTree, node: u32) -> Option<Diagnostic> {
    let region = region_leaves(cx, tree, node);
    if region.is_empty() {
        return None;
    }
    // 旧 parser 无"区域"概念——线性走到文件尾。恢复截断（sync 停在 `}`）
    // 会把区域外的 token 丢出叶列，导致多级嵌套块在区域边界误判 EOF。
    // 因此游走叶列 = 从区域首叶起的全树后缀（文档序），跨区域边界继续。
    // PLAN-928（T-04）：区域含于 fn 声明内时自**该声明头**重根（旧解析
    // 从声明头线性走——签名/前体能力拒绝先于体内错误按位置胜出）。
    let mut first_start = tree.abs_range(region[0].0).0;
    {
        // path_to 收集的是 kind——这里需要**节点**路径找最近 fn-item 祖先。
        let mut node_path: Vec<u32> = Vec::new();
        if node_path_to(tree, tree.root, node, &mut node_path) {
            let mut anc: Option<u32> = None;
            for &a in node_path.iter().rev() {
                if tree.kind(a) == cx.k.fn_item {
                    anc = Some(a);
                    break;
                }
            }
            if let Some(a) = anc {
                let ar = tree.abs_range(a);
                if let Some(&(l, _, _)) = tree_leaves(cx, tree).iter().find(|&&(l, _, _)| {
                    let r = tree.abs_range(l);
                    r.0 >= ar.0 && r.1 <= ar.1
                }) {
                    first_start = first_start.min(tree.abs_range(l).0);
                }
            }
        }
    }
    let mut leaves = tree_leaves(cx, tree);
    assert!(
        !leaves.is_empty(),
        "tree leaves empty but region had leaves"
    );
    leaves.retain(|(n, _, _)| tree.abs_range(*n).0 >= first_start);
    // 区域截断（恢复停在 sync）时，其后的首 token 供 fn-tail 期望游走使用
    //（旧 parser 在区域后第一个 token 上报"expected return type"等）。
    let region_end = tree.abs_range(node).1;
    let beyond: Option<(u32, u64, u64, String)> = collect_leaves(tree)
        .into_iter()
        .filter(|l| {
            l.start >= region_end && !cx.spelling_by_range(l.start, l.end).trim().is_empty()
        })
        .min_by_key(|l| l.start)
        .map(|l| (l.kind, l.start, l.end, cx.spelling_by_range(l.start, l.end)));
    let first = &leaves[0];
    // item 形态：`fn ...` / `type ...`。
    if first.2 == "fn" {
        return walk_fn_item(
            cx,
            &leaves,
            beyond.as_ref().map(|b| {
                (
                    b.0,
                    b.3.as_str(),
                    Span {
                        start: b.1 as usize,
                        end: b.2 as usize,
                    },
                )
            }),
        );
    }
    if first.2 == "type" && cx.profile.is_record() && !cx.profile.is_closures() {
        return walk_type_item(cx, &leaves);
    }
    // stmt 形态（块内错误区域）：完整语句期望游走（与旧 parse_stmt_head
    // 同序——return/if/for/赋值/表达式语句各自镜像）。仅语句位区域——
    // item 位（块/脚本外）由叶层分类器按旧 items() 消息处理。
    let mut path_kinds: Vec<u32> = Vec::new();
    let _ = path_to(tree, tree.root, node, &mut path_kinds);
    let in_stmt_ctx = path_kinds
        .iter()
        .any(|&g| g == cx.k.stmt || g == cx.k.block || g == cx.k.script_item.unwrap_or(u32::MAX))
        || cx.profile.is_entry_unit();
    if in_stmt_ctx && leaves.len() >= 1 {
        let mut w = super::walker::Walker::new(cx, &leaves);
        if let Some(d) = w.walk_stmt_head(false) {
            return Some(d);
        }
    }
    None
}

pub(super) fn leaf_span(cx: &Wave3Cx, l: u32) -> Span {
    cx.span_of(l)
}

/// PLAN-928：叶级 fn 型跳跃（closures 面 ret/ann 位；`fn ( 词, ... ) [->] 词|嵌套fn型`）。
/// 入参 `i` 指向 `fn` 词；返回越过整个 fn 型后的下标。
pub(super) fn skip_type_arguments(leaves: &[(u32, u32, String)], mut index: usize) -> usize {
    if !leaves.get(index).is_some_and(|token| token.2 == "<") {
        return index;
    }
    let mut depth = 0usize;
    while let Some((_, _, token)) = leaves.get(index) {
        index += 1;
        if token == "<" {
            depth += 1;
        } else if token == ">" {
            depth -= 1;
            if depth == 0 {
                break;
            }
        }
    }
    index
}

pub(super) fn skip_fn_type_leaves(leaves: &[(u32, u32, String)], mut i: usize) -> usize {
    i += 1; // `fn`
    if i < leaves.len() && leaves[i].2 == "(" {
        i += 1;
        let mut depth = 1usize;
        while i < leaves.len() && depth > 0 {
            if leaves[i].2 == "(" {
                depth += 1;
            } else if leaves[i].2 == ")" {
                depth -= 1;
            }
            i += 1;
        }
    }
    if i < leaves.len() && leaves[i].2 == "->" {
        i += 1;
    }
    if i < leaves.len() && leaves[i].2 == "fn" {
        return skip_fn_type_leaves(leaves, i);
    }
    i + 1
}

/// 旧 fn_item_tail 期望序列（fn 关键字已匹配）。`beyond` = 区域后首 token
/// (kind, spelling)——恢复截断在 `)` 时，结果位错误在该 token 上。
fn walk_fn_item(
    cx: &Wave3Cx,
    leaves: &[(u32, u32, String)],
    beyond: Option<(u32, &str, Span)>,
) -> Option<Diagnostic> {
    walk_fn_item_ex(cx, leaves, beyond).1
}

/// 同 [`walk_fn_item`]，但成功走完时返回结束游标（`}` 后一位；相对
/// `leaves` 下标）——type-item 成员序列游走续位用。
fn walk_fn_item_ex(
    cx: &Wave3Cx,
    leaves: &[(u32, u32, String)],
    beyond: Option<(u32, &str, Span)>,
) -> (usize, Option<Diagnostic>) {
    let k = cx.k;
    let mut i = 1usize; // 0 = `fn`
    let at = |idx: usize| -> (Span, u32, &str) {
        let (n, g, s) = &leaves[idx.min(leaves.len() - 1)];
        (leaf_span(cx, *n), *g, s.as_str())
    };
    // 1) 函数名。
    if i >= leaves.len() {
        return (i, Some(eof_expected(cx, "function name")));
    }
    {
        if cx.profile.is_aggregates()
            && i < leaves.len()
            && matches!(leaves[i].2.as_str(), "?" | "!" | "~")
        {
            i += 1;
            if i >= leaves.len() {
                return (i, Some(eof_expected(cx, "return type")));
            }
        }
        let (sp, g, text) = at(i);
        if g != k.tok_ident {
            if g == k.tok_affix_num
                || g == k.tok_str_lit
                || g == k.tok_char_lit
                || g == k.tok_block_open
            {
                return (
                    i,
                    Some(Diagnostic::new(
                        Stage::Text,
                        "source.unsupported",
                        format!(
                            "{} cannot be used as a name in this source profile",
                            raw_describe(g, text, &k)
                        ),
                        sp,
                    )),
                );
            }
            if g == k.tok_r_move || g == k.tok_r_to || is_kw_leaf(g, &k) || text == "fn" {
                return (
                    i,
                    Some(Diagnostic::new(
                        Stage::Text,
                        "source.unsupported",
                        format!("keyword `{}` cannot be used as a name", text),
                        sp,
                    )),
                );
            }
            return (
                i,
                Some(Diagnostic::new(
                    Stage::Text,
                    "source.syntax",
                    format!("expected function name, found {}", describe_g(g, text, &k)),
                    sp,
                )),
            );
        }
        i += 1;
    }
    // 2) `(`。
    if i >= leaves.len() {
        return (i, Some(eof_expected(cx, "`(`")));
    }
    {
        if cx.profile.is_aggregates()
            && i < leaves.len()
            && matches!(leaves[i].2.as_str(), "?" | "!" | "~")
        {
            i += 1;
            if i >= leaves.len() {
                return (i, Some(eof_expected(cx, "return type")));
            }
        }
        let (sp, g, text) = at(i);
        if text != "(" {
            return (
                i,
                Some(Diagnostic::new(
                    Stage::Text,
                    "source.syntax",
                    format!("expected `(`, found {}", describe_g(g, text, &k)),
                    sp,
                )),
            );
        }
        i += 1;
    }
    // 3) 参数序列。
    if i < leaves.len() && leaves[i].2 != ")" {
        loop {
            // mode 词（可选）。
            if i < leaves.len() {
                let (_, g, text) = at(i);
                let is_move = g == k.tok_r_move;
                let is_mut = text == "mut";
                // PLAN-928：closures 面的 move 参数（`fn make(move s Str)`）。
                let admits_move = cx.profile.is_text() || cx.profile.is_closures();
                let admits_mut = cx.profile.is_text() || cx.profile.is_record();
                if (is_move && admits_move) || (is_mut && admits_mut) {
                    i += 1;
                }
            }
            // 参数名。
            if i >= leaves.len() {
                return (i, Some(eof_expected(cx, "parameter name")));
            }
            {
                let (sp, g, text) = at(i);
                if g != k.tok_ident {
                    if g == k.tok_r_move || g == k.tok_r_to || is_kw_leaf(g, &k) || text == "fn" {
                        return (
                            i,
                            Some(Diagnostic::new(
                                Stage::Text,
                                "source.unsupported",
                                format!("keyword `{}` cannot be used as a name", text),
                                sp,
                            )),
                        );
                    }
                    if g == k.tok_affix_num
                        || g == k.tok_str_lit
                        || g == k.tok_char_lit
                        || g == k.tok_block_open
                    {
                        return (
                            i,
                            Some(Diagnostic::new(
                                Stage::Text,
                                "source.unsupported",
                                format!(
                                    "{} cannot be used as a name in this source profile",
                                    raw_describe(g, text, &k)
                                ),
                                sp,
                            )),
                        );
                    }
                    return (
                        i,
                        Some(Diagnostic::new(
                            Stage::Text,
                            "source.syntax",
                            format!("expected parameter name, found {}", describe_g(g, text, &k)),
                            sp,
                        )),
                    );
                }
                i += 1;
            }
            // PLAN-928（T-03）：collections/collections 参数注解的可选糖 `?T`。
            if cx.profile.is_collections() {
                if i < leaves.len() && leaves[i].2 == "?" {
                    i += 1;
                }
            }
            // 参数类型词。
            let age_list = cx.age_face && leaves.get(i).is_some_and(|token| token.2 == "List");
            if let Some(d) = walk_type_word(
                cx,
                leaves,
                &mut i,
                "parameter type annotation (`int`/`i32`/`bool`) is required",
            ) {
                return (i, Some(d));
            }
            // PLAN-928（T-03）：collections/closures 参数注解的参数化类型
            // `List<T>` / `Result<T, E>`（平衡 `<...>` 跳跃；`>` 后无逗号
            // 嵌套——type-arg 内嵌套泛型由同一深度计数覆盖）。
            if cx.profile.is_collections() || age_list {
                i = skip_type_arguments(leaves, i);
            }
            // `,` 或 `)`。
            if i >= leaves.len() {
                return (i, Some(eof_expected(cx, "`,` or `)`")));
            }
            let (sp, g, text) = at(i);
            if text == "," {
                i += 1;
                if i < leaves.len() && leaves[i].2 == ")" {
                    break;
                }
                continue;
            }
            if text == ")" {
                break;
            }
            return (
                i,
                Some(Diagnostic::new(
                    Stage::Text,
                    "source.syntax",
                    format!("expected `,` or `)`, found {}", describe_g(g, text, &k)),
                    sp,
                )),
            );
        }
    }
    // 4) `)`。
    if i >= leaves.len() {
        return (i, Some(eof_expected(cx, "`)`")));
    }
    {
        let (sp, _g, text) = at(i);
        if text != ")" {
            return (
                i,
                Some(Diagnostic::new(
                    Stage::Text,
                    "source.syntax",
                    format!("expected `)`, found {}", text),
                    sp,
                )),
            );
        }
        i += 1;
    }
    let name_span = leaf_span(cx, leaves[1].0);
    let rparen_span = leaf_span(cx, leaves[i - 1].0);
    // 5) 结果类型。
    if i >= leaves.len() {
        let Some((bg, btext, bspan)) = beyond else {
            return (i, Some(eof_expected(cx, "return type")));
        };
        let sp = bspan;
        let builtin = btext == "int" || btext == "i32" || btext == "bool";
        let text_word = bg == cx.k.tok_ident
            && (cx.profile.is_text()
                || (cx.profile.is_auto_language() && matches!(btext, "str" | "Str")))
            && matches!(btext, "str" | "Str" | "char");
        // PLAN-928（T-04）：collections 词域——`Str` 收（char 仅 closures），
        // 小写 `str`/`char` 具名拒绝（镜像旧 collections_type）。
        let coll_word = bg == cx.k.tok_ident
            && cx.profile.is_collections()
            && (btext == "Str" || (btext == "char" && cx.profile.is_closures()));
        let coll_reject = bg == cx.k.tok_ident
            && cx.profile.is_collections()
            && ((btext == "str" && !cx.profile.is_auto_language())
                || (btext == "char" && !cx.profile.is_closures()));
        let entry_void = bg == cx.k.tok_ident && cx.profile.is_entry_unit() && btext == "void";
        let record_name = bg == cx.k.tok_ident && cx.profile.is_record();
        // collections 词域拒绝先于名义接受门（str/char 命名拒绝不得被
        // record_name 的 ident 接受吞掉）。
        if coll_reject {
            return (
                i,
                Some(Diagnostic::new(
                    Stage::Text,
                    "source.unsupported",
                    format!("type `{}` is not part of this source profile", btext),
                    sp,
                )),
            );
        }
        if !builtin && !text_word && !entry_void && !record_name && !coll_word {
            if btext == "{" {
                return (i, Some(Diagnostic::new(
                    Stage::Text,
                    "source.unsupported",
                    "function return type annotation (`int`/`i32`/`bool` or a record type) is required",
                    name_span.join(rparen_span),
                )));
            }
            if bg == cx.k.tok_ident || bg == cx.k.tok_r_move || bg == cx.k.tok_r_to {
                return (
                    i,
                    Some(Diagnostic::new(
                        Stage::Text,
                        "source.unsupported",
                        format!("type `{}` is not part of this source profile", btext),
                        sp,
                    )),
                );
            }
            return (
                i,
                Some(Diagnostic::new(
                    Stage::Text,
                    "source.syntax",
                    format!("expected return type, found `{}`", btext),
                    sp,
                )),
            );
        }
        return (i, Some(eof_expected(cx, "return type")));
    }
    {
        if cx.profile.is_aggregates()
            && i < leaves.len()
            && matches!(leaves[i].2.as_str(), "?" | "!" | "~")
        {
            i += 1;
            if i >= leaves.len() {
                return (i, Some(eof_expected(cx, "return type")));
            }
        }
        let (sp, g, text) = at(i);
        // PLAN-928：closures 面 ret 位 fn 型（`fn(T0, ...) [->] R`，可嵌套）。
        if cx.profile.is_closures() && text == "fn" {
            i = skip_fn_type_leaves(leaves, i);
        } else {
            // 旧 fn_item_tail 结果位分类：int/i32/bool 全域；text 面 ident 仅
            // str/Str/char；entry 面 ident 仅 void；record 面任意 ident（名义）。
            let builtin = text == "int" || text == "i32" || text == "bool";
            let text_word = g == k.tok_ident
                && (cx.profile.is_text()
                    || (cx.profile.is_auto_language() && matches!(text, "str" | "Str")))
                && matches!(text, "str" | "Str" | "char");
            // PLAN-928（T-04）：collections 词域（同上）。
            let coll_word = g == k.tok_ident
                && cx.profile.is_collections()
                && (text == "Str" || (text == "char" && cx.profile.is_closures()));
            let coll_reject = g == k.tok_ident
                && cx.profile.is_collections()
                && ((text == "str" && !cx.profile.is_auto_language())
                    || (text == "char" && !cx.profile.is_closures()));
            let entry_void = g == k.tok_ident && cx.profile.is_entry_unit() && text == "void";
            let record_name = g == k.tok_ident && cx.profile.is_record();
            if coll_reject {
                return (
                    i,
                    Some(Diagnostic::new(
                        Stage::Text,
                        "source.unsupported",
                        format!("type `{}` is not part of this source profile", text),
                        sp,
                    )),
                );
            }
            if !builtin && !text_word && !entry_void && !record_name && !coll_word {
                if text == "{" {
                    return (i, Some(Diagnostic::new(
                    Stage::Text,
                    "source.unsupported",
                    "function return type annotation (`int`/`i32`/`bool` or a record type) is required",
                    name_span.join(rparen_span),
                )));
                }
                if g == k.tok_ident || g == k.tok_r_move || g == k.tok_r_to {
                    return (
                        i,
                        Some(Diagnostic::new(
                            Stage::Text,
                            "source.unsupported",
                            format!("type `{}` is not part of this source profile", text),
                            sp,
                        )),
                    );
                }
                return (
                    i,
                    Some(Diagnostic::new(
                        Stage::Text,
                        "source.syntax",
                        format!("expected return type, found {}", describe_g(g, text, &k)),
                        sp,
                    )),
                );
            }
            i += 1;
            let age_list = cx.age_face && text == "List";
            if cx.profile.is_aggregates() || age_list {
                i = skip_type_arguments(leaves, i);
            }
        }
    }
    // 6) `{`（体）→ 语句序列游走。
    if i >= leaves.len() {
        return (i, Some(eof_expected(cx, "`{`")));
    }
    {
        if cx.profile.is_aggregates()
            && i < leaves.len()
            && matches!(leaves[i].2.as_str(), "?" | "!" | "~")
        {
            i += 1;
            if i >= leaves.len() {
                return (i, Some(eof_expected(cx, "return type")));
            }
        }
        let (sp, g, text) = at(i);
        if text != "{" {
            return (
                i,
                Some(Diagnostic::new(
                    Stage::Text,
                    "source.syntax",
                    format!("expected `{{`, found {}", describe_g(g, text, &k)),
                    sp,
                )),
            );
        }
        i += 1;
    }
    let mut w = super::walker::Walker::new(cx, leaves);
    w.i = i;
    match w.walk_block_body(false) {
        Some(d) => (w.i, Some(d)),
        None => (w.i, None),
    }
}

/// 旧 EOF 期望：`expected X, found end of file` @ snap.len()（旧 eof_span）。
pub(super) fn eof_expected(cx: &Wave3Cx, what: &str) -> Diagnostic {
    let e = cx.snap.len() as usize;
    Diagnostic::new(
        Stage::Text,
        "source.syntax",
        format!("expected {what}, found end of file"),
        Span { start: e, end: e },
    )
}

/// 旧 type_item 期望序列（type 关键字已匹配；record 族）——镜像旧
/// type_item() 成员循环：分隔纪律、field（self/可选 `:`/member_type
/// 分类/duplicate）、static fn / fn 方法（fn_item_tail 镜像）、`mut fn`
/// 与其他关键字拒绝、空 record 拒绝。
fn walk_type_item(cx: &Wave3Cx, leaves: &[(u32, u32, String)]) -> Option<Diagnostic> {
    let k = cx.k;
    let w = super::walker::Walker::new(cx, leaves);
    let at = |idx: usize| -> (Span, u32, &str) {
        let (n, g, s) = &leaves[idx.min(leaves.len() - 1)];
        (leaf_span(cx, *n), *g, s.as_str())
    };
    if leaves.len() < 2 {
        return None;
    }
    {
        let (sp, g, text) = at(1);
        if g != k.tok_ident {
            return Some(Diagnostic::new(
                Stage::Text,
                "source.syntax",
                format!("expected type name, found {}", describe_g(g, text, &k)),
                sp,
            ));
        }
    }
    if leaves.len() <= 2 {
        return Some(Diagnostic::new(
            Stage::Text,
            "source.syntax",
            "expected `{`, found end of file".to_string(),
            at(1).0,
        ));
    }
    {
        let (sp, _g, text) = at(2);
        if text != "{" {
            return Some(Diagnostic::new(
                Stage::Text,
                "source.syntax",
                format!("expected `{{`, found {}", text),
                sp,
            ));
        }
    }
    let type_kw_span = at(0).0;
    let mut i = 3usize;
    let mut seen_fields: Vec<String> = Vec::new();
    let mut any_member = false;
    let mut any_field = false;
    let mut close_span = None;
    while i < leaves.len() {
        let (_, _g, text) = at(i);
        if text == ";" {
            i += 1;
            continue;
        }
        if text == "}" {
            close_span = Some(at(i).0);
            break;
        }
        // 分隔纪律（旧 733-764）：首成员可同行；此后须 `;` 后或换行后。
        if any_member {
            let prev_semi = at(i - 1).2 == ";";
            let cur_line = w.at(i).map(|c| c.3).unwrap_or(0);
            let prev_line = w.at(i - 1).map(|c| c.3).unwrap_or(0);
            if !prev_semi && cur_line <= prev_line {
                let (sp, gg, tt) = at(i);
                let mut diag = Diagnostic::new(
                    Stage::Text,
                    "source.syntax",
                    format!(
                        "expected `;`, newline or `}}`, found {}",
                        describe_g(gg, tt, &k)
                    ),
                    sp,
                );
                if let Some(fact) = surface_shape_of_token(tt) {
                    diag = diag.tagged(fact);
                }
                return Some(diag);
            }
        }
        any_member = true;
        match text {
            "static" => {
                if i + 1 >= leaves.len() || at(i + 1).2 != "fn" {
                    let sp = at((i + 1).min(leaves.len() - 1)).0;
                    return Some(Diagnostic::new(
                        Stage::Text,
                        "source.syntax",
                        "expected `fn` after `static`".to_string(),
                        sp,
                    ));
                }
                let (end, d) = walk_fn_item_ex(cx, &leaves[i + 1..], None);
                if let Some(d) = d {
                    return Some(d);
                }
                i += 1 + end;
            }
            "fn" => {
                let (end, d) = walk_fn_item_ex(cx, &leaves[i..], None);
                if let Some(d) = d {
                    return Some(d);
                }
                i += end;
            }
            "mut" => {
                return Some(Diagnostic::new(
                    Stage::Text,
                    "source.unsupported",
                    "`mut fn` (mutable instance methods) is not part of this profile; methods are readonly views".to_string(),
                    at(i).0,
                ));
            }
            _ => {
                let (sp, gg, tt) = at(i);
                if gg == k.tok_ident {
                    if tt == "self" {
                        return Some(Diagnostic::new(
                            Stage::Text,
                            "source.unsupported",
                            "`self` cannot be a field name".to_string(),
                            sp,
                        ));
                    }
                    let mut j = i + 1;
                    if j < leaves.len() && at(j).2 == ":" {
                        j += 1;
                    }
                    if j >= leaves.len() {
                        return None;
                    }
                    let (tsp, tg, ttext) = at(j);
                    let is_text = cx.profile.is_text()
                        || (cx.profile.is_auto_language() && matches!(ttext, "str" | "Str"));
                    if tg == k.tok_ident && !is_text && matches!(ttext, "str" | "Str" | "char") {
                        return Some(Diagnostic::new(
                            Stage::Text,
                            "source.unsupported",
                            format!("type `{}` is not part of this source profile", ttext),
                            tsp,
                        ));
                    }
                    let builtin = tg == k.tok_int_kw || tg == k.tok_i32 || tg == k.tok_bool;
                    if !(builtin || (tg == k.tok_ident && cx.profile.is_record())) {
                        return Some(Diagnostic::new(
                            Stage::Text,
                            "source.unsupported",
                            "field type annotation (`int`/`i32`/`bool` or a record type) is required".to_string(),
                            sp,
                        ));
                    }
                    if seen_fields.contains(&tt.to_string()) {
                        return Some(Diagnostic::new(
                            Stage::Text,
                            "source.duplicate",
                            format!("field `{}` is declared more than once", tt),
                            sp,
                        ));
                    }
                    seen_fields.push(tt.to_string());
                    any_field = true;
                    i = j + 1;
                } else if is_kw_leaf(gg, &k) {
                    return Some(Diagnostic::new(
                        Stage::Text,
                        "source.unsupported",
                        format!("`{}` is not a valid type member here", tt),
                        sp,
                    ));
                } else {
                    return Some(Diagnostic::new(
                        Stage::Text,
                        "source.syntax",
                        format!("expected field or method, found {}", describe_g(gg, tt, &k)),
                        sp,
                    ));
                }
            }
        }
    }
    if !any_field {
        // 空 record：kw..`}`（区域截断时以区域末叶代 `}`）。
        let end = close_span
            .or_else(|| leaves.last().map(|(n, _, _)| leaf_span(cx, *n)))
            .unwrap_or(type_kw_span);
        let span = type_kw_span.join(end);
        return Some(Diagnostic::new(
            Stage::Text,
            "source.unsupported",
            "empty records are not part of this profile; a record must declare at least one field"
                .to_string(),
            span,
        ));
    }
    None
}

// ---------------------------------------------------------------- 叶序列游走器
//
// 镜像旧 parser 的语句/表达式失败点（parse_stmt_head / expr 的帧机）：
// 只用于定位**首个**违反期望的叶并给出旧消息；不构造 AST。


pub(super) fn walk_type_word(
    cx: &Wave3Cx,
    leaves: &[(u32, u32, String)],
    i: &mut usize,
    required_msg: &str,
) -> Option<Diagnostic> {
    let k = cx.k;
    if *i >= leaves.len() {
        return None;
    }
    let (sp, g, text) = (
        leaf_span(cx, leaves[*i].0),
        leaves[*i].1,
        leaves[*i].2.as_str(),
    );
    let is_builtin = text == "int" || text == "i32" || text == "bool";
    let ident_ok = g == k.tok_ident
        && (cx.profile.is_text() || cx.profile.is_record() || cx.profile.is_entry_unit());
    if is_builtin || ident_ok {
        // text 族拼写分类 + 非 text 的 str/Str/char 拒绝由投影/叶层处理；
        // 这里只推进。
        *i += 1;
        return None;
    }
    // PLAN-982（aggregates 文本入口裁定，2026-11-19）：aggregates 面**函数
    // 参数位**的借用 `str` 放行推进（本函数唯一调用点＝参数位）；拼写分类
    // 与入口专属纪律由投影层/车道门持有。
    if g == k.tok_ident && cx.profile.is_aggregates() && text == "str" {
        *i += 1;
        return None;
    }
    if g == k.tok_ident && !cx.profile.is_text() && matches!(text, "str" | "Str" | "char") {
        return Some(Diagnostic::new(
            Stage::Text,
            "source.unsupported",
            format!("type `{}` is not part of this source profile", text),
            sp,
        ));
    }
    if g == k.tok_ident || g == k.tok_r_move || g == k.tok_r_to {
        return Some(Diagnostic::new(
            Stage::Text,
            "source.unsupported",
            format!("type `{}` is not part of this source profile", text),
            sp,
        ));
    }
    let _ = required_msg;
    None
}

pub(super) fn is_kw_leaf(g: u32, k: &Wave3Kinds) -> bool {
    [
        k.tok_let,
        k.tok_var,
        k.tok_if,
        k.tok_else,
        k.tok_while,
        k.tok_loop,
        k.tok_break,
        k.tok_continue,
        k.tok_return,
        k.tok_true,
        k.tok_false,
        k.tok_for,
        k.tok_int_kw,
        k.tok_i32,
        k.tok_bool,
        k.tok_type_kw,
        k.tok_static,
        k.tok_mut,
        k.tok_enum_kw,
        k.tok_is,
        k.tok_in,
    ]
    .contains(&g)
}

/// PLAN-961: extract a numeric `.as(T)`/`.to(T)` step's type word —
/// the num-ty-word child's keyword leaf mapped to its TypeWord.

pub(super) fn raw_describe(g: u32, _text: &str, k: &Wave3Kinds) -> &'static str {
    if g == k.tok_affix_num {
        "suffixed/radix/float numeric literal"
    } else if g == k.tok_str_lit {
        "string literal"
    } else if g == k.tok_char_lit {
        "char literal"
    } else {
        "block comment"
    }
}

pub(super) fn describe_g(g: u32, text: &str, k: &Wave3Kinds) -> String {
    if g == k.tok_int_lit {
        "integer literal".to_string()
    } else if g == k.tok_str_lit {
        "string literal".to_string()
    } else if g == k.tok_char_lit {
        "char literal".to_string()
    } else if g == k.tok_affix_num {
        "suffixed/radix/float numeric literal".to_string()
    } else if g == k.tok_block_open {
        "block comment".to_string()
    } else {
        format!("`{}`", text)
    }
}

fn describe_leaf_text(cx: &Wave3Cx, tree: &CstTree, leaf: Option<u32>) -> String {
    let Some(l) = leaf else {
        return "end of file".to_string();
    };
    let g = tree.kind(l);
    let text = cx.spelling(l);
    if g == cx.k.tok_ident {
        format!("`{}`", text)
    } else if g == cx.k.tok_int_lit {
        "integer literal".to_string()
    } else if g == cx.k.tok_str_lit {
        "string literal".to_string()
    } else if g == cx.k.tok_char_lit {
        "char literal".to_string()
    } else if g == cx.k.tok_affix_num {
        "suffixed/radix/float numeric literal".to_string()
    } else if g == cx.k.tok_block_open {
        "block comment".to_string()
    } else {
        format!("`{}`", text)
    }
}

fn first_meaningful_leaf(_cx: &Wave3Cx, tree: &CstTree, node: u32) -> Option<u32> {
    let mut stack = vec![node];
    while let Some(n) = stack.pop() {
        let nd = tree.node(n);
        if nd.flags & FLAG_TRIVIA != 0 {
            continue;
        }
        if nd.child_count == 0 {
            let (s, e) = tree.abs_range(n);
            if e > s {
                return Some(n);
            }
            continue;
        }
        let kids = tree.children(n);
        for c in kids.into_iter().rev() {
            stack.push(c);
        }
    }
    None
}

/// 节点 id 路径（path_to 收集 kind；结构层重根需要真实祖先节点）。
fn node_path_to(tree: &CstTree, from: u32, target: u32, path: &mut Vec<u32>) -> bool {
    if from == target {
        return true;
    }
    path.push(from);
    for c in tree.children(from) {
        if node_path_to(tree, c, target, path) {
            return true;
        }
    }
    path.pop();
    false
}

fn path_to(tree: &CstTree, from: u32, target: u32, path: &mut Vec<u32>) -> bool {
    if from == target {
        return true;
    }
    path.push(tree.kind(from));
    for c in tree.children(from) {
        if path_to(tree, c, target, path) {
            return true;
        }
    }
    path.pop();
    false
}


pub(super) fn retired_await_diag(span: Span) -> Diagnostic {
    syntax_diag("use `future.wait` to wait for a Future", span)
}

pub(super) fn surface_shape_of_token(text: &str) -> Option<SurfaceFact> {
    match text {
        "{" => Some(SurfaceFact::OwnedShape),
        "[" | ".." | "..=" => Some(SurfaceFact::OwnedToken),
        _ => None,
    }
}

fn syntax_diag(msg: &str, span: Span) -> Diagnostic {
    Diagnostic::new(Stage::Text, "source.syntax", msg.to_string(), span)
}
