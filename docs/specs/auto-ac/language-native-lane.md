# 语言源原生车道（CST 语言前端 → 共享 Typed MIR → ace-native）

> Status: delivered（PLAN-1163 T-03，2026-11-30）。Owner: `experimental/ace/crates/native`
> (`ace-native`) 的 Language 臂。上游共用件：`ace-core` 的 CST 语言前端
> （`compile_language_source_with_metadata`）与 `ace-lowering` 的
> `lower_checked_auto_language`（共享 Typed MIR，`AUTO_LANGUAGE_MIR_LOWERING_VERSION`）。
> 范式的来源与总图见 [Design 64](../../design/64-cst-language-native-bridge.md)。

## 1. 车道定义

公共语言语料（`crates/auto-lang/test/cases/language.suite.ad`，`--target ac`）的**直接
AC 视图**就是本车道：同一份 Auto `.at` 源经受检前端、共享语言 lowering、`verify_mir`、
`split_units`，按指令族路由到三条既有发射后端，最后由 rust-lld 链接成真实 PE 并以进程
exit 判定。**零新前端、零新 IR**；AV/A2R/Gen1 车道读取同一份语料、行为不变。

- recipe：`ac/mir-native-language-v1`（worker 信封同 `mnworker/1`，诊断通道
  `source-v1` 严格模式）。
- 入口：`d_main`；i32/Bool 结果即进程 exit；script `fn main()`（Unit 结果）调用后 exit 0；
  script 尾值 `Dyn` 结果按 i32 载荷解箱后 exit（拒绝保持 70）。
- 诊断：前端 `Diagnostic{stage,code,message,span}` 原样成为
  `mn.unsupported.frontend`（`source_error.causes` 载荷），后端缺族以
  `mn.unsupported.backend/<code>`（`mn.unsupported.<kind>`）具名；**语言车道不回退标量面**
  （不同判据）。
- 三条发射后端的选择（模块级，指令族优先）：closure 指令 → closures 车道；
  List/Variant/Place 指令或语言模块的 Dyn/Nil/Object 值面 → collections 车道；
  其余 → generic 车道（`LowerMode::Language`，numeric 值面 + console/1 host calls）。

## 2. 值面

| 面 | 表示 |
|---|---|
| i8/u8/u32/f32/i32/bool/char | I32 立即数（char 即码点） |
| i64/u64/f64 | I64 位载体 |
| Str / StrView / Record / RecordView | 所有/借用文本对（ptr,len）与记录单元（详 [data-resource-contract.md](data-resource-contract.md)） |
| List / Variant / Place / Dyn / Object | collections 单元的 cell（详 [source-collections-variants.md](source-collections-variants.md)） |
| `Unit` | 零表示 token：只出现在 print 内建槽与 script `fn main()` 签名；无机器值 |
| console/1 `print`/`eprint` | generic 车道走既有 console/1 内联格式化 + `mn_console_write` shim；collections/closures 车道走 `ace-collections-runtime` 的 `mn_coll_console_{text,i32,bool,char}`（十进制/true-false/UTF-8/原文 + 单 LF） |

## 3. 入口与退出

- i32/Bool 入口：`ac_start` 包装层调用 `d_main`，结果为 exit。
- Unit 入口（`fn main()` script）：包装层以无返回签名调用，exit 0。
- Dyn 入口（script 尾值）：包装层以 `mn_coll_dyn_take` + i32 描述符解箱 out cell，
  i32 载荷为 exit；解箱拒绝保持冻结 trap exit 70；解箱后两格 drop，live 审计为 0。
- 能力：语言单元携带 checked 模块的 `required_capabilities`（console/1、文本扫描等）；
  Nil-only 模块同样声明 `av.language-values/1`。

## 4. 族级覆盖（PLAN-1163 T-03 冻结实测，445 条单文件正例）

转 PASS = 真实 PE 运行 exit 与行自身 oracle 一致；保留 = 具名后端/前端缺口（含
`mn.unsupported.backend/<code>`）。行集与命令见 PLAN-1163 §8/§9。

| 族（语料目录） | 转 PASS | 保留 | 保留主码 |
|---|---|---|---|
| 01_controls | 10 | 0 | — |
| 02_basics | 9 | 0 | — |
| 03_numbers | 5 | 4 | instruction/host-console(out of F32/F64 print)/type |
| 04_text | 4 | 0 | — |
| 05_calls | 16 | 0 | — |
| 06_functions | 10 | 1 | type |
| 07_collections | 10 | 8 | closures List/Variant |
| 08_types | 33 | 3 | host-console(F32 print)/backend.lowering |
| 09_patterns | 12 | 0 | — |
| 10_dynamic | 23 | 6 | collections-closure(entry)/runtime-value/frontend |
| 11_modules | 0 | 8 | frontend |
| 12_ownership | 31 | 10 | instruction(FieldMove/ListFieldView)/backend.lowering |
| 13_errors | 6 | 9 | mn.invoke(error unwind) |
| 14_generators | 13 | 11 | mn.invoke |
| 15_generics | 65 | 14 | closures List/Variant/backend.lowering |
| 16_comptime | 5 | 6 | frontend(#ct not wired) |
| 17_async | 0 | 34 | sched-lane（T-04 判定，交 1068） |
| 18_metadata | 5 | 4 | sched-lane/frontend |
| 19_ffi | 0 | 3 | frontend（F1 foreign 族，交 PLAN-1164） |
| 20_script | 1 | 54 | frontend（auto-script 入口域，交 PLAN-1164） |
| 21_composition | 0 | 3 | frontend/instruction |
| 22_domain | 1 | 0 | — |
| 23_stdlib | 1 | 7 | instruction/mn.invoke |

语料 `case-ac-language-parity` 直接 AC 视图：**264 PASS / 359 SKIP**（T-02 为 167 PASS）。
`D-1144-C1/C2` 标量面族清单由本车道逐行接管（转 PASS 或具名搬入）。

## 5. 具名边界（不承诺）

- AV 运行时语义（trace/取消/预算/错误消息字符串/生成器 iterator 状态机）不要求在原生面
  等价；`mn.invoke`（Invoke/Raise 错误展开）原生面保持具名拒绝。
- 调度族（SCHED_*/`__sched_*`）不接入本车道（T-04 判定：调度车道是独立臂，
  语言 lowering 的调度行归 PLAN-1068/后续计划）。
- CT（`#{…}`/`#if`）不接入（CTE 车道独立；行保持 frontend 具名）。
- auto-script 入口域、文本返回值观测、FFI provider 绑定归 PLAN-1164。
- float 打印（F32/F64）保持具名拒绝（console/1 文案格式未在原生面定义）。
