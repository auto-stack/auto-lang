//! Plan 555 T07 / Plan 560 T02: s2s 改写器——Auto（脚本糖）→ Auto（正常模式桥）。
//!
//! 设计源 `docs/design/strategy/script-mode-interop.md` §1：改写器独立
//! source-to-source 工具先行（Babel 模式），产出直接跑现有门禁；稳定后
//! 折进编译器模式管线（multi_mode.rs），**不**塞进 codegen 热臂（§10
//! 裁决）。每条规则配 source-to-source 单测。
//!
//! 帧形（P555-D2 裁定，W2 落地）：**AST 帧形 + 链式规则**——
//! `lower_source` = parse → 规则表有序全过（后继规则看见前驱改写，
//! 单遍）→ `emit::emit_code` 发射正常模式源。W1 的 token 粒度帧退役
//! （无法表达 E2 语句展开与表达式重排）。

use crate::ast::Code;
use crate::error::AutoResult;
use crate::s2s::emit::EmitDialect;
use crate::s2s::SourceMapEntry;

/// 一条 lowering 规则。设计 §3 边界目录按 `A1..F4` 编号键控。
///
/// 链式语义：`lower_source` 按注册序单遍全过，每条规则就地改写
/// `Code` 并返回是否命中（诊断/测试用）；后继规则看见前驱的产物
/// （如 B9 dotted 递归在 B1 属性改写之后仍能吃到模块句柄形态）。
pub struct LoweringRule {
    /// 边界目录编号（"A2"/"B5"/"E2"...），诊断与单测键控。
    pub id: &'static str,
    /// AST 改写：就地改写，返回是否命中。
    pub transform: fn(&mut Code) -> AutoResult<bool>,
}

/// 内置规则表。W2 各批任务（T05-T11）逐条注册；每条配
/// source-to-source 单测（§9 纪律）。
pub fn builtin_rules() -> Vec<LoweringRule> {
    vec![
        // Plan 560 T05: A/B 族访问糖（obj_call 双通道 / py-known B 族 /
        // kwargs→py_call）。链式序：后续 C/E 族规则在其后注册。
        LoweringRule {
            id: "A1/A2+B1-B4",
            transform: crate::s2s::s2s_rules::rule_ab_family,
        },
        // Plan 560 T06: B5 切片族 + B6 len + A5 闭包包裹 + D7 句柄 print。
        LoweringRule {
            id: "B5/B6/A5/D7",
            transform: crate::s2s::s2s_rules::rule_b5_b6_a5_d7,
        },
        // Plan 560 T08: C3/C4 句柄真值（if/while/and/or/not → py_truthy）。
        LoweringRule {
            id: "C3/C4",
            transform: crate::s2s::s2s_rules::rule_c34_truthy,
        },
        // Plan 567 T09（P560-D2）: 隐式 !T 传播（桥调用→may+.?、用户
        // 函数调用点+.?；无 use.py 文件零改写）。链尾注册——看见前序
        // 规则的全部桥改写产物。
        LoweringRule {
            id: "E1",
            transform: crate::s2s::s2s_rules::rule_err_propagate,
        },
    ]
}

/// 对源码应用规则表（parse → 链式规则 → AST 发射）。
///
/// - 输入必须可解析（改写器不吃非法源）；
/// - 空表 = 规范化 identity（AST 发射产物，语义等价、布局规范化——
///   幂等性由单测钉死：lower(lower(x)) == lower(x)）。
pub fn lower_source(src: &str) -> AutoResult<String> {
    lower_in(src, EmitDialect::Legacy).map(|(text, _)| text)
}

/// PLAN-977 B-REVERSE-I: 改写 + 行级 source map（历史方言，产物逐字节
/// 等于 [`lower_source`]）。
///
/// map 粒度 = 顶层语句起点行（`Code::source_lines` 口径）；同一语句内
/// 与原文逐行同形的产物行细化为该原行（见 [`refine_map_with_source`]），
/// 故未改写行的映射是精确行、被改写行回落到语句起点行。
pub fn lower_source_with_map(src: &str) -> AutoResult<(String, Vec<SourceMapEntry>)> {
    lower_in(src, EmitDialect::Legacy)
}

/// PLAN-977 B-REVERSE-I: 改写 + ACE 规范形 + source map。
///
/// 产物面 = ACE 执行器（M2 唯一执行器）frontend 接受的规范 Auto 源：
/// fn 返回类型不带历史 `->`（见 [`EmitDialect::AceCanonical`]）。调用方
/// 把产物连同 map 交给 ACE 门（`auto_lang_core::run_ace`），诊断位置用
/// [`crate::s2s::emit::source_line_for_output`] 回到原源行。
pub fn lower_source_for_ace(src: &str) -> AutoResult<(String, Vec<SourceMapEntry>)> {
    lower_in(src, EmitDialect::AceCanonical)
}

fn lower_in(src: &str, dialect: EmitDialect) -> AutoResult<(String, Vec<SourceMapEntry>)> {
    let mut parser = crate::parser::Parser::new(src);
    let mut code = parser.parse()?;
    for rule in builtin_rules() {
        (rule.transform)(&mut code)?;
    }
    let (text, map) = crate::s2s::emit::emit_code_with_map(&code, dialect)?;
    let map = refine_map_with_source(src, &text, &map);
    Ok((text, map))
}

