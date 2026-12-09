//! PLAN-131 T-20：AV **增量事件车道**承载列表字段（013 Todo 的 `[]Todo` model
//! 字段）与载荷不可绑定 handler 的具名缺席。
//!
//! 判据（可区分错误实现）：
//! ① 列表字段落 `store` cell：初值列表跨事件保留，handler 内 push/len 经 cell
//!   生效并跨事件读回（若列表仍被字段门拒，整个程序编译失败）；
//! ② 列表字段**不是可观测状态**：`read_states` 只回标量，按名读列表为空，
//!   以列表字段名做种子在链接前被拒；
//! ③ 载荷槽类型不可绑定的 handler 缺席但**不拖垮整程序**：其余 handler 可派发，
//!   派发缺席消息时错误点名载荷槽与类型；
//! ④ 声明了带 List 字段的记录时程序走 Auto profile（collections 面在类型位
//!   具名拒 `source.list-value-context`）；
//! ⑤ f64 字段的 cell 读回按位精确（事件车道的 `cell_value_to_field` 此前漏 f64）；
//! ⑥ `int` 字段文本叶走显示节点：带文本叶的完整形态可编译、叶值可读。

use ace_av::component_event_sessions::{ComponentEventSessionProgram, ComponentFieldValue};
use ace_core::source::age_h0::LegacyWidgetAlias;
use ace_core::source::SourceProfile;

const ROW: &str = "type Row {\n    id int\n    name Str\n    done bool\n}\n";

/// 两行种子 + 派生计数：`Count` 读列表长度，`Add` 追加一行。
const LIST_SRC: &str = "widget Todos {\n    msg { Count, Add }\n    model { var total int = 0\n var rows []Row = [Row { id: 1, name: \"a\", done: false }, Row { id: 2, name: \"b\", done: true }] }\n    view { text .total {} }\n    on {\n        .Count -> {\n            .total = .rows.len()\n        }\n        .Add -> {\n            .rows.push(Row { id: 3, name: \"c\", done: false })\n            .total = .rows.len()\n        }\n    }\n}\n";

/// `Done` 的载荷是带 List 字段的记录——事件车道绑不了，应具名缺席。
const RECORD_PAYLOAD_SRC: &str = "type Reply {\n    status int\n    rows List<Row>\n}\nwidget Svc {\n    msg { Inc, Done(Reply) }\n    model { var hits int = 0 }\n    view { text \"x\" {} }\n    on {\n        .Inc -> {\n            .hits = .hits + 1\n        }\n        .Done(r) -> {\n            .hits = r.status\n        }\n    }\n}\n";

/// 载荷记录**不含** List 字段：仍是具名缺席，但不触发 Auto profile。
const PLAIN_PAYLOAD_SRC: &str = "type Note {\n    status int\n}\nwidget Plain {\n    msg { Inc, Done(Note) }\n    model { var hits int = 0 }\n    view { text \"x\" {} }\n    on {\n        .Inc -> {\n            .hits = .hits + 1\n        }\n        .Done(r) -> {\n            .hits = r.status\n        }\n    }\n}\n";

const DOUBLE_SRC: &str = "widget Conv {\n    msg { Bump }\n    model { var c double = 0.0d }\n    view { text \"c\" {} }\n    on {\n        .Bump -> {\n            .c = .c + 0.2d\n        }\n    }\n}\n";

fn compile(src: &str) -> Result<ComponentEventSessionProgram, String> {
    ComponentEventSessionProgram::compile(src, "plan131.event_lists", LegacyWidgetAlias::Accept)
}

fn int(session: &ace_av::component_event_sessions::ComponentEventSession, name: &str) -> i32 {
    match session.read_state(name).unwrap().expect("observable field") {
        ComponentFieldValue::Int(v) => v,
        other => panic!("`{name}` must read back as Int, got {other:?}"),
    }
}

