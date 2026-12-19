//! Wave 3 leaf-level expectation Walker (PLAN-018 T-03).
//! Ported verbatim from crates/core/src/source/cst/project.rs for 4-tuple parity.

use ace_source_ast::diag::{Diagnostic, Span, Stage, SurfaceFact};
use ace_source_ast::profile::SourceProfile;

use super::kinds::Wave3Kinds;
use super::structural::{
    describe_g, is_kw_leaf, raw_describe, retired_await_diag, skip_fn_type_leaves,
    skip_type_arguments, surface_shape_of_token,
};
use super::Wave3Cx;

pub(super) struct Walker<'c, 'a> {
    cx: &'c Wave3Cx<'a>,
    leaves: &'c [(u32, u32, String)],
    pub(super) i: usize,
    lines: Vec<u32>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Br {
    Paren,
    Call,
    Ctor,
}

impl<'c, 'a> Walker<'c, 'a> {
    pub(super) fn new(cx: &'c Wave3Cx<'a>, leaves: &'c [(u32, u32, String)]) -> Self {
        // 行号：换行位置一次扫描 + 二分（后缀叶列可达全树——逐叶前缀计数
        // 是 O(n²)，567 语料差分会到分钟级）。
        let total = cx.snap.len();
        let text = cx.snap.read_str(0, total).unwrap_or_default();
        let bytes = text.as_bytes();
        let nl: Vec<u64> = bytes
            .iter()
            .enumerate()
            .filter(|(_, &b)| b == b'\n')
            .map(|(i, _)| i as u64)
            .collect();
        let mut lines = Vec::with_capacity(leaves.len());
        for (n, _, _) in leaves {
            let (s, e) = cx.tree.abs_range(*n);
            // 旧 lexer：多行 token 记结束行。
            let _ = s;
            lines.push(1 + nl.partition_point(|&x| x < e.min(total)) as u32);
        }
        Walker {
            cx,
            leaves,
            i: 0,
            lines,
        }
    }

    fn k(&self) -> &'a Wave3Kinds {
        self.cx.k
    }
    pub(super) fn at(&self, idx: usize) -> Option<(Span, u32, &str, u32)> {
        let (n, g, s) = self.leaves.get(idx)?;
        Some((self.cx.span_of(*n), *g, s.as_str(), self.lines[idx]))
    }
    fn cur(&self) -> Option<(Span, u32, &str, u32)> {
        self.at(self.i)
    }
    fn eof_span(&self) -> Span {
        let end = self.cx.snap.len() as usize;
        Span { start: end, end }
    }
    fn syntax(&self, msg: String) -> Diagnostic {
        let span = self.cur().map(|c| c.0).unwrap_or_else(|| self.eof_span());
        Diagnostic::new(Stage::Text, "source.syntax", msg, span)
    }
    fn unsupported(&self, msg: String, span: Span) -> Diagnostic {
        // PLAN-969 (AUDIT-03): every projector "not part of this source
        // profile" refusal carries the structured surface fact.
        Diagnostic::new(Stage::Text, "source.unsupported", msg, span)
            .tagged(SurfaceFact::ProfileSurface)
    }
    fn describe_cur(&self) -> String {
        match self.cur() {
            Some((_, g, text, _)) => describe_g(g, text, self.k()),
            None => "end of file".to_string(),
        }
    }
    fn prev_line(&self) -> u32 {
        if self.i == 0 {
            1
        } else {
            self.lines[self.i - 1]
        }
    }
    fn is_kw(&self, g: u32, text: &str) -> bool {
        is_kw_leaf(g, self.k()) || text == "fn"
    }
    fn is_reserved(&self, g: u32) -> bool {
        g == self.k().tok_r_move || g == self.k().tok_r_to
    }
    fn is_raw(&self, g: u32) -> bool {
        let k = self.k();
        // PLAN-981：AGE 作者面合法使用浮点字面量，本面不把 affix-num 当裸 token。
        let affix = g == k.tok_affix_num && !self.cx.age_face && !self.cx.profile.is_numeric();
        affix || g == k.tok_str_lit || g == k.tok_char_lit || g == k.tok_block_open
    }

    /// 块体：语句序列到 `}`（或 EOF 错误）。
    pub(super) fn walk_block_body(&mut self, script_top: bool) -> Option<Diagnostic> {
        loop {
            // skip semis
            while matches!(self.cur(), Some((_, _, ";", _))) {
                self.i += 1;
            }
            match self.cur() {
                None => {
                    if script_top {
                        return None;
                    }
                    // 区域截断（恢复 sync 停在 `}`）：区域后首 token 代 cur——
                    // 旧语义是分隔纪律/块闭合检查，不是文件 EOF。
                    let region_end = self
                        .leaves
                        .last()
                        .map(|(n, _, _)| self.cx.tree.abs_range(*n).1)
                        .unwrap_or(0);
                    if let Some((g, text, span)) = self.cx.leaf_after(region_end) {
                        let k = self.k();
                        if text == *"}" {
                            return None;
                        }
                        let cur_line = self.cx.line_of_pos(span.start as u64);
                        let prev_line = self
                            .leaves
                            .last()
                            .map(|(n, _, _)| self.cx.line_of_pos(self.cx.tree.abs_range(*n).0))
                            .unwrap_or(0);
                        if text != *";" && cur_line <= prev_line {
                            let mut diag = Diagnostic::new(
                                Stage::Text,
                                "source.syntax",
                                format!(
                                    "expected `;`, newline or `}}`, found {}",
                                    describe_g(g, &text, k)
                                ),
                                span,
                            );
                            if let Some(fact) = surface_shape_of_token(&text) {
                                diag = diag.tagged(fact);
                            }
                            return Some(diag);
                        }
                        return Some(Diagnostic::new(
                            Stage::Text,
                            "source.syntax",
                            format!(
                                "expected statement or `}}`, found {}",
                                describe_g(g, &text, k)
                            ),
                            span,
                        ));
                    }
                    return Some(
                        self.syntax("expected statement or `}`, found end of file".into()),
                    );
                }
                Some((_, _, "}", _)) => {
                    self.i += 1;
                    return None;
                }
                Some(_) => {
                    if let Some(d) = self.walk_stmt_head(script_top) {
                        return Some(d);
                    }
                }
            }
        }
    }

