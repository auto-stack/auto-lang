use ace_a2x_core::SemanticView;
use ace_a2x_rust::module::assemble_event_program_module;
use ace_core::source::age_component::ComponentEventProgram;
use ace_core::source::age_h0::LegacyWidgetAlias;
use ace_core::source::age_package::compile_age_package_event_program;
use ace_core::source::packages::{PackageModuleInput, PACKAGES_CAPABILITY};
use std::process::Command;

fn compile_and_assemble_tree_program(tree_util_src: &str, page_src: &str) -> String {
    let units = vec![
        PackageModuleInput {
            package: "tree_util".into(),
            version: "0.1.0".into(),
            id: "tree_util".into(),
            source: tree_util_src.into(),
            provider: None,
        },
        PackageModuleInput {
            package: "app".into(),
            version: "1.0.0".into(),
            id: "app".into(),
            source: page_src.into(),
            provider: None,
        },
    ];
    let caps = vec![
        "ac.runtime.text.v1".to_string(),
        "json.value/1".to_string(),
        PACKAGES_CAPABILITY.to_string(),
    ];
    let mut checked = compile_age_package_event_program(
        &units,
        "app::app",
        LegacyWidgetAlias::Accept,
        &caps,
        None,
        true,
    )
    .expect("tree package compiles");
    let mut plan = checked
        .checked
        .module_globals()
        .cloned()
        .unwrap_or_default();
    for (index, symbol) in checked.cell_names.iter().enumerate() {
        if !plan.facts.iter().any(|f| &f.symbol == symbol) {
            plan.facts.push(ace_core::verify::GlobalFact {
                symbol: symbol.clone(),
                name: checked
                    .fields
                    .get(index)
                    .map(|f| f.0.clone())
                    .unwrap_or_else(|| symbol.clone()),
                mutable: true,
            });
        }
    }
    checked.checked.set_module_globals(plan);
    let program = ComponentEventProgram {
        checked: checked.checked,
        fields: checked.fields,
        handlers: checked.handlers,
        text_def_ids: checked.text_def_ids,
        scene_values: checked.scene_values,
        batch_values: checked.batch_values,
        init_def_id: "d___age_ev_init".to_string(),
        seed_def_id: "d___age_ev_seed".to_string(),
        cell_names: checked.cell_names,
        text_leaf_count: checked.text_leaf_count,
        list_fields: checked.list_fields,
        absent_handlers: checked.absent_handlers,
        hir_profile: checked.hir_profile,
    };
    assemble_event_program_module(&program, "p1217_tree", "p1217_tree")
        .expect("tree package assembles on A2R")
        .lib_rs
}

