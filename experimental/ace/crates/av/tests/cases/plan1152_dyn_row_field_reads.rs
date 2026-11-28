//! PLAN-1152：AGE 包面 handler 里按字符串键读取 `Dyn` 行的值
//! （画廊 `official::{area_chart,bar_chart,line_chart,donut_chart}` 的
//! `for d in .data { for f in .fields { var v = d[f] … } }` 形，
//! `.data` 为裸 `List` 值参数、`.fields` 为 `List<str>`）。
//!
//! T-01 查实（plan-artifacts/plan-1152/replay-debug.log）：
//! `d[f]` 降到 `ObjectGet { base: d (Dyn), key: f }`——`f` 的物化是
//! `.fields` 循环头的 owned 文本元素读（HIR `ListGet`，
//! `List<StrOwned>` 载体）。共享 verify 的 `view-escape` 规则原先只认
//! 字段投影/文本消费，不认这两种消费，于是 16 条同规则诊断卡住画廊
//! index。修复（verify.rs 一处）：AGE 包面（Auto profile +
//! `elem_view_owned`）允许把 owned 文本元素整读成值——`d[f]` 的键读
//! 与 `var color = cs[ci]` 的槽位赋值都是只读副本；门控
//! `elem_view_owned && ordinary_auto`，collections 组件面、纯 Auto 面、
//! 冻结窄面与记录/变体元素保持原拒绝。
//!
//! 判据（可区分错误实现）：
//! ① 形状 1（`var v = d[f]` + `Dyn` 与 int 比较/赋值）按数据取到最大值；
//! ② 形状 2（`var vf float = d[f]`）得到 f32，位模式与数据一致
//!    （`0.1`→`0.1`、`16777217.0`→`16777216`，与 f64 展宽可区分）；
//! ③ 形状 3（`${d[f2]}`）文本与 PLAN-1149 的显示规则一致；
//! ④ 具名边界：键不存在 / 载荷不支持具名陷阱，不是 Infra；
//! ⑤ 既有拒绝不变：记录列表整元素读出仍 `view-escape`；
//!    混合类型记录按变量名取字段的守卫由
//!    `plan1149_mixed_record_fields_still_refuse_at_compile_time` 钉住。

use ace_av::age_package::live_session::{WidgetProgram, WidgetSession};
use ace_av::age_package::{ExecLimits, WidgetViewItem};
use ace_core::source::age_h0::LegacyWidgetAlias;
use ace_core::source::age_package::{compile_age_package_widget_runtime, compile_age_package_with_scenario};
use ace_core::source::packages::{PackageModuleInput, PACKAGES_CAPABILITY};
use ace_core::source::json_ops::JSON_CAPABILITY;

fn caps() -> Vec<String> {
    vec![PACKAGES_CAPABILITY.to_string(), JSON_CAPABILITY.to_string()]
}

fn input(id: &str, source: &str) -> PackageModuleInput {
    PackageModuleInput {
        package: "app".into(),
        version: "1.0.0".into(),
        id: id.into(),
        source: source.into(),
        provider: None,
    }
}

fn compile(source: &str) -> ace_core::source::age_package::AgePackageCompilation {
    compile_age_package_widget_runtime(
        &[input("app", source)],
        "app::app",
        LegacyWidgetAlias::Accept,
        &caps(),
    )
    .unwrap_or_else(|diagnostics| panic!("compile: {diagnostics:?}"))
}

/// 打开会话（`open` 内部派发 `.Init`）并取根视图文本叶。
fn run(source: &str) -> Result<Vec<String>, String> {
    let compiled = compile(source);
    let program = WidgetProgram::prepare(&compiled, "app::app").map_err(|e| format!("{e}"))?;
    let limits = ExecLimits::default();
    let session = program.open(1, &limits).map_err(|e| format!("{e}"))?;
    session
        .package_view(&compiled.description, &compiled.widget_refs, &limits)
        .map_err(|e| format!("{e}"))?
        .into_iter()
        .map(|item| match item {
            WidgetViewItem::Text(text) => Ok(text),
            other => Err(format!("expected text leaves, got {other:?}")),
        })
        .collect()
}

/// V-01 的永久代理：画廊图表形（`fields: List<str>`——1149 的图图形用的是
/// 裸 `List`，元素非 owned，没走过这道墙）连三种 `d[f]` 形状过受检
/// widget 运行时编译。变异检查：回退 verify.rs 的两处放行后本例红
/// （`verify.view-escape` × 形状数）。
#[test]
fn plan1152_gallery_chart_shape_compiles_through_the_checked_widget_runtime() {
    compile(GALLERY_SHAPES);
}