    /// 语句分隔检查（`;`/`}`/换行）。
    fn sep_check(&self) -> Option<Diagnostic> {
        match self.cur() {
            None => None,
            Some((_, _, ";", _)) | Some((_, _, "}", _)) => None,
            Some((_, _, _, line)) if line > self.prev_line() => None,
            Some((_, _, text, _)) => {
                let mut diag = self.syntax(format!(
                    "expected `;`, newline or `}}`, found {}",
                    self.describe_cur()
                ));
                if let Some(fact) = surface_shape_of_token(text) {
                    diag = diag.tagged(fact);
                }
                Some(diag)
            }
        }
    }

    pub(super) fn walk_stmt_head(&mut self, script_top: bool) -> Option<Diagnostic> {
        let k = self.k();
        let (sp, g, text, _) = self.cur()?;
        let wide = self.cx.profile.surface_is_scalar_or_wider();
        match text {
            "let" | "var" => {
                let kw = sp;
                self.i += 1;
                // name
                let (nsp, ng, ntext, _) = match self.cur() {
                    Some(c) => c,
                    None => {
                        return Some(self.syntax("expected local name, found end of file".into()))
                    }
                };
                if ng != k.tok_ident {
                    return Some(self.name_error(ng, ntext, nsp, "local name"));
                }
                self.i += 1;
                // The recovered error region can start at a valid list annotation.
                let annotation = self.i;
                while self.cx.profile.is_auto_language()
                    && matches!(self.cur(), Some((_, _, "[", _)))
                    && matches!(self.at(self.i + 1), Some((_, _, "]", _)))
                {
                    self.i += 2;
                }
                if self.i != annotation {
                    if let Some(d) = self.walk_closure_param_type() {
                        return Some(d);
                    }
                } else if let Some((asp, ag, atext, _)) = self.cur() {
                    let is_type = atext == "int" || atext == "i32" || atext == "bool";
                    // PLAN-928（T-04）：collections 词域——Str/char(closures) 收，
                    // 小写 str/char 拒；text 面三词全收。
                    let coll_ok = self.cx.profile.is_collections()
                        && (atext == "Str"
                            || (atext == "str" && self.cx.profile.is_auto_language())
                            || (atext == "char" && self.cx.profile.is_closures()));
                    let admits_text = self.cx.profile.is_text();
                    if ag == k.tok_ident
                        && !admits_text
                        && !coll_ok
                        && matches!(atext, "str" | "Str" | "char")
                    {
                        return Some(self.unsupported(
                            format!("type `{}` is not part of this source profile", atext),
                            asp,
                        ));
                    }
                    let ident_type = ag == k.tok_ident
                        && ((admits_text && matches!(atext, "str" | "Str" | "char"))
                            || coll_ok
                            || self.cx.profile.is_entry_unit() && atext == "void"
                            || self.cx.profile.is_record());
                    if is_type || ident_type {
                        let age_list = self.cx.age_face && atext == "List";
                        self.i += 1;
                        if age_list {
                            self.i = skip_type_arguments(self.leaves, self.i);
                        }
                    } else if ag == k.tok_ident || self.is_reserved(ag) {
                        return Some(self.unsupported(
                            format!("type `{}` is not part of this source profile", atext),
                            asp,
                        ));
                    }
                }
                // `=`
                match self.cur() {
                    Some((_, _, "=", _)) => {
                        self.i += 1;
                    }
                    _ => {
                        let last_end = self.at(self.i - 1).map(|c| c.0.end).unwrap_or(kw.end);
                        return Some(
                            self.unsupported(
                                "locals must be initialized at declaration in this source profile"
                                    .into(),
                                Span {
                                    start: kw.start,
                                    end: last_end,
                                },
                            ),
                        );
                    }
                }
                if let Some(d) = self.walk_expr(false) {
                    return Some(d);
                }
                self.sep_check()
            }
            "return" => {
                self.i += 1;
                if script_top {
                    return Some(Diagnostic::new(
                        Stage::Text,
                        "source.entry-top-return",
                        "a script's result is its trailing expression; `return` is not part of the script form (use a declared `fn main` for an explicit exit)",
                        sp,
                    ));
                }
                if let Some(d) = self.walk_expr(false) {
                    return Some(d);
                }
                self.sep_check()
            }
            "if" => loop {
                self.i += 1;
                if let Some(d) = self.walk_condition() {
                    return Some(d);
                }
                if let Some(d) = self.expect_text("{") {
                    return Some(d);
                }
                if let Some(d) = self.walk_block_body(false) {
                    return Some(d);
                }
                if matches!(self.cur(), Some((_, _, "else", _))) {
                    self.i += 1;
                    if matches!(self.cx.profile, SourceProfile::Auto | SourceProfile::AgePackage)
                        && matches!(self.cur(), Some((_, _, "if", _)))
                    {
                        continue;
                    }
                    if let Some(d) = self.expect_text("{") {
                        return Some(d);
                    }
                    if let Some(d) = self.walk_block_body(false) {
                        return Some(d);
                    }
                }
                break self.sep_check();
            },
            "while" => {
                // PLAN-984 (B-SHELL): plain `while` is part of the Auto
                // language face; the other wide faces keep the refusal.
                if wide && !self.cx.profile.is_auto_language() {
                    return Some(self.unsupported(
                        "`while` is not part of this source profile; conditional loops use `for <condition> { ... }`".into(),
                        sp,
                    ));
                }
                self.i += 1;
                if let Some(d) = self.walk_condition() {
                    return Some(d);
                }
                if let Some(d) = self.expect_text("{") {
                    return Some(d);
                }
                if let Some(d) = self.walk_block_body(false) {
                    return Some(d);
                }
                self.sep_check()
            }
            "for" => {
                // PLAN-928（T-03）：collections/closures 面 `for x in <list>`。
                if self.cx.profile.is_collections() {
                    self.i += 1;
                    match self.cur() {
                        Some((_, ng, _, _)) if ng == k.tok_ident => {
                            self.i += 1;
                        }
                        _ => {
                            let (spn, gn, tn, _) = match self.cur() {
                                Some(c) => c,
                                None => {
                                    return Some(self.syntax(
                                        "expected iteration binding, found end of file".into(),
                                    ))
                                }
                            };
                            return Some(self.name_error(gn, tn, spn, "iteration binding"));
                        }
                    }
                    match self.cur() {
                        Some((_, _, "in", _)) => {
                            self.i += 1;
                        }
                        _ => {
                            return Some(self.syntax(format!(
                                "expected `in` after the `for` binding, found {}",
                                self.describe_cur()
                            )));
                        }
                    }
                    // 合同 C7：迭代器是裸 List 局部名（非表达式）。
                    match self.cur() {
                        Some((_, ig, _, _)) if ig == k.tok_ident => {
                            self.i += 1;
                        }
                        _ => {
                            let (spn, gn, tn, _) = match self.cur() {
                                Some(c) => c,
                                None => return Some(self.syntax("expected for-in iterator (a List local), found end of file".into())),
                            };
                            return Some(self.name_error(
                                gn,
                                tn,
                                spn,
                                "for-in iterator (a List local)",
                            ));
                        }
                    }
                    if let Some(d) = self.expect_text("{") {
                        return Some(d);
                    }
                    if let Some(d) = self.walk_block_body(false) {
                        return Some(d);
                    }
                    return self.sep_check();
                }
                if !wide {
                    return Some(
                        self.unsupported("`for` is not part of this source profile".into(), sp),
                    );
                }
                self.i += 1;
                if let Some(d) = self.walk_condition() {
                    return Some(d);
                }
                if let Some(d) = self.expect_text("{") {
                    return Some(d);
                }
                if let Some(d) = self.walk_block_body(false) {
                    return Some(d);
                }
                self.sep_check()
            }
            "is" if self.cx.profile.is_collections() => {
                // PLAN-928（T-03）：`is <local> { Arm [(v)]? -> { .. } }`。
                self.i += 1;
                match self.cur() {
                    Some((_, sg, _, _)) if sg == k.tok_ident => {
                        self.i += 1;
                    }
                    _ => {
                        let (spn, gn, tn, _) = match self.cur() {
                            Some(c) => c,
                            None => {
                                return Some(
                                    self.syntax("expected scrutinee, found end of file".into()),
                                )
                            }
                        };
                        return Some(self.name_error(gn, tn, spn, "scrutinee"));
                    }
                }
                if let Some(d) = self.expect_text("{") {
                    return Some(d);
                }
                loop {
                    while matches!(self.cur(), Some((_, _, ";", _))) {
                        self.i += 1;
                    }
                    match self.cur() {
                        None => return Some(self.syntax("expected `}` before end of file".into())),
                        Some((_, _, "}", _)) => {
                            self.i += 1;
                            break;
                        }
                        Some((_, ag, _, _)) if ag == k.tok_ident => {
                            // 限定形式 `Enum.Name`
                            self.i += 1;
                            if let Some((_, _, ".", _)) = self.cur() {
                                self.i += 1;
                                match self.cur() {
                                    Some((_, pg, _, _)) if pg == k.tok_ident => {
                                        self.i += 1;
                                    }
                                    _ => {
                                        let (spn, gn, tn, _) =
                                            match self.cur() {
                                                Some(c) => c,
                                                None => return Some(
                                                    self.syntax(
                                                        "expected arm pattern, found end of file"
                                                            .into(),
                                                    ),
                                                ),
                                            };
                                        return Some(self.name_error(gn, tn, spn, "arm pattern"));
                                    }
                                }
                            }
                            // 载荷绑定 `(v)`
                            if let Some((_, _, "(", _)) = self.cur() {
                                self.i += 1;
                                match self.cur() {
                                    Some((_, bg, _, _)) if bg == k.tok_ident => {
                                        self.i += 1;
                                    }
                                    _ => {
                                        let (spn, gn, tn, _) = match self.cur() {
                                            Some(c) => c,
                                            None => return Some(self.syntax("expected arm payload binding, found end of file".into())),
                                        };
                                        return Some(self.name_error(
                                            gn,
                                            tn,
                                            spn,
                                            "arm payload binding",
                                        ));
                                    }
                                }
                                match self.cur() {
                                    Some((_, _, ")", _)) => {
                                        self.i += 1;
                                    }
                                    _ => {
                                        return Some(self.syntax(
                                            "expected `)` after the arm payload binding".into(),
                                        ))
                                    }
                                }
                            }
                            match self.cur() {
                                Some((_, _, "->", _)) => {
                                    self.i += 1;
                                }
                                _ => {
                                    return Some(
                                        self.syntax("expected `->` after the arm pattern".into()),
                                    )
                                }
                            }
                            if let Some(d) = self.expect_text("{") {
                                return Some(d);
                            }
                            if let Some(d) = self.walk_block_body(false) {
                                return Some(d);
                            }
                        }
                        Some((_, t2, _, _)) => {
                            return Some(
                                self.syntax(format!("expected an arm pattern, found `{}`", t2)),
                            );
                        }
                    }
                }
                self.sep_check()
            }
            "loop" => {
                self.i += 1;
                if let Some(d) = self.expect_text("{") {
                    return Some(d);
                }
                if let Some(d) = self.walk_block_body(false) {
                    return Some(d);
                }
                self.sep_check()
            }
            "break" | "continue" => {
                self.i += 1;
                self.sep_check()
            }
            _ => {
                if self.is_reserved(g) {
                    return Some(self.unsupported(
                        format!("`{}` is not part of this source profile", text),
                        sp,
                    ));
                }
                if g == k.tok_ident {
                    // 赋值/路径/索引赋值/表达式语句（旧投机臂）。
                    if let Some((_, _, t2, _)) = self.at(self.i + 1) {
                        if t2 == "[" {
                            // PLAN-964（L-16/L-20/L-48）：索引赋值
                            // `base[key] = value`——对象动态键写与 List
                            // 整数索引写共用（resolve 按 base 类型分派）。
                            self.i += 2; // ident + `[`
                            if let Some(d) = self.walk_expr(true) {
                                return Some(d);
                            }
                            if let Some(d) = self.expect_text("]") {
                                return Some(d);
                            }
                            if let Some(d) = self.expect_text("=") {
                                return Some(d);
                            }
                            if let Some(d) = self.walk_expr(false) {
                                return Some(d);
                            }
                            return self.sep_check();
                        }
                        if t2 == "=" || t2 == "." {
                            // 路径：ident (. ident)* 然后 `=`
                            let mark = self.i;
                            self.i += 1;
                            let mut is_assign = true;
                            while matches!(self.cur(), Some((_, _, ".", _))) {
                                if !self.cx.profile.is_record() {
                                    let dsp = self.cur().unwrap().0;
                                    return Some(self.unsupported(
                                        "field access is not part of this source profile".into(),
                                        dsp,
                                    ));
                                }
                                self.i += 1;
                                match self.cur() {
                                    Some((_, fg, ftext, _)) if fg == k.tok_ident => {
                                        let _ = ftext;
                                        self.i += 1;
                                    }
                                    Some((fsp, fg, ftext, _)) => {
                                        return Some(self.name_error(
                                            fg,
                                            ftext,
                                            fsp,
                                            "field name after `.`",
                                        ));
                                    }
                                    None => {
                                        return Some(
                                            self.syntax(
                                                "expected field name after `.`, found end of file"
                                                    .into(),
                                            ),
                                        )
                                    }
                                }
                            }
                            if !matches!(self.cur(), Some((_, _, "=", _))) {
                                is_assign = false;
                            }
                            if !is_assign {
                                self.i = mark;
                                let start = self.cur().map(|c| c.0).unwrap_or(sp);
                                if let Some(d) = self.walk_expr(false) {
                                    return Some(d);
                                }
                                let end = self.at(self.i - 1).map(|c| c.0.end).unwrap_or(start.end);
                                if !self.cx.allows_expr_stmt() {
                                    return Some(self.unsupported(
                                        "expression statements are not part of this source profile; calls are only allowed in initializers, assignments, returns and conditions".into(),
                                        Span { start: start.start, end },
                                    ));
                                }
                                return self.sep_check();
                            }
                            self.i += 1; // `=`
                            if let Some(d) = self.walk_expr(false) {
                                return Some(d);
                            }
                            return self.sep_check();
                        }
                    }
                }
                if g == k.tok_ident || text == "true" || text == "false" || g == k.tok_int_lit {
                    let start = sp;
                    if let Some(d) = self.walk_expr(false) {
                        return Some(d);
                    }
                    let end = self.at(self.i - 1).map(|c| c.0.end).unwrap_or(start.end);
                    if !self.cx.allows_expr_stmt() {
                        return Some(self.unsupported(
                            "expression statements are not part of this source profile; calls are only allowed in initializers, assignments, returns and conditions".into(),
                            Span { start: start.start, end },
                        ));
                    }
                    return self.sep_check();
                }
                Some(self.syntax(format!("expected statement, found {}", self.describe_cur())))
            }
        }
    }

