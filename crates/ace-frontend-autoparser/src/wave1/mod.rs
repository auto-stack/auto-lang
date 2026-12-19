//! Wave 1 AOT-aligned core declaration & type-system projectors (PLAN-018 T-01).
//!
//! Zero `auto-parser-*` and zero `ace-core` dependencies; operates exclusively
//! on `ace-source-ast` and `ace-syntax-runtime`.

pub mod decls;
pub mod types;

use ace_source_ast::ast::Ident;
use ace_source_ast::diag::{Diagnostic, Span, Stage};
use ace_source_ast::profile::SourceProfile;
use ace_syntax_runtime::cst::CstTree;
use ace_syntax_runtime::program::{GrammarProgram, RULE_KIND_BASE, TOKEN_KIND_BASE};
use ace_syntax_runtime::snapshot::Snapshot;

/// Output wrapper carrying both the projected value and ordered `(pos, Diagnostic)` facts.
#[derive(Clone, Debug)]
pub struct Wave1Out<T> {
    pub value: T,
    pub diags: Vec<(u64, Diagnostic)>,
}

/// Pre-resolved rule and token kinds for Wave 1 projection.
///
/// When `static_hit` is true (`auto` + `auto-file-mode` overlay), the generated
/// `WAVE1_RULE_*` constants from `wave1_decls.rs` are verified to match.
#[derive(Clone, Debug)]
pub struct Wave1Kinds {
    pub static_hit: bool,
    // rules
    pub ann_ty: u32,
    pub tuple_ty_tail: Option<u32>,
    pub type_arg: Option<u32>,
    pub type_arg_tail: Option<u32>,
    pub fn_type_param: Option<u32>,
    pub fn_type_param_tail: Option<u32>,
    pub type_param: Option<u32>,
    pub type_param_tail: Option<u32>,
    pub param: u32,
    pub param_tail: Option<u32>,
    pub as_spec_tail: Option<u32>,
    pub spec_args: Option<u32>,
    pub spec_arg: Option<u32>,
    pub spec_arg_tail: Option<u32>,
    pub super_spec_tail: Option<u32>,
    pub spec_member: Option<u32>,
    pub type_item: Option<u32>,
    pub spec_item: Option<u32>,
    pub ext_item: Option<u32>,
    pub declaration_attribute: Option<u32>,
    // tokens
    pub tok_int_kw: u32,
    pub tok_i32: u32,
    pub tok_bool: u32,
    pub tok_ident: u32,
    pub tok_i8_kw: Option<u32>,
    pub tok_u8_kw: Option<u32>,
    pub tok_byte_kw: Option<u32>,
    pub tok_uint_kw: Option<u32>,
    pub tok_u32_kw: Option<u32>,
    pub tok_i64_kw: Option<u32>,
    pub tok_u64_kw: Option<u32>,
    pub tok_float_kw: Option<u32>,
    pub tok_f32_kw: Option<u32>,
    pub tok_double_kw: Option<u32>,
    pub tok_f64_kw: Option<u32>,
    pub tok_op_name: Option<u32>,
    pub tok_r_move: u32,
    pub tok_mut: u32,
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

impl Wave1Kinds {
    pub fn from_program(p: &GrammarProgram) -> Self {
        let rk = |name: &str| rk_opt(p, name).unwrap_or(u32::MAX);
        let tk = |name: &str| tk_opt(p, name).unwrap_or(u32::MAX);
        let type_item = rk_opt(p, "type-item");
        let spec_item = rk_opt(p, "spec-item");
        let ext_item = rk_opt(p, "ext-item");
        let declaration_attribute = rk_opt(p, "declaration-attribute");

        let static_hit = p.identity.grammar_id.0 == crate::generated::wave1_decls::GRAMMAR_ID;
        if static_hit {
            debug_assert_eq!(
                type_item,
                Some(crate::generated::wave1_decls::WAVE1_RULE_TYPE_ALIAS)
            );
            debug_assert_eq!(
                spec_item,
                Some(crate::generated::wave1_decls::WAVE1_RULE_SPEC_DECL)
            );
            debug_assert_eq!(
                ext_item,
                Some(crate::generated::wave1_decls::WAVE1_RULE_EXT_DECL)
            );
            debug_assert_eq!(
                declaration_attribute,
                Some(crate::generated::wave1_decls::WAVE1_RULE_DECL_ATTR)
            );
        }

        Self {
            static_hit,
            ann_ty: rk("ann-ty"),
            tuple_ty_tail: rk_opt(p, "tuple-ty-tail"),
            type_arg: rk_opt(p, "type-arg"),
            type_arg_tail: rk_opt(p, "type-arg-tail"),
            fn_type_param: rk_opt(p, "fn-type-param"),
            fn_type_param_tail: rk_opt(p, "fn-type-param-tail"),
            type_param: rk_opt(p, "type-param"),
            type_param_tail: rk_opt(p, "type-param-tail"),
            param: rk("param"),
            param_tail: rk_opt(p, "param-tail"),
            as_spec_tail: rk_opt(p, "as-spec-tail"),
            spec_args: rk_opt(p, "spec-args"),
            spec_arg: rk_opt(p, "spec-arg"),
            spec_arg_tail: rk_opt(p, "spec-arg-tail"),
            super_spec_tail: rk_opt(p, "super-spec-tail"),
            spec_member: rk_opt(p, "spec-member"),
            type_item,
            spec_item,
            ext_item,
            declaration_attribute,
            tok_int_kw: tk("int-kw"),
            tok_i32: tk("i32"),
            tok_bool: tk("bool"),
            tok_ident: tk("ident"),
            tok_i8_kw: tk_opt(p, "i8-kw"),
            tok_u8_kw: tk_opt(p, "u8-kw"),
            tok_byte_kw: tk_opt(p, "byte-kw"),
            tok_uint_kw: tk_opt(p, "uint-kw"),
            tok_u32_kw: tk_opt(p, "u32-kw"),
            tok_i64_kw: tk_opt(p, "i64-kw"),
            tok_u64_kw: tk_opt(p, "u64-kw"),
            tok_float_kw: tk_opt(p, "float-kw"),
            tok_f32_kw: tk_opt(p, "f32-kw"),
            tok_double_kw: tk_opt(p, "double-kw"),
            tok_f64_kw: tk_opt(p, "f64-kw"),
            tok_op_name: tk_opt(p, "op-name"),
            tok_r_move: tk("r-move"),
            tok_mut: tk("mut"),
        }
    }
}

/// Read-only CST view + diagnostic sink used by Wave 1 projection entry points.
pub struct Wave1Cx<'a> {
    pub p: &'a GrammarProgram,
    pub tree: &'a CstTree,
    pub snap: &'a Snapshot,
    pub k: &'a Wave1Kinds,
    pub profile: SourceProfile,
    pub ty_params: &'a [String],
    pub age_face: bool,
    pub instances_face: bool,
    pub is_console_reserved: &'a dyn Fn(&str) -> bool,
    pub diags: Vec<(u64, Diagnostic)>,
}

impl<'a> Wave1Cx<'a> {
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
    pub fn child_of_kind(&self, n: u32, kind: u32) -> Option<u32> {
        self.children(n)
            .into_iter()
            .find(|&c| self.tree.kind(c) == kind)
    }

    pub fn collect_seq(&self, list_node: u32, item_kind: u32, tail_kind: Option<u32>) -> Vec<u32> {
        let mut out: Vec<u32> = Vec::new();
        for c in self.children(list_node) {
            let ck = self.tree.kind(c);
            if ck == item_kind {
                out.push(c);
            } else if Some(ck) == tail_kind {
                for g in self.children(c) {
                    if self.tree.kind(g) == item_kind {
                        out.push(g);
                    }
                }
            }
        }
        out.sort_by_key(|&n| self.tree.abs_range(n).0);
        out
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
