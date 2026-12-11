//! 名字驱动的 kind 解析（auto-source 裁剪程序的 token/rule 名 → kind id）。
//!
//! 与旧 syntax-core `CoreKinds` 同一模式：kind 通过名字解析（非硬编码 id），
//! 语法身份变化（换名/换键）会在装载时给出受控 Infra 而不是错读。

use ace_syntax_runtime::program::{GrammarProgram, KIND_CALL, RULE_KIND_BASE, TOKEN_KIND_BASE};

pub struct SourceKinds {
    /// 保留 token（旧 RESERVED_KEYWORDS 镜像——grammar r-* 名）kind 集。
    pub reserved_toks: Vec<u32>,
    // items
    pub item: u32,
    pub fn_item: u32,
    /// PLAN-968: `task Name { ... }` actor declaration (scheduler face only).
    pub task_item: Option<u32>,
    pub async_block: Option<u32>,
    pub task_member: Option<u32>,
    pub task_on: Option<u32>,
    pub task_arm: Option<u32>,
    pub task_field: Option<u32>,
    pub type_item: Option<u32>,
    pub script_item: Option<u32>,
    /// PLAN-963 (T-03): `spec Name { .. }` declaration (record/aggregates
    /// profiles only; erased at projection — never an `Item`).
    pub spec_item: Option<u32>,
    pub spec_member: Option<u32>,
    /// PLAN-963 (T-03): `ext Type { members }` block (merged into the existing
    /// `TypeItem` at projection — never an `Item`).
    pub ext_item: Option<u32>,
    /// PLAN-963 (T-03): `<args>` of one `as Spec<int>` conformance claim.
    pub spec_args: Option<u32>,
    /// PLAN-963 (T-05): one speculative argument of `as Spec<..>` — positional
    /// (`int`) or named associated-type binding (`Item=int`).
    pub spec_arg: Option<u32>,
    /// PLAN-963 (T-05): the `= T` half of a named association binding.
    pub spec_assoc_arg: Option<u32>,
    /// PLAN-963 (T-05): `spec Name: A + B` super-spec list and its `+` tails.
    pub super_specs: Option<u32>,
    pub super_spec_tail: Option<u32>,
    /// PLAN-963 (T-03): `as A, B` conformance tail (`type X as A, B`).
    pub as_spec_tail: Option<u32>,
    // members
    pub member: u32,
    pub field_member: u32,
    pub static_method: u32,
    pub view_method: u32,
    // fn tail
    pub fn_tail: u32,
    pub params: u32,
    pub param: u32,
    pub ret_ty: u32,
    pub ann_ty: u32,
    /// PLAN-935：fn `<T>` 类型参数表/项（仅 scalar-instances 裁剪存在）。
    pub type_params: Option<u32>,
    pub type_param: Option<u32>,
    // stmts
    pub block: u32,
    pub stmt: u32,
    pub let_stmt: u32,
    pub var_stmt: u32,
    pub var_uninit_stmt: Option<u32>,
    pub assign_stmt: u32,
    pub path_assign_stmt: Option<u32>,
    pub path_seg: Option<u32>,
    pub return_stmt: u32,
    /// auto 语法独有（无值 `return`，PLAN-984）。
    pub return_bare_stmt: Option<u32>,
    pub if_stmt: u32,
    pub else_block: u32,
    pub while_stmt: Option<u32>,
    pub for_cond_stmt: Option<u32>,
    pub loop_stmt: u32,
    pub expr_stmt: u32,
    /// PLAN-966（T-02）：语句级编译期构造（仅 packages-ct 裁剪存在）与共享 CT
    /// 谓词规则（in-ct-expr/ns-ref）。
    pub hash_if_stmt: Option<u32>,
    /// PLAN-1081 (T-03): statement-position nested `fn` item (auto face).
    pub nested_fn_stmt: Option<u32>,
    pub hash_for_stmt: Option<u32>,
    pub hash_is_stmt: Option<u32>,
    pub hash_is_arm: Option<u32>,
    pub hash_is_pattern: Option<u32>,
    /// PLAN-966（T-02）：宏调用语句 `#name(args)`。
    pub hash_macro_stmt: Option<u32>,
    pub in_ct_expr: Option<u32>,
    pub in_ct_unary: Option<u32>,
    pub ns_ref: Option<u32>,
    // expr
    pub expr: u32,
    pub condition_expr: Option<u32>,
    pub condition_unary: Option<u32>,
    pub condition_postfix: Option<u32>,
    pub condition_atom: Option<u32>,
    pub condition_ctor: Option<u32>,
    pub unary_expr: u32,
    pub postfix_expr: u32,
    pub postfix_step: Option<u32>,
    pub atom_expr: u32,
    /// PLAN-1094: the `py-member-name` rule — a name atom spelling an ident
    /// OR any keyword (`int`/`float`/`bool` as callable names for the py
    /// lane; only the auto face admits it).
    pub name_word: Option<u32>,
    /// PLAN-1094: the `num-ty-word` rule — the numeric type words usable as
    /// name atoms on the auto face (the py builtin callables).
    pub num_ty_word: Option<u32>,
    pub leading_dot: Option<u32>,
    pub ctor_expr: Option<u32>,
    /// PLAN-963（T-02）：显式类型实参构造 `Point<int> { .. }`（record 族
    /// 独立原子形；其余 profile 无此规则）。
    pub typed_ctor_expr: Option<u32>,
    pub ctor_fields: Option<u32>,
    pub ctor_field: Option<u32>,
    /// PLAN-928：lambda 表达式（closures 面原子；其余 profile 无此规则）。
    pub lambda_expr: Option<u32>,
    /// PLAN-928：lambda 参数项（ident + 类型，无 mode 词）。
    pub lambda_param: Option<u32>,
    /// PLAN-1188：auto / auto-packages 面可选类型标注的 lambda 参数项。
    pub auto_lambda_param: Option<u32>,
    /// PLAN-928：闭包函数类型（closures 面 ret/ann 位）。
    pub fn_type: Option<u32>,
    /// PLAN-936（T-04）：编译期表达式 `#{ expr }`（仅 scalar-ct 裁剪存在）。
    pub hash_expr: Option<u32>,
    /// PLAN-928：函数类型的参数项（词或嵌套 fn 型）。
    pub fn_type_param: Option<u32>,
    /// PLAN-928（T-03）：collections/closures 面的声明/语句/类型族。
    pub enum_item: Option<u32>,
    pub tag_item: Option<u32>,
    pub take_atom: Option<u32>,
    /// PLAN-968: `reply(v)` call atom (scheduler face).
    pub reply_atom: Option<u32>,
    /// PLAN-968: `reply(v)` statement (scheduler face).
    pub reply_stmt: Option<u32>,
    /// PLAN-968: `go <call>` statement (scheduler face).
    pub go_stmt: Option<u32>,
    pub union_item: Option<u32>,
    pub enum_arm: Option<u32>,
    /// PLAN-1083: enum-body member wrapper (arm | auto-face view method) and
    /// the multi-element tuple payload tail.
    pub enum_member: Option<u32>,
    pub enum_payload_tail: Option<u32>,
    /// PLAN-1083: multi-binding destructuring tail `Arm(a, b, ..)`.
    pub arm_binding_tail: Option<u32>,
    /// PLAN-1083: or-arm tail `| pat` and the `pat if cond ->` guard.
    pub agg_or_arm_tail: Option<u32>,
    pub arm_guard: Option<u32>,
    /// PLAN-1083: implicit-self field write `.f = v`.
    pub self_place_assign_stmt: Option<u32>,
    pub is_stmt: Option<u32>,
    pub for_in_stmt: Option<u32>,
    /// PLAN-1182 (ruling 6): `for (k, v) in <container> { .. }`.
    pub for_pair_stmt: Option<u32>,
    pub for_range_stmt: Option<u32>,
    pub range_iter: Option<u32>,
    pub array_lit: Option<u32>,
    /// PLAN-982（CONFIG）：配置文档面的空列表 `[]`（独立规则，不动 `array-lit`）。
    pub cfg_empty_array_lit: Option<u32>,
    pub age_format_string: Option<u32>,
    pub array_elems: Option<u32>,
    pub index_assign_stmt: Option<u32>,
    /// PLAN-1082: the unified place-chain assignment/compound-assign
    /// statement plus its step/op sub-rules.
    pub place_assign_stmt: Option<u32>,
    pub place_step: Option<u32>,
    pub place_assign_op: Option<u32>,
    /// PLAN-1082: the empty `[]` literal on aggregates/auto/scheduler
    /// (named bind rejection `source.array-lit-empty`).
    pub empty_array_lit: Option<u32>,
    pub plus_assign: Option<u32>,
    pub minus_assign: Option<u32>,
    pub star_assign: Option<u32>,
    pub slash_assign: Option<u32>,
    pub tuple_ty: Option<u32>,
    pub tuple_ty_tail: Option<u32>,
    pub tuple_lit_rule: Option<u32>,
    pub tuple_lit_tail: Option<u32>,
    pub let_destr_names: Option<u32>,
    pub tuple_lit: Option<u32>,
    pub let_destr_stmt: Option<u32>,
    pub let_hold_stmt: Option<u32>,
    pub grid_atom: Option<u32>,
    pub grid_row: Option<u32>,
    pub tok_grid_kw: Option<u32>,
    pub destr_names: Option<u32>,
    pub tok_dotdot: Option<u32>,
    pub tok_dotdoteq: Option<u32>,
    pub tok_lbracket: u32,
    pub tok_rbracket: u32,
    pub match_arm: Option<u32>,
    pub generic_ty: Option<u32>,
    pub optional_ty: Option<u32>,
    pub generic_atom: Option<u32>,
    /// PLAN-963（T-04）：`rep<2>(21)` 值实参调用原子（仅实例面裁剪存在）。
    pub generic_call: Option<u32>,
    /// PLAN-963（T-04）：值实参项（`const-arg`，仅实例面裁剪存在）。
    pub const_arg: Option<u32>,
    pub type_arg: Option<u32>,
    pub int_literal: u32,
    pub args: u32,
    pub arg: u32,
    pub arg_tail: u32,
    pub named_arg: u32,
    // tokens
    pub tok_ident: u32,
    pub tok_int_lit: u32,
    pub tok_str_lit: u32,
    pub tok_char_lit: u32,
    pub tok_affix_num: u32,
    pub tok_block_open: u32,
    pub tok_age_block_comment: Option<u32>,
    pub tok_minus: u32,
    pub tok_bang: u32,
    /// PLAN-968: scheduler prefix operators and the `Task.spawn` member.
    pub tok_r_await: u32,
    pub tok_r_go: u32,
    pub tok_r_spawn: u32,
    pub tok_r_ext: u32,
    pub tok_r_copy: u32,
    pub tok_r_has: u32,
    pub tok_dot: u32,
    pub tok_comma: u32,
    pub tok_colon: u32,
    pub tok_lparen: u32,
    pub tok_rparen: u32,
    pub tok_lbrace: u32,
    pub tok_rbrace: u32,
    /// PLAN-964（L-16/L-20）：裸对象字面量规则族。
    pub object_lit: Option<u32>,
    pub object_fields: Option<u32>,
    pub object_field: Option<u32>,
    pub object_field_tail: Option<u32>,
    /// PLAN-964（L-21）：nil 字面量规则与 nil/null token。
    pub nil_lit: Option<u32>,
    pub tok_r_nil: Option<u32>,
    pub tok_r_null: Option<u32>,
    pub tok_assign: u32,
    pub tok_true: u32,
    pub tok_false: u32,
    pub tok_let: u32,
    pub tok_var: u32,
    pub tok_while: u32,
    pub tok_for: u32,
    pub tok_return: u32,
    pub tok_if: u32,
    pub tok_else: u32,
    pub tok_loop: u32,
    pub tok_break: u32,
    pub tok_continue: u32,
    pub tok_int_kw: u32,
    pub tok_i32: u32,
    pub tok_bool: u32,
    pub tok_type_kw: u32,
    pub tok_static: u32,
    pub tok_mut: u32,
    pub tok_enum_kw: u32,
    pub tok_is: u32,
    pub tok_in: u32,
    pub tok_question: u32,
    pub tok_arrow: u32,
    pub tok_fat_arrow: u32,
    pub tok_r_move: u32,
    pub tok_r_view: u32,
    // PLAN-111：AGE 视图里的软关键字 `tag`（表达式名与循环值名两种拼写）。
    pub tok_r_tag: u32,
    pub tok_r_spec: u32,
    pub tok_r_link: u32,
    pub tok_r_task: u32,
    pub tok_r_to: u32,
    // 算子 token（二元）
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
    // PLAN-961：数值面 token（profiles 门控——numeric 裁剪外不存在，
    // Option 解析；r-as 全域保留常在）。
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
    /// PLAN-1136: the backtick operator method name (auto faces only).
    pub tok_op_name: Option<u32>,
    pub tok_f64_kw: Option<u32>,
    pub tok_r_as: u32,
    pub op_amp: Option<u32>,
    pub op_vbar: Option<u32>,
    pub op_caret: Option<u32>,
    // PLAN-965 (M2-A): aggregates control-flow / error-propagation / generator rules & tokens.
    pub tilde_ty: Option<u32>,
    pub err_ty: Option<u32>,
    pub agg_is_stmt: Option<u32>,
    pub is_expr: Option<u32>,
    pub auto_ternary_expr: Option<u32>,
    pub if_value: Option<u32>,
    pub agg_match_arm: Option<u32>,
    pub agg_arm_pat: Option<u32>,
    pub try_stmt: Option<u32>,
    pub catch_clause: Option<u32>,
    pub finally_clause: Option<u32>,
    /// PLAN-1094: the `with <expr> [as <name>] { body }` statement rule.
    pub with_stmt: Option<u32>,
    pub yield_stmt: Option<u32>,
    pub tok_dotquestion: Option<u32>,
    /// PLAN-1080（T-03）：管道步 `|>` token（仅 auto 面）。
    pub tok_pipegt: Option<u32>,
    pub op_questionquestion: Option<u32>,
    pub tok_tilde: Option<u32>,
    pub tok_r_try: u32,
    pub tok_r_catch: u32,
    pub tok_r_finally: Option<u32>,
    pub tok_r_yield: u32,
}

