//! PLAN-1153（026 真语料）：动态行推进**记录元素**列表。
//!
//! AGE 执行面里 model 字面量列表的行降低成具名记录，而 handler 现建的对象字面量是
//! `Object(Dyn)`、经动态列表中转的行是装着记录或对象的 `Dyn`。原语言里这些是同一种
//! 行，026 的 `SaveNewRow` / `DeleteRow` 正是把它们混用在同一列表里。此前在降低层
//! 以 `mir.list-type: list-push value != element type` 拒掉整个包。
//!
//! 这里在真实 AV 执行上走完整链路：新建行推进两个列表、再从动态列表整体写回记录
//! 列表，读回的行数和字段值必须与原程序一致。视图直接按字段读动态列表的行：执行面对
//! 动态行的字段读固定走「转对象再按名取」，装箱的记录被取成对象时按描述符的字段名
//! 呈现（026 的表体正是 `for i, r in .activeRows { … r.col1 … }`）；同一行取回记录
//! 类型时仍是原来的记录（见 [`p1153_a_packed_record_round_trips_as_its_record`])。
use ace_av::age_component::ComponentFieldValue;
use ace_av::age_package::live_session::WidgetProgram;
use ace_av::age_package::ExecLimits;
use ace_core::source::age_h0::LegacyWidgetAlias;
use ace_core::source::age_package::compile_age_package_widget_runtime;
use ace_core::source::packages::{PackageModuleInput, PACKAGES_CAPABILITY};

const APP: &str = r#"
widget App {
    msg { Fill, Add(str), Remove(int), Report }
    model {
        var customers = [ { id: 1, name: "a" }, { id: 2, name: "b" } ]
        var activeRows List = []
        var shown str = ""
        var total int = 0
    }
    on {
        .Fill -> {
            var sl = []
            for r in .customers {
                sl.push(r)
            }
            .activeRows = sl
        }
        .Add(name str) -> {
            var r = { id: .total + 10, name: .name }
            .customers.push(r)
            .activeRows.push(r)
        }
        .Remove(idx int) -> {
            var remaining = []
            var j = 0
            for r in .activeRows {
                if j != idx {
                    remaining.push(r)
                }
                j = j + 1
            }
            .customers = remaining
        }
        .Report -> {
            var t int = 0
            var s str = ""
            for r in .customers {
                t = t + 1
                s = s + r.name + ","
            }
            .total = t
            .shown = s
        }
    }
    view {
        text f"n=${.total} names=${.shown}" {}
        for i, r in .activeRows {
            text f"row-${i}:${r.id}:${r.name}" {}
        }
    }
}
"#;

#[test]
fn p1153_dynamic_rows_join_a_record_list_and_keep_their_fields() {
    let compiled = compile_age_package_widget_runtime(
        &[PackageModuleInput {
            package: "app".into(),
            version: "1.0.0".into(),
            id: "main".into(),
            source: APP.into(),
            provider: None,
        }],
        "app::main",
        LegacyWidgetAlias::Accept,
        &[PACKAGES_CAPABILITY.into()],
    )
    .unwrap_or_else(|ds| panic!("the package compiles: {ds:?}"));
    let program = WidgetProgram::prepare(&compiled, "app::main")
        .unwrap_or_else(|e| panic!("the widget runtime MIR verifies: {e}"));
    let limits = ExecLimits::default();
    let session = program.open(1, &limits).unwrap();
    let view = |session: &ace_av::age_package::live_session::WidgetSession| {
        let view = session
            .package_view(&compiled.description, &compiled.widget_refs, &limits)
            .unwrap();
        format!("{view:?}")
    };

    // 两行字面量行（记录）经动态列表中转，再写回记录列表。
    session.dispatch("Fill", &[], &limits).unwrap();
    session
        .dispatch("Remove", &[ComponentFieldValue::Int(1)], &limits)
        .unwrap();
    session.dispatch("Report", &[], &limits).unwrap();
    let only_a = view(&session);
    assert!(
        only_a.contains("n=1")
            && only_a.contains("names=a,")
            && only_a.contains("row-0:1:a")
            && only_a.contains("row-1:2:b"),
        "{only_a}"
    );

    // 新建行（对象）同时进入记录列表和动态列表。
    session
        .dispatch("Add", &[ComponentFieldValue::Str("x".into())], &limits)
        .unwrap();
    session.dispatch("Report", &[], &limits).unwrap();
    let with_x = view(&session);
    assert!(
        with_x.contains("n=2") && with_x.contains("names=a,x,"),
        "{with_x}"
    );

    // 删掉记录行：剩下的只有对象行，整表由动态列表写回。
    session.dispatch("Fill", &[], &limits).unwrap();
    session
        .dispatch("Remove", &[ComponentFieldValue::Int(0)], &limits)
        .unwrap();
    session.dispatch("Report", &[], &limits).unwrap();
    let only_x = view(&session);
    assert!(
        only_x.contains("n=1") && only_x.contains("names=x,") && only_x.contains("row-0:1:a"),
        "{only_x}"
    );
}

