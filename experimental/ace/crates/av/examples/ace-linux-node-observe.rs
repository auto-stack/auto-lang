//! PLAN-1251: the 979 node CPU observer as a static Linux tool for the direct
//! AC language lane. The Windows parent observes a case's `nodes` oracle by
//! calling the shared 979 producer on the exact same source (`mn-worker.rs`
//! `observe_node_facts`); the Linux runner has no parent process for a bare
//! ELF, so the same observation is shipped as a tool.
//!
//! stdin: the Auto source. argv[1]: the module path. stdout: one JSON line —
//! the observed node facts, or `null` when the source declares no node, the
//! H0 observation fails or yields no node (the caller judges that as
//! "nothing observed", never as a tool failure).

use ace_av::age_h0::observe_age_h0;
use std::io::Read as _;

fn main() {
    let mut source = String::new();
    std::io::stdin()
        .read_to_string(&mut source)
        .expect("read Auto source from stdin");
    let path = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "main.at".to_string());
    let observed = observe_age_h0(
        &source,
        &path,
        ace_core::source::age_h0::LegacyWidgetAlias::Reject,
    )
    .ok()
    .filter(|observed| !observed.nodes.is_empty())
    .map(|observed| {
        observed
            .nodes
            .iter()
            .map(|n| {
                serde_json::json!({
                    "name": n.name,
                    "head_role": n.head_role,
                    "view": {
                        "role": n.view.role,
                        "texts": n.view.texts.iter().map(|t| serde_json::json!({
                            "role": t.role,
                            "value": t.value,
                            "kind": format!("{:?}", t.kind),
                        })).collect::<Vec<_>>(),
                    },
                })
            })
            .collect::<Vec<_>>()
    });
    println!(
        "{}",
        serde_json::to_string(&observed).expect("serialize node facts")
    );
}
