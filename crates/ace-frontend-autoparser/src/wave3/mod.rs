//! Wave 3 AOT-aligned structural first-diagnostic & Walker rules (PLAN-018 T-03).
//!
//! Zero `auto-parser-*` and zero `ace-core` dependencies; operates exclusively
//! on `ace-source-ast`, `ace-syntax-runtime`, and `crate::wave2::literals`.

pub mod kinds;
pub mod structural;
pub mod walker;

use std::cell::OnceCell;

use ace_source_ast::diag::Span;
use ace_source_ast::profile::SourceProfile;
use ace_syntax_runtime::cst::{CstTree, FLAG_ERROR, FLAG_TRIVIA};
use ace_syntax_runtime::program::GrammarProgram;
use ace_syntax_runtime::snapshot::Snapshot;

pub use kinds::Wave3Kinds;
pub use structural::structural_first_diag;

#[derive(Clone, Debug)]
pub(crate) struct LeafInfo {
    pub kind: u32,
    pub start: u64,
    pub end: u64,
    #[allow(dead_code)]
    pub error: bool,
}

pub(crate) fn collect_leaves(tree: &CstTree) -> Vec<LeafInfo> {
    let mut out = Vec::new();
    let mut stack = tree.children(tree.root);
    while let Some(n) = stack.pop() {
        let nd = tree.node(n);
        if nd.flags & FLAG_TRIVIA != 0 && nd.flags & FLAG_ERROR == 0 {
            continue;
        }
        if nd.child_count == 0 {
            let (s0, e0) = tree.abs_range(n);
            out.push(LeafInfo {
                kind: nd.kind,
                start: s0,
                end: e0,
                error: nd.flags & FLAG_ERROR != 0,
            });
            continue;
        }
        let kids: Vec<u32> = tree.children(n);
        for c in kids.into_iter().rev() {
            stack.push(c);
        }
    }
    out
}

/// Read-only CST view used by Wave 3 structural first-diagnostic & Walker projection.
pub struct Wave3Cx<'a> {
    pub p: &'a GrammarProgram,
    pub tree: &'a CstTree,
    pub snap: &'a Snapshot,
    pub k: &'a Wave3Kinds,
    pub profile: SourceProfile,
    pub age_face: bool,
    newlines: OnceCell<Vec<u64>>,
    lookahead: OnceCell<Vec<LeafInfo>>,
}

impl<'a> Wave3Cx<'a> {
    pub fn new(
        p: &'a GrammarProgram,
        tree: &'a CstTree,
        snap: &'a Snapshot,
        k: &'a Wave3Kinds,
        profile: SourceProfile,
        age_face: bool,
    ) -> Self {
        Self {
            p,
            tree,
            snap,
            k,
            profile,
            age_face,
            newlines: OnceCell::new(),
            lookahead: OnceCell::new(),
        }
    }

    #[inline]
    pub fn allows_expr_stmt(&self) -> bool {
        self.age_face || self.profile.is_entry_unit() || self.profile.is_collections()
    }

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
    pub fn spelling_by_range(&self, s: u64, e: u64) -> String {
        self.snap.read_str(s, e).unwrap_or_default()
    }

    pub fn leaf_after(&self, pos: u64) -> Option<(u32, String, Span)> {
        self.next_leaf(pos).map(|l| {
            (
                l.kind,
                self.spelling_by_range(l.start, l.end),
                Span {
                    start: l.start as usize,
                    end: l.end as usize,
                },
            )
        })
    }

    pub fn line_of_pos(&self, pos: u64) -> u32 {
        if pos < self.snap.len() as u64
            && self
                .snap
                .read_bytes(pos, pos + 1)
                .is_ok_and(|byte| byte[0] & 0xc0 == 0x80)
        {
            return 1;
        }
        let lines = self.newlines.get_or_init(|| {
            self.snap
                .read_str(0, self.snap.len() as u64)
                .unwrap_or_default()
                .match_indices('\n')
                .map(|(i, _)| i as u64)
                .collect()
        });
        1 + lines.partition_point(|&offset| offset < pos) as u32
    }

    fn next_leaf(&self, pos: u64) -> Option<&LeafInfo> {
        let leaves = self.lookahead.get_or_init(|| {
            let mut leaves = collect_leaves(self.tree);
            leaves.sort_by_key(|leaf| leaf.start);
            leaves
        });
        leaves.get(leaves.partition_point(|leaf| leaf.start < pos))
    }
}