const GALLERY_SHAPES: &str = r#"
widget App {
    msg { Init }
    model {
        var rows List = []
        var fields List<str> = ["v"]
        var out str = ""
    }
    on {
        .Init -> {
            var data = json.parse("[{\"m\":\"a\",\"v\":3},{\"m\":\"b\",\"v\":9}]")
            .rows = data
            var vmax int = 0
            for d in .rows {
                for f in .fields {
                    var v = d[f]
                    if v > vmax { vmax = v }
                }
            }
            var parts List<str> = []
            for d in .rows {
                var vf float = d["v"]
                var name2 = d["m"]
                var first = d["v"]
                parts.push(f"${vf}")
                parts.push(f"${name2} ${first}")
            }
            .out = f"max=${vmax} ${parts[0]} ${parts[1]}"
        }
    }
    view { text .out {} }
}
"#;

/// ①（V-02）：形状 1——`var v = d[f]`，随后 `Dyn` 与 int 比较、
/// `Dyn` 赋给 int 局部，沿用既有单侧 Dyn coerce（resolve.rs 的
/// DYN_TAKE 规则）：`vmax` 等于数据最大值。
#[test]
fn plan1152_a_dynamic_row_read_by_key_feeds_the_int_domain_loop() {
    let source = r#"
widget App {
    msg { Init }
    model {
        var rows List = []
        var fields List<str> = ["v"]
        var out str = ""
    }
    on {
        .Init -> {
            var data = json.parse("[{\"m\":\"a\",\"v\":3},{\"m\":\"b\",\"v\":9},{\"m\":\"c\",\"v\":5}]")
            .rows = data
            var vmax int = 0
            for d in .rows {
                for f in .fields {
                    var v = d[f]
                    if v > vmax { vmax = v }
                }
            }
            .out = f"max=${vmax}"
        }
    }
    view { text .out {} }
}
"#;
    assert_eq!(run(source).unwrap(), ["max=9"]);
}

/// ②（V-03）：形状 2——`var vf float = d[f]` 走 1149 Q3=A 的既有
/// JSON 数值取值；f32 位模式与数据一致（`0.1` 保持 f32 最短显示，
/// `16777217.0` 取到 `16777216`——若被展成 f64 会显示 `16777217`）。
#[test]
fn plan1152_a_dynamic_row_read_into_a_float_annotation_keeps_f32_bits() {
    let source = r#"
widget App {
    msg { Init }
    model {
        var rows List = []
        var fields List<str> = ["w", "m"]
        var out str = ""
    }
    on {
        .Init -> {
            var data = json.parse("[{\"w\":0.1,\"m\":16777217.0}]")
            .rows = data
            var parts List<str> = []
            for d in .rows {
                for f in .fields {
                    var vf float = d[f]
                    parts.push(f"${vf}")
                }
            }
            .out = parts[0] + " " + parts[1]
        }
    }
    view { text .out {} }
}
"#;
    assert_eq!(run(source).unwrap(), ["0.1 16777216"]);
}

/// ③（V-04）：形状 3——`${d[f2]}` 按 1149 的插值显示规则出文本。
#[test]
fn plan1152_a_dynamic_row_read_inside_interpolation_displays_by_value() {
    let source = r#"
widget App {
    msg { Init }
    model {
        var rows List = []
        var fields List<str> = ["v"]
        var out str = ""
    }
    on {
        .Init -> {
            var data = json.parse("[{\"m\":\"a\",\"v\":3},{\"m\":\"b\",\"v\":9},{\"m\":\"c\",\"v\":5}]")
            .rows = data
            var fields2 List<str> = ["v"]
            var body = ""
            for d in .rows {
                for f2 in fields2 {
                    var name2 = d["m"]
                    if body == "" {
                        body = f"${name2} ${d[f2]}"
                    } else {
                        body = body + "\n" + f"${name2} ${d[f2]}"
                    }
                }
            }
            .out = body
        }
    }
    view { text .out {} }
}
"#;
    assert_eq!(run(source).unwrap(), ["a 3\nb 9\nc 5"]);
}

