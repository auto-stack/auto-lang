---
plan_id: PLAN-1133
status: archived
completion_kind: delivered
feature_name: "AV/Python 混合程序兼容"
author: [Codex]
created_at: 2026-11-24
updated_at: 2026-11-25
plan_revision: 1
current_step: 6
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

取材基线 `816585732`，仓库背景见 [总览](../../specs/overview.md)，行为依据为 [AV Python 互操作](../../specs/auto-av/python-interop.md)、[A2PY Python 生态](../../specs/auto-a2x/python-ecosystem-integration.md)、[1120](1120-av-generic-list-hof.md)、[1129](1129-ace-python-runtime-float-arguments.md) 及 [已知债务](../KNOWN-DEBT-AND-RISKS.md)。`py.rs` 的 `__py_dlen` 和 `__py_chunk_i` 对负整数遗漏符号位，已证帧长度与实值不符。1129 还记录了对象按整数处理的实测与 `use.py` 触发 List 闭包绑定异常，后者的根因待 T-01 上当前树观察受检事实。

用户授权创建本计划草案，范围为 auto-lang 的三项互操作收尾及同源验收。使用已有 Python 准备和依赖；拟验主体用 builtins 或 Python 标准库。

2026-11-25 用户通过 `/goal 完成计划1133` 授权按 r1 依次实施、独立复审、范围内修复、合并归档和清理。

2026-11-25 恢复执行。auto-lang 专用工作树 `D:/autostack/.wt/lang-1133/auto-lang`，分支 `plan-1133-dev`，基线 `1dd0991d3201a469ec6121652b24906ab445a73d`。只读 auto-down 同组工作树 detached@ `456c86ac886f9781e56f6153ce9aa41cd59e5c8e`。原始证据与缓存登记在 `D:/autostack/plan-artifacts/plan-1133/`。T-01 进入复现准备。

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

V-01～V-03 从 [共享语言语料](../../design/testing/ace-feature-organized-autodown-corpus.md) 新增或扩展具名 Case，并在 AV 与 A2PY 运行。冻结并集 `cargo t ace-source ace-semantics ace-lowering ace-abi ace-av ace-python ace-a2x case-av-language-parity case-a2py-language-parity`。若改到帧合同或实际 SDK 编解码，按真实消费面加入 `ace-foreign-contract`、`auto-bindgen` 或 `ace-m2-build`。Windows 适用腿实跑，原依赖重例和基线失败具名记录。起草时均未执行，实测见 §7 和 §9。

## 7. 验收标准

- [x] AC-01 · owner_stage=`work`。V-01 及帧近邻通过，两端运行结果和实际 payload 长度成立。
- [x] AC-02 · owner_stage=`work`。V-02 和对象近邻通过，两端对对象给出具名源诊断，合法提取、数值和对象操作通过。
- [x] AC-03 · owner_stage=`work`。V-03 与 List/FFI 近邻通过，复现实参、真实解码、高阶方法和短路分别有断言。
- [x] AC-04 · owner_stage=`review`。独立复核 AV/A2PY 实际派发、前门诊断与闭包绑定，重放三项前后对照并核定规范增量。
- [x] AC-05 · owner_stage=`merge`。冻结组收据和规范回写经核对，合入归档与清理完成。

**T-01 基线（`1dd0991d3`）**。`prepare-replay.py` 分开准备 debug AV、A2PY、provider、Case parent，分别 42.51/45.22/20.70/117.52 秒，provider warm 1.49 秒。Case worker 定向复现与 A2PY `run-py` 结构化响应保存在计划暂存区 `baseline-cases` / `baseline-a2py`。

