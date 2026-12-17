---
plan_id: PLAN-1370
status: executing
feature_name: M3 W4 A08a · 异步任务、捕获与取消恢复
author: [Codex]
created_at: 2026-12-17
updated_at: 2026-12-17
plan_revision: 1
supersedes_spec_components: []
new_spec_components: []
touched_goals: []
affects: [auto-av, auto-ac, auto-a2r, auto-test-case]
current_step: 0
total_steps: 7
---

# [PLAN-1370] M3 W4 A08a · 异步任务、捕获与取消恢复

## 0. 变更摘要

把已验证的普通 Future 和拥有捕获推进到泛型任务、借用边界、取消后恢复。为 1374 交一条有确定挂起点的调用链。

## 1. 目标

能区分未开始、已挂起、成功唤醒、取消、预算耗尽和宿主失败。取消旧任务后，新的合法任务可正常执行，文本资源回到基线。

## 2. 架构方案

从 `17_async/tasks-actors.case.ad` 进入普通受检编译，追到 `crates/av-core/src/av.rs` 的 `execute_sched`、`execute_scheduled`、等待表与调度统计。用真实控制台写入作为取消触发点。AC 核 PE 业务和调度清理，A2R 核已生成 Rust 的实际等待、回复与退出，分别按声明能力判断。

## 3. 技术栈

Rust、Auto、AV 调度追踪、Windows x64 原生 PE、rustc。 采用本仓锁定的工具链与 [固定测试组](../../scripts/test-groups.toml)。复用已注册测试和真实产物，新增夹具在 §5 标为拟增。

## 4. 需求分析与背景调查

