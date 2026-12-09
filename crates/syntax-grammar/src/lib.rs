//! ac-syntax-grammar：Atom 语法配置 → `ace_syntax_runtime::GrammarProgram` 编译器。
//!
//! 配置格式（grammar-contract v1，静态 Atom 文档）：
//! ```atom
//! grammar(name: "demo", revision: 1, newline: false, stmt-end: [";"], sync: [";"]) {
//!     tokens {
//!         ws(trivia: true) { charset: " \t\r\n" }
//!         line-comment(trivia: true) { line-comment: "//" }
//!         block-comment(trivia: true) { block-comment: "/*", close: "*/", nested: true }
//!         fn { literal: "fn" }                    // 关键字/标点按字面量
//!         ident { charset: "a-zA-Z_" }            // 受限字符集（非任意 regex）
//!         string { quote: "\"", escape: true }
//!     }
//!     rules {
//!         program { list(decl) }                  // list = ListPlain（项间 stmt-end 分隔）
//!         decl(recover: true) { alt { api-decl } alt { note-decl } }
//!         api-decl { tok(api, field: "kw") tok(ident, field: "name") ... }
//!     }
//!     pratt(expr) {
//!         primary: "atom-expr"
//!         op(binding: 1, assoc: "left") { of: "<" }
//!         group: ["(", ")"]
//!         call { args: "args", same-line: true }
//!     }
//!     outline { decl-rule: "decl", name-field: "name", params-field: "params" }
//! }
//! ```
//! 生成期校验（拒绝并定位，不静默改语法）：未知 token/rule 引用、重复定义、
//! 左递归（经可空前缀的环）、可空 repeat、非前进 scanner 规则、Pratt binding
//! 越界。步骤简写：`lit(of)`/`tok(of)`/`ref(of)`/`pratt(of)`，或直写规则名/
//! token 名；`list`/`list-nl` 子节点包装列表步。
//!
//! PLAN-927 profile 裁剪：`profiles(version: N) { profile(name: "core") {...} }`
//! 声明能力清单名集；rule/alt/pratt 表/pratt op 可带 `profiles: [a, b]` 属性。
//! [`compile_profile`] 以共享源裁剪出**该 profile 自己的语法程序**——不同
//! profile 的上下文提交启发（如 record ctor `Ty {` 与 `if p {` 的竞争）必须在
//! 语法形状层区分，不能一份全接收语法配后端猜 profile。裁剪后 canonical
//! bytes 不同 → GrammarId 自然隔离；存活步引用被裁规则 = 编译期错误。

use ace_syntax_runtime::program::*;
use ace_syntax_runtime::{
    identity, GRAMMAR_SCHEMA_VERSION_STR, GRAMMAR_SCHEMA_VERSION_V2_STR, PARSER_ABI_VERSION,
    PARSER_ABI_VERSION_V4, RUNTIME_VERSION, SCANNER_ABI_VERSION, SCANNER_ABI_VERSION_V3,
};
use auto_atom::{Atom as AtomDoc, AtomParser};

#[derive(Clone, Debug, PartialEq)]
pub struct CompileDiag {
    pub message: String,
    /// 配置中的节点路径（Atom 无字节位置，用路径标注定位）。
    pub path: String,
}

/// 编译入口：Atom 文本 → 可执行语法程序（身份已绑定）。
pub fn compile(source: &str) -> Result<GrammarProgram, Vec<CompileDiag>> {
    compile_inner(source, None)
}

/// PLAN-927：按 `profiles` 段声明的能力清单名裁剪共享源，产出该 profile
/// 专属语法程序。程序名 = `{grammar name}/{profile}`；被裁剪命中的
/// alt/rule/pratt 表/op 不进入 canonical bytes。
pub fn compile_profile(source: &str, profile: &str) -> Result<GrammarProgram, Vec<CompileDiag>> {
    compile_inner(source, Some(profile))
}

/// 声明的 profile 能力清单名集（`profiles` 段；无该段 = 空集，任何
/// `profiles:` 门控属性都是编译错误——防止静默全保留）。
pub fn declared_profiles(source: &str) -> Result<Vec<String>, Vec<CompileDiag>> {
    let atom = AtomParser::parse(source).map_err(|e| {
        vec![CompileDiag {
            message: format!("atom parse error: {e:?}"),
            path: "<document>".into(),
        }]
    })?;
    let AtomDoc::Node(root) = atom else {
        return Err(vec![CompileDiag {
            message: "grammar document must be a `grammar(...)` node".into(),
            path: "<document>".into(),
        }]);
    };
    let mut c = Ctx {
        diags: Vec::new(),
        profile: None,
        profile_names: Vec::new(),
        included_profiles: Vec::new(),
    };
    c.collect_profiles(&root);
    if !c.diags.is_empty() {
        return Err(c.diags);
    }
    Ok(c.profile_names)
}

fn compile_inner(source: &str, profile: Option<&str>) -> Result<GrammarProgram, Vec<CompileDiag>> {
    let atom = AtomParser::parse(source).map_err(|e| {
        vec![CompileDiag {
            message: format!("atom parse error: {e:?}"),
            path: "<document>".into(),
        }]
    })?;
    let mut c = Ctx {
        diags: Vec::new(),
        profile: None,
        profile_names: Vec::new(),
        included_profiles: Vec::new(),
    };
    let program = c.build(atom, profile)?;
    if !c.diags.is_empty() {
        return Err(c.diags);
    }
    Ok(program)
}

struct Ctx {
    diags: Vec<CompileDiag>,
    profile: Option<String>,
    profile_names: Vec<String>,
    included_profiles: Vec<String>,
}

impl Ctx {
    fn err(&mut self, path: &str, msg: String) {
        self.diags.push(CompileDiag {
            message: msg,
            path: path.to_string(),
        });
    }