- V-01 真实 AV 分派之前的帧验证报 `payload not LF-terminated`，A2PY 输出全对。实现从同一渲染 payload 取得字节长度，保留句柄路径和解码器。
- V-02 对象局部值在 AV 曾输出句柄反数 `-4`，调用结果和两层链在 A2PY 均曾将 `+0.5` 传给 `repr`，属性取负打印 `0`。显式提取对照两端通过。共享 `UnaryOut` 在数值分派前按对象事实拒绝，使用现有 `source.py-domain`；保留一元运算符坐标。当前 A2PY Case adapter 只收成功合约，A2PY 拒绝在同一语料上直接从预建 worker 的结构化诊断核对。
- V-03 带导入的两端均在闭包比较处报 `source.py-domain`。绑定的 `lambda_body` 重新分配局部编号但没有隔离 `py_locals`，导入占用的编号和首个回调参数重合。闭包以自己的局部表分类，主动重映射真实捕获。A2PY 对含 `List<int>.map` 的无导入对照还报已有 stdlib HOF 未链接，AV 普通无导入路径通过；外部入口补同一既有 List graft，避免改变原 HOF 行为。

**实施验收（`da08778eb`）**。V-01 的 AV 按渲染后字节数产生现有 `i` payload，实际 Python 返回 `-1`、`-3`、`-10`、`-2147483648`，关键字对照为 `0.0`，A2PY 同值。V-02 的五类非法形态两端均报 `bind/source.py-domain`，字节区间为 `109..111`、`114..121`、`114..126`、`116..128`、`133..140`（各自输入）。A2PY worker 的七个共用拒绝输入都验证没有生成目录，其中两个输入的 Auto 谓词错型仍为 `source.type-mismatch`。两种显式提取拼写及纯 Auto 数值链均通过。原 31 格对象取负保留原输入，断言前移至绑定。V-03 的 List<Str> 映射为 `1,2`，过滤和查找均得 `2`，any/all 分别在首项停止，find 访问两项。带导入版本还把 List 派生的 `2` 送入 Python，并独立检查常量 `23`，两端一致。List<int> 对照走既有 HOF graft。

V-04 重放 1120 十一条 List 正负与资源近邻、1107 受检对象和实参事实、1129 实际 provider 精确值与畸形帧的零派发。准备与验证分开；已有编译警告在基线也存在。普通 Windows 调试产物，无 Linux/WSL 腿。

| 实测范围 | 结果 | 准备 | 执行 | 整命令 |
| --- | --- | --- | --- | --- |
| `auto-case run --suite language.suite.ad --case py.mixed.1133.*`，各 ID 独立 | 15/15 选中检查通过，未选中的其他语料是 NOT_RUN | 同一批独立 debug 准备 | 下表为每项总墙钟，发现与清理未单列 | 各命令求和约 41.2 s |
| `cargo nextest run --locked --offline -p ace-a2x-python -p ace-a2x-worker -p ace-abi -p ace-av` 定向，见收据 | 执行 24，全通过，过滤 2133 | 52.26 s | 5.260 s | 59.028 s，发现/清理未单列 |

| 新增或替换的用例 | 可观察行为 | debug 墙钟 |
| --- | --- | --- |
| `signed-int` | 运行期位置、命名负整数和 i32 下界 | 4.252 s |
| `explicit-extraction` | 两种取负拼写和纯 Auto 多重取负（最后增补后） | 4.255 s |
| `list-pure` / `list-mixed` | 元素类型、输出值、短路、Python 独立结果 | 4.134 / 5.054 s |
| `object-local` / `object-attribute` / `object-call` | 三种来源的绑定拒绝 | 3.365 / 3.246 / 3.597 s |
| `object-chain` / `object-keyword` | 负号嵌套与命名实参 | 3.176 / 3.977 s |
| `list-wrong-pure` / `list-wrong-mixed` | Auto 回调错型 | 3.326 / 2.865 s |
| `rejects_the_shared_negative_cases_before_python_emission` | 同源七格 A2PY 真实 worker 的诊断和零输出目录 | 2.496 s |
| 三个替换的 `py_float_args_1129` 对象矩阵 | 10/12/9 格保持原输入，断言带源位置的绑定拒绝 | 0.153 / 0.159 / 0.247 s |

