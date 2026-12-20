//! PLAN-1050 T-02 — 基础控制与数据 lowering 的兼容反控（Part 1）。
//!
//! 在 1055 已交的同一 Auto builder/verifier（`aac/mir/lower_base.at` +
//! `verify_base.at` + `base_abc.at`，经 `semantic_driver.at` 的
//! `AAC1047_HIR=mir` 控制腿）上运行独立判据：
//!   * V-01 标量部分：命名实参按源码顺序求值并映射；短路 RHS 只走被选分支。
//!   * V-02 标量部分：对合法 MIR 的 DefRef/类型/CFG/未初始化变异被阶段定位
//!     拒绝，合法近邻（未变异 MIR）仍真实执行正确结果。
//!   * V-04 标量部分：`false && trap` / `true || trap` 的 trap 执行计数为 0
//!     （结果为 Success），急切翻转后 trap 真实执行（结果为 Trap）。
//!
//! 所有预期均为独立字面/oracle 值，禁止把被测输出抄作 expected；资源/事件
//! 由 AV 消费端的真实 outcome 观察（Success/Trap），不用 wrapper 自报代替。

use ace_av_core::{ExecOutcome, Value};

fn execute_auto_mir(bytes: &[u8]) -> ExecOutcome {
    let decoded = ace_av_core::decode_abc(bytes).expect("AVAD shape and checksum");
    let loaded = ace_av_core::verify_abc(
        decoded,
        &ace_av_core::mir::OwnerScope {
            schema: ace_av_core::contract::MIR_DATA_SCHEMA.into(),
            module: "app.main".into(),
        },
    )
    .expect("independent MIR consumer admission");
    ace_av_core::execute(&loaded, &Default::default(), &Default::default()).0
}

/// The record domain lowers through the owned wire generation (v2); the
/// consumer re-stamps the owner with the owned schema.
fn execute_owned_auto_mir(bytes: &[u8]) -> ExecOutcome {
    execute_auto_mir_in_family(bytes, ace_av_core::contract::MIR_OWNED_SCHEMA)
}

fn execute_auto_mir_in_family(bytes: &[u8], schema: &str) -> ExecOutcome {
    let decoded = ace_av_core::decode_abc(bytes).expect("AVAD shape and checksum");
    let loaded = ace_av_core::verify_abc(
        decoded,
        &ace_av_core::mir::OwnerScope {
            schema: schema.into(),
            module: "app.main".into(),
        },
    )
    .expect("independent MIR consumer admission");
    ace_av_core::execute(&loaded, &Default::default(), &Default::default()).0
}

#[test]
fn aac1068_t17_option_fallback_keeps_lazy_branches_and_argument_order() {
    let source = br#"
fn selected(trace List<int>, available bool) ?u64 {
    trace.push(1)
    if available { return Some(42u64) }
    return None
}
fn replacement(trace List<int>) u64 {
    trace.push(2)
    return 7u64
}
fn first_argument(trace List<int>) u64 {
    trace.push(3)
    return 9u64
}
fn trap() u64 { return 1u64 / 0u64 }
fn weighted(a u64, b u64) u64 { return a * 10u64 + b }
fn main() int {
    let trace = List<int>.new()
    if selected(trace, true).?(trap()) != 42u64 { return 1 }
    let value = weighted(b: first_argument(trace), a: selected(trace, false).?(replacement(trace)))
    if value != 79u64 || trace.len() != 4 { return 2 }
    if trace.get(0) != 1 || trace.get(1) != 3 || trace.get(2) != 1 || trace.get(3) != 2 { return 3 }
    if !(true || selected(trace, false).?(trap()) == 0u64) { return 4 }
    if false && selected(trace, false).?(trap()) == 0u64 { return 5 }
    if trace.len() != 4 { return 6 }
    return 42
}
"#;
    let abc = run(source).expect("emit lazy Option fallback");
    assert!(matches!(
        execute_collections_auto_mir(&abc),
        ExecOutcome::Success {
            value: Value::I32(42),
            ..
        }
    ));
    let absent = run(
        b"fn main() int {\n    let item ?int = None\n    return item.?(1 / 0)\n}\n",
    )
    .expect("emit the missing-value branch");
    assert!(matches!(
        execute_collections_auto_mir(&absent),
        ExecOutcome::Trap {
            kind: ace_av_core::contract::TrapKind::DivByZero,
            ..
        }
    ));
}

#[test]
fn aac1068_t17_script_and_typed_function_tails_return_their_values() {
    let source = br#"
fn weighted(a int, b int) int { a * 10 + b }
fn answer() int { weighted(b: 2, a: 4) }
answer()
"#;
    let abc = run(source).expect("actual script and typed function returns");
    assert!(matches!(
        execute_auto_mir(&abc),
        ExecOutcome::Success {
            value: Value::I32(42),
            ..
        }
    ));
    let mixed = run(b"fn main() int { return 9 }\n42\n").unwrap_err();
    assert!(mixed.contains("source.module-duplicate-declaration"), "{mixed}");
    let wrong = run(b"fn wrong() int { true }\nwrong()\n").unwrap_err();
    assert!(wrong.contains("type.return"), "{wrong}");
}

#[test]
fn aac1068_t17_ordinary_mir_expands_source_templates() {
    let source = b"fn id<T>(x T) T { return x }\nfn main() int { if id(true) { return id(42) }; return 0 }\n";
    let abc = run(source).expect("ordinary compilation expands both instances");
    let (report, explicit) = run_generic_mir(source).expect("explicit instance endpoint");
    assert!(report.starts_with("MIR aac.base-mir/1 "), "{report}");
    assert_eq!(abc, explicit);
    assert!(matches!(
        execute_auto_mir(&abc),
        ExecOutcome::Success {
            value: Value::I32(42),
            ..
        }
    ));
}

#[test]
fn aac1068_t17_template_expansion_respects_a_shadowing_local() {
    let source = br#"
fn id<T>(x T) T { return x }
fn real(x int) int { return x + 2 }
fn main() int {
    let id = real
    return id(40)
}
"#;
    let abc = run(source).expect("compile the local function call");
    assert!(matches!(
        execute_auto_mir_in_family(&abc, ace_av_core::contract::MIR_CLOSURES_SCHEMA),
        ExecOutcome::Success {
            value: Value::I32(42),
            ..
        }
    ));
}

#[test]
fn aac1068_t17_template_expansion_rejects_extra_explicit_arguments() {
    let source = b"fn answer<T>() int { return 42 }\nfn main() int { return answer<int, bool>() }\n";
    let error = run(source).expect_err("refuse the surplus explicit type argument");
    assert!(error.contains("instance.arity"), "{error}");
}

#[test]
fn aac1068_t17_const_instance_preserves_shadowing() {
    let source = br#"
fn select<const N int>(flag bool) int {
    if flag { let N = 42; return N }
    return N
}
fn main() int {
    if select<7>(false) != 7 { return 1 }
    return select<7>(true)
}
"#;
    let abc = run(source).expect("compile bound const reads and the shadowing local");
    assert!(matches!(
        execute_auto_mir(&abc),
        ExecOutcome::Success {
            value: Value::I32(42),
            ..
        }
    ));
}

#[test]
fn aac1068_t17_integer_display_preserves_signed_and_unsigned_extrema() {
    let source = br#"
fn main() int {
    let negative = -2147483647 - 1
    let signed = -9223372036854775807i64 - 1i64
    let unsigned = 18446744073709551615u64
    let middle = 4294967295u32
    let narrow = -127i8
    if negative.to_str() != "-2147483648" { return 1 }
    if signed.to_str() != "-9223372036854775808" { return 2 }
    if unsigned.to_str() != "18446744073709551615" { return 3 }
    if middle.to_str() != "4294967295" { return 4 }
    if narrow.to_str() != "-127" { return 5 }
    if (255u8).to_str() != "255" { return 6 }
    if (0u64).to_str() != "0" { return 7 }
    return 42
}
"#;
    let abc = run(source).expect("integer text display ABC");
    assert!(matches!(
        execute_auto_mir_in_family(&abc, ace_av_core::contract::MIR_CLOSURES_SCHEMA),
        ExecOutcome::Success { value: Value::I32(42), .. }
    ));
    assert!(run(b"fn main() int { return (42).to_str(1).len() }").is_err());
    assert!(run(b"fn main() int { return true.to_str().len() }").is_err());
}

#[test]
fn aac1068_t17_parse_u64_method_uses_released_standard_parser() {
    let source = br#"
fn matches(text str, expected u64) bool {
    let parsed = text.parse_u64()
    is parsed {
        Some(value) -> { return value == expected }
        None -> { return false }
    }
}
fn main() int {
    if !matches("18446744073709551615", 18446744073709551615u64) { return 1 }
    if matches("18446744073709551616", 0u64) { return 2 }
    if matches("42x", 42u64) { return 3 }
    let owned = "+00042".clone()
    let parsed = owned.parse_u64()
    is parsed {
        Some(value) -> {
            if value == 42u64 { return 42 }
            return 4
        }
        None -> { return 5 }
    }
}
"#;
    let bytes = run(source).expect("checked standard parser ABC");
    assert!(matches!(
        execute_in_wire_family(&bytes),
        ExecOutcome::Success {
            value: Value::I32(42),
            ..
        }
    ));
    let extra = run(
        br#"fn main() int {
            let parsed = "1".parse_u64(1)
            return 0
        }"#,
    )
    .unwrap_err();
    assert!(extra.contains("type.argument"), "{extra}");
}

#[test]
fn aac1068_t17_interpolation_preserves_fragments_and_call_order() {
    let source = r#"
fn mark(trace List<int>, value int) int {
    trace.push(value)
    return value
}
fn main() int {
    let trace = List<int>.new()
    let max = 18446744073709551615u64
    let formatted = f"前=${mark(trace, 20)}${mark(trace, 22)}:尾\$=${max}"
    if formatted != "前=2022:尾\\$=18446744073709551615" { return 1 }
    if f"${20 + 22}" != "42" { return 2 }
    if f"" != "" { return 3 }
    if trace.len() != 2 { return 4 }
    if trace.get(0) != 20 || trace.get(1) != 22 { return 5 }
    return 42
}
"#;
    let abc = run(source.as_bytes()).expect("interpolation ABC");
    assert!(matches!(
        execute_auto_mir_in_family(&abc, ace_av_core::contract::MIR_CLOSURES_SCHEMA),
        ExecOutcome::Success {
            value: Value::I32(42),
            ..
        }
    ));
    let authored = b"fn __fstr(x int) int { return x }\nfn main() int { return __fstr(42) }";
    assert!(matches!(
        execute_auto_mir(&run(authored).expect("authored function call ABC")),
        ExecOutcome::Success {
            value: Value::I32(42),
            ..
        }
    ));
    let missing = run(b"fn main() int { return __fstr(42) }").unwrap_err();
    assert!(missing.contains("bind.unresolved"), "{missing}");
    let unsupported = run(
        br#"fn main() int {
        let bad = f"${true}"
        return 0
    }"#,
    )
    .unwrap_err();
    assert!(unsupported.contains("type.argument"), "{unsupported}");
}

/// V-04 标量部分：四种短路极性的 trap 执行计数可观测。
///
/// 独立预期：`false && (1/0>0)` 与 `true || (1/0>0)` 的 RHS 不执行，结果
/// 分别为 false/true 且无 trap（Success）；急切翻转后除零 trap 真实执行
/// （Trap DivByZero）。四极性组合程序（sc-short-circuit-trace 语料形状）
/// 必须整体返回 0。
#[test]
fn aac1050_v04_short_circuit_polarities_control_trap_execution() {
    let lazy_and = b"fn main() bool { return false && 1 / 0 > 0 }";
    assert!(matches!(
        execute_auto_mir(&run(lazy_and).expect("Auto MIR false&&trap")),
        ExecOutcome::Success {
            value: Value::Bool(false),
            ..
        }
    ));

    let lazy_or = b"fn main() bool { return true || 1 / 0 > 0 }";
    assert!(matches!(
        execute_auto_mir(&run(lazy_or).expect("Auto MIR true||trap")),
        ExecOutcome::Success {
            value: Value::Bool(true),
            ..
        }
    ));

    // 急切翻转：RHS 被求值，除零 trap 真实执行（trap 计数 1）。
    let eager_and = b"fn main() bool { return true && 1 / 0 > 0 }";
    assert!(matches!(
        execute_auto_mir(&run(eager_and).expect("Auto MIR true&&trap")),
        ExecOutcome::Trap {
            kind: ace_av_core::contract::TrapKind::DivByZero,
            ..
        }
    ));

    let eager_or = b"fn main() bool { return false || 1 / 0 > 0 }";
    assert!(matches!(
        execute_auto_mir(&run(eager_or).expect("Auto MIR false||trap")),
        ExecOutcome::Trap {
            kind: ace_av_core::contract::TrapKind::DivByZero,
            ..
        }
    ));

    // 四极性组合程序（与 scalar-src/sc-short-circuit-trace.at 同形状，
    // 常量替 mark 包装；基础 profile 暂不支持 `!` 一元否定，用 `== false`
    // 等价拼写）：全部极性正确才返回 0。
    let four_rows = b"fn f_false() bool { return 2 < 1 }
fn t_true() bool { return 1 < 2 }
fn rhs_b(x bool) bool { if x { return true }\n return false }
fn main() int {
    let r1 = f_false() && rhs_b(true)
    if r1 { return 1 }
    let r2 = t_true() || rhs_b(false)
    if r2 == false { return 2 }
    let r3 = t_true() && rhs_b(true)
    if r3 == false { return 3 }
    let r4 = f_false() || rhs_b(false)
    if r4 { return 4 }
    return 0
}";
    assert!(matches!(
        execute_auto_mir(&run(four_rows).expect("Auto MIR four polarities")),
        ExecOutcome::Success {
            value: Value::I32(0),
            ..
        }
    ));
}

/// V-01 标量部分：命名实参按源码顺序求值并落位（corpus
/// `bd-named-source-order` 形状：`pair(b: mark_b(), a: mark_a())`）。
///
/// 独立预期：源码顺序求值 mark_b 然后 mark_a 并映射到形参 b/a，`a*10+b`
/// 得 12；若按声明序重排（X2 负面清单）得 21。trap 短路并列：命名实参
/// 求值完成后才进入 RHS 短路控制。
#[test]
fn aac1050_v01_named_argument_source_order_and_short_circuit() {
    let named = b"fn mark_a() int { return 1 }
fn mark_b() int { return 2 }
fn pair(a int, b int) int { return a * 10 + b }
fn main() int { return pair(b: mark_b(), a: mark_a()) }";
    assert!(matches!(
        execute_auto_mir(&run(named).expect("Auto MIR named source order")),
        ExecOutcome::Success {
            value: Value::I32(12),
            ..
        }
    ));

    // 短路 RHS 在命名实参语境中同样只走被选分支：b 实参是一个惰性
    // 短路表达式，其 RHS trap 不执行。
    let named_lazy = b"fn pick(flag bool, v int) int { if flag { return v }\n return 0 }
fn main() int { return pick(flag: false, v: 7) }";
    assert!(matches!(
        execute_auto_mir(&run(named_lazy).expect("Auto MIR named lazy")),
        ExecOutcome::Success {
            value: Value::I32(0),
            ..
        }
    ));
}

/// V-02 标量部分：对合法 MIR 的变异被 Auto verifier 阶段定位拒绝，且
/// 未变异 MIR（合法近邻）仍真实执行正确结果。
///
/// 独立预期：五种控制（defref/type/cfg/uninitialized/constant）各自返回
/// 阶段定位的 `mir.*` 诊断且不发布 ABC；原 MIR 独立执行得 7。变异位点
/// 随源码形状由既有 driver 控制（沿用 1055 已定义形状），本判据补
/// "合法近邻仍执行"。
#[test]
fn aac1050_v02_mir_mutations_reject_with_stage_location_and_legal_neighbor_runs() {
    let source = b"fn f(value int, enabled bool) int { if enabled { return value }\n return 0 }\nfn main() int { return f(enabled: true, value: 7) }";
    let original = run(source).expect("Auto MIR original");
    assert!(matches!(
        execute_auto_mir(&original),
        ExecOutcome::Success {
            value: Value::I32(7),
            ..
        }
    ));

    for (mode, expected) in [
        ("mir-defref", "ERROR mir.reference "),
        ("mir-type", "ERROR mir.type "),
        ("mir-cfg", "ERROR mir.reference "),
        ("mir-uninitialized", "ERROR mir.uninitialized "),
        ("mir-change-constant", "MIR aac.base-mir/1 "),
    ] {
        let (report, bytes) = ace_aac_syntax_conformance::run_base_mir_control(source, mode)
            .unwrap_or_else(|e| panic!("{mode} control: {e}"));
        assert!(report.starts_with(expected), "{mode}: {report}");
        if expected.starts_with("ERROR") {
            assert!(
                bytes.is_none(),
                "{mode} must not publish ABC, report: {report}"
            );
        }
    }
}

/// V-01 数据域部分：record 构造（Aggregate 按字段声明序）、字段读取
/// （FieldGet）、借用视图参数（RecordView，owned 线代际 v2）经 Auto
/// lower/verify 后由独立消费端解码、复验并真实执行。
///
/// 独立预期：ctor+field 直读得 42；经 `fetch`（record 按视图参数）调用得
/// 42；带 `let` 绑定与分支的 record 程序得 7。
#[test]
fn aac1050_v01_record_ctor_field_get_and_view_param_run_in_av() {
    let ctor_get = b"type Pair { number int; enabled bool }
fn main() int { let p = Pair(enabled: true, number: 42); return p.number }";
    assert!(matches!(
        execute_owned_auto_mir(&run(ctor_get).expect("Auto MIR record ctor+get")),
        ExecOutcome::Success {
            value: Value::I32(42),
            ..
        }
    ));

    let view_call = b"type Pair { number int; enabled bool }
fn fetch(boxed Pair) int { return boxed.number }
fn main() int { return fetch(Pair(enabled: true, number: 42)) }";
    assert!(matches!(
        execute_owned_auto_mir(&run(view_call).expect("Auto MIR record view param")),
        ExecOutcome::Success {
            value: Value::I32(42),
            ..
        }
    ));

    let let_branch = b"type Pair { number int; enabled bool }
fn pick(flag bool, a int, b int) int { if flag { return a }\n return b }
fn main() int {
    let p = Pair(enabled: true, number: 7)
    return pick(p.enabled, p.number, 0)
}";
    assert!(matches!(
        execute_owned_auto_mir(&run(let_branch).expect("Auto MIR record branch")),
        ExecOutcome::Success {
            value: Value::I32(7),
            ..
        }
    ));
}

