# Design 84 · 语言级高精度十进制类型 `Decimal`（任意精度 `BigDecimal`）

2026-12-25 起草 · 承接 [Design 75（Wave 9-B 数值标准库）](75-ace-stdlib-phase3-wave8-to-wave11.md)、[PLAN-1124（按需嫁接的一等标准库类型）](../plans/archive/1124-av-stdlib-json-and-csv.md) 与 [PLAN-1136（ACE 算术运算符重载）](../plans/archive/1136-ace-arithmetic-operator-overloads.md)。

## 1. 背景与目标

`auto-lang` 的 IEEE-754 `float`（`f32`）和 `double`/`f64` 存在二进制浮点舍入误差（如 `0.1 + 0.2 != 0.3`）与精度上限（最多 15–17 位有效数字、指数受限）。金融核算、科学计算、日常/专业计算器（如 `auto-calc`）及任意精度数学场景需要**语言级一等任意精度十进制类型 `Decimal`（`BigDecimal`）**。

已有资产 `stdlib/ace/asm/bigint.at` 与 `stdlib/ace/asm/decimal.at`（PLAN-1278）实现了纯 Auto、零 FFI 的大整数/十进制过程库，但存在四个核心差距：
1. **不是一等类型**：以原始 `List<int>` 编码（`[0]=scale, [1]=sign, [2..]=limbs`），无静态类型身份、无封装、易误用。
2. **无原生字面量与完整运算符**：缺少十进制字面量（如 `0.1m`、`123456789012345678901234567890.5m`），且 PLAN-1136 目前仅支持二元 `+ - * /`，尚未覆盖 `%`、比较 `== != < <= > >=` 及一元负号 `-x`。
3. **精度与语义边界受限**：现有 `asm/decimal.at` 不支持负 `scale`（如 `1e1000` 会膨胀大量零 limb），`dec_div` 注释中留有粘滞位（sticky bit）未折入的舍入隐患，缺少 `UP`/`FLOOR`/`CEILING` 舍入模式与任意精度初等/超越函数（`sqrt`/`pow`/`ln`/`exp`/`sin`/`cos`/`tan`/`atan`/`pi`/`e`）。
4. **缺少单文件普通 Auto 面的直接可用性**：需要像 `JsonValue`（PLAN-1124）那样无需手动拼装依赖即可直接使用，且未使用时零体积、零编译开销。

## 2. 跨语言对标与选型结论

| 参考语言/实现 | 内部表示 | 优点 | 局限 | Auto 吸收点 |
|---|---|---|---|---|
| **Java `BigDecimal`** | `unscaled: BigInteger` + `scale: int` + `MathContext` | 真正不限位数；`+ - *` 精确；`/` 显式精度与 6 种标准舍入模式 | 无运算符重载（`a.add(b)` 冗长）；无十进制字面量 | 采用 `(sign, scale, limbs)` 任意精度模型、6 种标准舍入模式与上下文精度控制 |
| **Python `decimal.Decimal`** | 任意精度十进制 + 上下文精度 + 原生运算符 | 原生 `+ - * / % == != < <= > >=` 与一元 `-`；内置 `sqrt/ln/exp` 与科学记数法 | 动态类型、依赖 C `_decimal` 扩展 | 全套原生运算符、默认 34 位有效数字（decimal128 级）除法精度、内置任意精度超越函数 |
| **C# `decimal`** | 固定 128-bit（28–29 位）+ `m` 后缀字面量 | `0.1m` 字面量极其自然；运算符一等公民 | 位宽固定（上限 $7.9\times 10^{28}$），不是 BigDecimal | 采用 **`m` 后缀字面量**（不与 `f`/`f32`/`d`/`f64` 冲突），但底层**不限位数** |
| **Rust `bigdecimal` / Go `shopspring/decimal`** | 任意精度大整数 $\times 10^{-\text{scale}}$ | 值语义清晰；无隐式浮点污染 | 需第三方 crate；Rust 无字面量 | 禁止与 `float`/`f64` 隐式混算，只允许显式转换（`from_f64` / `to_f64`）与与 `int` 的精确互操作 |

## 3. 核心架构设计

### 3.1 数据表示（任意精度、零外部依赖）

```auto
pub type Decimal {
    sign int          // 0 = 零, 1 = 正, -1 = 负
    scale int         // 数值 = sign * unscaled * 10^(-scale)
                      // scale > 0 表示小数位数；scale < 0 表示 × 10^|scale|（O(1) 表达 1e10000）
    limbs List<int>   // 小端 base-10000 肢体数组（不限位数；0 <= limb < 10000；规范化无前导零肢体）
}
```

关键不变量：
- `sign == 0` 当且仅当数值为零，此时 `limbs` 为空、`scale == 0`。
- `limbs` 使用基数 $B = 10\,000$，任意两肢体乘积最大为 $9999^2 = 99\,980\,001 < 2^{31}-1$，在 32 位 `int` 上完全无溢出，兼容所有后端（AV / AC / A2R / A2PY / A2C / A2TS）。
- `scale` 为有符号 32 位整数：支持超小小数（如 `1e-5000`）与超大数量级（如 `1e10000`），不因指数大小而膨胀内存。