    fn name_error(&self, g: u32, text: &str, sp: Span, what: &str) -> Diagnostic {
        if self.is_raw(g) {
            return self.unsupported(
                format!(
                    "{} cannot be used as a name in this source profile",
                    raw_describe(g, text, self.k())
                ),
                sp,
            );
        }
        if self.is_kw(g, text) || self.is_reserved(g) {
            return self.unsupported(format!("keyword `{}` cannot be used as a name", text), sp);
        }
        self.syntax(format!(
            "expected {}, found {}",
            what,
            describe_g(g, text, self.k())
        ))
    }

    fn expect_text(&mut self, t: &str) -> Option<Diagnostic> {
        match self.cur() {
            Some((_, _, x, _)) if x == t => {
                self.i += 1;
                None
            }
            _ => Some(self.syntax(format!("expected `{}`, found {}", t, self.describe_cur()))),
        }
    }

    /// 二元算子表（按 profile）：Some(prec) = 本面算子；None = 非算子。
    fn prec_of(&self, text: &str) -> Option<u8> {
        if self.cx.profile.surface_is_scalar_or_wider() {
            match text {
                "||" => Some(1),
                "&&" => Some(2),
                "==" | "!=" => Some(3),
                "<" | ">" | "<=" | ">=" => Some(4),
                "+" | "-" => Some(5),
                "*" | "/" | "%" => Some(6),
                _ => None,
            }
        } else {
            match text {
                "<" => Some(1),
                "+" => Some(2),
                "*" => Some(3),
                _ => None,
            }
        }
    }
    fn op_of_other_surface(&self, text: &str) -> bool {
        if self.cx.profile.surface_is_scalar_or_wider() {
            return false;
        }
        matches!(
            text,
            "||" | "&&" | "==" | "!=" | ">" | "<=" | ">=" | "-" | "/" | "%"
        )
    }