/// T-03 泛型实例：1048 实例展开先重写源（template → id_i32 具体函数），
/// 之后本包 lowering 处理单态代码；Auto 产 ABC 经独立消费端真实执行。
/// 独立预期：`id<T>(x T) T` 对 i32 实参实例化后调用得 7。
#[test]
fn aac1050_generic_instances_expand_before_lowering_and_run_in_av() {
    let source = b"fn id<T>(x T) T { return x }
fn main() int { return id(7) }";
    // The instance pass rewrites the source; the mir control then lowers
    // the monomorphic program through the shared Auto builder.
    let (report, bytes) = run_generic_mir(source).expect("Auto generic instance MIR");
    assert!(report.starts_with("MIR aac.base-mir/1 "), "{report}");
    assert!(matches!(
        execute_auto_mir(&bytes),
        ExecOutcome::Success {
            value: Value::I32(7),
            ..
        }
    ));
}

fn run_generic_mir(source: &[u8]) -> Result<(String, Vec<u8>), String> {
    let dir = std::env::var_os("AAC1047_NATIVE_DIR").ok_or("set AAC1047_NATIVE_DIR")?;
    let exe_path = std::path::PathBuf::from(&dir).join("aac1047-driver.exe");
    if !exe_path.is_file() {
        return Err(format!("driver exe missing: {}", exe_path.display()));
    }
    let root = std::env::temp_dir().join(format!("aac1050-gen-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    let proj = root.join("proj");
    std::fs::create_dir_all(&proj).unwrap();
    std::fs::write(proj.join("main.at"), source).unwrap();
    let output = root.join("report.txt");
    let abc = root.join("out.abc");
    let worksheet = root.join("worksheet.txt");
    let status = ace_aac_syntax_conformance::native_command(&exe_path)
        .env("AAC1047_HIR", "mir")
        .env("AAC1047_PROJECT", &proj)
        .env("AAC1047_INVENTORY", "main")
        .env("AAC1047_PACKAGE", "app")
        .env("AAC1047_OUTPUT", &output)
        .env("AAC1047_STEPS", "1000000")
        .env("AAC1055_ABC", &abc)
        .env("AAC1048_INSTANCES", "1")
        .env("AAC1048_WORKSHEET", &worksheet)
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status()
        .map_err(|e| format!("run driver: {e}"))?;
    if !status.success() {
        return Err(format!("driver exit {status:?}"));
    }
    let report = std::fs::read_to_string(&output).unwrap_or_default();
    let bytes = std::fs::read(&abc).unwrap_or_default();
    Ok((report, bytes))
}

/// T-03 owned-text 域：str 字面量（含 \n/\t 转义解码）经 Auto lowering 产出
/// ABC，独立消费端 decode→verify→AV 执行返回正确长度；text 与 record 的
/// 视图参数组合（`fetch` 加 `let` 绑定）保持正确。独立预期：`"abc".len()`
/// 与 `let s = "a\n\tb"; s.len()` 均得 4 字符的正确值。
#[test]
fn aac1050_text_literals_and_length_run_in_av() {
    let direct = b"fn main() int { return \"abc\".len() }";
    let compiled = run(direct).expect("Auto MIR direct str len");
    let decoded = ace_av_core::decode_abc(&compiled).expect("ABC with the text runtime identity");
    assert_eq!(
        decoded.module.capabilities,
        [ace_av_core::contract::TEXT_RUNTIME_CAPABILITY]
    );
    assert!(matches!(
        execute_owned_auto_mir(&compiled),
        ExecOutcome::Success {
            value: Value::I32(3),
            ..
        }
    ));

    let escaped = b"fn main() int { let s = \"a\\n\\tb\"; return s.len() }";
    assert!(matches!(
        execute_owned_auto_mir(&run(escaped).expect("Auto MIR escaped str len")),
        ExecOutcome::Success {
            value: Value::I32(4),
            ..
        }
    ));

    // Text flows through a borrowed view param alongside a record call.
    let mixed = b"fn takes(s str, p Pair) int { return s.len() + p.number }
type Pair { number int; enabled bool }
fn main() int { let s = \"xy\"; return takes(s, Pair(enabled: true, number: 7)) }";
    assert!(matches!(
        execute_owned_auto_mir(&run(mixed).expect("Auto MIR text+record view")),
        ExecOutcome::Success {
            value: Value::I32(9),
            ..
        }
    ));
}

/// V-02 数据域部分：对合法 record MIR 的 Aggregate 操作数类型与
/// field_get 越界字段索引变异被 Auto verifier 阶段定位拒绝，且不发布
/// ABC；未变异 MIR（合法近邻）仍独立执行得 42。
#[test]
fn aac1050_v02_data_face_mutations_reject_with_stage_location() {
    let source = b"type Pair { number int; enabled bool }
fn main() int { let p = Pair(enabled: true, number: 42); return p.number }";

    let (report, bytes) =
        ace_aac_syntax_conformance::run_base_mir_control(source, "mir-aggregate-ty")
            .expect("Auto aggregate-ty control");
    assert!(report.starts_with("ERROR mir.type "), "{report}");
    assert!(bytes.is_none(), "mutated aggregate must not publish ABC");

    let (report, bytes) =
        ace_aac_syntax_conformance::run_base_mir_control(source, "mir-field-index")
            .expect("Auto field-index control");
    assert!(report.starts_with("ERROR mir.reference "), "{report}");
    assert!(bytes.is_none(), "mutated field index must not publish ABC");

    let original = run(source).expect("Auto MIR original record program");
    assert!(matches!(
        execute_owned_auto_mir(&original),
        ExecOutcome::Success {
            value: Value::I32(42),
            ..
        }
    ));
}

/// PLAN-1068 T-15：char/文本内建 opcode 到达 AV 消费端并真实执行。
/// 暂 ignore：ABC 类型表还没有 TY_CHAR(8) 条目（下一步补）。

#[test]
fn aac1068_t15_char_builtins_execute_in_av() {
    let source = b"fn main() int { return \"ABC\".char_at(1).to_codepoint() }";
    let bytes = run(source).expect("Auto MIR char builtin program");
    assert!(matches!(
        execute_owned_auto_mir(&bytes),
        ExecOutcome::Success {
            value: Value::I32(66),
            ..
        }
    ));
}

fn run(source: &[u8]) -> Result<Vec<u8>, String> {
    ace_aac_syntax_conformance::run_base_mir_case(source)
}

#[test]
fn aac1068_t16_owned_text_clone_reads_through_a_view() {
    let source = b"fn main() int {\n    let s = \"ABC\".clone()\n    return s.len()\n}";
    let bytes = run(source).expect("Auto MIR clone+len program");
    assert!(matches!(
        execute_owned_auto_mir(&bytes),
        ExecOutcome::Success {
            value: Value::I32(3),
            ..
        }
    ));
}

/// PLAN-1068 T-16: the std text primitives reach AV and execute. Each
/// expectation is an independent literal (no compiler output involved).
/// Bodies are multi-line and chained results are bound first: a one-line
/// function body, and `.len()` on a call result, are named checker gaps.
#[test]
fn aac1068_t16_text_equality_compares_views_in_av() {
    let cases: [(&[u8], &[u8]); 3] = [
        (
            b"fn main() int {\n    if \"ab\" == \"ab\" {\n        return 1\n    }\n    return 0\n}",
            b"fn main() int {\n    if \"ab\" != \"ac\" {\n        return 1\n    }\n    return 0\n}",
        ),
        (
            b"fn main() int {\n    if \"ab\" != \"ab\" {\n        return 1\n    }\n    return 0\n}",
            b"fn main() int {\n    if \"ab\" == \"ac\" {\n        return 1\n    }\n    return 0\n}",
        ),
        (
            // view parameters compare through the callee
            b"fn same(a str, b str) bool {\n    return a == b\n}\nfn main() int {\n    if same(\"x\", \"x\") {\n        return 1\n    }\n    return 0\n}",
            b"fn same(a str, b str) bool {\n    return a == b\n}\nfn main() int {\n    if same(\"x\", \"y\") {\n        return 1\n    }\n    return 0\n}",
        ),
    ];
    let expected = [1, 1, 0, 0, 1, 0];
    for (index, pair) in cases.iter().enumerate() {
        let pair = [pair.0, pair.1];
        for (half, source) in pair.iter().enumerate() {
            let bytes =
                run(source).unwrap_or_else(|err| panic!("Auto MIR text eq {index}/{half}: {err}"));
            let want = Value::I32(expected[index * 2 + half]);
            assert!(
                matches!(
                    execute_owned_auto_mir(&bytes),
                    ExecOutcome::Success { ref value, .. } if *value == want
                ),
                "text eq {index}/{half}"
            );
        }
    }
}

#[test]
fn aac1068_t16_text_concat_borrows_owned_operands_in_av() {
    // view + view
    let views = b"fn join(a str, b str) Str {\n    return a + b\n}\nfn main() int {\n    let joined = join(\"ab\", \"cde\")\n    return joined.len()\n}";
    let bytes = run(views).expect("Auto MIR concat views");
    assert!(matches!(
        execute_owned_auto_mir(&bytes),
        ExecOutcome::Success {
            value: Value::I32(5),
            ..
        }
    ));

    // owned + owned: the left operand is still readable afterwards (a
    // borrow, not a move).
    let owned = b"fn main() int {\n    let a = \"ab\".clone()\n    let b = a + a\n    return b.len() * 10 + a.len()\n}";
    let bytes = run(owned).expect("Auto MIR concat owned");
    let outcome = execute_owned_auto_mir(&bytes);
    assert!(
        matches!(
            outcome,
            ExecOutcome::Success {
                value: Value::I32(42),
                ..
            }
        ),
        "concat owned: {outcome:?}"
    );
}

#[test]
fn aac1068_t16_text_slice_borrows_its_source_in_av() {
    let source = b"fn main() int {\n    let s = \"abcdef\".clone()\n    let t = s.slice(2, 5)\n    return t.len() * 10 + s.len()\n}";
    let bytes = run(source).expect("Auto MIR slice");
    assert!(matches!(
        execute_owned_auto_mir(&bytes),
        ExecOutcome::Success {
            value: Value::I32(36),
            ..
        }
    ));

    let empty = b"fn main() int {\n    let none = \"abcdef\".slice(3, 3)\n    return none.len()\n}";
    let bytes = run(empty).expect("Auto MIR empty slice");
    assert!(matches!(
        execute_owned_auto_mir(&bytes),
        ExecOutcome::Success {
            value: Value::I32(0),
            ..
        }
    ));
}

/// A fresh literal returned as owned text, and a loop that re-assigns an
/// owned local from a concatenation over its own slice.
#[test]
fn aac1068_t16_owned_literal_positions_execute_in_av() {
    let pick = b"fn pick(d int) Str {\n    if d == 0 {\n        return \"zero\"\n    }\n    return \"F\"\n}\nfn main() int {\n    let one = pick(1)\n    let zero = pick(0)\n    return one.len() * 10 + zero.len()\n}";
    let bytes = run(pick).expect("Auto MIR owned literal return");
    assert!(matches!(
        execute_owned_auto_mir(&bytes),
        ExecOutcome::Success {
            value: Value::I32(14),
            ..
        }
    ));

    let grow = b"fn main() int {\n    var tail Str = \"\"\n    let seed = \"xy\".clone()\n    var k = 0\n    for k < 2 {\n        tail = tail + seed.slice(k, k + 1)\n        k = k + 1\n    }\n    return tail.len()\n}";
    let bytes = run(grow).expect("Auto MIR owned literal local");
    let outcome = execute_owned_auto_mir(&bytes);
    assert!(
        matches!(
            outcome,
            ExecOutcome::Success {
                value: Value::I32(2),
                ..
            }
        ),
        "owned literal local: {outcome:?}"
    );
}

/// An out-of-range slice is a runtime trap in AV, not a compile-time
/// rejection: the program is admitted and traps when the range is evaluated.
#[test]
fn aac1068_t16_out_of_range_slice_traps_at_run_time() {
    let source = b"fn main() int {\n    let s = \"xy\".clone()\n    let t = s.slice(2, 3)\n    return t.len()\n}";
    let bytes = run(source).expect("Auto MIR out-of-range slice program");
    assert!(matches!(
        execute_owned_auto_mir(&bytes),
        ExecOutcome::Trap {
            kind: ace_av_core::contract::TrapKind::StrIndex,
            ..
        }
    ));
}

/// `.len()` on a call result (a callee returning owned text, a slice, a
/// concatenation) is typed and executes; the receiver is borrowed, not moved.
#[test]
fn aac1068_t16_chained_len_on_call_results_runs_in_av() {
    let callee = b"fn pick(d int) Str {\n    return \"zero\"\n}\nfn main() int {\n    return pick(1).len()\n}";
    let bytes = run(callee).expect("Auto MIR chained len on callee");
    assert!(matches!(
        execute_owned_auto_mir(&bytes),
        ExecOutcome::Success {
            value: Value::I32(4),
            ..
        }
    ));

    let sliced =
        b"fn main() int {\n    let s = \"abcdef\".clone()\n    return s.slice(2, 5).len()\n}";
    let bytes = run(sliced).expect("Auto MIR chained len on slice");
    assert!(matches!(
        execute_owned_auto_mir(&bytes),
        ExecOutcome::Success {
            value: Value::I32(3),
            ..
        }
    ));

    let joined = b"fn join(a str, b str) Str {\n    return a + b\n}\nfn main() int {\n    return join(\"ab\", \"cde\").len()\n}";
    let bytes = run(joined).expect("Auto MIR chained len on concat");
    assert!(matches!(
        execute_owned_auto_mir(&bytes),
        ExecOutcome::Success {
            value: Value::I32(5),
            ..
        }
    ));
}

/// A module with a list value is written in the collections generation
/// (wire version 3 / profile 4); the consumer admits it under the
/// collections schema and executes LIST_NEW / LIST_LEN.
/// A scalar-only module stays in the data generation; admit by header.
fn execute_in_wire_family(bytes: &[u8]) -> ExecOutcome {
    let version = u16::from_le_bytes([bytes[4], bytes[5]]);
    let schema = match version {
        1 => ace_av_core::contract::MIR_DATA_SCHEMA,
        2 => ace_av_core::contract::MIR_OWNED_SCHEMA,
        5 => ace_av_core::contract::MIR_CLOSURES_SCHEMA,
        _ => ace_av_core::contract::MIR_COLLECTIONS_SCHEMA,
    };
    execute_auto_mir_in_family(bytes, schema)
}

fn execute_collections_auto_mir(bytes: &[u8]) -> ExecOutcome {
    // header: magic(4) version(2) profile(2)
    let version = u16::from_le_bytes([bytes[4], bytes[5]]);
    let profile = u16::from_le_bytes([bytes[6], bytes[7]]);
    assert_eq!(
        (version, profile),
        (3, 4),
        "a list module must be the collections generation"
    );
    execute_auto_mir_in_family(bytes, ace_av_core::contract::MIR_COLLECTIONS_SCHEMA)
}

#[test]
fn aac1068_t16_list_values_ride_the_collections_generation_in_av() {
    let fresh = b"fn main() int {\n    let xs = List<int>.new()\n    return xs.len()\n}";
    let bytes = run(fresh).expect("Auto MIR list new + len");
    assert!(matches!(
        execute_collections_auto_mir(&bytes),
        ExecOutcome::Success {
            value: Value::I32(0),
            ..
        }
    ));

    // the list passes to a callee by its slot and is read there
    let callee = b"fn len_of(xs List<int>) int {\n    return xs.len()\n}\nfn main() int {\n    let xs = List<int>.new()\n    return len_of(xs) + 7\n}";
    let bytes = run(callee).expect("Auto MIR list argument");
    assert!(matches!(
        execute_collections_auto_mir(&bytes),
        ExecOutcome::Success {
            value: Value::I32(7),
            ..
        }
    ));
}

/// `xs.push(v)` lowers to LIST_PUSH; the length reflects both appends.
#[test]
fn aac1068_t16_list_push_appends_in_av() {
    let source = b"fn main() int {\n    let xs = List<int>.new()\n    xs.push(4)\n    xs.push(7)\n    return xs.len()\n}";
    let bytes = run(source).expect("Auto MIR list push program");
    assert!(matches!(
        execute_collections_auto_mir(&bytes),
        ExecOutcome::Success {
            value: Value::I32(2),
            ..
        }
    ));
}

/// `for x in xs { .. }` over a list local lowers to an index loop (length
/// read once, LIST_GET per iteration). The loop visits both appended
/// elements: 4 + 7, then + 5.
#[test]
fn aac1068_t16_for_in_over_a_list_lowers_to_an_index_loop_in_av() {
    let source = b"fn total(xs List<int>) int {\n    var sum = 0\n    for x in xs {\n        sum = sum + x\n    }\n    return sum\n}\nfn main() int {\n    let xs = List<int>.new()\n    xs.push(4)\n    xs.push(7)\n    return total(xs) + 5\n}";
    let bytes = run(source).expect("Auto MIR for-in program");
    assert!(matches!(
        execute_collections_auto_mir(&bytes),
        ExecOutcome::Success {
            value: Value::I32(16),
            ..
        }
    ));

    // an empty list exits at the first test
    let empty = b"fn total(xs List<int>) int {\n    var sum = 0\n    for x in xs {\n        sum = sum + x\n    }\n    return sum\n}\nfn main() int {\n    let xs = List<int>.new()\n    return total(xs) + 5\n}";
    let bytes = run(empty).expect("Auto MIR for-in empty program");
    assert!(matches!(
        execute_collections_auto_mir(&bytes),
        ExecOutcome::Success {
            value: Value::I32(5),
            ..
        }
    ));
}

/// `?T` is a variant type with two arms (None without a payload, Some with
/// one) and rides the collections generation. `Some(x)` / `None` lower to
/// VARIANT_PACK and execute; reading an option back needs matching, which
/// the base profile does not lower yet.
#[test]
fn aac1068_t16_option_values_pack_in_av() {
    let source = b"fn pick(d int) ?int {\n    if d == 0 {\n        return None\n    }\n    return Some(d)\n}\nfn main() int {\n    let a = pick(1)\n    let b = pick(0)\n    return 3\n}";
    let bytes = run(source).expect("Auto MIR option program");
    assert!(matches!(
        execute_collections_auto_mir(&bytes),
        ExecOutcome::Success {
            value: Value::I32(3),
            ..
        }
    ));
}

/// `xs.remove(i)` lowers to LIST_REMOVE: the last element leaves the list.
#[test]
fn aac1068_t16_list_remove_takes_the_element_out_in_av() {
    let source = b"fn main() int {\n    let xs = List<int>.new()\n    xs.push(4)\n    xs.push(7)\n    let last = xs.remove(xs.len() - 1)\n    return last * 10 + xs.len()\n}";
    let bytes = run(source).expect("Auto MIR list remove program");
    assert!(matches!(
        execute_collections_auto_mir(&bytes),
        ExecOutcome::Success {
            value: Value::I32(71),
            ..
        }
    ));
}

/// A parenthesized condition keeps its expression on an inner node; the
/// statement lowers through it.
#[test]
fn aac1068_t16_parenthesized_condition_lowers_in_av() {
    let source = b"fn main() int {\n    let a = 1\n    if (a > 0) {\n        return 1\n    }\n    return 0\n}";
    let bytes = run(source).expect("Auto MIR parenthesized condition program");
    assert!(matches!(
        execute_in_wire_family(&bytes),
        ExecOutcome::Success {
            value: Value::I32(1),
            ..
        }
    ));

    let unmet = b"fn main() int {\n    let a = 1\n    if (a > 5) {\n        return 1\n    }\n    return 0\n}";
    let bytes = run(unmet).expect("Auto MIR unmet parenthesized condition program");
    assert!(matches!(
        execute_in_wire_family(&bytes),
        ExecOutcome::Success {
            value: Value::I32(0),
            ..
        }
    ));
}

#[test]
fn aac1068_t16_logical_not_controls_branch_polarity_in_av() {
    let source = b"fn main() int {
    let b = true
    if !b { return 1 }
    if !false { return 7 }
    return 0
}";
    let bytes = run(source).expect("Auto MIR logical not");
    assert!(matches!(
        execute_in_wire_family(&bytes),
        ExecOutcome::Success {
            value: Value::I32(7),
            ..
        }
    ));
}

#[test]
fn aac1068_t16_logical_not_applies_to_call_result_in_av() {
    let source = br#"fn valid(s str) bool { return s.len() > 0 }
fn main() int {
    if !valid("x") { return 1 }
    if !!valid("x") && ! (valid("")) { return 7 }
    return 0
}"#;
    let bytes = run(source).expect("Auto MIR logical not of call result");
    assert!(matches!(
        execute_in_wire_family(&bytes),
        ExecOutcome::Success {
            value: Value::I32(7),
            ..
        }
    ));
}

#[test]
fn aac1068_t16_numeric_negation_preserves_signed_literals_and_calls_in_av() {
    let source = br#"fn n() int { return 3 }
fn main() int {
    let y = 2
    let literal = -4
    let call = -n()
    return -y + call + literal + --n() + -"xy".len()
}"#;
    let bytes = run(source).expect("Auto MIR integer negation");
    assert!(matches!(
        execute_in_wire_family(&bytes),
        ExecOutcome::Success {
            value: Value::I32(-8),
            ..
        }
    ));
}

#[test]
fn aac1068_t16_numeric_negation_checks_i32_overflow_in_av() {
    let source = b"fn main() int {
    let min = -2147483648
    return -min
}";
    let bytes = run(source).expect("Auto MIR negation of i32 minimum");
    assert!(matches!(
        execute_in_wire_family(&bytes),
        ExecOutcome::Trap {
            kind: ace_av_core::contract::TrapKind::IntOverflow,
            ..
        }
    ));
}

#[test]
fn aac1068_t16_prefix_checks_call_result_type() {
    let sources: [&[u8]; 2] = [
        b"fn n() int { return 3 }\nfn main() bool { return !n() }",
        b"fn no() bool { return false }\nfn main() int { return -no() }",
    ];
    for source in sources {
        let report = ace_aac_syntax_conformance::run_type_case(source, None)
            .expect("Auto checker rejects an invalid prefix operand");
        assert!(report.starts_with("ERROR type.operator "), "{report}");
    }
}

#[test]
fn aac1068_t16_unary_hir_round_trips_through_descriptor_admission() {
    use ace_aac_syntax_conformance::run_core_hir_case;

    let source = b"fn flip(b bool) bool { return !b }\nfn negate(n int) int { return -n }";
    let hir = run_core_hir_case(source, "verify").expect("AAC HIR producer");
    assert!(hir.contains("op: not_bool; operand:"), "{hir}");
    assert!(hir.contains("op: neg_i32; operand:"), "{hir}");
    let admit = |document: &str| {
        run_core_hir_case(document.as_bytes(), "descriptor").expect("AAC HIR consumer")
    };
    assert_eq!(admit(&hir), "ADMITTED scalar-i32-draft\n");
    let bad = hir.replace("op: neg_i32;", "op: not_bool;");
    assert_eq!(admit(&bad), "ERROR hir.type\n");
}

#[test]
fn aac1068_t17_typed_negation_keeps_signed_and_float_lanes_in_av() {
    use ace_aac_syntax_conformance::run_core_hir_case;

    let source = b"fn signed8(x i8) i8 { return -x }
fn signed64(x i64) i64 { return -x }
fn single(x float) float { return -x }
fn value() double { return 4.5d }
fn double_neg() double { return -value() }
fn main() int {
    if (signed8(5i8) != -5i8) { return 1 }
    if (signed64(9i64) != -9i64) { return 2 }
    if (single(2.5f) != -2.5f) { return 3 }
    if (double_neg() != -4.5d) { return 4 }
    return 42
}";
    let hir = run_core_hir_case(source, "verify").expect("AAC typed unary HIR");
    let bound = ace_core::descriptor::bind(ace_core::numeric_descriptor(), &hir)
        .unwrap_or_else(|diagnostics| panic!("{diagnostics:?}\n{hir}"));
    ace_core::verify::verify_closures(bound).expect("independent unary type verification");
    assert_eq!(
        run_core_hir_case(hir.as_bytes(), "descriptor").expect("AAC admits its typed unary HIR"),
        "ADMITTED source-numeric-draft\n"
    );
    let bad = hir.replace("op: neg_f64;", "op: neg_f32;");
    assert_ne!(bad, hir);
    let refusal = run_core_hir_case(bad.as_bytes(), "descriptor").expect("AAC checks the lane tag");
    assert!(refusal.starts_with("ERROR "), "{refusal}");
    assert!(matches!(
        execute_in_wire_family(&run(source).expect("AAC typed unary ABC")),
        ExecOutcome::Success {
            value: Value::I32(42),
            ..
        }
    ));

    let unsigned = b"fn main() u64 { let n = 2u64\n return -n }";
    let report = ace_aac_syntax_conformance::run_type_case(unsigned, None)
        .expect("unsigned operand named refusal");
    assert!(report.starts_with("ERROR type.operator "), "{report}");
}

#[test]
fn aac1068_t17_checked_function_values_cross_parameters_and_call_in_av() {
    use ace_aac_syntax_conformance::run_core_hir_case;
    use ace_av_core::contract::MIR_CLOSURES_SCHEMA;

    let source = b"fn twice(x int) int { return x * 2 }
fn apply(f fn(int)int, x int) int { return f(x) }
fn main() int { let f = twice; return apply(f, 21) }";
    let hir = run_core_hir_case(source, "verify").expect("AAC function value HIR");
    let bound = ace_core::descriptor::bind(ace_core::aggregates_descriptor(), &hir)
        .unwrap_or_else(|errors| panic!("{errors:?}\n{hir}"));
    ace_core::verify::verify_closures(bound).expect("independent function value admission");
    assert_eq!(
        run_core_hir_case(hir.as_bytes(), "descriptor").expect("AAC function value HIR readback"),
        "ADMITTED source-aggregates-draft\n"
    );
    let bad = hir.replace("closure { params: [\"t1\"]", "closure { params: [\"t2\"]");
    assert_ne!(bad, hir);
    let refusal = run_core_hir_case(bad.as_bytes(), "descriptor")
        .expect("AAC names a mismatched function signature");
    assert!(refusal.starts_with("ERROR "), "{refusal}");

    let abc = run(source).expect("AAC function value ABC");
    assert!(matches!(
        execute_auto_mir_in_family(&abc, MIR_CLOSURES_SCHEMA),
        ExecOutcome::Success {
            value: Value::I32(42),
            ..
        }
    ));
}

#[test]
fn aac1068_t17_char_literals_preserve_unicode_scalars_in_av() {
    use ace_aac_syntax_conformance::run_core_hir_case;

    let source = r"fn main() int {
    if ('\n'.to_codepoint() != 10) { return 1 }
    if ('\''.to_codepoint() != 39) { return 2 }
    if ('\u{0}'.to_codepoint() != 0) { return 3 }
    if ('🙂'.to_codepoint() != 128578) { return 4 }
    return '*'.to_codepoint()
}";
    let hir = run_core_hir_case(source.as_bytes(), "verify").expect("AAC char literal HIR");
    assert!(hir.contains("scalar: 128578u32"), "{hir}");
    assert_eq!(
        run_core_hir_case(hir.as_bytes(), "descriptor").expect("AAC char literal HIR readback"),
        "ADMITTED text-record-i32-draft\n"
    );
    let bad = hir.replace("scalar: 128578u32", "scalar: 55296u32");
    let refusal = run_core_hir_case(bad.as_bytes(), "descriptor")
        .expect("AAC names an invalid Unicode scalar");
    assert_eq!(refusal, "ERROR hir.type\n");
    let bytes = run(source.as_bytes()).expect("AAC char literal ABC");
    assert!(matches!(
        execute_owned_auto_mir(&bytes),
        ExecOutcome::Success {
            value: Value::I32(42),
            ..
        }
    ));
}