/// 把语句粒度的 map 细化为"逐行同形即精确行"。
///
/// 每条顶层语句的产物行原本都记语句起点行；同一语句内，若某产物行的
/// trim 文本在原源的该语句行区间内（起点行到下一语句起点行之前）按序
/// 找到完全相同的行，或（≥6 字符时）作为该行的子串，则把该产物行改记到
/// 那一原行。结构行（以 `{` 收尾的块头、`}`/`else` 片段）与空行不参与；
/// 被规则改写过的行（文本变了且不再是任何原行的子串）保持语句起点行——
/// **不猜**近似位置。
fn refine_map_with_source(src: &str, emitted: &str, map: &[SourceMapEntry]) -> Vec<SourceMapEntry> {
    if map.is_empty() {
        return Vec::new();
    }
    let original: Vec<&str> = src.lines().map(|l| l.trim()).collect();
    let emitted_lines: Vec<&str> = emitted.lines().collect();
    let mut refined = map.to_vec();
    // 连续同 source_line 的一段产物行 = 一条顶层语句的产物。
    let mut start = 0usize;
    while start < refined.len() {
        let stmt_line = refined[start].source_line;
        let mut end = start + 1;
        while end < refined.len() && refined[end].source_line == stmt_line {
            end += 1;
        }
        // 原源区间：本语句起点行 .. 下一语句起点行（不含），1-based。
        let range_start = stmt_line.saturating_sub(1).min(original.len());
        let range_end = refined
            .get(end)
            .map(|e| e.source_line.saturating_sub(1))
            .unwrap_or(original.len())
            .min(original.len())
            .max(range_start);
        let mut cursor = range_start;
        for entry in refined.iter_mut().take(end).skip(start) {
            let output_line = entry.output_line;
            let trimmed = emitted_lines
                .get(output_line.saturating_sub(1))
                .map(|l| l.trim())
                .unwrap_or("");
            if trimmed.is_empty() || is_structural_line(trimmed) {
                continue;
            }
            let window = &original[cursor..range_end];
            if let Some(offset) = window.iter().position(|line| *line == trimmed) {
                entry.source_line = cursor + offset + 1;
                cursor = cursor + offset + 1;
            } else if trimmed.len() >= 6 {
                if let Some(offset) = window.iter().position(|line| line.contains(trimmed)) {
                    entry.source_line = cursor + offset + 1;
                    cursor += offset;
                }
            }
        }
        start = end;
    }
    refined
}

/// 产物里的结构行：块头（以 `{` 收尾）、闭括号行、`else`/`catch`/`finally`
/// 片段。这些行不与原源行做同形匹配（一对多/多对一，匹配会误导向）。
fn is_structural_line(trimmed: &str) -> bool {
    trimmed.ends_with('{')
        || trimmed.starts_with('}')
        || trimmed == "} else"
        || trimmed.starts_with("else")
        || trimmed.starts_with("catch")
        || trimmed.starts_with("finally")
}

#[cfg(test)]
mod tests_s2s {
    use super::*;

    const SAMPLE: &str = r#"use.py torch: arange
fn fib(n int) -> int {
    if n < 2 { return n }
    return fib(n - 1) + fib(n - 2)
}
fn main() {
    var xs = [1, 2, 3]
    for x in xs {
        print(obj_len(xs))
    }
}
"#;

    /// identity 稳定性（AST 帧形）：规范化 identity + 幂等
    /// （lower(lower(x)) == lower(x)，产物再解析成功）。
    #[test]
    fn test_s2s_identity_roundtrip_stable() {
        let once = lower_source(SAMPLE).unwrap();
        // 产物必须可再解析
        let mut p = crate::parser::Parser::new(&once);
        assert!(p.parse().is_ok(), "产物必须可解析:\n{}", once);
        // 幂等
        let twice = lower_source(&once).unwrap();
        assert_eq!(twice, once, "lower 必须幂等");
        // 语义锚点抽查
        assert!(once.contains("use.py torch: arange"), "{}", once);
        assert!(once.contains("fn fib(n int) -> int"), "{}", once);
        assert!(once.contains("obj_len(xs)"), "{}", once);
    }

    #[test]
    fn test_s2s_future_wait_roundtrip() {
        let source = "fn work(n int) ~int { return n + 1 }\nfn main() { let f = work(41); print(f.wait) }";
        let auto = lower_source(source).expect("emit a Future and its wait");
        assert!(auto.contains(".wait"), "{auto}");
        let mut p = crate::parser::Parser::new(&auto);
        assert!(p.parse().is_ok(), "emitted Auto must parse:\n{auto}");
    }

    /// 可扩展性：注入一条测试规则（调用名 obj_len → interop_len）即生效
    /// ——证明规则表注册点真的被消费（AST 帧形）。
    #[test]
    fn test_s2s_test_rule_injection_takes_effect() {
        let rule = LoweringRule {
            id: "TEST-1",
            transform: |code: &mut Code| {
                let mut hit = false;
                for stmt in code.stmts.iter_mut() {
                    if let crate::ast::Stmt::Fn(f) = stmt {
                        rename_calls(&mut f.body.stmts, &mut hit);
                    }
                }
                Ok(hit)
            },
        };
        let mut parser = crate::parser::Parser::new(SAMPLE);
        let mut code = parser.parse().unwrap();
        let changed = (rule.transform)(&mut code).unwrap();
        assert!(changed, "规则必须命中");
        let out = crate::s2s::emit::emit_code(&code).unwrap();
        assert!(out.contains("interop_len("), "注入即生效: {}", out);
        assert!(!out.contains("obj_len"), "{}", out);
        // 产物必须仍可解析
        let mut p2 = crate::parser::Parser::new(&out);
        assert!(p2.parse().is_ok());
    }