fn rule_kind(p: &GrammarProgram, name: &str) -> Option<u32> {
    p.rules
        .iter()
        .position(|r| r.name == name)
        .map(|i| RULE_KIND_BASE + i as u32)
}

fn rk_opt(p: &GrammarProgram, name: &str) -> Option<u32> {
    p.rules
        .iter()
        .position(|r| r.name == name)
        .map(|i| RULE_KIND_BASE + i as u32)
}
fn token_kind(p: &GrammarProgram, name: &str) -> Option<u32> {
    p.tokens
        .iter()
        .position(|t| t.name == name)
        .map(|i| TOKEN_KIND_BASE + i as u32)
}

/// 缺失的 required kind 名单（profile 裁剪后形状不符 = 受控装载失败）。
fn missing_names(p: &GrammarProgram) -> Vec<&'static str> {
    let mut want: Vec<&'static str> = Vec::new();
    for n in [
        "item",
        "fn-item",
        "block",
        "stmt",
        "let-stmt",
        "var-stmt",
        "assign-stmt",
        "return-stmt",
        "if-stmt",
        "else-block",
        "loop-stmt",
        "expr-stmt",
        "expr",
        "unary-expr",
        "postfix-expr",
        "atom-expr",
        "int-literal",
        "args",
        "arg",
        "arg-tail",
        "named-arg",
        "fn-tail",
        "params",
        "param",
        "ret-ty",
        "ann-ty",
        "member",
        "field-member",
    ] {
        if rule_kind(p, n).is_none() {
            want.push(n);
        }
    }
    for n in [
        "ident",
        "int-lit",
        "str-lit",
        "char-lit",
        "affix-num",
        "block-open",
        "minus",
        "bang",
        "dot",
        "comma",
        "colon",
        "lparen",
        "rparen",
        "lbrace",
        "rbrace",
        "assign",
        "true-kw",
        "false-kw",
        "let",
        "var",
        "return",
        "if",
        "else",
        "loop",
        "break",
        "continue",
        "int-kw",
        "i32",
        "bool",
        "plus",
        "star",
        "lt",
        "r-move",
        "r-to",
    ] {
        if token_kind(p, n).is_none() {
            want.push(n);
        }
    }
    want
}

