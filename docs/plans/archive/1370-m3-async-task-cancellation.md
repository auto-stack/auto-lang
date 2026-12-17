---
plan_id: PLAN-1370
status: archived
feature_name: M3 W4 A08a · 异步任务、捕获与取消恢复
author: [Codex]
created_at: 2026-12-17
updated_at: 2026-12-18
plan_revision: 1
supersedes_spec_components: []
new_spec_components:
  - SD-01@docs/specs/auto-av/language-parity.md
  - SD-02@docs/specs/auto-test-case/language-feature-matrix.md
touched_goals:
  - M3-W4-A08a
  - D-1145-06
  - D-1148-01
affects: [auto-av, auto-ac, auto-a2r, auto-test-case]
current_step: 7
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

Rust、Auto、AV 调度追踪、Windows x64 原生 PE、rustc。 采用本仓锁定的工具链与 [固定测试组](../../../scripts/test-groups.toml)。复用已注册测试和真实产物，新增夹具在 §5 标为拟增。

## 4. 需求分析与背景调查

依据 [Design 78 §10](../../design/78-v06-aace-and-product-architecture.md#m3-wave4)、[A08a 主排期](../../design/strategy/v06-m3-wave45.md#a08a)、[规范总览](../../specs/overview.md)及[AV 语言合同](../../specs/auto-av/language-parity.md)、[原生调度](../../specs/auto-ac/native-async-scheduler.md)、[1361](1361-m3-a2r-owned-async-captures.md)。规划基面 `bd3845a36f`，实测另记采用提交。

`crates/auto-lang/test/cases/language/17_async/tasks-actors.case.ad` 有 43 例。静态启用 AV 43、直接 AC 24（另 19 跳过）、A2R 41。`typed-handle-return` 与 `legacy.cookbook.asynchronous.002_timeout` 的 A2R 未声明单列。后者在 [1226 T-02](1226-ace-av-and-fixed-gate-closure.md) 的 AV 单例已通过，D-1145-06 仍标 OPEN。

**前置与分工**　可先开工。1361、1363、1364 已交付。主写 17_async、`crates/av/tests/cases/plan1090_tasks_actors.rs` 与调度路径。若需改 av.rs 先交调度提交再让 1372 接写，外部端口留给 1374。 按[共享文件顺序](../../design/strategy/v06-m3-wave45.md#writers)办理。用户已授权本轮设计与立项，分派实施后仅在 auto-lang 本案范围工作。其他仓只读核对，需改动时交责任仓。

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

**合入交接**　向 1374 交可重现的挂起点、取消触发者和计数。向 1375 交 43 例的变化及 D-1145-06 单例实证。 同步[总表](../../design/strategy/v06-m3-delivery-roadmap.md#wave-4)与[本案排期](../../design/strategy/v06-m3-wave45.md#a08a)的状态、提交和归档链接。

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

在本案专树按[执行指南](../../guides/m3-wave45-execution.md)第 1 节设置 `$plan = 1370` 和独立新轮次 `$P`。先在同一 PowerShell 会话载入[单例函数](../../guides/m3-wave45-execution.md#probe)。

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

按[指南 §3](../../guides/m3-wave45-execution.md#gates)执行同一 `$groups` 的 `--run-prepared`。改过输入或切换提交必须使用新的准备轮次。定向命中、完整组、首次失败、重放、未执行与排除分开核算。Windows 不执行 Linux 或 WSL 腿。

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

- [x] T-01 · work · 从 1090 两个原例取得 V-01 轨迹与三端适用表（AC-01）。[✅ 2026-12-17：`wait_resumes_only_after_another_ready_chain_runs` PASS（before/other/after/42，parked/woken 1/1，case 0.063s）；原 `cancellation_while_awaiting_clears_the_owned_capture` PASS（Cancelled、1/0、alloc>0、live=0，0.053s）；原 43 例台账 AV43 / AC24+19S / A2R41+2未声明，新 47 例见 T-05。]
- [x] T-02 · work · 接 T-01，在 plan1090_tasks_actors.rs 完成 A/B/C 与资源断言，必要时修调度，交 1374（V-02，AC-01）。[✅ 2026-12-17：`plan1370_cancel_then_recover` PASS（0.095s）：B 在任务输出后独立置位取消，Cancelled、parked/woken 1/0、alloc>0/live0；清缓冲后 C 用新未取消标志成功，stdout 与文本分配回到 A 基线，A/B 标志互不改写，无产品代码改动；仅证明同模块跨执行复用，不声称同调度会话隔离。1374 交接：触发点=owned-capture 的 stdout 写入，计数 parked/woken=1/0 canc、1/1 正常，清理 live=0。]
- [x] T-03 · work · 接 T-01，构造泛型与借用两对近邻，补 17_async 与真实产物验证（V-03，AC-02）。[✅ 2026-12-17：`plan1370_generic_async_body_observes_changed_values_and_instances`（AV `42\n40\n2\n43\n`，实参各一次，parked/woken 1/1，0.077s）、`plan1370_generic_async_limits_are_named_before_execution`（缺第二约束 `source.instances-bound`；直接泛型异步声明 `source.closure-capture-unsupported`，0.068s）、`plan1370_sync_borrow_before_wait_recovers_and_async_capture_rejects`（合法同步借用 42、live0；跨异步捕获 `verify.closure-borrow-escape`+`verify.closure-borrow-synchronous`，0.065s）；17_async 增 440–470 四例，AV/A2R 全 PASS，direct AC 两未来例 D-1144-01 SKIP、其余 PASS，全部真实三端复核 PASS。]
- [x] T-04 · work · 接 T-02，复验预算、控制台失败、重复回复及 1361 负控（V-04、05，AC-02）。[✅ 2026-12-17：`budget_exhaustion_after_a_park_keeps_its_own_outcome` PASS 0.054s、`console_failure_while_awaiting_remains_a_host_failure` PASS 0.053s；`ace-native::scheduler_duplicate_reply_never_resurrects_the_future` PASS 0.577s；`ace-a2x` plan1361 V01–V05 全 PASS（v03 2.410s、v04 2.282s、v05 6.150s，v01 0.872s、v02 1.585s）；`case-ace-m2-scheduler-968` 直接运行 11/11 PASS。]
- [x] T-05 · work · 接 T-03、04，核 timeout 与三端差集、受影响组及 1375 交接（V-05，AC-03）。[✅ 2026-12-17：AV timeout `PASS`（初轮 1420ms；修复后 781ms），`stdout_b64=UmVzdWx0OiA4OQo=`（`Result: 89\n`）、channel unit；A2R 仍不声明该行并单列。47 例台账 AV47 / AC26+21S / A2R45（2 未声明）/ A2PY43；三端 parity 冻结组 AV 752 / AC 635 / A2R 669 全 PASS（348 SKIP，0 FAIL）。`ace-av` 全组 2607 run：2602 PASS / 5 FAIL / 35 skipped，5 项均功能 PASS 后并发负载超 10s 墙钟，五项隔离重放全 PASS（0.380–0.955s）；`ace-a2x`、`ace-native` 定向 PASS；完整首败、重放与仍待合并的最终组见 §9 与 1375 交接。`D-1145-06`/`D-1148-01` 已按冻结 AV 全绿关闭。]
- [x] T-06 · review · 接 T-01～05。独立核原始输入、实际路径、反例与每项 AC，按 §7 的 AC-04 专查易误判处。记录遗漏、未解项、格式和告警、SD 范围及复审提交。有缺口退回对应任务。 [✅ 2026-12-18：独立 `review-1370` 三轮复审（首轮 F-01 Medium→修强实例分派 oracle；二轮 Low F-05/F-06→查漏矩阵头部与 prepared 时点；终版 PASS，无残留 finding）。reviewed_commit `b342c21b193849132e9d79d0463d479186874bd3`，正式复审文档 [docs/reviews/plan-1370.md](../../reviews/plan-1370.md)（docs-only 提交 `370b3a8e7d`，reviewed_commit 保持 b342）。AC-01..AC-04 + SD/debt 通过；AC-05 留 T-07，不得以 work-stage 证据代替最终冻结门。]
- [x] T-07 · merge · 接 T-06。按 AC-05 验冻结并集与交接，核主线采用身份、规范、归档和链接，按 AGENTS 处理材料、登记、守卫扫描与专树。按批量台账核是否到期，单实例错开其他 Agent。本案为十号交付点，核 W3 里程碑覆盖范围，不能用本案定向组替代批次。 [✅ 2026-12-18：分支 5 个 reviewed/修复提交以 merge commit `a335a06856b79decaeb146e098bb04808e672ecf` 落 master；fast-forward 后的 clean 树在 f9486 默认分支快照上跑最终受影响并集（六组：ace-av 2610 / ace-native 540 / ace-a2x 713 / AV parity 752 / AC 635 / A2R 669）**5919 executed 全 PASS**；随后到期 `cargo t all` 完成（34/35 invocation PASS，唯一 FAIL=PLAN-1368 的 S-07 pin 过期 5 例，已记 D-BATCH-03-S07-STDLIB-PIN 与 `.last-batch-regression.json` new_reds，不冒充全绿）。W3/W4 路线表 A08a 与 wave45 已改归档链接和交付事实；本 Plan 归档 `docs/plans/archive/1370-m3-async-task-cancellation.md`，所有本地链接改深度。guard 两树 clean 后移除；分支 `plan-1370-dev`、空组目录与 scratch（30,276 文件 / 17,382 目录 / 4,952,667,159 字节）全删，`.retention/policy.json` 标 deleted-at-merge/no holds。未跑 Linux/WSL、ACE 正式压力档，不声称覆盖。]

## 9. 复审记录

2026-12-17 · stage: new · PLAN-1370 r1 · outcome: pass · next: work（T-01 原例可直接复现）。仅完成规划核查，未建实施树，V 项、独立复审和合并均未执行。执行时按 [§4 交接格式](../../guides/m3-wave45-execution.md)记录各轮实测、首败和未验项。

2026-12-17 · stage: work（in progress） · PLAN-1370 r1 · worktree `D:/autostack/.wt/lang-1370/auto-lang` · branch `plan-1370-dev` · 基面 `f47feff871` · `HEAD=a77fc1ec61`（代码/测试 `d73ff06add`，文档 `a77fc1ec61`，均仅 test/docs，无产品代码改动）。唯一 scratch `D:/autostack/plan-artifacts/plan-1370/auto-lang/before-01`（已登记 active）。

> 历史初稿提示：以下 2026-12-17 初轮记录中的 generic 期望 `45` 是修复前旧 oracle；经独立复审 F-01，最终已由 2026-12-18 修复记录改为 `43`（并提交 `0bbc7e41de`）。旧 parity 收据只作过程证据，不作最终冻结门。

已实施：`crates/av/tests/cases/plan1090_tasks_actors.rs` 增 `plan1370_cancel_then_recover`（A 正常/B 启动输出后取消并清空/C 新标志恢复，A/C 分配与 stdout 基线同、live=0）、`plan1370_generic_async_body_observes_changed_values_and_instances`（实例化后异步体调用双约束泛型，`42\n40\n2\n45\n`，实参各一次，parked/woken=1/1）、`plan1370_generic_async_limits_are_named_before_execution`（缺约束 `source.instances-bound`；直接泛型异步声明 `source.closure-capture-unsupported`）与 `plan1370_sync_borrow_before_wait_recovers_and_async_capture_rejects`（同步消费借用闭包合法；异步捕获触发 `verify.closure-borrow-escape` + `verify.closure-borrow-synchronous`）。`crates/auto-lang/test/cases/language/17_async/tasks-actors.case.ad` 43→47 例（440/450/460/470 四例）。SD-01 [language-parity.md](../../specs/auto-av/language-parity.md)、SD-02 [language-feature-matrix.md](../../specs/auto-test-case/language-feature-matrix.md) 与 [KNOWN-DEBT](../KNOWN-DEBT-AND-RISKS.md) 的 `D-1145-06`/`D-1148-01` CLOSED 记录已在 docs commit。

已得证据（详细原报告均在上述 scratch）：T-01 基线 V-01 `wait_resumes_only_after_another_ready_chain_runs` PASS（1 executed，case `0.063s`；before/other/after/42，parked/woken 1/1）；原 `cancellation_while_awaiting_clears_the_owned_capture` PASS（`0.053s`，Cancelled、1/0、alloc>0、live=0）。原 43 例适用表 AV 43 / AC 24+19SKIP / A2R 41+2未声明；加 4 例后 `identity-inventory-final.json`：AV 47 RUN / AC 26 RUN+21 SKIP / A2R 45 RUN+2 未声明（`typed-handle-return`、`timeout`）/ A2PY 43 RUN（新增四例未声明 A2PY腿）。T-02/T-03 工作树聚焦 `plan1370_` 4 测试全 PASS（case 0.095/0.074/0.076/0.077s；driver 19.307s，exec 8.67s；prep 18.633s）。T-04 定向 `budget_exhaustion_after_a_park_keeps_its_own_outcome` PASS（1，0.054s，driver 13.103s）、`console_failure_while_awaiting_remains_a_host_failure` PASS（1，0.053s，driver 14.468s）；`ace-native` duplicate 与 `ace-a2x` 1361 V03–V05 及 `case-ace-m2-scheduler-968` 待跑。

三端 `case-av-language-parity case-ac-language-parity case-a2r-language-parity` 在最终代码内容上 PASS：AV `752 PASS / 348 SKIP / 0 FAIL`、AC `635 PASS / 348 SKIP / 0 FAIL`、A2R `669 PASS / 348 SKIP / 0 FAIL`（prepare `14.176s`；driver `406.548s`；三调用各 `155.958/139.140/107.648s`）。新 1370 用例在 AV 全 PASS；AC 440/460 按 D-1144-01 具名 SKIP，450/470 RUN PASS；A2R 440/450/460/470 RUN PASS（460 仍 `backend/a2x.unsupported-op`，470 `verify/verify.closure-borrow-escape`）。逾期/首败保留：`ace-av` 全组在并发 lang-1371/1373 构建负载下 `2607 run: 2602 PASS / 5 FAIL / 35 skipped`（driver 391.498s），5 失败均为功能 PASS 后超 10s 自测墙钟：`sync_cancel_1230_v01` 18.867s、v02 20.615s、`storage_io_1220_v02` 30.209s、v01 31.856s、`stdlib_matrix_audit_1235_v01` 44.059s；待安静窗口隔离重放并保留首败。T-05 timeout、`ace-native`、`ace-a2x`、`case-ace-m2-scheduler-968`、独立复审与合并待办。

2026-12-17 · stage: work · PLAN-1370 r1 · outcome: work-owned AC-01..AC-03 pass · next: review（T-06）· worktree `D:/autostack/.wt/lang-1370/auto-lang` / branch `plan-1370-dev` / base `f47feff871` / HEAD `a77fc1ec61`（实现测试 `d73ff06add`；无产品代码改动；auto-down sibling read-only `48cd962`）· tasks T-01..T-05 marked。提交相对基面仅 5 文件：`plan1090_tasks_actors.rs` +328/-2（4 新测）、`17_async/tasks-actors.case.ad` +224（43→47 例）、两 SD 规范与 KNOWN-DEBT。`rustfmt --check` 0；`git -c core.whitespace=cr-at-eol diff --check` 0；新增测试无调试残留、无 `#ignore` 放宽；SD-01 [language-parity](../../specs/auto-av/language-parity.md) 新增 PLAN-1370 段，SD-02 [language-feature-matrix](../../specs/auto-test-case/language-feature-matrix.md) LFM-14 更新为 AV 47 / AC 26+21S / A2R 45（2 未声明；A2PY 43），债务行与 `D-1145-06`/`D-1148-01` 关闭。

**本轮实测**（prep/total 分开；执行 meter 未单列 discovery/cleanup 时以 driver wall 为准；证据根 `D:/autostack/plan-artifacts/plan-1370/auto-lang/before-01`）：① 基线 V-01/V-02 聚焦：`wait_resumes_only_after_another_ready_chain_runs` 1/1 PASS（case 0.063s）、原 `cancellation_while_awaiting_clears_the_owned_capture` 1/1 PASS（0.053s）；首轮冷 prep `ace-av` 925.977s，driver 14.083/14.302s。② 新 `plan1370_` 4 测 PASS 4/4（generic-body 0.074s、borrow-boundary 0.076s、generic-limits 0.077s、cancel-recover 0.095s）；prep 18.633s，driver 19.307s，exec 8.670s。③ V-04 定向：budget 1/1 PASS 0.054s（driver 13.103s）、console 1/1 PASS 0.053s（14.468s）；`ace-native` duplicate-reply 1/1 PASS 0.577s（prep 25.211s，driver 34.324s）；`ace-a2x` plan1361 V01–V05 5/5 PASS（0.872/1.585/2.410/2.282/6.150s；prep 50.184s，driver 44.643s）。④ `case-ace-m2-scheduler-968` standalone `auto-case run` 绑定 prepared `case-parent`：**11/11 PASS**，wall 1.455s（`sched968-direct`）；固定 `--run-prepared` 子集报 `PREPARATION_REQUIRED: missing or ambiguous case-parent`（该 suite-group 无 target/tools，driver 未绑定，未手改 manifest/脚本；完整三端+集成尝试见下）。⑤ 三端 parity 全组（工作树代码内容同 `d73ff06add`，提交前）PASS：AV **752 PASS** / 348 SKIP、AC **635 PASS** / 348 SKIP、A2R **669 PASS** / 348 SKIP，每行 0 FAIL/0 ERROR（3100 checks，prepare 14.176s，driver 406.548s，exec meter 144.260/119.177/86.031s；新 1370 案例 AV 1.075/0.989/0.928/0.936s、A2R 0.947/0.035/0.031/0.046s、AC 450/470 0.221/0.225s）。⑥ `ace-av` 全组（提交后）：**首败** FAIL，2607 run / 2602 PASS / 5 FAIL / 35 skipped / 1 excluded，driver 391.498s；5 项均先打印功能 PASS 再因并发负载超 10s 自测墙钟（sync_cancel_v01 18.867s、v02 20.615s、storage_io_v02 30.209s、v01 31.856s、stdlib_matrix_v01 44.059s；同时有 lang-1371/1373 构建）。安静窗口逐项隔离重放全部 PASS：0.380/0.460/0.576/0.440/0.955s（driver 13.3–13.7s 各自）；未重跑整组。⑦ timeout 原例：AV `PASS 1420ms`，`stdout_b64=UmVzdWx0OiA4OQo=`（`Result: 89\n`）、channel unit、outcome success；A2R 仍缺声明不计入，A2R 45=47-2 undeclared。新例 `D-1144-01` AC SKIP 两行及 A2R `a2x.unsupported-op`/`verify.closure-borrow-escape` 均按声明能力，不冒充三端成功。

**合并交接与剩余门（T-06/T-07）**：本工作记录的冻结并集在并入 master 后还需由 merge 在最终提交上重跑，至少 `case-av-language-parity case-ac-language-parity case-a2r-language-parity`（并集含 4 个新 1370 案例、`D-1145-06` 原例与 `D-1148-01` 同例）以及 `ace-av`/`ace-native`/`ace-a2x` 的受影响定向+已留首败重放；`case-ace-m2-scheduler-968` 已以直接 suite 11/11 取证，固定包装缺 case-parent 绑定为既有 driver 限制，不在本案改脚本。给 1374：挂起点=owned-capture 的 stdout 写入后取消，parked/woken=1/0、Cancelled、live=0；正常挂起/唤醒=1/1、Result 42；重试 C 文本与 A 等基线。给 1375：tasks-actors 47 例（AV47/AC26+21S/A2R45=2未声明/A2PY43），新增 4 例及 D-1145-06/D-1148-01 AV timeout 单例+全组复绿实证；`23_actor` 等仍属后续。批量台账待 T-07 在主线单实例核到十号门（1370）后跑全量并记录，不能用定向组替代。

2026-12-18 · stage: work repair（独立复审 F-01..F-04 修复后复验） · PLAN-1370 r1 · outcome: pass · worktree `D:/autostack/.wt/lang-1370/auto-lang` · HEAD `60b07e779e`（新增 `0bbc7e41de` test oracle + `60b07e779e` docs；无产品代码改动）。独立 `review-1370` 首轮给 AC-01/04 PASS、AC-02 needs_fix、AC-03 PASS/F-02：原 generic 断言只证明不误用第二类型，不能排除两方法都取 T 的 witness（错误分派仍可能得 42/45）。修复在 `plan1090_tasks_actors.rs` 与 case 440 同源：`Alpha.second` 返回 0、`Beta.second` 返回 `.n`，正确直接得 42、异步换实例得 43；取错任一槽会变为 40/45 等而被抓。同步更新 Rust/AV/A2R oracle 与 SD 文案（42/40/2/43）；SD-02 更正 line15 752 RUN、line113 17_async 21 SKIP 与 52 条非 Python SKIP；SD/debt 的“最终冻结”改为 work-stage（最终冻结证据仍归 merge），KNOWN-DEBT 旧 PLAN-1364 行恢复原有 bare-LF EOL，删除未登记 backup 使唯一 scratch 仅 `before-01/`。
**修复后重跑**：`plan1370_` focused 4/4 PASS（cancel 0.057s、borrow 0.065s、limits 0.068s、generic-body 0.077s；prep 50.106s、driver 23.482s、exec 7.412s；**提交前工作树内容同 `0bbc7e41de`**，prepared source_state=`e3ed9a090d039850da8b4dbe889ea0c7d33eda8a957bb24e269caffa907fdea1`（`a77fc1ec61`+test diff），并非 clean 提交的 prepared；clean `0bbc7e41de` 重算=`531579234faece28…`、clean `60b07e779e`=`a9714e9c5de645f5…`；AC-05 最终冻结证据需 merge 在最终提交重跑）。三端 parity 在新的修复内容上重跑：第一次 AV 752 run 为 749 PASS/3 ERROR，3 ERROR 皆为无关 PyTorch foreign-provider 墙钟（`py.operators.1136.python-object-on-the-right`、`py.reflected.1137.torch-both-sides`、`py.reflected.1137.torch-runtime-left-values`，报 `av.resource.execution-wall`），4 个 1370 新例与 timeout 均 PASS，AC/A2R 同次 PASS；立即重放 `parity-repair1-av-retry`（同一 prepared，安静窗口）三组全 PASS：AV **752 PASS / 348 SKIP**、AC **635 PASS / 348 SKIP**、A2R **669 PASS / 348 SKIP**，0 FAIL/ERROR，driver 282.197s（三调用 110.603/85.483/82.465s）。新 AV durations：timeout 781ms、generic-compose 926ms、missing-bound 1007ms、borrow-consumed 840ms、borrow-capture 799ms；A2R compose 869ms/missing-bound 27ms/borrow-consumed 39ms/borrow-capture 34ms；AC 450/470 224/123ms。`parity-repair1-av-retry` 下 AV compose 原始 receipt `stdout_b64=NDIKNDAKMgo0Mwo=` 解 `42\n40\n2\n43\n`（value=42）；全部新例及 timeout 保持 <=10s。其余受测组（budget/console、ace-native duplicate、ace-a2x plan1361、sched968 direct）在修复未触及的代码/测试区间已记录；`ace-av` 全组旧首败与 5 项隔离重放保留，最终冻结并集仍按 T-07 于合并后执行。请 `review-1370` 按新提交复验；AC-05 未授予。


2026-12-18 · stage: work repair2（二轮复审仅 Low 文档尾项，docs-only） · PLAN-1370 r1 · outcome: pass · worktree HEAD `b342c21b19`（新增 `docs(specs): align language matrix header totals after Plan 1370`）。`review-1370` 二轮已核 F-01 关闭、AC-01..AC-04 与 SD/debt 无阻断发现；F-05 已在 `b342c21b19` 更正矩阵头部：820 唯一 Case / 3100 声明行、AC 635 RUN（626 language-v1+9 scalar）/117 带因 SKIP（115 ac-direct+2 ac-native）、A2R 669 含 PLAN-1370 4；F-06 已在上一段更正 prepared/commit 时点并重算 clean source_state（`e3ed9a09` 是提交前工作树内容；clean `0bbc7e41de`=`531579234faece28…`、clean `60b07e779e`=`a9714e9c5de645f5…`）。复验证据仍有效（内容哈希一致），但仅 work-stage，不是 AC-05 冻结门。二轮复审无遗留阻断项；最终复审通过（可审 AC-01..04 / SD/debt，AC-05 留 T-07）；随后进入 merge。


2026-12-18 · stage: review · PLAN-1370 r1 · review_scope: final · reviewer_identity: `review-1370` independent subagent（独立上下文、只读代码/规范/原始结果；三轮复审，未自行运行 cargo） · reviewed_commit: `b342c21b193849132e9d79d0463d479186874bd3` · review_record_commit: `370b3a8e7dce73f72fb733a30df2a4f0885a41b8`（docs-only `docs/reviews/plan-1370.md`） · outcome: pass（可审 AC-01..AC-04 + SD/debt；AC-05 归 merge） · worktree clean `plan-1370-dev`；正式文档 [plan-1370.md](../../reviews/plan-1370.md)。

独立复审发现与处置：**F-01 Medium（AC-02 oracle 不具区分力）** 原 `Alpha.second()=.n`、`Beta.second()=.n` 的 42→45 不能排除两方法都取 T 的 witness；`0bbc7e41de` 改为 `Alpha.second()=0`、`Beta.second()=.n`，正确直接 42 / 异步换实例 43，错槽变 40 或 45 即失败，Rust/AV/A2R oracle 与 SD 同步更新并重跑。**F-02/F-03/F-04 Low/Info** 已由 `60b07e779e` 修正矩阵计数、work-stage 证据措辞、能力边界措辞、KNOWN-DEBT 旧行 EOL 并删 stray backup。**F-05 Low** 矩阵头部旧 816/3088/633/665 计数已由 `b342c21b19` 更正为 820/3100、AC 635 RUN+117 SKIP、A2R 669。**F-06 Low** 主 Plan 已把 repair 证据标为“提交前工作树内容同 `0bbc7e41de`”，prepared source_state=`e3ed9a09…`，clean 0bbc=`531579234faece28…`、clean 60b=`a9714e9c5de645f5…`；不得充作最终冻结门。终版复核 AC-01..AC-04、SD-01/02 与债务关闭 PASS，F-01..F-06 全关，无残留 finding；未自跑测试/最终冻结并集/归档清理为复审声明限制，留 T-07。


2026-12-18 · stage: merge（T-07 冻结最终提交复验，进行中） · PLAN-1370 r1 · master merge commit `a335a06856b79decaeb146e098bb04808e672ecf`（`plan-1370-dev` HEAD 同步 fast-forward 到同一 clean 树；已完成 `cargo t` 最终并集）。六个受影响/职责组一次 prepare、一次 run，全 PASS、`gate_passed=true`：`cargo t ace-av ace-native ace-a2x case-av-language-parity case-ac-language-parity case-a2r-language-parity --prepare-only --out D:/autostack/plan-artifacts/plan-1370/auto-lang/before-01/merge-final-prepare` exit0，prep wall **389.679s**，prepared sha256 `0835b87373c4d8d15bf830b3a4cf07d8c5aca4241c7c4fd3e5aa259fe25c1219`；`--run-prepared ... --out before-01/merge-final-run` exit0，driver wall **818.577s**，results sha256 `b93587ddc1362957dc182dfe43b437c13f87476ea217d790f36209dd484a0605`，`source_state=prepared_source_state=d663c4ddc7a889c610d30af06ca038532f253f99ba7a63f0108fe904a9878cdc`。每组：`ace-av` **2610 PASS**（excluded 1）258.386s；`ace-native` **540 PASS** 87.977s；`ace-a2x` **713 PASS**（excluded 15）111.315s；AV parity **752 PASS / 348 SKIP**（0 FAIL/ERROR）160.547s；AC **635 PASS / 348 SKIP** 100.438s；A2R **669 PASS / 348 SKIP** 95.924s；合计 executed **5919**。最终提交上新测 exec_time：generic-body 0.101s、cancel 0.102s、limits 0.102s、sync-borrow 0.117s、budget 0.088s、console 0.111s，全 <10s；timeout AV 850ms，4 新例 AV 1.598/1.480/1.334/1.329s，A2R 0.959/0.030/0.036/0.028s，AC 450/470 0.145/0.137s，全 <10s。`case-ace-m2-scheduler-968` 在最终树再次直接运行 **11/11 PASS**，wall 1.434s（`before-01/sched968-merge-final`；固定 `--run-prepared` 子集仍因既有 suite-group 无 target/tools 的 case-parent 绑定报 PREPARATION_REQUIRED，未手改工具/manifest）。此前工作 stage 的首红/重放、两轮回退修复证据均保留，未被本全绿掩盖。T-07 仍待：到期批量单实例、主线路标/归档与链接、材料折叠删除、retention/guard/worktree 清理。


2026-12-18 · stage: merge batch（T-07 十号交付点到期的完整 `cargo t all`） · PLAN-1370 r1 · outcome: batch exit1 / 1 new red outside PLAN-1370（已具名记债）；PLAN-1370 自身受影响并集全 PASS。Due 核查：上行 `.last-batch-regression.json` 旧收据 last_covered=1360 / covered_commit `96a87…`；f9486 快照含 1360 之后至 1373 的已交付计划且 1370 为 10 的倍数 → 到期。首轮在共享主检出 `batch-all/prep` 准备（exit0、wall **1349.312s**）后 `--run-prepared` 被 `PREPARATION_REQUIRED: source/input state changed since preparation` 拒绝（其他 Agent 在准备期间提交了 docs；未执行，不计证据）。改在 clean `plan-1370-dev` 树 fast-forward 到默认分支快照 `f9486f370d8944e70cfc6c3b94907d8dddef64d9` 重准备：`NEXTEST_TEST_THREADS=4 cargo t all --prepare-only --out …/before-01/batch-all/prep2` exit0、prep wall **1116.151s**、prepared_sha256 `9c1ef104a34d127cc3eeefb3866e04c6b320758f40eb0d3aa10878682e3867af`、invocations 35（selected_groups 36）；同 prepared 运行 `… --run-prepared …/prep2/prepared.json --out …/batch-all/runout2` exit1、driver wall **141.018s**、results sha256 `e419c8a34bdd6e1af5af1fdf44ee83aa43a514b777823f6b9048eed8c20ec51f`、`source_state=prepared_source_state=5b6cae377cbf0f3be10e27e96f7b016693cd70c263c052d1cbcb579d6a91931a`。**34/35 invocation PASS，1 FAIL；1640 executed，14 excluded**。唯一红组 `auto-test-cases + case-pilot` 共享调用：41 executed，36 PASS / 5 FAIL，均 `obligation_ledger::tests::p985_*`（`duplicate_row_is_red`、`missing_row_is_red`、`pending_row_with_receipt_is_red`、`real_matrix_validates`、`target_scope_deferred_rows_are_red`），同一原因：`ab-obligations.tsv:57` row `S-07` 钉 `docs/specs/ace-migration/m2-stdlib-data.md` 为 `9c71d3d15809c996`，实际 sha256 `c909a8acb8f5c92257615b9001c471ee8159d7d95badff969f54eb81c0dc18b8`。`git log` 显示该规范由 PLAN-1368 归档提交 `4b08a0e4a7` 追加 §10 后未重钉；PLAN-1370 未触及该规范/账本，无产品代码改动，不是本案回归。已写入 `.last-batch-regression.json`（last_covered_plan_id **1373**、covered_commit f9486、34/35、new_reds 5 项、previous 1360、first-prep drift 说明）并在 [KNOWN-DEBT](../KNOWN-DEBT-AND-RISKS.md) 新立 `D-BATCH-03-S07-STDLIB-PIN`（owner PLAN-1368 规范沉淀方/ledger 主，关闭条件复钉后 auto-test-cases 整组重跑绿）。main 在 batch 快照后推进到 `d690e58…`（Plan 1387 merge），不在本批 covered_commit 内，不冒充覆盖。批次不是全绿，known/unknown red 如实保留；W3 里程碑的覆盖范围仍以本次完整 `all` 台账为准，不以 1370 六个定向组抵扣。


2026-12-18 · stage: merge / archived（T-07 收尾） · PLAN-1370 r1 · outcome: delivered with one separately-owned new batch red recorded · merge a335a06856（分支 `plan-1370-dev` tip `b342c21b19` after review; 其祖先链包含 d73ff06add/a77fc1ec61/0bbc7e41de/60b07e779e/b342c21b19；正式复审 docs `370b3a8e7d`）→ master 后续 docs/其他计划等非本案改动不重述。归档文件 SHA-256 记录于 `.retention/policy.json`（最终文件计）。本文件自 `docs/plans/1370-m3-async-task-cancellation.md` git mv 到 `docs/plans/archive/1370-m3-async-task-cancellation.md`，全部本地链接按新深度改写；两份路线表 A08a 指向归档并记已完成：`v06-m3-delivery-roadmap.md` W4 A08a 与 `v06-m3-wave45.md` A08a（以及该页顶部 1370/1373 已归档状态），总表仍保留各格不可互相代签。KNOWN-DEBT 的旧链接改归档路径并新增 `D-BATCH-03-S07-STDLIB-PIN`；`.last-batch-regression.json` 已更新（last_covered_plan_id 1373、covered_commit f9486、prep `…/batch-all/prep2`、runout `…/batch-all/runout2`；未覆盖 main 后续 1387 merge d690）。清理：`wt-guard.ps1` 对 auto-lang 与 auto-down 均输出 clean；移除 auto-lang worktree、已无注册项的 auto-down 残留目录（guard 后再删，并在 auto-down 仓 prune 其 admin entry）、分支 plan-1370-dev（was f9486f370d）与空组目录；删除整个 `D:/autostack/plan-artifacts/plan-1370`：**30,276 files / 17,382 dirs / 4,952,667,159 bytes**；所有曾用输出均在已登记 scope（早先 stray `tasks-actors.before-reorder.case.ad` 已在复审前删除）；无保留 hold。保留的持久证据为归档计划 §9、复审 [docs/reviews/plan-1370.md](../../reviews/plan-1370.md)、交付报告 [docs/reports/plan-1370.md](../../reports/plan-1370.md)、SD 与 KD/批量台账；原始大目录不再保留。剩余外部问题仅 `D-BATCH-03-S07-STDLIB-PIN`（PLAN-1368 规范钉维护方），不是 1370 的产物。

## 10. 待澄清事项

现有等待与取消可直接验证。若需新泛型异步语法、扩大直接 AC 调度或改变借用规则，先交语言负责人确认边界，继续完成既有可表达组合。