    fn rename_in_expr(e: &mut crate::ast::Expr, hit: &mut bool) {
        use crate::ast::{Arg, Expr};
        match e {
            Expr::Call(c) => {
                if let Expr::Ident(n) = c.name.as_ref() {
                    if n.as_str() == "obj_len" {
                        c.name = Box::new(Expr::Ident("interop_len".into()));
                        *hit = true;
                    }
                }
                for a in c.args.args.iter_mut() {
                    if let Arg::Pos(inner) = a {
                        rename_in_expr(inner, hit);
                    }
                }
            }
            Expr::Bina(l, _, r) => {
                rename_in_expr(l, hit);
                rename_in_expr(r, hit);
            }
            Expr::Dot(inner, _) => rename_in_expr(inner, hit),
            _ => {}
        }
    }

    fn rename_calls(stmts: &mut [crate::ast::Stmt], hit: &mut bool) {
        use crate::ast::{Expr, Stmt};
        for stmt in stmts.iter_mut() {
            match stmt {
                Stmt::Expr(e) => rename_in_expr(e, hit),
                Stmt::If(i) => {
                    for b in i.branches.iter_mut() {
                        rename_calls(&mut b.body.stmts, hit);
                    }
                    if let Some(e) = i.else_.as_mut() {
                        rename_calls(&mut e.stmts, hit);
                    }
                }
                Stmt::For(f) => rename_calls(&mut f.body.stmts, hit),
                Stmt::Try(t) => {
                    rename_calls(&mut t.body.stmts, hit);
                    rename_calls(&mut t.catch_body.stmts, hit);
                }
                Stmt::Fn(f) => rename_calls(&mut f.body.stmts, hit),
                _ => {}
            }
        }
    }

    /// Plan 560 T05: A/B 族规则 source-to-source 断言（§9 纪律）。
    #[test]
    fn test_s2s_rule_ab_family() {
        let src = r#"use.py torch: arange
fn main() {
    var t = arange(6)
    print(t.sum())
    var w = t.shape
    var v = t[0]
    t.note = "hi"
    t[0] = 9
    var s = "plain"
    var n = s.len()
    var arr = [1, 2]
    var e0 = arr[0]
}
"#;
        let out = lower_source(src).unwrap();
        // A1 方法调用（py-known 接收者）→ py_call；Plan 567 T09 后桥调用
        // 隐式传播为 may 变体 + `.?`。
        assert!(out.contains("py_call_may(t, \"sum\").?"), "{}", out);
        // B1 属性（arange 结果 py-known）→ py_getattr_may + `.?`
        assert!(out.contains("py_getattr_may(t, \"shape\").?"), "{}", out);
        // B3 索引 → py_getitem_may + `.?`
        assert!(out.contains("py_getitem_may(t, 0).?"), "{}", out);
        // B2 属性赋值 → py_setattr（无 may 变体，不传播）
        assert!(out.contains("py_setattr(t, \"note\", \"hi\")"), "{}", out);
        // B4 索引赋值 → py_setitem（同上）
        assert!(out.contains("py_setitem(t, 0, 9)"), "{}", out);
        // Auto 接收者零打扰：字符串 .len() 与数组索引保持原样
        assert!(out.contains("s.len()"), "{}", out);
        assert!(out.contains("arr[0]"), "{}", out);
        // 产物可再解析（幂等性由 corpus 测试全局钉）
        let mut p = crate::parser::Parser::new(&out);
        assert!(p.parse().is_ok(), "{}", out);
    }

    /// Plan 560 T06: B5/B6/A5/D7 规则 source-to-source 断言。
    #[test]
    fn test_s2s_rule_b5_b6_a5_d7() {
        let src = r#"use.py torch: arange
fn main() {
    var x = arange(10)
    var a = x[2..5]
    var b = x[..5]
    var c = x[2..]
    var d = x[1..9..2]
    var n = len(x)
    print(x)
    py_map(x, () => { print(1) })
}
"#;
        let out = lower_source(src).unwrap();
        assert!(
            out.contains("py_getitem_may(x, py_slice(2, 5)).?"),
            "{}",
            out
        );
        assert!(out.contains("py_slice(null, 5)"), "{}", out);
        assert!(out.contains("py_slice(2, null)"), "{}", out);
        assert!(out.contains("py_slice(1, 9, 2)"), "{}", out);
        assert!(out.contains("obj_len(x)"), "{}", out);
        assert!(out.contains("print(py_str(x))"), "{}", out);
        assert!(out.contains("py_callable("), "A5 闭包包裹: {}", out);
        let mut p = crate::parser::Parser::new(&out);
        assert!(p.parse().is_ok(), "{}", out);
    }

    /// 非法源拒绝：语法验证兜底。
    #[test]
    fn test_s2s_rejects_invalid_source() {
        assert!(lower_source("fn broken {{{{").is_err());
    }

