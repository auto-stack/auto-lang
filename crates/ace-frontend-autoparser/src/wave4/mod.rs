//! Wave 4 AOT-aligned domain overlay dispatch & structural glue (PLAN-018 T-04).
//!
//! Covers `config-document` (`auto-config.at`), `age-h0` (`auto-age.at`), and
//! `age-component`/`age-package` (`auto-ui-component.at`) top-level & line
//! dispatch with zero `auto-parser-*` and zero `ace-core` dependencies.

use ace_source_ast::diag::{Diagnostic, Span, Stage};
use ace_syntax_runtime::cst::{CstTree, FLAG_TRIVIA};
use ace_syntax_runtime::program::{GrammarProgram, RULE_KIND_BASE};
use ace_syntax_runtime::snapshot::Snapshot;

fn rk_opt(p: &GrammarProgram, name: &str) -> Option<u32> {
    p.rules
        .iter()
        .position(|r| r.name == name)
        .map(|i| RULE_KIND_BASE + i as u32)
}

/// Pre-resolved rule kinds for Wave 4 domain overlay dispatch.
#[derive(Clone, Debug)]
pub struct Wave4Kinds {
    pub item: u32,
    // config-document overlay (`auto-config.at`)
    pub cfg_document_slot: Option<u32>,
    pub cfg_document_item: Option<u32>,
    pub cfg_line: Option<u32>,
    pub cfg_pair: Option<u32>,
    pub cfg_node: Option<u32>,
    pub cfg_var: Option<u32>,
    pub cfg_if: Option<u32>,
    pub cfg_for: Option<u32>,
    pub cfg_json_document: Option<u32>,
    // AGE H0 & UI component/store overlays (`auto-age.at` / `auto-ui-component.at`)
    pub age_node_item: Option<u32>,
    pub age_node_c_item: Option<u32>,
    pub age_pub_node_item: Option<u32>,
    pub age_store_item: Option<u32>,
    pub age_design_member: Option<u32>,
    pub style_item: Option<u32>,
}

impl Wave4Kinds {
    pub fn from_program(p: &GrammarProgram) -> Self {
        Self {
            item: rk_opt(p, "item").unwrap_or(u32::MAX),
            cfg_document_slot: rk_opt(p, "cfg-document-slot"),
            cfg_document_item: rk_opt(p, "cfg-document-item"),
            cfg_line: rk_opt(p, "cfg-line"),
            cfg_pair: rk_opt(p, "cfg-pair"),
            cfg_node: rk_opt(p, "cfg-node"),
            cfg_var: rk_opt(p, "cfg-var"),
            cfg_if: rk_opt(p, "cfg-if"),
            cfg_for: rk_opt(p, "cfg-for"),
            cfg_json_document: rk_opt(p, "cfg-json-document"),
            age_node_item: rk_opt(p, "age-node-item"),
            age_node_c_item: rk_opt(p, "age-node-c-item"),
            age_pub_node_item: rk_opt(p, "age-pub-node-item"),
            age_store_item: rk_opt(p, "age-store-item"),
            age_design_member: rk_opt(p, "age-design-member"),
            style_item: rk_opt(p, "style-item"),
        }
    }
}

#[inline]
fn first_non_trivia_child(tree: &CstTree, node: u32) -> u32 {
    tree.children(node)
        .into_iter()
        .find(|&c| tree.node(c).flags & FLAG_TRIVIA == 0)
        .unwrap_or(node)
}

#[inline]
fn unwrap_top_item(k: &Wave4Kinds, tree: &CstTree, decl_node: u32) -> u32 {
    if tree.kind(decl_node) == k.item {
        first_non_trivia_child(tree, decl_node)
    } else {
        decl_node
    }
}