    /// `profiles` 段收集 + 与当前编译模式的核对。
    fn collect_profiles(&mut self, root: &auto_val::Node) {
        let mut section = None;
        for (_k, kid) in root.kids_iter() {
            let auto_val::Kid::Node(n) = kid else {
                continue;
            };
            match n.name.as_str() {
                "profiles" => {
                    if section.is_some() {
                        self.err("profiles", "duplicate `profiles` section".into());
                    }
                    section = Some(n.clone());
                }
                _ => {}
            }
        }
        let Some(sec) = section else {
            return;
        };
        let version = pint(&sec, "version").unwrap_or(1) as u64;
        if version != 1 {
            self.err(
                "profiles",
                format!("unsupported profiles version {version}"),
            );
        }
        let mut compositions = Vec::new();
        for (_k, kid) in sec.kids_iter() {
            let auto_val::Kid::Node(p) = kid else {
                continue;
            };
            if p.name.as_str() != "profile" {
                self.err("profiles", format!("unknown node `{}`", p.name));
                continue;
            }
            let name = pstr(p, "name").unwrap_or_default();
            if name.is_empty() {
                self.err("profiles.profile", "missing `name`".into());
                continue;
            }
            if self.profile_names.contains(&name) {
                self.err(
                    &format!("profiles.profile.{name}"),
                    format!("duplicate profile `{name}`"),
                );
            }
            if p.props_iter().any(|(key, _)| matches!(key, auto_val::ValueKey::Str(name) if name.as_str() == "includes")) {
                let value = p.get_prop_of("includes");
                let members: Option<Vec<String>> = match &value {
                    auto_val::Value::Array(items) => items.values.iter().map(as_str).collect(),
                    _ => None,
                };
                match members {
                    Some(members) if !members.is_empty() => {
                        compositions.push((name.clone(), members));
                    }
                    _ => self.err(
                        &format!("profiles.profile.{name}"),
                        "`includes` must be a nonempty list of profile names".into(),
                    ),
                }
            }
            self.profile_names.push(name);
        }
        for (name, members) in &compositions {
            let path = format!("profiles.profile.{name}");
            for (index, member) in members.iter().enumerate() {
                if member == name {
                    self.err(&path, "a profile cannot include itself".into());
                } else if !self.profile_names.contains(member) {
                    self.err(&path, format!("unknown included profile `{member}`"));
                } else if compositions.iter().any(|(other, _)| other == member) {
                    self.err(
                        &path,
                        format!("included profile `{member}` must be a base profile"),
                    );
                } else if members[..index].contains(member) {
                    self.err(&path, format!("duplicate included profile `{member}`"));
                }
            }
        }
        if let Some(active) = self.profile.clone() {
            if !self.profile_names.contains(&active) {
                self.err(
                    "profiles",
                    format!("profile `{active}` is not declared in the `profiles` section"),
                );
            }
            if let Some((_, members)) = compositions.into_iter().find(|(name, _)| name == &active) {
                self.included_profiles = members;
            }
        }
    }

    /// 门控属性 `profiles: [a, b]` 是否放行当前编译（无属性 = 全 profile 放行）。
    fn gate_allows(&mut self, node: &auto_val::Node, path: &str) -> bool {
        let Some(list) = plist(node, "profiles") else {
            return true;
        };
        if self.profile_names.is_empty() {
            self.err(
                path,
                "`profiles:` gate requires a declared `profiles` section".into(),
            );
            return true;
        }
        let Some(active) = &self.profile else {
            // plain `compile`（无 profile 模式）：声明了 profiles 段的共享源
            // 必须显式经 compile_profile——静默裁剪会产出一个形状错误的
            // "半语法"，这是编译错误，不是隐式降级。
            self.err(
                path,
                "gated node requires compile_profile (plain compile of a profiles grammar is refused)".into(),
            );
            return false;
        };
        list.iter()
            .any(|p| p == active || self.included_profiles.contains(p))
    }

