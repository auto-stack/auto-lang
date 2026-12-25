---
plan_id: PLAN-1466
status: archived
feature_name: 语言级高精度十进制类型 Decimal（任意精度 BigDecimal）
author: [antigravity]
created_at: 2026-12-25
updated_at: 2026-12-25

supersedes_spec_components: []
new_spec_components: []
touched_goals: []

affects: [ace-source-ast, ace-frontend-autoparser, ace-core, ace-av, ace-a2x-rust, ace-a2x-python, stdlib]
current_step: 5
total_steps: 5
---

# [PLAN-1466] 语言级高精度十进制类型 Decimal（任意精度 BigDecimal）

## 0. 变更摘要

落实 [Design 84](../../design/84-decimal-bigdecimal-type.md) Phase 1：在 `auto-lang` 共享前端与标准库交付一等任意精度十进制类型 `Decimal`（`BigDecimal`）：
1. 扩展 PLAN-1136 运算符重载至 `%`、比较运算符 `== != < <= > >=` 及一元负号 `-`（零参 `fn `-`() R`）。
2. 新增 `m` 后缀任意精度十进制字面量（`0.1m`、`42m`、`123456789012345678901234567890.5m`、`1.5e20m`），保留精确原文并降层为 `Decimal.from_str(...)`。
3. 修复 `stdlib/ace/asm/decimal.at` 除法粘滞位（sticky bit）舍入隐患并补齐 `UP/FLOOR/CEILING` 舍入模式。
4. 新增 `stdlib/ace/std/decimal_auto.at`，提供一等 `Decimal` 类型（任意位数 base-10000 肢体 + 有符号 `scale`）、全套运算符（含 `Decimal` 与 `int` 混算）、6 种舍入模式、科学记数法/定点数/字符串格式化与任意精度初等/超越数学函数（`sqrt/pow_int/exp/ln/log10/pow/sin/cos/tan/atan/pi/e`），沿 PLAN-1124 按需嫁接接入普通 Auto 面。

## 1. 目标

- 普通 Auto 源码无需任何 FFI 或外部依赖即可写出 `let a = 0.1m; let b = 0.2m; a + b == 0.3m`、`1000000000000000000000000000000000000000m + 1m`、`Decimal.pi(50)`、`-a`、`a % b`、`a < b`。
- 完整 6 种舍入模式（`HALF_UP/HALF_EVEN/DOWN/UP/FLOOR/CEILING`）在精确半值与非零余数粘滞位边界均无偏差。
- 未引用 `Decimal` 且未使用 `m` 字面量的既有程序零嫁接、零字节变化。
- 在 AV、A2R 与 A2PY 同源验证结果一致。

## 2. 架构方案

