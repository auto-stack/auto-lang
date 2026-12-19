//! Wave 2 AOT-aligned statement, expression, pattern, literal, and CT projectors (PLAN-018 T-02).
//!
//! Zero `auto-parser-*` and zero `ace-core` dependencies; operates exclusively
//! on `ace-source-ast` and `ace-syntax-runtime`.

pub mod ct;
pub mod literals;
pub mod ops;
pub mod patterns;

use ace_source_ast::ast::Ident;
use ace_source_ast::diag::{Diagnostic, Span, Stage};
use ace_source_ast::profile::SourceProfile;
use ace_syntax_runtime::cst::CstTree;
use ace_syntax_runtime::program::{GrammarProgram, RULE_KIND_BASE, TOKEN_KIND_BASE};
use ace_syntax_runtime::snapshot::Snapshot;

/// Pre-resolved rule and token kinds for Wave 2 projection.
#[derive(Clone, Debug)]
pub struct Wave2Kinds {
    // expression alias rules
    pub expr: u32,
    pub condition_expr: Option<u32>,
    pub unary_expr: u32,
    pub condition_unary: Option<u32>,
    pub postfix_expr: u32,
    pub condition_postfix: Option<u32>,
    pub postfix_step: Option<u32>,
    pub atom_expr: u32,
    pub condition_atom: Option<u32>,
    pub ctor_expr: Option<u32>,
    pub condition_ctor: Option<u32>,
    // helper rules
    pub args: u32,
    pub leading_dot: Option<u32>,
    pub int_literal: u32,
    pub in_ct_expr: Option<u32>,
    pub in_ct_unary: Option<u32>,
    pub ns_ref: Option<u32>,
    pub arm_binding_tail: Option<u32>,
    pub qualified_name: Option<u32>,
    // tokens
    pub tok_ident: u32,
    pub tok_int_lit: u32,
    pub tok_str_lit: u32,
    pub tok_char_lit: u32,
    pub tok_affix_num: u32,
    pub tok_block_open: u32,
    pub tok_minus: u32,
    pub tok_bang: u32,
    pub tok_true: u32,
    pub tok_false: u32,
    pub tok_else: u32,
    pub tok_mut: u32,
    pub tok_r_move: u32,
    pub tok_r_view: u32,
    pub tok_r_nil: Option<u32>,
    pub tok_r_spawn: u32,
    pub tok_r_ext: u32,
    pub tok_r_link: u32,
    pub tok_r_task: u32,
    pub tok_r_has: u32,
    pub tok_type_kw: u32,
    pub tok_r_go: u32,
    pub tok_double_kw: Option<u32>,
    pub tok_lbracket: u32,
    pub tok_dotquestion: Option<u32>,
    // binary op tokens
    pub op_plus: u32,
    pub op_minus: u32,
    pub op_star: u32,
    pub op_slash: u32,
    pub op_percent: u32,
    pub op_lt: u32,
    pub op_gt: u32,
    pub op_le: u32,
    pub op_ge: u32,
    pub op_eq: u32,
    pub op_ne: u32,
    pub op_andand: u32,
    pub op_oror: u32,
    pub op_amp: Option<u32>,
    pub op_vbar: Option<u32>,
    pub op_caret: Option<u32>,
    pub op_questionquestion: Option<u32>,
}

fn rk_opt(p: &GrammarProgram, name: &str) -> Option<u32> {
    p.rules
        .iter()
        .position(|r| r.name == name)
        .map(|i| RULE_KIND_BASE + i as u32)
}

fn tk_opt(p: &GrammarProgram, name: &str) -> Option<u32> {
    p.tokens
        .iter()
        .position(|t| t.name == name)
        .map(|i| TOKEN_KIND_BASE + i as u32)
}

