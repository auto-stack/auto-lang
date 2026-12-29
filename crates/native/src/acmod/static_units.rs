//! Retain the transitive closure of the declared static ABI. Split MIR
//! represents direct calls, invokes and closure bodies as fn: imports.
use ace_av_core::mir::{MirInstr, MirModule};
use std::collections::{BTreeMap, BTreeSet};

fn closure(mut todo: Vec<String>, graph: &BTreeMap<String, Vec<String>>) -> BTreeSet<String> {
    let mut reached = BTreeSet::new();
    while let Some(name) = todo.pop() {
        if reached.insert(name.clone()) {
            if let Some(adj) = graph.get(&name) {
                todo.extend(adj.iter().cloned());
            }
        }
    }
    reached
}

pub(super) fn reachable(
    mut units: Vec<MirModule>,
    roots: &[&str],
    layout: &crate::acmod_state::Layout,
) -> (Vec<MirModule>, BTreeSet<String>) {
    let mut calls = BTreeMap::new();
    let mut reverse: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let mut list_users = Vec::new();
    for unit in &units {
        let f = &unit.funcs[0];
        let deps = unit
            .imports
            .iter()
            .filter_map(|i| i.symbol.strip_prefix("fn:"))
            .map(str::to_owned)
            .collect::<Vec<_>>();
        for dep in &deps {
            reverse.entry(dep.clone()).or_default().push(f.name.clone());
        }
        calls.insert(f.name.clone(), deps);
        if f.blocks.iter().flat_map(|b| &b.instrs).any(|i| match i {
            MirInstr::GlobalGet { global, .. }
            | MirInstr::GlobalTake { global, .. }
            | MirInstr::GlobalSet { global, .. } => layout
                .cells
                .get(*global as usize)
                .is_some_and(|c| c.is_list),
            _ => false,
        }) {
            list_users.push(f.name.clone());
        }
    }
    let live = closure(roots.iter().map(|s| (*s).to_owned()).collect(), &calls);
    units.retain(|u| live.contains(&u.funcs[0].name));
    (units, closure(list_users, &reverse))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rooted_dispatch_closure_handles_cycles_and_shared_children() {
        let graph = BTreeMap::from([
            ("run".into(), vec!["via".into(), "leaf".into()]),
            ("via".into(), vec!["run".into(), "leaf".into()]),
            ("dead".into(), vec!["leaf".into()]),
        ]);
        assert_eq!(
            closure(vec!["init".into(), "run".into()], &graph),
            BTreeSet::from(["init".into(), "run".into(), "via".into(), "leaf".into()])
        );
    }
}