fn compile_and_run_rust_harness(lib_rs: &str, main_rs: &str, tag: &str) {
    let tmp = std::env::temp_dir().join(format!("p1217-a2r-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&tmp);
    std::fs::create_dir_all(&tmp).expect("mkdir tmp");
    let lib_path = tmp.join("mod_lib.rs");
    let rlib_path = tmp.join("libmod_lib.rlib");
    let main_path = tmp.join("driver.rs");
    let exe_path = tmp.join(if cfg!(windows) {
        "driver.exe"
    } else {
        "driver"
    });
    std::fs::write(&lib_path, lib_rs).expect("write mod_lib.rs");
    std::fs::write(&main_path, main_rs).expect("write driver.rs");

    let mut compiler = Command::new("rustc");
    compiler
        .arg("--edition")
        .arg("2021")
        .arg("--crate-type")
        .arg("rlib")
        .arg("--crate-name")
        .arg("mod_lib")
        .arg(&lib_path)
        .arg("-o")
        .arg(&rlib_path);
    let out_lib = ace_core::link::run_contained_output(&mut compiler)
        .expect("spawn rustc for rlib");
    assert!(
        out_lib.status.success(),
        "rustc rlib failed:\n{}",
        String::from_utf8_lossy(&out_lib.stderr)
    );

    let mut compiler = Command::new("rustc");
    compiler
        .arg("--edition")
        .arg("2021")
        .arg(&main_path)
        .arg("--extern")
        .arg(format!("mod_lib={}", rlib_path.display()))
        .arg("-o")
        .arg(&exe_path);
    let out_bin = ace_core::link::run_contained_output(&mut compiler)
        .expect("spawn rustc for driver");
    assert!(
        out_bin.status.success(),
        "rustc driver failed:\n{}",
        String::from_utf8_lossy(&out_bin.stderr)
    );

    let run = Command::new(&exe_path).output().expect("run driver");
    assert!(
        run.status.success(),
        "driver failed (status {:?}):\nstdout:\n{}\nstderr:\n{}",
        run.status,
        String::from_utf8_lossy(&run.stdout),
        String::from_utf8_lossy(&run.stderr)
    );
    let _ = std::fs::remove_dir_all(&tmp);
}

#[test]
fn plan1217_recursive_treenode_nine_levels_wide_and_depth_boundary_run_on_a2r() {
    const TREE_UTIL: &str = r##"
pub type TreeNode {
    id str
    label str
    children List<TreeNode>
}
"##;
    const TREE_PAGE: &str = r##"
use tree_util.tree_util: TreeNode

fn count_node(n TreeNode) int {
    var total int = 1
    var i int = 0
    for i < n.children.len() {
        total = total + count_node(n.children[i])
        i = i + 1
    }
    return total
}

widget TreeProbe {
    msg { Count }
    model {
        var nodes List<TreeNode> = [
            { id: "n1", label: "L1", children: [
                { id: "n2", label: "L2", children: [
                    { id: "n3", label: "L3", children: [
                        { id: "n4", label: "L4", children: [
                            { id: "n5", label: "L5", children: [
                                { id: "n6", label: "L6", children: [
                                    { id: "n7", label: "L7", children: [
                                        { id: "n8", label: "L8", children: [
                                            { id: "n9", label: "L9", children: [] }
                                        ] }
                                    ] }
                                ] }
                            ] }
                        ] }
                    ] }
                ] },
                { id: "sib1", label: "S1", children: [] },
                { id: "sib2", label: "S2", children: [] }
            ] }
        ]
        var top_count int = 0
        var deep_count int = 0
    }
    view { col { text "tree" } }
    on {
        .Count -> {
            .top_count = .nodes.len()
            .deep_count = count_node(.nodes[0])
        }
    }
}
"##;

    let lib_rs = compile_and_assemble_tree_program(TREE_UTIL, TREE_PAGE);
    assert!(lib_rs.contains("A2X_REC_MAX_DEPTH: u32 = 256"));

    const DRIVER: &str = r#"
use mod_lib::*;

fn main() {
    a2x_coll_reset_budget();
    assert_eq!(a2r_init(), 0);
    assert_eq!(a2r_call_2(), 0);
    assert_eq!(a2r_cell_0(), 11);
    assert_eq!(a2r_cell_2(), 1);

    let make_chain = |depth: usize| -> A2xResult<RecT9_tree_utilm9_tree_util_TreeNode> {
        let mut cur = RecT9_tree_utilm9_tree_util_TreeNode {
            f_id: a2x_str_clone("leaf")?,
            f_label: a2x_str_clone("L")?,
            f_children: a2x_coll_list_new()?,
        };
        for _ in 1..depth {
            let mut children = a2x_coll_list_new()?;
            a2x_coll_list_push(&mut children, cur)?;
            cur = RecT9_tree_utilm9_tree_util_TreeNode {
                f_id: a2x_str_clone("node")?,
                f_label: a2x_str_clone("N")?,
                f_children: children,
            };
        }
        Ok(cur)
    };

    let mut t256 = make_chain(256).expect("build depth 256");
    let mut cloned256 = t256.a2x_elem_deep_clone().expect("depth 256 must clone Ok");
    cloned256.a2x_elem_free();
    t256.a2x_elem_free();

    let mut t257 = make_chain(257).expect("build depth 257");
    let err257 = match t257.a2x_elem_deep_clone() {
        Err(e) => e,
        Ok(_) => panic!("depth 257 must trap"),
    };
    assert_eq!(err257, AutoTrap::Budget);
    t257.a2x_elem_free();

    let mut t_after = make_chain(256).expect("build depth 256 after trap");
    let mut cloned_after = t_after.a2x_elem_deep_clone().expect("depth 256 after trap must succeed");
    cloned_after.a2x_elem_free();
    t_after.a2x_elem_free();

    let inner = std::rc::Rc::new(std::cell::RefCell::new(Vec::<A2xDyn>::new()));
    let dyn_list = A2xDyn::List(std::rc::Rc::clone(&inner));
    inner.borrow_mut().push(A2xDyn::List(std::rc::Rc::clone(&inner)));
    let err_cycle = match dyn_list.a2x_elem_deep_clone() {
        Err(e) => e,
        Ok(_) => panic!("cyclic A2xDyn must fail"),
    };
    assert_eq!(err_cycle, AutoTrap::ObjectCycle);
    inner.borrow_mut().clear();
}
"#;
    compile_and_run_rust_harness(&lib_rs, DRIVER, "tree_9level_and_depth256");
}

#[test]
fn plan1217_distinct_owner_name_identities_for_recursive_records() {
    const SRC: &str = r##"
pub type TreeNode {
    id str
    children List<TreeNode>
}
"##;
    let units_a = vec![
        PackageModuleInput {
            package: "pkg_a".into(),
            version: "1.0.0".into(),
            id: "tree_util".into(),
            source: SRC.into(),
            provider: None,
        },
        PackageModuleInput {
            package: "app".into(),
            version: "1.0.0".into(),
            id: "app".into(),
            source: "use pkg_a.tree_util: TreeNode\nwidget App {\n msg { Noop }\n model { var a List<TreeNode> = [] }\n view { text \"a\" }\n on { .Noop -> {} }\n}\n".into(),
            provider: None,
        },
    ];
    let units_b = vec![
        PackageModuleInput {
            package: "pkg_b".into(),
            version: "1.0.0".into(),
            id: "other_tree".into(),
            source: SRC.into(),
            provider: None,
        },
        PackageModuleInput {
            package: "app".into(),
            version: "1.0.0".into(),
            id: "app".into(),
            source: "use pkg_b.other_tree: TreeNode\nwidget App {\n msg { Noop }\n model { var b List<TreeNode> = [] }\n view { text \"b\" }\n on { .Noop -> {} }\n}\n".into(),
            provider: None,
        },
    ];
    let caps = vec![PACKAGES_CAPABILITY.to_string()];
    let mut checked_a = compile_age_package_event_program(
        &units_a,
        "app::app",
        LegacyWidgetAlias::Accept,
        &caps,
        None,
        true,
    )
    .expect("owner A compiles");
    let mut plan_a = checked_a
        .checked
        .module_globals()
        .cloned()
        .unwrap_or_default();
    for (index, symbol) in checked_a.cell_names.iter().enumerate() {
        if !plan_a.facts.iter().any(|f| &f.symbol == symbol) {
            plan_a.facts.push(ace_core::verify::GlobalFact {
                symbol: symbol.clone(),
                name: checked_a
                    .fields
                    .get(index)
                    .map(|f| f.0.clone())
                    .unwrap_or_else(|| symbol.clone()),
                mutable: true,
            });
        }
    }
    checked_a.checked.set_module_globals(plan_a);

    let mut checked_b = compile_age_package_event_program(
        &units_b,
        "app::app",
        LegacyWidgetAlias::Accept,
        &caps,
        None,
        true,
    )
    .expect("owner B compiles");
    let mut plan_b = checked_b
        .checked
        .module_globals()
        .cloned()
        .unwrap_or_default();
    for (index, symbol) in checked_b.cell_names.iter().enumerate() {
        if !plan_b.facts.iter().any(|f| &f.symbol == symbol) {
            plan_b.facts.push(ace_core::verify::GlobalFact {
                symbol: symbol.clone(),
                name: checked_b
                    .fields
                    .get(index)
                    .map(|f| f.0.clone())
                    .unwrap_or_else(|| symbol.clone()),
                mutable: true,
            });
        }
    }
    checked_b.checked.set_module_globals(plan_b);
    let view_a =
        SemanticView::from_checked(&checked_a.checked).expect("SemanticView admits owner A");
    let view_b =
        SemanticView::from_checked(&checked_b.checked).expect("SemanticView admits owner B");
    let name_a = view_a
        .records()
        .iter()
        .find(|r| r.name.contains("TreeNode"))
        .expect("TreeNode A")
        .name
        .clone();
    let name_b = view_b
        .records()
        .iter()
        .find(|r| r.name.contains("TreeNode"))
        .expect("TreeNode B")
        .name
        .clone();
    assert_ne!(name_a, name_b);
}

#[test]
fn plan1217_end_to_end_rejects_illegal_recursive_shapes() {
    let cases = [
        ("direct_record_cycle", "pub type Bad { next Bad }\n"),
        ("consecutive_list_cycle", "pub type Bad { x []List<Bad> }\n"),
        (
            "variant_recursive_payload",
            "pub enum Bad { None, More([]Bad) }\n",
        ),
    ];
    for (name, util_src) in cases {
        let units = vec![
            PackageModuleInput {
                package: "bad".into(),
                version: "0.1.0".into(),
                id: "bad".into(),
                source: util_src.into(),
                provider: None,
            },
            PackageModuleInput {
                package: "app".into(),
                version: "1.0.0".into(),
                id: "app".into(),
                source: "use bad.bad: Bad\nwidget App {\n msg { Noop }\n model { var b int = 0 }\n view { text \"bad\" }\n on { .Noop -> {} }\n}\n".into(),
                provider: None,
            },
        ];
        let caps = vec![PACKAGES_CAPABILITY.to_string()];
        let compiled = compile_age_package_event_program(
            &units,
            "app::app",
            LegacyWidgetAlias::Accept,
            &caps,
            None,
            true,
        );
        let rejected = match compiled {
            Err(_) => true,
            Ok(prog) => SemanticView::from_checked(&prog.checked).is_err(),
        };
        assert!(
            rejected,
            "{name} must be rejected at compile/verify/SemanticView"
        );
    }
}