impl Wave2Kinds {
    pub fn from_program(p: &GrammarProgram) -> Self {
        let rk = |name: &str| rk_opt(p, name).unwrap_or(u32::MAX);
        let tk = |name: &str| tk_opt(p, name).unwrap_or(u32::MAX);
        Self {
            expr: rk("expr"),
            condition_expr: rk_opt(p, "condition-expr"),
            unary_expr: rk("unary-expr"),
            condition_unary: rk_opt(p, "condition-unary"),
            postfix_expr: rk("postfix-expr"),
            condition_postfix: rk_opt(p, "condition-postfix"),
            postfix_step: rk_opt(p, "postfix-step"),
            atom_expr: rk("atom-expr"),
            condition_atom: rk_opt(p, "condition-atom"),
            ctor_expr: rk_opt(p, "ctor-expr").or_else(|| rk_opt(p, "condition-ctor")),
            condition_ctor: rk_opt(p, "condition-ctor"),
            args: rk("args"),
            leading_dot: rk_opt(p, "leading-dot"),
            int_literal: rk("int-literal"),
            in_ct_expr: rk_opt(p, "in-ct-expr"),
            in_ct_unary: rk_opt(p, "in-ct-unary"),
            ns_ref: rk_opt(p, "ns-ref"),
            arm_binding_tail: rk_opt(p, "arm-binding-tail"),
            qualified_name: rk_opt(p, "qualified-name"),
            tok_ident: tk("ident"),
            tok_int_lit: tk("int-lit"),
            tok_str_lit: tk("str-lit"),
            tok_char_lit: tk("char-lit"),
            tok_affix_num: tk("affix-num"),
            tok_block_open: tk("block-open"),
            tok_minus: tk("minus"),
            tok_bang: tk("bang"),
            tok_true: tk("true-kw"),
            tok_false: tk("false-kw"),
            tok_else: tk("else"),
            tok_mut: tk("mut"),
            tok_r_move: tk("r-move"),
            tok_r_view: tk("r-view"),
            tok_r_nil: tk_opt(p, "r-nil"),
            tok_r_spawn: tk("r-spawn"),
            tok_r_ext: tk("r-ext"),
            tok_r_link: tk("r-link"),
            tok_r_task: tk("r-task"),
            tok_r_has: tk("r-has"),
            tok_type_kw: tk("type-kw"),
            tok_r_go: tk("r-go"),
            tok_double_kw: tk_opt(p, "double-kw"),
            tok_lbracket: tk("lbracket"),
            tok_dotquestion: tk_opt(p, "dotquestion"),
            op_plus: tk("plus"),
            op_minus: tk("minus"),
            op_star: tk("star"),
            op_slash: tk("slash"),
            op_percent: tk("percent"),
            op_lt: tk("lt"),
            op_gt: tk("gt"),
            op_le: tk("le"),
            op_ge: tk("ge"),
            op_eq: tk("eq"),
            op_ne: tk("ne"),
            op_andand: tk("andand"),
            op_oror: tk("oror"),
            op_amp: tk_opt(p, "amp"),
            op_vbar: tk_opt(p, "vbar"),
            op_caret: tk_opt(p, "caret"),
            op_questionquestion: tk_opt(p, "questionquestion"),
        }
    }

    #[inline]
    pub fn expression_kind(&self, kind: u32) -> u32 {
        for (alias, ordinary) in [
            (self.condition_expr, self.expr),
            (self.condition_unary, self.unary_expr),
            (self.condition_postfix, self.postfix_expr),
            (self.condition_atom, self.atom_expr),
            (self.condition_ctor, self.ctor_expr.unwrap_or(u32::MAX)),
        ] {
            if alias == Some(kind) {
                return ordinary;
            }
        }
        kind
    }
}

/// Read-only CST view + diagnostic sink used by Wave 2 projection entry points.
pub struct Wave2Cx<'a> {
    pub p: &'a GrammarProgram,
    pub tree: &'a CstTree,
    pub snap: &'a Snapshot,
    pub k: &'a Wave2Kinds,
    pub profile: SourceProfile,
    pub age_face: bool,
    pub is_console_reserved: &'a dyn Fn(&str) -> bool,
    pub diags: Vec<(u64, Diagnostic)>,
}

impl<'a> Wave2Cx<'a> {
    #[inline]
    pub fn span_of(&self, n: u32) -> Span {
        let (s, e) = self.tree.abs_range(n);
        Span {
            start: s as usize,
            end: e as usize,
        }
    }

    #[inline]
    pub fn spelling(&self, n: u32) -> String {
        let (s, e) = self.tree.abs_range(n);
        self.snap.read_str(s, e).unwrap_or_default()
    }

    #[inline]
    pub fn children(&self, n: u32) -> Vec<u32> {
        self.tree.children(n)
    }

    #[inline]
    pub fn field_child(&self, n: u32, field: &str) -> Option<u32> {
        let f = self.p.field_id(field)?;
        self.tree.field_child(n, f)
    }

    #[inline]
    pub fn expression_kind(&self, node: u32) -> u32 {
        self.k.expression_kind(self.tree.kind(node))
    }

    #[inline]
    pub fn child_of_kind(&self, n: u32, kind: u32) -> Option<u32> {
        self.children(n)
            .into_iter()
            .find(|&c| self.expression_kind(c) == self.k.expression_kind(kind))
    }

    #[inline]
    pub fn reject(&mut self, span: Span, make: impl FnOnce() -> Diagnostic) {
        let d = make();
        self.diags.push((span.start as u64, d));
    }

    pub fn ident_of(&mut self, leaf: u32) -> Ident {
        let id = Ident {
            name: self.spelling(leaf),
            span: self.span_of(leaf),
        };
        if self.profile == SourceProfile::HostConsole && (self.is_console_reserved)(&id.name) {
            let span = id.span;
            self.reject(span, || {
                Diagnostic::new(
                    Stage::Text,
                    "source.console-reserved",
                    "console names cannot be bound in the host-console profile",
                    span,
                )
            });
        }
        id
    }
}