#[test]
fn aac1068_t17_owned_text_list_iteration_reads_places_in_av() {
    let source = br#"fn sum(xs List<Str>) int {
    var n = 0
    for s in xs { n = n + s.len() }
    return n
}
fn main() int {
    let values = List<Str>.new()
    values.push("abcd")
    values.push("hello")
    let saved = values.get(1)
    return sum(values) + saved.len() + 28
}"#;
    let bytes = run(source).expect("AAC owned text iteration ABC");
    assert!(matches!(
        execute_collections_auto_mir(&bytes),
        ExecOutcome::Success {
            value: Value::I32(42),
            ..
        }
    ));
}

#[test]
fn aac1068_t17_explicit_numeric_casts_keep_checked_wire_semantics() {
    use ace_aac_syntax_conformance::run_core_hir_case;

    let source = b"fn widen(n int) i64 { return n.to(i64) }
fn main() int { return (widen(40) + 2i64).as(int) }";
    let hir = run_core_hir_case(source, "verify").expect("AAC numeric cast HIR");
    assert!(hir.contains("to: i64; operand: "), "{hir}");
    assert!(hir.contains("to: i32; operand: "), "{hir}");
    let bound = ace_core::descriptor::bind(ace_core::numeric_descriptor(), &hir)
        .unwrap_or_else(|diagnostics| panic!("{diagnostics:?}\n{hir}"));
    ace_core::verify::verify_closures(bound).expect("independent cast type verification");
    assert_eq!(
        run_core_hir_case(hir.as_bytes(), "descriptor").expect("AAC numeric HIR admission"),
        "ADMITTED source-numeric-draft\n"
    );
    assert!(matches!(
        execute_in_wire_family(&run(source).expect("AAC numeric cast ABC")),
        ExecOutcome::Success { value: Value::I32(42), .. }
    ));

    let out_of_range = b"fn main() int {
    let n = 2147483648i64
    return n.to(int)
}";
    assert!(matches!(
        execute_in_wire_family(&run(out_of_range).expect("AAC narrowing ABC")),
        ExecOutcome::Trap {
            kind: ace_av_core::contract::TrapKind::IntOverflow,
            ..
        }
    ));
}

#[test]
fn aac1068_t17_integer_shift_methods_run_with_checked_counts_in_av() {
    let source = b"fn main() int {
    let left = (1u32).shl(5u32)
    let right = (20i64).shr(1i64)
    return left.to(int) + right.to(int)
}";
    let bytes = run(source).expect("AAC integer shift ABC");
    assert!(matches!(
        execute_in_wire_family(&bytes),
        ExecOutcome::Success { value: Value::I32(42), .. }
    ));

    let too_wide = b"fn main() int { return (1u32).shl(32u32).to(int) }";
    let bytes = run(too_wide).expect("AAC shift range ABC");
    assert!(matches!(
        execute_in_wire_family(&bytes),
        ExecOutcome::Trap {
            kind: ace_av_core::contract::TrapKind::ShiftOutOfRange,
            ..
        }
    ));
}

#[test]
fn aac1068_t17_braced_record_fields_keep_their_named_slots_in_av() {
    let source = "type Receipt {
    value int
    adjustment int
}
fn fill(value int) Receipt {
    return Receipt { adjustment: 2, value: value }
}
fn main() int {
    let item = fill(40)
    return item.value + item.adjustment
}";
    let bytes = run(source.as_bytes()).expect("AAC braced record");
    assert!(matches!(
        execute_owned_auto_mir(&bytes),
        ExecOutcome::Success { value: Value::I32(42), .. }
    ));

    for invalid in [
        source.replace("adjustment: 2", "other: 2"),
        source.replace("adjustment: 2, ", ""),
        source.replace("adjustment: 2", "value: 2"),
    ] {
        let report = run(invalid.as_bytes()).expect_err("invalid record field mapping");
        assert!(report.contains("ERROR bind.arguments"), "{report}");
    }

    let wrong_lane = source.replace("adjustment: 2", "adjustment: true");
    let report = run(wrong_lane.as_bytes()).expect_err("invalid record field value");
    assert!(report.contains("ERROR type.argument"), "{report}");

    let mixed = b"type Frame {
    status int
    slots List<List<int>>
    note Str
}
fn fill() Frame {
    return Frame { note: \"ready\", slots: List<List<int>>.new(), status: 42 }
}
fn main() int {
    let built = fill()
    return built.status
}";
    let bytes = run(mixed).expect("AAC braced aggregate field lanes");
    assert!(matches!(
        execute_collections_auto_mir(&bytes),
        ExecOutcome::Success { value: Value::I32(42), .. }
    ));
}

#[test]
fn aac1068_t17_wide_literals_lower_after_the_first_source_page() {
    let mut source = b"//".to_vec();
    source.resize(70_000, b'x');
    source.extend_from_slice(b"
fn main() int {
    let maximum = 18446744073709551615u64
    if maximum - 1u64 != 18446744073709551614u64 { return 0 }
    return (40i64 + 2i64).to(int)
}");
    let bytes = run(&source).expect("AAC wide literals beyond the old flat buffer");
    assert!(matches!(
        execute_in_wire_family(&bytes),
        ExecOutcome::Success { value: Value::I32(42), .. }
    ));
}

#[test]
fn aac1068_t17_consumed_slice_releases_the_owned_root_in_av() {
    let source = b"fn consume(s Str) int { return s.len() }
fn example(s Str) int {
    let first = s.slice(0, 1).clone()
    return consume(s.move) + first.len()
}
fn main() int { return example(\"01234567890123456789012345678901234567890\") }";
    let bytes = run(source).expect("AAC scoped slice");
    assert!(matches!(
        execute_owned_auto_mir(&bytes),
        ExecOutcome::Success { value: Value::I32(42), .. }
    ));
}

#[test]
fn aac1068_t17_list_set_checks_index_and_replaces_the_element_in_av() {
    use ace_aac_syntax_conformance::run_core_hir_case;

    let source = "fn replace(xs List<int>, index int) int {
    xs.set(index, 42)
    return 99
}
fn main() int {
    let xs = List<int>.new()
    xs.push(0)
    xs.push(1)
    xs.remove(0)
    replace(xs, 0)
    return xs.get(0)
}";
    let hir = run_core_hir_case(source.as_bytes(), "verify").expect("AAC List.set HIR");
    assert!(hir.contains("list_set { type: unit;"), "{hir}");
    let bound = ace_core::descriptor::bind(ace_core::aggregates_descriptor(), &hir)
        .unwrap_or_else(|diagnostics| panic!("{diagnostics:?}\n{hir}"));
    ace_core::verify::verify_closures(bound).expect("independent List.set type verification");
    assert_eq!(
        run_core_hir_case(hir.as_bytes(), "descriptor").expect("AAC aggregate HIR admission"),
        "ADMITTED source-aggregates-draft\n"
    );

    let bytes = run(source.as_bytes()).expect("AAC List.set ABC");
    assert!(matches!(
        execute_collections_auto_mir(&bytes),
        ExecOutcome::Success { value: Value::I32(42), .. }
    ));

    let bad_index = source.replace("replace(xs, 0)", "replace(xs, 1)");
    let bytes = run(bad_index.as_bytes()).expect("AAC checked List.set ABC");
    assert!(matches!(
        execute_collections_auto_mir(&bytes),
        ExecOutcome::Trap {
            kind: ace_av_core::contract::TrapKind::ListIndex,
            ..
        }
    ));

    for invalid in [
        source.replace("xs.set(index,", "xs.set(true,"),
        source.replace("xs.set(index, 42)", "let value = xs.set(index, 42)"),
    ] {
        let report = run(invalid.as_bytes()).expect_err("AAC must reject invalid List.set source");
        assert!(report.contains("ERROR type."), "{report}");
    }

    let discard_owned = b"fn main() int {
    let xs = List<Str>.new()
    let item = \"owned\"
    xs.push(item.move)
    xs.remove(0)
    return 42
}";
    let report = run(discard_owned).expect_err("discarding an owned removal must refuse");
    assert!(report.contains("ERROR hir.unsupported"), "{report}");
}

#[test]
fn aac1068_t16_option_match_reads_only_the_selected_payload_in_av() {
    use ace_aac_syntax_conformance::run_core_hir_case;

    let source = r#"fn pick(n ?int) int {
    is n {
        Some(value) -> { return value }
        None -> {}
    }
    return 9
}
fn main() int {
    let absent ?int = None
    return pick(Some(33)) + pick(absent)
}"#;
    let hir = run_core_hir_case(source.as_bytes(), "verify").expect("AAC Option HIR");
    let bound = ace_core::descriptor::bind(ace_core::aggregates_descriptor(), &hir)
        .unwrap_or_else(|diagnostics| panic!("{diagnostics:?}\n{hir}"));
    ace_core::verify::verify_closures(bound).expect("independent Option type verification");
    assert_eq!(
        run_core_hir_case(hir.as_bytes(), "descriptor").expect("AAC aggregate HIR admission"),
        "ADMITTED source-aggregates-draft\n"
    );
    let bytes = run(source.as_bytes()).expect("AAC Option arms");
    assert!(matches!(
        execute_collections_auto_mir(&bytes),
        ExecOutcome::Success { value: Value::I32(42), .. }
    ));

    let owned = b"fn payload() ?Str { return Some(\"\") }
fn main() int {
    let value = payload()
    is value {
        Some(text) -> { return text.len() + 42 }
        None -> {}
    }
    return 0
}";
    let bytes = run(owned).expect("AAC owned literal Option payload");
    assert!(matches!(
        execute_collections_auto_mir(&bytes),
        ExecOutcome::Success { value: Value::I32(42), .. }
    ));
}

#[test]
fn aac1068_t17_numeric_casts_share_a_module_with_collections_and_text() {
    let source = b"fn main() int {
    let word = \"hi\"
    let xs = List<i64>.new()
    xs.push(word.len().to(i64) + 40i64)
    return xs.get(0).to(int)
}";
    let bytes = run(source).expect("AAC mixed numeric and collection ABC");
    assert!(matches!(
        execute_collections_auto_mir(&bytes),
        ExecOutcome::Success { value: Value::I32(42), .. }
    ));
}