/// Unwrap `item` -> `cfg-document-slot` -> `cfg-document-item`.
pub fn unwrap_cfg_top_item(k: &Wave4Kinds, tree: &CstTree, decl_node: u32) -> Option<u32> {
    let want = k.cfg_document_item?;
    let mut node = unwrap_top_item(k, tree, decl_node);
    if k.cfg_document_slot == Some(tree.kind(node)) {
        node = first_non_trivia_child(tree, node);
    }
    if tree.kind(node) == want {
        Some(node)
    } else {
        None
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CfgLineKind {
    Pair,
    Node,
    Var,
    If,
    For,
    JsonDocument,
    Unknown,
}

pub fn classify_cfg_line(k: &Wave4Kinds, tree: &CstTree, line_node: u32) -> Option<(CfgLineKind, u32)> {
    for c in tree.children(line_node) {
        let kind = tree.kind(c);
        if Some(kind) == k.cfg_pair {
            return Some((CfgLineKind::Pair, c));
        }
        if Some(kind) == k.cfg_node {
            return Some((CfgLineKind::Node, c));
        }
        if Some(kind) == k.cfg_var {
            return Some((CfgLineKind::Var, c));
        }
        if Some(kind) == k.cfg_if {
            return Some((CfgLineKind::If, c));
        }
        if Some(kind) == k.cfg_for {
            return Some((CfgLineKind::For, c));
        }
        if Some(kind) == k.cfg_json_document {
            return Some((CfgLineKind::JsonDocument, c));
        }
    }
    None
}

/// Match `project_config_document` surfaced CST diagnostic selection.
pub fn extract_config_surfaced_diag(tree: &CstTree) -> Option<Diagnostic> {
    let surfaced = tree
        .diags
        .iter()
        .find(|d| d.end > d.start)
        .or_else(|| tree.diags.first())?;
    Some(Diagnostic::new(
        Stage::Text,
        "source.syntax",
        surfaced.message.clone(),
        Span {
            start: surfaced.start as usize,
            end: surfaced.end as usize,
        },
    ))
}

/// Match `project_config_document` empty-document diagnostic.
pub fn empty_config_document_diag(snap: &Snapshot) -> Diagnostic {
    Diagnostic::new(
        Stage::Text,
        "source.config-document/structure",
        "the document produced no document line (expected `key: value`, a node, or a var/if/for line)",
        Span {
            start: 0,
            end: snap.len() as usize,
        },
    )
}

pub fn collect_age_h0_top_nodes(k: &Wave4Kinds, tree: &CstTree) -> Vec<u32> {
    let Some(age_kind) = k.age_node_item else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for d in &tree.decls {
        let node = unwrap_top_item(k, tree, d.node);
        if tree.kind(node) == age_kind {
            out.push(node);
        }
    }
    out
}

pub fn collect_component_store_nodes(k: &Wave4Kinds, tree: &CstTree) -> Vec<u32> {
    let Some(store_kind) = k.age_store_item else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for d in &tree.decls {
        let node = unwrap_top_item(k, tree, d.node);
        if tree.kind(node) == store_kind {
            out.push(node);
        }
    }
    out
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ComponentTopItem {
    Store(u32),
    Design(u32),
    Node { node: u32, public: bool },
    Other,
}

pub fn classify_component_top_item(k: &Wave4Kinds, tree: &CstTree, decl_node: u32) -> ComponentTopItem {
    let Some(item_kind) = k.age_node_c_item else {
        return ComponentTopItem::Other;
    };
    let node = unwrap_top_item(k, tree, decl_node);
    let kind = tree.kind(node);
    if Some(kind) == k.age_store_item {
        return ComponentTopItem::Store(node);
    }
    if Some(kind) == k.age_design_member {
        return ComponentTopItem::Design(node);
    }
    let public = k.age_pub_node_item == Some(kind);
    if kind == item_kind || public {
        return ComponentTopItem::Node { node, public };
    }
    ComponentTopItem::Other
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GeneralDomainDeclKind {
    AgeStore,
    AgeNode { is_h0: bool },
    Other,
}

/// Replaces linear `p.rules.iter().position(...)` scans on the general declaration path.
pub fn classify_general_domain_decl(k: &Wave4Kinds, kind: u32) -> GeneralDomainDeclKind {
    if k.age_store_item == Some(kind) {
        return GeneralDomainDeclKind::AgeStore;
    }
    if k.age_node_item == Some(kind) {
        return GeneralDomainDeclKind::AgeNode { is_h0: true };
    }
    if k.age_node_c_item == Some(kind)
        || k.age_pub_node_item == Some(kind)
        || k.style_item == Some(kind)
    {
        return GeneralDomainDeclKind::AgeNode { is_h0: false };
    }
    GeneralDomainDeclKind::Other
}