/// ①②：列表字段经 cell 跨事件保留；不是可观测状态；不能作种子。
#[test]
fn plan131_event_lane_holds_a_list_field_in_its_cell_across_events() {
    let program = compile(&format!("{ROW}{LIST_SRC}")).unwrap_or_else(|e| panic!("compile: {e}"));
    let names: Vec<&str> = program.fields().iter().map(|(n, _)| n.as_str()).collect();
    assert_eq!(names, ["total", "rows"], "the list field is a program field (it owns a cell)");
    assert_eq!(program.compile_count, 1, "the full form compiles on the first try");
    assert_eq!(program.hir_profile, SourceProfile::Auto);
    let mut session = program.open_session(&[]).unwrap_or_else(|e| panic!("open: {e}"));

    // 初值的两行跨 init 保留：Count 读回 2。
    session.dispatch("Count", &[]).unwrap();
    assert_eq!(int(&session, "total"), 2, "two seed rows survive in the cell");

    // 追加一行后，下一个事件仍看到三行（cell 是跨事件的状态根）。
    session.dispatch("Add", &[]).unwrap();
    assert_eq!(int(&session, "total"), 3);
    session.dispatch("Count", &[]).unwrap();
    assert_eq!(int(&session, "total"), 3, "the pushed row persists across events");

    // ②：可观测状态只有标量字段。
    let names: Vec<String> = session
        .read_states()
        .unwrap()
        .into_iter()
        .map(|(n, _)| n)
        .collect();
    assert_eq!(names, ["total"], "the list field is not an observable state");
    assert!(session.read_state("rows").unwrap().is_none());

    // ②：以列表字段名做种子，在链接前被拒（列表不能作入口实参）。
    let err = match program.open_session(&[("rows".to_string(), ComponentFieldValue::Int(0))]) {
        Ok(_) => panic!("a list field cannot be seeded"),
        Err(e) => e,
    };
    assert!(
        err.contains("source.age.component-initial-type") && err.contains("`rows`"),
        "the refusal names the field: {err}"
    );
    // 标量字段仍可正常做种子（seed 形参下标不因列表字段错位）。
    let seeded = program
        .open_session(&[("total".to_string(), ComponentFieldValue::Int(9))])
        .unwrap_or_else(|e| panic!("scalar seed: {e}"));
    assert_eq!(int(&seeded, "total"), 9);

    // ⑥：int 字段文本叶可读（显示节点）。
    let mut session = program.open_session(&[]).unwrap();
    session.dispatch("Count", &[]).unwrap();
    assert_eq!(session.read_texts().unwrap(), ["2"]);
}

/// ③④：载荷不可绑定的 handler 具名缺席，其余 handler 照常；带 List 字段的
/// 记录让程序走 Auto profile。
#[test]
fn plan131_unbindable_payload_handler_is_absent_by_name() {
    let program =
        compile(&format!("{ROW}{RECORD_PAYLOAD_SRC}")).unwrap_or_else(|e| panic!("compile: {e}"));
    let msgs: Vec<&str> = program.handlers().iter().map(|h| h.msg.as_str()).collect();
    assert_eq!(msgs, ["Inc"], "`Done` is absent; `Inc` keeps its entry");
    assert_eq!(program.hir_profile, SourceProfile::Auto);
    assert_eq!(
        program.absent_handlers,
        [(
            "Done".to_string(),
            "handler `Done` payload slot #0 carries type `Reply`, which the event lane cannot bind"
                .to_string()
        )]
    );

    let mut session = program.open_session(&[]).unwrap();
    let rejected = match session.dispatch("Done", &[]) {
        Ok(_) => panic!("absent handler refuses"),
        Err(e) => e,
    };
    assert!(
        rejected.starts_with("source.age.component-unsupported:")
            && rejected.contains("payload slot #0 carries type `Reply`"),
        "the refusal names the payload slot and type: {rejected}"
    );
    session.dispatch("Inc", &[]).unwrap();
    assert_eq!(int(&session, "hits"), 1, "the other handler still runs");

    // 对照：载荷记录不含 List 字段——同样缺席，profile 不变。
    let plain = compile(PLAIN_PAYLOAD_SRC).unwrap();
    assert_eq!(plain.hir_profile, SourceProfile::TextRecord);
    assert_eq!(plain.handlers().iter().map(|h| h.msg.as_str()).collect::<Vec<_>>(), ["Inc"]);
    assert_eq!(plain.absent_handlers.len(), 1);
}