    fn build(
        &mut self,
        atom: AtomDoc,
        profile: Option<&str>,
    ) -> Result<GrammarProgram, Vec<CompileDiag>> {
        let AtomDoc::Node(root) = atom else {
            return Err(vec![CompileDiag {
                message: "grammar document must be a `grammar(...)` node".into(),
                path: "<document>".into(),
            }]);
        };
        if root.name.as_str() != "grammar" {
            return Err(vec![CompileDiag {
                message: format!("root node must be `grammar`, found `{}`", root.name),
                path: "<document>".into(),
            }]);
        };
        self.profile = profile.map(|s| s.to_string());
        self.collect_profiles(&root);
        let name = pstr(&root, "name").unwrap_or_else(|| {
            self.err("grammar", "missing `name`".into());
            "unnamed".into()
        });
        let revision = pint(&root, "revision").unwrap_or(1) as u64;
        let newline_significant = pbool(&root, "newline").unwrap_or(false);
        let stmt_end: Vec<String> = plist(&root, "stmt-end").unwrap_or_default();
        let sync: Vec<String> = plist(&root, "sync").unwrap_or_default();
        let sep: Vec<String> = plist(&root, "sep").unwrap_or_default();

        let mut tokens_node = None;
        let mut rules_node = None;
        let mut pratt_nodes: Vec<auto_val::Node> = Vec::new();
        let mut indent_node = None;
        let mut outline = OutlineSpec {
            decl_rule: String::new(),
            name_field: String::new(),
            params_field: None,
        };
        let mut has_outline = false;
        for (_k, kid) in root.kids_iter() {
            let node = match kid {
                auto_val::Kid::Node(n) => n.as_ref(),
                auto_val::Kid::Lazy(_) => continue,
            };
            match node.name.as_str() {
                "tokens" => tokens_node = Some(node.clone()),
                "rules" => rules_node = Some(node.clone()),
                "pratt" => pratt_nodes.push(node.clone()),
                "indent" => indent_node = Some(node.clone()),
                "profiles" => {}
                // PLAN-979：上下文名称表在 tokens 之后单独解析。
                "contextual" => {}
                "outline" => {
                    has_outline = true;
                    outline.decl_rule = pstr(node, "decl-rule").unwrap_or_default();
                    outline.name_field = pstr(node, "name-field").unwrap_or_default();
                    outline.params_field = pstr(node, "params-field");
                }
                other => self.err("grammar", format!("unknown section `{other}`")),
            }
        }

        // ---- tokens ----
        let mut token_names: Vec<String> = Vec::new();
        let mut scan_rules: Vec<ScanRule> = Vec::new();
        let mut literal_of: Vec<Option<String>> = Vec::new();
        if let Some(tn) = &tokens_node {
            for (_k, kid) in tn.kids_iter() {
                let auto_val::Kid::Node(t) = kid else {
                    continue;
                };
                let t = t.as_ref();
                let tname = t.name.to_string();
                if !self.gate_allows(t, &format!("tokens.{tname}")) {
                    continue;
                }
                let id = token_names.len() as u32;
                if token_names.contains(&tname) {
                    self.err(
                        &format!("tokens.{tname}"),
                        format!("duplicate token `{tname}`"),
                    );
                }
                if let Some(syn) = pstr(t, "synthetic") {
                    if !matches!(syn.as_str(), "indent" | "dedent") {
                        self.err(
                            &format!("tokens.{tname}"),
                            format!("unknown synthetic token kind `{syn}` (expected indent/dedent)"),
                        );
                    }
                    token_names.push(tname);
                    literal_of.push(None);
                    continue;
                }
                let trivia = pbool(t, "trivia").unwrap_or(false);
                let matcher = if let Some(lit) = pstr(t, "literal") {
                    if lit.is_empty() {
                        self.err(&format!("tokens.{tname}"), "empty literal".into());
                    }
                    let ignore_case = pbool(t, "ignore-case").unwrap_or(false);
                    literal_of.push(Some(lit.clone()));
                    if ignore_case {
                        Matcher::LiteralIgnoreCase(lit)
                    } else {
                        Matcher::Literal(lit)
                    }
                } else if let Some(start) = pstr(t, "delim") {
                    let end = pstr(t, "close").unwrap_or_else(|| start.clone());
                    if start.is_empty() || end.is_empty() {
                        self.err(
                            &format!("tokens.{tname}"),
                            "delim requires non-empty start and close delimiters".into(),
                        );
                    }
                    let escape = pbool(t, "escape").unwrap_or(false);
                    literal_of.push(None);
                    Matcher::DelimitedString { start, end, escape }
                } else if let Some(cs) = pstr(t, "charset") {
                    let cont_owned = pstr(t, "cont").unwrap_or_else(|| cs.clone());
                    let first = parse_charset(&cs);
                    let cont_set = parse_charset(&cont_owned);
                    if first.is_empty() {
                        self.err(
                            &format!("tokens.{tname}"),
                            format!(
                                "charset `{cs}` matches nothing (non-progressing scanner rule)"
                            ),
                        );
                    }
                    literal_of.push(None);
                    Matcher::Charset {
                        first,
                        cont: cont_set,
                        min_len: 1,
                    }
                } else if phas(t, "quote") {
                    let q = pstr(t, "quote").unwrap_or_else(|| "\"".into());
                    let qb = q.as_bytes().first().copied().unwrap_or(b'"');
                    let esc = pbool(t, "escape").unwrap_or(true);
                    literal_of.push(None);
                    Matcher::StringLit {
                        quote: qb,
                        escape: esc,
                    }
                } else if let Some(start) = pstr(t, "line-comment") {
                    literal_of.push(None);
                    Matcher::LineComment(start)
                } else if let Some(start) = pstr(t, "line-text") {
                    let close = pstr(t, "close").unwrap_or_default();
                    let close = match close.as_bytes() {
                        [byte] if byte.is_ascii() && !matches!(*byte, b'\r' | b'\n') => *byte,
                        _ => {
                            self.err(
                                &format!("tokens.{tname}"),
                                "line-text requires one ASCII closing delimiter".into(),
                            );
                            b'}'
                        }
                    };
                    literal_of.push(None);
                    Matcher::LineText { start, close }
                } else if phas(t, "block-comment") {
                    let start = pstr(t, "block-comment").unwrap_or_else(|| "/*".into());
                    let end = pstr(t, "close").unwrap_or_else(|| "*/".into());
                    let nested = pbool(t, "nested").unwrap_or(false);
                    literal_of.push(None);
                    Matcher::BlockComment { start, end, nested }
                } else {
                    self.err(
                        &format!("tokens.{tname}"),
                        format!("token `{tname}` has no matcher (literal/charset/quote/line-comment/line-text/block-comment)"),
                    );
                    literal_of.push(None);
                    Matcher::Literal("\u{0}impossible".into())
                };
                token_names.push(tname.clone());
                scan_rules.push(ScanRule {
                    mode: 0,
                    matcher,
                    token: id,
                    trivia,
                    next_mode: 0,
                });
            }
        }
        if token_names.is_empty() {
            self.err("tokens", "no tokens declared".into());
        }

        // ---- contextual（PLAN-979 T-H0-I）----
        // 槽位限定拼写的声明表：词法仍走通用 token，只有声明为 CtxName 的
        // 规则步要求逐字节拼写。声明本身可被 profile 裁剪（未启用 = 该面
        // 完全没有这些结构名），步骤引用被裁项 = 编译错误。
        struct RawCtx {
            name: String,
            spelling: String,
            token: Option<u32>,
            role: String,
            enabled: bool,
        }
        let mut raw_ctx: Vec<RawCtx> = Vec::new();
        let mut ctx_section_seen = false;
        for (_k, kid) in root.kids_iter() {
            let node = match kid {
                auto_val::Kid::Node(n) => n.as_ref(),
                auto_val::Kid::Lazy(_) => continue,
            };
            if node.name.as_str() != "contextual" {
                continue;
            }
            if ctx_section_seen {
                self.err("contextual", "duplicate `contextual` section".into());
            }
            ctx_section_seen = true;
            let version = pint(node, "version").unwrap_or(1) as u64;
            if version != 1 {
                self.err(
                    "contextual",
                    format!("unsupported contextual schema version {version}"),
                );
            }
            for (_k2, kid2) in node.kids_iter() {
                let e = match kid2 {
                    auto_val::Kid::Node(n) => n.as_ref(),
                    auto_val::Kid::Lazy(_) => continue,
                };
                if e.name.as_str() != "name" {
                    self.err("contextual", format!("unknown node `{}`", e.name));
                    continue;
                }
                let path = format!("contextual.{}", pos_name(e).unwrap_or_default());
                let cname = pos_name(e).unwrap_or_default();
                if cname.is_empty() {
                    self.err(&path, "contextual name requires `name(<id>)`".into());
                    continue;
                }
                if raw_ctx.iter().any(|x| x.name == cname) {
                    self.err(&path, format!("duplicate contextual name `{cname}`"));
                }
                let spelling = pstr(e, "spelling").unwrap_or_default();
                if spelling.is_empty() {
                    self.err(&path, "missing `spelling`".into());
                }
                let token_name = pstr(e, "token").unwrap_or_default();
                let token = token_names
                    .iter()
                    .position(|t| *t == token_name)
                    .map(|i| i as u32);
                if token.is_none() {
                    self.err(&path, format!("unknown `token` `{token_name}`"));
                }
                let role = pstr(e, "role").unwrap_or_default();
                if role.is_empty() {
                    self.err(&path, "missing `role`".into());
                }
                let enabled = self.gate_allows(e, &path);
                raw_ctx.push(RawCtx {
                    name: cname,
                    spelling,
                    token,
                    role,
                    enabled,
                });
            }
        }
        // 启用序压缩：id = 启用项下标（与规则/pratt 表同一纪律）。
        let mut ctx_names: Vec<CtxNameSpec> = Vec::new();
        for r in raw_ctx.iter().filter(|x| x.enabled) {
            let Some(token) = r.token else { continue };
            // 同一 token+spelling 只能有一个角色（槽位拼写不得二义）。
            if let Some(prev) = ctx_names
                .iter()
                .find(|p| p.token == token && p.spelling == r.spelling)
            {
                if prev.role != r.role {
                    self.err(
                        &format!("contextual.{}", r.name),
                        format!(
                            "spelling `{}` already declares role `{}`",
                            r.spelling, prev.role
                        ),
                    );
                }
            }
            ctx_names.push(CtxNameSpec {
                name: r.name.clone(),
                spelling: r.spelling.clone(),
                token,
                role: r.role.clone(),
            });
        }
        let ctx_of_name = |n: &str| -> Option<u32> {
            ctx_names.iter().position(|c| c.name == n).map(|i| i as u32)
        };
        let ctx_trimmed = |n: &str| -> bool { raw_ctx.iter().any(|x| x.name == n && !x.enabled) };

        let tok_of_literal = |lit: &str| -> Option<u32> {
            literal_of
                .iter()
                .position(|l| l.as_deref() == Some(lit))
                .map(|i| i as u32)
        };
        let tok_of_name =
            |n: &str| -> Option<u32> { token_names.iter().position(|t| t == n).map(|i| i as u32) };

        // ---- rules（两遍：名字先行，允许前向引用）----
        // PLAN-927 裁剪：pass1 记录每个规则的 `profiles:` 门；pass2 解析步骤
        // 时跳过被裁 alt；随后压缩规则表并重映射 Rule 引用——存活步引用被裁
        // 规则 = 编译错误（防静默错形状）。
        struct RawRule {
            name: String,
            recover: bool,
            reuse: bool,
            node: auto_val::Node,
            enabled: bool,
        }
        let mut raw_rules: Vec<RawRule> = Vec::new();
        if let Some(rn) = &rules_node {
            for (_k, kid) in rn.kids_iter() {
                let auto_val::Kid::Node(r) = kid else {
                    continue;
                };
                let r = r.as_ref();
                let rname = r.name.to_string();
                if raw_rules.iter().any(|x| x.name == rname) {
                    self.err(
                        &format!("rules.{rname}"),
                        format!("duplicate rule `{rname}`"),
                    );
                }
                let enabled = self.gate_allows(r, &format!("rules.{rname}"));
                raw_rules.push(RawRule {
                    name: rname,
                    recover: pbool(r, "recover").unwrap_or(false),
                    reuse: pbool(r, "reuse").unwrap_or(false),
                    node: r.clone(),
                    enabled,
                });
            }
        }
        // 全名索引（未压缩 id 空间；压缩后重映射）。
        let full_rule_names: Vec<String> = raw_rules.iter().map(|r| r.name.clone()).collect();
        let rule_of_full = |n: &str| -> Option<u32> {
            full_rule_names
                .iter()
                .position(|r| r == n)
                .map(|i| i as u32)
        };
        // 压缩映射：full id -> Option<compact id>（被裁 = None）。
        let mut compact_of: Vec<Option<u32>> = Vec::with_capacity(raw_rules.len());
        {
            let mut next = 0u32;
            for r in &raw_rules {
                if r.enabled {
                    compact_of.push(Some(next));
                    next += 1;
                } else {
                    compact_of.push(None);
                }
            }
        }

        let mut field_names: Vec<String> = Vec::new();
        let mut field_of = |n: &str| -> u32 {
            match field_names.iter().position(|f| f == n) {
                Some(i) => i as u32,
                None => {
                    field_names.push(n.to_string());
                    (field_names.len() - 1) as u32
                }
            }
        };

        // pratt 表门控：被裁表不进入编译产物；存活表按启用序**压缩重映射**
        // （Atom::Pratt 索引 = 压缩后下标，与规则表同一纪律）。
        let mut pratt_enabled: Vec<bool> = Vec::new();
        for pn in &pratt_nodes {
            let path = format!("pratt.{}", pn.name);
            pratt_enabled.push(self.gate_allows(pn, &path));
        }
        let pratt_compact: Vec<Option<u32>> = {
            let mut next = 0u32;
            pratt_enabled
                .iter()
                .map(|&e| {
                    if e {
                        let c = next;
                        next += 1;
                        Some(c)
                    } else {
                        None
                    }
                })
                .collect()
        };
        let pratt_of_name = |n: &str| -> Option<u32> {
            pratt_nodes
                .iter()
                .position(|p| pos_name(p).as_deref() == Some(n))
                .and_then(|i| pratt_compact[i])
        };

        let mut parse_steps = |ctx: &mut Ctx,
                               node: &auto_val::Node,
                               rule_path: &str|
         -> Vec<Step> {
            let mut steps = Vec::new();
            for (_k, kid) in node.kids_iter() {
                let auto_val::Kid::Node(s) = kid else {
                    continue;
                };
                let s = s.as_ref();
                // 步骤级门控（含包装步骤 `opt(profiles: [...]) { ... }`）：
                // 被裁步骤整个跳过（可选步骤=缺席，列表步骤=无此项）。
                if !ctx.gate_allows(s, rule_path) {
                    continue;
                }
                let sname = s.name.to_string();
                // `list(...)`/`list-nl(...)`/`many(...)` 包装：把被包装步骤升级为列表步。
                let (wrapper, inner): (Option<&str>, Option<&auto_val::Node>) = match sname.as_str()
                {
                    "list" | "list-nl" | "many" | "opt" => {
                        // 形态：子节点 `list { x() {} }`（x 为被包装步骤）。
                        let mut inner_node = None;
                        for (_k2, kid2) in s.kids_iter() {
                            if let auto_val::Kid::Node(sub) = kid2 {
                                inner_node = Some(sub.as_ref());
                            }
                        }
                        (Some(sname.as_str()), inner_node)
                    }
                    _ => (None, None),
                };
                let target: &auto_val::Node = inner.unwrap_or(s);
                let sname2 = if inner.is_some() {
                    target.name.to_string()
                } else {
                    sname.clone()
                };
                let repeat = if let Some(w) = wrapper {
                    match w {
                        "list" => Repeat::ListPlain,
                        "list-nl" => Repeat::ListNewline,
                        "many" => Repeat::ZeroOrMore,
                        _ => Repeat::Optional,
                    }
                } else {
                    match pstr(s, "repeat").as_deref() {
                        None | Some("once") => Repeat::Once,
                        Some("opt") => Repeat::Optional,
                        Some("many") => Repeat::ZeroOrMore,
                        Some("list") => Repeat::ListPlain,
                        Some("list-nl") => Repeat::ListNewline,
                        Some(other) => {
                            ctx.err(rule_path, format!("unknown repeat `{other}`"));
                            Repeat::Once
                        }
                    }
                };
                let src_props = if inner.is_some() { target } else { s };
                let field = pstr(src_props, "field").map(|f| field_of(&f));
                let same_line = pbool(src_props, "same-line").unwrap_or(false);
                let cut = pbool(src_props, "cut").unwrap_or(false);
                let remap_rule = |ctx: &mut Ctx, full: u32, rule_path: &str| -> u32 {
                    match compact_of[full as usize] {
                        Some(c) => c,
                        None => {
                            ctx.err(
                                rule_path,
                                format!(
                                    "step references rule `{}` which is trimmed for this profile",
                                    full_rule_names[full as usize]
                                ),
                            );
                            0
                        }
                    }
                };
                let atom = match sname2.as_str() {
                    "lit" => {
                        let litv = pstr(src_props, "of").unwrap_or_default();
                        match tok_of_literal(&litv) {
                            Some(t) => Atom::Tok(t),
                            None => {
                                ctx.err(
                                    rule_path,
                                    format!("lit `{litv}` has no matching token literal"),
                                );
                                Atom::Tok(0)
                            }
                        }
                    }
                    "tok" => {
                        let tn = pstr(src_props, "of").unwrap_or_default();
                        match tok_of_name(&tn) {
                            Some(t) => Atom::Tok(t),
                            None => {
                                ctx.err(rule_path, format!("tok `{tn}` unknown"));
                                Atom::Tok(0)
                            }
                        }
                    }
                    "ref" => {
                        let rn = pstr(src_props, "of").unwrap_or_default();
                        match rule_of_full(&rn) {
                            Some(r) => Atom::Rule(remap_rule(ctx, r, rule_path)),
                            None => {
                                ctx.err(rule_path, format!("ref `{rn}` unknown"));
                                Atom::Rule(0)
                            }
                        }
                    }
                    "pratt" => {
                        let pn = pstr(src_props, "of").unwrap_or_default();
                        match pratt_of_name(&pn) {
                            Some(i) => Atom::Pratt(i),
                            None => {
                                ctx.err(
                                    rule_path,
                                    format!("pratt `{pn}` unknown or trimmed for this profile"),
                                );
                                Atom::Pratt(0)
                            }
                        }
                    }
                    // PLAN-979：槽位限定拼写步——`name(of: "<contextual id>")`。
                    "name" => {
                        let cn = pstr(src_props, "of").unwrap_or_default();
                        match ctx_of_name(&cn) {
                            Some(i) => Atom::CtxName(i),
                            None => {
                                if ctx_trimmed(&cn) {
                                    ctx.err(
                                        rule_path,
                                        format!(
                                            "step references contextual name `{cn}` which is trimmed for this profile"
                                        ),
                                    );
                                } else {
                                    ctx.err(rule_path, format!("contextual name `{cn}` unknown"));
                                }
                                Atom::Tok(0)
                            }
                        }
                    }
                    other => {
                        if let Some(r) = rule_of_full(other) {
                            Atom::Rule(remap_rule(ctx, r, rule_path))
                        } else if let Some(t) = tok_of_name(other) {
                            Atom::Tok(t)
                        } else {
                            ctx.err(
                                rule_path,
                                format!("step `{other}` is neither lit/tok/ref/pratt nor a known rule/token"),
                            );
                            Atom::Tok(0)
                        }
                    }
                };
                let atom = if pbool(src_props, "adjacent").unwrap_or(false) {
                    match atom {
                        Atom::Tok(token) if repeat == Repeat::Once => Atom::TokAdjacent(token),
                        _ => {
                            ctx.err(rule_path, "adjacent requires a single token step".into());
                            atom
                        }
                    }
                } else {
                    atom
                };
                steps.push(Step {
                    atom,
                    field,
                    repeat,
                    same_line,
                    cut,
                });
            }
            steps
        };

        let mut rules: Vec<RuleSpec> = Vec::new();
        // PLAN-979：规则诊断标签（构造级诊断数据，与 rules 平行）。
        let mut rule_expects: Vec<Option<String>> = Vec::new();
        for r in &raw_rules {
            if !r.enabled {
                continue;
            }
            let rname = &r.name;
            let path = format!("rules.{rname}");
            let mut alts: Vec<Alt> = Vec::new();
            let has_alt_children = r
                .node
                .kids_iter()
                .any(|(_k, kid)| matches!(kid, auto_val::Kid::Node(n) if n.name.as_str() == "alt"));
            if let Some(name) = pstr(&r.node, "tokens-like") {
                if r.node.kids_iter().next().is_some() {
                    self.err(&path, "tokens-like cannot have rule children".into());
                }
                let adjacent = pbool(&r.node, "adjacent").unwrap_or(false);
                if let Some(variants) = tok_of_name(&name)
                    .and_then(|token| charset_token_alts(&scan_rules, token, adjacent))
                {
                    alts = variants;
                } else {
                    self.err(&path, format!("tokens-like `{name}` must reference a non-trivia charset token"));
                }
            } else if has_alt_children {
                for (_k, kid) in r.node.kids_iter() {
                    let auto_val::Kid::Node(a) = kid else {
                        continue;
                    };
                    let a = a.as_ref();
                    if a.name.as_str() != "alt" {
                        self.err(
                            &path,
                            format!("mixed alt/non-alt children in rule `{rname}`"),
                        );
                        continue;
                    }
                    if !self.gate_allows(a, &format!("{path}.alt")) {
                        continue;
                    }
                    alts.push(Alt {
                        steps: parse_steps(self, a, &path),
                    });
                }
            } else {
                alts.push(Alt {
                    steps: parse_steps(self, &r.node, &path),
                });
            }
            if alts.is_empty() {
                self.err(&path, format!("rule `{rname}` has no alternatives"));
            }
            rule_expects.push(pstr(&r.node, "expect"));
            rules.push(RuleSpec {
                name: rname.clone(),
                alts,
                recover: r.recover,
                reuse: r.reuse,
            });
        }
        let rule_of =
            |n: &str| -> Option<u32> { rules.iter().position(|r| r.name == n).map(|i| i as u32) };

        // ---- pratt 表体 ----
        let mut pratt: Vec<PrattSpec> = Vec::new();
        for (pi, pn) in pratt_nodes.iter().enumerate() {
            if !pratt_enabled[pi] {
                continue;
            }
            let path = format!("pratt.{}", pn.name);
            let primary = pstr(pn, "primary")
                .and_then(|n| rule_of(&n))
                .unwrap_or_else(|| {
                    self.err(&path, "primary rule unknown".into());
                    0
                });
            let mut ops = Vec::new();
            for (_k, kid) in pn.kids_iter() {
                let auto_val::Kid::Node(o) = kid else {
                    continue;
                };
                let o = o.as_ref();
                if o.name.as_str() != "op" {
                    continue;
                }
                if !self.gate_allows(o, &format!("{path}.op")) {
                    continue;
                }
                let binding = pint(o, "binding").unwrap_or(0) as u8;
                let assoc = match pstr(o, "assoc").as_deref() {
                    Some("right") => Assoc::Right,
                    _ => Assoc::Left,
                };
                let rhs_newline = o.kids_iter().any(|(_, kid)| {
                    let auto_val::Kid::Node(option) = kid else {
                        return false;
                    };
                    option.name.as_str() == "rhs-newline"
                        && self.gate_allows(option.as_ref(), &format!("{path}.op.rhs-newline"))
                });
                if binding == 0 || binding > 100 {
                    self.err(&path, format!("op binding {binding} out of (0,100]"));
                }
                let lit = pstr(o, "of").unwrap_or_default();
                match tok_of_literal(&lit) {
                    Some(t) => ops.push(PrattOp {
                        op: t,
                        binding,
                        assoc,
                        rhs_newline,
                    }),
                    None => self.err(&path, format!("op literal `{lit}` has no token")),
                }
            }
            let group = plist(pn, "group");
            let (group_open, group_close) = match &group {
                Some(g) if g.len() == 2 => (tok_of_literal(&g[0]), tok_of_literal(&g[1])),
                _ => (None, None),
            };
            let mut call_paren = None;
            let mut call_args = None;
            for (_k, kid) in pn.kids_iter() {
                let auto_val::Kid::Node(c) = kid else {
                    continue;
                };
                let c = c.as_ref();
                if c.name.as_str() == "call" {
                    let open = pstr(c, "open").unwrap_or_else(|| "(".into());
                    let close = pstr(c, "close").unwrap_or_else(|| ")".into());
                    let same_line = pbool(c, "same-line").unwrap_or(false);
                    let nl_free = pbool(c, "nl-free").unwrap_or(true);
                    call_paren = Some(CallParenRule {
                        open: tok_of_literal(&open).unwrap_or(0),
                        close: tok_of_literal(&close).unwrap_or(0),
                        newline_free_inside: nl_free,
                        callee_same_line: same_line,
                    });
                    if let Some(ar) = pstr(c, "args") {
                        call_args = rule_of(&ar);
                        if call_args.is_none() {
                            self.err(&path, format!("call args rule `{ar}` unknown"));
                        }
                    }
                }
            }
            let mut postfix_tail = None;
            if let Some(rn) = pstr(pn, "postfix") {
                // 规则存在但被本 profile 裁剪 = 无点后缀面（None 合法）；
                // 规则完全不存在才是配置错误。
                match rule_of(&rn) {
                    Some(r) => postfix_tail = Some(r),
                    None => {
                        if rule_of_full(&rn).is_some() {
                            postfix_tail = None;
                        } else {
                            self.err(&path, format!("postfix rule `{rn}` unknown"));
                        }
                    }
                }
            }
            pratt.push(PrattSpec {
                primary,
                ops,
                group_open,
                group_close,
                call_paren,
                call_args,
                postfix_tail,
            });
        }

        if has_outline {
            if outline.decl_rule.is_empty() || outline.name_field.is_empty() {
                self.err("outline", "decl-rule/name-field required".into());
            }
            if rule_of(&outline.decl_rule).is_none() {
                self.err(
                    "outline",
                    format!("decl-rule `{}` unknown", outline.decl_rule),
                );
            }
        }

        self.check_grammar(&rules)?;

        let stmt_end_ids: Vec<u32> = stmt_end
            .iter()
            .filter_map(|s| {
                let id = tok_of_name(s);
                if id.is_none() {
                    self.err("grammar", format!("stmt-end `{s}` unknown"));
                }
                id
            })
            .collect();
        let sync_ids: Vec<u32> = sync
            .iter()
            .filter_map(|s| {
                let id = tok_of_name(s);
                if id.is_none() {
                    self.err("grammar", format!("sync `{s}` unknown"));
                }
                id
            })
            .collect();
        let sep_ids: Vec<u32> = sep
            .iter()
            .filter_map(|s| {
                let id = tok_of_name(s);
                if id.is_none() {
                    self.err("grammar", format!("sep `{s}` unknown"));
                }
                id
            })
            .collect();
        // 未声明 sep 时回退为 stmt_end 全集（兼容旧形态；含 `}` 由边界检查兜底）。
        let sep_ids = if sep_ids.is_empty() {
            stmt_end_ids.clone()
        } else {
            sep_ids
        };
        let start = rule_of("program").unwrap_or_else(|| {
            self.err("rules", "start rule `program` missing".into());
            0
        });

        let prog_name = match &self.profile {
            Some(p) => format!("{name}/{p}"),
            None => name,
        };
        let indent = if let Some(ind_node) = &indent_node {
            let mut req_tok = |field: &str| -> u32 {
                match pstr(ind_node, field) {
                    Some(n) => match tok_of_name(&n) {
                        Some(id) => id,
                        None => {
                            self.err(
                                &format!("indent.{field}"),
                                format!("unknown token `{n}`"),
                            );
                            0
                        }
                    },
                    None => {
                        self.err(
                            "indent",
                            format!("missing required indent field `{field}`"),
                        );
                        0
                    }
                }
            };
            let newline = req_tok("newline");
            let indent_tok = req_tok("indent");
            let dedent = req_tok("dedent");
            let ws = req_tok("ws");
            let comment = pstr(ind_node, "comment").and_then(|n| match tok_of_name(&n) {
                Some(id) => Some(id),
                None => {
                    self.err("indent.comment", format!("unknown comment token `{n}`"));
                    None
                }
            });
            let tab_width_raw = pint(ind_node, "tab-width").unwrap_or(8);
            if tab_width_raw <= 0 || tab_width_raw > 16 {
                self.err(
                    "indent.tab-width",
                    format!("invalid tab-width `{tab_width_raw}` (expected 1..=16)"),
                );
            }
            Some(IndentSpec {
                newline,
                indent: indent_tok,
                dedent,
                ws,
                comment,
                tab_width: tab_width_raw.clamp(1, 16) as u8,
            })
        } else {
            None
        };

        let mut p = GrammarProgram {
            name: prog_name,
            revision,
            schema_version: GRAMMAR_SCHEMA_VERSION,
            scanner: ScannerProgram {
                mode_names: vec!["code".into()],
                rules: scan_rules,
            },
            tokens: token_names
                .into_iter()
                .map(|n| TokenSpec { name: n })
                .collect(),
            rules,
            pratt,
            field_names,
            ctx_names,
            rule_expects,
            start,
            newline: NewlinePolicy {
                significant: newline_significant,
                stmt_end: stmt_end_ids,
                sep_consume: sep_ids,
            },
            recovery: RecoverySpec { sync: sync_ids },
            outline: if has_outline { Some(outline) } else { None },
            indent,
            identity: identity::PackageIdentity {
                name: String::new(),
                grammar_id: identity::GrammarId(String::new()),
            },
        };
        if p.uses_v2_extensions() {
            p.schema_version = 2;
        }
        let canonical = p.canonical_bytes();
        let versions = if p.uses_v2_extensions() {
            [
                GRAMMAR_SCHEMA_VERSION_V2_STR,
                RUNTIME_VERSION,
                SCANNER_ABI_VERSION_V3,
                PARSER_ABI_VERSION_V4,
            ]
        } else {
            [
                GRAMMAR_SCHEMA_VERSION_STR,
                RUNTIME_VERSION,
                SCANNER_ABI_VERSION,
                PARSER_ABI_VERSION,
            ]
        };
        p.identity = identity::package_identity(&p.name, &canonical, &versions);
        Ok(p)
    }

