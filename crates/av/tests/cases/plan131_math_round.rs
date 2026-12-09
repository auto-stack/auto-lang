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

/// T-22 裁定范围（用户，2026-11-27）：只有**无后缀十进制浮点字面量**在运算另一侧已是
/// f64 时按原文定型为 f64。显式 f32 字面量、已定型的 f32 值、int 值与 f64 的混宽
/// 运算仍各是具名拒绝。
#[test]
fn plan131_f64_literal_typing_stays_within_the_ratified_scope() {
    let with = |rhs: &str| {
        format!("widget Conv {{\n    msg {{ M }}\n    model {{ var c double = 0.0d\n var f float = 1.5 }}\n    view {{ text \"x\" {{}} }}\n    on {{\n        .M -> {{\n            .c = {rhs}\n        }}\n    }}\n}}\n")
    };
    // 追认范围内：无后缀字面量（f64 在左、在右两侧都成立）。
    compile(&with(".c * 9.0")).unwrap_or_else(|e| panic!("unsuffixed literal beside f64: {e}"));
    compile(&with("100.0 - .c")).unwrap_or_else(|e| panic!("unsuffixed literal beside f64: {e}"));
    let compare = "widget Conv {
    msg { M }
    model { var c double = 0.0d
 var b bool = false }
    view { text \"x\" {} }
    on {
        .M -> {
            .b = .c == 0.0
        }
    }
}
";
    compile(compare).unwrap_or_else(|e| panic!("comparison beside an unsuffixed literal: {e}"));
    // 范围外：显式 f32 字面量。
    for lit in ["9.0f", "9.0f32"] {
        refuses(&with(&format!(".c * {lit}")), "type-mismatch");
    }
    // 范围外：已定型的 f32 值、int 值。
    refuses(&with(".c * .f"), "type-mismatch");
    refuses(&with(".c + 9"), "type-mismatch");
    refuses(&with(".f * 9.0"), "type-mismatch");
}

/// T-22 裁定（用户，2026-11-27）：绑定字段先接收类型正确的值，再执行 lambda。
#[test]
fn plan131_entry_lambda_writes_the_bound_field_before_the_lambda_body() {
    let src = "widget Conv {\n    model { var c double = 1.0d\n var f double = 2.0d }\n    view {\n        input (value: .c) {\n            oninput: () => {.c = .c * 2.0d}\n        }\n    }\n}\n";
    let program = compile(src).unwrap_or_else(|e| panic!("compile: {e}"));
    let mut session = program.open_session(&[]).unwrap();
    session.dispatch("__age_view_lambda_0", &[ComponentFieldValue::F64(21.0)]).unwrap();
    let read = |n: &str| match session.read_state(n).unwrap().unwrap() {
        ComponentFieldValue::F64(v) => v,
        other => panic!("`{n}` must read back as F64, got {other:?}"),
    };
    // 载荷 21 先写进字段，lambda 体看到的是 21（不是声明初值 1），结果是 42。
    assert_eq!(read("c"), 42.0);
    assert_eq!(read("f"), 2.0, "the lambda body alone decides what else changes");
}

/// T-22 裁定范围（复审 S1）：f64 载荷只对入口 lambda 的隐藏 handler 开放；一般
/// handler 的 `double` 载荷仍是具名缺席。
#[test]
fn plan131_f64_payloads_stay_closed_for_declared_handlers() {
    let src = "widget Conv {\n    msg { Take(double) }\n    model { var c double = 0.0d\n var n int = 0 }\n    view { text \"x\" {} }\n    on {\n        .Take(v) -> {\n            .c = v\n        }\n    }\n}\n";
    let program = compile(src).unwrap_or_else(|e| panic!("compile: {e}"));
    assert!(program.handlers().iter().all(|h| h.msg != "Take"), "`Take(double)` stays absent");
    assert_eq!(program.absent_handlers.len(), 1);
}