定向证据 `fix5-cases/timings.json` SHA-256 `f6f843d8e872c33b68837f5e86bc14e2b1ce3f0bc9baf8e2c59acffc9ccb3aa8`，`work-native.log` SHA-256 `9fb5fe3d328af5d5d604abe24cc53ae1cf3d6d278c1f6f20e77cb1613fc6e737`。原 24 个定向测试完成后，生产差异仅为 A2PY console helper 拆分，拒绝与 AV近邻不受影响，修订后 Case 重新运行；最后仅增补显式提取的第二种拼写并定向重放，随后提交。最终固定组并集由 merge 在复审提交上执行。

## 8. 执行步骤

当前 harness 有 TODO 工具时，实施前登记下列任务 ID。首个可执行任务为 T-01，依赖计划均已归档。

- [x] T-01 复现三项互操作差额
  - owner_stage=`work`。在当前普通 AV 与 A2PY 路径重放 V-01～V-03，定位 `py.rs`、共享对象事实和闭包参数事实，记录正例与已知修复所需诊断；对应 AC-01～AC-03。
- [x] T-02 修复运行期负整数帧
  - owner_stage=`work`。沿既有 `py.rs` 帮助函数及帧验证修改，补 V-01 同源及实际派发用例，重放 `py_float_1129` 近邻；对应 AC-01、SD-01。
- [x] T-03 修复对象一元负号诊断
  - owner_stage=`work`。沿 T-01 确认的共享绑定事实处理对象及一元链，验证 V-02 和 V-04 受影响部分；对应 AC-02、SD-01/02。
- [x] T-04 恢复 Python 导入下的 Auto 闭包
  - owner_stage=`work`。修复受影响的类型判定，重放 V-03 和 1120 的高阶方法近邻；对应 AC-03、SD-01/02。
- [x] T-05 独立复审
  - owner_stage=`review`。重放 V-01～V-04 关键对照，查 ABI、源诊断、资源和共享规范；对应 AC-04。
- [x] T-06 冻结验证与归档
  - owner_stage=`merge`。核冻结并集、规范、旧债关闭依据及工作树清理；对应 AC-05。

## 9. 复审记录

2026-11-24 · `stage: new` · `PLAN-1133 r1` · `outcome: pass` · `next: work / T-01`。当前为实施前草案，T-01～T-06、AC-01～AC-05 均未执行。

2026-11-25 · `stage: goal | plan_id: PLAN-1133 | plan_revision: r1 | round: 1 | from: work | to: user | status: drafting | outcome: blocked | worktree: 未创建 | commit: 1dd0991d3201a469ec6121652b24906ab445a73d（开工检查） | next: user`。授权见 §4。开工检查发现主检出已有四处未提交的 ACE 源码改动及一份未跟踪的 1095 测试文件，尚未确定保管归属。T-01 未开始。

2026-11-25 · `stage: goal | plan_id: PLAN-1133 | plan_revision: r1 | round: 2 | from: work | to: user | status: drafting | outcome: waiting | worktree: 未创建 | commit: 1dd0991d3201a469ec6121652b24906ab445a73d（主检出） | next: user`。通过 Git 工作状态复核，§10 的四处 ACE 修改及未跟踪测试文件仍在，未收到归属或迁移指示。

2026-11-25 · `stage: goal | plan_id: PLAN-1133 | plan_revision: r1 | round: 3 | from: work | to: user | status: drafting | outcome: blocked | worktree: 未创建 | commit: 1dd0991d3201a469ec6121652b24906ab445a73d（主检出） | next: user`。连续三轮确认 §10 所列的主检出源码改动及未跟踪测试文件仍在，未收到迁移指示。解除后从 T-01 继续。

2026-11-25 · `stage: work | plan_id: PLAN-1133 | plan_revision: r1 | outcome: pass | worktree_path: D:/autostack/.wt/lang-1133/auto-lang | branch: plan-1133-dev | base_commit: 1dd0991d3 | code_commit: da08778eb0144c4b7ed1182ebf2a06c11a3620af | dependency_revisions: auto-down 456c86ac8 | task_ids: T-01..T-04 | blockers: none | next_responsible_role: review`。§7 记录定向证据和准备耗时，SD-01/SD-02 两个规范差异随提交提审。

