---
plan_id: PLAN-1133
status: drafting
feature_name: "AV/Python 混合程序兼容"
author: [Codex]
created_at: 2026-11-24
updated_at: 2026-11-24
plan_revision: 1
current_step: 0
total_steps: 6
depends_on: [PLAN-1107, PLAN-1120, PLAN-1129]
supersedes_spec_components: [docs/specs/auto-av/python-interop.md, docs/specs/auto-a2x/python-ecosystem-integration.md]
new_spec_components: []
touched_goals: [GOAL-002]
affects: [auto-av, auto-a2x, auto-semantics]
---

# [PLAN-1133] AV/Python 混合程序兼容

## 0. 变更摘要

2026-11-24 起草。承接 `D-1129-01`、`D-1129-08` 和 `D-1129-09`：运行期负整数实参、Python 对象一元负号，以及 `use.py` 与 Auto List 高阶方法的组合。

## 1. 目标

同一 Auto 源在 Windows AV 和 A2PY 上，将运行期算出的负 `int` 正确送到 Python；Python 对象直接取负获得一致、带源位置的具名诊断，显式提取 Auto 数值后可正常取负；导入 `use.py` 后，纯 Auto List 的高阶调用继续按 Auto 类型绑定并执行。

本计划采用先显式提取再取负的规则。Python 对象自定义一元协议、通用容器跨界及 1129 的第三方包冷启动预算，沿各自现行合同处理。

## 2. 架构方案

区分受检的 Auto 数值与 Python 对象值。Auto 数值经既有帧编码与 provider 分派；帧的长度按实际 payload 字节数计算。对象属性、调用返回值和局部绑定继续传递对象身份，在共享语义处处理不受支持的一元操作，覆盖直接表达式、嵌套一元链以及实参位置。纯 Auto `List` 和闭包的绑定保持自身类型事实，`use.py` 影响实际导入及 Python 对象运算。

## 3. 技术栈

`experimental/ace/crates/core/src/source/{py,resolve}.rs`、`experimental/ace/crates/core/src/py_ops.rs`、`experimental/ace/crates/a2x-python/src/lower.rs`、`crates/auto-lang/test/cases/language/script/python-float-args.case.ad`、`experimental/ace/crates/abi/tests/cases/{py_ops_1107,py_float_1129}.rs`。

实施树为 `D:/autostack/.wt/lang-1133/auto-lang`，分支 `plan-1133-dev`。

## 4. 需求分析与背景调查

取材基线 `816585732`，仓库背景见 [总览](../specs/overview.md)，行为依据为 [AV Python 互操作](../specs/auto-av/python-interop.md)、[A2PY Python 生态](../specs/auto-a2x/python-ecosystem-integration.md)、[1120](archive/1120-av-generic-list-hof.md)、[1129](archive/1129-ace-python-runtime-float-arguments.md) 及 [已知债务](KNOWN-DEBT-AND-RISKS.md)。`py.rs` 的 `__py_dlen` 和 `__py_chunk_i` 对负整数遗漏符号位，已证帧长度与实值不符。1129 还记录了对象按整数处理的实测与 `use.py` 触发 List 闭包绑定异常，后者的根因待 T-01 上当前树观察受检事实。

用户授权创建本计划草案，范围为 auto-lang 的三项互操作收尾及同源验收。使用已有 Python 准备和依赖；拟验主体用 builtins 或 Python 标准库。

## 5. 详细设计

- T-01 重放三个受影响行为和正常对照，核对普通 AV 与 A2PY 的真实入口、对象事实、实参分类和诊断阶段。记录类型解析分歧点，输出三项各自的合规操作及失败条件。
- T-02 修正运行期整数帧，覆盖有符号十进制边界及位置/命名实参，生成长度与 payload 一致。沿原布局和受检派发执行，保留原浮点、句柄、帧身份、授权及畸形输入拒绝。
- T-03 对 Python 对象直接取负给出具名诊断并指向实际一元表达式，可提示先 `.to(double)` 或其他已受支持的显式提取。对 Auto 数值的一元链继续按 Auto 规则执行。失败用例核对象未进入整数运算或外部调用，保留原合法对象传递、属性读取和显式提取。
- T-04 恢复 `use.py` 下纯 Auto `map/filter/find/any/all` 的闭包类型和执行。先用原复现查看导入前后的接收者、闭包参数和操作数类型事实，复用 1120 对应高阶方法。独立覆盖短路和回调类型错误，并在同一程序内验 Python 调用。

### 规范增量

| delta_id | 方式 | 目标 | 规则变化与理由 | 验收 |
| --- | --- | --- | --- | --- |
| SD-01 | modify | `docs/specs/auto-av/python-interop.md` | 写明带符号整数实参、对象取负规则和普通 AV 的 List/闭包组合 | AC-01～AC-03 |
| SD-02 | modify | `docs/specs/auto-a2x/python-ecosystem-integration.md` | 写明 A2PY 对象取负诊断、合法显式提取和同源检查 | AC-02、AC-03 |

