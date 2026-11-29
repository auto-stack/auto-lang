# Design 64 · ACE 语言源直达原生 PE：CST 语言前端 → 共享 Typed MIR → ace-native

2026-11-29，规划稿。承接 [PLAN-1144](../plans/archive/1144-ace-ac-language-corpus-parity.md) 的
T-02/T-03 实测与用户 2026-11-29 裁定（「这个需要建立新的计划解决，并且继续补齐更多的 AC 语料」）。
目标是让**同一份共享 Auto 源**经 AV 车道所用的语言前端编译到 `ace-native` 的真实 PE，而不是
在标量事实面另建前端。本文记录已实测事实、差距、取舍、分工与验收边界；支持状态以 current
Spec 与正式交付为准，本文不含已实现声明。

## 1. 已实测的事实

来源：PLAN-1144 冻结轮次（`case-ac-language-parity`，623 Case / 1,668 检查 / 625 条直接
AC 行），以及本稿落地前的只读代码核对。

| 事实 | 实测/代码位置 |
|---|---|
| 直接 AC 现状只有 21/625 行可真实运行 | 15 条真实 PE exit + 6 条协议诊断拒绝；604 条具名缺口 |
| 443 行在 parse 面即被拒（`source.syntax`/`unsupported`/`lex`） | `D-1144-C1` |
| 根因是前端宽度，不是 IR/后端缺失 | MN 走 `compile_scalar_source_product`（标量面）；AV 走 `compile_language_source_with_metadata`（CST 语言面） |
| AV 语言车道已把语言源编到 `CheckedModule` | `av/src/language_source_worker.rs:881` → `ace_core::source::adapter::compile_language_source_with_metadata` |
| 语言 lowering 已存在且产出共享 MIR | `lowering/src/hir_adapter.rs:611` `lower_checked_auto_language(&checked, "d_main", 0)`；AV 车道即用它（version 9） |
| 该 MIR 类型与 ace-native 消费的是同一个 | `ace_av_core::mir::MirModule`；`native/src/incremental.rs` 同样 `verify_mir` + `ace_av::cache::split_units` |
| native 已依赖语言车道所需 crate | `native/Cargo.toml`：`ace-av`、`ace-lowering`、`ace-source-query`、`ace-av-core` |
| native 已有按单元的构建入口 | `closures_driver.rs:333 closures_units_inner`、`collections_driver.rs:552 collections_units_inner`；`split_units` 对任意 MirModule 可用（`av/src/cache.rs:1020`） |
| native 已有把该族 MIR 编到 COFF/PE 的车道 | `driver.rs` 的 `Arm::Numeric` → closures/collections 单元构建 + `ace_av::cache::split_units` + rust-lld 链接 |
| 前端钩子由调用方注入 | 实例化走 `ace-source-query::instantiate_auto_program`，CT 走 `ace-source-cte`（AV 车道在 `prepare` 回调里做） |
| MIR 指令面 | `acv-core/src/mir.rs:395` `MirInstr` 约 89 个变体；native 覆盖矩阵未测（本设计 T-01 交付） |

## 2. 差距：前端宽度 + 后端族覆盖，而不是新 IR

PLAN-1144 已证明「直通原生」的机器链路（MIR→单元 COFF→rust-lld→PE→父侧 exit 判定）可用，
21 行就是它的实证。缺的两件事都在**接线层**：

1. **前端选择**：MN 标量面收不了普通语言源（`|>`、属性、泛型、枚举、`task`、`~` 等），而
   AV 车道用的 `compile_language_source_with_metadata` + `lower_checked_auto_language` 已经
   编过了 622/623 条 AV 行。native 只需改吃这份 `CheckedModule`/`MirModule`，**不建第二个
   前端、不fork lowering**。
2. **族覆盖与运行期**：语言 lowering 会用到闭包/集合/文本运行期指令与 console/宿主调用；
   native 的 closures/collections 单元车道覆盖其中大部分，但动态对象、宿主 console、CT、
   任务/异步、FFI 的机器面要么缺 arm、要么缺运行期库链接。这部分按族可测、可分阶段关闭。