依据 [Design 78 §10](../design/78-v06-aace-and-product-architecture.md#m3-wave4)、[A08a 主排期](../design/strategy/v06-m3-wave45.md#a08a)、[规范总览](../specs/overview.md)及[AV 语言合同](../specs/auto-av/language-parity.md)、[原生调度](../specs/auto-ac/native-async-scheduler.md)、[1361](archive/1361-m3-a2r-owned-async-captures.md)。规划基面 `bd3845a36f`，实测另记采用提交。

`crates/auto-lang/test/cases/language/17_async/tasks-actors.case.ad` 有 43 例。静态启用 AV 43、直接 AC 24（另 19 跳过）、A2R 41。`typed-handle-return` 与 `legacy.cookbook.asynchronous.002_timeout` 的 A2R 未声明单列。后者在 [1226 T-02](archive/1226-ace-av-and-fixed-gate-closure.md) 的 AV 单例已通过，D-1145-06 仍标 OPEN。

**前置与分工**　可先开工。1361、1363、1364 已交付。主写 17_async、`crates/av/tests/cases/plan1090_tasks_actors.rs` 与调度路径。若需改 av.rs 先交调度提交再让 1372 接写，外部端口留给 1374。 按[共享文件顺序](../design/strategy/v06-m3-wave45.md#writers)办理。用户已授权本轮设计与立项，分派实施后仅在 auto-lang 本案范围工作。其他仓只读核对，需改动时交责任仓。

## 5. 详细设计

### 5.1 先取得两条能区分执行次序的轨迹

- 在 `plan1090_tasks_actors.rs` 读 `checked_case` 与 `wait_resumes_only_after_another_ready_chain_runs`。原例 `av.parity.1090.wait-chain-interleave` 的 stdout 逐行是 before、other、after、42，末尾有 LF，stderr 为空。返回 42，挂起与唤醒各 1。只看最后的 42 无法排除同步执行。
- 对同一 `av.parity.1090.owned-capture` 分别传 `ConsoleCapture` 和 `CancelAfterOutput`。两者均见一次 `stays owned` 加 LF。成功态挂起/唤醒 1/1，取消态为 1/0 且得到 `ExecOutcome::Cancelled`。两者 `text_allocations > 0` 且 `live_text_after_cleanup == 0`。取消必须发生在任务已开始后。
- 拟增 `plan1370_cancel_then_recover`。复用受检模块，先正常 A，再用独立取消标志跑 B，最后清空观察缓冲、为 C 建未取消标志。比较 A/C 的输出和资源基线。此测试只证明同模块复用。若声称同调度会话隔离，另在存续会话中做任务 ID A/B 与迟到唤醒的对照。

### 5.2 从已有组合派生新例

取 `av.parity.1364.multi-param-bounds-compose` 的合法调用和缺约束近邻。先让普通函数返回 42，再在已有 `~{ ... }` 任务体内调用，消费一次 `.wait`。改一个参与运算的输入得到可手算的不同结果，按实参求值次数和实例身份比较。若直接泛型异步声明不受支持，保留具体诊断，先验异步体调用泛型函数，分开记录能力。

配对 `av.parity.1363.closure-borrow-sync` 与 `closure-borrow-escape-rejects`。拟增加同步消费后才挂起的合法近邻和携带非法逃逸引用的拒绝近邻。先核真实受检诊断与持有者，不擅自假定所有跨等待引用都非法。沿 `crates/a2x-worker/tests/cases/plan1361_owned_async_capture.rs` V03～05 复查真实等待、二次消费、分离与退出，禁止仅比较生成字符串。

### 5.3 失败定位

若缺 other，先查等待登记与 ready 队列。取消后仍唤醒，查旧等待者与取消检查顺序。计数归零但没有分配，检查夹具是否真的捕获文本。超预算和控制台失败沿原测试核终态，不能进入业务 catch。直接 AC 复用 `crates/native/tests/sched_m2_1067.rs` 的重复回复和 drain 测试。

**合入交接**　向 1374 交可重现的挂起点、取消触发者和计数。向 1375 交 43 例的变化及 D-1145-06 单例实证。 同步[总表](../design/strategy/v06-m3-delivery-roadmap.md#wave-4)与[本案排期](../design/strategy/v06-m3-wave45.md#a08a)的状态、提交和归档链接。

### 规范增量

下表为拟沉淀项。独立复审核实后按实填前置元数据。若仅补证据而无合同变化，记录对应原因，不扩展后端承诺。

| delta_id | add/modify/retire | target | before/after | rationale | acceptance IDs |
|---|---|---|---|---|---|
| SD-01 | modify | `docs/specs/auto-av/language-parity.md` | 从单例调度到捕获、取消、重试的观察顺序 | 辨别过早返回 | AC-01、AC-02 |
| SD-02 | modify | `docs/specs/auto-test-case/language-feature-matrix.md` | 更新 LFM-14 适用性与 timeout 实测 | 防止把未声明算通过 | AC-03 |

## 6. 测试设计

**全部待执行。** V-01～05 由 work 执行，review 独立复核，merge 核冻结输入与适用并集。§5 的完整路径及精确值是相应检查的一部分。

| ID | 输入与实际入口 | 应观察的结果和反控 | 验收 |
|---|---|---|---|
| V-01 | 1090.wait-chain-interleave 与 owned-capture 正常执行 | 核 §5.1 双流、顺序和非零分配，缺 other 即失败 | AC-01 |
| V-02 | CancelAfterOutput 与 A/B/C 重试 | B 取消无唤醒，C 新标志成功，无 B 输出串入 | AC-01 |
| V-03 | 泛型调用换值、缺约束和借用逃逸 | 合法值随输入变，非法在受检层拒绝且任务体无副作用 | AC-02 |
| V-04 | budget_exhaustion_after_a_park_keeps_its_own_outcome 及控制台失败、重复回复 | 预算、宿主错误各保留原类别，重复回复不能复活已消费 Future | AC-02 |
| V-05 | timeout 原作者与 1361 V03～05 | AV 核 Result: 89 加原始换行及 unit 通道。A2R 缺声明分列，捕获真实编译执行 | AC-03 |

### 操作顺序

在本案专树按[执行指南](../guides/m3-wave45-execution.md)第 1 节设置 `$plan = 1370` 和独立新轮次 `$P`。先在同一 PowerShell 会话载入[单例函数](../guides/m3-wave45-execution.md#probe)。

```powershell
cargo t ace-av --prepare-only
if ($LASTEXITCODE) { throw 'prepare focused group' }
cargo t ace-av --test-name wait_resumes_only_after_another_ready_chain_runs --out "$P/focus-1"
if ($LASTEXITCODE) { throw 'inspect focus-1' }
cargo t ace-av --test-name cancellation_while_awaiting_clears_the_owned_capture --out "$P/focus-2"
if ($LASTEXITCODE) { throw 'inspect focus-2' }
$groups = @('case-av-language-parity','case-ac-language-parity','case-a2r-language-parity')
cargo t @groups --prepare-only --out "$P/prepare"
if ($LASTEXITCODE) { throw 'inspect preparation' }
Invoke-M3LanguageProbe 'legacy.cookbook.asynchronous.002_timeout' av
```

完整职责组 `ace-av`，涉及原生调度或生成器消费时补 `ace-native` 和 `ace-a2x`。另以各自默认准备缓存定向查 `scheduler_duplicate_reply_never_resurrects_the_future` 与 `plan1361_v03_bounded_sync_point_real_wait_and_ready_first`。保留 `case-ace-m2-scheduler-968` 的相关集成验证，独立准备。

按[指南 §3](../guides/m3-wave45-execution.md#gates)执行同一 `$groups` 的 `--run-prepared`。改过输入或切换提交必须使用新的准备轮次。定向命中、完整组、首次失败、重放、未执行与排除分开核算。Windows 不执行 Linux 或 WSL 腿。

## 7. 验收标准

| ID | owner_stage | 通过条件 |
|---|---|---|
| AC-01 | work | V-01、02 具名轨迹、资源与恢复同时成立。 |
| AC-02 | work | V-03、04 各有会让错误实现暴露的近邻，保留预算和宿主分类。 |
| AC-03 | work | V-05、三端差集及债务逐行可追溯。 |
| AC-04 | review | 独立核 B 在挂起后取消，查伪同步、无条件克隆与重复消费。 |
| AC-05 | merge | 冻结组与原样本实跑，1374 可据交付重建同样的挂起点。 |

## 8. 执行步骤

预定 `plan-1370-dev`，按仓内分组布局使用 `D:/autostack/.wt/lang-1370/auto-lang` 或宿主已关联的本案专树，已有树不重复创建。主检出更新本文件。登记 `D:/autostack/plan-artifacts/plan-1370/`，任务系统如有则沿用下列 ID。

- [ ] T-01 · work · 从 1090 两个原例取得 V-01 轨迹与三端适用表（AC-01）。
- [ ] T-02 · work · 接 T-01，在 plan1090_tasks_actors.rs 完成 A/B/C 与资源断言，必要时修调度，交 1374（V-02，AC-01）。
- [ ] T-03 · work · 接 T-01，构造泛型与借用两对近邻，补 17_async 与真实产物验证（V-03，AC-02）。
- [ ] T-04 · work · 接 T-02，复验预算、控制台失败、重复回复及 1361 负控（V-04、05，AC-02）。
- [ ] T-05 · work · 接 T-03、04，核 timeout 与三端差集、受影响组及 1375 交接（V-05，AC-03）。
- [ ] T-06 · review · 接 T-01～05。独立核原始输入、实际路径、反例与每项 AC，按 §7 的 AC-04 专查易误判处。记录遗漏、未解项、格式和告警、SD 范围及复审提交。有缺口退回对应任务。
- [ ] T-07 · merge · 接 T-06。按 AC-05 验冻结并集与交接，核主线采用身份、规范、归档和链接，按 AGENTS 处理材料、登记、守卫扫描与专树。按批量台账核是否到期，单实例错开其他 Agent。本案为十号交付点，核 W3 里程碑覆盖范围，不能用本案定向组替代批次。

## 9. 复审记录

2026-12-17 · stage: new · PLAN-1370 r1 · outcome: pass · next: work（T-01 原例可直接复现）。仅完成规划核查，未建实施树，V 项、独立复审和合并均未执行。执行时按 [§4 交接格式](../guides/m3-wave45-execution.md)记录各轮实测、首败和未验项。

2026-12-17 · stage: work（in progress） · PLAN-1370 r1 · worktree `D:/autostack/.wt/lang-1370/auto-lang` · branch `plan-1370-dev` · 基面 `f47feff871` · `HEAD=a77fc1ec61`（代码/测试 `d73ff06add`，文档 `a77fc1ec61`，均仅 test/docs，无产品代码改动）。唯一 scratch `D:/autostack/plan-artifacts/plan-1370/auto-lang/before-01`（已登记 active）。

已实施：`crates/av/tests/cases/plan1090_tasks_actors.rs` 增 `plan1370_cancel_then_recover`（A 正常/B 启动输出后取消并清空/C 新标志恢复，A/C 分配与 stdout 基线同、live=0）、`plan1370_generic_async_body_observes_changed_values_and_instances`（实例化后异步体调用双约束泛型，`42\n40\n2\n45\n`，实参各一次，parked/woken=1/1）、`plan1370_generic_async_limits_are_named_before_execution`（缺约束 `source.instances-bound`；直接泛型异步声明 `source.closure-capture-unsupported`）与 `plan1370_sync_borrow_before_wait_recovers_and_async_capture_rejects`（同步消费借用闭包合法；异步捕获触发 `verify.closure-borrow-escape` + `verify.closure-borrow-synchronous`）。`crates/auto-lang/test/cases/language/17_async/tasks-actors.case.ad` 43→47 例（440/450/460/470 四例）。SD-01 [language-parity.md](../specs/auto-av/language-parity.md)、SD-02 [language-feature-matrix.md](../specs/auto-test-case/language-feature-matrix.md) 与 [KNOWN-DEBT](KNOWN-DEBT-AND-RISKS.md) 的 `D-1145-06`/`D-1148-01` CLOSED 记录已在 docs commit。

已得证据（详细原报告均在上述 scratch）：T-01 基线 V-01 `wait_resumes_only_after_another_ready_chain_runs` PASS（1 executed，case `0.063s`；before/other/after/42，parked/woken 1/1）；原 `cancellation_while_awaiting_clears_the_owned_capture` PASS（`0.053s`，Cancelled、1/0、alloc>0、live=0）。原 43 例适用表 AV 43 / AC 24+19SKIP / A2R 41+2未声明；加 4 例后 `identity-inventory-final.json`：AV 47 RUN / AC 26 RUN+21 SKIP / A2R 45 RUN+2 未声明（`typed-handle-return`、`timeout`）/ A2PY 43 RUN（新增四例未声明 A2PY腿）。T-02/T-03 工作树聚焦 `plan1370_` 4 测试全 PASS（case 0.095/0.074/0.076/0.077s；driver 19.307s，exec 8.67s；prep 18.633s）。T-04 定向 `budget_exhaustion_after_a_park_keeps_its_own_outcome` PASS（1，0.054s，driver 13.103s）、`console_failure_while_awaiting_remains_a_host_failure` PASS（1，0.053s，driver 14.468s）；`ace-native` duplicate 与 `ace-a2x` 1361 V03–V05 及 `case-ace-m2-scheduler-968` 待跑。

三端 `case-av-language-parity case-ac-language-parity case-a2r-language-parity` 在最终代码内容上 PASS：AV `752 PASS / 348 SKIP / 0 FAIL`、AC `635 PASS / 348 SKIP / 0 FAIL`、A2R `669 PASS / 348 SKIP / 0 FAIL`（prepare `14.176s`；driver `406.548s`；三调用各 `155.958/139.140/107.648s`）。新 1370 用例在 AV 全 PASS；AC 440/460 按 D-1144-01 具名 SKIP，450/470 RUN PASS；A2R 440/450/460/470 RUN PASS（460 仍 `backend/a2x.unsupported-op`，470 `verify/verify.closure-borrow-escape`）。逾期/首败保留：`ace-av` 全组在并发 lang-1371/1373 构建负载下 `2607 run: 2602 PASS / 5 FAIL / 35 skipped`（driver 391.498s），5 失败均为功能 PASS 后超 10s 自测墙钟：`sync_cancel_1230_v01` 18.867s、v02 20.615s、`storage_io_1220_v02` 30.209s、v01 31.856s、`stdlib_matrix_audit_1235_v01` 44.059s；待安静窗口隔离重放并保留首败。T-05 timeout、`ace-native`、`ace-a2x`、`case-ace-m2-scheduler-968`、独立复审与合并待办。

## 10. 待澄清事项

现有等待与取消可直接验证。若需新泛型异步语法、扩大直接 AC 调度或改变借用规则，先交语言负责人确认边界，继续完成既有可表达组合。