### 3.2 语言层扩展（零 MIR/ABC 线格式破坏）

为什么不新增独立的 MIR 指令与 ABC 线格式标签？
- Auto 已有两条经过多后端验证的语言基础设施：
  1. **运算符方法重载（PLAN-1136）**：中缀/一元运算符在共享 `resolve` 层绑定为受检普通实例方法调用（`sm_Decimal___operator_*`），所有后端（AV / AC / A2R / A2PY / A2C / A2TS）自动获得一致语义，零 MIR/ABC 变更、零额外运行时符号、零二进制膨胀。
  2. **按需标准库嫁接（PLAN-1124）**：与 `JsonValue` 同构，只有当源码引用 `Decimal` 或使用了 `...m` 十进制字面量时才按需嫁接 `stdlib/ace/std/decimal_auto.at`；未使用的程序字节完全不变。

本设计在共享前端补齐以下三项语言能力：

#### A. 完整运算符重载（扩展 PLAN-1136）
在 `ext Type { ... }`（仅普通 Auto 面）中扩展可声明的反引号运算符方法：
- **二元算术**：`` `+` ``、`` `-` ``、`` `*` ``、`` `/` ``、新增 `` `%` ``（`__operator_rem`）
- **二元比较**：新增 `` `==` ``（`__operator_eq`）、`` `!=` ``（`__operator_ne`）、`` `<` ``（`__operator_lt`）、`` `<=` ``（`__operator_le`）、`` `>` ``（`__operator_gt`）、`` `>=` ``（`__operator_ge`）
- **一元负号**：新增零参 ``fn `-`() R``（`__operator_neg`，通过参数个数 `0` 与二元 ``fn `-`(rhs T) R`` 精确区分，无需新关键字）

语义纪律与 PLAN-1136 一致：
- 仅在 `ext` 块中的只读实例方法位合法；禁止点号直接调用 `__operator_*`。
- 二元运算符按左操作数名义类型 + 运算符 + 右操作数静态类型精确分派（支持 `Decimal + Decimal` 与 `Decimal + int` 并存）。
- 比较运算符（`== != < <= > >=`）在 `resolve.rs` 的二元分发中优先于默认记录相等性检查命中已声明的运算符槽（支持数值语义相等，例如 `1.0m == 1.00m` 为 `true`，即使两者内部 `scale` 不同！）。
- 一元 `-x` 在 `resolve.rs` 的 `UnaryOp::Neg` 分发中检查记录是否声明了 `__operator_neg`。

#### B. 十进制字面量（`m` 后缀）
- 语法：`<digits>[.<digits>][e|E[+]<digits>]m`（`affix-num` 词法规则已原生将其切为单个 token，零文法破坏），例如：
  - `0.1m`、`42m`、`1_000_000.25m`
  - `1234567890123456789012345678901234567890.123456789m`（任意长度，不受 64-bit 限制！）
  - `1.5e20m`
  - `-0.25m`（由一元负号折叠或直接调用一元 `-`）
- 负指数科学字面量如 `1.5e-20` 可写 `Decimal.from_str("1.5e-20")`（后续若扩 `affix-num` 词法可进一步原生支持）。
- AST / Resolve 降层：`ExprKind::DecLit(String)`（保留精确规范化十进制文本，绝不经过 `f64` 中转！）→ 在 `resolve.rs` 直接降层为 `Decimal.from_str("<text>")` 静态调用，自动触发 `Decimal` 按需嫁接。

#### C. 舍入模式与粘滞位（Sticky-Bit）精确性
提供 6 种与 Java `RoundingMode` / IEEE-754 对齐的舍入模式常量：
- `DEC_ROUND_HALF_UP = 0`（四舍五入，远离零）
- `DEC_ROUND_HALF_EVEN = 1`（银行家舍入，默认）
- `DEC_ROUND_DOWN = 2`（向零截断）
- `DEC_ROUND_UP = 3`（远离零进位）
- `DEC_ROUND_FLOOR = 4`（向 $-\infty$ 取整）
- `DEC_ROUND_CEILING = 5`（向 $+\infty$ 取整）

**除法精确舍入证明（修复原 `asm/decimal.at:341` 遗留问题）**：
计算 `a / b` 到目标 `scale` 时，多求 1 位保护位（guard digit），同时保留精确余数 `r`：
- 若 `r != 0` 且保护位为 `0` 或 `5`，按粘滞位语义将剩余信息折入（`0` 视作略大于 `0`，`5` 视作严格大于半值 `> 0.5`），确保 `HALF_EVEN`、`HALF_UP`、`UP`、`FLOOR`、`CEILING` 在**任何精确半值边界**都 100% 精确，绝不发生二次舍入误差。

### 3.3 完整公共 API 契约