impl SourceKinds {
    /// Condition rules share the existing expression projection machine.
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

    pub fn from_program(p: &GrammarProgram) -> Result<SourceKinds, Vec<&'static str>> {
        let missing = missing_names(p);
        if !missing.is_empty() {
            return Err(missing);
        }
        let rk = |n: &str| rule_kind(p, n).expect("checked");
        let tk = |n: &str| token_kind(p, n).expect("checked");
        let reserved_toks: Vec<u32> = p
            .tokens
            .iter()
            .enumerate()
            .filter(|(_, t)| t.name.starts_with("r-"))
            .map(|(i, _)| TOKEN_KIND_BASE + i as u32)
            .collect();
        Ok(SourceKinds {
            reserved_toks,
            item: rk("item"),
            fn_item: rk("fn-item"),
            task_item: rk_opt(p, "task-item"),
            async_block: rk_opt(p, "async-block"),
            task_member: rk_opt(p, "task-member"),
            task_on: rk_opt(p, "task-on"),
            task_arm: rk_opt(p, "task-arm"),
            task_field: rk_opt(p, "task-field"),
            type_item: rk_opt(p, "type-item"),
            script_item: rk_opt(p, "script-item"),
            spec_item: rk_opt(p, "spec-item"),
            spec_member: rk_opt(p, "spec-member"),
            ext_item: rk_opt(p, "ext-item"),
            spec_args: rk_opt(p, "spec-args"),
            spec_arg: rk_opt(p, "spec-arg"),
            spec_assoc_arg: rk_opt(p, "spec-assoc-arg"),
            super_specs: rk_opt(p, "super-specs"),
            super_spec_tail: rk_opt(p, "super-spec-tail"),
            as_spec_tail: rk_opt(p, "as-spec-tail"),
            member: rk("member"),
            field_member: rk("field-member"),
            static_method: rk("static-method"),
            view_method: rk("view-method"),
            fn_tail: rk("fn-tail"),
            params: rk("params"),
            param: rk("param"),
            ret_ty: rk("ret-ty"),
            ann_ty: rk("ann-ty"),
            type_params: rk_opt(p, "type-params"),
            hash_expr: rk_opt(p, "hash-expr"),
            type_param: rk_opt(p, "type-param"),
            block: rk("block"),
            stmt: rk("stmt"),
            let_stmt: rk("let-stmt"),
            var_stmt: rk("var-stmt"),
            var_uninit_stmt: rk_opt(p, "var-uninit-stmt"),
            assign_stmt: rk("assign-stmt"),
            path_assign_stmt: rk_opt(p, "path-assign-stmt"),
            path_seg: rk_opt(p, "path-seg"),
            return_stmt: rk("return-stmt"),
            return_bare_stmt: rk_opt(p, "return-bare-stmt"),
            if_stmt: rk("if-stmt"),
            else_block: rk("else-block"),
            while_stmt: rk_opt(p, "while-stmt"),
            for_cond_stmt: rk_opt(p, "for-cond-stmt"),
            loop_stmt: rk("loop-stmt"),
            expr_stmt: rk("expr-stmt"),
            hash_if_stmt: rk_opt(p, "hash-if-stmt"),
            nested_fn_stmt: rk_opt(p, "nested-fn-stmt"),
            hash_for_stmt: rk_opt(p, "hash-for-stmt"),
            hash_is_stmt: rk_opt(p, "hash-is-stmt"),
            hash_is_arm: rk_opt(p, "hash-is-arm"),
            hash_is_pattern: rk_opt(p, "hash-is-pattern"),
            hash_macro_stmt: rk_opt(p, "hash-macro-stmt"),
            in_ct_expr: rk_opt(p, "in-ct-expr"),
            in_ct_unary: rk_opt(p, "in-ct-unary"),
            ns_ref: rk_opt(p, "ns-ref"),
            expr: rk("expr"),
            condition_expr: rk_opt(p, "condition-expr"),
            condition_unary: rk_opt(p, "condition-unary"),
            condition_postfix: rk_opt(p, "condition-postfix"),
            condition_atom: rk_opt(p, "condition-atom"),
            condition_ctor: rk_opt(p, "condition-ctor"),
            unary_expr: rk("unary-expr"),
            postfix_expr: rk("postfix-expr"),
            postfix_step: rk_opt(p, "postfix-step"),
            atom_expr: rk("atom-expr"),
            name_word: rk_opt(p, "py-member-name"),
            num_ty_word: rk_opt(p, "num-ty-word"),
            leading_dot: rk_opt(p, "leading-dot"),
            ctor_expr: rk_opt(p, "ctor-expr").or_else(|| rk_opt(p, "condition-ctor")),
            typed_ctor_expr: rk_opt(p, "typed-ctor-expr"),
            ctor_fields: rk_opt(p, "ctor-fields"),
            ctor_field: rk_opt(p, "ctor-field"),
            lambda_expr: rk_opt(p, "lambda-expr"),
            lambda_param: rk_opt(p, "lambda-param"),
            auto_lambda_param: rk_opt(p, "auto-lambda-param"),
            fn_type: rk_opt(p, "fn-type"),
            fn_type_param: rk_opt(p, "fn-type-param"),
            enum_item: rk_opt(p, "enum-item"),
            tag_item: rk_opt(p, "tag-item"),
            take_atom: rk_opt(p, "take-atom"),
            reply_atom: rk_opt(p, "reply-atom"),
            reply_stmt: rk_opt(p, "reply-stmt"),
            go_stmt: rk_opt(p, "go-stmt"),
            union_item: rk_opt(p, "union-item"),
            enum_arm: rk_opt(p, "enum-arm"),
            enum_member: rk_opt(p, "enum-member"),
            enum_payload_tail: rk_opt(p, "enum-payload-tail"),
            arm_binding_tail: rk_opt(p, "arm-binding-tail"),
            agg_or_arm_tail: rk_opt(p, "agg-or-arm-tail"),
            arm_guard: rk_opt(p, "arm-guard"),
            self_place_assign_stmt: rk_opt(p, "self-place-assign-stmt"),
            is_stmt: rk_opt(p, "is-stmt"),
            for_in_stmt: rk_opt(p, "for-in-stmt"),
            for_pair_stmt: rk_opt(p, "for-pair-stmt"),
            for_range_stmt: rk_opt(p, "for-range-stmt"),
            range_iter: rk_opt(p, "range-iter"),
            array_lit: rk_opt(p, "array-lit"),
            cfg_empty_array_lit: rk_opt(p, "cfg-empty-array-lit"),
            age_format_string: rk_opt(p, "age-format-string"),
            array_elems: rk_opt(p, "array-elems"),
            object_lit: rk_opt(p, "object-lit"),
            object_fields: rk_opt(p, "object-fields"),
            object_field: rk_opt(p, "object-field"),
            object_field_tail: rk_opt(p, "object-field-tail"),
            nil_lit: rk_opt(p, "nil-lit"),
            tok_r_nil: token_kind(p, "r-nil"),
            tok_r_null: token_kind(p, "r-null"),
            index_assign_stmt: rk_opt(p, "index-assign-stmt"),
            place_assign_stmt: rk_opt(p, "place-assign-stmt"),
            place_step: rk_opt(p, "place-step"),
            place_assign_op: rk_opt(p, "place-assign-op"),
            empty_array_lit: rk_opt(p, "empty-array-lit"),
            plus_assign: rk_opt(p, "plus-assign"),
            minus_assign: rk_opt(p, "minus-assign"),
            star_assign: rk_opt(p, "star-assign"),
            slash_assign: rk_opt(p, "slash-assign"),
            tuple_ty: rk_opt(p, "tuple-ty"),
            tuple_ty_tail: rk_opt(p, "tuple-ty-tail"),
            tuple_lit_rule: rk_opt(p, "tuple-lit"),
            tuple_lit_tail: rk_opt(p, "tuple-lit-tail"),
            let_destr_names: rk_opt(p, "destr-names"),
            tuple_lit: rk_opt(p, "tuple-lit"),
            let_destr_stmt: rk_opt(p, "let-destr-stmt"),
            let_hold_stmt: rk_opt(p, "let-hold-stmt"),
            grid_atom: rk_opt(p, "grid-atom"),
            grid_row: rk_opt(p, "grid-row"),
            tok_grid_kw: token_kind(p, "grid-kw"),
            destr_names: rk_opt(p, "destr-names"),
            match_arm: rk_opt(p, "match-arm"),
            generic_ty: rk_opt(p, "generic-ty"),
            optional_ty: rk_opt(p, "optional-ty"),
            generic_atom: rk_opt(p, "generic-atom"),
            generic_call: rk_opt(p, "generic-call"),
            const_arg: rk_opt(p, "const-arg"),
            type_arg: rk_opt(p, "type-arg"),
            int_literal: rk("int-literal"),
            args: rk("args"),
            arg: rk("arg"),
            arg_tail: rk("arg-tail"),
            named_arg: rk("named-arg"),
            tok_ident: tk("ident"),
            tok_int_lit: tk("int-lit"),
            tok_str_lit: tk("str-lit"),
            tok_char_lit: tk("char-lit"),
            tok_affix_num: tk("affix-num"),
            tok_block_open: tk("block-open"),
            tok_age_block_comment: token_kind(p, "age-block-comment"),
            tok_minus: tk("minus"),
            tok_bang: tk("bang"),
            tok_r_await: tk("r-await"),
            tok_r_go: tk("r-go"),
            tok_r_spawn: tk("r-spawn"),
            tok_r_ext: tk("r-ext"),
            tok_r_copy: tk("r-copy"),
            tok_r_has: tk("r-has"),
            tok_dot: tk("dot"),
            tok_comma: tk("comma"),
            tok_colon: tk("colon"),
            tok_lparen: tk("lparen"),
            tok_rparen: tk("rparen"),
            tok_lbrace: tk("lbrace"),
            tok_rbrace: tk("rbrace"),
            tok_assign: tk("assign"),
            tok_true: tk("true-kw"),
            tok_false: tk("false-kw"),
            tok_let: tk("let"),
            tok_var: tk("var"),
            tok_while: tk("while"),
            tok_for: tk("for"),
            tok_return: tk("return"),
            tok_if: tk("if"),
            tok_else: tk("else"),
            tok_loop: tk("loop"),
            tok_break: tk("break"),
            tok_continue: tk("continue"),
            tok_int_kw: tk("int-kw"),
            tok_i32: tk("i32"),
            tok_bool: tk("bool"),
            tok_type_kw: tk("type-kw"),
            tok_static: tk("static"),
            tok_mut: tk("mut"),
            tok_enum_kw: tk("enum"),
            tok_is: tk("is"),
            tok_in: tk("in"),
            tok_question: tk("question"),
            tok_arrow: tk("arrow"),
            tok_fat_arrow: tk("fat-arrow"),
            tok_r_move: tk("r-move"),
            tok_r_view: tk("r-view"),
            tok_r_tag: tk("r-tag"),
            tok_r_spec: tk("r-spec"),
            tok_r_link: tk("r-link"),
            tok_r_task: tk("r-task"),
            tok_dotdot: token_kind(p, "dotdot"),
            tok_dotdoteq: token_kind(p, "dotdoteq"),
            tok_lbracket: tk("lbracket"),
            tok_rbracket: tk("rbracket"),
            tok_r_to: tk("r-to"),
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
            // PLAN-961：数值面 token 解析（门控 token → Option）。
            tok_i8_kw: token_kind(p, "i8-kw"),
            tok_u8_kw: token_kind(p, "u8-kw"),
            tok_byte_kw: token_kind(p, "byte-kw"),
            tok_uint_kw: token_kind(p, "uint-kw"),
            tok_u32_kw: token_kind(p, "u32-kw"),
            tok_i64_kw: token_kind(p, "i64-kw"),
            tok_u64_kw: token_kind(p, "u64-kw"),
            tok_float_kw: token_kind(p, "float-kw"),
            tok_f32_kw: token_kind(p, "f32-kw"),
            tok_double_kw: token_kind(p, "double-kw"),
            tok_op_name: token_kind(p, "op-name"),
            tok_f64_kw: token_kind(p, "f64-kw"),
            tok_r_as: tk("r-as"),
            op_amp: token_kind(p, "amp"),
            op_vbar: token_kind(p, "vbar"),
            op_caret: token_kind(p, "caret"),
            tilde_ty: rk_opt(p, "tilde-ty"),
            err_ty: rk_opt(p, "err-ty"),
            agg_is_stmt: rk_opt(p, "agg-is-stmt"),
            is_expr: rk_opt(p, "is-expr"),
            auto_ternary_expr: rk_opt(p, "auto-ternary-expr"),
            if_value: rk_opt(p, "if-value"),
            agg_match_arm: rk_opt(p, "agg-match-arm"),
            agg_arm_pat: rk_opt(p, "agg-arm-pat"),
            try_stmt: rk_opt(p, "try-stmt"),
            catch_clause: rk_opt(p, "catch-clause"),
            finally_clause: rk_opt(p, "finally-clause"),
            with_stmt: rk_opt(p, "with-stmt"),
            yield_stmt: rk_opt(p, "yield-stmt"),
            tok_dotquestion: token_kind(p, "dotquestion"),
            tok_pipegt: token_kind(p, "pipegt"),
            op_questionquestion: token_kind(p, "questionquestion"),
            tok_tilde: token_kind(p, "tilde"),
            tok_r_try: tk("r-try"),
            tok_r_catch: tk("r-catch"),
            tok_r_finally: token_kind(p, "r-finally"),
            tok_r_yield: tk("r-yield"),
        })
    }

    /// 合成调用节点的 kind（KIND_CALL）。
    pub fn call_kind(&self) -> u32 {
        KIND_CALL
    }
}