2026-11-25 · `stage: goal | plan_id: PLAN-1133 | plan_revision: r1 | round: 4 | from: work | to: review | status: execution_done | outcome: pass | worktree: D:/autostack/.wt/lang-1133/auto-lang | commit: da08778eb0144c4b7ed1182ebf2a06c11a3620af | next: review`。

2026-11-25 · `stage: review | review_scope: final | reviewer: 同实施会话，按冻结代码及原始产物重建 | plan_id: PLAN-1133 | plan_revision: r1 | outcome: needs_fix | worktree_path: D:/autostack/.wt/lang-1133/auto-lang | branch: plan-1133-dev | reviewed_commit: da08778eb0144c4b7ed1182ebf2a06c11a3620af | base_commit: 1dd0991d3 | dependency_revisions: auto-down 456c86ac8 | findings: R-01 | next: work`。

- 独立输入经冻结 debug 工件的 AV 及 A2PY 实跑 8/8。V-01 带副作用的 `signal` 在位置和关键字各执行一次，得到 `-999` 和 `-1000`（2.410 s）。V-02 重绑定与捕获的对象均绑定拒绝，原始同字节范围，AV host dispatches=0，A2PY 无发射目录（0.878 / 0.882 s）。V-03 进口后 Bool List 映射、int List 谓词和实参值正确（1.958 s）。Case 外部墙钟约 6.75 s，发现与清理未单列；准备 AV/A2PY/provider/Case parent 为 0.82/5.37/0.60/2.11 s，provider warm 1.82 s。共用语料的 15 个已核验断言及 §7 逐项计时有效。
- SD-01/02 diff Git 哈希 `e65358fe5f2d1040b2a7f3d0734f1049d848868d`，已核规则、链接、ABI 所属和用例；仅修改两份声明的现行文档。新语料证据可由已入库 Case / conformance 重放；复审额外四输入/结果分别 SHA-256 `55f2dcaf4646e0203fdaf9ce24fca32b6752e5883ecd684950b00217c4c4abb5` / `be4dbb6236f6166fd4d787436f8754563ad566389ec7c16976007d1003d83a1f`。
- R-01（低，T-04/AC-04 的健康检查）：`a2x-worker` 在改用共享 script 入口后留下 `compile_language_source` 未使用导入，`review-tools/a2x-python-debug-build.log:307`。删导入后定向重编 worker 并核告警，其他已核事实不受影响。冻结并集仍由 merge 负责。

2026-11-25 · `stage: goal | plan_id: PLAN-1133 | plan_revision: r1 | round: 5 | from: review | to: work | status: executing | outcome: needs_fix | worktree: D:/autostack/.wt/lang-1133/auto-lang | commit: da08778eb0144c4b7ed1182ebf2a06c11a3620af | next: work`。

2026-11-25 · `stage: work | plan_id: PLAN-1133 | plan_revision: r1 | outcome: pass | branch: plan-1133-dev | code_commit: 8a81fcbb7715fedfc06f01e30776ab809563e40a | task_ids: T-04 (R-01) | next_responsible_role: review`。移除未使用导入。调试 `cargo build --locked --offline -p ace-a2x-worker --bin a2x-worker` 退出 0，编译 40.92 s，整命令 41.046 s，worker 无新增告警。本轮只有编译，无新增用例。日志 SHA-256 `2905ec15c8ada5bf3330e85d291c5e8900e25de6ca9beb53aff6549f5c4b56f9`。

2026-11-25 · `stage: goal | plan_id: PLAN-1133 | plan_revision: r1 | round: 6 | from: work | to: review | status: execution_done | outcome: pass | worktree: D:/autostack/.wt/lang-1133/auto-lang | commit: 8a81fcbb7715fedfc06f01e30776ab809563e40a | next: review`。