/// ④（V-05a）：键不存在——运行时具名陷阱（PLAN-964 的
/// `av.dyn.object-missing`），不是 Infra。
#[test]
fn plan1152_a_missing_key_in_a_dynamic_row_read_traps_by_name() {
    let source = r#"
widget App {
    msg { Init }
    model {
        var rows List = []
        var out str = ""
    }
    on {
        .Init -> {
            var data = json.parse("[{\"m\":\"a\",\"v\":3}]")
            .rows = data
            for d in .rows {
                var missing = d["nope"]
                .out = f"${missing}"
            }
        }
    }
    view { text .out {} }
}
"#;
    let error = run(source).expect_err("a missing key must not run as an empty value");
    assert!(
        error.contains("ObjectMissing") || error.contains("DynTypeMismatch"),
        "a named trap, got: {error}"
    );
    assert!(!error.contains("Infra") && !error.contains("admission violation"), "{error}");
}

/// ④（V-05b）：键存在但载荷不支持目标位（列表值进 int 比较）——
/// 具名陷阱 `DynTypeMismatch`，不是 Infra。
#[test]
fn plan1152_an_unsupported_payload_in_a_dynamic_row_read_traps_by_name() {
    let source = r#"
widget App {
    msg { Init }
    model {
        var rows List = []
        var out str = ""
    }
    on {
        .Init -> {
            var data = json.parse("[{\"m\":\"a\",\"v\":[1,2]}]")
            .rows = data
            var vmax int = 0
            for d in .rows {
                var v = d["v"]
                if v > vmax { vmax = v }
            }
            .out = f"max=${vmax}"
        }
    }
    view { text .out {} }
}
"#;
    let error = run(source).expect_err("a list payload is not an int");
    assert!(error.contains("DynTypeMismatch"), "a named trap, got: {error}");
    assert!(!error.contains("Infra") && !error.contains("admission violation"), "{error}");
}

/// donut_chart 的第二个被放行形（**场景/检查函数路径**）：`var cs = .colors`
/// 后 `var color = cs[ci]`——把 owned 文本元素整读成值再搬进模型字段
/// （只读副本，槽位赋值不破坏源列表）。检查函数的 lowering 物化裸
/// `ListGet`（见 T-01 的 HIR 转储），正是被放行的那条消费；widget-runtime
/// 路径在 resolve 就走文本克隆（既有准入），所以本例必须走
/// `compile_age_package_with_scenario` 入口才判别得了。变异检查：回退
/// verify.rs 的文本元素整读放行后本例编译红（`verify.view-escape`）。
#[test]
fn plan1152_a_text_element_value_read_compiles_through_the_scenario_check_fn() {
    let source = r##"
widget App (colors: List<str> = ["#111111", "#222222", "#333333"]) {
    msg { Load }
    model {
        var rows List = []
        var out str = ""
        var name str = ""
    }
    on {
        .Load -> {
            var data = json.parse("[{\"m\":\"a\"}]")
            .rows = data
            var cs = .colors
            var k int = cs.len() - 1
            for d in .rows {
                var lv = d["m"]
                var name = lv
                if cs.len() > k {
                    name = cs[k]
                }
                if k == 0 {
                    .out = name
                }
                if k == 1 {
                    .out = name + "!"
                }
            }
        }
    }
    view { text .out {} }
}
"##;
    use ace_core::source::age_component::ComponentScenario;
    compile_age_package_with_scenario(
        &[input("app", source)],
        "app::app",
        LegacyWidgetAlias::Accept,
        &caps(),
        &ComponentScenario { instances: 1, ops: vec![] },
    )
    .unwrap_or_else(|diagnostics| panic!("compile: {diagnostics:?}"));
}

// ⑤（V-06）：既有拒绝不变的守卫是既有永久用例——记录列表整元素**当值绑定**
// （`let whole Note = n` → `source.view-escape`）由
// `plan1146_a_whole_record_view_bound_as_a_value_is_still_rejected` 钉住；
// 混合类型记录按变量名取字段（`is arm type mismatch`）由
// `plan1149_mixed_record_fields_still_refuse_at_compile_time` 钉住。容器
// 写入位的记录元素拷贝（`.saved = .recs[0]`）是包面既有准入（PLAN-1146），
// 不在「整元素读出」的拒绝面内。
//
// 本计划新准入的门控回归由上面的正/负用例承担：ObjectGet 键位准入门控
// `age_eq`、文本元素整读准入门控 `elem_view_owned && ordinary_auto`——
// 回退任一处，正用例红；门控写错（如丢掉 `ordinary_auto`），collections
// 组件面与纯 Auto 面的既有用例（`cargo t ace-source ace-av`）红。