- **构造**：
  - `Decimal.from_str(s str) Decimal`（支持正负号、下划线/空白清理、任意位数整数/小数、科学记数法 `e`/`E` 正负指数）
  - `Decimal.from_int(n int) Decimal`
  - `Decimal.zero() Decimal`、`Decimal.one() Decimal`
  - `Decimal.pi(prec int) Decimal`（Machin 公式，任意精度 $\pi$）
  - `Decimal.e(prec int) Decimal`（Taylor 级数，任意精度 $e$）
- **运算符（`ext Decimal`）**：
  - `Decimal` 之间的 `+`, `-`, `*`, `/`, `%`, `==`, `!=`, `<`, `<=`, `>`, `>=`, 一元 `-`
  - `Decimal` 与 `int` 混算：`+`, `-`, `*`, `/`, `%`, `==`, `!=`, `<`, `<=`, `>`, `>=`
  - 默认 `/` 使用 **34 位有效数字（decimal128 级）+ `ROUND_HALF_EVEN`** 并自动去除尾部无效零，兼顾 `1m / 3m` 的精度与可读性。
- **精确算术与上下文方法**：
  - `.add(rhs Decimal) Decimal`、`.sub(rhs Decimal) Decimal`、`.mul(rhs Decimal) Decimal`
  - `.div_scale(rhs Decimal, scale int, mode int) Decimal`（按小数位精确除法）
  - `.div_prec(rhs Decimal, sig int, mode int) Decimal`（按有效数字精确除法）
  - `.rem(rhs Decimal) Decimal`、`.neg() Decimal`、`.abs() Decimal`
  - `.cmp(rhs Decimal) int`（返回 `-1 / 0 / 1`）
  - `.round(scale int, mode int) Decimal`、`.quantize(scale int, mode int) Decimal`、`.normalize() Decimal`
  - `.scale() int`、`.signum() int`、`.precision() int`（总有效十进制位数）
  - `.is_zero() bool`、`.is_negative() bool`、`.is_integer() bool`
  - `.to_str() Str`、`.to_plain_str() Str`、`.to_fixed(places int) Str`、`.to_sci_str(sig int) Str`
  - `.to_int() int`、`.to_f64() f64`
- **任意精度数学函数**：
  - `.sqrt(prec int) Decimal`（Newton-Raphson）
  - `.pow_int(exp int, prec int) Decimal`（快速幂，支持负整数指数）
  - `.exp(prec int) Decimal`（参数规约 + Taylor）
  - `.ln(prec int) Decimal`（参数规约 + `atanh` 级数）
  - `.log10(prec int) Decimal`
  - `.pow(exp Decimal, prec int) Decimal`
  - `.sin(prec int) Decimal`、`.cos(prec int) Decimal`、`.tan(prec int) Decimal`、`.atan(prec int) Decimal`

## 4. 分期交付路线

| 期 | 范围 | 验收标准 |
|---|---|---|
| **Phase 1（PLAN-1466，✅ 已交付）** | 1) 扩展 PLAN-1136 运算符重载（`%`、`== != < <= > >=`、一元 `-`）；2) `m` 后缀任意精度字面量；3) 修复 `asm/decimal.at` 粘滞位与舍入；4) 新增 `stdlib/ace/std/decimal_auto.at` 一等 `Decimal` 类型并接入普通 Auto 按需嫁接；5) 修复 `ace-a2x-python` `RecordCtor` 资源字段移动解武装缺陷 | 已在 `ace-core`（20/20）、`ace-av`（5/5，含 60 位 $\pi$ 与 6 种舍入/粘滞位）、`ace-a2x-rust`（原生 `rustc` 实跑）与 `ace-a2x-python`（原生 `python3` 实跑）全量通过 |
| **Phase 2（后续）** | 1) 小写 `decimal` 内建类型别名；2) AGE UI 包面（`auto-ui-tool`）直接开放 `Decimal` 嫁接，令 `auto-calc` 零拷贝直连语言级 `Decimal`；3) `affix-num` 词法支持负指数科学字面量 `1.5e-20m` | `auto-ui` 更新 `auto-lang` 基线后端到端验证 |

## 5. 风险与缓解

- **大位数运算性能**：基数 $10^4$ 的学校乘法/二分试商除法在 34–100 位精度下仅需 9–25 个 limb，单次操作微秒至亚毫秒级；对于 `sqrt/ln/exp/trig` 的中间计算使用 `prec + 6` 保护位并在每步迭代后截断，防止中间结果指数级膨胀。
- **与既有 PLAN-1136 负控测试兼容**：原 `operator_methods_1136.rs` 用 `` `%` `` 作为“非法运算符名”的反例；扩展后将反例更新为真正不支持的 `` `&&` `` / `` `^` ``，保持非法运算符名拒绝语义不变。
- **未引用程序的零回归**：沿用 PLAN-1124 的标识符/字面量检测，未提及 `Decimal` 且无 `...m` 字面量的源码不触发嫁接，现有测试与产物逐字节不变。