    /// PLAN-928（T-07）：`( 参数? ) =>` 闭包头前瞻（token 级；镜像旧
    /// closure_header_ahead 的匹配 `)` 后随 `=>` 判定）。
    fn closure_header_ahead_tokens(&self, open: usize) -> bool {
        let mut depth = 0usize;
        let mut j = open;
        while let Some((_, _, t, _)) = self.at(j) {
            if t == "(" {
                depth += 1;
            } else if t == ")" {
                depth -= 1;
                if depth == 0 {
                    return matches!(self.at(j + 1), Some((_, _, "=>", _)));
                }
            }
            j += 1;
        }
        false
    }

    /// F-941-11（PLAN-941 r8）：lambda 头/参数/body 期望游走——镜像旧 parser
    /// `closure_expr`：`(`、参数名（旧 expect_ident("lambda parameter")）+
    /// 注解（旧 param_type→closures_type）序列、`,` 或 `)`、`=>`、`{` 块体
    /// （旧 body_machine）或表达式体（旧 expr）。入参 `i` 在 `(`（可选的
    /// `move` 前缀由调用方消费）；返回 Some = 分歧点首诊断。
    fn walk_closure_expr(&mut self) -> Option<Diagnostic> {
        let k = self.k();
        self.i += 1; // `(`
        if !matches!(self.cur(), Some((_, _, ")", _))) {
            loop {
                // 参数名。
                match self.cur() {
                    Some((_, g, _, _)) if g == k.tok_ident => self.i += 1,
                    Some((sp, g, text, _)) if self.is_kw(g, text) || self.is_reserved(g) => {
                        return Some(self.unsupported(
                            format!("keyword `{}` cannot be used as a name", text),
                            sp,
                        ));
                    }
                    Some((sp, g, text, _)) if self.is_raw(g) => {
                        return Some(self.unsupported(
                            format!(
                                "{} cannot be used as a name in this source profile",
                                raw_describe(g, text, k)
                            ),
                            sp,
                        ));
                    }
                    _ => {
                        return Some(self.syntax(format!(
                            "expected lambda parameter, found {}",
                            self.describe_cur()
                        )));
                    }
                }
                // 参数注解。
                if let Some(d) = self.walk_closure_param_type() {
                    return Some(d);
                }
                // `,` 或 `)`（旧 parser 不收尾逗号：`,` 后重入参数名期望）。
                match self.cur() {
                    Some((_, _, ",", _)) => self.i += 1,
                    Some((_, _, ")", _)) => break,
                    _ => {
                        return Some(self.syntax("expected `,` or `)` in lambda parameters".into()))
                    }
                }
            }
        }
        // `)` 然后 `=>`。
        self.i += 1;
        match self.cur() {
            Some((_, _, "=>", _)) => self.i += 1,
            _ => return Some(self.syntax(format!("expected `=>`, found {}", self.describe_cur()))),
        }
        // body：`{` 块体或表达式体。
        if matches!(self.cur(), Some((_, _, "{", _))) {
            self.i += 1;
            self.walk_block_body(false)
        } else {
            self.walk_expr(false)
        }
    }