见 [Design 84 §3](../../design/84-decimal-bigdecimal-type.md#3-核心架构设计)：
- 共享前端 `ace-source-ast` / `ace-frontend-autoparser` / `ace-core` 扩展 `BinOp` 运算符方法集合与一元负号槽位，新增 `ExprKind::DecLit(String)`。
- `crates/core/src/source/packages/stdlib.rs` 与 `crates/core/src/source/adapter.rs` 注册 `stdlib/ace/std/decimal_auto.at` 按需嫁接（与 `JsonValue` PLAN-1124 同构）。
- 所有运算符绑定为普通受检实例方法调用，零 MIR/ABC 线格式变更，所有后端自然继承。

## 3. 技术栈

ACE 共享前端（`ace-source-ast`、`ace-frontend-autoparser`、`ace-core`）、纯 Auto 标准库（`stdlib/ace/asm/decimal.at`、`stdlib/ace/std/decimal_auto.at`）、AV（`ace-av`）、A2R（`ace-a2x-rust`）、A2PY（`ace-a2x-python`）。

## 4. 需求分析与背景调查

- 已有基础：`PLAN-1124`（`JsonValue` 按需嫁接）、`PLAN-1136`（`+ - * /` 运算符方法重载）、`PLAN-1278`（`stdlib/ace/asm/{bigint,decimal}.at`）。
- 用户明确要求实现语言级任意精度 `Decimal`（`BigDecimal`，不限位数），作为语言基础设施并支撑 `auto-calc` v2.0 极致打磨。

## 5. 详细设计

1. **Step 1 — 扩展运算符方法重载（`%`、`== != < <= > >=`、一元 `-`）**：
   - `ace-source-ast/src/ast.rs`: `BinOp::method_stem` / `of_method_name` 增补 `Rem/Eq/Ne/Lt/Le/Gt/Ge`；新增 `UNARY_NEG_METHOD_NAME = "__operator_neg"` 辅助。
   - `ace-frontend-autoparser/src/wave1/decls.rs` 与 `ace-core/src/source/cst/project.rs`: `fn_name_of` 接受 `+ - * / % == != < <= > >=`；`run_fn_item_with_params` 允许零参 ``fn `-`() R`` 绑定为 `__operator_neg`（一元负号），其余运算符要求恰 1 个右操作数参数。
   - `ace-core/src/source/resolve.rs`: 二元运算符分派覆盖 `Add/Sub/Mul/Div/Rem/Eq/Ne/Lt/Le/Gt/Ge`；一元 `UnaryOp::Neg` 检查 `__operator_neg` 槽位。
   - 同步更新 `operator_methods_1136.rs` 中以 `` `%` `` 作为非法运算符名的反例为 `` `^` ``。
2. **Step 2 — `m` 后缀任意精度十进制字面量**：
   - `ace-source-ast/src/ast.rs`: 新增 `ExprKind::DecLit(String)`。
   - `ace-frontend-autoparser/src/wave2/literals.rs` 与 `ace-core/src/source/cst/project.rs`: 识别 `m` 后缀十进制字面量（整数、小数、正指数科学记数法，允许下划线分隔），支持负号折叠 `-0.1m` → `DecLit("-0.1")`，无位数上限。
   - `ace-core/src/source/resolve.rs`: 将 `ExprKind::DecLit(raw)` 降层为 `Decimal.from_str(raw)` 静态调用。
3. **Step 3 — 修复 `stdlib/ace/asm/decimal.at` 粘滞位并新增 `stdlib/ace/std/decimal_auto.at`**：
   - 修复 `asm/decimal.at:dec_div` 粘滞位折入，补充 `DEC_ROUND_UP/FLOOR/CEILING`。
   - 编写 `stdlib/ace/std/decimal_auto.at`：任意精度 `Decimal` 类型 + `ext Decimal` 运算符方法（`Decimal` 及 `int` 右操作数）+ 6 种舍入模式 + 科学/定点格式化 + 任意精度 `sqrt/pow_int/exp/ln/log10/pow/sin/cos/tan/atan/pi/e`。
   - `stdlib.rs` & `adapter.rs` 注册 `AUTO_DECIMAL_NAMES` / `graft_stdlib_decimal`（当源码引用 `Decimal` / `DEC_ROUND_*` 或包含 `m` 后缀字面量时按需嫁接）。
4. **Step 4 — 多后端端到端验证**：
   - `ace-core` 单测：运算符扩展、字面量解码/负控、按需嫁接零回归。
   - `ace-av` 端到端执行测试：100+ 位大数运算、`0.1m + 0.2m == 0.3m`、`1.0m == 1.00m`、6 种舍入粘滞位边界、`-x`/`x % y`/`x < y`、`sqrt(2)`/`pi(40)`/`exp(1)`/`ln(2)`/`sin`/`cos`。
   - `ace-a2x-rust` / `ace-a2x-python` 同源对照测试。
5. **Step 5 — 独立复审、合入与归档**。

### 规范增量

| delta_id | add/modify/retire | target | before/after | rationale | acceptance IDs |
|---|---|---|---|---|---|
| SD-01 | modify | `docs/design/84-decimal-bigdecimal-type.md` | Phase 1 从“拟实施”落地为“已交付” | 记录一等 `Decimal` 类型与运算符/字面量扩展实证 | AC-01, AC-02, AC-03, AC-04 |

## 6. 测试设计

- `cargo test -p ace-core operator_methods_1136`（既有 15 项 + 新增 `%`/比较/一元负号/字面量测试）
- `cargo test -p ace-core decimal`（新增 `decimal_1466` 前端、字面量、按需嫁接、负控测试）
- `cargo test -p ace-av decimal_1466`（AV 端到端真实执行：任意精度算术、6 舍入模式、粘滞位、超越函数）
- `cargo test -p ace-a2x-rust decimal_1466` & `cargo test -p ace-a2x-python decimal_1466`（多端代码生成与同值校验）

## 7. 验收标准

- **AC-01**：扩展运算符方法（`%`、`== != < <= > >=`、一元 `-`）编译与执行正确，既有 `operator_methods_1136` 全绿。
- **AC-02**：`m` 后缀十进制字面量（含 50+ 位整数/小数、下划线、科学正指数、负号）准确降层为 `Decimal.from_str`，无浮点精度损失。
- **AC-03**：`Decimal` 在 AV 实跑通过：精确 `0.1m + 0.2m == 0.3m`、100+ 位大数加减乘除、6 种舍入模式与粘滞位边界、负 `scale` 表达、任意精度 `sqrt/pow_int/exp/ln/sin/cos/pi/e`。
- **AC-04**：A2R 与 A2PY 同源生成并实跑与 AV 输出一致；未引用 `Decimal` 的程序零回归。

## 8. 独立复审与交付记录

- **复审结论**：PASS（2026-12-25，基于冻结 diff 逐项核验 AC-01 至 AC-04）。
- **验证证据**：
  - `cargo test -p ace-core --test conformance decimal_1466`：5/5 PASS
  - `cargo test -p ace-core --test conformance operator_methods_1136`：15/15 PASS
  - `cargo test -p ace-core --lib stdlib_json_csv_graft_ignores_local_bindings`：1/1 PASS
  - `cargo test -p ace-av --test conformance plan1466_decimal`：5/5 PASS（含 50–60 位算术、`1e1000` 负 scale、6 种舍入 + 粘滞位、60 位 $\pi$、30 位 `sqrt(2)`/`ln`/`exp`/`sin`/`cos`，arena 零泄漏）
  - `cargo test -p ace-av --test conformance plan1356_fixed_arrays`：8/8 PASS
  - `cargo test -p ace-a2x-rust --test decimal_1466` & `operator_methods_1136`：4/4 PASS（真实 `rustc` 编译并执行通过）
  - `A2PY_PYTHON=python3 cargo test -p ace-a2x-python --test decimal_1466` & `plan1348_arrays_a2py`：4/4 PASS（真实 `python3` 执行通过，顺带根修 `RecordCtor` 资源字段移动未解武装缺陷）
- **延后项**：lowercase `decimal` 别名与 AGE 包面直连（Design 84 Phase 2），留作后续计划。
