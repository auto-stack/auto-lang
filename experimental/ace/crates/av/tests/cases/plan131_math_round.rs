//! PLAN-131 T-21：`math.round(f64) -> f64` 受检宿主名合同（组件面事件车道）。
//!
//! 判据（可区分错误实现）：
//! ① 中点远离零：2.5 → 3、-2.5 → -3、1.5 → 2、-1.5 → -2；非中点取近；
//! ② 精度：全程 f64（`0.1 + 0.2` 的 `* 100` 按 f64 舍入，不经 f32 中转）；
//! ③ 签名不匹配：f32 实参（`1.5`）、int 实参、arity 错各是具名拒绝；
//! ④ 未登记宿主名：`math.bogus` 具名拒并点名，不是 `no local named math`；
//! ⑤ 无副作用：`math.round` 不动任何字段。

use ace_av::component_event_sessions::{ComponentEventSessionProgram, ComponentFieldValue};
use ace_core::source::age_h0::LegacyWidgetAlias;

const SRC: &str = "widget Conv {\n    msg { R1, R2 }\n    model { var c double = 0.0d\n var other int = 7 }\n    view { text \"x\" {} }\n    on {\n        .R1 -> {\n            .c = math.round(.c)\n        }\n        .R2 -> {\n            .c = math.round(.c * 100.0d) / 100.0d\n        }\n    }\n}\n";

fn compile(src: &str) -> Result<ComponentEventSessionProgram, String> {
    ComponentEventSessionProgram::compile(src, "plan131.math_round", LegacyWidgetAlias::Accept)
}

fn seeded(seed: f64) -> ace_av::component_event_sessions::ComponentEventSession {
    let program = compile(SRC).unwrap_or_else(|e| panic!("compile: {e}"));
    program
        .open_session(&[("c".to_string(), ComponentFieldValue::F64(seed))])
        .unwrap_or_else(|e| panic!("seed {seed}: {e}"))
}

fn c(session: &ace_av::component_event_sessions::ComponentEventSession) -> f64 {
    match session.read_state("c").unwrap().unwrap() {
        ComponentFieldValue::F64(v) => v,
        other => panic!("`c` must read back as F64, got {other:?}"),
    }
}

fn round_of(seed: f64) -> f64 {
    let mut session = seeded(seed);
    session.dispatch("R1", &[]).unwrap();
    c(&session)
}

/// ①⑤：中点远离零；不动其他字段。
#[test]
fn plan131_math_round_rounds_midpoints_away_from_zero() {
    let cases: [(f64, f64); 10] = [
        (2.5, 3.0),
        (-2.5, -3.0),
        (1.5, 2.0),
        (-1.5, -2.0),
        (0.5, 1.0),
        (-0.5, -1.0),
        (2.4, 2.0),
        (-2.6, -3.0),
        (0.49999999999999994, 0.0),
        (4503599627370495.5, 4503599627370496.0),
    ];
    for (x, want) in cases {
        assert_eq!(round_of(x).to_bits(), want.to_bits(), "math.round({x})");
    }
    // 与旧 VM 的行为参考（`f64::round`）逐位一致的一组采样。
    for x in [
        -9.5,
        -3.75,
        -0.25,
        0.25,
        3.75,
        9.5,
        1e12 + 0.5,
        -1e12 - 0.5,
        -1e300,
        1e300,
    ] {
        assert_eq!(round_of(x).to_bits(), x.round().to_bits(), "matches f64::round at {x}");
    }
    // 零保持符号。
    assert_eq!(round_of(0.0).to_bits(), 0.0f64.to_bits());
    let mut negative_zero = seeded(-0.0);
    negative_zero.dispatch("R1", &[]).unwrap();
    assert_eq!(c(&negative_zero).to_bits(), (-0.0f64).to_bits());
    // ⑤ 无副作用：另一个字段不变。
    assert!(matches!(negative_zero.read_state("other").unwrap(), Some(ComponentFieldValue::Int(7))));
}

/// ②：全程 f64。
#[test]
fn plan131_math_round_keeps_f64_precision() {
    let mut session = seeded(0.1);
    // R2：round(.c * 100) / 100。
    session.dispatch("R2", &[]).unwrap();
    assert_eq!(c(&session).to_bits(), 0.1f64.to_bits(), "0.1 * 100 = 10.000000000000002 → 10 → 0.1");
    let program = compile(SRC).unwrap();
    for (seed, want) in [
        (2.675, 2.68),
        // 1.005 * 100 在 f64 里是 100.49999999999999 → 100 → 1.0。
        (1.005, 1.0),
        (98.6, 98.6),
    ] {
        let mut s = program
            .open_session(&[("c".to_string(), ComponentFieldValue::F64(seed))])
            .unwrap();
        s.dispatch("R2", &[]).unwrap();
        let got = c(&s);
        let reference = ((seed * 100.0f64).round()) / 100.0f64;
        assert_eq!(got.to_bits(), reference.to_bits(), "seed {seed}");
        assert_eq!(got, want, "seed {seed}");
        // f32 中转会把结果改掉。
        let via_f32 = (((seed as f32) * 100.0f32).round() / 100.0f32) as f64;
        assert_ne!(got.to_bits(), via_f32.to_bits(), "seed {seed}");
    }
}

fn refuses(src: &str, needle: &str) {
    match compile(src) {
        Ok(_) => panic!("must be refused: {needle}"),
        Err(e) => assert!(e.contains(needle), "expected `{needle}` in: {e}"),
    }
}