    /// F-941-11（PLAN-941 r8）：lambda 参数注解期望游走——镜像旧 parser
    /// `closures_type`：`?T` 糖、`fn(...) [->] R` 函数型（复用
    /// skip_fn_type_leaves）、int/i32/bool、`void`/`Str`/`char`(closures)/
    /// 泛型 `Id<...>`/record 名义 ident（小写 `str` 与非 closures `char`
    /// 具名拒绝）；其余 → "expected a type"。
    fn walk_closure_param_type(&mut self) -> Option<Diagnostic> {
        let k = self.k();
        if matches!(self.cur(), Some((_, _, "?", _))) {
            self.i += 1;
            return self.walk_closure_param_type();
        }
        let Some((sp, g, text, _)) = self.cur() else {
            return Some(self.syntax("expected a type, found end of file".into()));
        };
        if text == "fn" {
            self.i = skip_fn_type_leaves(self.leaves, self.i);
            return None;
        }
        if text == "int" || text == "i32" || text == "bool" {
            self.i += 1;
            return None;
        }
        if g == k.tok_ident {
            if (text == "str" && !self.cx.profile.is_auto_language())
                || (text == "char" && !self.cx.profile.is_closures())
            {
                return Some(self.unsupported(
                    format!("type `{}` is not part of this source profile", text),
                    sp,
                ));
            }
            self.i += 1;
            if matches!(self.cur(), Some((_, _, "<", _))) {
                let mut depth = 0usize;
                while let Some((_, _, t, _)) = self.cur() {
                    if t == "<" {
                        depth += 1;
                    } else if t == ">" {
                        depth -= 1;
                        if depth == 0 {
                            self.i += 1;
                            break;
                        }
                    }
                    self.i += 1;
                }
            }
            return None;
        }
        Some(self.syntax(format!("expected a type, found {}", self.describe_cur())))
    }

    /// PLAN-928（T-03）：`ident <` 位是否为泛型接收——平衡 `<...>` 后随
    /// `.` 才提交（镜像旧 parser 的 generic_scan_commits）。
    fn generic_scan_commits(&self, open_lt: usize) -> bool {
        let k = self.k();
        let mut depth = 0usize;
        let mut j = open_lt;
        while let Some((_, g, text, _)) = self.at(j) {
            if text == "<" {
                depth += 1;
            } else if text == ">" {
                depth -= 1;
                if depth == 0 {
                    return matches!(self.at(j + 1), Some((_, _, ".", _)));
                }
            } else if !(g == k.tok_ident
                || g == k.tok_int_kw
                || g == k.tok_i32
                || g == k.tok_bool
                || (self.cx.profile.is_numeric()
                    && (k.tok_i8_kw == Some(g)
                        || k.tok_u8_kw == Some(g)
                        || k.tok_byte_kw == Some(g)
                        || k.tok_uint_kw == Some(g)
                        || k.tok_u32_kw == Some(g)
                        || k.tok_i64_kw == Some(g)
                        || k.tok_u64_kw == Some(g)
                        || k.tok_float_kw == Some(g)
                        || k.tok_f32_kw == Some(g)
                        || k.tok_double_kw == Some(g)
                        || k.tok_f64_kw == Some(g)))
                || text == ","
                || text == "?")
            {
                return false;
            }
            j += 1;
        }
        false
    }

    /// 表达式游走：primary + 算子/关闭循环（括号帧跟踪，行纪律）。
    fn walk_expr(&mut self, _bracketed: bool) -> Option<Diagnostic> {
        self.walk_expr_context(false)
    }

    fn walk_condition(&mut self) -> Option<Diagnostic> {
        self.walk_expr_context(true)
    }

