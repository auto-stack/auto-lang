//! Select a closed set of service entry points after checking every source body.
//! Calls already have a resolved module and name. Never infer reachability
//! from a UI string or from a sample's execution trace.
use super::body::{Inst, Program};
use std::collections::{BTreeMap, BTreeSet};

pub(super) fn retain(
    program: &mut Program,
    lowered: &mut BTreeMap<String, (u32, Vec<Inst>)>,
    roots: Vec<String>,
) -> Result<(), String> {
    if roots.is_empty() {
        return Err("empty service route set".into());
    }
    let mut keep = BTreeSet::new();
    for name in &roots {
        if !name.starts_with("api.") || !lowered.contains_key(name) || !keep.insert(name.clone()) {
            return Err(format!("unknown or duplicate service entry {name}"));
        }
    }
    let mut pending = roots;
    let mut literals = BTreeSet::new();
    let mut imports = BTreeSet::new();
    while let Some(name) = pending.pop() {
        for op in &lowered[&name].1 {
            match op {
                Inst::Call { key, .. } if lowered.contains_key(key) => {
                    if keep.insert(key.clone()) {
                        pending.push(key.clone());
                    }
                }
                Inst::Call { key, .. } => {
                    imports.insert(key.clone());
                }
                Inst::Literal(_, id) => {
                    literals.insert(*id);
                }
                _ => {}
            }
        }
    }
    // Preserve exported IDs and all arities of each remaining intrinsic.
    lowered.retain(|key, _| keep.contains(key));
    program.functions.retain(|key, _| keep.contains(key));
    program.imports.retain(|key, _| imports.contains(key));
    let remap: BTreeMap<_, _> = literals
        .iter()
        .enumerate()
        .map(|(i, id)| (*id, i as u32))
        .collect();
    let mut i = 0;
    program.literals.retain(|_| {
        let used = literals.contains(&i);
        i += 1;
        used
    });
    for (_, ops) in lowered.values_mut() {
        for op in ops {
            if let Inst::Literal(_, id) = op {
                *id = remap[id];
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn call(name: &str) -> Inst {
        Inst::Call {
            out: 1,
            key: name.into(),
            args: vec![],
            catch: Some(1),
        }
    }

    #[test]
    fn service_routes_keep_transitive_cycles_and_remap_literals() {
        let mut p = Program::default();
        let mut code = BTreeMap::new();
        for (i, (name, ops)) in [
            ("api.private", vec![Inst::Literal(0, 0), call("dead")]),
            ("api.run", vec![call("lib.a")]),
            ("lib.a", vec![call("lib.b")]),
            (
                "lib.b",
                vec![call("lib.a"), call("host"), Inst::Literal(1, 1)],
            ),
        ]
        .into_iter()
        .enumerate()
        {
            p.functions.insert(name.into(), (i, vec![]));
            code.insert(name.into(), (2, ops));
        }
        p.literals = vec![1.into(), 42.into()];
        p.imports.insert("dead".into(), BTreeSet::from([0]));
        p.imports.insert("host".into(), BTreeSet::from([0, 1]));
        for bad in [
            vec![],
            vec!["api.oops".into()],
            vec!["lib.a".into()],
            vec!["api.run".into(), "api.run".into()],
        ] {
            assert!(retain(&mut p, &mut code, bad).is_err());
        }
        retain(&mut p, &mut code, vec!["api.run".into()]).unwrap();
        assert_eq!(code.len(), 3);
        assert_eq!(p.functions["api.run"].0, 1);
        assert!(!p.functions.contains_key("api.private"));
        assert_eq!(p.literals, [serde_json::json!(42)]);
        assert!(matches!(code["lib.b"].1[2], Inst::Literal(1, 0)));
        assert_eq!(p.imports.len(), 1);
        assert_eq!(p.imports["host"], BTreeSet::from([0, 1]));
    }
}