const TREE_APP: &str = r#"
use tree_util: filter_tree

widget App {
    msg { Init }
    model {
        var nodes List = [ { name: "db/app", kind: "db" }, { name: "g/tables", kind: "group" } ]
        var shown str = ""
    }
    on {
        .Init -> {
            var hits = filter_tree(.nodes, "g/")
            var first str = hits[0].name
            .shown = f"n=${hits.len()} first=${first}"
        }
    }
    view { text .shown {} }
}
"#;

const TREE_UTIL: &str = r#"
pub fn filter_tree(a List, kw str) List {
    var out = []
    for r in a {
        if r.name.contains(kw) || r.kind.contains(kw) {
            out.push(r)
        }
    }
    return out
}
"#;

/// 字面量 `List` 的行以裸对象承载（026 的 `filter_tree(.dbNodesFull, …)` 形）。
/// 执行面把这些行交给按名取字段时要认这种装法，此前是
/// `dyn-take operand holds object (admission violation)`。
#[test]
fn p1153_a_helper_reads_rows_of_a_literal_list_by_field() {
    let compiled = compile_age_package_widget_runtime(
        &[
            PackageModuleInput {
                package: "app".into(),
                version: "1.0.0".into(),
                id: "main".into(),
                source: TREE_APP.into(),
                provider: None,
            },
            PackageModuleInput {
                package: "app".into(),
                version: "1.0.0".into(),
                id: "tree_util".into(),
                source: TREE_UTIL.into(),
                provider: None,
            },
        ],
        "app::main",
        LegacyWidgetAlias::Accept,
        &[PACKAGES_CAPABILITY.into()],
    )
    .unwrap_or_else(|ds| panic!("the package compiles: {ds:?}"));
    let program = WidgetProgram::prepare(&compiled, "app::main")
        .unwrap_or_else(|e| panic!("the widget runtime MIR verifies: {e}"));
    let limits = ExecLimits::default();
    let session = program.open(1, &limits).unwrap();
    session.dispatch("Init", &[], &limits).unwrap();
    let view = session
        .package_view(&compiled.description, &compiled.widget_refs, &limits)
        .unwrap();
    assert_eq!(format!("{view:?}"), r#"[Text("n=1 first=g/tables")]"#);
}

const NESTED_APP: &str = r#"
use tree_util: width

widget App {
    msg { Init }
    model {
        var nodes List = [
            { id: "db", children: [ { id: "a", children: [] }, { id: "b", children: [] } ] }
        ]
        var shown str = ""
    }
    on {
        .Init -> {
            var w int = width(.nodes)
            .shown = f"w=${w}"
        }
    }
    view { text .shown {} }
}
"#;

const NESTED_UTIL: &str = r#"
pub fn width(nodes List) int {
    var n int = 0
    for nd in nodes {
        n = n + count(nd.children)
    }
    return n
}

pub fn count(a List) int {
    var n int = 0
    for r in a {
        n = n + 1
    }
    return n
}
"#;

/// 行里嵌套的列表（026 的 `filter_tree(nd.children, kw)` 形）：行里的 `children`
/// 装的是对象元素的列表，交给 `List` 参数时元素要能装箱成动态值。
#[test]
fn p1153_a_nested_row_list_hands_off_to_a_list_parameter() {
    let compiled = compile_age_package_widget_runtime(
        &[
            PackageModuleInput {
                package: "app".into(),
                version: "1.0.0".into(),
                id: "main".into(),
                source: NESTED_APP.into(),
                provider: None,
            },
            PackageModuleInput {
                package: "app".into(),
                version: "1.0.0".into(),
                id: "tree_util".into(),
                source: NESTED_UTIL.into(),
                provider: None,
            },
        ],
        "app::main",
        LegacyWidgetAlias::Accept,
        &[PACKAGES_CAPABILITY.into()],
    )
    .unwrap_or_else(|ds| panic!("the package compiles: {ds:?}"));
    let program = WidgetProgram::prepare(&compiled, "app::main")
        .unwrap_or_else(|e| panic!("the widget runtime MIR verifies: {e}"));
    let limits = ExecLimits::default();
    let session = program.open(1, &limits).unwrap();
    session.dispatch("Init", &[], &limits).unwrap();
    let view = session
        .package_view(&compiled.description, &compiled.widget_refs, &limits)
        .unwrap();
    assert_eq!(format!("{view:?}"), r#"[Text("w=2")]"#);
}

const SHELF_APP: &str = r#"
use shelf: Books

widget App {
    msg { Add(str), Report }
    model { var shown str = "" }
    on {
        .Add(name str) -> {
            store.Add(.name)
            store.Add(.name)
        }
        .Report -> {
            .shown = f"n=${.store.rows.len()}"
        }
    }
    view { text .shown {} }
}
"#;

const SHELF_STORE: &str = r#"
store Books {
    model {
        var rows List = []
    }
    msg { Add(str) }
    on {
        .Add(name str) -> {
            .rows.push({ id: 1, title: .name })
        }
    }
}
"#;

/// 共享 store 的 `List` 字段里是对象行：跨会话同步 store 状态要能带上这些行
/// （018 的书架）。此前同步时以「值与受检布局不符」挡住整个窗口。
#[test]
fn p1153_a_shared_store_carries_its_object_rows_across_sessions() {
    let compiled = compile_age_package_widget_runtime(
        &[
            PackageModuleInput {
                package: "app".into(),
                version: "1.0.0".into(),
                id: "main".into(),
                source: SHELF_APP.into(),
                provider: None,
            },
            PackageModuleInput {
                package: "app".into(),
                version: "1.0.0".into(),
                id: "shelf".into(),
                source: SHELF_STORE.into(),
                provider: None,
            },
        ],
        "app::main",
        LegacyWidgetAlias::Accept,
        &[PACKAGES_CAPABILITY.into()],
    )
    .unwrap_or_else(|ds| panic!("the package compiles: {ds:?}"));
    let program = WidgetProgram::prepare(&compiled, "app::main")
        .unwrap_or_else(|e| panic!("the widget runtime MIR verifies: {e}"));
    let limits = ExecLimits::default();
    let owner = ace_av::age_package::live_session::WidgetStoreOwner::default();
    let open = |generation| {
        let session = program.link_routed(generation, 0, &owner, "i0").unwrap();
        session
            .start_routed(&limits, || session.view(&limits))
            .unwrap();
        session
    };
    let first = open(1);
    first
        .routed_transaction(&limits, || {
            first.dispatch("Add", &[ComponentFieldValue::Str("c".into())], &limits)?;
            first.dispatch("Report", &[], &limits)
        })
        .unwrap();
    assert_eq!(
        format!("{:?}", first.view(&limits).unwrap()),
        r#"[Text("n=2")]"#
    );
    let second = open(2);
    second
        .routed_transaction(&limits, || second.dispatch("Report", &[], &limits))
        .unwrap();
    assert_eq!(
        format!("{:?}", second.view(&limits).unwrap()),
        r#"[Text("n=2")]"#
    );
    owner.close();
}
const ROUND_TRIP_APP: &str = r#"
type Row { id Str }

fn roundtrip(rows List<Row>) Str {
    var out = []
    for r in rows {
        out.push(r)
    }
    var picked Row = out[0]
    return picked.id
}

widget App {
    msg { Init }
    model {
        var rows List<Row> = [{ id: "a" }, { id: "b" }]
        var shown str = ""
    }
    on {
        .Init -> {
            var back Str = roundtrip(.rows)
            .shown = f"back=${back}"
        }
    }
    view { text .shown {} }
}
"#;

/// 记录经动态列表中转后仍能取回自己的记录类型：按字段读对象的容忍只发生在取成
/// 对象的那一步，不改变装箱进去的值。
#[test]
fn p1153_a_packed_record_round_trips_as_its_record() {
    let compiled = compile_age_package_widget_runtime(
        &[PackageModuleInput {
            package: "app".into(),
            version: "1.0.0".into(),
            id: "main".into(),
            source: ROUND_TRIP_APP.into(),
            provider: None,
        }],
        "app::main",
        LegacyWidgetAlias::Accept,
        &[PACKAGES_CAPABILITY.into()],
    )
    .unwrap_or_else(|ds| panic!("the package compiles: {ds:?}"));
    let program = WidgetProgram::prepare(&compiled, "app::main")
        .unwrap_or_else(|e| panic!("the widget runtime MIR verifies: {e}"));
    let limits = ExecLimits::default();
    let session = program.open(1, &limits).unwrap();
    session.dispatch("Init", &[], &limits).unwrap();
    let view = session
        .package_view(&compiled.description, &compiled.widget_refs, &limits)
        .unwrap();
    assert_eq!(format!("{view:?}"), r#"[Text("back=a")]"#);
}

const DISPLAY_APP: &str = r#"
widget App {
    model {
        var rows List = [ { title: "a", progress: 42 }, { title: "b", progress: 7 } ]
        var n int = 0
    }
    view {
        for r in .rows {
            text "width:" + r.progress.to_string() + "%" {}
        }
    }
}
"#;

/// 动态行的字段用 `.to_string()` 落文本（018 书架视图里的
/// `style: "width:" + book.progress.to_string() + "%"`）：与 `.str()` 同一个
/// 显示物化节点，两种拼写都收。
#[test]
fn p1153_to_string_on_a_dynamic_field_displays_it() {
    let compiled = compile_age_package_widget_runtime(
        &[PackageModuleInput {
            package: "app".into(),
            version: "1.0.0".into(),
            id: "main".into(),
            source: DISPLAY_APP.into(),
            provider: None,
        }],
        "app::main",
        LegacyWidgetAlias::Accept,
        &[PACKAGES_CAPABILITY.into()],
    )
    .unwrap_or_else(|ds| panic!("the package compiles: {ds:?}"));
    let program = WidgetProgram::prepare(&compiled, "app::main")
        .unwrap_or_else(|e| panic!("the widget runtime MIR verifies: {e}"));
    let limits = ExecLimits::default();
    let session = program.open(1, &limits).unwrap();
    let view = session
        .package_view(&compiled.description, &compiled.widget_refs, &limits)
        .unwrap();
    assert_eq!(
        format!("{view:?}"),
        r#"[Text("width:42%"), Text("width:7%")]"#
    );
}

/// 对照：动态接收者上带实参的 `.to_string(…)` 仍具名拒绝——只放开拼写，不放开形状。
#[test]
fn p1153_to_string_with_an_argument_on_a_dynamic_field_is_still_rejected() {
    let source = DISPLAY_APP.replace("r.progress.to_string()", "r.progress.to_string(1)");
    let err = compile_age_package_widget_runtime(
        &[PackageModuleInput {
            package: "app".into(),
            version: "1.0.0".into(),
            id: "main".into(),
            source,
            provider: None,
        }],
        "app::main",
        LegacyWidgetAlias::Accept,
        &[PACKAGES_CAPABILITY.into()],
    )
    .expect_err("an argument is not part of the display spelling");
    assert!(
        err.iter().any(|d| d.message.contains("to_string")),
        "{err:?}"
    );
}

const WIDEN_APP: &str = r#"
use fmt: pct

widget App {
    msg { Init }
    model {
        var progress int = 40
        var label str = ""
    }
    on {
        .Init -> {
            .label = pct(.progress) + "%"
        }
    }
    view { text .label {} }
}
"#;

const WIDEN_FMT: &str = r#"
pub fn pct(x float) Str {
    let whole int = x as int
    return whole.to_string()
}
"#;

/// legacy widget 里的 int 实参落到 float 形参加宽（018 书架 `pct(.cont_progress)`）：
/// 与局部初始化、二元操作数同一条提升面。
#[test]
fn p1153_an_int_argument_widens_to_a_float_parameter_in_a_legacy_widget() {
    let compiled = compile_age_package_widget_runtime(
        &[
            PackageModuleInput {
                package: "app".into(),
                version: "1.0.0".into(),
                id: "main".into(),
                source: WIDEN_APP.into(),
                provider: None,
            },
            PackageModuleInput {
                package: "app".into(),
                version: "1.0.0".into(),
                id: "fmt".into(),
                source: WIDEN_FMT.into(),
                provider: None,
            },
        ],
        "app::main",
        LegacyWidgetAlias::Accept,
        &[PACKAGES_CAPABILITY.into()],
    )
    .unwrap_or_else(|ds| panic!("the package compiles: {ds:?}"));
    let program = WidgetProgram::prepare(&compiled, "app::main")
        .unwrap_or_else(|e| panic!("the widget runtime MIR verifies: {e}"));
    let limits = ExecLimits::default();
    let session = program.open(1, &limits).unwrap();
    session.dispatch("Init", &[], &limits).unwrap();
    let view = session
        .package_view(&compiled.description, &compiled.widget_refs, &limits)
        .unwrap();
    assert_eq!(format!("{view:?}"), r#"[Text("40%")]"#);
}

/// 对照：提升面之外的调用点保持严格同型——普通 `node` 里同一处仍是类型错。
#[test]
fn p1153_an_int_argument_stays_exact_outside_the_legacy_widget_surface() {
    let source = WIDEN_APP.replace("widget App {", "node App {");
    let err = compile_age_package_widget_runtime(
        &[
            PackageModuleInput {
                package: "app".into(),
                version: "1.0.0".into(),
                id: "main".into(),
                source,
                provider: None,
            },
            PackageModuleInput {
                package: "app".into(),
                version: "1.0.0".into(),
                id: "fmt".into(),
                source: WIDEN_FMT.into(),
                provider: None,
            },
        ],
        "app::main",
        LegacyWidgetAlias::Accept,
        &[PACKAGES_CAPABILITY.into()],
    )
    .expect_err("an ordinary node keeps exact argument types");
    assert!(
        err.iter()
            .any(|d| d.message.contains("expected f32, found i32")),
        "{err:?}"
    );
}

const DYN_WIDEN_APP: &str = r#"
use fmt: pct

widget App {
    model {
        var rows List = [ { p: 42 }, { p: 7 } ]
        var n int = 0
    }
    view {
        for r in .rows {
            text pct(r.p) { }
        }
    }
}
"#;

/// 动态行里的整数交给 float 形参：装箱的数按无损方向加宽（018 书架
/// `pct(b.progress)`，行来自 JSON）。收窄仍走类型陷阱。
#[test]
fn p1153_a_dynamic_integer_widens_to_a_float_parameter() {
    let compiled = compile_age_package_widget_runtime(
        &[
            PackageModuleInput {
                package: "app".into(),
                version: "1.0.0".into(),
                id: "main".into(),
                source: DYN_WIDEN_APP.into(),
                provider: None,
            },
            PackageModuleInput {
                package: "app".into(),
                version: "1.0.0".into(),
                id: "fmt".into(),
                source: WIDEN_FMT.into(),
                provider: None,
            },
        ],
        "app::main",
        LegacyWidgetAlias::Accept,
        &[PACKAGES_CAPABILITY.into()],
    )
    .unwrap_or_else(|ds| panic!("the package compiles: {ds:?}"));
    let program = WidgetProgram::prepare(&compiled, "app::main")
        .unwrap_or_else(|e| panic!("the widget runtime MIR verifies: {e}"));
    let limits = ExecLimits::default();
    let session = program.open(1, &limits).unwrap();
    let view = session
        .package_view(&compiled.description, &compiled.widget_refs, &limits)
        .unwrap();
    assert_eq!(format!("{view:?}"), r#"[Text("42"), Text("7")]"#);
}

/// 对照：动态数**收窄**（浮点交给 int 形参）仍是类型陷阱（视图求值时），不被加宽规则放行。
#[test]
fn p1153_a_dynamic_float_does_not_narrow_to_an_int_parameter() {
    let app = DYN_WIDEN_APP
        .replace("use fmt: pct", "use fmt: whole")
        .replace("pct(r.p)", "whole(r.p)")
        .replace("{ p: 42 }", "{ p: 1.5 }");
    let fmt = WIDEN_FMT
        .replace("pub fn pct(x float) Str {", "pub fn whole(x int) Str {")
        .replace("let whole int = x as int", "let whole int = x");
    let compiled = compile_age_package_widget_runtime(
        &[
            PackageModuleInput {
                package: "app".into(),
                version: "1.0.0".into(),
                id: "main".into(),
                source: app,
                provider: None,
            },
            PackageModuleInput {
                package: "app".into(),
                version: "1.0.0".into(),
                id: "fmt".into(),
                source: fmt,
                provider: None,
            },
        ],
        "app::main",
        LegacyWidgetAlias::Accept,
        &[PACKAGES_CAPABILITY.into()],
    )
    .unwrap_or_else(|ds| panic!("the package compiles: {ds:?}"));
    let program = WidgetProgram::prepare(&compiled, "app::main")
        .unwrap_or_else(|e| panic!("the widget runtime MIR verifies: {e}"));
    let limits = ExecLimits::default();
    let session = program.open(1, &limits).unwrap();
    let err = match session.package_view(&compiled.description, &compiled.widget_refs, &limits) {
        Err(err) => err,
        Ok(view) => panic!("a float does not narrow to an int parameter: {view:?}"),
    };
    assert!(format!("{err:?}").contains("DynTypeMismatch"), "{err:?}");
}