    /// Plan 567 T09（P560-D2）: 隐式 !T 传播——桥调用 may 化 + `.?`、
    /// 用户函数调用点 `.?`、kwargs 形态保持 Pair 由 codegen 路由 478。
    #[test]
    fn test_s2s_rule_err_propagate() {
        let src = r#"use.py torch: arange
fn double(n int) -> int {
    return n * 2
}
fn main() {
    var t = arange(6)
    var s = t.sum()
    var w = t.shape
    var v = t[0]
    var k = t.sum(dim: 0)
    var d = double(3)
    t.note = "hi"
}
"#;
        let out = lower_source(src).unwrap();
        // 桥调用 → may + `.?`（kwargs 形态保持 Pair 实参）
        assert!(out.contains("py_call_may(t, \"sum\").?"), "{}", out);
        assert!(out.contains("py_getattr_may(t, \"shape\").?"), "{}", out);
        assert!(out.contains("py_getitem_may(t, 0).?"), "{}", out);
        assert!(out.contains("dim: 0"), "kwargs 形态保留: {}", out);
        // 用户函数调用点 → `.?`
        assert!(out.contains("double(3).?"), "{}", out);
        // setter 无 may 变体不传播
        assert!(out.contains("py_setattr(t, \"note\", \"hi\")"), "{}", out);
        // 产物可再解析 + 幂等（corpus 测试全局钉）
        let mut p = crate::parser::Parser::new(&out);
        assert!(p.parse().is_ok(), "{}", out);
    }