2026-11-25 · `stage: review | review_scope: final | reviewer: 同实施会话，从冻结提交及原始结果重建 | plan_id: PLAN-1133 | plan_revision: r1 | outcome: pass | branch: plan-1133-dev | worktree_path: D:/autostack/.wt/lang-1133/auto-lang | reviewed_commit: 8a81fcbb7715fedfc06f01e30776ab809563e40a | base_commit: 1dd0991d3 | dependency_revisions: auto-down 456c86ac8 | acceptance_results: AC-01..AC-04 pass | pending_closeout_gates: T-06/AC-05 | findings: none | next: merge`。R-01 唯一变化为导入，重新核对实际编译日志及两仓清洁状态，复用首轮冻结的 8/8 独立对照和 §7 的 Case/定向结果。本轮无新产品用例执行。AV 规范 SHA-256 `2a05b647991377b04023a889d6ef313eadf5af2b5578a99db5e82ef30b0fe989`，A2PY 规范 SHA-256 `d3471abdbadd3193162d1038d91ef3203dc62bdaa85abd84905f6007c34a74c1`。无 provider ABI/SDK 编解码变更，合并门用 §6 明列的九组。

2026-11-25 · `stage: goal | plan_id: PLAN-1133 | plan_revision: r1 | round: 7 | from: review | to: merge | status: reviewed | outcome: pass | worktree: D:/autostack/.wt/lang-1133/auto-lang | commit: 8a81fcbb7715fedfc06f01e30776ab809563e40a | next: merge`。

2026-11-25 · `stage: merge | PLAN-1133 r1 | checkpoint: prepared | delivery_candidate: 8a81fcbb7 | gate: awaiting machine availability`。规范差异和依赖身份已核。冻结组配置 SHA-256 `a560d21924cbef243572962499fb7a0eff661b1614767a469118ec3009df8a5f`。分别准备七个 nextest 组（`--prepare-only --debug-tools`）和两个 Case 视图，再用各自清单 `--run-prepared`。每阶段开工先复核进程。首轮等待见计划暂存区 `merge-occupancy.log`，已确认部分阻塞来自其他工作树的真实测试进程。

**冻结原生组**。复审提交 `8a81fcbb7715fedfc06f01e30776ab809563e40a`，依赖 `auto-down@456c86ac886f9781e56f6153ce9aa41cd59e5c8e`，源状态 `347063e0ace97ca6c2b475b75961f0282c6c9bcbcf22b4bcc78fe41d75edbd3d`，配置 SHA-256 `a560d21924cbef243572962499fb7a0eff661b1614767a469118ec3009df8a5f`。阅读全部七个 nextest 调试归档，经 `cargo t ace-source ace-semantics ace-lowering ace-abi ace-av ace-python ace-a2x --prepare-only --debug-tools` 后消费同一 `--run-prepared` 清单。准备 exit 0、整命令 412.402 s（运行器 411.080 s）；运行 exit 1、整命令 279.852 s（运行器 278.015 s）。

| 固定组 | 执行 | PASS | FAIL | 原条件排除 | 发现（s） | nextest 命令含启动和回收（s） |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| `ace-source` | 1035 | 1030 | 5 | 1 | 2.422 | 12.440 |
| `ace-semantics` | 295 | 295 | 0 | 0 | 12.230 | 16.790 |
| `ace-lowering` | 9 | 9 | 0 | 0 | 1.757 | 1.755 |
| `ace-abi` | 369 | 341 | 28 | 0 | 4.339 | 69.932 |
| `ace-av` | 1757 | 1706 | 51 | 0 | 5.215 | 42.578 |
| `ace-python` | 12 | 12 | 0 | 0 | 1.906 | 4.047 |
| `ace-a2x` | 390 | 390 | 0 | 4 | 10.126 | 91.832 |
| 合计 | 3867 | 3783 | 84 | 5 | | |

原生组无已选未执行项。五项按原 ignore 条件排除：`ace-source` 的 60 秒子进程守卫，以及 `ace-a2x` 的两条 941 inventory 与两条 1116 生成器探针。Windows 的 Linux 腿及 WSL 按用户裁定排除，归专用 Linux 环境。原生清理未独立计时。1133 worker 七格拒绝用例在调试档 3.355 s，三组保留原输入的对象矩阵分别 0.202/0.216/0.226 s，均通过。