    fn walk_expr_context(&mut self, condition: bool) -> Option<Diagnostic> {
        let k = self.k();
        let mut frames: Vec<Br> = Vec::new();
        let mut anchored = false; // 算子后需同行 primary
        let wide = self.cx.profile.surface_is_scalar_or_wider();
        loop {
            // ---- primary ----
            let in_br = !frames.is_empty();
            if anchored && !in_br {
                if let Some((psp, _, _, line)) = self.cur() {
                    if line != self.prev_line() {
                        return Some(Diagnostic::new(
                            Stage::Text,
                            "source.syntax",
                            "unbracketed expression cannot continue across a newline",
                            psp,
                        ));
                    }
                }
            }
            let Some((sp, g, text, line)) = self.cur() else {
                return match frames.last() {
                    Some(Br::Call) => Some(self.syntax("expected argument expression".into())),
                    Some(Br::Paren) => Some(self.syntax("expected `)`".into())),
                    Some(Br::Ctor) => Some(self.syntax("unterminated expression".into())),
                    None => Some(self.syntax(format!(
                        "expected expression, found {}",
                        self.describe_cur()
                    ))),
                };
            };
            if g == k.tok_int_lit
                || (g == k.tok_affix_num && (self.cx.profile.is_numeric() || self.cx.age_face))
            {
                self.i += 1;
            } else if text == "-" {
                match self.at(self.i + 1) {
                    Some((dsp, dg, _, dline)) if dg == k.tok_int_lit => {
                        if !in_br && dline != line {
                            return Some(Diagnostic::new(
                                Stage::Text,
                                "source.syntax",
                                "unbracketed expression cannot continue across a newline",
                                dsp,
                            ));
                        }
                        self.i += 2;
                    }
                    _ if wide => {
                        self.i += 1;
                        anchored = true;
                        continue;
                    }
                    Some((esp, eg, etext, _))
                        if eg == k.tok_ident
                            || etext == "true"
                            || etext == "false"
                            || etext == "(" =>
                    {
                        return Some(self.unsupported(
                            "unary minus is only supported directly before an integer literal in this source profile".into(),
                            sp.join(esp),
                        ));
                    }
                    _ => return Some(self.syntax("expected expression after `-`".into())),
                }
            } else if g == k.tok_str_lit || g == k.tok_char_lit {
                if self.cx.profile.admits_text_literals() {
                    self.i += 1;
                } else {
                    return Some(self.unsupported(
                        format!(
                            "{} `{}` is not part of this source profile",
                            raw_describe(g, text, k),
                            text
                        ),
                        sp,
                    ));
                }
            } else if text == "true" || text == "false" {
                self.i += 1;
            } else if matches!(text, "ext" | "has" | "spec" | "spawn") && self.cx.age_face {
                self.i += 1;
            } else if text == "!" {
                if wide {
                    self.i += 1;
                    anchored = true;
                    continue;
                }
                return Some(
                    self.unsupported("unary `!` is not part of this source profile".into(), sp),
                );
            } else if text == "+" && wide {
                return Some(
                    self.unsupported("unary `+` is not part of this source profile".into(), sp),
                );
            } else if text == "type" || text == "static" || text == "mut" {
                return Some(self.unsupported(
                    format!("`{}` is not a value in this source profile", text),
                    sp,
                ));
            } else if g == k.tok_r_move
                && self.cx.profile.is_closures()
                && self.closure_header_ahead_tokens(self.i + 1)
            {
                // F-941-11（PLAN-941 r8）：`move ( 参数 ) =>`——镜像旧 parser 的
                // move 闭包分支（closure_expr(true)）：消费 `move` 后走 lambda
                // 头期望游走，不落入 reserved 关键字拒绝。
                self.i += 1;
                if let Some(d) = self.walk_closure_expr() {
                    return Some(d);
                }
            } else if g == k.tok_r_await
                && (self.cx.profile.is_scheduler() || self.cx.profile.is_auto_language()
                    || self.cx.profile.is_age_family())
            {
                return Some(retired_await_diag(sp));
            } else if g == k.tok_r_go
                && (self.cx.profile.is_scheduler() || self.cx.profile.is_auto_language())
            {
                self.i += 1;
                anchored = true;
                continue;
            } else if self.is_reserved(g) {
                return Some(self.unsupported(
                    format!("keyword `{}` is not part of this source profile", text),
                    sp,
                ));
            } else if self.is_raw(g) {
                let msg = if g == k.tok_affix_num || g == k.tok_block_open {
                    format!(
                        "{} `{}` is not part of this source profile",
                        raw_describe(g, text, k),
                        text
                    )
                } else {
                    format!(
                        "{} `{}` is not part of this source profile",
                        raw_describe(g, text, k),
                        text
                    )
                };
                return Some(self.unsupported(msg, sp));
            } else if text == "["
                && self.cx.profile.is_auto_language()
                && matches!(self.at(self.i + 1), Some((_, _, "]", _)))
            {
                self.i += 2;
            } else if text == "(" {
                if self.cx.profile.is_closures() && self.closure_header_ahead_tokens(self.i) {
                    // F-941-11（PLAN-941 r8）：`( 参数 ) =>` lambda 头——镜像旧
                    // parser 的 `(` 闭包优先分支（closure_header_ahead →
                    // closure_expr）：按参数/注解/`=>`/body 期望序列游走，不落入
                    // Br::Paren 把参数注解当括号表达式（整源会把后续错误误报到
                    // 前一个合法 lambda 的注解上）。lambda 完成后按值进入算子循环。
                    if let Some(d) = self.walk_closure_expr() {
                        return Some(d);
                    }
                } else {
                    self.i += 1;
                    frames.push(Br::Paren);
                    anchored = false;
                    continue;
                }
            } else if text == "." && self.cx.profile.is_record() {
                // leading-dot self
                self.i += 1;
                match self.cur() {
                    Some((_, mg, _, _)) if mg == k.tok_ident => {
                        self.i += 1;
                        if matches!(self.cur(), Some((_, _, "(", l2)) if in_br || l2 == self.prev_line())
                        {
                            self.i += 1;
                            if matches!(self.cur(), Some((_, _, ")", _))) {
                                self.i += 1;
                                // 旧怪癖保真：空实参 leading-dot 调用后旧 parser
                                // continue-'outer 重入 primary（不落回算子循环）——
                                // 下一 token 须能起始 primary；anchored 保持，未
                                // 括号待归约时锚定调用行（L04/L05/FIN864B 差分）。
                                continue;
                            } else {
                                frames.push(Br::Call);
                                anchored = false;
                                continue;
                            }
                        }
                    }
                    _ => {
                        return Some(self.syntax(format!(
                            "expected field or method name after `.`, found {}",
                            self.describe_cur()
                        )))
                    }
                }
            } else if g == k.tok_ident
                && self.cx.profile.is_closures()
                && text == "async"
                && self.closure_header_ahead_tokens(self.i + 1)
            {
                // PLAN-928（T-07）：`async (参数) =>` —— 闭包面前缀保留名
                // （镜像旧 parser 的 async 闭包拒绝；专用码）。
                return Some(Diagnostic::new(
                    Stage::Text,
                    "source.closure-unsupported",
                    "async closures are not supported by the closures source profile".to_string(),
                    sp,
                ));
            } else if g == k.tok_ident {
                // PLAN-928（T-03）：`List<T>` 接收位——平衡 `<...>` 后随 `.`
                // 才提交（镜像旧 generic_scan_commits；普通 `a < b` 比较不受
                // 影响——扫描失败即落回普通 ident + 二元 `<`）。
                if self.cx.profile.is_collections() {
                    if let Some((_, _, "<", _)) = self.at(self.i + 1) {
                        if self.generic_scan_commits(self.i + 1) {
                            self.i += 1;
                            let mut depth = 0usize;
                            loop {
                                match self.cur() {
                                    Some((_, _, "<", _)) => depth += 1,
                                    Some((_, _, ">", _)) => depth -= 1,
                                    Some(_) => {}
                                    None => break,
                                }
                                self.i += 1;
                                if depth == 0 {
                                    break;
                                }
                            }
                            anchored = false;
                            if let Some(d) = self.after_value(&mut frames, &mut anchored) {
                                return d;
                            }
                            continue;
                        }
                    }
                }
                // ctor（record 面，`{` 同行或括号内）
                if self.cx.profile.is_record()
                    && (!condition || in_br || matches!(self.at(self.i + 3), Some((_, _, ":", _))))
                {
                    if let Some((_, _, "{", l2)) = self.at(self.i + 1) {
                        if in_br || l2 == line {
                            self.i += 2;
                            if matches!(self.cur(), Some((_, _, "}", _))) {
                                self.i += 1;
                                // 旧怪癖保真：空 ctor `Ty { }` 同样走 continue-
                                // 'outer 重入 primary（edge#47 差分）。
                                continue;
                            } else {
                                frames.push(Br::Ctor);
                                // label?
                                self.take_label();
                                anchored = false;
                                continue;
                            }
                        }
                    }
                }
                // call（`(` 同行或括号内）
                if let Some((_, _, "(", l2)) = self.at(self.i + 1) {
                    if in_br || l2 == line {
                        self.i += 2;
                        if matches!(self.cur(), Some((_, _, ")", _))) {
                            self.i += 1;
                        } else {
                            frames.push(Br::Call);
                            self.take_label();
                            anchored = false;
                            continue;
                        }
                    } else {
                        self.i += 1;
                    }
                } else {
                    self.i += 1;
                }
            } else if text == "{"
                && (self.cx.profile.is_aggregates() || self.cx.profile.is_closures())
            {
                // PLAN-964（L-16/L-20）：裸对象字面量 `{ k: v, ... }`——
                // 键为 ident/字符串字面量；值为表达式；`,` 分隔；`}` 收尾。
                self.i += 1;
                loop {
                    match self.cur() {
                        None => return Some(self.syntax("unterminated object literal".into())),
                        Some((_, _, "}", _)) => {
                            self.i += 1;
                            break;
                        }
                        Some((ksp, kg, ktxt, _)) if kg == k.tok_ident || kg == k.tok_str_lit => {
                            let _ = ksp;
                            let _ = ktxt;
                            self.i += 1;
                            if let Some(d) = self.expect_text(":") {
                                return Some(d);
                            }
                            if let Some(d) = self.walk_expr(true) {
                                return Some(d);
                            }
                            match self.cur() {
                                Some((_, _, ",", _)) => {
                                    self.i += 1;
                                }
                                Some((_, _, "}", _)) => {
                                    self.i += 1;
                                    break;
                                }
                                _ => {
                                    return Some(
                                        self.syntax(
                                            "expected `,` or `}` in an object literal".into(),
                                        ),
                                    )
                                }
                            }
                        }
                        Some((_, _, other, _)) => {
                            return Some(
                                self.syntax(format!("expected object key, found `{other}`")),
                            )
                        }
                    }
                }
                // 对象字面量是完整值：落入算子/收尾循环（不得 continue 到
                // primary——下一个语句关键字会被误报"expected expression"）。
                anchored = false;
                if let Some(d) = self.after_value(&mut frames, &mut anchored) {
                    return d;
                }
                if frames.is_empty() && !anchored {
                    return None;
                }
                if anchored {
                    continue;
                }
            } else if self.is_kw(g, text)
                || text == ")"
                || text == "}"
                || text == ","
                || text == ";"
                || text == "{"
                || text == "="
                || text == ":"
                || text == "]"
                || text == "["
            {
                return Some(self.syntax(format!(
                    "expected expression, found {}",
                    if g == k.tok_ident {
                        "token".to_string()
                    } else {
                        format!("`{}`", text)
                    }
                )));
            } else {
                return Some(self.syntax(format!("expected expression, found `{}`", text)));
            }
            // ---- operator / close loop ----
            anchored = false;
            if let Some(d) = self.after_value(&mut frames, &mut anchored) {
                return d;
            }
            if frames.is_empty() && !anchored {
                return None;
            }
            if anchored {
                continue;
            }
            // 括号内等待下一 primary（刚 push 了帧）
        }
    }