    /// Plan 567 T09 反例：无 use.py 的源零传播改写（纯 Auto `.as` 不受扰
    /// ——legacy -1 哨兵语义保护）。
    #[test]
    fn test_s2s_err_propagate_no_py_noop() {
        let src = r#"fn double(n int) -> int {
    return n * 2
}
fn main() {
    var d = double(3)
    var arr = [1, 2]
    var e0 = arr[0]
}
"#;
        let out = lower_source(src).unwrap();
        assert!(!out.contains(".?"), "无 py 导入零传播改写: {}", out);
        assert!(out.contains("double(3)"), "{}", out);
    }

    /// 真实语料 round-trip：py parity 套件源（T12 迁移目标面）逐文件
    /// parse→emit→re-parse 幂等。发射器覆盖面的实弹靶场。
    #[test]
    fn test_s2s_py_suite_corpus_roundtrip() {
        let corpus: &[(&str, &str)] = &[
            (
                "math.as",
                r##"// py_math Auto test — TAP output format (Plan 369 Python parity).
use.py math: ceil, floor, factorial, trunc, isqrt, sqrt, pow, log2, log10, isfinite, isinf, isnan, sin, cos, gcd, lcm, pi, e

fn tap_ok(n int, name str) {
    print("ok " + n.to(str) + " - " + name)
}

fn tap_not_ok(n int, name str, diag str) {
    print("not ok " + n.to(str) + " - " + name + " # " + diag)
}

fn main() {
    if ceil(3.2) == 4 { tap_ok(1, "test_ceil") } else { tap_not_ok(1, "test_ceil", "got " + ceil(3.2).to(str)) }
    if floor(3.8) == 3 { tap_ok(2, "test_floor") } else { tap_not_ok(2, "test_floor", "got " + floor(3.8).to(str)) }
    if factorial(5) == 120 { tap_ok(3, "test_factorial") } else { tap_not_ok(3, "test_factorial", "got " + factorial(5).to(str)) }
    if trunc(3.7) == 3 { tap_ok(4, "test_trunc") } else { tap_not_ok(4, "test_trunc", "got " + trunc(3.7).to(str)) }
    if isqrt(17) == 4 { tap_ok(5, "test_isqrt") } else { tap_not_ok(5, "test_isqrt", "got " + isqrt(17).to(str)) }
    if sqrt(16).to(int) == 4 { tap_ok(6, "test_sqrt_int") } else { tap_not_ok(6, "test_sqrt_int", "got " + sqrt(16).to(str)) }
    if pow(2, 10).to(int) == 1024 { tap_ok(7, "test_pow_int") } else { tap_not_ok(7, "test_pow_int", "got " + pow(2, 10).to(str)) }
    if log2(8).to(int) == 3 { tap_ok(8, "test_log2") } else { tap_not_ok(8, "test_log2", "got " + log2(8).to(str)) }
    if log10(1000).to(int) == 3 { tap_ok(9, "test_log10") } else { tap_not_ok(9, "test_log10", "got " + log10(1000).to(str)) }
    if isfinite(5) == 1 { tap_ok(10, "test_isfinite") } else { tap_not_ok(10, "test_isfinite", "got " + isfinite(5).to(str)) }
    if isinf(5) == 0 { tap_ok(11, "test_isinf") } else { tap_not_ok(11, "test_isinf", "got " + isinf(5).to(str)) }
    if isnan(5) == 0 { tap_ok(12, "test_isnan") } else { tap_not_ok(12, "test_isnan", "got " + isnan(5).to(str)) }
    if sin(0).to(int) == 0 { tap_ok(13, "test_sin_zero") } else { tap_not_ok(13, "test_sin_zero", "got " + sin(0).to(str)) }
    if cos(0).to(int) == 1 { tap_ok(14, "test_cos_zero") } else { tap_not_ok(14, "test_cos_zero", "got " + cos(0).to(str)) }
    if gcd(12, 8) == 4 { tap_ok(15, "test_gcd_two_arg") } else { tap_not_ok(15, "test_gcd_two_arg", "got " + gcd(12, 8).to(str)) }
    if gcd(48, 36) == 12 { tap_ok(16, "test_gcd_larger") } else { tap_not_ok(16, "test_gcd_larger", "got " + gcd(48, 36).to(str)) }
    if lcm(4, 6) == 12 { tap_ok(17, "test_lcm_two_arg") } else { tap_not_ok(17, "test_lcm_two_arg", "got " + lcm(4, 6).to(str)) }
    if lcm(3, 4) == 12 { tap_ok(18, "test_lcm_coprime") } else { tap_not_ok(18, "test_lcm_coprime", "got " + lcm(3, 4).to(str)) }
    var ps = pi.to(str)
    if ps == "3.141592653589793" { tap_ok(19, "test_pi_constant") } else { tap_not_ok(19, "test_pi_constant", "got " + ps) }
    var es = e.to(str)
    if es == "2.718281828459045" { tap_ok(20, "test_e_constant") } else { tap_not_ok(20, "test_e_constant", "got " + es) }
}
"##,
            ),
            (
                "infer.as",
                r##"// py_torch_infer Auto test — TAP output format (Plan 539 W1 inference idioms parity).
use.py torch: arange, randn
use.py importlib: import_module

fn tap_ok(n int, name str) {
    print("ok " + n.to(str) + " - " + name)
}

fn tap_not_ok(n int, name str, diag str) {
    print("not ok " + n.to(str) + " - " + name + " # " + diag)
}

fn main() {
    var torch = import_module("torch")
    var t = arange(6)
    var a1 = t + 1
    if py_float(py_call(a1, "sum")) == 21 { tap_ok(1, "test_add_scalar") } else { tap_not_ok(1, "test_add_scalar", "got " + py_float(py_call(a1, "sum")).to(str)) }
    var a2 = t * 2
    if py_float(py_call(a2, "sum")) == 30 { tap_ok(2, "test_mul_scalar") } else { tap_not_ok(2, "test_mul_scalar", "got " + py_float(py_call(a2, "sum")).to(str)) }
    var base = t + 10
    var a3 = base - t
    if py_float(py_call(a3, "sum")) == 60 { tap_ok(3, "test_sub_tensors") } else { tap_not_ok(3, "test_sub_tensors", "got " + py_float(py_call(a3, "sum")).to(str)) }
    var a4 = t / 2
    if py_float(py_call(a4, "sum")) == 7.5 { tap_ok(4, "test_div_scalar") } else { tap_not_ok(4, "test_div_scalar", "got " + py_float(py_call(a4, "sum")).to(str)) }
    var a5 = -t
    if py_float(py_call(a5, "sum")) == -15 { tap_ok(5, "test_neg") } else { tap_not_ok(5, "test_neg", "got " + py_float(py_call(a5, "sum")).to(str)) }
    var a6 = t * t
    if py_float(py_call(a6, "sum")) == 55 { tap_ok(6, "test_mul_elementwise") } else { tap_not_ok(6, "test_mul_elementwise", "got " + py_float(py_call(a6, "sum")).to(str)) }
    var a7 = 2 * t
    if py_float(py_call(a7, "sum")) == 30 { tap_ok(7, "test_reflect_mul") } else { tap_not_ok(7, "test_reflect_mul", "got " + py_float(py_call(a7, "sum")).to(str)) }
    var a8 = t == t
    if py_float(py_call(a8, "sum")) == 6 { tap_ok(8, "test_eq_elementwise") } else { tap_not_ok(8, "test_eq_elementwise", "got " + py_float(py_call(a8, "sum")).to(str)) }
    var ma = py_call(arange(6), "reshape", 2, 3)
    var mb = py_call(arange(6), "reshape", 3, 2)
    var mm = py_matmul(ma, mb)
    var mm00 = py_getitem(py_getitem(mm, 0), 1)
    if py_float(mm00) == 13 { tap_ok(9, "test_matmul") } else { tap_not_ok(9, "test_matmul", "got " + py_float(mm00).to(str)) }
    var sl = py_slice(null, 1)
    var row0 = py_getitem(mm, sl)
    var row1 = py_getitem(mm, 1)
    if py_float(py_call(row0, "sum")) == 23 { tap_ok(10, "test_getitem_slice") } else { tap_not_ok(10, "test_getitem_slice", "got " + py_float(py_call(row0, "sum")).to(str)) }
    py_setitem(ma, 0, 0, 100)
    if py_float(py_call(ma, "sum")) == 115 { tap_ok(11, "test_setitem") } else { tap_not_ok(11, "test_setitem", "got " + py_float(py_call(ma, "sum")).to(str)) }
    var tensor_cls = py_getattr(torch, "tensor")
    var t12 = py_call0(tensor_cls, [1, 2, 3])
    if py_float(py_call(t12, "sum")) == 6 { tap_ok(12, "test_call0") } else { tap_not_ok(12, "test_call0", "got " + py_float(py_call(t12, "sum")).to(str)) }
    var g2 = py_call(arange(6), "reshape", 2, 3)
    var cols = py_call(g2, "sum", dim: 0)
    if py_float(py_call(cols, "sum")) == 15 { tap_ok(13, "test_kwargs_dim") } else { tap_not_ok(13, "test_kwargs_dim", "got " + py_float(py_call(cols, "sum")).to(str)) }
    var ng = py_call0(py_getattr(torch, "no_grad"))
    var ygrad = 1
    py_with(ng, () => {
        var x = arange(3) / 1
        py_call(x, "requires_grad_", true)
        var y = x * 2
        ygrad = py_getattr(y, "requires_grad").to(int)
    })
    if ygrad == 0 { tap_ok(14, "test_with_no_grad") } else { tap_not_ok(14, "test_with_no_grad", "got " + ygrad.to(str)) }
    var bad = py_call_may(t, "no_such_method")
    var msg = bad.?("fallback")
    if msg.to(str) == "fallback" { tap_ok(15, "test_may_exception") } else { tap_not_ok(15, "test_may_exception", "got " + msg.to(str)) }
    var good = py_call_may(t, "sum")
    var total = good.?(-1)
    if py_float(total) == 15 { tap_ok(16, "test_may_ok") } else { tap_not_ok(16, "test_may_ok", "got " + py_float(total).to(str)) }
    var nv = null
    if nv.to(str) == "None" { tap_ok(17, "test_print_none") } else { tap_not_ok(17, "test_print_none", "got " + nv.to(str)) }
    var ng2 = py_call0(py_getattr(torch, "no_grad"))
    var ygrad2 = 1
    with ng2 as g2c {
        var x2 = arange(3) / 1
        py_call(x2, "requires_grad_", true)
        var y2 = x2 * 2
        ygrad2 = py_getattr(y2, "requires_grad").to(int)
    }
    if ygrad2 == 0 { tap_ok(18, "test_with_as_sugar") } else { tap_not_ok(18, "test_with_as_sugar", "got " + ygrad2.to(str)) }
}
"##,
            ),
            (
                "train.as",
                r##"// py_torch_train Auto test — TAP output format (Plan 539 W2 training-loop parity).
use.py torch: manual_seed, arange, randn, tensor, zeros
use.py torch.nn: Linear
use.py torch.optim: SGD
use.py importlib: import_module
use.py builtins: dict

fn tap_ok(n int, name str) {
    print("ok " + n.to(str) + " - " + name)
}

fn tap_not_ok(n int, name str, diag str) {
    print("not ok " + n.to(str) + " - " + name + " # " + diag)
}

fn main() {
    var torch = import_module("torch")
    var nn = import_module("torch.nn")
    manual_seed(0)
    var layer = Linear(2, 3, bias: false)
    var w = py_getattr(layer, "weight")
    var shape = py_getattr(w, "shape")
    var dims = 0
    for d in shape { dims = dims + 1 }
    var d0 = shape[0]
    if dims == 2 { if py_float(d0) == 3 {
        tap_ok(1, "test_linear_kwargs_shape")
    } else { tap_not_ok(1, "test_linear_kwargs_shape", "d0 " + py_float(d0).to(str)) } } else {
        tap_not_ok(1, "test_linear_kwargs_shape", "dims " + dims.to(str))
    }
    var b = py_getattr(layer, "bias")
    if b == null { tap_ok(2, "test_linear_bias_null") } else { tap_not_ok(2, "test_linear_bias_null", "not null") }
    var x = randn(4, 2)
    var y = py_call0(layer, x)
    var yshape = py_getattr(y, "shape")
    var rows = 0
    for r in yshape { rows = rows + 1 }
    if py_float(yshape[0]) == 4 { if py_float(yshape[1]) == 3 {
        tap_ok(3, "test_forward_shape")
    } else { tap_not_ok(3, "test_forward_shape", "c1 " + py_float(yshape[1]).to(str)) } } else {
        tap_not_ok(3, "test_forward_shape", "r0 " + py_float(yshape[0]).to(str))
    }
    manual_seed(0)
    var model = Linear(2, 1, bias: false)
    var xin = py_call(arange(8), "reshape", 4, 2) / 2
    var target = py_call0(py_getattr(torch, "ones"), 4, 1)
    var loss_fn = py_call0(py_getattr(nn, "MSELoss"))
    var params = py_call(py_getattr(model, "parameters"), "__call__")
    var opt = SGD(params, lr: 0.1)
    var first_loss = 0.0
    var i = 0
    while i < 60 {
        var out = py_call0(model, xin)
        var loss = py_call0(loss_fn, out, target)
        py_call(opt, "zero_grad")
        py_call(loss, "backward")
        py_call(opt, "step")
        if i == 0 { first_loss = py_float(loss) }
        i = i + 1
    }
    var out2 = py_call0(model, xin)
    var lf = py_float(py_call0(loss_fn, out2, target))
    if lf < first_loss { if lf < 1 {
        tap_ok(4, "test_train_converges")
    } else { tap_not_ok(4, "test_train_converges", "lf " + lf.to(str)) } } else {
        tap_not_ok(4, "test_train_converges", "l0 " + first_loss.to(str) + " lf " + lf.to(str))
    }
    var s = py_call0(py_getattr(torch, "tensor"), [2.0, 3.0])
    var total = py_float(py_call(s, "sum"))
    if total == 5 { tap_ok(5, "test_item_scalar") } else { tap_not_ok(5, "test_item_scalar", "got " + total.to(str)) }
    var bad = py_call_may(model, "no_such_method")
    var msg = bad.?("E")
    if msg.to(str) == "E" { tap_ok(6, "test_may_exception") } else { tap_not_ok(6, "test_may_exception", msg.to(str)) }
    var t7 = py_call0(py_getattr(torch, "tensor"), [10, 20, 30])
    var s7 = py_call(t7, "sum")
    var s7f = py_float(py_call(t7, "sum"))
    if s7f == 60 { tap_ok(7, "test_list_arg_roundtrip") } else { tap_not_ok(7, "test_list_arg_roundtrip", "got " + s7f.to(str)) }
    var m8 = py_call0(py_getattr(torch, "zeros"), 2, 5)
    var sz = py_call(m8, "size")
    var nd = 0
    for d8 in sz { nd = nd + 1 }
    if nd == 2 { if py_float(sz[0]) == 2 { if py_float(sz[1]) == 5 {
        tap_ok(8, "test_tuple_flatten")
    } else { tap_not_ok(8, "test_tuple_flatten", "c " + py_float(sz[1]).to(str)) } } else {
        tap_not_ok(8, "test_tuple_flatten", "r " + py_float(sz[0]).to(str))
    } } else { tap_not_ok(8, "test_tuple_flatten", "nd " + nd.to(str)) }
    var d9 = dict(mode: 7, rank: 9)
    var mode = py_getitem(d9, "mode")
    var sd = py_call(model, "state_dict")
    var sdl = py_call(sd, "__len__")
    if mode == 7 { if sdl == 1 {
        tap_ok(9, "test_state_dict_getitem")
    } else { tap_not_ok(9, "test_state_dict_getitem", "len " + sdl.to(str)) } } else {
        tap_not_ok(9, "test_state_dict_getitem", "mode " + mode.to(str))
    }
    var ng = py_call0(py_getattr(torch, "no_grad"))
    var gflag = 1
    py_with(ng, () => {
        var xg = py_call0(py_getattr(torch, "arange"), 3)
        var xg2 = py_call(arange(3), "float")
        py_call(xg2, "requires_grad_", true)
        var yg = xg2 * 2
        gflag = py_getattr(yg, "requires_grad").to(int)
    })
    if gflag == 0 { tap_ok(10, "test_no_grad_inference") } else { tap_not_ok(10, "test_no_grad_inference", "g " + gflag.to(str)) }
}
"##,
            ),
            (
                "numpy.as",
                r##"// py_numpy Auto test — TAP output format (Plan 461 Python sci-compute parity).
use.py numpy: sin, sqrt, sum, dot, arange

fn tap_ok(n int, name str) {
    print("ok " + n.to(str) + " - " + name)
}

fn tap_not_ok(n int, name str, diag str) {
    print("not ok " + n.to(str) + " - " + name + " # " + diag)
}

fn main() {
    if sin(0.0).to(int) == 0 { tap_ok(1, "test_sin_zero") } else { tap_not_ok(1, "test_sin_zero", "got " + sin(0.0).to(str)) }
    if sqrt(16.0).to(int) == 4 { tap_ok(2, "test_sqrt") } else { tap_not_ok(2, "test_sqrt", "got " + sqrt(16.0).to(str)) }
    if sum(arange(5)).to(int) == 10 { tap_ok(3, "test_arange_sum") } else { tap_not_ok(3, "test_arange_sum", "got " + sum(arange(5)).to(str)) }
    if py_call(arange(5), "mean").to(int) == 2 { tap_ok(4, "test_arange_mean") } else { tap_not_ok(4, "test_arange_mean", "got " + py_call(arange(5), "mean").to(str)) }
    if py_call(arange(9), "max").to(int) == 8 { tap_ok(5, "test_arange_max") } else { tap_not_ok(5, "test_arange_max", "got " + py_call(arange(9), "max").to(str)) }
    if dot(arange(3), arange(3)).to(int) == 5 { tap_ok(6, "test_dot") } else { tap_not_ok(6, "test_dot", "got " + dot(arange(3), arange(3)).to(str)) }
    var m = py_call(arange(12), "reshape", 3, 4)
    var shape = py_getattr(m, "shape")
    if py_call(shape, "__getitem__", 0).to(int) == 3 { tap_ok(7, "test_reshape_rows") } else { tap_not_ok(7, "test_reshape_rows", "got " + py_call(shape, "__getitem__", 0).to(str)) }
    if py_call(shape, "__getitem__", 1).to(int) == 4 { tap_ok(8, "test_reshape_cols") } else { tap_not_ok(8, "test_reshape_cols", "got " + py_call(shape, "__getitem__", 1).to(str)) }
    if py_call(arange(3), "__str__").to(str) == "[0 1 2]" { tap_ok(9, "test_array_str") } else { tap_not_ok(9, "test_array_str", "got " + py_call(arange(3), "__str__").to(str)) }
    if py_getattr(py_getattr(arange(3), "dtype"), "name").to(str) == "int64" { tap_ok(10, "test_dtype_str") } else { tap_not_ok(10, "test_dtype_str", "got " + py_getattr(py_getattr(arange(3), "dtype"), "name").to(str)) }
}
"##,
            ),
            (
                "torch.as",
                r##"// py_torch Auto test — TAP output format (Plan 461 Python sci-compute parity).
use.py torch: arange, ones, zeros, linspace, relu, abs

fn tap_ok(n int, name str) {
    print("ok " + n.to(str) + " - " + name)
}

fn tap_not_ok(n int, name str, diag str) {
    print("not ok " + n.to(str) + " - " + name + " # " + diag)
}

fn main() {
    if py_float(py_call(arange(5), "sum")) == 10 { tap_ok(1, "test_arange_sum") } else { tap_not_ok(1, "test_arange_sum", "got " + py_float(py_call(arange(5), "sum")).to(str)) }
    if py_float(py_call(ones(4), "sum")) == 4 { tap_ok(2, "test_ones_sum") } else { tap_not_ok(2, "test_ones_sum", "got " + py_float(py_call(ones(4), "sum")).to(str)) }
    if py_float(py_call(zeros(3), "sum")) == 0 { tap_ok(3, "test_zeros_sum") } else { tap_not_ok(3, "test_zeros_sum", "got " + py_float(py_call(zeros(3), "sum")).to(str)) }
    var neg = linspace(0.0, -4.0, 5)
    if py_float(py_call(relu(neg), "sum")) == 0 { tap_ok(4, "test_relu_sum") } else { tap_not_ok(4, "test_relu_sum", "got " + py_float(py_call(relu(neg), "sum")).to(str)) }
    if py_float(py_call(abs(neg), "sum")) == 10 { tap_ok(5, "test_abs_sum") } else { tap_not_ok(5, "test_abs_sum", "got " + py_float(py_call(abs(neg), "sum")).to(str)) }
    if py_call(py_call(linspace(0.0, 1.0, 5), "type"), "__str__").to(str) == "torch.FloatTensor" { tap_ok(6, "test_type_float_str") } else { tap_not_ok(6, "test_type_float_str", "got " + py_call(py_call(linspace(0.0, 1.0, 5), "type"), "__str__").to(str)) }
    if py_call(py_call(arange(5), "type"), "__str__").to(str) == "torch.LongTensor" { tap_ok(7, "test_type_str") } else { tap_not_ok(7, "test_type_str", "got " + py_call(py_call(arange(5), "type"), "__str__").to(str)) }
}
"##,
            ),
        ];
        for (name, src) in corpus {
            let once = lower_source(src).unwrap_or_else(|e| panic!("{name}: lower 失败: {e}"));
            let mut p = crate::parser::Parser::new(&once);
            assert!(p.parse().is_ok(), "{name}: 产物不可再解析:\n{once}");
            let twice =
                lower_source(&once).unwrap_or_else(|e| panic!("{name}: 二次 lower 失败: {e}"));
            assert_eq!(twice, once, "{name}: 不幂等");
        }
    }

    // ── PLAN-977 B-REVERSE-I: ACE 规范形 + 行级 source map ──

    /// ACE 执行器只能解析规范返回类型（`fn f(...) T`，无 `->`）；s2s 的
    /// ACE 产物面就是规范方言，历史方言逐字节不变。行映射：每条产物行
    /// 都有条目，未改写行精确回到原行，结构/规范化行回落到语句起点行。
    #[test]
    fn p977_s2s_ace_dialect_is_canonical_and_mapped() {
        let src = "fn fib(n int) -> int {\n    if n < 2 { return n }\n    return fib(n - 1) + fib(n - 2)\n}\nfn main() -> int {\n    return fib(10)\n}\n";

        // 历史方言（公开命令面）逐字节不变。
        let legacy = lower_source(src).unwrap();
        let (mapped_legacy, legacy_map) = lower_source_with_map(src).unwrap();
        assert_eq!(
            legacy, mapped_legacy,
            "带 map 入口在历史方言下必须逐字节同产物"
        );
        assert!(legacy.contains("fn fib(n int) -> int {"), "{}", legacy);
        assert_eq!(legacy_map.len(), legacy.lines().count());

        // ACE 方言：签名无箭头，产物仍可被原 parser 再解析（同一语言）。
        let (canonical, map) = lower_source_for_ace(src).unwrap();
        assert!(
            !canonical.contains("->"),
            "ACE 规范形不得含签名箭头:\n{}",
            canonical
        );
        assert!(
            canonical.contains("fn fib(n int) int {"),
            "规范形返回类型是裸 type word:\n{}",
            canonical
        );
        assert!(crate::parser::Parser::new(&canonical).parse().is_ok());
        assert_eq!(map.len(), canonical.lines().count(), "每行都要有条目");

        let at = |line: usize| {
            crate::s2s::emit::source_line_for_output(&map, line)
                .unwrap_or_else(|| panic!("产物行 {} 无映射", line))
        };
        // 产物行：1 fn fib / 2 if / 3 return n / 4 } / 5 return fib(..) /
        // 6 } / 7 fn main / 8 return fib(10) / 9 }
        assert_eq!(at(1), 1, "fn fib 声明行");
        assert_eq!(at(3), 2, "单行 if 内的 return n 细化到 if 原行");
        assert_eq!(at(5), 3, "未改写的 return 行精确回到原行");
        assert_eq!(at(7), 5, "fn main 声明行");
        assert_eq!(at(8), 6, "return fib(10) 精确回到原行");
        // 规范化行（声明）回落到语句起点行——文档化粒度，不是错误映射。
        assert_eq!(at(2), 1);
        assert_eq!(at(6), 1);
    }

    /// 规则改写过的那一行没有原行同形文本：map 回落到语句起点行（不猜），
    /// 未改写行仍精确。
    #[test]
    fn p977_s2s_map_falls_back_to_statement_start_on_rewrite() {
        let src =
            "use.py torch: arange\nfn main() {\n    var t = arange(6)\n    let s = t.sum()\n}\n";
        let (out, map) = lower_source_with_map(src).unwrap();
        assert!(out.contains("py_call_may(t, \"sum\").?"), "{}", out);
        assert_eq!(map.len(), out.lines().count());
        let at = |line: usize| crate::s2s::emit::source_line_for_output(&map, line).unwrap();
        assert_eq!(at(1), 1, "use 行");
        assert_eq!(at(3), 3, "未改写的 var 行精确");
        assert_eq!(at(4), 2, "改写行回落到 fn main 起点行");
    }

    /// 规范形只动签名位：字符串/字符字面量里的 `) -> ` 逐字保留。
    #[test]
    fn p977_s2s_canonical_keeps_arrow_inside_literals() {
        let src = "fn main() -> str {\n    return \") -> \"\n}\n";
        let (canonical, _) = lower_source_for_ace(src).unwrap();
        assert!(
            canonical.contains("fn main() str {"),
            "签名归一:\n{}",
            canonical
        );
        assert!(
            canonical.contains("\") -> \""),
            "字面量内的箭头必须原样:\n{}",
            canonical
        );
    }
}