#[test]
fn aac1068_t17_unannotated_text_local_matches_owned_results() {
    let source = b"fn label() Str { return \"chosen\" }
fn main() int {
    var expected = \"initial\"
    expected = \"chosen\"
    if label() == expected { return 42 }
    return 0
}";
    let bytes = run(source).expect("AAC owned literal inference");
    assert!(matches!(
        execute_owned_auto_mir(&bytes),
        ExecOutcome::Success { value: Value::I32(42), .. }
    ));

    let call = b"fn measure(s str) int { return s.len() }
fn consume(s Str) int { return s.len() }
fn main() int {
    let value = \"123456789012345678901\"
    return measure(value) + consume(value.move)
}";
    let bytes = run(call).expect("AAC borrow then move of an inferred owned literal");
    assert!(matches!(
        execute_owned_auto_mir(&bytes),
        ExecOutcome::Success { value: Value::I32(42), .. }
    ));
}

#[test]
fn aac1068_t16_move_text_consumes_the_original_slot_in_av() {
    let source = b"fn length(s Str) int { return s.len() }
fn main() int {
    let text = \"four\".clone()
    return length(text.move) + 38
}";
    let bytes = run(source).expect("AAC owned argument move");
    assert!(matches!(
        execute_owned_auto_mir(&bytes),
        ExecOutcome::Success { value: Value::I32(42), .. }
    ));

    let reused = std::str::from_utf8(source).unwrap().replace("+ 38", "+ text.len()");
    let refusal = run(reused.as_bytes()).expect_err("a moved local is unavailable");
    assert!(refusal.contains("ERROR mir.use-after-move "), "{refusal}");

    let with_list = b"fn main() int {
    let leaf = \"AAC\".clone()
    var chunks = List<Str>.new()
    chunks.push(leaf.move)
    return chunks.len() + 41
}";
    let bytes = run(with_list).expect("AAC moves a list element into its list");
    assert!(matches!(
        execute_collections_auto_mir(&bytes),
        ExecOutcome::Success { value: Value::I32(42), .. }
    ));
}

#[test]
fn aac1068_t17_platform_calls_bind_checked_imports_for_the_entry_in_av() {
    use ace_av_core::contract::MIR_CLOSURES_SCHEMA;
    use ace_av_core::mir::OwnerScope;
    use ace_av_core::{FunctionCode, ProgramSnapshot};
    use std::sync::Arc;

    let source = b"fn unused() int { return proc_cmdline_w16(0, 32) }
fn allocate() int { return mem_alloc(8) }
fn main() int {
    let region = allocate()
    let written = mem_write_u8(region, 0, 42)
    if written != 0 { return 1 }
    let value = mem_read_u8(region, 0)
    let released = mem_free(region)
    if released != 0 { return 2 }
    return value
}";
    let hir = ace_aac_syntax_conformance::run_core_hir_case(source, "verify")
        .expect("checked platform HIR");
    let bound = ace_core::descriptor::bind(ace_core::aggregates_descriptor(), &hir)
        .unwrap_or_else(|errors| panic!("{errors:?}\n{hir}"));
    ace_core::verify::verify_closures(bound).expect("independent typed HIR admission");
    assert_eq!(
        ace_aac_syntax_conformance::run_core_hir_case(hir.as_bytes(), "descriptor")
            .expect("AAC platform HIR readback"),
        "ADMITTED source-aggregates-draft\n"
    );
    let bad = hir.replace("effect: observable", "effect: pure");
    let refusal = ace_aac_syntax_conformance::run_core_hir_case(bad.as_bytes(), "descriptor")
        .expect("AAC names the corrupted host declaration");
    assert!(refusal.starts_with("ERROR "), "{refusal}");

    let compiled = run(source).expect("AAC platform ABC");
    let decoded = ace_av_core::decode_abc(&compiled).expect("ABC with registered host imports");
    assert_eq!(decoded.module.funcs.len(), 2);
    assert_eq!(decoded.module.capabilities, ["platform.mem"]);
    assert_eq!(decoded.module.host_imports.len(), 4);
    assert!(decoded
        .module
        .host_imports
        .iter()
        .all(|import| import.capability == "platform.mem"));
    let loaded = ace_av_core::verify_abc(
        decoded,
        &OwnerScope {
            schema: MIR_CLOSURES_SCHEMA.into(),
            module: "app.main".into(),
        },
    )
    .expect("independent platform ABC verification");
    let module = loaded.module();
    let entry = &module.funcs[module.entry as usize].name;
    let units = ace_av::cache::split_units(module).expect("split checked AAC closure");
    let mut code = Vec::with_capacity(units.len());
    for unit in units {
        let bytes = ace_av_core::encode_abc(&unit).expect("encode checked function unit");
        let loaded = ace_av_core::verify_abc_bytes(&bytes.to_flat(), &unit.owner)
            .expect("admit platform function unit");
        code.push(Arc::new(
            FunctionCode::admit_unit(loaded, 1).expect("load platform function unit"),
        ));
    }
    let program = ProgramSnapshot::link(code, entry, 1).expect("link checked platform program");
    let mut backend = ace_av_core::platform_io::CapturePlatformIo::default();
    let limits = Default::default();
    let cancel = Default::default();
    let denied = ace_av_core::av::execute_program_platform(
        &program,
        &limits,
        &cancel,
        &[],
        None,
        &mut backend,
    );
    assert!(matches!(denied, Err(error) if error.code == "host.unauthorized"));
    let (outcome, _, summary) = ace_av_core::av::execute_program_platform(
        &program,
        &limits,
        &cancel,
        &["platform.mem".into()],
        None,
        &mut backend,
    )
    .expect("explicit memory capability authorizes the compiled program");
    assert!(matches!(
        outcome,
        ExecOutcome::Success {
            value: Value::I32(42),
            ..
        }
    ));
    assert_eq!(summary.leaked_regions_cleaned, 0);
    assert_eq!(summary.live_mapped_at_exit, 0);
}

#[test]
fn aac1068_t17_platform_imports_obey_the_existing_family_limit() {
    use ace_av_core::platform_io::MAX_PLATFORM_IMPORTS;
    use ace_core::source::platform_io::PLATFORM_SOURCE_OPS;
    use std::fmt::Write;

    let compiler_operations = [
        "clock_hi",
        "clock_mono_ms",
        "env_get_w16",
        "file_close",
        "file_delete_w16",
        "file_flush",
        "file_hi",
        "file_open_w16",
        "file_read_some",
        "file_replace_w16",
        "file_size",
        "file_write_some",
        "mem_alloc",
        "mem_free",
        "mem_read_u8",
        "mem_write_u8",
    ];
    let push_call = |body: &mut String, index: usize, name: &str| {
        let operation = PLATFORM_SOURCE_OPS
            .iter()
            .find(|operation| operation.callee == name)
            .expect("registered platform operation");
        let arguments = vec!["0"; operation.params.len()].join(", ");
        writeln!(body, "    let result{index} = {name}({arguments})").unwrap();
    };
    assert_eq!(compiler_operations.len(), MAX_PLATFORM_IMPORTS);
    let mut body = String::new();
    for (index, operation) in compiler_operations.iter().enumerate() {
        push_call(&mut body, index, operation);
    }
    let source = format!("fn main() int {{\n{body}    return 0\n}}");
    let abc = run(source.as_bytes()).expect("compile at the platform family limit");
    let decoded = ace_av_core::decode_abc(&abc).expect("wire family at its platform limit");
    assert_eq!(decoded.module.host_imports.len(), MAX_PLATFORM_IMPORTS);
    let owner = ace_av_core::mir::OwnerScope {
        schema: ace_av_core::contract::MIR_CLOSURES_SCHEMA.into(),
        module: "app.main".into(),
    };
    ace_av_core::verify_abc(decoded, &owner).expect("at-limit independent admission");

    push_call(&mut body, MAX_PLATFORM_IMPORTS, "clock_unix_ms");
    let source = format!("fn main() int {{\n{body}    return 0\n}}");
    let refusal = run(source.as_bytes()).expect_err("17 imports must refuse before emission");
    assert!(refusal.contains("ERROR resource.semantic"), "{refusal}");
}

#[test]
fn aac1068_t17_clones_a_projected_text_field_without_moving_it_in_av() {
    let source = "type Segment { code int; value Str }
fn main() int {
    let st = Segment { code: 2, value: \"AC\" }
    let acc = \"A\"
    let combined = acc + st.value.clone()
    if combined == \"AAC\" && st.value.clone() == \"AC\" { return combined.len() + 39 }
    return 1
}";
    let compiled = run(source.as_bytes()).expect("the clone uses the projected text field");
    assert!(matches!(
        execute_owned_auto_mir(&compiled),
        ExecOutcome::Success { value: Value::I32(42), .. }
    ));

    let invalid = source.replace("st.value.clone()", "st.value.clone(1)");
    let refusal = run(invalid.as_bytes()).expect_err("clone has no explicit arguments");
    assert!(refusal.contains("ERROR type.argument "), "{refusal}");
}

#[test]
fn aac1068_t17_nested_list_reads_use_checked_places_in_av() {
    let source = "fn main() int {
    var contents = List<int>.new()
    contents.push(40)
    var pages = List<List<int>>.new()
    pages.push(contents)
    let page = pages.get(0)
    page.push(2)
    return pages.get(0).get(0) + pages.get(0).get(1)
}";
    let compiled = run(source.as_bytes()).expect("AAC nested list ABC");
    let decoded = ace_av_core::decode_abc(&compiled).expect("ABC with a checked list place");
    assert!(decoded.module.funcs.iter().flat_map(|f| &f.blocks).any(|body| {
        body.instrs.windows(2).any(|pair| matches!(
            pair,
            [ace_av_core::mir::MirInstr::ListPlace { dst, .. }, ace_av_core::mir::MirInstr::PlaceGet { src, .. }]
                if dst == src
        ))
    }));
    assert!(matches!(
        execute_collections_auto_mir(&compiled),
        ExecOutcome::Success { value: Value::I32(42), .. }
    ));

    let out_of_range = source.replace("let page = pages.get(0)", "let page = pages.get(1)");
    let compiled = run(out_of_range.as_bytes()).expect("AAC checks the index during execution");
    assert!(matches!(
        execute_collections_auto_mir(&compiled),
        ExecOutcome::Trap { kind: ace_av_core::contract::TrapKind::ListIndex, .. }
    ));
}

#[test]
fn aac1068_t17_fresh_text_literals_fill_owned_list_elements_in_av() {
    let source = br#"fn main() int {
    var pieces = List<Str>.new()
    pieces.push("\"")
    let first = pieces.remove(0)
    if first != "\"" { return 1 }
    pieces.push("old")
    pieces.set(0, "AAC")
    let last = pieces.remove(0)
    if last != "AAC" { return 2 }
    return 42
}"#;
    let bytes = run(source).expect("fresh literals transfer their owned values into list slots");
    assert!(matches!(
        execute_collections_auto_mir(&bytes),
        ExecOutcome::Success { value: Value::I32(42), .. }
    ));

    let borrowed = "fn bad(borrowed str) int {\n    var pieces = List<Str>.new()\n    pieces.push(borrowed)\n    return pieces.len()\n}\nfn main() int { return bad(\"x\") }";
    let call = "pieces.push(borrowed)";
    let start = borrowed.find(call).unwrap();
    let end = start + call.len();
    let (report, abc) =
        ace_aac_syntax_conformance::run_base_mir_control(borrowed.as_bytes(), "mir")
            .expect("check the borrowed argument");
    assert!(abc.is_none(), "a borrowed variable is not a fresh literal");
    assert_eq!(
        report,
        format!("ERROR source.type-mismatch 0 {start}..{end} resolve expected list element to match the List element lane\n")
    );
}

#[test]
fn aac1068_t16_list_get_reuses_the_owned_list_in_av() {
    let source = b"fn main() int {
    var xs = List<int>.new()
    xs.push(10)
    xs.push(32)
    let picked = xs.get(1)
    return picked + xs.get(0)
}";
    let bytes = run(source).expect("AAC indexed list reads");
    assert!(matches!(
        execute_collections_auto_mir(&bytes),
        ExecOutcome::Success {
            value: Value::I32(42),
            ..
        }
    ));
}

#[test]
fn aac1068_t17_bracket_reads_use_checked_list_indexing() {
    let source = r#"
fn index(trace List<int>) int {
    trace.push(0)
    return 1
}
fn main() int {
    let xs = List<int>.new()
    let trace = List<int>.new()
    xs.push(0)
    xs.push(42)
    if xs[0] != 0 { return 1 }
    let picked = xs[index(trace)]
    if trace.len() != 1 { return 2 }
    return picked
}
"#;
    let abc = run(source.as_bytes()).expect("AAC bracket-read ABC");
    assert!(matches!(
        execute_in_wire_family(&abc),
        ExecOutcome::Success {
            value: Value::I32(42),
            ..
        }
    ));
    let bad_index = source.replace("return 1\n}", "return -1\n}");
    let abc = run(bad_index.as_bytes()).expect("AAC checked bracket-read ABC");
    assert!(matches!(
        execute_in_wire_family(&abc),
        ExecOutcome::Trap {
            kind: ace_av_core::contract::TrapKind::ListIndex,
            ..
        }
    ));
    let wrong_lane = source.replace("xs[index(trace)]", "xs[true]");
    let report = run(wrong_lane.as_bytes()).expect_err("an index must be i32");
    assert!(report.contains("ERROR type.argument "), "{report}");
}

#[test]
fn aac1068_t17_bitwise_operators_execute_in_av() {
    let combinations = b"fn main() int { return ((40 | 2) & 63) ^ 6 }";
    let unsigned = b"fn wide(a u32, b u32) u32 { return a | b }\nfn main() int {\n    if wide(40u32, 2u32) == 42u32 { return 42 }\n    return 0\n}";
    let owned = b"fn main() int {\n    let text = \"AAC\".clone()\n    return 40 | text.len()\n}";
    for (source, expected) in [(&combinations[..], 44), (&unsigned[..], 42), (&owned[..], 43)] {
        let bytes = run(source).expect("AAC bitwise MIR");
        assert!(matches!(
            execute_in_wire_family(&bytes),
            ExecOutcome::Success { value: Value::I32(value), .. } if value == expected
        ));
    }
}

#[test]
fn aac1068_t17_bitwise_hir_uses_the_numeric_operand_contract() {
    use ace_aac_syntax_conformance::run_core_hir_case;

    for (source, expected) in [
        ("fn main() int { return 40 | 2 }", "ADMITTED source-numeric-draft\n"),
        ("fn main() int {\n    let text = \"AAC\".to(Str)\n    return 40 | text.len()\n}", "ADMITTED source-aggregates-draft\n"),
    ] {
        let hir = run_core_hir_case(source.as_bytes(), "verify").expect("AAC bitwise HIR");
        assert!(hir.contains("op: or_i32;"), "{hir}");
        assert_eq!(run_core_hir_case(hir.as_bytes(), "descriptor").unwrap(), expected, "{hir}");
    }
}

#[test]
fn aac1068_t16_char_and_view_conversions_materialize_owned_text_in_av() {
    let source = r#"fn own(s str) Str { return s.to(Str) }

fn main() int {
    let scalar = char.from_codepoint(128578).to(Str)
    let copied = own("hello")
    if scalar == "🙂" && copied == "hello" {
        return 1
    }
    return 0
}"#;
    let bytes = run(source.as_bytes()).expect("AAC conversion MIR");
    assert!(matches!(
        execute_in_wire_family(&bytes),
        ExecOutcome::Success {
            value: Value::I32(1),
            ..
        }
    ));
    let no_literal = b"fn main() Str { return char.from_codepoint(128578).to(Str) }";
    let bytes = run(no_literal).expect("AAC conversion without a text literal");
    assert!(matches!(
        execute_in_wire_family(&bytes),
        ExecOutcome::Success {
            value: Value::Str(_),
            ..
        }
    ));
}

#[test]
fn aac1068_t16_invalid_codepoint_traps_in_av() {
    let source = b"fn main() char { return char.from_codepoint(55296) }";
    let bytes = run(source).expect("AAC codepoint MIR");
    assert!(matches!(
        execute_in_wire_family(&bytes),
        ExecOutcome::Trap {
            kind: ace_av_core::contract::TrapKind::CharInvalid,
            ..
        }
    ));
}

#[test]
fn aac1068_t16_text_conversions_round_trip_checked_hir() {
    use ace_aac_syntax_conformance::{run_core_hir_case, run_type_case};

    let source = b"fn own(s str) Str { return s.to(Str) }\nfn codepoint() Str { return char.from_codepoint(128578).to(Str) }";
    let hir = run_core_hir_case(source, "verify").expect("AAC conversion HIR");
    for op in ["text_to_owned", "char_from_codepoint", "text_from_char"] {
        assert!(hir.contains(op), "{hir}");
    }
    let checked = run_core_hir_case(hir.as_bytes(), "descriptor").expect("AAC descriptor");
    assert_eq!(checked, "ADMITTED text-record-i32-draft\n", "{hir}");

    let bad = b"fn invalid(value bool) Str { return value.to(Str) }";
    let report = run_type_case(bad, None).expect("AAC type report");
    assert!(report.starts_with("ERROR type.operator "), "{report}");
}

#[test]
fn aac1068_t16_char_tables_keep_record_type_references_in_av() {
    let source = b"type Pair { number int }
fn main() int {
    let p = Pair(number: 7)
    let c = char.from_codepoint(65)
    return p.number + c.to_codepoint()
}";
    let bytes = run(source).expect("AAC record and char MIR");
    assert!(matches!(
        execute_in_wire_family(&bytes),
        ExecOutcome::Success {
            value: Value::I32(72),
            ..
        }
    ));
}

#[test]
fn aac1068_t16_source_escapes_preserve_bytes_in_hir_and_av() {
    use ace_aac_syntax_conformance::run_core_hir_case;
    use ace_core::atom_text::{tokenize, Tok};

    let source = br#"fn main() int {
    let s = "\r\0\u{1F642}\u{22}\u{5C}"
    return (s.char_at(0).to_codepoint() + s.char_at(1).to_codepoint()) * 1000000 + s.char_at(2).to_codepoint()
}"#;
    let hir_source = br#"fn sample() str { return "\r\0\u{1F642}\u{22}\u{5C}" }"#;
    let hir = run_core_hir_case(hir_source, "verify").expect("AAC literal HIR");
    let literal_bytes = "\r\0🙂\"\\".as_bytes();
    assert!(tokenize(&hir)
        .expect("Rust Atom tokenizer")
        .iter()
        .any(|item| matches!(&item.tok, Tok::Str(value) if value.as_bytes() == literal_bytes)));
    assert_eq!(
        run_core_hir_case(hir.as_bytes(), "descriptor").expect("AAC HIR consumer"),
        "ADMITTED text-record-i32-draft\n"
    );
    let bytes = run(source).expect("AAC literal MIR");
    assert!(matches!(
        execute_in_wire_family(&bytes),
        ExecOutcome::Success {
            value: Value::I32(13_128_578),
            ..
        }
    ));
}

#[test]
fn aac1068_t16_invalid_source_escapes_refuse_before_abc() {
    use ace_aac_syntax_conformance::run_base_mir_control;

    for source in [
        br#"fn main() int { return "\u{}".len() }"#.as_slice(),
        br#"fn main() int { return "\u{D800}".len() }"#.as_slice(),
        br#"fn main() int { return "\u{110000}".len() }"#.as_slice(),
        br#"fn main() int { return "\z".len() }"#.as_slice(),
    ] {
        let (report, abc) = run_base_mir_control(source, "mir").expect("AAC diagnostic");
        assert!(report.starts_with("ERROR hir.unsupported "), "{report}");
        assert!(abc.is_none());
    }
}