/// 负控：列表字段之外的形状仍由字段门具名拒绝（没有顺带放宽）。
#[test]
fn plan131_event_lane_keeps_its_named_refusal_for_other_field_shapes() {
    // 未知类型名。
    let unknown = match compile("widget Bad {\n    msg { Inc }\n    model { var n Mystery = 0 }\n    view { text \"x\" {} }\n    on {\n        .Inc -> {\n            .n = 1\n        }\n    }\n}\n") {
        Ok(_) => panic!("unknown type is refused"),
        Err(e) => e,
    };
    assert!(
        unknown.contains("source.age.component-unsupported")
            && unknown.contains("field `n` is `Mystery`"),
        "{unknown}"
    );
    // 必填记录字段（不是列表）。
    let record = match compile(&format!(
        "{ROW}widget Rec {{\n    msg {{ Inc }}\n    model {{\n        var me Row = Row {{ id: 1, name: \"a\", done: false }}\n    }}\n    view {{ text \"x\" {{}} }}\n    on {{\n        .Inc -> {{\n            .me.id = 2\n        }}\n    }}\n}}\n"
    )) {
        Ok(_) => panic!("a record field is still refused"),
        Err(e) => e,
    };
    // 必填记录字段（不是列表）：记录字面量初值在结构门就被拒（`source.age.structure`），
    // 走不到字段门——两条都是具名拒绝，没有因承载列表而顺带放行。
    assert!(
        record.contains("source.age.structure") || record.contains("source.age.component-unsupported"),
        "a record field is still refused by name: {record}"
    );
}

/// ⑤：事件车道的 f64 cell 读回按位精确。
#[test]
fn plan131_event_lane_reads_back_an_f64_cell_bit_exact() {
    let program = compile(DOUBLE_SRC).unwrap_or_else(|e| panic!("compile: {e}"));
    let mut session = program
        .open_session(&[("c".to_string(), ComponentFieldValue::F64(0.1))])
        .unwrap_or_else(|e| panic!("seed: {e}"));
    session.dispatch("Bump", &[]).unwrap();
    let c = match session.read_state("c").unwrap().unwrap() {
        ComponentFieldValue::F64(v) => v,
        other => panic!("`c` must read back as F64, got {other:?}"),
    };
    assert_eq!(c.to_bits(), (0.1f64 + 0.2f64).to_bits(), "f64 precision, no f32 hop");
    assert_ne!(c.to_bits(), ((0.1f32 + 0.2f32) as f64).to_bits());
}

/// 复审 B2：列表 cell 的事务性。handler 先追加一行再 trap（除零）——旧行保留、
/// 追加的行不留下（列表句柄是共享缓冲，单靠 `global_cells()` 备份恢复不回去）。
#[test]
fn plan131_trapping_handler_leaves_list_cells_unchanged() {
    let src = format!(
        "{ROW}widget Todos {{\n    msg {{ Count, PushThenTrap }}\n    model {{ var total int = 0\n var zero int = 0\n var rows []Row = [Row {{ id: 1, name: \"a\", done: false }}, Row {{ id: 2, name: \"b\", done: true }}] }}\n    view {{ text .total {{}} }}\n    on {{\n        .Count -> {{\n            .total = .rows.len()\n        }}\n        .PushThenTrap -> {{\n            .rows.push(Row {{ id: 3, name: \"c\", done: false }})\n            .total = .rows.len()\n            .total = 1 / .zero\n        }}\n    }}\n}}\n"
    );
    let program = compile(&src).unwrap_or_else(|e| panic!("compile: {e}"));
    let mut session = program.open_session(&[]).unwrap();
    let err = match session.dispatch("PushThenTrap", &[]) {
        Ok(_) => panic!("the division by zero must fail"),
        Err(e) => e,
    };
    assert!(err.contains("did not succeed"), "{err}");
    session.dispatch("Count", &[]).unwrap();
    assert_eq!(
        int(&session, "total"),
        2,
        "the pushed row must not survive a failed dispatch"
    );
}
