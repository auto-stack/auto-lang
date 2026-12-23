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

use std::collections::{HashMap, HashSet};

#[derive(Clone, Debug, PartialEq)]
pub struct CompileDiag {
    pub message: String,
    /// 配置中的节点路径（Atom 无字节位置，用路径标注定位）。
    pub path: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OverlayHeader {
    pub name: String,
    pub revision: u64,
    pub extends: String,
}

/// 解析 overlay 语法文件的根头信息（`name` / `revision` / `extends`）。
pub fn inspect_overlay_header(source: &str) -> Result<OverlayHeader, Vec<CompileDiag>> {
    let atom = AtomParser::parse(source).map_err(|e| {
        vec![CompileDiag {
            message: format!("atom parse error: {e:?}"),
            path: "<overlay>".into(),
        }]
    })?;
    let AtomDoc::Node(root) = atom else {
        return Err(vec![CompileDiag {
            message: "overlay document must be a `grammar(...)` node".into(),
            path: "<overlay>".into(),
        }]);
    };
    if root.name.as_str() != "grammar" {
        return Err(vec![CompileDiag {
            message: format!("overlay root node must be `grammar`, found `{}`", root.name),
            path: "<overlay>".into(),
        }]);
    }
    let name = pstr(&root, "name").unwrap_or_default();
    let extends = pstr(&root, "extends").unwrap_or_default();
    let revision = pint(&root, "revision").unwrap_or(1) as u64;
    let mut diags = Vec::new();
    if name.is_empty() {
        diags.push(CompileDiag {
            message: "overlay missing `name`".into(),
            path: "<overlay>/grammar".into(),
        });
    }
    if extends.is_empty() {
        diags.push(CompileDiag {
            message: "overlay missing `extends`".into(),
            path: if name.is_empty() {
                "<overlay>/grammar".into()
            } else {
                format!("{name}/grammar")
            },
        });
    }
    if !diags.is_empty() {
        return Err(diags);
    }
    Ok(OverlayHeader {
        name,
        revision,
        extends,
    })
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

/// PLAN-011：组合基语法与一个或多个 Overlay 语法，产出单一确定性 `GrammarProgram`。
pub fn compile_overlay(
    base_src: &str,
    overlays: &[&str],
) -> Result<GrammarProgram, Vec<CompileDiag>> {
    compile_profile_overlay(base_src, None, overlays)
}

/// PLAN-011：带可选 `profile` 的 Overlay 组合编译入口。
pub fn compile_profile_overlay(
    base_src: &str,
    profile: Option<&str>,
    overlays: &[&str],
) -> Result<GrammarProgram, Vec<CompileDiag>> {
    if overlays.is_empty() {
        return compile_inner(base_src, profile);
    }
    let base_atom = AtomParser::parse(base_src).map_err(|e| {
        vec![CompileDiag {
            message: format!("atom parse error: {e:?}"),
            path: "<document>".into(),
        }]
    })?;
    let mut ov_atoms = Vec::with_capacity(overlays.len());
    for (idx, src) in overlays.iter().enumerate() {
        let ov_atom = AtomParser::parse(src).map_err(|e| {
            vec![CompileDiag {
                message: format!("atom parse error: {e:?}"),
                path: format!("<overlay[{idx}]>"),
            }]
        })?;
        ov_atoms.push(ov_atom);
    }
    compile_overlay_docs(base_atom, profile, &ov_atoms)
}

/// PLAN-011：接受已解析 `AtomDoc` 的 Overlay 组合编译入口（避免重复 parse）。
pub fn compile_overlay_docs(
    base: AtomDoc,
    profile: Option<&str>,
    overlays: &[AtomDoc],
) -> Result<GrammarProgram, Vec<CompileDiag>> {
    let mut c = Ctx {
        diags: Vec::new(),
        profile: None,
        profile_names: Vec::new(),
        included_profiles: Vec::new(),
    };
    let program = c.build_with_overlays(base, profile, overlays)?;
    if !c.diags.is_empty() {
        return Err(c.diags);
    }
    Ok(program)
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
        self.build_with_overlays(atom, profile, &[])
    }

    fn build_with_overlays(
        &mut self,
        atom: AtomDoc,
        profile: Option<&str>,
        overlays: &[AtomDoc],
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
        if phas(&root, "extends") {
            self.err("grammar", "base grammar cannot declare `extends`".into());
        }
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

        // Parse & validate overlay headers/sections early.
        struct ParsedOverlay {
            name: String,
            revision: u64,
            tokens_nodes: Vec<auto_val::Node>,
            contextual_nodes: Vec<auto_val::Node>,
            rules_nodes: Vec<auto_val::Node>,
            extend_nodes: Vec<auto_val::Node>,
            pratt_nodes: Vec<auto_val::Node>,
        }
        let mut parsed_overlays: Vec<ParsedOverlay> = Vec::with_capacity(overlays.len());
        let mut seen_overlay_names: HashSet<String> = HashSet::new();
        for (idx, ov_doc) in overlays.iter().enumerate() {
            let fallback_path = format!("<overlay[{idx}]>");
            let AtomDoc::Node(ov_root) = ov_doc else {
                self.err(
                    &fallback_path,
                    "overlay document must be a `grammar(...)` node".into(),
                );
                continue;
            };
            if ov_root.name.as_str() != "grammar" {
                self.err(
                    &fallback_path,
                    format!("overlay root node must be `grammar`, found `{}`", ov_root.name),
                );
                continue;
            }
            let ov_name = pstr(ov_root, "name").unwrap_or_default();
            let ov_path = if ov_name.is_empty() {
                format!("{fallback_path}/grammar")
            } else {
                format!("{ov_name}/grammar")
            };
            if ov_name.is_empty() {
                self.err(&ov_path, "overlay missing `name`".into());
                continue;
            }
            if ov_name == name || !seen_overlay_names.insert(ov_name.clone()) {
                self.err(&ov_path, format!("duplicate overlay name `{ov_name}`"));
                continue;
            }
            let ov_rev = pint(ov_root, "revision").unwrap_or(1) as u64;
            let ov_extends = pstr(ov_root, "extends").unwrap_or_default();
            if ov_extends.is_empty() {
                self.err(&ov_path, format!("overlay `{ov_name}` missing `extends`"));
            } else if ov_extends != name {
                self.err(
                    &ov_path,
                    format!(
                        "overlay `{ov_name}` extends `{ov_extends}`, but base grammar is `{name}`"
                    ),
                );
            }
            let mut ov = ParsedOverlay {
                name: ov_name.clone(),
                revision: ov_rev,
                tokens_nodes: Vec::new(),
                contextual_nodes: Vec::new(),
                rules_nodes: Vec::new(),
                extend_nodes: Vec::new(),
                pratt_nodes: Vec::new(),
            };
            for (_k, kid) in ov_root.kids_iter() {
                let node = match kid {
                    auto_val::Kid::Node(n) => n.as_ref(),
                    auto_val::Kid::Lazy(_) => continue,
                };
                match node.name.as_str() {
                    "tokens" => ov.tokens_nodes.push(node.clone()),
                    "contextual" => ov.contextual_nodes.push(node.clone()),
                    "rules" => ov.rules_nodes.push(node.clone()),
                    "extend" => ov.extend_nodes.push(node.clone()),
                    "pratt" => ov.pratt_nodes.push(node.clone()),
                    other => self.err(
                        &ov_path,
                        format!("section `{other}` is not allowed in an overlay"),
                    ),
                }
            }
            parsed_overlays.push(ov);
        }

        let mut tokens_node = None;
        let mut rules_node = None;
        let mut pratt_nodes: Vec<(Option<String>, auto_val::Node)> = Vec::new();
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
                "pratt" => pratt_nodes.push((None, node.clone())),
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
        // Append overlay pratt tables, rejecting duplicates across base/overlays.
        let mut seen_pratt_names: HashSet<String> = HashSet::new();
        for (_, pn) in &pratt_nodes {
            if let Some(pname) = pos_name(pn) {
                seen_pratt_names.insert(pname);
            }
        }
        for ov in &parsed_overlays {
            for pn in &ov.pratt_nodes {
                if let Some(pname) = pos_name(pn) {
                    if !seen_pratt_names.insert(pname.clone()) {
                        self.err(
                            &format!("{}/pratt.{pname}", ov.name),
                            format!("duplicate pratt table `{pname}`"),
                        );
                    }
                }
                pratt_nodes.push((Some(ov.name.clone()), pn.clone()));
            }
        }

        // ---- tokens ----
        let mut token_names: Vec<String> = Vec::new();
        let mut scan_rules: Vec<ScanRule> = Vec::new();
        let mut literal_of: Vec<Option<String>> = Vec::new();
        let mut collect_tokens_from =
            |ctx: &mut Ctx, tn: &auto_val::Node, origin: Option<&str>| {
                let is_overlay = origin.is_some();
                let prefix = origin.map(|o| format!("{o}/")).unwrap_or_default();
                for (_k, kid) in tn.kids_iter() {
                    let auto_val::Kid::Node(t) = kid else {
                        continue;
                    };
                    let t = t.as_ref();
                    let tname = t.name.to_string();
                    let tpath = format!("{prefix}tokens.{tname}");
                    if !ctx.gate_allows(t, &tpath) {
                        continue;
                    }
                    let id = token_names.len() as u32;
                    if token_names.contains(&tname) {
                        ctx.err(&tpath, format!("duplicate token `{tname}`"));
                    }
                    if let Some(syn) = pstr(t, "synthetic") {
                        if !matches!(syn.as_str(), "indent" | "dedent") {
                            ctx.err(
                                &tpath,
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
                            ctx.err(&tpath, "empty literal".into());
                        } else if is_overlay
                            && literal_of.iter().any(|l| l.as_deref() == Some(lit.as_str()))
                        {
                            ctx.err(&tpath, format!("duplicate token literal `{lit}`"));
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
                            ctx.err(
                                &tpath,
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
                            ctx.err(
                                &tpath,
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
                                ctx.err(
                                    &tpath,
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
                        ctx.err(
                            &tpath,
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
            };
        if let Some(tn) = &tokens_node {
            collect_tokens_from(self, tn, None);
        }
        for ov in &parsed_overlays {
            for tn in &ov.tokens_nodes {
                collect_tokens_from(self, tn, Some(&ov.name));
            }
        }
        if token_names.is_empty() {
            self.err("tokens", "no tokens declared".into());
        }

        // ---- contextual（PLAN-979 T-H0-I + PLAN-011 overlay merging）----
        struct RawCtx {
            name: String,
            spelling: String,
            token: Option<u32>,
            role: String,
            enabled: bool,
            origin: Option<String>,
        }
        let mut raw_ctx: Vec<RawCtx> = Vec::new();
        let mut collect_ctx_from =
            |ctx: &mut Ctx, node: &auto_val::Node, origin: Option<&str>| {
                let prefix = origin.map(|o| format!("{o}/")).unwrap_or_default();
                let sec_path = format!("{prefix}contextual");
                let version = pint(node, "version").unwrap_or(1) as u64;
                if version != 1 {
                    ctx.err(
                        &sec_path,
                        format!("unsupported contextual schema version {version}"),
                    );
                }
                for (_k2, kid2) in node.kids_iter() {
                    let e = match kid2 {
                        auto_val::Kid::Node(n) => n.as_ref(),
                        auto_val::Kid::Lazy(_) => continue,
                    };
                    if e.name.as_str() != "name" {
                        ctx.err(&sec_path, format!("unknown node `{}`", e.name));
                        continue;
                    }
                    let cname = pos_name(e).unwrap_or_default();
                    let path = format!("{prefix}contextual.{cname}");
                    if cname.is_empty() {
                        ctx.err(&path, "contextual name requires `name(<id>)`".into());
                        continue;
                    }
                    if raw_ctx.iter().any(|x| x.name == cname) {
                        ctx.err(&path, format!("duplicate contextual name `{cname}`"));
                    }
                    let spelling = pstr(e, "spelling").unwrap_or_default();
                    if spelling.is_empty() {
                        ctx.err(&path, "missing `spelling`".into());
                    }
                    let token_name = pstr(e, "token").unwrap_or_default();
                    let token = token_names
                        .iter()
                        .position(|t| *t == token_name)
                        .map(|i| i as u32);
                    if token.is_none() {
                        ctx.err(&path, format!("unknown `token` `{token_name}`"));
                    }
                    let role = pstr(e, "role").unwrap_or_default();
                    if role.is_empty() {
                        ctx.err(&path, "missing `role`".into());
                    }
                    let enabled = ctx.gate_allows(e, &path);
                    raw_ctx.push(RawCtx {
                        name: cname,
                        spelling,
                        token,
                        role,
                        enabled,
                        origin: origin.map(str::to_string),
                    });
                }
            };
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
            collect_ctx_from(self, node, None);
        }
        for ov in &parsed_overlays {
            for node in &ov.contextual_nodes {
                collect_ctx_from(self, node, Some(&ov.name));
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
                    let prefix = r.origin.as_deref().map(|o| format!("{o}/")).unwrap_or_default();
                    self.err(
                        &format!("{prefix}contextual.{}", r.name),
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

        // ---- rules（两遍：名字先行，允许前向引用 + PLAN-011 slot/extend 合并）----
        struct RawRule {
            name: String,
            recover: bool,
            reuse: bool,
            slot: bool,
            origin: Option<String>,
            node: auto_val::Node,
            enabled: bool,
        }
        struct SlotMount {
            overlay: String,
            target_rule: String,
            diag_path: String,
        }
        let mut raw_rules: Vec<RawRule> = Vec::new();
        let mut base_slots: HashSet<String> = HashSet::new();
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
                let is_slot = pbool(r, "slot").unwrap_or(false);
                let enabled = self.gate_allows(r, &format!("rules.{rname}"));
                if is_slot && enabled {
                    base_slots.insert(rname.clone());
                }
                raw_rules.push(RawRule {
                    name: rname,
                    recover: pbool(r, "recover").unwrap_or(false),
                    reuse: pbool(r, "reuse").unwrap_or(false),
                    slot: is_slot,
                    origin: None,
                    node: r.clone(),
                    enabled,
                });
            }
        }

        let mut slot_mounts: HashMap<String, Vec<SlotMount>> = HashMap::new();
        for ov in &parsed_overlays {
            for rn in &ov.rules_nodes {
                for (_k, kid) in rn.kids_iter() {
                    let auto_val::Kid::Node(r) = kid else {
                        continue;
                    };
                    let r = r.as_ref();
                    let rname = r.name.to_string();
                    let rpath = format!("{}/rules.{rname}", ov.name);
                    if raw_rules.iter().any(|x| x.name == rname) {
                        self.err(&rpath, format!("duplicate rule `{rname}`"));
                    }
                    if pbool(r, "slot").unwrap_or(false) {
                        self.err(
                            &rpath,
                            "nested slot declaration in overlay is not supported".into(),
                        );
                    }
                    let enabled = self.gate_allows(r, &rpath);
                    raw_rules.push(RawRule {
                        name: rname,
                        recover: pbool(r, "recover").unwrap_or(false),
                        reuse: pbool(r, "reuse").unwrap_or(false),
                        slot: false,
                        origin: Some(ov.name.clone()),
                        node: r.clone(),
                        enabled,
                    });
                }
            }
            for ext in &ov.extend_nodes {
                let slot_name = pstr(ext, "slot").unwrap_or_default();
                let ext_path = format!("{}/extend.{slot_name}", ov.name);
                if slot_name.is_empty() {
                    self.err(
                        &format!("{}/extend", ov.name),
                        "extend requires `slot: \"<slot-name>\"`".into(),
                    );
                    continue;
                }
                if !base_slots.contains(&slot_name) {
                    self.err(
                        &ext_path,
                        format!("unknown or non-slot target `{slot_name}`"),
                    );
                    continue;
                }
                let mut entry_count = 0usize;
                for (_k, kid) in ext.kids_iter() {
                    let auto_val::Kid::Node(entry) = kid else {
                        continue;
                    };
                    let entry = entry.as_ref();
                    entry_count += 1;
                    let (target_rule, diag_path) = if entry.name.as_str() == "ref" {
                        let target = pstr(entry, "of")
                            .or_else(|| pos_name(entry))
                            .unwrap_or_default();
                        let dp = format!("{ext_path}.{target}");
                        if target.is_empty() {
                            self.err(&ext_path, "extend `ref` requires `of: \"<rule>\"`".into());
                            continue;
                        }
                        (target, dp)
                    } else {
                        let rname = entry.name.to_string();
                        let dp = format!("{ext_path}.{rname}");
                        if raw_rules.iter().any(|x| x.name == rname) {
                            self.err(&dp, format!("duplicate rule `{rname}`"));
                        }
                        if pbool(entry, "slot").unwrap_or(false) {
                            self.err(
                                &dp,
                                "nested slot declaration in overlay is not supported".into(),
                            );
                        }
                        let enabled = self.gate_allows(entry, &dp);
                        raw_rules.push(RawRule {
                            name: rname.clone(),
                            recover: pbool(entry, "recover").unwrap_or(false),
                            reuse: pbool(entry, "reuse").unwrap_or(false),
                            slot: false,
                            origin: Some(ov.name.clone()),
                            node: entry.clone(),
                            enabled,
                        });
                        (rname, dp)
                    };
                    let mounts = slot_mounts.entry(slot_name.clone()).or_default();
                    if mounts.iter().any(|m| m.target_rule == target_rule) {
                        self.err(
                            &diag_path,
                            format!(
                                "duplicate rule `{target_rule}` mounted into slot `{slot_name}`"
                            ),
                        );
                        continue;
                    }
                    mounts.push(SlotMount {
                        overlay: ov.name.clone(),
                        target_rule,
                        diag_path,
                    });
                }
                if entry_count == 0 {
                    self.err(&ext_path, "extend block has no entries".into());
                }
            }
        }

        // Unmounted empty base slots: disable them and prune enclosing `alt` branches
        // so they never produce an empty Alt (which would become nullable!).
        let mut unmounted_empty_slots: HashSet<String> = HashSet::new();
        for r in &mut raw_rules {
            if r.slot
                && r.enabled
                && r.node.kids_iter().next().is_none()
                && slot_mounts.get(&r.name).is_none_or(|m| m.is_empty())
            {
                r.enabled = false;
                unmounted_empty_slots.insert(r.name.clone());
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

        // pratt 表门控：被裁表不进入编译产物；存活表按启用序**压缩重映射**
        // （Atom::Pratt 索引 = 压缩后下标，与规则表同一纪律）。
        let mut pratt_enabled: Vec<bool> = Vec::new();
        for (origin, pn) in &pratt_nodes {
            let prefix = origin.as_deref().map(|o| format!("{o}/")).unwrap_or_default();
            let path = format!("{prefix}pratt.{}", pn.name);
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
                .position(|(_, p)| pos_name(p).as_deref() == Some(n))
                .and_then(|i| pratt_compact[i])
        };

        // PLAN-1436 (D-1435-01a): recursive step parser with multi-child wrapper desugaring.
        let base_rule_count = compact_of.iter().filter(|c| c.is_some()).count() as u32;
        let mut used_rule_names: HashSet<String> = full_rule_names.iter().cloned().collect();
        let mut synthetic_rules: Vec<RuleSpec> = Vec::new();
        let mut synthetic_expects: Vec<Option<String>> = Vec::new();
        let mut synthetic_origins: Vec<Option<String>> = Vec::new();

        struct StepEnv<'a> {
            tok_of_literal: &'a dyn Fn(&str) -> Option<u32>,
            tok_of_name: &'a dyn Fn(&str) -> Option<u32>,
            rule_of_full: &'a dyn Fn(&str) -> Option<u32>,
            pratt_of_name: &'a dyn Fn(&str) -> Option<u32>,
            ctx_of_name: &'a dyn Fn(&str) -> Option<u32>,
            ctx_trimmed: &'a dyn Fn(&str) -> bool,
            compact_of: &'a [Option<u32>],
            full_rule_names: &'a [String],
            unmounted_empty_slots: &'a HashSet<String>,
            base_rule_count: u32,
        }

        #[allow(clippy::too_many_arguments)]
        fn parse_steps_node(
            ctx: &mut Ctx,
            env: &StepEnv<'_>,
            field_names: &mut Vec<String>,
            used_rule_names: &mut HashSet<String>,
            synthetic_rules: &mut Vec<RuleSpec>,
            synthetic_expects: &mut Vec<Option<String>>,
            synthetic_origins: &mut Vec<Option<String>>,
            node: &auto_val::Node,
            rule_path: &str,
            parent_rule_name: &str,
            parent_origin: &Option<String>,
        ) -> Vec<Step> {
            fn intern_field(field_names: &mut Vec<String>, n: &str) -> u32 {
                match field_names.iter().position(|f| f == n) {
                    Some(i) => i as u32,
                    None => {
                        field_names.push(n.to_string());
                        (field_names.len() - 1) as u32
                    }
                }
            }
            let remap_rule = |ctx: &mut Ctx, full: u32, rule_path: &str| -> u32 {
                match env.compact_of[full as usize] {
                    Some(c) => c,
                    None => {
                        let target_name = &env.full_rule_names[full as usize];
                        if env.unmounted_empty_slots.contains(target_name) {
                            ctx.err(
                                rule_path,
                                format!("rule references empty unmounted slot `{target_name}`"),
                            );
                        } else {
                            ctx.err(
                                rule_path,
                                format!(
                                    "step references rule `{target_name}` which is trimmed for this profile"
                                ),
                            );
                        }
                        0
                    }
                }
            };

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
                // `list(...)`/`list-nl(...)`/`many(...)`/`opt(...)` 包装：
                // 单启用子步保留原快路径（零合成规则、canonical 字节不变）；
                // 多启用子步脱糖为确定性匿名顺序规则（PLAN-1436 / D-1435-01a）。
                let (wrapper, inner): (Option<&str>, Option<&auto_val::Node>) = match sname.as_str()
                {
                    "list" | "list-nl" | "many" | "opt" => {
                        let mut raw_kids = Vec::new();
                        let mut enabled_kids = Vec::new();
                        for (_k2, kid2) in s.kids_iter() {
                            if let auto_val::Kid::Node(sub) = kid2 {
                                let sub_ref = sub.as_ref();
                                raw_kids.push(sub_ref);
                                if ctx.gate_allows(sub_ref, rule_path) {
                                    enabled_kids.push(sub_ref);
                                }
                            }
                        }
                        if raw_kids.is_empty() {
                            ctx.err(
                                rule_path,
                                format!("wrapper `{sname}` requires at least one child step"),
                            );
                            continue;
                        }
                        if enabled_kids.is_empty() {
                            continue;
                        }
                        if enabled_kids.len() >= 2 {
                            let inner_steps = parse_steps_node(
                                ctx,
                                env,
                                field_names,
                                used_rule_names,
                                synthetic_rules,
                                synthetic_expects,
                                synthetic_origins,
                                s,
                                rule_path,
                                parent_rule_name,
                                parent_origin,
                            );
                            if pbool(s, "adjacent").unwrap_or(false) {
                                ctx.err(
                                    rule_path,
                                    "adjacent requires a single token step".into(),
                                );
                            }
                            let repeat = match sname.as_str() {
                                "list" => Repeat::ListPlain,
                                "list-nl" => Repeat::ListNewline,
                                "many" => Repeat::ZeroOrMore,
                                _ => Repeat::Optional,
                            };
                            let mut idx = synthetic_rules.len();
                            let synth_name = loop {
                                let cand = format!("__group_{parent_rule_name}_{idx}");
                                if used_rule_names.insert(cand.clone()) {
                                    break cand;
                                }
                                idx += 1;
                            };
                            let synth_id = env.base_rule_count + synthetic_rules.len() as u32;
                            synthetic_rules.push(RuleSpec {
                                name: synth_name,
                                alts: vec![Alt { steps: inner_steps }],
                                recover: false,
                                reuse: false,
                            });
                            synthetic_expects.push(None);
                            synthetic_origins.push(parent_origin.clone());
                            let field = pstr(s, "field").map(|f| intern_field(field_names, &f));
                            let same_line = pbool(s, "same-line").unwrap_or(false);
                            let cut = pbool(s, "cut").unwrap_or(false);
                            steps.push(Step {
                                atom: Atom::Rule(synth_id),
                                field,
                                repeat,
                                same_line,
                                cut,
                            });
                            continue;
                        }
                        (Some(sname.as_str()), Some(enabled_kids[0]))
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
                let field = pstr(src_props, "field").map(|f| intern_field(field_names, &f));
                let same_line = pbool(src_props, "same-line").unwrap_or(false);
                let cut = pbool(src_props, "cut").unwrap_or(false);
                let atom = match sname2.as_str() {
                    "lit" => {
                        let litv = pstr(src_props, "of").unwrap_or_default();
                        match (env.tok_of_literal)(&litv) {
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
                        match (env.tok_of_name)(&tn) {
                            Some(t) => Atom::Tok(t),
                            None => {
                                ctx.err(rule_path, format!("tok `{tn}` unknown"));
                                Atom::Tok(0)
                            }
                        }
                    }
                    "ref" => {
                        let rn = pstr(src_props, "of").unwrap_or_default();
                        match (env.rule_of_full)(&rn) {
                            Some(r) => Atom::Rule(remap_rule(ctx, r, rule_path)),
                            None => {
                                ctx.err(rule_path, format!("ref `{rn}` unknown"));
                                Atom::Rule(0)
                            }
                        }
                    }
                    "pratt" => {
                        let pn = pstr(src_props, "of").unwrap_or_default();
                        match (env.pratt_of_name)(&pn) {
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
                        match (env.ctx_of_name)(&cn) {
                            Some(i) => Atom::CtxName(i),
                            None => {
                                if (env.ctx_trimmed)(&cn) {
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
                        if let Some(r) = (env.rule_of_full)(other) {
                            Atom::Rule(remap_rule(ctx, r, rule_path))
                        } else if let Some(t) = (env.tok_of_name)(other) {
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
        }

        let step_env = StepEnv {
            tok_of_literal: &tok_of_literal,
            tok_of_name: &tok_of_name,
            rule_of_full: &rule_of_full,
            pratt_of_name: &pratt_of_name,
            ctx_of_name: &ctx_of_name,
            ctx_trimmed: &ctx_trimmed,
            compact_of: &compact_of,
            full_rule_names: &full_rule_names,
            unmounted_empty_slots: &unmounted_empty_slots,
            base_rule_count,
        };

        let mut rules: Vec<RuleSpec> = Vec::new();
        let mut rule_origins: Vec<Option<String>> = Vec::new();
        // PLAN-979：规则诊断标签（构造级诊断数据，与 rules 平行）。
        let mut rule_expects: Vec<Option<String>> = Vec::new();
        for r in &raw_rules {
            if !r.enabled {
                continue;
            }
            let rname = &r.name;
            let prefix = r.origin.as_deref().map(|o| format!("{o}/")).unwrap_or_default();
            let path = format!("{prefix}rules.{rname}");
            let mut alts: Vec<Alt> = Vec::new();
            let has_children = r.node.kids_iter().next().is_some();
            let has_alt_children = r
                .node
                .kids_iter()
                .any(|(_k, kid)| matches!(kid, auto_val::Kid::Node(n) if n.name.as_str() == "alt"));
            if let Some(name) = pstr(&r.node, "tokens-like") {
                if has_children {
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
                let mut pruned_slot: Option<String> = None;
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
                    if let Some(slot_ref) = alt_references_unmounted_slot(a, &unmounted_empty_slots)
                    {
                        pruned_slot = Some(slot_ref);
                        continue;
                    }
                    alts.push(Alt {
                        steps: parse_steps_node(
                            self,
                            &step_env,
                            &mut field_names,
                            &mut used_rule_names,
                            &mut synthetic_rules,
                            &mut synthetic_expects,
                            &mut synthetic_origins,
                            a,
                            &path,
                            rname,
                            &r.origin,
                        ),
                    });
                }
                if alts.is_empty() && slot_mounts.get(rname).is_none_or(|m| m.is_empty()) {
                    if let Some(slot_ref) = pruned_slot {
                        self.err(
                            &path,
                            format!("rule `{rname}` has no alternatives (slot `{slot_ref}` is empty)"),
                        );
                    }
                }
            } else if has_children {
                alts.push(Alt {
                    steps: parse_steps_node(
                        self,
                        &step_env,
                        &mut field_names,
                        &mut used_rule_names,
                        &mut synthetic_rules,
                        &mut synthetic_expects,
                        &mut synthetic_origins,
                        &r.node,
                        &path,
                        rname,
                        &r.origin,
                    ),
                });
            } else if !r.slot {
                alts.push(Alt {
                    steps: parse_steps_node(
                        self,
                        &step_env,
                        &mut field_names,
                        &mut used_rule_names,
                        &mut synthetic_rules,
                        &mut synthetic_expects,
                        &mut synthetic_origins,
                        &r.node,
                        &path,
                        rname,
                        &r.origin,
                    ),
                });
            }
            // Append mounted overlay rules for base slot declarations in deterministic order.
            if r.slot {
                if let Some(mounts) = slot_mounts.get(rname) {
                    for m in mounts {
                        match rule_of_full(&m.target_rule) {
                            Some(full_id) => {
                                if let Some(compact_id) = compact_of[full_id as usize] {
                                    alts.push(Alt {
                                        steps: vec![Step {
                                            atom: Atom::Rule(compact_id),
                                            field: None,
                                            repeat: Repeat::Once,
                                            same_line: false,
                                            cut: false,
                                        }],
                                    });
                                } else {
                                    self.err(
                                        &m.diag_path,
                                        format!(
                                            "mounted rule `{}` is disabled or trimmed",
                                            m.target_rule
                                        ),
                                    );
                                }
                            }
                            None => {
                                self.err(
                                    &m.diag_path,
                                    format!(
                                        "mounted rule `{}` not found",
                                        m.target_rule
                                    ),
                                );
                            }
                        }
                    }
                }
            }
            if alts.is_empty() {
                self.err(&path, format!("rule `{rname}` has no alternatives"));
            }
            rule_expects.push(pstr(&r.node, "expect"));
            rule_origins.push(r.origin.clone());
            rules.push(RuleSpec {
                name: rname.clone(),
                alts,
                recover: r.recover,
                reuse: r.reuse,
            });
        }
        debug_assert_eq!(rules.len() as u32, base_rule_count);
        rules.extend(synthetic_rules);
        rule_expects.extend(synthetic_expects);
        rule_origins.extend(synthetic_origins);
        let rule_of =
            |n: &str| -> Option<u32> { rules.iter().position(|r| r.name == n).map(|i| i as u32) };

        // PLAN-011: Same-slot leading-atom conflict check across mounted rules.
        for (slot_name, mounts) in &slot_mounts {
            if mounts.len() < 2 {
                continue;
            }
            let mut seen_heads: Vec<(String, String, SlotHead)> = Vec::new();
            for m in mounts {
                let Some(ri) = rule_of(&m.target_rule) else {
                    continue;
                };
                let mut heads = Vec::new();
                collect_leading_heads(
                    ri as usize,
                    &rules,
                    &ctx_names,
                    &mut HashSet::new(),
                    0,
                    &mut heads,
                );
                for h in heads {
                    if let Some((prev_ov, prev_rule, prev_h)) = seen_heads
                        .iter()
                        .find(|(_, _, ph)| heads_collide(ph, &h))
                    {
                        if prev_ov != &m.overlay || prev_rule != &m.target_rule {
                            self.err(
                                &m.diag_path,
                                format!(
                                    "same-slot conflict in `{slot_name}`: `{}` collides with `{prev_rule}` on leading {}",
                                    m.target_rule,
                                    fmt_slot_head(&h, &token_names, prev_h),
                                ),
                            );
                        }
                    }
                    seen_heads.push((m.overlay.clone(), m.target_rule.clone(), h));
                }
            }
        }

        // ---- pratt 表体 ----
        let mut pratt: Vec<PrattSpec> = Vec::new();
        for (pi, (origin, pn)) in pratt_nodes.iter().enumerate() {
            if !pratt_enabled[pi] {
                continue;
            }
            let prefix = origin.as_deref().map(|o| format!("{o}/")).unwrap_or_default();
            let path = format!("{prefix}pratt.{}", pn.name);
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

        self.check_grammar(&rules, &rule_origins)?;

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

        let base_prog_name = match &self.profile {
            Some(p) => format!("{name}/{p}"),
            None => name,
        };
        let (prog_name, prog_revision) = if parsed_overlays.is_empty() {
            (base_prog_name, revision)
        } else {
            let mut combined = base_prog_name;
            let mut rev_parts: Vec<Vec<u8>> = Vec::with_capacity(1 + parsed_overlays.len() * 2);
            rev_parts.push(revision.to_le_bytes().to_vec());
            for ov in &parsed_overlays {
                combined.push('+');
                combined.push_str(&ov.name);
                rev_parts.push(ov.name.as_bytes().to_vec());
                rev_parts.push(ov.revision.to_le_bytes().to_vec());
            }
            let part_refs: Vec<&[u8]> = rev_parts.iter().map(Vec::as_slice).collect();
            let digest_hex = identity::domain_hash("overlay-rev", &part_refs);
            let combined_rev = u64::from_str_radix(&digest_hex[..16], 16).unwrap_or(revision);
            (combined, combined_rev)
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
            revision: prog_revision,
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
    fn check_grammar(
        &mut self,
        rules: &[RuleSpec],
        rule_origins: &[Option<String>],
    ) -> Result<(), Vec<CompileDiag>> {
        let n = rules.len();
        if n == 0 {
            self.err("rules", "no rules".into());
            return Err(self.diags.clone());
        }
        let rule_path = |ri: usize| -> String {
            let prefix = rule_origins
                .get(ri)
                .and_then(Option::as_deref)
                .map(|o| format!("{o}/"))
                .unwrap_or_default();
            format!("{prefix}rules.{}", rules[ri].name)
        };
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
        for (ri, r) in rules.iter().enumerate() {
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
                            &rule_path(ri),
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
            rule_origins: &[Option<String>],
            nullable: &[bool],
            state: &mut [u8],
            diags: &mut Vec<CompileDiag>,
            path: &mut Vec<usize>,
        ) {
            if state[ri] == 1 {
                let cycle: Vec<String> = path.iter().map(|&i| rules[i].name.clone()).collect();
                let prefix = rule_origins
                    .get(ri)
                    .and_then(Option::as_deref)
                    .map(|o| format!("{o}/"))
                    .unwrap_or_default();
                diags.push(CompileDiag {
                    message: format!("left recursion detected: {}", cycle.join(" -> ")),
                    path: format!("{prefix}rules.{}", rules[ri].name),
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
                        dfs(sub as usize, rules, rule_origins, nullable, state, diags, path);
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
            dfs(
                i,
                rules,
                rule_origins,
                &nullable,
                &mut state,
                &mut self.diags,
                &mut path,
            );
        }
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
enum SlotHead {
    Tok(u32),
    Ctx(u32, String),
    Pratt(u32),
}

fn heads_collide(a: &SlotHead, b: &SlotHead) -> bool {
    match (a, b) {
        (SlotHead::Tok(t1), SlotHead::Tok(t2)) => t1 == t2,
        (SlotHead::Ctx(t1, s1), SlotHead::Ctx(t2, s2)) => t1 == t2 && s1 == s2,
        (SlotHead::Tok(t1), SlotHead::Ctx(t2, _))
        | (SlotHead::Ctx(t1, _), SlotHead::Tok(t2)) => t1 == t2,
        (SlotHead::Pratt(p1), SlotHead::Pratt(p2)) => p1 == p2,
        _ => false,
    }
}

fn fmt_slot_head(h: &SlotHead, token_names: &[String], other: &SlotHead) -> String {
    let tok_name = |t: u32| {
        token_names
            .get(t as usize)
            .map(String::as_str)
            .unwrap_or("?")
    };
    match (h, other) {
        (SlotHead::Ctx(t, s), _) => {
            format!("contextual `{}` (`{s}`)", tok_name(*t))
        }
        (SlotHead::Tok(t), _) => format!("token `{}`", tok_name(*t)),
        (SlotHead::Pratt(p), _) => format!("pratt #{p}"),
    }
}

fn collect_leading_heads(
    ri: usize,
    rules: &[RuleSpec],
    ctx_names: &[CtxNameSpec],
    visiting: &mut HashSet<usize>,
    depth: usize,
    out: &mut Vec<SlotHead>,
) {
    if depth > 8 || !visiting.insert(ri) {
        return;
    }
    if let Some(rule) = rules.get(ri) {
        for alt in &rule.alts {
            if let Some(first) = alt.steps.first() {
                match first.atom {
                    Atom::Tok(t) | Atom::TokAdjacent(t) => {
                        let h = SlotHead::Tok(t);
                        if !out.contains(&h) {
                            out.push(h);
                        }
                    }
                    Atom::CtxName(c) => {
                        if let Some(spec) = ctx_names.get(c as usize) {
                            let h = SlotHead::Ctx(spec.token, spec.spelling.clone());
                            if !out.contains(&h) {
                                out.push(h);
                            }
                        }
                    }
                    Atom::Pratt(p) => {
                        let h = SlotHead::Pratt(p);
                        if !out.contains(&h) {
                            out.push(h);
                        }
                    }
                    Atom::Rule(sub) => {
                        collect_leading_heads(
                            sub as usize,
                            rules,
                            ctx_names,
                            visiting,
                            depth + 1,
                            out,
                        );
                    }
                }
            }
        }
    }
    visiting.remove(&ri);
}

fn alt_references_unmounted_slot(
    node: &auto_val::Node,
    unmounted: &HashSet<String>,
) -> Option<String> {
    if unmounted.is_empty() {
        return None;
    }
    for (_k, kid) in node.kids_iter() {
        let auto_val::Kid::Node(s) = kid else {
            continue;
        };
        let s = s.as_ref();
        let target = match s.name.as_str() {
            "list" | "list-nl" | "many" | "opt" => {
                let mut inner_node = None;
                for (_k2, kid2) in s.kids_iter() {
                    if let auto_val::Kid::Node(sub) = kid2 {
                        inner_node = Some(sub.as_ref());
                    }
                }
                inner_node.unwrap_or(s)
            }
            _ => s,
        };
        let name = if target.name.as_str() == "ref" {
            pstr(target, "of").unwrap_or_default()
        } else {
            target.name.to_string()
        };
        if unmounted.contains(&name) {
            return Some(name);
        }
    }
    None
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

#[cfg(test)]
mod tests {
    use super::*;
    use ace_syntax_runtime::lexer::CompiledScanner;
    use ace_syntax_runtime::parse::parse_snapshot;
    use ace_syntax_runtime::program::Budget;
    use ace_syntax_runtime::snapshot::{PageStore, Snapshot};
    use std::rc::Rc;

    #[test]
    fn d1435_01_multi_child_opt_and_many_desugar_and_nest() {
        let grammar_src = r#"grammar(name: "d1435_01", revision: 1, newline: false) {
    tokens {
        ws(trivia: true) { charset: " \t\r\n" }
        kw-let { literal: "let" }
        kw-as { literal: "as" }
        eq { literal: "=" }
        semi { literal: ";" }
        comma { literal: "," }
        lparen { literal: "(" }
        rparen { literal: ")" }
        ident { charset: "a-zA-Z_", cont: "a-zA-Z0-9_" }
    }
    rules {
        program { list { ref(of: "stmt") } }
        stmt {
            alt {
                tok(of: "kw-let")
                tok(of: "ident", field: "name")
                opt {
                    tok(of: "kw-as")
                    tok(of: "ident")
                }
                opt {
                    tok(of: "lparen")
                    many {
                        tok(of: "ident")
                        tok(of: "comma")
                    }
                    tok(of: "rparen")
                }
                tok(of: "eq")
                tok(of: "ident")
                many {
                    tok(of: "comma")
                    tok(of: "ident")
                }
                opt { tok(of: "semi") }
            }
        }
    }
}"#;
        let prog = compile(grammar_src).expect("multi-child opt/many compiles");
        let synth: Vec<&str> = prog
            .rules
            .iter()
            .filter(|r| r.name.starts_with("__group_"))
            .map(|r| r.name.as_str())
            .collect();
        assert_eq!(synth.len(), 4, "expected 4 synthetic group rules: {synth:?}");
        let cs = CompiledScanner::compile(&prog).unwrap();
        let store = Rc::new(PageStore::new());

        for src in [
            "let a as T (x, y,) = v, w, z;",
            "let b = v;",
            "let c as U = v, w",
            "let d (k,) = v;",
        ] {
            let snap = Snapshot::from_text(&store, src);
            let out = parse_snapshot(&prog, &cs, &snap, &Budget::default()).unwrap();
            assert!(out.tree.diags.is_empty(), "src={src:?} diags={:?}", out.tree.diags);
            assert_eq!(out.tree.decls.len(), 1, "src={src:?}");
            out.tree.assert_lossless(&snap).unwrap();
        }

        // Partial prefix inside opt { kw-as ident } must backtrack cleanly.
        let bad = Snapshot::from_text(&store, "let x as = y;");
        let bad_out = parse_snapshot(&prog, &cs, &bad, &Budget::default()).unwrap();
        assert!(!bad_out.tree.diags.is_empty());
        bad_out.tree.assert_lossless(&bad).unwrap();

        // Single-child opt { semi } must emit ZERO synthetic rules.
        let single_src = r#"grammar(name: "single_opt", revision: 1, newline: false) {
    tokens {
        ws(trivia: true) { charset: " \t\r\n" }
        semi { literal: ";" }
        ident { charset: "a-zA-Z_", cont: "a-zA-Z0-9_" }
    }
    rules {
        program { list { ref(of: "stmt") } }
        stmt {
            tok(of: "ident")
            opt { tok(of: "semi") }
        }
    }
}"#;
        let single = compile(single_src).unwrap();
        assert!(
            single.rules.iter().all(|r| !r.name.starts_with("__group_")),
            "single-child opt must not emit synthetic rules"
        );

        // Empty opt {} must produce a compile error.
        let empty_src = r#"grammar(name: "empty_opt", revision: 1, newline: false) {
    tokens {
        ws(trivia: true) { charset: " \t\r\n" }
        ident { charset: "a-zA-Z_", cont: "a-zA-Z0-9_" }
    }
    rules {
        program { list { ref(of: "stmt") } }
        stmt {
            tok(of: "ident")
            opt {}
        }
    }
}"#;
        let empty_err = compile(empty_src).unwrap_err();
        assert!(
            empty_err
                .iter()
                .any(|d| d.message.contains("at least one child step")),
            "unexpected empty opt diags: {empty_err:?}"
        );

        // All-nullable multi-child many { opt { a } opt { b } } must be rejected.
        let null_many_src = r#"grammar(name: "null_many", revision: 1, newline: false) {
    tokens {
        ws(trivia: true) { charset: " \t\r\n" }
        kw-a { literal: "a" }
        kw-b { literal: "b" }
    }
    rules {
        program { list { ref(of: "stmt") } }
        stmt {
            many {
                opt { tok(of: "kw-a") }
                opt { tok(of: "kw-b") }
            }
        }
    }
}"#;
        let null_err = compile(null_many_src).unwrap_err();
        assert!(
            null_err
                .iter()
                .any(|d| d.message.contains("zero-progress loop")),
            "unexpected null many diags: {null_err:?}"
        );
    }
}