    /// 生成期检查：可空性 fixpoint、可空 repeat 拒绝、左递归（经可空前缀的环）。
    fn check_grammar(&mut self, rules: &[RuleSpec]) -> Result<(), Vec<CompileDiag>> {
        let n = rules.len();
        if n == 0 {
            self.err("rules", "no rules".into());
            return Err(self.diags.clone());
        }
        let mut nullable = vec![false; n];
        let mut changed = true;
        while changed {
            changed = false;
            for (ri, r) in rules.iter().enumerate() {
                if nullable[ri] {
                    continue;
                }
                for alt in &r.alts {
                    // 步可空 = 原子可空 **或** repeat 为 opt/many/list（fixpoint 语义）。
                    let alt_nullable = alt.steps.iter().all(|s| {
                        let atom_null = match s.atom {
                            Atom::Tok(_) | Atom::TokAdjacent(_) | Atom::CtxName(_) => false,
                            Atom::Rule(sub) => nullable.get(sub as usize).copied().unwrap_or(false),
                            Atom::Pratt(_) => false,
                        };
                        atom_null
                            || matches!(
                                s.repeat,
                                Repeat::Optional
                                    | Repeat::ZeroOrMore
                                    | Repeat::ListPlain
                                    | Repeat::ListNewline
                            )
                    });
                    if alt_nullable {
                        nullable[ri] = true;
                        changed = true;
                        break;
                    }
                }
            }
        }
        for r in rules {
            for alt in &r.alts {
                for s in &alt.steps {
                    let item_null = match s.atom {
                        Atom::Tok(_) | Atom::TokAdjacent(_) | Atom::CtxName(_) => false,
                        Atom::Rule(sub) => nullable.get(sub as usize).copied().unwrap_or(false),
                        Atom::Pratt(_) => false,
                    };
                    if item_null
                        && matches!(
                            s.repeat,
                            Repeat::ZeroOrMore | Repeat::ListPlain | Repeat::ListNewline
                        )
                    {
                        self.err(
                            &format!("rules.{}", r.name),
                            "repeat of nullable item is forbidden: zero-progress loop".into(),
                        );
                    }
                }
            }
        }
        let mut state = vec![0u8; n];
        fn dfs(
            ri: usize,
            rules: &[RuleSpec],
            nullable: &[bool],
            state: &mut [u8],
            diags: &mut Vec<CompileDiag>,
            path: &mut Vec<usize>,
        ) {
            if state[ri] == 1 {
                let cycle: Vec<String> = path.iter().map(|&i| rules[i].name.clone()).collect();
                diags.push(CompileDiag {
                    message: format!("left recursion detected: {}", cycle.join(" -> ")),
                    path: format!("rules.{}", rules[ri].name),
                });
                return;
            }
            if state[ri] == 2 {
                return;
            }
            state[ri] = 1;
            path.push(ri);
            for alt in &rules[ri].alts {
                for s in &alt.steps {
                    if let Atom::Rule(sub) = s.atom {
                        dfs(sub as usize, rules, nullable, state, diags, path);
                    }
                    let snull = match s.atom {
                        Atom::Tok(_) | Atom::TokAdjacent(_) | Atom::CtxName(_) => false,
                        Atom::Rule(sub) => nullable[sub as usize],
                        Atom::Pratt(_) => false,
                    };
                    let rep_nullable = matches!(
                        s.repeat,
                        Repeat::Optional
                            | Repeat::ZeroOrMore
                            | Repeat::ListPlain
                            | Repeat::ListNewline
                    );
                    if !(snull || rep_nullable) {
                        break;
                    }
                }
            }
            path.pop();
            state[ri] = 2;
        }
        let mut path = Vec::new();
        for i in 0..n {
            dfs(i, &rules, &nullable, &mut state, &mut self.diags, &mut path);
        }
        Ok(())
    }
}