## 6. 测试设计

| 用例 | 任务 | 实际入口与输入 | 独立预期 |
| --- | --- | --- | --- |
| V-01 | T-02 / AC-01 | 两端执行 `repr(a-b)`、`repr(-n)`、运行期 i32 最小值与负值命名实参。对照已有整数字面量、非负值和浮点实参 | Python 实际收到值，返回 `"-1"`、`"-3"`、`"-2147483648"` 等对应结果；`round(2.5d, ndigits: -digits)` 的对照输入 `digits=1` 返回 `0.0`；负号计入长度并由实际分派证实 |
| V-02 | T-03 / AC-02 | `-o`、`-o.real`、对 Python 调用结果取负及两层取负，覆盖位置和关键字槽；对照 `-o.real.to(double)` 与 Auto 数值 | 两端在绑定/受检阶段报告一致的诊断类别及原源位置，失败表达式未进入执行；显式提取后得到 `-0.25` 等对应数值 |
| V-03 | T-04 / AC-03 | 同一 Auto List/闭包在有无 `use.py builtins: repr` 时执行，导入版本还运行真实 `repr`；加回调错型和短路对照 | `List<Str>` 输入 `["a", "bb"]` 的映射长度为 `1,2`；两种导入状态下过滤、查找、真假及短路结果一致；错型得到 Auto 回调类型诊断；Python 调用有独立结果 |
| V-04 | T-02～T-04 / AC-01～AC-03 | 复用 1107/1129 合法对象操作、浮点传递、畸形帧/撤权，以及 1120 普通列表近邻 | 合法用例保原值和求值次数；拒绝仍在约定阶段且无外部副作用 |

V-01～V-03 从 [共享语言语料](../design/testing/ace-feature-organized-autodown-corpus.md) 新增或扩展具名 Case，并在 AV 与 A2PY 运行。冻结并集 `cargo t ace-source ace-semantics ace-lowering ace-abi ace-av ace-python ace-a2x case-av-language-parity case-a2py-language-parity`。若改到帧合同或实际 SDK 编解码，按真实消费面加入 `ace-foreign-contract`、`auto-bindgen` 或 `ace-m2-build`。Windows 适用腿实跑，原依赖重例和基线失败具名记录。拟验项目均未执行。

## 7. 验收标准

- [ ] AC-01 · owner_stage=`work`。V-01 及帧近邻通过，两端运行结果和实际 payload 长度成立。
- [ ] AC-02 · owner_stage=`work`。V-02 和对象近邻通过，两端对对象给出具名源诊断，合法提取、数值和对象操作通过。
- [ ] AC-03 · owner_stage=`work`。V-03 与 List/FFI 近邻通过，复现实参、真实解码、高阶方法和短路分别有断言。
- [ ] AC-04 · owner_stage=`review`。独立复核 AV/A2PY 实际派发、前门诊断与闭包绑定，重放三项前后对照并核定规范增量。
- [ ] AC-05 · owner_stage=`merge`。冻结组收据和规范回写经核对，合入归档与清理完成。

## 8. 执行步骤

当前 harness 有 TODO 工具时，实施前登记下列任务 ID。首个可执行任务为 T-01，依赖计划均已归档。

- [ ] T-01 复现三项互操作差额
  - owner_stage=`work`。在当前普通 AV 与 A2PY 路径重放 V-01～V-03，定位 `py.rs`、共享对象事实和闭包参数事实，记录正例与已知修复所需诊断；对应 AC-01～AC-03。
- [ ] T-02 修复运行期负整数帧
  - owner_stage=`work`。沿既有 `py.rs` 帮助函数及帧验证修改，补 V-01 同源及实际派发用例，重放 `py_float_1129` 近邻；对应 AC-01、SD-01。
- [ ] T-03 修复对象一元负号诊断
  - owner_stage=`work`。沿 T-01 确认的共享绑定事实处理对象及一元链，验证 V-02 和 V-04 受影响部分；对应 AC-02、SD-01/02。
- [ ] T-04 恢复 Python 导入下的 Auto 闭包
  - owner_stage=`work`。修复受影响的类型判定，重放 V-03 和 1120 的高阶方法近邻；对应 AC-03、SD-01/02。
- [ ] T-05 独立复审
  - owner_stage=`review`。重放 V-01～V-04 关键对照，查 ABI、源诊断、资源和共享规范；对应 AC-04。
- [ ] T-06 冻结验证与归档
  - owner_stage=`merge`。核冻结并集、规范、旧债关闭依据及工作树清理；对应 AC-05。

## 9. 复审记录

2026-11-24 · `stage: new` · `PLAN-1133 r1` · `outcome: pass` · `next: work / T-01`。当前为实施前草案，T-01～T-06、AC-01～AC-05 均未执行。

## 10. 待澄清事项

T-01 核定 List 闭包误判的根因和对象诊断的现有类别。将来若需支持 Python 对象的一元协议，另行按实际消费者确定操作与异常合同。