预计仍会剩下的边界（不在本设计承诺内）：AV 才有的**执行语义**（AV 运行时解释器行为、trace、
取消、预算）不会因能出 PE 而自动等价；需要逐族以语料实测判定，不能以「能编译」代替。

## 3. 取舍

| 候选 | 做法 | 结论 |
|---|---|---|
| A · 复用语言前端 + 共享 MIR + native 后端 | 新 native lane：`compile_language_source_with_metadata` → `lower_checked_auto_language` → `split_units` → closures/collections 单元构建 → PE；`d_main` i32 → 进程 exit；诊断沿用同一 `stage/code` | **采用**。零新前端、零新 IR；21 行既有链路与 AV 车道都不动 |
| B · 把标量面加宽到语言全集 | 在 `compile_scalar_source_product`/AST Auto 面逐特性补 parse+lower | 不采用。等于把 AV 的 CST 前端重写一遍，且与 AV 行为二次分叉 |
| C · 只做 Gen1/AAC 路线 | 统一由 1051 bridge 出 PE，放弃 ace-native 语言车道 | 不采用。Gen1 是独立编译器身份与代际认证（PLAN-1143），不能替 AC 的「同源同判」义务 |

同一条纪律沿用 Design 62/63：不改既有 `MirInstr` 形状与 ISA；新能力走「族/产品通道」的加法；
AV 车道零改动。

## 4. 分工与阶段

| 阶段 | 内容 | 验收入口 |
|---|---|---|
| M1 冻结矩阵 | 用语言前端 + native 后端跑通 604 条具名行，按首个失败阶段/指令族出覆盖矩阵与逐族归属 | `case-ac-language-parity`（逐行类计） |
| M2 首族接通 | 入口/exit、诊断透传、文本与集合运行期链接；值/控制流/调用族转 PASS | 同上，按族 PASS 计数 |
| M3 组合族 | 记录/枚举/泛型/所有权/错误/生成器逐族；未覆盖族保留具名缺口 | 同上 |
| M4 面域补齐（另计划） | auto-script 入口域、文本返回值观测、FFI provider 绑定 | PLAN-1164 |

`C1` 443 行与 `C2` 36 行是 M1 的输入；`C3` 8 行（脚本尾返回）应在 M2 一并消失（脚本尾在
语言前端已归一化）。`C4` 5 行（trap 出口/资源码）在 M2/M3 逐条按真实运行判真伪。

## 5. 验收边界与不做的事

- 不做第二个前端、不改 AV 车道、不改 MIR 指令形状。
- 不承诺 AV 运行时语义（trace/取消/预算/资源观测）在原生面等价；这些面若产品需要，另立
  profile 义务（与 `D-1144-04` 同规矩）。
- 不以「能编译/能 exit」代替负例判定：诊断例必须按 `stage/code` 判，且与 AV 参照同源。
- 平台：Windows x64 msvc（与既有 AC 一致）；Linux 腿按 2026-11-14 裁定不在 Windows 跑。

## 6. 风险与未决

| 风险 | 处置 |
|---|---|
| 语言 lowering 的 MIR 含 native 未实现的指令（动态对象/宿主 console/任务） | M1 矩阵逐条给出；缺族以具名 `mn.unsupported.backend/<code>` 报告，不静默 |
| CT（`#{…}`/`#if`）需要 `ace-source-cte` 依赖与 store | M1 判定是否在本设计首批；若否，16_comptime 族保持具名缺口（`D-1144-01`） |
| 运行期库族（text/collections/trace）与 AV 运行时潜在语义差 | 每个族以语料正例 + 诊断例成对验收，差异具名记录 |
| 长尾：89 个 MIR 变体中冷门面（FFI/ForeignCall、Node 视图） | 归 PLAN-1164 面域计划；本设计只交语言值/控制/组合族 |