/// 属性读取（auto-val `get_prop_of` 返回 Value，Nil = 缺席）。
fn pstr(n: &auto_val::Node, key: &str) -> Option<String> {
    as_str(&n.get_prop_of(key))
}
fn pint(n: &auto_val::Node, key: &str) -> Option<i64> {
    as_int(&n.get_prop_of(key))
}
fn pbool(n: &auto_val::Node, key: &str) -> Option<bool> {
    as_bool(&n.get_prop_of(key))
}
fn plist(n: &auto_val::Node, key: &str) -> Option<Vec<String>> {
    as_str_list(&n.get_prop_of(key))
}
fn phas(n: &auto_val::Node, key: &str) -> bool {
    !matches!(n.get_prop_of(key), auto_val::Value::Nil)
}
/// 位置参数名（`pratt(expr-table)` 的表名）。
fn pos_name(n: &auto_val::Node) -> Option<String> {
    for (k, v) in n.props_iter() {
        if let (auto_val::ValueKey::Str(key), auto_val::Value::Str(s)) = (k, v) {
            if key.is_empty() {
                return Some(s.to_string());
            }
        }
    }
    None
}

fn as_str(v: &auto_val::Value) -> Option<String> {
    match v {
        auto_val::Value::Str(s) => Some(s.to_string()),
        _ => None,
    }
}
fn as_int(v: &auto_val::Value) -> Option<i64> {
    match v {
        auto_val::Value::Int(i) => Some(*i as i64),
        auto_val::Value::Double(d) => Some(*d as i64),
        _ => None,
    }
}
fn as_bool(v: &auto_val::Value) -> Option<bool> {
    match v {
        auto_val::Value::Bool(b) => Some(*b),
        _ => None,
    }
}
fn as_str_list(v: &auto_val::Value) -> Option<Vec<String>> {
    match v {
        auto_val::Value::Array(a) => {
            let mut out = Vec::new();
            for x in &a.values {
                if let Some(s) = as_str(x) {
                    out.push(s);
                }
            }
            Some(out)
        }
        _ => None,
    }
}