/// ③④：签名不匹配与未登记宿主名各是具名拒绝。
#[test]
fn plan131_math_round_refuses_signature_mismatch_and_unknown_host_names() {
    let with = |rhs: &str| {
        format!("widget Conv {{\n    msg {{ M }}\n    model {{ var c double = 0.0d\n var f float = 0.0 }}\n    view {{ text \"x\" {{}} }}\n    on {{\n        .M -> {{\n            .c = {rhs}\n        }}\n    }}\n}}\n")
    };
    // f32 实参进 f64 形参：具名宽度拒绝，不隐式加宽。
    refuses(&with("math.round(.f)"), "type-mismatch");
    // int 实参。
    refuses(&with("math.round(1 + 1)"), "type-mismatch");
    // arity 错。
    refuses(&with("math.round(1.0d, 2.0d)"), "expects 1 argument(s), found 2");
    // ④ 未登记宿主名：点名。
    let err = match compile(&with("math.bogus(1.0d)")) {
        Ok(_) => panic!("`math.bogus` is not a registered host name"),
        Err(e) => e,
    };
    assert!(
        err.contains("source.import.unresolved")
            && err.contains("`math.bogus` is not a registered host name")
            && err.contains("`math.round`"),
        "{err}"
    );
    assert!(!err.contains("no local named `math`"), "{err}");
}

/// T-21：`double` 字段的不带后缀浮点字面量初值按字段声明类型定型（T-18 漏验；
/// 原版 003 的 `var celsius double = 0.0` 在窗口入口的首错）。
#[test]
fn plan131_double_field_takes_an_unsuffixed_float_literal_init() {
    let src = "widget Conv {\n    msg { M }\n    model { var c double = 0.1\n var f double = 32.0 }\n    view { text \"x\" {} }\n    on {\n        .M -> {\n            .c = .f\n        }\n    }\n}\n";
    let program = compile(src).unwrap_or_else(|e| panic!("compile: {e}"));
    let mut session = program.open_session(&[]).unwrap();
    // 0.1 经 f32 中转会改位模式；按原文解析的 f64 逐位一致。
    let seeded = c(&session);
    assert_eq!(seeded.to_bits(), 0.1f64.to_bits());
    assert_ne!(seeded.to_bits(), (0.1f32 as f64).to_bits());
    session.dispatch("M", &[]).unwrap();
    assert_eq!(c(&session).to_bits(), 32.0f64.to_bits());
}

/// T-22：视图事件位上的入口 lambda 在事件车道上有派发面；绑定 double 字段时键入值
/// 按字段类型作载荷、先写进字段再跑 lambda 体；运算位的不带后缀字面量按 f64 定型。
/// 源形取自原版 003（`oninput: () => {…}`、`* 9.0 / 5.0 + 32.0`）。
#[test]
fn plan131_entry_lambda_inputs_dispatch_and_take_f64_literals_on_operators() {
    let src = "widget Conv {\n    model { var c double = 0.0\n var f double = 32.0 }\n    view {\n        col {\n            input (value: .c) {\n                oninput: () => {.f = math.round((.c * 9.0 / 5.0 + 32.0) * 100.0) / 100.0}\n            }\n            input (value: .f) {\n                oninput: () => {.c = math.round((.f - 32.0) * 5.0 / 9.0 * 100.0) / 100.0}\n            }\n        }\n    }\n}\n";
    let program = compile(src).unwrap_or_else(|e| panic!("compile: {e}"));
    let msgs: Vec<&str> = program.handlers().iter().map(|h| h.msg.as_str()).collect();
    assert_eq!(msgs, ["__age_view_lambda_0", "__age_view_lambda_1"], "each entry lambda is a handler");
    assert_eq!(program.handlers()[0].payload, ["double"], "payload = the bound field's type");
    let mut session = program.open_session(&[]).unwrap();
    let c = |s: &ace_av::component_event_sessions::ComponentEventSession| -> f64 {
        match s.read_state("c").unwrap().unwrap() {
            ComponentFieldValue::F64(v) => v,
            other => panic!("`c` must read back as F64, got {other:?}"),
        }
    };
    let f = |s: &ace_av::component_event_sessions::ComponentEventSession| -> f64 {
        match s.read_state("f").unwrap().unwrap() {
            ComponentFieldValue::F64(v) => v,
            other => panic!("`f` must read back as F64, got {other:?}"),
        }
    };
    session.dispatch("__age_view_lambda_0", &[ComponentFieldValue::F64(100.0)]).unwrap();
    assert_eq!((c(&session), f(&session)), (100.0, 212.0));
    session.dispatch("__age_view_lambda_1", &[ComponentFieldValue::F64(37.0)]).unwrap();
    assert_eq!((c(&session), f(&session)), (2.78, 37.0), "37F -> 2.78C");
    // 字面量按原文解析：9.0 / 5.0 / 32.0 / 100.0 都是 f64 精确值，结果与 f64 运算逐位一致。
    session.dispatch("__age_view_lambda_0", &[ComponentFieldValue::F64(36.6)]).unwrap();
    let expect = ((36.6f64 * 9.0 / 5.0 + 32.0) * 100.0).round() / 100.0;
    assert_eq!(f(&session).to_bits(), expect.to_bits());
    assert_eq!(f(&session), 97.88);
}