`ace-source` 五红为 `text_record_source::{flagship_combination_compiles_and_verifies,generated_atom_carries_the_combination_surface,move_arguments_transfer_whole_roots_not_views,named_ctor_source_order_is_the_written_order,positional_ctor_and_owning_contexts_promote_literals}`，报 `verify.double-move`，与 PLAN-1124 逐名基线及 PLAN-1129 的 5/5 对照吻合。`ace-abi` 的 28 红全部属于 `source_foreign`，与 PLAN-1129 的同组范围、失败族数量和运行时身份基线相符（D-1125-05 等）。`ace-av` 的 51 红包含 PLAN-1132 冻结记录的 46 红模块计数，另 5 个是 PLAN-1124、1129 更早的具名同族红：`av_method_modes::use_after_move_of_method_arg_rejected` 及 `av_method_owned::{v03_flagship_value_thirty,v03_token_microprogram_fifty_seven,v10_method_field_borrow_return_zero_alloc,v10_second_alloc_failure_rolls_back_partially_built_output}`。这五个 TextRecord 用例走未改动的 TextRecord verifier；现象为四个 `verify.double-move` 与一个分配预期 1 实得 2。其余 AV 失败为 `stdlib_asm_972` 13、`stdlib_sys_973` 11、`bstr_1064` 5、`kv_zip_1064` 4、`resource_915` 3、`sys_d01_d06_1064` 3，另 `av_owned_first_case`、`av_owned_recipe`、`av_test_batch`、`component_event_sessions_1106`、`layout`、`probe972`、`v10_layers_972` 各 1。以上组保留 FAIL。

原生清单 `frozen-native-prep/prepared.json` SHA-256 `83987b112bdfe81b4c87fd3498f17a76a34dca037a6a3d7c3e6ae40c388b0261`，结果 `frozen-native-run/results.json` SHA-256 `8980e9105e847fe74458dd5caadc40ee6c96914dcf66e42daa4923977b158c69`。置于计划暂存区，合并清理前折叠到本节。

**冻结 Case 视图**。执行 `cargo t case-av-language-parity case-a2py-language-parity --prepare-only` 后消费同一 `--run-prepared` 清单，准备 exit 0、整命令 3.618 s（运行器 3.257 s），运行 exit 1、整命令 154.367 s（运行器 152.966 s）。两视图使用预建 debug AV/A2PY worker 和 provider。同一冻结源状态及固定组配置见原生收据。两个短路径 `tmcase-*` 运行目录的 artifact-copy 收据均记 `runtime_cleanup_complete=true`，现场也复核了原路径已不存在。运行清理计入外层测试命令，未独立计时。

| Case 视图 | 执行 | PASS | FAIL | ERROR | SKIP | 其他视图 NOT_RUN | 发现（s） | 执行（s） |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `case-av-language-parity` | 585 | 581 | 2 | 2 | 161 | 218 | 1.238 | 87.282 |
| `case-a2py-language-parity` | 32 | 32 | 0 | 0 | 0 | 932 | 1.287 | 54.771 |

AV 运行 exit 2，四项与 PLAN-1132 同名。两条 FAIL 为 `av.parity.1082.empty-array-rejects`（期望错误完成，实得正常完成）及 `av.parity.1084.boxed-nil-arithmetic-script-catch`（期望正常完成，实得 `av.trap.dyn-type`）。两条 ERROR 为 `py.slicing.1127.numpy-torch`（外部调用超窗）和 `py.float-args.1129.torch-lr-computed`（console 准备超窗），同为 `av.resource.execution-wall`。四项仍按 FAIL/ERROR 原样保留，见 D-1129-04、D-1129-12、D-1132-BASELINE-REDS。A2PY 在按 check 选择时 Case 父进程因其他视图 NOT_RUN 返回 1，固定组按实际选中检查判定为 PASS。