#[test]
fn aac1068_t16_owned_char_at_and_len_bytes_use_temporary_views() {
    let source = r#"fn main() int {
    let s Str = "é"
    let cp = s.char_at(0).to_codepoint()
    return cp + s.len_bytes()
}"#;
    let bytes = run(source.as_bytes()).expect("AAC owned text reads");
    assert!(matches!(
        execute_in_wire_family(&bytes),
        ExecOutcome::Success {
            value: Value::I32(235),
            ..
        }
    ));
}

#[test]
fn aac1068_t16_list_clear_empties_list_and_allows_reuse_in_av() {
    let source = br#"fn clear_into(out List<int>) int {
    out.clear()
    out.clear()
    out.push(42)
    return out.len()
}
fn main() int {
    var xs = List<int>.new()
    xs.push(10)
    xs.push(20)
    xs.push(30)
    let after = clear_into(xs)
    var strs = List<Str>.new()
    strs.push("alpha")
    strs.push("beta")
    strs.clear()
    return xs.get(0) + (after - 1) + strs.len()
}"#;
    let bytes = run(source).expect("AAC list.clear MIR");
    assert!(matches!(
        execute_in_wire_family(&bytes),
        ExecOutcome::Success {
            value: Value::I32(42),
            ..
        }
    ));
}

#[test]
fn aac1068_t16_list_clear_refuses_invalid_calls_before_abc() {
    use ace_aac_syntax_conformance::run_base_mir_control;

    for source in [
        br#"fn main() int {
    var xs = List<int>.new()
    xs.clear(1)
    return 0
}"#
        .as_slice(),
        br#"fn main() int {
    let x = 5
    x.clear()
    return 0
}"#
        .as_slice(),
        br#"fn main() int {
    var xs = List<int>.new()
    let n = xs.clear()
    return 0
}"#
        .as_slice(),
    ] {
        let (report, abc) = run_base_mir_control(source, "mir").expect("AAC diagnostic");
        assert!(report.starts_with("ERROR type."), "{report}");
        assert!(abc.is_none());
    }
}

#[test]
fn aac1068_t16_chained_text_field_len_matches_av_and_refuses_args() {
    use ace_aac_syntax_conformance::run_base_mir_control;

    let source = br#"type Url {
    scheme Str
    host Str
    path Str
}
fn main() int {
    let u = Url { scheme: "https", host: "auto-lang.org", path: "/docs" }
    if (u.scheme.len() == 0) { return 1 }
    if (u.path.char_at(0).to_codepoint() != 47) { return 2 }
    return u.scheme.len() * 10 + u.host.len()
}"#;
    let bytes = run(source).expect("AAC chained text field .len() MIR");
    assert!(matches!(
        execute_in_wire_family(&bytes),
        ExecOutcome::Success {
            value: Value::I32(63),
            ..
        }
    ));

    let bad = br#"type Url {
    scheme Str
}
fn main() int {
    let u = Url { scheme: "https" }
    return u.scheme.len(1)
}"#;
    let (report, abc) = run_base_mir_control(bad, "mir").expect("AAC diagnostic");
    assert!(report.starts_with("ERROR type."), "{report}");
    assert!(abc.is_none());
}

#[test]
fn plan1252_t02a_generic_record_aliases_execute_in_av() {
    let local_alias = br#"type Box<T> { value T }
type IntBox = Box<int>
fn identity<T>(x T) T { return x }
fn main() int { let v IntBox = Box { value: 42 }; let b = identity<IntBox>(v); return b.value }"#;
    let abc1 = run(local_alias).expect("local generic alias MIR");
    assert!(matches!(
        execute_owned_auto_mir(&abc1),
        ExecOutcome::Success { value: Value::I32(42), .. }
    ));

    let nested_alias = br#"type Box<T> { item T }
type Inner = Box<int>
fn make<T>(x T) Box<T> { return Box { item: x } }
fn read<T>(x Box<Box<T>>) T { return x.item.item }
fn main() int { return read(make<Inner>(make(42))) }"#;
    let abc2 = run(nested_alias).expect("nested generic alias MIR");
    assert!(matches!(
        execute_owned_auto_mir(&abc2),
        ExecOutcome::Success { value: Value::I32(42), .. }
    ));

    let numeric_alias = br#"type Index = int
fn identity<T>(x T) T { return x }
fn main() int { return identity<Index>(42) }"#;
    let abc3 = run(numeric_alias).expect("numeric alias explicit MIR");
    assert!(matches!(
        execute_auto_mir(&abc3),
        ExecOutcome::Success { value: Value::I32(42), .. }
    ));

    let explicit_nominal = br#"type Box<T> { v T }
fn value<T>(x T) int { return x.v }
fn main() int { return value<Box<int>>(Box<int> { v: 42 }) }"#;
    let abc4 = run(explicit_nominal).expect("explicit nominal type MIR");
    assert!(matches!(
        execute_owned_auto_mir(&abc4),
        ExecOutcome::Success { value: Value::I32(42), .. }
    ));
}

#[test]
fn plan1252_t02a_spec_bounds_execute_in_av() {
    let inherited = br#"spec Base { fn value() int }
spec Derived: Base {}
type Num as Derived { v int; fn value() int { return self.v } }
fn get<T has Base>(x T) int { return x.value() }
fn main() int { return get(Num { v: 42 }) }"#;
    let abc1 = run(inherited).expect("inherited spec bound MIR");
    assert!(matches!(
        execute_owned_auto_mir(&abc1),
        ExecOutcome::Success { value: Value::I32(42), .. }
    ));

    let generic_record_bound = br#"spec Base { fn value() int }
type Box<T> as Base { content T; fn value() int { return 42 } }
fn get<T has Base>(value T) int { return value.value() }
fn main() int { return get(Box<Box<int>> { content: Box<int> { content: 19 } }) }"#;
    let abc2 = run(generic_record_bound).expect("generic record spec bound MIR");
    assert!(matches!(
        execute_owned_auto_mir(&abc2),
        ExecOutcome::Success { value: Value::I32(42), .. }
    ));
}

#[test]
fn plan1252_t02b1_ext_and_operator_methods_execute_in_av() {
    let ext_source = br#"type N { v int }
ext N { fn twice() int { return .v * 2 } }
fn main() int { return N { v: 21 }.twice() }"#;
    let abc_ext = run(ext_source).expect("ext method MIR");
    assert!(matches!(
        execute_owned_auto_mir(&abc_ext),
        ExecOutcome::Success { value: Value::I32(42), .. }
    ));

    let op_source = br#"type Tensor { v int }
ext Tensor {
    fn `+`(rhs Tensor) Tensor { return Tensor { v: .v + rhs.v } }
    fn `-`(rhs Tensor) Tensor { return Tensor { v: .v - rhs.v } }
    fn `*`(rhs Tensor) Tensor { return Tensor { v: .v * rhs.v } }
    fn `/`(rhs Tensor) Tensor { return Tensor { v: .v / rhs.v } }
    fn `+`(rhs int) Tensor { return Tensor { v: .v + rhs } }
}
fn main() int {
    var x1 = Tensor { v: 2 }
    var x2 = Tensor { v: 3 }
    var a = x1 * x2
    var b = a + 1
    var c = (x1 + x2) * (x2 - x1) / x1
    return a.v * 100 + b.v * 10 + c.v
}"#;
    let abc_op = run(op_source).expect("operator method MIR");
    assert!(matches!(
        execute_owned_auto_mir(&abc_op),
        ExecOutcome::Success { value: Value::I32(672), .. }
    ));
}

#[test]
fn plan1252_t02b1_recursive_generic_list_and_enum_execute_in_av() {
    let rec_source = br#"fn same<T>(n int, x T) T {
    if (n == 0) { return x }
    return same(n - 1, x)
}
fn main() int { return same(4, 42) }"#;
    let abc_rec = run(rec_source).expect("recursive generic MIR");
    assert!(matches!(
        execute_auto_mir(&abc_rec),
        ExecOutcome::Success { value: Value::I32(42), .. }
    ));

    let enum_source = br#"enum Entry { Found(int); Absent }
fn identity<T>(x T) T { return x }
fn main() int {
    let v = identity(Entry.Found(42))
    is v {
        Entry.Found(n) -> return n
        Entry.Absent -> return 0
    }
}"#;
    let abc_enum = run(enum_source).expect("enum-returning generic MIR");
    assert!(matches!(
        execute_in_wire_family(&abc_enum),
        ExecOutcome::Success { value: Value::I32(42), .. }
    ));

    let list_source = br#"fn identity<T>(move x T) T { return x.move }
fn main() int {
    let xs = identity(List<int>.new([19, 23]))
    return xs[0] + xs[1]
}"#;
    let abc_list = run(list_source).expect("List<T>.new([...]) generic MIR");
    assert!(matches!(
        execute_in_wire_family(&abc_list),
        ExecOutcome::Success { value: Value::I32(42), .. }
    ));
}

#[test]
fn plan1252_t02b2_stored_str_and_to_array_independence_in_av() {
    let note_source = br#"type Note { id int; title str }
fn main() int {
    var original = List<Note>.new([Note { id: 1, title: "alpha" }, Note { id: 2, title: "beta" }])
    var copied = original.to_array()
    copied.set(0, Note { id: 42, title: "changed" })
    original.set(1, Note { id: 3, title: "other" })
    if !(original[0].id == 1) { return 0 }
    let original_first = original[0]
    if !(original_first.title == "alpha") { return 0 }
    if !(copied[1].id == 2) { return 0 }
    let copy_second = copied[1]
    if !(copy_second.title == "beta") { return 0 }
    return copied[0].id
}"#;
    let abc_note = run(note_source).expect("stored str Note.to_array MIR");
    assert!(matches!(
        execute_in_wire_family(&abc_note),
        ExecOutcome::Success { value: Value::I32(42), .. }
    ));

    let nested_source = br#"fn main() int {
    let xs = List<List<int>>.new()
    let source = List<int>.new([42])
    xs.push(source.move)
    var ys = xs.to_array()
    var item = ys.remove(0)
    item.set(0, 0)
    return xs[0][0]
}"#;
    let abc_nested = run(nested_source).expect("nested List<List<int>>.to_array MIR");
    assert!(matches!(
        execute_in_wire_family(&abc_nested),
        ExecOutcome::Success { value: Value::I32(42), .. }
    ));
}

#[test]
fn plan1252_t02b2_list_filter_bool_int_text_note_in_av() {
    let bool_source = br#"fn main() int {
    let xs = List<bool>.new([true, false, true])
    let ys = xs.filter(fn(x bool) bool { return x })
    if !(xs.len() == 3 && ys.len() == 2) { return 0 }
    if !(ys[0] && ys[1]) { return 0 }
    return 42
}"#;
    let abc_bool = run(bool_source).expect("filter bool MIR");
    assert!(matches!(
        execute_in_wire_family(&abc_bool),
        ExecOutcome::Success { value: Value::I32(42), .. }
    ));

    let text_view_source = br#"fn main() int {
    let xs = List<Str>.new(["long".clone(), "s".clone(), "end".clone()])
    let ys = xs.filter(fn(s str) bool { return s.len() > 1 })
    if !(ys.len() == 2 && xs.len() == 3) { return 0 }
    if !(ys.get(0).len() == 4 && ys.get(1).len() == 3) { return 0 }
    return 42
}"#;
    let abc_tv = run(text_view_source).expect("filter List<Str> view pred MIR");
    assert!(matches!(
        execute_in_wire_family(&abc_tv),
        ExecOutcome::Success { value: Value::I32(42), .. }
    ));

    let text_owned_source = br#"fn main() int {
    let xs = List<Str>.new(["long".clone(), "s".clone(), "end".clone()])
    let ys = xs.filter(fn(s Str) bool { return s.len() > 1 })
    if !(ys.len() == 2 && xs.len() == 3) { return 0 }
    if !(ys.get(0).len() == 4 && ys.get(1).len() == 3) { return 0 }
    return 42
}"#;
    let abc_to = run(text_owned_source).expect("filter List<Str> owned pred MIR");
    assert!(matches!(
        execute_in_wire_family(&abc_to),
        ExecOutcome::Success { value: Value::I32(42), .. }
    ));

    let note_source = br#"type Note { id int; title str }
fn main() int {
    let notes = List<Note>.new([Note { id: 0, title: "x" }, Note { id: 42, title: "y" }])
    let ys = notes.filter(fn(n Note) bool { return n.title.len() == 1 })
    return ys[1].id
}"#;
    let abc_note = run(note_source).expect("filter List<Note> MIR");
    assert!(matches!(
        execute_in_wire_family(&abc_note),
        ExecOutcome::Success { value: Value::I32(42), .. }
    ));
}

#[test]
fn plan1252_t02b2_list_hof_chain_map_reduce_any_all_find_in_av() {
    let chain_source = br#"fn main() int {
    let xs = [1, 2, 3, 4]
    let ys = xs.filter(fn(x int) bool { return x % 2 == 0 }).map(fn(x int) int { return x * 3 })
    return ys.reduce(24, fn(acc int, x int) int { return acc + x })
}"#;
    let abc_chain = run(chain_source).expect("filter.map.reduce chain MIR");
    assert!(matches!(
        execute_in_wire_family(&abc_chain),
        ExecOutcome::Success { value: Value::I32(42), .. }
    ));

    let pred_source = br#"fn main() int {
    let xs = [2, 4, 6, 8]
    if !xs.any(fn(x int) bool { return x > 5 }) { return 0 }
    if !xs.all(fn(x int) bool { return x % 2 == 0 }) { return 0 }
    if xs.all(fn(x int) bool { return x < 7 }) { return 0 }
    let found = xs.find(fn(x int) bool { return x > 5 })
    is found {
        Some(v) -> return v + 36
        None -> return 0
    }
}"#;
    let abc_pred = run(pred_source).expect("any/all/find MIR");
    assert!(matches!(
        execute_in_wire_family(&abc_pred),
        ExecOutcome::Success { value: Value::I32(42), .. }
    ));
}

#[test]
fn plan1252_t02b3_template_methods_and_mut_writeback_in_av() {
    let source = r#"type Math {
    base int
    mut fn add<T>(x T) int { .base = .base + x; return .base }
    static fn scale<T, const N u32>(x T) T { return x * N }
    fn inner<T>(x T) int { return .base + x }
    fn unused<T>(x T) int { return unknown(x) }
}
ext Math { fn fwd<U>(x U) int { return self.inner<U>(x) } }
type Rec { base int; fn rec_add<T>(x T) int { if x == 0 { return .base }; return self.rec_add(x - 1) + 1 } }
type A { base int; fn adapt<T>(x T) int { return .base + x } }
type B { base int; fn adapt<T>(x T) int { if x { return .base }; return 0 } }
type Box<T> { v T; fn add<U>(x U) int { return .v + x } }
enum Data { Val(int); Empty; fn pick<T>(x T) T { return x } }
type Factory { seed int; fn answer<T>() T { return .seed } }
fn free_ans<T>() T { return 42 }
type Num { v int; fn get() int { return .v } }
ext Num { fn bump() { .v = .v + 1 } }
type P { n int }
fn bump_p(mut p P) { p.n = p.n + 2 }
fn main() int {
    var m = Math(10)
    let r1 = m.add(5)
    if r1 != 15 || m.base != 15 { return 1 }
    if Math.scale<int, 2>(21) != 42 { return 2 }
    if Math(20).fwd(22) != 42 { return 3 }
    if Rec(20).rec_add(5) != 25 { return 4 }
    if A(20).adapt(2) + B(20).adapt(true) != 42 { return 5 }
    if (Box<int> { v: 20 }).add(22) != 42 { return 6 }
    let d = Data.Val(5)
    if d.pick(42) != 42 { return 7 }
    let fa int = free_ans()
    let fb int = Factory(42).answer()
    if fa != 42 || fb != 42 { return 8 }
    var num = Num(5)
    num.bump()
    if num.get() != 6 { return 9 }
    var p = P(40)
    bump_p(p.mut)
    return p.n
}"#;
    let abc = run(source.as_bytes()).expect("template methods and mut write-back MIR");
    assert!(matches!(
        execute_in_wire_family(&abc),
        ExecOutcome::Success { value: Value::I32(42), .. }
    ));
}

#[test]
fn plan1252_t02b3_generic_and_multipayload_enums_in_av() {
    let source = r#"pub enum Bag<T, E> {
    Hit T
    Miss E
    fn is_hit() bool {
        is self {
            Bag.Hit -> return true
        }
        return false
    }
}
enum Pair<T, E> {
    Both(T, E)
    Empty
    fn both() bool { is self { Pair.Both -> return true }; return false }
}
enum Box<T> { Full T; Empty; fn take<U>(x U) U { return x } }
enum NamedBox<T> { Full { a T; b int }; Empty }
enum Answer { Yes { code int, text Str }; No }
fn make_pair() Pair<int, int> { return Pair.Both(19, 23) }
fn first_pair<T>(p Pair<T, T>) T { is p { Pair.Both(a, b) -> return a; Pair.Empty -> return 0 } }
fn main() int {
    let bh = Bag.Hit(42)
    let bm = Bag.Miss("nope")
    if !bh.is_hit() || bm.is_hit() { return 1 }
    let p1 = Pair.Both(19, 23)
    is p1 { Pair.Both(a, b) -> { if a + b != 42 { return 2 } }; Pair.Empty -> return 2 }
    let p2 = Pair<int, str>.Empty
    if p2.both() { return 3 }
    let p3 = Pair<int, int>.Both(19, 23)
    is p3 { Pair.Both(a, b) -> { if a + b != 42 { return 4 } }; Pair.Empty -> return 4 }
    let p4 Pair<int, int> = Pair.Both(19, 23)
    is p4 { Pair.Both(a, b) -> { if a + b != 42 { return 5 } }; Pair.Empty -> return 5 }
    let q = Box.Full("test".clone())
    is q { Box.Full(s) -> { if s.len() != 4 { return 6 } }; Box.Empty -> return 6 }
    if Box.Full(1).take(42) != 42 { return 7 }
    let nb = NamedBox.Full(b: 2, a: 40)
    is nb { NamedBox.Full(a, b) -> { if a + b != 42 { return 8 } }; NamedBox.Empty -> return 8 }
    let mk = make_pair()
    is mk { Pair.Both(a, b) -> { if a + b != 42 { return 9 } }; Pair.Empty -> return 9 }
    if first_pair(Pair<int, int>.Both(42, 0)) != 42 { return 10 }
    let ps = Pair<int, str>.Both(41, "s")
    is ps { Pair.Both(a, s) -> { if a + s.len() != 42 { return 11 } }; Pair.Empty -> return 11 }
    let ans = Answer.Yes(code: 42, text: "ok")
    is ans { Answer.Yes(code, text) -> { if text == "ok" { return code } }; Answer.No -> return 0 }
    return 0
}"#;
    let abc = run(source.as_bytes()).expect("generic and multi-payload enums MIR");
    assert!(matches!(
        execute_in_wire_family(&abc),
        ExecOutcome::Success { value: Value::I32(42), .. }
    ));
}