/// 字符集语法：`a-zA-Z0-9_ \t` —— 区间与显式字符（受限集合，非任意 regex）。
fn charset_token_alts(scan_rules: &[ScanRule], token: u32, adjacent: bool) -> Option<Vec<Alt>> {
    let reference = scan_rules.get(token as usize)?;
    let Matcher::Charset { first, cont, min_len } = &reference.matcher else {
        return None;
    };
    if reference.trivia {
        return None;
    }

    // Keyword literals can match the same spelling as the charset. Use ordinary
    // token steps so the choice affects just this parser slot.
    let matches = |rule: &ScanRule| {
        if rule.token == token {
            return true;
        }
        let Matcher::Literal(value) = &rule.matcher else { return false };
        value.as_bytes().split_first().is_some_and(|(&head, tail)| {
            value.len() >= *min_len as usize
                && first.contains(head)
                && tail.iter().all(|&byte| cont.contains(byte))
        })
    };
    Some(scan_rules.iter().filter(|rule| !rule.trivia && matches(rule)).map(|rule| Alt {
        steps: vec![Step {
            atom: if adjacent { Atom::TokAdjacent(rule.token) } else { Atom::Tok(rule.token) },
            field: None,
            repeat: Repeat::Once,
            same_line: false,
            cut: false,
        }],
    }).collect())
}

pub fn parse_charset(spec: &str) -> CharSet {
    let mut cs = CharSet::empty();
    let ch: Vec<char> = spec.chars().collect();
    let mut i = 0;
    while i < ch.len() {
        let a = ch[i];
        if i + 2 < ch.len() && ch[i + 1] == '-' {
            let b = ch[i + 2];
            if (b as u32) >= (a as u32) && (b as u32) < 128 {
                let mut c = a as u32;
                while c <= b as u32 {
                    cs.add(c as u8);
                    c += 1;
                }
                i += 3;
                continue;
            }
        }
        if (a as u32) < 128 {
            cs.add(a as u8);
        }
        i += 1;
    }
    cs
}
