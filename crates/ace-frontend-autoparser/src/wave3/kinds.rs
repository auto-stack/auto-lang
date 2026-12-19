//! Pre-resolved rule and token kinds for Wave 3 structural/diagnostic projection (PLAN-018 T-03).

use ace_syntax_runtime::program::{GrammarProgram, RULE_KIND_BASE, TOKEN_KIND_BASE};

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

#[derive(Clone, Debug)]
pub struct Wave3Kinds {
    pub static_hit: bool,
    pub reserved_toks: Vec<u32>,
    // rules
    pub item: u32,
    pub fn_item: u32,
    pub script_item: Option<u32>,
    pub block: u32,
    pub stmt: u32,
    pub expr: u32,
    pub unary_expr: u32,
    pub postfix_expr: u32,
    pub atom_expr: u32,
    pub ctor_expr: Option<u32>,
    pub condition_expr: Option<u32>,
    pub condition_unary: Option<u32>,
    pub condition_postfix: Option<u32>,
    pub condition_atom: Option<u32>,
    pub condition_ctor: Option<u32>,
    // tokens
    pub tok_ident: u32,
    pub tok_int_lit: u32,
    pub tok_str_lit: u32,
    pub tok_char_lit: u32,
    pub tok_affix_num: u32,
    pub tok_block_open: u32,
    pub tok_minus: u32,
    pub tok_true: u32,
    pub tok_false: u32,
    pub tok_let: u32,
    pub tok_var: u32,
    pub tok_if: u32,
    pub tok_else: u32,
    pub tok_while: u32,
    pub tok_loop: u32,
    pub tok_break: u32,
    pub tok_continue: u32,
    pub tok_return: u32,
    pub tok_for: u32,
    pub tok_int_kw: u32,
    pub tok_i32: u32,
    pub tok_bool: u32,
    pub tok_type_kw: u32,
    pub tok_static: u32,
    pub tok_mut: u32,
    pub tok_enum_kw: u32,
    pub tok_is: u32,
    pub tok_in: u32,
    pub tok_r_await: u32,
    pub tok_r_go: u32,
    pub tok_r_move: u32,
    pub tok_r_to: u32,
    // numeric type keyword tokens (Option)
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
}

impl Wave3Kinds {
    pub fn from_program(p: &GrammarProgram) -> Self {
        let rk = |name: &str| rk_opt(p, name).unwrap_or(u32::MAX);
        let tk = |name: &str| tk_opt(p, name).unwrap_or(u32::MAX);
        let reserved_toks: Vec<u32> = p
            .tokens
            .iter()
            .enumerate()
            .filter(|(_, t)| t.name.starts_with("r-"))
            .map(|(i, _)| TOKEN_KIND_BASE + i as u32)
            .collect();
        let static_hit = p.identity.grammar_id.0 == crate::generated::wave3_diags::GRAMMAR_ID;
        if static_hit {
            debug_assert!(!crate::generated::wave3_diags::HOST_DIAG_RULES.is_empty());
        }
        Self {
            static_hit,
            reserved_toks,
            item: rk("item"),
            fn_item: rk("fn-item"),
            script_item: rk_opt(p, "script-item"),
            block: rk("block"),
            stmt: rk("stmt"),
            expr: rk("expr"),
            unary_expr: rk("unary-expr"),
            postfix_expr: rk("postfix-expr"),
            atom_expr: rk("atom-expr"),
            ctor_expr: rk_opt(p, "ctor-expr"),
            condition_expr: rk_opt(p, "condition-expr"),
            condition_unary: rk_opt(p, "condition-unary"),
            condition_postfix: rk_opt(p, "condition-postfix"),
            condition_atom: rk_opt(p, "condition-atom"),
            condition_ctor: rk_opt(p, "condition-ctor"),
            tok_ident: tk("ident"),
            tok_int_lit: tk("int-lit"),
            tok_str_lit: tk("str-lit"),
            tok_char_lit: tk("char-lit"),
            tok_affix_num: tk("affix-num"),
            tok_block_open: tk("block-open"),
            tok_minus: tk("minus"),
            tok_true: tk("true-kw"),
            tok_false: tk("false-kw"),
            tok_let: tk("let"),
            tok_var: tk("var"),
            tok_if: tk("if"),
            tok_else: tk("else"),
            tok_while: tk("while"),
            tok_loop: tk("loop"),
            tok_break: tk("break"),
            tok_continue: tk("continue"),
            tok_return: tk("return"),
            tok_for: tk("for"),
            tok_int_kw: tk("int-kw"),
            tok_i32: tk("i32"),
            tok_bool: tk("bool"),
            tok_type_kw: tk("type-kw"),
            tok_static: tk("static"),
            tok_mut: tk("mut"),
            tok_enum_kw: tk("enum"),
            tok_is: tk("is"),
            tok_in: tk("in"),
            tok_r_await: tk("r-await"),
            tok_r_go: tk("r-go"),
            tok_r_move: tk("r-move"),
            tok_r_to: tk("r-to"),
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
        }
    }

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