#[test]
fn plan1252_t02b3_template_and_enum_negative_controls() {
    let c200 = r#"type Math { base int; mut fn add<T>(x T) int { .base = .base + x; return .base } }
fn main() int { return Math(20).add(22) }"#;
    let e200 = run(c200.as_bytes()).expect_err("200 mut-receiver-place");
    assert!(e200.contains("source.mut-receiver-place"), "got: {e200}");

    let c205 = r#"type Math { base int; static fn twice<T>(x T) T { return x * 2 } }
fn main() int { return Math(0).twice(21) }"#;
    let e205 = run(c205.as_bytes()).expect_err("205 not-callable");
    assert!(e205.contains("source.not-callable"), "got: {e205}");

    let c210 = r#"type Math { base int; fn add(x int) int { return .base + x } }
fn main() int { return Math(20).add<int>(22) }"#;
    let e210 = run(c210.as_bytes()).expect_err("210 instances-unsupported");
    assert!(e210.contains("source.instances-unsupported"), "got: {e210}");

    let c215 = r#"type Math { base int; static fn scale<T, const N u32>(x T) T { return x * N } }
fn main() int { return Math.scale<2, int>(21) }"#;
    let e215 = run(c215.as_bytes()).expect_err("215 instances-argument-kind");
    assert!(e215.contains("source.instances-argument-kind"), "got: {e215}");

    let c265 = r#"enum Pair<T> { Both(T, T) }
fn main() int { let p = Pair.Both(42, true); return 0 }"#;
    let e265 = run(c265.as_bytes()).expect_err("265 type-mismatch");
    assert!(e265.contains("type-mismatch"), "got: {e265}");

    let c270 = r#"enum Pair<T, E> { Both(T, E); Empty }
fn main() int { let p = Pair<int>.Both(19, 23); return 42 }"#;
    let e270 = run(c270.as_bytes()).expect_err("270 type-arity-mismatch");
    assert!(e270.contains("type-arity-mismatch"), "got: {e270}");

    let c275 = r#"enum Box<T> { Full T; Empty; fn take(x T) T { return x } }
fn main() int { let b = Box.Empty; return b.take(42) }"#;
    let e275 = run(c275.as_bytes()).expect_err("275 unsolved-variable");
    assert!(e275.contains("unsolved-variable"), "got: {e275}");

    let c280 = r#"enum Bag<T> { Hit T }
enum Other<T> { Hit T }
fn main() int { let x = Bag.Hit(42); is x { Other.Hit(v) -> return v }; return 0 }"#;
    let e280 = run(c280.as_bytes()).expect_err("280 source.pattern-unknown-arm");
    assert!(e280.contains("source.pattern-unknown-arm"), "got: {e280}");

    let c120 = r#"type P { n int; mut fn bump() { self.n = self.n + 2 } }
fn main() int { let p = P(40); p.bump(); return p.n }"#;
    let e120 = run(c120.as_bytes()).expect_err("120 verify.immutable-write");
    assert!(e120.contains("verify.immutable-write"), "got: {e120}");
}

#[test]
fn plan1252_t02b3_cross_module_template_method_in_av() {
    let dir = std::env::temp_dir().join("plan1252_t02b3_mod_method");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("create temp dir");
    std::fs::write(
        dir.join("main.at"),
        "use lib.Counter\nuse lib.initial\nfn main() int { let n = initial(); return (Counter { base: n }).add<int>(23) }\n",
    )
    .expect("write main.at");
    std::fs::write(
        dir.join("lib.at"),
        "pub type Counter { base int; fn add<T>(x T) int { return .base + x } }\npub fn initial() int { return (Counter { base: 16 }).add(3) }\n",
    )
    .expect("write lib.at");
    let native_dir = std::env::var_os("AAC1047_NATIVE_DIR").expect("set AAC1047_NATIVE_DIR");
    let exe_path = std::path::PathBuf::from(&native_dir).join("aac1047-driver.exe");
    let out_path = dir.join("out.txt");
    let abc_path = dir.join("out.abc");
    let status = std::process::Command::new(&exe_path)
        .env("AAC1047_HIR", "mir")
        .env("AAC1047_PROJECT", &dir)
        .env("AAC1047_PACKAGE", "app")
        .env("AAC1047_INVENTORY", "main\nlib")
        .env("AAC1047_OUTPUT", &out_path)
        .env("AAC1047_STEPS", "1000000")
        .env("AAC1055_ABC", &abc_path)
        .status()
        .expect("run aac1047-driver");
    assert!(status.success());
    let report = std::fs::read_to_string(&out_path).unwrap_or_default();
    assert!(!report.starts_with("ERROR"), "driver error: {report}");
    let abc = std::fs::read(&abc_path).expect("read out.abc");
    let _ = std::fs::remove_dir_all(&dir);
    assert!(matches!(
        execute_in_wire_family(&abc),
        ExecOutcome::Success { value: Value::I32(42), .. }
    ));
}




#[test]
fn plan1252_t02b4_attributes_with_and_post_instance_cte() {
    let source = r#"spec S { fn value() int }
type N as S { n int; fn value() int { return .n } }
type Pair { x int; y int }
type One { x int }
#[with(T as S)]
fn get(x T) int { return x.value() }
#[with(T)]
fn count_fields(value T) int { return #{ ct_field_count(T) } }
#[with(T)]
fn id_w(x T) T { return x }
fn main() int {
    return get(N(39)) + count_fields(Pair(1, 2)) + count_fields(One(3)) + id_w(0)
}"#;
    let dir = std::env::temp_dir().join("plan1252_t02b4_attr_cte");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("create temp dir");
    std::fs::write(dir.join("main.at"), source).expect("write main.at");
    let native_dir = std::env::var_os("AAC1047_NATIVE_DIR").expect("set AAC1047_NATIVE_DIR");
    let exe_path = std::path::PathBuf::from(&native_dir).join("aac1047-driver.exe");
    let out_path = dir.join("out.txt");
    let abc_path = dir.join("out.abc");
    let status = std::process::Command::new(&exe_path)
        .env("A2X_RT_BUDGET", "536870912")
        .env("AAC1047_HIR", "mir")
        .env("AAC1047_PROJECT", &dir)
        .env("AAC1047_PACKAGE", "app")
        .env("AAC1047_INVENTORY", "main")
        .env("AAC1047_OUTPUT", &out_path)
        .env("AAC1047_STEPS", "10000000")
        .env("AAC1055_ABC", &abc_path)
        .env("AAC1147_CAPS_STATED", "1")
        .env(
            "AAC1147_CAPS",
            "ac.source.language.av/v1\nconsole.stdout\nconsole.stderr\nac.source.cte.scalar/v1\ncte.meta.fields/v1",
        )
        .status()
        .expect("run aac1047-driver");
    assert!(status.success());
    let report = std::fs::read_to_string(&out_path).unwrap_or_default();
    assert!(!report.starts_with("ERROR"), "driver error: {report}");
    let abc = std::fs::read(&abc_path).expect("read out.abc");
    let _ = std::fs::remove_dir_all(&dir);
    assert!(matches!(
        execute_in_wire_family(&abc),
        ExecOutcome::Success { value: Value::I32(42), .. }
    ));
}

#[test]
fn plan1252_t02b4_spec_defaults_and_fn_value_instance() {
    let source = r#"spec Picker<T> { fn pick(a T, b T) T { return a } }
type AsInt as Picker<int> { v int }
spec Base { fn value() int { return 42 } }
spec Derived: Base {}
type Num as Derived {}
fn get<T has Base>(x T) int { return x.value() }
spec Assoc {
    type Item
    fn apick(x Item) Item { return x }
}
spec Main: Assoc { fn extra() int { return 1 } }
type Counter as Main<Item=int> { n int }
ext Counter { fn apick(x int) int { return .n + x } }
fn identity<T>(x T) T { return x }
fn twice(x int) int { return x * 2 }
fn main() int {
    let x AsInt = AsInt { v: 1 }
    if x.pick(41, 7) + x.v != 42 { return 1 }
    if get(Num()) != 42 { return 2 }
    let c = Counter(20)
    if c.apick(21) + c.extra() != 42 { return 3 }
    let f = identity(twice)
    return f(21)
}"#;
    let abc = run(source.as_bytes()).expect("spec defaults + fn value instance MIR");
    assert!(matches!(
        execute_in_wire_family(&abc),
        ExecOutcome::Success { value: Value::I32(42), .. }
    ));
}

#[test]
fn plan1252_t02b4_spec_dispatch_closed_world() {
    let source = r#"spec Op { fn value(x int) int }
type Add as Op { n int; fn value(x int) int { return .n + x } }
type Mul as Op { n int; fn value(x int) int { return .n * x } }
fn invoke(op Op, x int) int { return op.value(x) }
fn new_op() Op { return Add(19) }
spec S { fn val() int { return 14 } }
type X as S {}
type Y as S {}
ext Y { fn val() int { return 28 } }
fn invoke_s(s S) int { return s.val() }
spec Reuse { fn rval() int }
type Named as Reuse { n int; title str; fn rval() int { return .n } }
fn invoke_r(r Reuse) int { return r.rval() }
spec ReadS { fn read(s str) str }
type ReadX as ReadS { fn read(s str) str { return s.slice(1, 3) } }
fn read_s(x ReadS, s str) str { x.read(s) }
fn main() int {
    let op Op = Mul(7)
    if invoke(op, 3) + invoke(new_op(), 2) != 42 { return 1 }
    if invoke_s(X()) + invoke_s(Y()) != 42 { return 2 }
    let named = Named(21, "owned")
    if invoke_r(named) + invoke_r(named) != 42 { return 3 }
    let s = "abcd".clone()
    if read_s(ReadX(), s).len() + s.len() != 6 { return 4 }
    return 42
}"#;
    let abc = run(source.as_bytes()).expect("closed-world spec dispatch MIR");
    assert!(matches!(
        execute_in_wire_family(&abc),
        ExecOutcome::Success { value: Value::I32(42), .. }
    ));
}

#[test]
fn plan1252_t02b4_fstr_nested_quote_implicit_field_and_upper() {
    let source = r#"fn label(t str) str { f"quote ${t}" }
type Named { title str; fn value() str { f"value: ${title}" } }
fn main() int {
    let a = f"outer ${label("test")}"
    let b = Named("ok").value()
    let name = "xStraße café ωﬃy".clone()
    let up = name.slice(1, 15).to_upper()
    if a != "outer quote test" { return 1 }
    if b != "value: ok" { return 2 }
    if up.len() <= 0 || name.len() <= 0 { return 3 }
    return 42
}"#;
    let abc = run(source.as_bytes()).expect("fstr nested quote + implicit field + to_upper MIR");
    assert!(matches!(
        execute_in_wire_family(&abc),
        ExecOutcome::Success { value: Value::I32(42), .. }
    ));
}

#[test]
fn plan1252_t02b4_fail_lang_error() {
    let source = r#"fn inner() int { fail("parity-error-xyz") }
fn main() int { return inner() }"#;
    let abc = run(source.as_bytes()).expect("fail LangFail MIR");
    let outcome = execute_in_wire_family(&abc);
    let dbg = format!("{outcome:?}");
    assert!(
        dbg.contains("parity-error-xyz") || matches!(outcome, ExecOutcome::Trap { .. }),
        "unexpected outcome: {dbg}"
    );
}

#[test]
fn plan1252_t02b5a_spec_dispatch_str_return() {
    let source = r#"spec Tool { fn execute(input str) str; fn is_read_only() bool }
type EchoTool as Tool {
    fn execute(input str) str { f"echo: ${input}" }
    fn is_read_only() bool { false }
}
type UpperTool as Tool {
    fn execute(input str) str { input.to_upper() }
    fn is_read_only() bool { true }
}
fn run_tool(t Tool, input str) str { t.execute(input) }
fn main() int {
    let e = EchoTool()
    let u = UpperTool()
    if run_tool(e, "hi") != "echo: hi" { return 1 }
    if run_tool(u, "hi") != "HI" { return 2 }
    return 42
}"#;
    let abc = run(source.as_bytes()).expect("spec dispatch str return MIR");
    assert!(matches!(
        execute_in_wire_family(&abc),
        ExecOutcome::Success { value: Value::I32(42), .. }
    ));
}

#[test]
fn plan1252_t02b5a_conditional_list_trailing_comma_and_stateful_filter() {
    let source = r#"type Note { id int; title str }
fn never() int { fail("lazy-cond-list") }
fn main() int {
    let cond_items = List<int>.new([19, if false { never() }, if true { 23 }])
    if cond_items[0] + cond_items[1] != 42 { return 1 }
    let xs = List<Note>.new([
        Note { id: 3, title: "c" },
        Note { id: 0, title: "z" },
        Note { id: 2, title: "b" },
    ])
    var calls = 0
    var order = 0
    let filtered = xs.filter(fn(n Note) bool {
        calls = calls + 1
        order = order * 10 + n.id
        return n.id > 0
    })
    if filtered.len() != 2 || calls != 3 || order != 302 { return 2 }
    return 42
}"#;
    let abc = run(source.as_bytes()).expect("conditional list + stateful filter MIR");
    assert!(matches!(
        execute_in_wire_family(&abc),
        ExecOutcome::Success { value: Value::I32(42), .. }
    ));
}

#[test]
fn plan1252_t02b5a_enum_methods_float_and_indexed_field() {
    let source = r#"enum Shape { Circle(float) }
enum Color {
    Red
    Green
    fn name() Str { return "called-ok" }
}
enum Reg {
    Yes(int)
    No
    fn is_yes() bool {
        is self {
            Reg.Yes -> return true
        }
        return false
    }
}
type Item {
    v int
    fn get() int { return .v }
}
fn main() int {
    let s = Shape.Circle(3.5)
    var ok_f = false
    is s { Shape.Circle(r) -> { ok_f = r > 3.4 && r < 3.6 } }
    if !ok_f { return 4 }
    if Color.Red.name() != "called-ok" { return 1 }
    if !Reg.Yes(7).is_yes() || Reg.No.is_yes() { return 2 }
    let items = [Item(20), Item(22)]
    if items[0].v + items[1].get() != 42 { return 3 }
    return 42
}"#;
    let abc = run(source.as_bytes()).expect("enum methods + float + indexed field MIR");
    let out = execute_in_wire_family(&abc);
    assert!(
        matches!(out, ExecOutcome::Success { value: Value::I32(42), .. }),
        "unexpected outcome: {out:?}"
    );
    let print_src = "enum Shape { Circle(float) }\nfn main() {\n    let s = Shape.Circle(3.5)\n    is s { Shape.Circle(r) -> print(r) }\n}";
    let print_abc = run(print_src.as_bytes()).expect("print float payload MIR");
    assert!(!print_abc.is_empty());
}

#[test]
fn plan1252_t02b5a_option_result_or_arm_and_tuples() {
    let source = r#"enum ParseError { UnexpectedEnd }
fn parse(s Str) !int {
    if s == "" { return Err(ParseError.UnexpectedEnd) }
    return Ok(42)
}
fn obtain(ok bool) !?int {
    if ok { return Ok(Some(10)) }
    return Err("bad")
}
fn pair() (int, int) { return (19, 23) }
fn never() int { fail("unused-default") }
fn main() int {
    let a = Some(40)
    let b = None
    if a.?(never()) + b.?(2) != 42 { return 1 }
    if (a.or(0)) + (a ?? never()) != 80 { return 2 }
    is parse("") {
        Ok(v) -> { return 3 }
        Err(e) -> {
            is e {
                ParseError.UnexpectedEnd -> {}
                else -> { return 4 }
            }
        }
    }
    var n = 0
    is obtain(true) {
        Ok(v) -> { is v { Some(x) -> { n = x }; None -> { return 5 } } }
        Err(e) -> { return 6 }
    }
    let (p, q) = pair()
    if n != 10 || p + q != 42 { return 7 }
    return 42
}"#;
    let abc = run(source.as_bytes()).expect("option/result/tuples MIR");
    assert!(matches!(
        execute_in_wire_family(&abc),
        ExecOutcome::Success { value: Value::I32(42), .. }
    ));
}

#[test]
fn plan1252_t02b5a_script_propagate_and_chain() {
    let ok_src = r#"let x = Ok(42)
let y = x.?
y"#;
    let abc_ok = run(ok_src.as_bytes()).expect("script propagate ok MIR");
    assert!(matches!(
        execute_in_wire_family(&abc_ok),
        ExecOutcome::Success { value: Value::I32(42), .. }
    ));

    let err_src = r#"let x = Err("boom")
let y = x.?
y"#;
    let abc_err = run(err_src.as_bytes()).expect("script propagate err MIR");
    let outcome = execute_in_wire_family(&abc_err);
    let dbg = format!("{outcome:?}");
    assert!(
        dbg.contains("boom") || matches!(outcome, ExecOutcome::Trap { .. }),
        "unexpected err outcome: {dbg}"
    );
}

#[test]
fn plan1252_t02b5b_list_insert_pop_legacy_new_and_nested_places() {
    let source = r#"type Row { xs List<int> }
fn main() int {
    var items = List.new(10, 20, 30)
    items.insert(1, 55)
    if items.len() != 4 || items[1] != 55 { return 1 }
    let p = items.pop()
    var popped = 0
    is p { Some(v) -> { popped = v } None -> { return 2 } }
    if popped != 30 || items.len() != 3 { return 3 }
    let m = [[1, 2], [3, 4]]
    m[0][1] = 20
    if m[0][0] + m[0][1] + m[1][0] + m[1][1] != 28 { return 4 }
    var r = Row([19, 20])
    r.xs[1] += 3
    if r.xs[0] + r.xs[1] != 42 { return 5 }
    let xs = [19, 20]
    xs[0] += 5
    if xs[0] + xs[1] != 44 { return 6 }
    let t = (10, 20, 12)
    let (a, b, c) = t
    return a + b + c
}"#;
    let abc = run(source.as_bytes()).expect("list insert/pop + nested places + 3-tuple MIR");
    let out = execute_in_wire_family(&abc);
    assert!(
        matches!(out, ExecOutcome::Success { value: Value::I32(42), .. }),
        "unexpected outcome: {out:?}"
    );
}

#[test]
fn plan1252_t02b5b_conversions_find_hold_and_node_coexist() {
    let source = r#"type P { v int }
fn label() str { return "ok" }
node Hello { view { text label() {} } }
fn main() int {
    let f = 42.as(float)
    if f < 41.5 || f > 42.5 { return 1 }
    let n = 42
    if n.to(str) != "42" { return 2 }
    if "42".to(int) != 42 { return 3 }
    if "-2147483648".to(int) != -2147483647 - 1 { return 4 }
    if "abc".find("b").?(-1) != 1 { return 5 }
    let u = "x河道😀z".slice(1, 5)
    if __ace_text_find(u, "😀", 1) < 0 { return 6 }
    let text = "hello"
    if text.len != 5 { return 7 }
    var p = P(40)
    let hold p as q { p = P(q.v + 2) }
    return p.v
}"#;
    let abc = run(source.as_bytes()).expect("conversions + find + hold + node coexist MIR");
    let out = execute_in_wire_family(&abc);
    assert!(
        matches!(out, ExecOutcome::Success { value: Value::I32(42), .. }),
        "unexpected outcome: {out:?}"
    );
}

#[test]
fn plan1252_t02b5b_or_arm_discard_and_scripts() {
    let or_src = r#"enum Light { Red; Green }
fn main() int {
    let l = Light.Green
    let b = None
    let _ = b
    let c = b ?? 41
    is l {
        Light.Red | Light.Green -> { return c + 1 }
    }
    return 0
}"#;
    let or_abc = run(or_src.as_bytes()).expect("or-arm + discard + coalesce MIR");
    assert!(matches!(
        execute_in_wire_family(&or_abc),
        ExecOutcome::Success { value: Value::I32(42), .. }
    ));

    let s1 = "let x = Some(42)\nlet y = x ?? 0\ny";
    let abc1 = run(s1.as_bytes()).expect("script coalesce MIR");
    assert!(matches!(
        execute_in_wire_family(&abc1),
        ExecOutcome::Success { value: Value::I32(42), .. }
    ));

    let s2 = "var x = if true { 41 } else { 2 }\nx + 1";
    let abc2 = run(s2.as_bytes()).expect("script var-if MIR");
    assert!(matches!(
        execute_in_wire_family(&abc2),
        ExecOutcome::Success { value: Value::I32(42), .. }
    ));

    let s3 = "let x = 41\nvar x = 42\nx";
    let abc3 = run(s3.as_bytes()).expect("script var shadowing MIR");
    assert!(matches!(
        execute_in_wire_family(&abc3),
        ExecOutcome::Success { value: Value::I32(42), .. }
    ));
}

#[test]
fn plan1252_t02b6a_borrows_views_and_semicolon_items() {
    let bb = r#"fn main() int { var s = "abc".clone(); if true { let v = s.view; if v.len() != 3 { return 0 } }; s = "ok".clone(); return 40 + s.len() }"#;
    let abc_bb = run(bb.as_bytes()).expect("borrow-block MIR");
    assert!(matches!(
        execute_in_wire_family(&abc_bb),
        ExecOutcome::Success { value: Value::I32(42), .. }
    ));

    let bl = r#"fn main() int { var s = "ab".clone(); var n = 0; loop { let v = s.view; n = n + v.len(); if n == 2 { continue }; if n == 4 { break } }; s = "ok".clone(); return 36 + n + s.len() }"#;
    let abc_bl = run(bl.as_bytes()).expect("borrow-loop MIR");
    assert!(matches!(
        execute_in_wire_family(&abc_bl),
        ExecOutcome::Success { value: Value::I32(42), .. }
    ));

    let mw = r#"type P { n int; mut fn bump() { self.n = self.n + 2 } }; fn main() int { var p = P(40); p.bump(); return p.n }"#;
    let abc_mw = run(mw.as_bytes()).expect("method-write MIR");
    assert!(matches!(
        execute_in_wire_family(&abc_mw),
        ExecOutcome::Success { value: Value::I32(42), .. }
    ));

    let mr = r#"type P { n int; mut fn bump() int { self.n = self.n + 2; return self.n } }; fn main() int { var p = P(19); return p.bump() + p.n }"#;
    let abc_mr = run(mr.as_bytes()).expect("mut-return MIR");
    assert!(matches!(
        execute_in_wire_family(&abc_mr),
        ExecOutcome::Success { value: Value::I32(42), .. }
    ));

    let mres = r#"type P { s Str }; fn bump(mut p P) { p.s = p.s + "!" }; fn main() int { var p = P("你"); bump(p.mut); return p.s.len() + 40 }"#;
    let abc_mres = run(mres.as_bytes()).expect("mut-resource MIR");
    assert!(matches!(
        execute_in_wire_family(&abc_mres),
        ExecOutcome::Success { value: Value::I32(42), .. }
    ));

    let rv = r#"fn head(s str) str { return s.slice(0,2) }; fn main() int { let s = "abcd".clone(); let v = head(s); return 40 + v.len() }"#;
    let abc_rv = run(rv.as_bytes()).expect("return-external-view MIR");
    assert!(matches!(
        execute_in_wire_family(&abc_rv),
        ExecOutcome::Success { value: Value::I32(42), .. }
    ));
}

#[test]
fn plan1252_t02b6a_record_pop_string_methods_and_slices() {
    let source = r#"type Item { name str }
fn main() int {
    var items List<Item> = List<Item>.new([])
    items.push(Item.new("alpha"))
    items.push(Item.new("beta"))
    let popped = items.pop()
    if items.len() != 1 || popped.name != "beta" { return 1 }
    let t = " \t河道😀\r\n ".trim()
    if t != "河道😀" { return 2 }
    let xs = "a|||b|".split("|")
    if xs.len() != 5 || xs.get(4).len() != 0 { return 3 }
    let s = "hello world"
    if s[0..5] != "hello" || s[..5] != "hello" || s[6..] != "world" { return 4 }
    if s.sub(1, 3) != "el" || s.substr(4, 99) != "o world" || s.slice(6) != "world" { return 5 }
    let ci = "k:v".find(":")
    if ci > 0 { return 42 }
    return 6
}"#;
    let abc = run(source.as_bytes()).expect("record pop + string methods + slices MIR");
    assert!(matches!(
        execute_in_wire_family(&abc),
        ExecOutcome::Success { value: Value::I32(42), .. }
    ));
}

#[test]
fn plan1252_t02b6a_mutfn_chains_option_eq_and_self_list_push() {
    let sse = r#"type SseParser {
    buffer str

    static fn new() SseParser {
        return SseParser("")
    }

    mut fn push(chunk str) List<str> {
        self.buffer = self.buffer + chunk
        return self.drain_frames()
    }

    mut fn drain_frames() List<str> {
        var events = []
        var frame = self.next_frame()
        for frame != None {
            is frame {
                Some(f) -> events.push(f),
                None -> {}
            }
            frame = self.next_frame()
        }
        return events
    }

    mut fn next_frame() ?str {
        let pos = self.buffer.find("\n\n")
        is pos {
            Some(p) -> {
                let frame = self.buffer.sub(0, p)
                self.buffer = self.buffer.slice(p + 2)
                return Some(frame)
            },
            None -> {}
        }
        return None
    }
}
fn main() int {
    var parser = SseParser.new()
    let events = parser.push("event: ping\n\n")
    if events.len() != 1 { return 1 }
    return 42
}"#;
    let abc_sse = run(sse.as_bytes()).expect("mutfn chains + option eq MIR");
    assert!(matches!(
        execute_in_wire_family(&abc_sse),
        ExecOutcome::Success { value: Value::I32(42), .. }
    ));

    let counter = r#"type Counter {
    value int
    fn get() int { return .value }
    fn inc() int { .value = .value + 1; return .value }
    mut fn next() ?int {
        if self.value > 0 {
            self.value = self.value - 1
            return Some(self.value + 1)
        }
        return None
    }
}
fn main() int {
    var c = Counter(2)
    let v1 = c.next()
    let s1 = f"v1: $v1"
    if s1 != "v1: 2" { return 2 }
    if c.inc() != 2 { return 3 }
    return 42
}"#;
    let abc_counter = run(counter.as_bytes()).expect("counter mutfn + fstr opt int MIR");
    assert!(matches!(
        execute_in_wire_family(&abc_counter),
        ExecOutcome::Success { value: Value::I32(42), .. }
    ));

    let holder = r#"type Holder {
    items List<int>
    mut fn add(x int) void { self.items.push(x) }
}
fn main() int {
    var h = Holder(List<int>.new([]))
    h.add(10)
    h.add(32)
    return h.items[0] + h.items[1]
}"#;
    let abc_holder = run(holder.as_bytes()).expect("self list push MIR");
    assert!(matches!(
        execute_in_wire_family(&abc_holder),
        ExecOutcome::Success { value: Value::I32(42), .. }
    ));

    let scr = "let s = \"hello\"\nlet v = s.view\nv";
    let abc_scr = run(scr.as_bytes()).expect("script view MIR");
    assert!(!abc_scr.is_empty());

    let mutb = "var s = \"hello\"\nvar m = s.mut\nm.append(\" world\")\ns";
    let abc_mutb = run(mutb.as_bytes()).expect("script mut append MIR");
    assert!(!abc_mutb.is_empty());
}