| 新 Case（`py.mixed.1133.*`） | AV 调试（s） | A2PY 调试（s） |
| --- | ---: | ---: |
| signed-int | 1.008 | 1.348 |
| explicit-extraction | 1.004 | 1.446 |
| list-pure | 1.395 | 1.309 |
| list-mixed | 1.317 | 1.382 |
| object-local | 1.036 | 同源 worker |
| object-attribute | 1.071 | 同源 worker |
| object-call | 1.192 | 同源 worker |
| object-chain | 1.954 | 同源 worker |
| object-keyword | 1.013 | 同源 worker |
| list-wrong-pure | 1.024 | 同源 worker |
| list-wrong-mixed | 1.060 | 同源 worker |

15 条 Case 检查均通过。表中七条 A2PY 拒绝输入由 `ace-a2x` 的真实 worker 用例执行，响应带具名源诊断且没有生成目录。

冻结阶段依次等待 1983.994 / 170.573 / 0.152 / 268.599 s，合计 2423.318 s。等待跨工作树测试和编译释放机器，含 AutoUI 116、114 及 1068；各阶段启动前复核活动进程，未与这些任务并行启动。Case 清单 `frozen-case-prep/prepared.json` SHA-256 `df36ca4306b4a47bc54112120bda54f9e6e9c6ea900cee2eb935977bc864e381`，结果 `frozen-case-run/results.json` SHA-256 `a71345cfd4b42d80f2ee1df3837bcb3d1360e6479f1a3dc2608ff7b0aa6ecdb3`，等待日志 SHA-256 `d0a44c949d409aebd67622c01b38f5c05d90bce042c41457b0de8b7d09ddeffd`。原始 runner 门为非零，冻结门以已归因存量红和实际通过的新增验收收口。

**`landed`、`canonical_verified`**。交付提交 `051dc323700367904e42debdd718366ca0eece11` 从 `46a8efd6a6238e057cb75fc38ccf45c3c203955b` 经 `git merge --ff-only plan-1133-dev` 合入 master。变基 `git range-diff` 两条全等，`da08778eb` → `614aeabf2`，`8a81fcbb7` → `051dc3237`。已运行输入和规范与冻结提交零差异，差异仅为主检出的 ROS2 设计/计划与 1133 复审簿记。两仓工作树清洁且 `wt-guard.ps1` 通过。

- `docs/specs/auto-av/python-interop.md`，SHA-256 `2a05b647991377b04023a889d6ef313eadf5af2b5578a99db5e82ef30b0fe989`。
- `docs/specs/auto-a2x/python-ecosystem-integration.md`，SHA-256 `d3471abdbadd3193162d1038d91ef3203dc62bdaa85abd84905f6007c34a74c1`。
- 同一 Spec diff Git 哈希 `e65358fe5f2d1040b2a7f3d0734f1049d848868d`。应用索引由规范源派生，未写索引或旧 ledger。

主检出的 `language.suite.ad` 用冻结 debug 工具按真实 Case 入口执行冒烟。运行时负整数位置及命名实参（AV/A2PY）、Python 局部对象拒绝（AV）、带导入 List 闭包及真实 Python 值（AV/A2PY）合计 5/5。三个整命令 4.311 / 2.864 / 4.193 s，沿用冻结工具无单独准备，等待 AutoUI 116 项目探针释放 12.475 s。发现及清理包含在上述墙钟，未单独计时。定向 Case 父进程 exit 1 由未选中的条目产生；已选中断言全为 PASS，无加载错误。
主检出冒烟收据 SHA-256 `f1a17fd059a1348c34982882f6a145b8c16c18912c366b1e35188e8184233ee2`。

**`archived`**。以 `git mv` 归档到 `docs/plans/archive/1133-av-python-mixed-program-compatibility.md`，标记 `status: archived` 和 `completion_kind: delivered`。复核 T-01～05、AC-01～04 的收据，T-06/AC-05 待下节完成清理，归档目录下的相对引用核对通过。D-1129-01、D-1129-08、D-1129-09 根据本计划验证关闭。