/// 复审追查出的真问题（已修）：带负号的字面量折叠成 `TypedLit` 后 span 落在**内层**
/// 字面量上，按原文重解析会丢掉负号（曾把 `.c * -9.0` 算成 +9.0）。现在幅值取自
/// 原文、符号取自折叠后的位模式。
#[test]
fn plan131_negated_unsuffixed_literal_keeps_its_sign() {
    let with = |model: &str, rhs: &str| {
        format!("widget Conv {{
    msg {{ M }}
    model {{ {model} }}
    view {{ text \"x\" {{}} }}
    on {{
        .M -> {{
            .c = {rhs}
        }}
    }}
}}
")
    };
    // `seed = None`：不覆盖声明初值（初值用例）。
    let run = |src: &str, seed: Option<f64>| -> f64 {
        let program = compile(src).unwrap_or_else(|e| panic!("compile: {e}"));
        let seeds = seed
            .map(|v| vec![("c".to_string(), ComponentFieldValue::F64(v))])
            .unwrap_or_default();
        let mut session = program.open_session(&seeds).unwrap();
        session.dispatch("M", &[]).unwrap();
        c(&session)
    };
    let model = "var c double = 1.0d";
    assert_eq!(run(&with(model, ".c * -9.0"), Some(1.0)), -9.0);
    assert_eq!(run(&with(model, ".c + (-1.5)"), Some(1.0)), -0.5);
    assert_eq!(run(&with(model, ".c * 9.0"), Some(-2.0)), -18.0);
    assert_eq!(run(&with(model, "(.c - 2.0) * 9.0"), Some(1.0)), -9.0);
    // 范围边界：两个字面量先相乘得到的是**已定型的 f32 值**，再与 f64 运算仍拒绝。
    refuses(&with(model, ".c - 2.0 * 9.0"), "type-mismatch");
    // 负的不带后缀初值同理按声明类型定型（保留负号）。
    let neg_init = run(&with("var c double = -1.5", ".c * 1.0"), None);
    assert_eq!(neg_init.to_bits(), (-1.5f64).to_bits());
    let neg_init_suff = run(&with("var c double = -0.1", ".c * 1.0"), None);
    assert_eq!(neg_init_suff.to_bits(), (-0.1f64).to_bits(), "no f32 hop on the negative init");
    // 范围不变：int 取负与 f64 运算仍是具名拒绝。
    refuses(&with(model, ".c * -2"), "type-mismatch");
}

/// PLAN-1190 (T-04b): AGE package face `auto.math.round.v1 (f64) -> f64` on AV
/// matches the component-face contract (midpoint away from zero, `-0.0`
/// preservation, 003-converter temperature formula, and wrong-width/arity rejection).
#[test]
fn plan1190_age_package_math_round_av_matches_f64_contract() {
    use ace_av::age_package::{live_session::WidgetProgram, ExecLimits};
    use ace_core::source::age_h0::LegacyWidgetAlias;
    use ace_core::source::age_package::compile_age_package_widget_runtime;
    use ace_core::source::packages::{PackageModuleInput, PACKAGES_CAPABILITY};
    const SRC: &str = "widget Conv {\n    model {\n        var x double = 0.0\n        var c double = 0.0\n        var f double = 32.0\n        var out double = 0.0\n    }\n    view {\n        col {\n            input (value: .x) { oninput: () => { .out = math.round(.x) } }\n            input (value: .c) { oninput: () => { .f = math.round((.c * 9.0 / 5.0 + 32.0) * 100.0) / 100.0 } }\n            input (value: .f) { oninput: () => { .c = math.round((.f - 32.0) * 5.0 / 9.0 * 100.0) / 100.0 } }\n        }\n    }\n}\n";
    let units = vec![PackageModuleInput {
        package: "app".into(),
        version: "1.0.0".into(),
        id: "app".into(),
        source: SRC.into(),
        provider: None,
    }];
    let compiled = compile_age_package_widget_runtime(
        &units,
        "app::app",
        LegacyWidgetAlias::Accept,
        &[PACKAGES_CAPABILITY.into()],
    )
    .unwrap_or_else(|ds| panic!("AV package math.round compile failed: {ds:?}"));
    let program = WidgetProgram::prepare(&compiled, "app::app").unwrap();
    let limits = ExecLimits::default();
    let session = program.open(1, &limits).unwrap();
    let read_f64 = |name: &str| -> f64 {
        let states = session.scalar_states().unwrap();
        match states.into_iter().find(|(k, _)| k == name) {
            Some((_, ComponentFieldValue::F64(v))) => v,
            other => panic!("expected F64 for `{name}`, got {other:?}"),
        }
    };
    for (input, want) in [
        (2.5_f64, 3.0_f64),
        (-2.5_f64, -3.0_f64),
        (-0.25_f64, -0.0_f64),
        (0.25_f64, 0.0_f64),
        (f64::from_bits(0x3fdfffffffffffff), 0.0_f64),
        (1e15 + 0.5, 1e15 + 1.0),
    ] {
        session
            .dispatch("__age_view_lambda_0", &[ComponentFieldValue::F64(input)], &limits)
            .unwrap();
        let got = read_f64("out");
        assert_eq!(
            got.to_bits(),
            want.to_bits(),
            "AV package math.round({input}) bit-exact mismatch: got={got} want={want}"
        );
    }
    session
        .dispatch("__age_view_lambda_1", &[ComponentFieldValue::F64(36.6)], &limits)
        .unwrap();
    assert_eq!(read_f64("f").to_bits(), 97.88_f64.to_bits(), "36.6 C -> 97.88 F");
    session
        .dispatch("__age_view_lambda_2", &[ComponentFieldValue::F64(98.6)], &limits)
        .unwrap();
    assert_eq!(read_f64("c").to_bits(), 37.0_f64.to_bits(), "98.6 F -> 37.0 C");
}