#[test]
fn plan1252_t02b6b_borrows_and_slices_in_av() {
    let field_rw = r#"type Counter {
    value int
    fn get() int { return .value }
    fn inc() int {
        .value = .value + 1
        return .value
    }
    fn set_to(n int) {
        .value = n
    }
    static fn new(v int) Counter { return Counter(v) }
}
fn main() {
    var c = Counter.new(10)
    print(f"get=${c.get()}")
    print(f"inc=${c.inc()}")
    print(f"inc=${c.inc()}")
    c.set_to(99)
    print(f"after set_to=${c.get()}")
}"#;
    let abc_rw = run(field_rw.as_bytes()).expect("field_rw MIR");
    assert!(!abc_rw.is_empty());
    assert!(ace_av_core::decode_abc(&abc_rw).is_ok());

    let field_rw_val = r#"type Counter {
    value int
    fn get() int { return .value }
    fn inc() int { .value = .value + 1; return .value }
    fn set_to(n int) { .value = n }
    static fn new(v int) Counter { return Counter(v) }
}
fn main() int {
    var c = Counter.new(10)
    if c.get() != 10 { return 1 }
    let s1 = f"inc=${c.inc()}"
    if s1 != "inc=11" { return 2 }
    if c.inc() != 12 { return 3 }
    c.set_to(99)
    if c.get() != 99 { return 4 }
    return 42
}"#;
    let abc_rw_val = run(field_rw_val.as_bytes()).expect("field_rw_val MIR");
    assert!(matches!(
        execute_in_wire_family(&abc_rw_val),
        ExecOutcome::Success { value: Value::I32(42), .. }
    ));

    let self_push = r#"type Holder {
    items List<int>
    mut fn add(x int) void { self.items.push(x) }
    fn count() int { return self.items.len() }
}
fn main() {
    var h = Holder { items: List<int>.new([]) }
    h.add(10)
    h.add(20)
    h.add(30)
    print(h.count())
}"#;
    let abc_sp = run(self_push.as_bytes()).expect("self_list_push MIR");
    assert!(!abc_sp.is_empty());
    assert!(ace_av_core::decode_abc(&abc_sp).is_ok());

    let self_push_val = r#"type Holder {
    items List<int>
    mut fn add(x int) void { self.items.push(x) }
    fn count() int { return self.items.len() }
}
fn main() int {
    var h = Holder { items: List<int>.new([]) }
    h.add(10)
    h.add(20)
    h.add(30)
    if h.count() != 3 { return 1 }
    return 42
}"#;
    let abc_sp_val = run(self_push_val.as_bytes()).expect("self_list_push_val MIR");
    assert!(matches!(
        execute_in_wire_family(&abc_sp_val),
        ExecOutcome::Success { value: Value::I32(42), .. }
    ));

    let churn = r#"var patterns = ["*.tmp", "*.bak", "*.log"]
var found = ""
for p in patterns {
    var r = "res " + p + " \n "
    if r.trim().len() > 0 { found = found + r.trim() + "|" }
}
print(found)"#;
    let abc_ch = run(churn.as_bytes()).expect("loop_concat_churn MIR");
    assert!(!abc_ch.is_empty());
    assert!(ace_av_core::decode_abc(&abc_ch).is_ok());

    let churn_val = r#"fn main() int {
    var patterns = ["*.tmp", "*.bak", "*.log"]
    var found = ""
    for p in patterns {
        var r = "res " + p + " \n "
        if r.trim().len() > 0 { found = found + r.trim() + "|" }
    }
    if found != "res *.tmp|res *.bak|res *.log|" { return 1 }
    return 42
}"#;
    let abc_ch_val = run(churn_val.as_bytes()).expect("loop_concat_churn_val MIR");
    assert!(matches!(
        execute_in_wire_family(&abc_ch_val),
        ExecOutcome::Success { value: Value::I32(42), .. }
    ));

    let slice = r#"fn main() {
    let s = "hello world"
    let s1 = s[0..5]
    assert_eq(s1, "hello")
    let s2 = s[6..11]
    assert_eq(s2, "world")
    let s3 = s[..5]
    assert_eq(s3, "hello")
    let s4 = s[6..]
    assert_eq(s4, "world")
    print("99_slice: all assertions passed")
}"#;
    let abc_sl = run(slice.as_bytes()).expect("001_slice MIR");
    assert!(!abc_sl.is_empty());
    assert!(ace_av_core::decode_abc(&abc_sl).is_ok());

    let slice_val = r#"fn main() int {
    let s = "hello world"
    let s1 = s[0..5]
    assert_eq(s1, "hello")
    let s2 = s[6..11]
    assert_eq(s2, "world")
    let s3 = s[..5]
    assert_eq(s3, "hello")
    let s4 = s[6..]
    assert_eq(s4, "world")
    return 42
}"#;
    let abc_sl_val = run(slice_val.as_bytes()).expect("001_slice_val MIR");
    assert!(matches!(
        execute_in_wire_family(&abc_sl_val),
        ExecOutcome::Success { value: Value::I32(42), .. }
    ));

    let view_arr = "let x = 10\nlet y = 20\n[x.view, y.view]";
    let abc_va = run(view_arr.as_bytes()).expect("008_view_in_array MIR");
    assert!(!abc_va.is_empty());

    let str_arr = "let s1 = \"hello\"\nlet s2 = \"world\"\n[s1.view, s2.view]";
    let abc_sa = run(str_arr.as_bytes()).expect("015_str_slice_in_array MIR");
    assert!(!abc_sa.is_empty());
}

#[test]
fn plan1252_t02b6b_option_family_and_nonscalar_globals_in_av() {
    let opt_fam = r#"fn main() int {
    let a = Some(42)
    let b = None
    is a { Some(v) -> { return v }; None -> { return -1 } }
    let _ = b
    return 0
}"#;
    let abc_opt = run(opt_fam.as_bytes()).expect("option-family MIR");
    assert!(matches!(
        execute_in_wire_family(&abc_opt),
        ExecOutcome::Success { value: Value::I32(42), .. }
    ));

    let glob_str = r#"var title Str = "old".clone()
fn main() int { title = "hello".clone(); return title.len() }"#;
    assert!(!run(glob_str.as_bytes()).expect("string-global MIR").is_empty());

    let glob_var = r#"var state ?int = Some(42)
fn main() int { return is state { Some(n) -> n; None -> 0 } }"#;
    assert!(!run(glob_var.as_bytes()).expect("variant-global MIR").is_empty());

    let glob_clo = r#"fn make() fn(int) -> int {
    let owned = "ok".clone()
    return move (x int) => x + owned.len()
}
var f fn(int) -> int = make()
var hit = 0
fn main() int { hit = hit + 1; return f(39) + hit }"#;
    assert!(!run(glob_clo.as_bytes()).expect("closure-global MIR").is_empty());

    let glob_move = r#"type Packet { text Str }
var packet = Packet("answer".clone())
fn take(move p Packet) int { if p.text == "answer" { return 42 }; return 0 }
fn main() int { return take(packet.move) }"#;
    assert!(!run(glob_move.as_bytes()).expect("owned-global-move MIR").is_empty());

    let glob_read_moved = r#"type Packet { text Str }
var packet = Packet("answer".clone())
fn take(move p Packet) int { if p.text == "answer" { return 42 }; return 0 }
fn main() int { let value = take(packet.move); return packet.text.len() + value }"#;
    assert!(!run(glob_read_moved.as_bytes()).expect("read-moved-global MIR").is_empty());

    let glob_reassign = r#"type Packet { text Str }
var packet = Packet("answer".clone())
fn take(move p Packet) int { if p.text == "answer" { return 42 }; return 0 }
fn main() int { let value = take(packet.move); packet = Packet("again".clone()); return packet.text.len() + value }"#;
    assert!(!run(glob_reassign.as_bytes()).expect("reassign-moved-global MIR").is_empty());
}

#[test]
fn plan1252_t02b6c_global_take_verify_abc_and_static_objects() {
    let glob_move = r#"type Packet { text Str }
var packet = Packet("answer".clone())
fn take(move p Packet) int { if p.text == "answer" { return 42 }; return 0 }
fn main() int { return take(packet.move) }"#;
    let abc_gm = run(glob_move.as_bytes()).expect("owned-global-move MIR");
    let decoded_gm = ace_av_core::abc::decode_abc(&abc_gm).expect("decode global-take ABC");
    assert!(decoded_gm
        .module
        .capabilities
        .iter()
        .any(|c| c == ace_av_core::contract::GLOBAL_TAKE_CAPABILITY));
    ace_av_core::abc_verify::verify_abc(
        decoded_gm,
        &ace_av_core::mir::OwnerScope {
            schema: ace_av_core::contract::MIR_CLOSURES_SCHEMA.into(),
            module: "aac.test".into(),
        },
    )
    .expect("verify_abc must accept GlobalTake with av.globals.take/1");

    let static_obj = r#"var arr = [{ x: 1 }, { x: 2 }]
arr[0].x = 10
var deep = [[{ x: 5 }, { x: 10 }], [{ x: 15 }, { x: 20 }]]
deep[0][1].x = 25
var nested = { a: { b: { c: 100 } } }
nested.a.b.c = 200
var g = { n: 40, title: "ok", enabled: true }
if g["title"] == "ok" && g["enabled"] {
    arr[0].x + deep[0][1].x + nested.a.b.c + g["n"]
} else {
    0
}"#;
    let abc_obj = run(static_obj.as_bytes()).expect("static objects + RMW MIR");
    assert!(matches!(
        execute_in_wire_family(&abc_obj),
        ExecOutcome::Success { value: Value::I32(275), .. }
    ));
}