**`cleaned`**。归档提交 `7563c10201a2f906ad5f7cc0495cdc0b08b06084`。两树被移除前均再次通过 `wt-guard.ps1`，本地分支尖端已可由 master 到达。两个 `git worktree remove` 与 `git branch -d plan-1133-dev` 均成功。复核两个 Git 工作树登记、分支及空组目录 `D:/autostack/.wt/lang-1133` 均已移除。

路径对账确认调试产物、nextest 归档工具与 provider 缓存在实施树的 `target` 及 `experimental/ace/target`，随工作树移除。auto-lang 树删除前计 79,116 文件、31,545,368,121 字节，auto-down 树计 1,333 文件、27,162,752 字节。全部原始复现、收据与冒烟输出保存在 `D:/autostack/plan-artifacts/plan-1133`，摘要已提交，此目录通过路径、归属和 reparse 核对后整目录移除（2,350 文件，435,859,628 字节）。`C:/Users/zhaop/AppData/Local/Temp/fixed-admission-4754m8ty` 由 Case admission 创建，已用收据核定归属并删除（3 文件，792 字节，接纳记录 SHA-256 `5865aed03b0de887b6c48016dd3b3494fb44a37d19c708fdaf40bb3c3176cf43`）。`tmcase-eabffuyr` 和 `tmcase-acrirh0d` 已由运行器清理。以上路径逐一复核不存在，未发现其他可归属的输出根。留存登记将 scope 标为 `deleted-at-merge`，无具名保留。

产物检查显示主检出的 release `av-worker.exe`（2026-11-22 20:52 本地时间）与 `a2x-worker.exe`（11-24 15:42）早于本次交付。PATH 上的 `D:/autostack/auto-man/target/debug/auto.exe` 时间为 11-19 12:27。本次执行调试验证、合入及归档，未构建发行包或部署。定期批量回归收据覆盖到 1126，UTC 2026-11-23 00:03:39，收尾时约 42.74 小时，期间已归档计划没有 ID 能被 5 整除，批量门未到期。

`stage: merge | plan_id: PLAN-1133 | plan_revision: r1 | checkpoint: cleaned | outcome: pass | delivery_commit: 051dc323700367904e42debdd718366ca0eece11 | archive_commit: 7563c10201a2f906ad5f7cc0495cdc0b08b06084 | canonical: docs/specs/auto-av/python-interop.md, docs/specs/auto-a2x/python-ecosystem-integration.md | cleanup: two worktrees, merged branch, group, artifact scope and owned temporary diagnostics removed | pending_merge_gates: none | holds: none`

2026-11-25 · `stage: goal | plan_id: PLAN-1133 | plan_revision: r1 | round: 8 | from: merge | to: done | status: archived | outcome: pass | worktree: removed | commit: 051dc323700367904e42debdd718366ca0eece11 | next: done`。

## 10. 待澄清事项

T-01 核定 List 闭包误判的根因和对象诊断的现有类别。将来若需支持 Python 对象的一元协议，另行按实际消费者确定操作与异常合同。

2026-11-25 开工阻塞：`master` 上已有 `experimental/ace/aac/mir/{base_abc,lower_base,verify_base}.at` 和 `experimental/ace/tests/aac-syntax/semantic_driver.at` 的未提交修改。另有 `.wt/lang-1095/auto-lang/crates/auto-lang/test/cases/language/composition/ordinary-projects.case.ad` 未跟踪，且与已跟踪版本的 SHA-256 不同。请现有改动的负责人将这些内容移出主检出并妥善保管，或指定可接收这些内容的工作树和处理方式。

2026-11-25 开工阻塞已解除。用户授权核查并清理无用内容。PLAN-1068 §9 r19–r22 对应的诊断码及换行残留已从主检出恢复到 Git 版本，四文件 blob 与索引一致。正式 VIEW 修复已在 1068 分支提交（`339d28e8e`、`df327ca52`）。1095 未跟踪测试的差异只有标题和空白，删除该副本后复核规范路径仍为已入库 blob `8c56c9fc7ba0f55db3be77ac4bafb929ca713ba8` 并被 `language.suite.ad` 引用。计划状态仍为 drafting，恢复目标后从 T-01 开始。