    fn take_label(&mut self) {
        if let (Some((_, g, _, _)), Some((_, _, ":", _))) = (self.cur(), self.at(self.i + 1)) {
            if g == self.k().tok_ident {
                self.i += 2;
            }
        }
    }

    /// 值完成后：算子/点后缀/关闭括号/逗号。返回 Some(Some(diag)) = 错误；
    /// Some(None) = 表达式结束；None = 继续（已消费算子，anchored 置位）。
    fn after_value(
        &mut self,
        frames: &mut Vec<Br>,
        anchored: &mut bool,
    ) -> Option<Option<Diagnostic>> {
        let k = self.k();
        loop {
            let in_br = !frames.is_empty();
            // PLAN-964（L-16/L-20/L-48）：索引后缀 `base[key]`——对象动态键
            // 读与 List 整数索引共用此步（resolve 按 base 类型分派）。
            if let Some((dsp, _, "[", dline)) = self.cur() {
                if !in_br && dline != self.prev_line() {
                    return Some(Some(Diagnostic::new(
                        Stage::Text,
                        "source.syntax",
                        "unbracketed expression cannot continue across a newline",
                        dsp,
                    )));
                }
                self.i += 1;
                if let Some(d) = self.walk_expr(true) {
                    return Some(Some(d));
                }
                if let Some(d) = self.expect_text("]") {
                    return Some(Some(d));
                }
                continue;
            }
            // 点后缀
            if let Some((dsp, _, ".", dline)) = self.cur() {
                let is_record = self.cx.profile.is_record();
                let is_text = self.cx.profile.is_text();
                let admits_text = is_text || self.cx.profile.admits_text_literals();
                let next = self.at(self.i + 1);
                if let Some((span, kind, _, _)) = next {
                    if kind == k.tok_r_await
                        && (self.cx.profile.is_auto_language()
                            || self.cx.profile.is_scheduler()
                            || self.cx.profile.is_age_family()
                            || self.cx.age_face)
                    {
                        return Some(Some(retired_await_diag(span)));
                    }
                }
                let next_is_to = matches!(next, Some((_, ng, _, _)) if ng == k.tok_r_to);
                if is_record && !(next_is_to && admits_text) {
                    if !in_br && dline != self.prev_line() {
                        return Some(Some(Diagnostic::new(
                            Stage::Text,
                            "source.syntax",
                            "unbracketed expression cannot continue across a newline",
                            dsp,
                        )));
                    }
                    self.i += 1;
                    match self.cur() {
                        Some((_, mg, _, _))
                            if mg == k.tok_r_move
                                && (is_text || self.cx.profile.is_collections()) =>
                        {
                            self.i += 1;
                            continue;
                        }
                        Some((_, _, "mut", _)) => {
                            self.i += 1;
                            continue;
                        }
                        Some((_, mg, _, mline)) if mg == k.tok_ident => {
                            self.i += 1;
                            if matches!(self.cur(), Some((_, _, "(", l2)) if in_br || l2 == mline) {
                                self.i += 1;
                                if matches!(self.cur(), Some((_, _, ")", _))) {
                                    self.i += 1;
                                    continue;
                                }
                                frames.push(Br::Call);
                                self.take_label();
                                *anchored = false;
                                return None;
                            }
                            continue;
                        }
                        _ => {
                            return Some(Some(self.syntax(format!(
                                "expected field or method name after `.`, found {}",
                                self.describe_cur()
                            ))))
                        }
                    }
                }
                if admits_text {
                    match next {
                        Some((msp, mg, _, mline)) if mg == k.tok_r_move => {
                            if !in_br && mline != self.prev_line() {
                                return Some(Some(Diagnostic::new(
                                    Stage::Text,
                                    "source.syntax",
                                    "unbracketed expression cannot continue across a newline",
                                    msp,
                                )));
                            }
                            self.i += 2;
                            continue;
                        }
                        Some((_, mg, _, _)) if mg == k.tok_r_to => {
                            self.i += 2;
                            if let Some(d) = self.expect_text("(") {
                                return Some(Some(d));
                            }
                            match self.cur() {
                                Some((_, wg, w, _))
                                    if wg == k.tok_ident && (w == "str" || w == "Str") =>
                                {
                                    self.i += 1;
                                }
                                _ => {
                                    return Some(Some(
                                        self.syntax("`.to` expects `str` or `Str`".into()),
                                    ))
                                }
                            }
                            if let Some(d) = self.expect_text(")") {
                                return Some(Some(d));
                            }
                            continue;
                        }
                        Some((_, mg, mname, mline)) if mg == k.tok_ident => {
                            let call = matches!(self.at(self.i + 2), Some((_, _, "(", l3)) if in_br || l3 == mline);
                            if !call {
                                return Some(Some(
                                    self.syntax(format!(
                                        "method `.{}` requires parentheses",
                                        mname
                                    )),
                                ));
                            }
                            self.i += 3;
                            if matches!(self.cur(), Some((_, _, ")", _))) {
                                self.i += 1;
                                continue;
                            }
                            frames.push(Br::Call);
                            self.take_label();
                            *anchored = false;
                            return None;
                        }
                        _ => {
                            return Some(Some(
                                self.syntax("expected a method name after `.`".into()),
                            ))
                        }
                    }
                }
                // 非 record/text：`.` 不是算子 → unsupported_op
                return Some(Some(self.unsupported(
                    "operator `.` is not part of this source profile".into(),
                    dsp,
                )));
            }
            let Some((sp, _g, text, line)) = self.cur() else {
                return Some(match frames.last() {
                    Some(Br::Call) => Some(self.syntax("expected `,` or `)`".into())),
                    Some(Br::Paren) => Some(self.syntax("expected `)`".into())),
                    Some(Br::Ctor) => Some(self.syntax("unterminated expression".into())),
                    None => None,
                });
            };
            if let Some(_) = self.prec_of(text) {
                if !in_br && line != self.prev_line() {
                    // 算子换行：表达式结束
                    return Some(match frames.last() {
                        Some(Br::Call) => Some(self.syntax("expected `,` or `)`".into())),
                        Some(Br::Paren) => Some(self.syntax("expected `)`".into())),
                        _ => None,
                    });
                }
                self.i += 1;
                *anchored = true;
                return None;
            }
            if self.op_of_other_surface(text) {
                return Some(Some(self.unsupported(
                    format!("operator `{}` is not part of this source profile", text),
                    sp,
                )));
            }
            match text {
                "(" => {
                    let mut diag =
                        self.syntax(format!("expected operator, found {}", self.describe_cur()));
                    if let Some((_, _, text, _)) = self.cur() {
                        if let Some(fact) = surface_shape_of_token(text) {
                            diag = diag.tagged(fact);
                        }
                    }
                    return Some(Some(diag));
                }
                ")" => match frames.last() {
                    Some(Br::Paren) | Some(Br::Call) => {
                        frames.pop();
                        self.i += 1;
                        continue;
                    }
                    _ => return Some(None),
                },
                "," => match frames.last() {
                    Some(Br::Call) => {
                        self.i += 1;
                        self.take_label();
                        *anchored = false;
                        return None;
                    }
                    Some(Br::Ctor) => {
                        self.i += 1;
                        self.take_label();
                        *anchored = false;
                        return None;
                    }
                    // PLAN-969 (AUDIT-03): the tuple-literal comma shape is
                    // aggregates-owned — structured, not message-routed.
                    _ => {
                        return Some(Some(
                            self.syntax("expected operator, found `,`".into())
                                .tagged(SurfaceFact::OwnedShape),
                        ))
                    }
                },
                "}" => match frames.last() {
                    Some(Br::Ctor) => {
                        frames.pop();
                        self.i += 1;
                        continue;
                    }
                    Some(Br::Call) => return Some(Some(self.syntax("expected `,` or `)`".into()))),
                    Some(Br::Paren) => return Some(Some(self.syntax("expected `)`".into()))),
                    None => return Some(None),
                },
                _ => {
                    if matches!(frames.last(), Some(Br::Ctor)) && line > self.prev_line() {
                        self.take_label();
                        *anchored = false;
                        return None;
                    }
                    return Some(match frames.last() {
                        Some(Br::Call) => Some(self.syntax("expected `,` or `)`".into())),
                        Some(Br::Paren) => Some(self.syntax("expected `)`".into())),
                        Some(Br::Ctor) => Some(self.syntax("expected `,` or `)`".into())),
                        None => None,
                    });
                }
            }
        }
    }
}