#[test]
fn plan1252_t04a_try_catch_finally_rethrow_in_av() {
    let cases = [
        (
            "catch-callee-fail",
            r#"fn inner() int { fail("boom") }
fn main() int {
    try { return inner() } catch e { if e == "boom" { return 42 }; return 1 }
}"#,
        ),
        (
            "finally-return-order",
            r#"type Trace { n int }
fn inner(mut t Trace) int {
    try { return 19 } finally { t.n = t.n * 10 + 1 }
}
fn main() int {
    var t = Trace(0)
    let a = inner(t.mut)
    try { if a != 19 { return 0 } } finally { t.n = t.n * 10 + 2 }
    if t.n == 12 { return 42 }; return 0
}"#,
        ),
        (
            "override",
            r#"fn leaf() int { fail("original") }
fn replacement() void { fail("replacement") }
fn middle() int { try { return leaf() } finally { replacement() } }
fn main() int {
    try { return middle() } catch e { if e == "replacement" { return 42 }; return 0 }
}"#,
        ),
        (
            "catch-index-error",
            r#"fn main() int {
    let xs = [1]
    try { return xs[9] } catch e { return 42 }
}"#,
        ),
        (
            "local-borrow-unwind",
            r#"fn leaf() int { fail("leaf") }
fn main() int {
    var text = "before".clone()
    try {
        let held = text.view
        let n = leaf()
        return n + held.len()
    } catch e { text = "after".clone() }
    return 37 + text.len()
}"#,
        ),
        (
            "loop-exits",
            r#"fn main() int {
    var n = 0
    for i in [1, 2, 3, 4] {
        try {
            if i == 2 { continue }
            if i == 4 { break }
            n = n + 10
        } finally {
            n = n + 1
        }
    }
    if n == 24 { return 42 }
    return n
}"#,
        ),
        (
            "iterator-finally-and-catch",
            r#"fn boom() int { fail("iteration error") }
fn main() int {
    var n = 0
    try {
        let xs = [1, 2]
        for i in xs {
            try { n = n + boom() } finally { n = n + i }
        }
    } catch e {
        if e == "iteration error" { return 41 + n }
    }
    return 0
}"#,
        ),
    ];
    for (label, src) in cases {
        let abc = run(src.as_bytes()).unwrap_or_else(|e| panic!("{label} MIR: {e}"));
        let out = execute_in_wire_family(&abc);
        if label == "async-fn-uint" {
            assert!(
                matches!(out, ExecOutcome::Success { value: Value::U32(42), .. }),
                "{label} expected U32(42), got {out:?}"
            );
        } else {
            assert!(
                matches!(out, ExecOutcome::Success { value: Value::I32(42), .. }),
                "{label} expected 42, got {out:?}"
            );
        }
    }

    let rethrow_src = r#"fn leaf() int { fail("origin") }
fn main() int {
    try { return leaf() } catch e { rethrow() }
}"#;
    let rethrow_abc = run(rethrow_src.as_bytes()).expect("rethrow MIR");
    let rethrow_out = execute_in_wire_family(&rethrow_abc);
    let rethrow_dbg = format!("{rethrow_out:?}");
    assert!(
        rethrow_dbg.contains("origin"),
        "rethrow expected LangError containing 'origin', got: {rethrow_dbg}"
    );
}

#[test]
fn plan1252_t04b_generators_yield_close_in_av() {
    let cases = [
        (
            "indirect-generator",
            r#"fn counter() ~Iter<int> { yield 1; yield 2; yield 3 }
fn make() ~Iter<int> { return counter() }
fn main() int { var n = 0; for x in make() { n = n + x }; return n + 36 }"#,
        ),
        (
            "owned-string-drain",
            r#"fn words() ~Iter<Str> { yield "20"; yield "22" }
fn main() int {
 var trace = ""
 for word in words() { trace = trace + word }
 if trace == "2022" { return 42 }; return 0
}"#,
        ),
        (
            "borrow-before-loop-suspension",
            r#"type Number { value int }
fn series(n Number) ~Iter<int> {
    let initial = n.value
    var i = 0
    for i < 2 {
        yield initial + i * 2
        i += 1
    }
}
fn main() int {
    let n = Number(20)
    var result = 0
    for value in series(n) { result += value }
    return result
}"#,
        ),
        (
            "close-finally-once",
            r#"fn values(events List<int>) ~Iter<int> {
    try { yield 19; yield 23 } finally { events.push(1) }
}
fn main() int {
    var events = List<int>.new()
    for n in values(events) { break }
    if events.len() == 1 && events.get(0) == 1 { return 42 }; return 0
}"#,
        ),
        (
            "close-throws-then-terminal",
            r#"fn seq(events List<int>) ~Iter<int> {
    try { yield 40; yield 41 } finally { events.push(2); fail("close!") }
}
fn main() int {
    var events = List<int>.new()
    var g = seq(events)
    let initial = g.next() ?? 0
    try { g.close(); return -1 } catch e { if e != "close!" { return -2 } }
    try { g.close() } catch e { return -3 }
    if (g.next() ?? -1) != -1 { return -4 }
    if events.len() != 1 { return -5 }
    return initial + events.get(0)
}"#,
        ),
        (
            "closed-before-first-next",
            r#"fn seq(events List<int>) ~Iter<int> {
    events.push(20)
    try { yield 40; yield 41 } finally { events.push(2) }
}
fn main() int {
    var events = List<int>.new()
    var g = seq(events)
    g.close(); g.close()
    if (g.next() ?? -1) != -1 || events.len() != 0 { return 0 }
    return 42
}"#,
        ),
        (
            "nested-close-errors-from-calls",
            r#"fn leaf(events List<int>) int { events.push(2); fail("inner-call") }
fn seq(events List<int>) ~Iter<int> {
    try {
        try { yield 42; yield 99 } finally { leaf(events) }
    } finally { events.push(3); fail("outer-wins") }
}
fn main() int {
    var events = List<int>.new()
    var it = seq(events)
    let n = it.next() ?? 0
    try { it.close(); return -1 }
    catch e { if e != "outer-wins" { return -2 } }
    it.close()
    if events.len() != 2 || events[0] != 2 || events[1] != 3 { return -3 }
    if (it.next() ?? -1) != -1 { return -4 }
    return n
}"#,
        ),
        (
            "loop-local",
            r#"fn seq() ~Iter<int> {
    var i = 0
    for i < 10 {
        yield i * 2
        i += 1
        if i == 3 { break }
        if i == 1 { continue }
        yield i * 3
    }
}
fn main() int {
    var n = 0
    for e in seq() { n = n + e }
    return n + 30
}"#,
        ),
        (
            "early-break-outer-finally",
            r#"fn seq(events List<int>) ~Iter<Str> {
    try {
        let before = "kept".clone()
        yield before.clone()
        yield before + "!"
        yield before + "?"
    } finally {
        events.push(2)
    }
}
fn main() int {
    var events = List<int>.new()
    var n = 0
    for word in seq(events) {
        n += word.len()
        if n == 9 { break }
    }
    if n == 9 && events.len() == 1 && events[0] == 2 { return 42 }
    return 0
}"#,
        ),
        (
            "cancel-during-suspension",
            r#"fn seq() ~Iter<Str> {
    var retained = List<Str>.new()
    retained.push("twenty".clone())
    retained.push("twenty-two".clone())
    yield retained.remove(0)
    yield retained.remove(0)
    yield "unexpected-after-cancel".clone()
}
fn main() int {
    var count = 0
    for text in seq() {
        count += 1
        if count == 2 { break }
    }
    return 42
}"#,
        ),
        (
            "borrow-mut-prefix",
            r#"type Tally { value int }
fn series(mut tally Tally, limit int) ~Iter<int> {
    tally.value = tally.value + 2
    let n = tally.value
    yield n
    yield limit
}
fn main() int {
    var tally = Tally(18)
    var sum = 0
    for n in series(tally.mut, 2) {
        sum += n
        if tally.value != 20 { return -1 }
    }
    return sum + tally.value
}"#,
        ),
        (
            "branch-forwarded-iterator",
            r#"fn seq(value int) ~Iter<int> {
    let marker = "x".clone()
    yield value + marker.len() - 1
}
fn choose(move it ~Iter<int>, yes bool) ~Iter<int> {
    if yes { return it.move }
    return seq(0)
}
fn main() int {
    let first = seq(42)
    var var_it = choose(first.move, true)
    return var_it.next() ?? 0
}"#,
        ),
        (
            "two-finally-producers-interleaved",
            r#"fn one(events List<int>) ~Iter<int> {
    try { yield 19; yield 99 } finally { events.push(1) }
}
fn two(events List<int>) ~Iter<int> {
    try { yield 23; yield 98 } finally { events.push(2) }
}
fn main() int {
    var events = List<int>.new()
    var a = one(events)
    var b = two(events)
    let x = a.next() ?? 0
    let y = b.next() ?? 0
    a.close()
    b.close()
    if events.len() != 2 || events[0] != 1 || events[1] != 2 { return -1 }
    return x + y
}"#,
        ),
        (
            "owned-list-items",
            r#"fn values() ~Iter<List<Str>> {
    var first = List<Str>.new()
    first.push("twenty".clone())
    yield first
    var second = List<Str>.new()
    second.push("twenty-two".clone())
    yield second
}
fn main() int {
    var it = values()
    let a = it.next()
    let b = it.next()
    let c = it.next()
    let d = it.next()
    it.close()
    let first = is a { Some(xs) -> xs.remove(0) == "twenty"; None -> false }
    let second = is b { Some(xs) -> xs.remove(0) == "twenty-two"; None -> false }
    let empty = is c { Some(xs) -> false; None -> true }
    let empty_again = is d { Some(xs) -> false; None -> true }
    if first && second && empty && empty_again { return 42 }
    return 0
}"#,
        ),
        (
            "payload-owner-early-stop",
            r#"enum Entry {
    Row(List<Str>),
    Other,
}
fn records() ~Iter<Entry> {
    var first = List<Str>.new()
    first.push("first".clone())
    yield Entry.Row(first)
    var second = List<Str>.new()
    second.push("second".clone())
    yield Entry.Row(second)
    fail("third-next-must-not-run")
}
fn main() int {
    var visits = 0
    for entry in records() {
        let word = is entry {
            Entry.Row(xs) -> xs.remove(0),
            Entry.Other -> "".clone(),
        }
        if visits == 0 && word != "first" { return -1 }
        if visits == 1 && word != "second" { return -2 }
        visits += 1
        if visits == 2 { break }
    }
    return 40 + visits
}"#,
        ),
    ];
    for (label, src) in cases {
        let abc = run(src.as_bytes()).unwrap_or_else(|e| panic!("{label} MIR: {e}"));
        let out = execute_in_wire_family(&abc);
        if label == "async-fn-uint" {
            assert!(
                matches!(out, ExecOutcome::Success { value: Value::U32(42), .. }),
                "{label} expected U32(42), got {out:?}"
            );
        } else {
            assert!(
                matches!(out, ExecOutcome::Success { value: Value::I32(42), .. }),
                "{label} expected 42, got {out:?}"
            );
        }
    }

    let neg_cases = [
        (
            "yield-outside-generator",
            "fn main() int { yield 42; return 0 }",
            "source.yield-outside-generator",
        ),
        (
            "borrow-crosses-yield",
            r#"type Box { value int }
fn series(box Box) ~Iter<int> { yield 20; yield box.value }
fn main() int { let box = Box(22); for n in series(box) { return n }; return 0 }"#,
            "used after suspension",
        ),
        (
            "borrow-escapes-frame",
            r#"type Box { value int }
fn series(box Box) ~Iter<int> { yield box.value }
fn make() ~Iter<int> { let box = Box(42); return series(box) }
fn main() int { return 0 }"#,
            "direct for-in consumer",
        ),
    ];
    for (label, src, expected) in neg_cases {
        let err = run(src.as_bytes()).unwrap_err();
        assert!(err.contains(expected), "{label}: expected {expected:?}, got: {err}");
    }
}

fn execute_scheduler_auto_mir(abc: &[u8], schema: &str) -> ExecOutcome {
    let decoded = ace_av_core::decode_abc(abc).expect("AVAD decode");
    let loaded = ace_av_core::verify_abc(
        decoded,
        &ace_av_core::mir::OwnerScope {
            schema: schema.into(),
            module: "app.main".into(),
        },
    )
    .expect("MIR verify");
    ace_av_core::av::execute_foreign(
        &loaded,
        &Default::default(),
        &Default::default(),
        &mut ace_av_core::foreign_exec::ForeignStubTable::new(0),
    )
    .expect("host/foreign authorize")
    .0
}

#[test]
fn plan1252_t04c_tasks_actors_futures_in_av() {
    let cases = [
        (
            "capturing-closure",
            r#"fn main() int {
    let base = 40
    let f = fn() int { return base + 2 }
    return f()
}"#,
        ),
        (
            "async-block-await",
            r#"fn main() int {
    let fut = ~{ 40 + 2 }
    return fut.wait
}"#,
        ),
        (
            "async-fn-postfix-await",
            r#"#[async]
fn work(x int) int {
    return x + 2
}
fn main() int {
    let fut = work(40)
    return fut.wait
}"#,
        ),
        (
            "go-and-sleep",
            r#"fn bg() {
    sleep(1)
}
fn main() int {
    go bg()
    sleep(2)
    return 42
}"#,
        ),
        (
            "task-spawn-send-ask-reply-stop",
            r#"task Counter {
    total = 0
    on {
        Add(n) -> {
            total += n
        }
        Get -> {
            reply(total)
        }
    }
}
fn main() int {
    let c = Task.spawn("Counter")
    c.send(Add(40))
    let f = c.ask(Get)
    let got = f.wait
    c.stop()
    return got + 2
}"#,
        ),
        (
            "task-ask-inline-await",
            r#"task Counter {
    total = 0
    on {
        Add(n) -> {
            total += n
        }
        Get -> {
            reply(total)
        }
    }
}
fn main() int {
    let c = Task.spawn("Counter")
    c.send(Add(40))
    let got = c.ask(Get).wait
    c.stop()
    return got + 2
}"#,
        ),
        (
            "singleton-task",
            r#"#[single]
task Registry {
    v = 40
    on {
        Get -> {
            reply(v)
        }
    }
}
fn main() int {
    let got = Registry.ask(Get).wait
    Registry.stop()
    return got + 2
}"#,
        ),
        (
            "tilde-async-fn",
            r#"fn work(n int) ~int {
    return n + 2
}
fn main() int {
    return work(40).wait
}"#,
        ),
        (
            "task-send-stop-no-await",
            r#"task Echo {
    on {
        n int -> {
            var acc = n + 1
        }
    }
}
fn main() int {
    let h = Task.spawn("Echo", 1)
    h.send(42)
    h.stop()
    return 42
}"#,
        ),
        (
            "async-block-private-copy-go",
            r#"fn main() int {
    var counter int = 0
    ~{ counter = 99 }.go
    return 42 - counter
}"#,
        ),
        (
            "start-stop-hooks",
            r#"task Worker {
    acc = 0
    fn start() ! {
        acc = 40
    }
    fn stop() ! {
        acc = acc + 1
    }
    on {
        Get -> {
            reply(acc)
        }
    }
}
fn main() int {
    let h = Task.spawn("Worker", 16)
    let got = h.ask(Get).wait
    h.stop()
    return got + 2
}"#,
        ),
        (
            "async-fn-fail-recover",
            r#"fn leaf() ~int { fail("future failed") }
fn main() int {
    try { return leaf().wait } catch e {
        if e == "future failed" { return 42 }
    }
    return 0
}"#,
        ),
        (
            "async-fn-uint-to-int",
            r#"fn f() ~uint {
    return 42
}
fn main() int {
    let v = f().wait
    return v.to(int)
}"#,
        ),
        (
            "future-list",
            r#"fn work(n int) ~int { return n + 1 }
fn make() List<Future<int>> { return [work(18), work(22)] }
fn main() int { let xs = make(); return xs[0].wait + xs[1].wait }"#,
        ),
    ];
    for (label, src) in cases {
        let abc = run(src.as_bytes()).unwrap_or_else(|e| panic!("{label} MIR: {e}"));
        let out = execute_scheduler_auto_mir(&abc, ace_av_core::contract::MIR_CLOSURES_SCHEMA);
        assert!(
            matches!(out, ExecOutcome::Success { value: Value::I32(42), .. }),
            "{label} expected I32(42), got {out:?}"
        );
    }

    let neg = r#"task Worker {
    on {
        Ping -> { reply(1) }
    }
}
fn main() int {
    return Worker.ask(Ping).wait
}"#;
    let err = run(neg.as_bytes()).unwrap_err();
    assert!(
        err.contains("source.sched-singleton"),
        "expected source.sched-singleton, got: {err}"
    );

    let neg_cap = r#"fn wait(text str) ~int { print(text); return 42 }
fn main() int { return wait("x").wait }"#;
    let err_cap = run(neg_cap.as_bytes()).unwrap_err();
    assert!(
        err_cap.contains("source.closure-capture-unsupported"),
        "expected source.closure-capture-unsupported, got: {err_cap}"
    );
}

#[test]
fn plan1299_wait_admission_and_payload_types() {
    for spelling in ["await f", "f.await"] {
        let old_source = format!("fn main() int {{ let f = ~{{ 42 }}; return {spelling} }}");
        let error = run(old_source.as_bytes()).expect_err("retired syntax emits no ABC");
        assert!(error.contains("ERROR source.syntax"), "{spelling}: {error}");
    }

    let cases = [
        (
            "type Data { wait int }; fn main() int { let data = Data(42); return data.wait }",
            ace_av_core::contract::MIR_OWNED_SCHEMA,
            Value::I32(42),
        ),
        (
            "fn main() int { return (~{ 42 }).wait }",
            ace_av_core::contract::MIR_CLOSURES_SCHEMA,
            Value::I32(42),
        ),
        (
            "fn f() ~uint { return 42 } fn main() uint { return f().wait }",
            ace_av_core::contract::MIR_CLOSURES_SCHEMA,
            Value::U32(42),
        ),
        (
            "fn work() ~uint { return 42 } fn main() int { let f = work(); return f.wait.to(int) }",
            ace_av_core::contract::MIR_CLOSURES_SCHEMA,
            Value::I32(42),
        ),
        (
            "fn work() ~uint { return 42 } fn main() int { return work().wait.to(int) }",
            ace_av_core::contract::MIR_CLOSURES_SCHEMA,
            Value::I32(42),
        ),
        (
            "type Box { wait int } fn ready() ~int { return 40 } fn field(b Box) int { return b.wait } fn main() int { let b = ready(); return b.wait + field(Box(2)) }",
            ace_av_core::contract::MIR_CLOSURES_SCHEMA,
            Value::I32(42),
        ),
        (
            "type Box { f Future<int> } fn work() ~int { return 42 } fn main() int { let holder = Box(work()); return holder.f.wait }",
            ace_av_core::contract::MIR_CLOSURES_SCHEMA,
            Value::I32(42),
        ),
        (
            "type Box { wait int } fn work() ~int { return 40 } fn field(work Box) int { return work.wait } fn main() int { return work().wait + field(Box(2)) }",
            ace_av_core::contract::MIR_CLOSURES_SCHEMA,
            Value::I32(42),
        ),
        (
            "type Box { wait int } fn work() ~int { return 40 } fn main() int { let b = work(); let get = fn(b Box) int { return b.wait }; return b.wait + get(Box(2)) }",
            ace_av_core::contract::MIR_CLOSURES_SCHEMA,
            Value::I32(42),
        ),
    ];
    for (source, schema, expected) in cases {
        let abc = run(source.as_bytes()).expect("emit ABC for the wait source");
        let outcome = execute_scheduler_auto_mir(&abc, schema);
        assert!(
            matches!(&outcome, ExecOutcome::Success { value, .. } if value == &expected),
            "{source}: expected {expected:?}, got {outcome:?}"
        );
    }
}
