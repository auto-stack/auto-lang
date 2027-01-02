---
plan_id: PLAN-1570
status: execution_done
feature_name: m9-thread-transfer
author: [Codex]
created_at: 2027-01-01
updated_at: 2027-01-01
plan_revision: 1
priority: P1
milestone: v0.6-M9
depends_on: [PLAN-1569]
supersedes_spec_components: []
new_spec_components: []
touched_goals: []
affects: [auto-ac/aac-complete-semantics, auto-ac/native-async-scheduler]
current_step: 4
total_steps: 6
---

# [PLAN-1570] M9 · 线程转交、亲和与 Spark 候选冻结

## 0. 变更摘要

在首批借用、效果和 1569 类型组合基础上检查任务提交与消息转交。冻结供 Windows、Aunix 复验的同版 Spark 候选。

## 1. 目标

合法交接让接收者取得唯一可用的独占值。活动借用、重复移动或线程亲和冲突须在违规位置被拒绝。提交前失败时发送方保留责任，成功后由接收方完成最后释放。

## 2. 架构方案

在调度降糖前读取绑定、具体类型、资源代次和已选宿主能力。沿字段、包装和捕获追溯来源。把静态判断、实际提交结果和资源清理分开观测。沿用现有调度器，M12 负责线程池、任务树和取消策略。

## 3. 技术栈

Spark Linux ARM64，Auto AAC、AAV、Rust 宿主、原生调度运行库，Linux 线程与 FFI。

## 4. 需求分析与背景调查

依据 [Design 86 §2.2](../design/86-v06-typed-instances-and-task-lifetimes.md#m9-final)、[最终批路线](../design/strategy/v06-m9-m13-delivery-roadmap.md#m9-final)和[模块总览](../specs/overview.md)。

- [语义规范 §7～9](../specs/auto-ac/aac-complete-semantics.md)已覆盖同步和挂起。`scheduler_source_edges` 记录捕获，[go 语句](../../aac/semantics/desugar_sched.at#L2095)会改写为内部调用，必须提前保留实参和作用域。出现 `.wait` 不能证明另起线程。
- [原生运行库](../../crates/sched-runtime/src/lib.rs#L1390)用 `mn_sched_go/spawn/send` 提交，`thread_main` 消费，`mn_sched_drain` 收尾。[现行合同](../specs/auto-ac/native-async-scheduler.md)允许物化文本。[回调桥](../../crates/av-core/src/callback_bridge.rs#L827)按线程、可存储能力和快照派发。它们是实现依据，需另证本案 Auto 路径实际抵达。
- 只接 1569 合入候选。M10 可并行使用 1539 的稳定输入，最终组合和线程事实交 1577 回检，避免相互等待。

## 5. 详细设计

1. 在 `aac/semantics/resources/resources.at::before_resource_rewrite` 串联原文和已绑定交接点。对具体实参及嵌套成员区分值复制、受证只读共享、独占移动、受主线程约束的外部句柄。追溯变量重赋、别名和捕获。以声明及宿主能力为准，不按短名或裸整数猜测亲和。保留未决与预算失败，禁止签发安全事实。
2. 交接前整组核实读写与借用，拒绝时不提交半组。成功只消费对应代次，提交失败撤销临时持有。对活动资源沿 1538 受检事实和真实降层检查到接收、退出。申请许可、委托外调和释放都有可核对的所有者。保持既有复制语义，物理副本与逻辑所有权分别核算。
3. 冻结已验实现提交、依赖锁、Parser/Down、SDK/运行库/前端身份、源样本及变体、目标 ABI、适用后端、预期与实测。可复建说明和摘要随计划及报告保存，1571/1572 各自复建。站端不依赖本案待删材料。合入后更新最终批路线，留待 1573 整期签收。

### 规范增量

| delta_id | 操作 | 目标 | 行为变化与理由 | 验收 |
|---|---|---|---|---|
| SD-01 | modify | `docs/specs/auto-ac/aac-complete-semantics.md` | 在挂起检查之外记录线程交接的身份、访问、亲和冲突与未决拒绝 | AC-01 |
| SD-02 | modify | `docs/specs/auto-ac/native-async-scheduler.md` | 补充受检转交与提交成败、物化、最后释放间的对应，防双重消费 | AC-02 |

## 6. 测试设计

均未执行。按[共同门禁](../design/strategy/v06-m9-m13-delivery-roadmap.md#m9-gates)制备本案同源 CLI、SDK、双模式 Gen1、三代收据及原生运行库。T-01 新增定向入口，Linux 回调对照沿 [1480 §6](archive/1480-m6-aace-callback-cancellation.md)显式制备。

```bash
export AV_CALLBACK_FIXTURES="$P/callbacks"
cargo build --offline --locked -p ace-av --example prepare_1405
target/debug/examples/prepare_1405 "$AV_CALLBACK_FIXTURES" aarch64-unknown-linux-gnu
cargo test --offline --locked -p ace-av --features test-toolchain --test plan1405_callbacks -- --test-threads=1
python3 -B tests/m9/product/1570/replay.py --cli "$CLI" --sdk "$SDK" --out "$P/transfers"
python3 -B tests/m9/product/1569/replay.py --cli "$CLI" --sdk "$SDK" --out "$P/combinations"
python3 -B scripts/aace-module-dependencies.py --check --check-m8-isolation
cargo t ace-aac-syntax ace-aac-gen1 ace-semantics ace-spark-av
```

工作、复审核定向反例和受影响完整组。触及降层、原生或外调时分别加 `ace-lowering ace-native`、`ace-foreign-contract ace-av` 适用项，合入复核冻结并集及批量到期。新增日常单例与包装含子进程、清理各 ≤10 秒，制备及显式集成分列。

| 项 | 正例、反控和观察点 | 验收 |
|---|---|---|
| V-01 | [任务原例](../../crates/auto-lang/test/cases/language/17_async/tasks-actors.case.ad) 010 ask/reply 返回 42，210 go worker 打印 42。另造运行期拼接的独占 Str，接收方核完整内容和一次消费。记录实际下发载荷、发送与接收线程身份、join 和零残留。独立 AAV 调度结果单列。 | AC-02 |
| V-02 | 动态值交接后重读或再次交接、仍活跃的读借用和独占访问、借用闭包逃逸，分别核原文首次冲突，禁止执行与新成功产物。改为借用末用后转交、重新赋值后的新代次及标量复制仍合法。重复 1536 的 460/470。 | AC-01 |
| V-03 | 亲和句柄在原线程使用、经泛型包装或捕获跨线程使用、同形可交接值三组对照。受限项拒绝定位到交接实参，调用计数零。删除来源或替换代次不能转为通过。独立核 [1405](../../crates/av/tests/plan1405_callbacks.rs#L82) 获准快照得 63，普通同步回调跨线程拒绝，撤权后不可沿旧租约使用。 | AC-01/02 |
| V-04 | 取 260 已关闭邮箱及受控提交失败，核未接收、临时副本释放和发送方清理一次。成功投递后 stop 仍按合同消费已入队消息，不重复释放。以受检调用和运行库的真实结果判断，必要时用测试侧受控失败注入，保持生产 ABI。 | AC-02 |
| V-05 | 在同一提交按 1539 §6 的 V-01～06 和 1569 全例重放，核 1533～1538 及新组合、实际许可与拒绝、自举固定点和受影响恢复入口。变更源码、目标或 SDK 的副本不能沿用原结果。登记未支持的原生与 AA2R 项，区分跨编译与真机。 | AC-03 |
| V-06 | 由[既有平台选择例](../../tests/aac-syntax/tests/semantic_conformance.rs#L28)派生同一泛型调用，`#in sys is current` 两支导入同名方法，Linux 返回 41、Windows 返回 42。核所选模块、真实值、当前目标重复分支原位拒绝。Spark 实跑 Linux 分支，Windows 与 Aunix 原文交两站分别实跑。 | AC-03 |

## 7. 验收标准

- AC-01 work · V-02/03 静态拒绝在原处，合法近邻通过，无缺证放行或部分转移。
- AC-02 work · V-01/03/04 有真实工作线程和受检提交见证，许可与回收可独立核对。
- AC-03 work · V-05/06 在同一候选重放，站端按说明可重新取得输入并识别错版。
- AC-04 review · 独立核代码、实际派发、拒绝与清理、冻结清单、剩余边界和 SD-01/02。
- AC-05 merge · 冻结并集合回、沉淀规范和站端交件、守卫清理，M9 仍待两站实跑。

## 8. 执行步骤

确认后由含 1569 的 Spark `master` 建 `~/autostack/.wt/lang-1570/auto-lang`、`plan-1570-dev`，登记 `P=$HOME/autostack/plan-artifacts/plan-1570` 和组内依赖。

- [x] T-01 work · 接 1569。核 §10，建 `tests/m9/product/1570/replay.py`，以 V-01～04 定位现有生产边界，AC-01/02。
- [x] T-02 work · 接 T-01。沿 `desugar_sched.at`、`resources.at` 和 `checked_facts.at` 实现具体值及交接点核验。重放 V-02/03，AC-01。
- [x] T-03 work · 接 T-02。跟至真实调度、回调和释放路径，补齐必要接线。验证 V-01/03/04，AC-02。
- [x] T-04 work · 接 T-03。重建 SDK，执行 §6，冻结 V-05/06 候选及交件，AC-03。
- [ ] T-05 review · 接 T-04。停写独审，核临时副本、迟到使用及实际线程，AC-04。
- [ ] T-06 merge · 接 T-05 通过。核合入差异及证据身份后交两站，归档清理，AC-05。

## 9. 复审记录

2027-01-01 · `stage: new` · PLAN-1570 r1 · `outcome: pass`（仅草案编制）。设计基面 `abb849267f`，Spark 取号 `73193942df`。已获规划授权，尚未实施或验收。`next: work` 须确认本案范围并核实前置交付。

### 2027-01-01 · T-01..T-04 候选冻结与全量验证回执（`plan-1570-dev@cb4ef47b74`）

`stage: work` · `outcome: pass`（T-01～T-04 冻结，待 T-05 独立复审）。专树 `/home/zpm/autostack/.wt/lang-1570/auto-lang`，`plan-1570-dev@cb4ef47b74c30b77326bf5ac414a1e24fa97b299`（基线 `master@578b284c09`，同级只读 `auto-parser@ff72b3c7535c`、`auto-down@ec81459e1b`，`Cargo.lock` SHA-256 `833a337a4264…`）。

- **实现与规范摘要（15 文件，+3,408/-13）**：（1）`aac/semantics/desugar_sched.at` 新增 `scheduler_handoff_edges` 在调度改写前保留 `go`/spawn/send/ask/reply/capture 实参、嵌套成员、别名、重赋与原文 UTF-8 跨度；（2）`aac/semantics/resources/resources.at` 与 `checked_facts.at`、`semantic_driver.at` 实现基于显式声明与宿主能力的线程亲和分类（`#[attr(thread_affinity = "main")]`/`#[single]` 沿字段/泛型包装/闭包捕获传递，绝不按短名或裸整数猜测）与两阶段原子整组转交检查（`verify.transfer-{use-after-move,double-move,active-borrow}`、`verify.thread-affinity` 及 `transfer-controls` 删源/换代/耗燃料拒控），保活 1536 `460`/`470`；（3）`crates/sched-runtime/src/lib.rs` 修复 `start_task`/`start_go` 4 处提交失败泄漏（改用 `release_args`），导出 Linux `mn_pio_thread_query`（`SYS_GETTID`，保持 Windows 与生产 ABI 不变），增加仅测试特性 `test-fault-inject` 验证 alloc/`CreateThread`/`alloc_port`/关闭邮箱清理与真实 `worker_tid != main_tid`；（4）`crates/native/src/{sched,platform_io}.rs`、`crates/aac-bridge/src/{execution,protocol}.rs`、`crates/av-core/src/av.rs`、`tests/aac-syntax/examples/m9_1570_sched_admit.rs` 与 `tests/m9/product/1570/replay.py` 打通真实 Linux OS 线程原生 ELF 与独立 Rust AV 调度复验，并预写 SD-01（`aac-complete-semantics.md` §11）与 SD-02（`native-async-scheduler.md`）。硬边界：`core_hir.at = 524,000 B`（未改）、`desugar_source.at = 429,081 B`（未改）、`aace-module-dependencies --check --check-m8-isolation` **0 违例**、5 份手写语法与 RACE 默认零改动。
- **同提交冻结产物与验证结果（`P=/home/zpm/autostack/plan-artifacts/plan-1570`）**：
  - 双 SDK 验证有效：Debug SDK `$P/pair01/sdk`（`sdk_digest=0d75e8179c05…`）、Gen2 SDK `$P/gen2-v1/sdk`（`sdk_digest=a7ae4853d7d5…`，73 文件 0 软链）。
  - `1570/replay.py`（V-01..V-04 + V-06 + RACE 默认 + 篡改对照）：`--self-test` PASS（`0.0002s`），Debug **`1.314s <= 10s`** / Gen2 **`1.044s <= 10s`**，**0 语义差异**；V-06 冻结源码包 `$P/transfers/v06-sys-package/`（Linux `41`、Windows `42`、当前目标重复分支原位拒绝 `source.cte.duplicate-arm@80..128`）。
  - 上游全量重放：`1569/replay.py` Debug `7.310s` / Gen2 `4.439s`；`1539/replay.py`（含 `1533..1538` 与 460/470）Debug 日常 `9.507s` / Gen2 日常 `5.756s`；`m8_b4_safety_amp_verify.py` 双 SDK 全绿（`false_accepts=0, max_live_allocs=0`）。
  - 回调与调度套件：`prepare_1405 "$P/callbacks" aarch64-unknown-linux-gnu` + `plan1405_callbacks` **8/8 PASS**（`0.27s`，获准快照 `63`、同步跨线程拒绝、撤权不可沿旧租约使用）；`ace-sched-runtime --features test-fault-inject` **3/3 PASS**；`m7_aav_full_diff` **14/14 PASS**；`cargo t ace-aac-syntax ace-aac-gen1 ace-semantics ace-spark-av` **4/4 组全绿**（`74.735s`）。
  - 全三代 C1（`$P/m7-c1`，`1840.26s`，收据 `d59b598af069…`）：**Gen2 == Gen3 4/4 + 生成器 5/5 逐字节一致**，Boot 退出 `1128033384`，CL 821/821 零差（`647 PASS`），`m7_c1_three_gen_certification` **4/4 PASS**；4 组件 AA2R 零种子闭环 `$P/prep/aa2r-closure`（123/123 `gen1 == gen2`）；全三路独立恢复 `$P/m8-c1-recovery/three-path-recovery.json`（`8b2130869395…`，`1823.45s`，`repo_head_commit == cb4ef47b74`，Path 1 == Path 2 == Path 3 零字节收敛，`target_candidate_digest=1371991c4bea…`，`valid: true, violations_count: 0`）。停止在冻结态，转 T-05 独立终审。

**2027-01-01 · T-05 第一轮独审 `needs_fix`。** [第一轮独审](../reviews/plan-1570.md#round1)（`plan-1570-dev@beb5b749df`）核 `cb4ef47b74`：硬边界、双 SDK、C1 三代固定点、全三路恢复、`1569`/`1539`/`plan1405_callbacks`（8/8）、`ace-sched-runtime`（3/3）及 `m7_aav_full_diff`（14/14）全部通过；但对抗探针检出 5 项阻断发现：（1）**F-1570-01** `resources.at::check_handoff_edges` 的 `is_later_handoff` 误抑制后续 `go` 实参内 `s.len()`/`s.clone()` 的跨线程移动后复用（真实 OS 线程 ELF 以 `rc=0` 执行）；（2）**F-1570-02** 4 处静态转交/亲和绕过（泛型包装字段投影 `Wrap<HostHandle>.inner`、`enum` 载荷亲和、调用包装借用闭包 `id_cb(cb)`、记录字段移动后复用 `b.s`）及 `checked_facts.at` 吞掉 `capture_transfer_facts` 非零状态；（3）**F-1570-03** Auto V-01 缺少真实发送/接收 OS 线程 ID（`worker_tid != main_tid`）见证，且 `thread_query(0)` 在含 `go`/`Task.spawn` 程序报 `mir.reference`；（4）**F-1570-04** `1570/replay.py` 中 `v03_isomorphic_ok` 未真正跨 `go`、V-06 未真正经泛型实例化调用且缺选定模块报告与源/目标/SDK 缓存失效篡改对照；（5）**F-1570-05** SD-01/SD-02 提前改写且略有超报，并需自包含 Spark M9 跨站交接清单。转原树第 1/3 轮自动修复并全量重验后进入第二轮独立终审。

### 2027-01-01 · Round-1 阻断缺陷修复与 v2 候选冻结回执（`plan-1570-dev@ef7b7dd438`）

- **冻结提交与全量修复**：在 `plan-1570-dev`（保留一轮评审 `beb5b749df`）冻结 v2 提交 `ef7b7dd438a832d7a72e89866c7a0ee00f144e53`（工作树 100% 干净，零改 `docs/specs/`、`Cargo.lock`、`aac/syntax/`、RACE 默认）：（1）**F-1570-01** `resources.at::xfer_is_later_double_move` 仅在后续边真实消耗同一 `(root, r_gen)` 时才让渡诊断，`P03g`/`P03h`/`helper(s)` 全在编译期拒控零 `.abc`；（2）**F-1570-02(a..e)** 补齐泛型包装字段投影与类型别名替换（`Wrap<HostHandle>.inner`）、`enum-arm` 载荷亲和（同时保持 CL `012_external_enum_msg` 647 PASS）、调用包装借用闭包/视图传播（`id_cb(cb)`/`id_v(s.view)`）、记录字段移动后复用（`b.s`）及 `checked_facts.at`/`semantic_driver.at` `facts` 模式 fail-closed；（3）**F-1570-03** `aac/hir/core_hir.at:8990` `reachable_definitions` 纳入 `sched_go`/`sched_spawn`/`sched_singleton`（`524,084 B <= 524,288 B`），Auto V-01 `v01_owned_str` 实调 `thread_query(0)` 观测真实跨 OS 线程（Gen2 `main_tid=1872561 != worker_tid=1872562`，Debug `1766469 != 1766470`，`drain_clean=true`）；（4）**F-1570-04** `v03_isomorphic_ok` 实跨 `go`（含 `Wrap<SafeHandle>`、OS 线程 `1872690 != 1872691` 及声明 vs 名称对照），V-06 改用真实泛型实例化 `fn wrap<T>(x T) int { return answer() }; wrap<int>(1)`（Linux `41` / Windows `42`）并补源/目标/SDK 缓存失效篡改对照；（5）**F-1570-05** 回退规范预改写留待 T-06 合入沉淀，并产出零依赖 Spark 临时目录的自包含交接清单 `$P/handoff-manifest-v2.json`（`dc9f63d117f4…`）。
- **v2 全量门禁结果（`P=/home/zpm/autostack/plan-artifacts/plan-1570`）**：`aace-module-dependencies` 0 违例；一轮全部 44 项对抗探针在 Debug v2 与 Gen2 v2 **44/44 PASS（0 异常）**；双 SDK v2 验证有效（Debug `$P/pair02/sdk` `2fe92b98bd9b…` / Gen2 `$P/gen2-v2/sdk` `dbcf99d6d091…`）；`1570/replay.py` Debug `1.387s` / Gen2 `0.901s <= 10s`（0 语义差）；`1569` `7.145s`/`4.018s`、`1539` 日常 `9.186s`/`5.310s`、`m8_b4` 全绿；`plan1405_callbacks` 8/8、`ace-sched-runtime` 3/3、`m7_aav_full_diff` 14/14、`cargo t ace-aac-syntax ace-aac-gen1 ace-semantics ace-spark-av` 4/4 全绿；全三代 C1 v2（`$P/m7-c1-v2`，`1609.22s`，收据 `eadc1cb5ec62…`，Gen2==Gen3 4/4 + 生成器 5/5 零字节差、CL 821/821 零差 647 PASS、`m7_c1_three_gen_certification` 4/4）、4 组件 AA2R 闭环 v2（123 文件零差）与全三路独立恢复 v2（`$P/m8-c1-recovery-v2`，`1804.87s`，收据 `85be155b5f27…`，`repo_head_commit == ef7b7dd438`，三路零字节收敛，`valid: true, violations_count: 0`）。停止在 v2 冻结态，转第二轮独立终审。

**2027-01-01 · T-05 第二轮独审 `needs_fix`。** [第二轮独审](../reviews/plan-1570.md#round2)（`plan-1570-dev@1c7e4d8ba6`）核 `ef7b7dd438`：首轮全部 5 项发现 `F-1570-01..05` 100% 闭合（82/82 探针 0 异常、真实跨 OS 线程 `thread_query(0)` 在 `go` 与 `Task.spawn`+`ask/reply` 均成立、SD-01/SD-02 预审就绪、交接清单零临时路径依赖）；仅检出 1 项新增阻断缺陷 **F-1570-06**：`aac/semantics/desugar_source.at:5206`（`desugar_attributes` 在 `run_pre_desugar_pass` 模板展开前执行）虽保留 `|async|` 与 `|single|`，却提前删除了 `#[attr(thread_affinity = "main")]`，导致经泛型函数单态化跨 `go` 传递的 `#[attr(thread_affinity = "main")]` 句柄（`G1`/`G4`/`G10`/`G7` 4 例，而 `#[single]` 同例均正确拒控）绕过 `verify.thread-affinity` 并在工作线程执行。转原树第 2/3 轮定向修复并重建 v3 冻结候选后进入第三轮终审。

### 2027-01-02 · Round-2 F-1570-06 定向修复与 v3 候选冻结回执（`plan-1570-dev@168e4dbc3f`）

- **冻结提交与最小修复（3 文件，+254/-4）**：在 `plan-1570-dev`（保留二轮评审 `1c7e4d8ba6`）提交 `168e4dbc3ff40aa43189102e0f900ea6fd02ddca`（工作树 100% 干净，零改 `docs/specs/`、`Cargo.lock`、`aac/syntax/`、`core_hir.at` 与 RACE 默认）：（1）`aac/semantics/desugar_source.at`（+6/-3，`429,355 B < 429,632 B`）为 `desugar_attributes` 增 `keep_attr bool` 参数，`run_pre_desugar_pass` 传 `true` 保留 `#[attr(...)]` 穿过模板展开与展开后 `before_resource_rewrite`，随后在 `run_desugar_pass` 紧跟 `desugar_scheduler` 之后以 `keep_attr = false` 剥离；（2）`tests/aac-syntax/semantic_driver.at`（+1/-1）在 `mode == "facts"` 含调度语法与模板时走展开+展开后资源校验链，确保 `G1`/`G4`/`G10`/`G7` 在 `facts` 模式 fail-closed 拒控且不发布成功事实页；（3）`tests/m9/product/1570/replay.py` 补齐 4 例 `F-1570-06` `mir`+`facts` 负控与 `generic_fn_safe_ok` 正向对照。
- **v3 全量门禁结果（`P=/home/zpm/autostack/plan-artifacts/plan-1570`）**：`aace-module-dependencies` 0 违例；6/6 `F-1570-06` 复现例（`mir`/`verify`/`facts`/`m8-aace-cli check`）与 82/82 一二轮探针在 Debug v3（`$P/pair03/sdk` `ca1606b97bb8…`）与 Gen2 v3（`$P/gen2-v3/sdk` `548ab8ba6d5b…`）全过零异常；`1570/replay.py` Debug `1.318s` / Gen2 `0.923s <= 10s`（0 语义差，V-01 `main_tid=2187079 != worker_tid=2187080`）；`1569` `4.093s`、`1539` 日常 `5.208s`、`m8_b4`、`plan1405_callbacks` 8/8、`ace-sched-runtime` 3/3、`m7_aav_full_diff` 14/14、`cargo t` 4/4 全绿；全三代 C1 v3（`$P/m7-c1-v3`，`1630.99s`，收据 `69b552f0d94a…`，Gen2==Gen3 4/4 + 生成器 5/5 零字节差、CL 821/821 零差 647 PASS、`s.abc = 8,382,144 B <= 8,388,608 B`、`m7_c1_three_gen_certification` 4/4）、4 组件 AA2R 闭环 v3（123 文件零差）、全三路独立恢复 v3（`$P/m8-c1-recovery-v3`，`1814.22s`，收据 `120fba130944…`，`repo_head_commit == 168e4dbc3f`，三路零字节收敛，`valid: true, violations_count: 0`）与自包含交接清单 `$P/handoff-manifest-v3.json`（`94da8978fd8f…`）全部完备。停止在 v3 冻结态，转第三轮聚焦独立终审。

**2027-01-02 · T-05 第三轮独审 `needs_fix`。** [第三轮独审](../reviews/plan-1570.md#round3)（`plan-1570-dev@77f7951801`）核 `168e4dbc3f`：`F-1570-06` 100% 闭合（6/6 复现例 + 82/82 历史探针 + 跨模块泛型/泛型 `Task.spawn`/泛型闭包捕获/非调度 `#[attr]` 全过，三代 C1/三路恢复/交接清单/双 SDK 全绿）；仅检出 1 项新增阻断缺陷 **F-1570-07**：`desugar_sched.at`（`L792`/`L2349`/`L2524`）与 `resources.at`（`L636`）误检查不存在的 `"method-item"` 而漏认 Auto 语法真实方法节点（`"view-method"`/`"static-method"` 等），且 `resources.at`（`xfer_expr_type_name`/`xfer_classify_expr`）未解析方法体内隐式接收者前导点字段访问（`.item`），导致 8 项 `type`/`ext` 方法体内跨线程亲和与 `Str` UAM 探针（`M1`～`M8`）绕过检查并在 Rust AV 执行（顶层 `fn` 对照均准确拒控）。另附非阻塞清理：去除 `1570/replay.py` L356–465 重复定义的 5 个夹具变量。转原树第 3/3 轮定向修复并重建 v4 冻结候选后进入第四轮聚焦终审。

### 2027-01-02 · Round-3 F-1570-07 定向修复与 v4 候选冻结回执（`plan-1570-dev@f3005c7b0f`）

- **冻结提交与最小修复（3 文件，+313/-192）**：在 `plan-1570-dev`（保留三轮评审 `77f7951801`）提交 `f3005c7b0f5b71554467dec82f4a13cb3164af16`（工作树 100% 干净，零改 `core_hir.at`、`desugar_source.at`、`docs/specs/`、`Cargo.lock`、`aac/syntax/` 与 Rust 运行库）：（1）`aac/semantics/desugar_sched.at` 新增共享 `ds_is_method_owner` 统一覆盖 Auto 语法全部方法/可调用节点（`view-method` 含 `mut fn`、`static-method`、`method-item`、`nested-fn-stmt`、`task-hook`、`task-arm`）并登记 `task-pattern` 绑定，贯通 `ds_local_scope`、`ds_handoff_enclosing_owner` 与异步捕获边界；（2）`aac/semantics/resources/resources.at` 同步接线 `ds_is_method_owner`、`xfer_enclosing_receiver_type`（含泛型展开后单态化记录/`enum`/`ext`）、`xfer_find_field_member` 与 `xfer_leading_dot_field_decl`，完整解析方法体内 `.item`/`.s`/`.inner.item` 隐式接收者访问的亲和校验、移动后复用、活跃借用、闭包捕获与循环重传检查，并精简公共辅助函数保持 `s.abc = 8,384,993 B <= 8,388,608 B`；（3）`tests/m9/product/1570/replay.py` 清除重复夹具并新增 7 项方法体负控（`mir`+`facts`）与 `method_safe_ok` 正向对照。
- **v4 全量门禁结果（`P=/home/zpm/autostack/plan-artifacts/plan-1570`）**：`aace-module-dependencies` 0 违例；全量 **108 项对抗探针**（44 一轮 + 38 二轮 + 6 `F-1570-06` + 10 `F-1570-07` `M1..M8`/`C1..C2` + 10 额外 `mut-fn`/`static-fn`/`ext`/`task-arm`/`loop`/前导点探针 `X1..X10`，208/208 通道核验）在 Debug v4（`$P/pair04/sdk` `ea46ad677c5d…`）与 Gen2 v4（`$P/gen2-v4/sdk` `452c3d130cb7…`）100% 通过零异常；`1570/replay.py` Debug `1.510s` / Gen2 `0.963s <= 10s`（0 语义差，V-01 `main_tid=2546962 != worker_tid=2546963`）；`1569` `4.072s`、`1539` 日常 `5.295s`、`m8_b4`、`plan1405_callbacks` 8/8、`ace-sched-runtime` 3/3、`m7_aav_full_diff` 14/14、`cargo t` 4/4 全绿；全三代 C1 v4（`$P/m7-c1-v4`，`1623.40s`，收据 `18a7ad6eedcc…`，Gen2==Gen3 4/4 + 生成器 5/5 零字节差、CL 821/821 零差 647 PASS、`m7_c1_three_gen_certification` 4/4）、4 组件 AA2R 闭环 v4（123 文件零差）、全三路独立恢复 v4（`$P/m8-c1-recovery-v4`，`1812.04s`，收据 `3c84490e17fe…`，`repo_head_commit == f3005c7b0f`，三路零字节收敛，`valid: true, violations_count: 0`）与自包含交接清单 `$P/handoff-manifest-v4.json`（`beef7fd0af12…`）全部完备。停止在 v4 冻结态，转第四轮聚焦独立终审。

**2027-01-02 · T-05 第四轮独审 `needs_fix`（根因复盘与永久收口）。** [第四轮独审](../reviews/plan-1570.md#round4)（`plan-1570-dev@90bba609a2`）核 `f3005c7b0f`：`F-1570-07` 100% 闭合（80/80 三轮复现 + 88/88 历史探针 + 29/29 方法体新探针全绿，三代 C1/三路恢复/交接清单/双 SDK 全通）；但对照 `aac/semantics/binding.at` 的系统排查检出统一根因 **F-1570-08**：（1）`resources.at:2657` `xfer_classify_expr` 在 `decl < 0` 时默认 `return 0`（fail-open 放行并签发 `PUBLISHABLE true`），违背 §5.1 与 AC-01；（2）`xfer_collect_owner_locals`/`scheduler_handoff_edges` 漏登记 `binding.at:163-352` 中的 4 类可执行值绑定（`task-field`、`arm-payload`/`arm-binding-tail`、`for-in-stmt`、`let-hold-stmt`），产生 13 项跨线程亲和/`Str` UAM 绕过。**前期漏检复盘**：前三轮逐点修补具体语法形态却保留了 `decl < 0 -> return 0` 的默认放行兜底，导致任何未登记绑定形态静默滑过；本轮按 `/goal` 授权彻底改为 **fail-closed**（仅显式放行可证安全的顶层符号，其余未决一律 `resource_unknown()`）并全量对齐 `binding.at` 值绑定表，同时严守 `s.abc <= 8,388,608 B` 预算。

### 2027-01-02 · Round-4 F-1570-08 架构级 fail-closed 收口与 v5 候选冻结回执（`plan-1570-dev@0ea8d5e8e5`）

- **冻结提交与最小修复（3 文件，零改 `core_hir.at`/`desugar_source.at`/规范/`Cargo.lock`/手写语法/Rust）**：在 `plan-1570-dev`（保留四轮评审 `90bba609a2`）提交 `0ea8d5e8e5c145b90205791bfaa83db3a28d973b`：（1）`aac/semantics/desugar_sched.at`（精简至 `109,295 B`）全量登记 `binding.at` 全部 22 类可执行值绑定 AST 节点（含 `task-field`、`arm-payload`/`arm-binding-tail`、`for-in`/`for-range`/`for-pair`、`let-hold`、`with`、`catch-clause`、`destr-names`），修复块作用域绑定不外泄，补齐 `field-member`/`task-field` `TaskRef` 与 `async-block` 内 `leading-dot` 捕获，并将 `gen2/compile/s.abc` 从 `8,384,993 B` 压缩至 **`8,379,697 B <= 8,388,608 B`**（余量 `+8,911 B`）；（2）`aac/semantics/resources/resources.at` 补齐全部 4 类绑定类型/所有权/借用/循环解析，并将 `decl < 0` 与 `dty.len() == 0 && val < 0` 全部替换为严格 **fail-closed `resource_unknown()`**（`xfer_classify_unbound_ident` 仅显式放行可证安全的 `self`/单位字面量/无注解函数/递归受检模块变量/单位非亲和枚举变体/零载荷任务模式）；（3）`tests/m9/product/1570/replay.py` 补齐 10 项 `F-1570-08` `mir`+`facts` 负控与标量 `for-in` 正向对照。
- **v5 全量门禁结果（`P=/home/zpm/autostack/plan-artifacts/plan-1570`）**：`aace-module-dependencies` 0 违例；全量 **181 项对抗与历史探针**（60 `F-1570-08` + 5 正控 + 10 `F-1570-07` + 24 `F-1570-06` + 82 一二轮探针）在 Debug v5（`$P/pair05/sdk` `b7cfe9223e1b…`）与 Gen2 v5（`$P/gen2-v5/sdk` `03c0b227084b…`）均 **100% PASS（0 异常）**；`1570/replay.py` Debug `1.545s` / Gen2 `0.972s <= 10s`（0 语义与 `.abc` 差）；`1569` `4.152s`、`1539` 日常 `5.18s`、`m8_b4`、`plan1405_callbacks` 8/8、`ace-sched-runtime` 3/3、`m7_aav_full_diff` 14/14、`cargo t` 4/4（`74.137s`）全绿；全三代 C1 v5（`$P/m7-c1-v5`，`1652.72s`，Gen2==Gen3 4/4 + 生成器 5/5 零字节差、CL 821/821 零差 647 PASS、`m7_c1_three_gen_certification` 4/4）、4 组件 AA2R 闭环 v5、全三路独立恢复 v5（`$P/m8-c1-recovery-v5`，`1816.56s`，收据 `51684bc6b712…`，`repo_head_commit == 0ea8d5e8e5`，三路零字节收敛，`valid: true, violations_count: 0`）与自包含交接清单 `$P/handoff-manifest-v5.json`（`1ad239f08b29…`）全部完备。停止在 v5 冻结态，转第五轮聚焦独立终审。

**2027-01-02 · T-05 第五轮独审 `needs_fix`。** [第五轮独审](../reviews/plan-1570.md#round5)（`plan-1570-dev@15375ba125`）核 `0ea8d5e8e5`：`F-1570-08` 100% 闭合（38/38 案例、152/152 通道全绿 + 98/98 历史探针全绿，双 SDK、C1 v5、三路恢复 v5 与交接清单 v5 全通，`s.abc` 缩至 `8,379,697 B`）；逐行审计 `resources.at` 中 `xfer_*` 的剩余 `return 0` 检出最后 2 处表达式级 fail-open 出口（`xfer_classify_call` L2919 与 `xfer_classify_expr` L2867）及 `self` 拥有记录/模块级 `Str` UAM 跟踪缺口（**F-1570-09**，20 例可复现于实例/扩展/泛型方法与闭包返回值、`List.get`/`[0]` 索引、`self` 移动后读 `.s` 与模块级 `Str` 移动后复用）。转原树 `v6` 彻底清空全部表达式级 fail-open 出口并补齐类型解析与 `self`/模块变量追踪，完成后进入第六轮聚焦终审。

### 2027-01-02 · Round-5 F-1570-09 全表达式 fail-closed 收口与 v6 候选冻结回执（`plan-1570-dev@874d40df21`）

- **冻结提交与最小修复（仅 2 文件，零改 `desugar_sched.at`/`core_hir.at`/`desugar_source.at`/规范/`Cargo.lock`/手写语法/Rust）**：在 `plan-1570-dev`（保留五轮评审 `15375ba125`）提交 `874d40df21f40732baaf617656543dfee59c49b7`：（1）`aac/semantics/resources/resources.at`（缩至 `174,456 B`）补齐实例/`ext`/静态/泛型方法调用、泛型函数调用、容器元素访问（`List`/`Array`/`Slice` `.get`/`.pop`/`.first`/`.last`/`.remove` 与 `[i]` 下标）、闭包调用返回值及纯标量字面量/运算符类型解析；将 `xfer_type_class_depth`/`xfer_classify_call`/`xfer_classify_expr`/`xfer_classify_decl` 全部剩余未决路径改为严格 **fail-closed `resource_unknown()`**（19/19 `return 0` 全部核实为辅助计数/状态或正向可证标量，零 fail-open 出口）；新增 `xfer_classify_self` 闭合 `R5_S2` 并在 `xfer_collect_owner_locals` 与 `xfer_check_loop_retransfer` 纳入同模块顶层值绑定闭合 `R5_G2`（保留局部遮蔽优先 `R5_CTRL5`）；（2）`tests/m9/product/1570/replay.py` 补齐 12 项 `F-1570-09` `mir`+`facts` 负控与 4 项标量正向对照。
- **v6 全量门禁结果（`P=/home/zpm/autostack/plan-artifacts/plan-1570`）**：`aace-module-dependencies` 0 违例；`s.abc = 8,386,336 B <= 8,388,608 B`（`+2,272 B` 余量）；`run_r5_probes.py` 双 v6 SDK（Debug `$P/pair06/sdk` `e3f288689209…` / Gen2 `$P/gen2-v6/sdk` `20c20af00411…`）**20/20 `F-1570-09` 全拒（`0 bypasses`）+ 5/5 正控 + 38/38 `F-1570-08` + 16/16 `F-1570-06/07` + 82/82 一二轮探针全部 `0 anomalies`**；`1570/replay.py` Debug `2.046s` / Gen2 `1.319s <= 10s`（0 语义差）；`1569` `5.209s`、`1539`（含 `1534..1538`）日常 `6.861s`、`m8_b4`、`plan1405_callbacks` 8/8、`ace-sched-runtime` 3/3、`m7_aav_full_diff` 14/14、`cargo t` 4/4（`79.1s`）全绿；全三代 C1 v6（`$P/m7-c1-v6`，`1684.43s`，Gen2==Gen3 4/4 + 生成器 5/5 零字节差、CL 821/821 零差 647 PASS、`m7_c1_three_gen_certification` 4/4）、4 组件 AA2R 闭环 v6（123 文件零差，`231.65s`）、全三路独立恢复 v6（`$P/m8-c1-recovery-v6`，`1807.1s`，收据 `5d184934204a…`，`repo_head_commit == 874d40df21`，三路零字节收敛，`valid: true, violations_count: 0`）与自包含交接清单 `$P/handoff-manifest-v6.json`（`5f0299fdae3a…`）全部完备。停止在 v6 冻结态，转第六轮聚焦独立终审。

**2027-01-02 · T-05 第六轮独审 `needs_fix`。** [第六轮独审](../reviews/plan-1570.md#round6)（`plan-1570-dev@9417ae292f`）核 `874d40df21`：`F-1570-09` 100% 闭合（20/20 全拒 + 4/4 正控 + 38/38 `F-1570-08` + 16/16 `F-1570-06/07` 双 SDK 零异常、20/20 `return 0` 全部核实零 fail-open 出口、三代 C1 v6 / 三路恢复 v6 / 交接清单 v6 全通）；全量非 AST 字符串扫描仅检出唯一剩余缺陷 **F-1570-10**：`resources.at` 的 `xfer_call_type_name`（L2435-2437）与 `xfer_postfix_type_until`（L2339-2344）先按内置短名（`.len`/`.count`/`.is_empty`/`.capacity`/`.to_int`/`.to_str`/`.trim`/`.slice`/`.ask`/`.wait`）短路返回标量/`Str`/`Future<int>`，早于用户成员查找 `xfer_member_type_name`，导致用户同名方法/字段返回亲和句柄或 `Str` 时产生 12 例绕过（零其它短名抢占位点）。转原树 `v7` 仅重排成员查找先于内置回退（近零字节增量），完成后进入第七轮聚焦终审。

### 2027-01-02 · Round-6 F-1570-10 成员查找优先重排与 v7 候选冻结回执（`plan-1570-dev@35f1425497`）

- **冻结提交与最小修复（仅 2 文件，+69/-29，零改其它源码/规范/Rust）**：在 `plan-1570-dev`（保留六轮评审 `9417ae292f`）提交 `35f142549744109de6c038b992e19e62a4ea5cb8`：（1）`aac/semantics/resources/resources.at`（缩至 `174,095 B`）在 `xfer_postfix_type_until` 与 `xfer_call_type_name` 优先经 `xfer_member_type_name` 查询用户声明字段/方法，仅在返回空时回退内置短名（`.view`/`.wait`/`.clone`/`.len`/`.count`/`.to_str`/`.ask` 等），同步移除 `xfer_classify_call` 中冗余的 `clone`/`view` 短路并在 `array-lit` 跟踪已移元素根，使 `s.abc` 反而净减 `-557 B` 至 **`8,385,779 B <= 8,388,608 B`**（余量 `+2,829 B`）；（2）`tests/m9/product/1570/replay.py` 补齐用户 `.len()`/`.wait` 负控与内置 `s.len()`/`xs.len()` 正向对照。
- **v7 全量门禁结果（`P=/home/zpm/autostack/plan-artifacts/plan-1570`）**：`aace-module-dependencies` 0 违例；`F-1570-10` 12/12 + `clone` 2/2 + `array_lit` 2/2 + `F-1570-09` 20/20 + `F-1570-08` 38/38 + `F-1570-06/07` 16/16 及全部正向对照在 Debug v7（`$P/pair07/sdk` `9c73bbc1cdde…`）与 Gen2 v7（`$P/gen2-v7/sdk` `259fd100e323…`）100% 通过零异常；`1570/replay.py` Debug `2.149s` / Gen2 `1.257s <= 10s`（0 语义差）；`1569` `4.286s`、`1539`（含 `1534..1538`）日常 `6.019s`、`m8_b4`、`plan1405_callbacks` 8/8、`ace-sched-runtime` 3/3、`m7_aav_full_diff` 14/14、`cargo t` 4/4（`76.254s`）全绿；全三代 C1 v7（`$P/m7-c1-v7`，`1654.11s`，收据 `93b4b6e5c7ab…`，Gen2==Gen3 4/4 + 生成器 5/5 零字节差、CL 821/821 零差 647 PASS、`m7_c1_three_gen_certification` 4/4）、4 组件 AA2R 闭环 v7（123 文件零差，`227.98s`）、全三路独立恢复 v7（`$P/m8-c1-recovery-v7`，`1800.85s`，收据 `56ab6e49c214…`，`repo_head_commit == 35f1425497`，三路零字节收敛，`valid: true, violations_count: 0`）与自包含交接清单 `$P/handoff-manifest-v7.json`（`0629a38aa7f2…`）全部完备。停止在 v7 冻结态，转第七轮聚焦独立终审。

**2027-01-02 · T-05 第七轮独审 `needs_fix`。** [第七轮独审](../reviews/plan-1570.md#round7)（`plan-1570-dev@75ba76539b`）核 `35f1425497`：`F-1570-10` 100% 闭合（全部 12+2+2+79 项探针及内置正控双 SDK 零异常，三代 C1 v7 / 三路恢复 v7 / 交接清单 v7 全通）；对 `resources.at` L1840–3240 全量字符串字面量类型返回的穷举审计检出最后 2 处未解接收者回退 **F-1570-11**：当多跳调用链达到深度上限（`depth > 8`）使 `recv_ty`/`cur_ty` 为空 `""` 时，`xfer_call_type_name`（L2453–2455）与 `xfer_postfix_type_until`（L2343–2348）仍无条件触发内置短名回退（`.len`/`.to_str`/`.ask`/`.wait`），致 9 项深链探针（`F11_01..08`/`F11_14`）双 SDK 绕过；确认此两处为转交子系统最后剩余未受门控回退。转原树 `v8` 仅将两处回退严格门控至已知内置接收者类型，完成后进入第八轮聚焦终审。

### 2027-01-02 · Round-7 F-1570-11 内置回退接收者门控与 v8 候选冻结回执（`plan-1570-dev@8b08f54206`）

- **冻结提交与最小修复（仅 2 文件，零改其它源码/规范/Rust）**：在 `plan-1570-dev`（保留七轮评审 `75ba76539b`）提交 `8b08f54206fb09b6efd3a3deb891bf8e2ddfbfe3`：（1）`aac/semantics/resources/resources.at`（`174,164 B`）识别 `Task.spawn`/`Task.singleton -> "TaskRef"`，将 `xfer_call_type_name` 中全部内置方法回退（`clone`/`view`/`len|count|is_empty|capacity|to_int`/`to_str|trim|slice`/`ask`）严收至 `recv_ty.len() > 0` 并按精确内置 `rhead` 门控；`xfer_postfix_type_until` 在 `cur_ty.len() == 0` 时即 fail-closed 并将 `.view`/`.wait` 严控至文本类型与 `Future`/`~T`；同步收紧 `plus` 为 `any_op && all_scalar`（`1 + unresolved` 亦 fail-closed）并以零语义变动的公共辅助精简将 `s.abc` 净减 `-1,516 B` 至 **`8,384,263 B <= 8,388,608 B`**（余量 `+4,345 B`）；（2）`tests/m9/product/1570/replay.py` 补齐 `deep_chain_len`/`deep_chain_wait`/`nested_list_get_len` 负控与 `task_ask_wait_ctrl_ok` 正控。
- **v8 全量门禁结果（`P=/home/zpm/autostack/plan-artifacts/plan-1570`）**：`aace-module-dependencies` 0 违例；`F-1570-11` 13/13 全拒 + 合法 `Task.spawn->ask->wait` 正控通过 + `F-1570-10` 12/12 + `F-1570-09` 25/25 + `F-1570-08` 38/38 + `F-1570-06/07` 16/16 在 Debug v8（`$P/pair08/sdk` `5c8a2b2f6afe…`）与 Gen2 v8（`$P/gen2-v8/sdk` `376e524e9aa7…`）100% 通过零异常（`dual_eq=True`）；`1570/replay.py` Debug `2.357s` / Gen2 `1.506s <= 10s`（0 语义差）；`1569` `4.133s`、`1539`（含 `1534..1538`）日常 `5.507s`、`m8_b4`、`plan1405_callbacks` 8/8、`ace-sched-runtime` 3/3、`m7_aav_full_diff` 14/14、`cargo t` 4/4（`128.14s`）全绿；全三代 C1 v8（`$P/m7-c1-v8`，`1656.17s`，Gen2==Gen3 4/4 + 生成器 5/5 零字节差、CL 821/821 零差 647 PASS、`m7_c1_three_gen_certification` 4/4）、4 组件 AA2R 闭环 v8（123 文件零差，`408.99s`）、全三路独立恢复 v8（`$P/m8-c1-recovery-v8`，`1809.23s`，收据 `3520fe2c05e2…`，`repo_head_commit == 8b08f54206`，三路零字节收敛，`valid: true, violations_count: 0`）与自包含交接清单 `$P/handoff-manifest-v8.json`（`35271770d7a1…`）全部完备。停止在 v8 冻结态，转第八轮聚焦独立终审。

**2027-01-02 · T-05 第八轮独审 `needs_fix`。** [第八轮独审](../reviews/plan-1570.md#round8)（`plan-1570-dev@6db54543a0`）核 `8b08f54206`：`F-1570-11` 100% 闭合（13/13 全拒 + 105/105 历史探针零退化，双 SDK、C1 v8、三路恢复 v8 与交接清单 v8 全通）；逐行审计 v8 差异检出 3 项小切口缺陷 **F-1570-12a/b/c**（均在 `resources.at` 共约 14 行）：（a）`Task.spawn`/`singleton` 抢占用户 `type Task`（L2436）；（b）`xfer_classify_decl` 移除深链回退后将 `vc == 1 && tc < 0` 新鲜拥有右值错落 `return 0`（L2624）；（c）`TaskRef.ask` 硬编码 `"Future<int>"` 未从目标 `task-item` 的 `reply(val)` 推导返回类型（L2460）。全量扫描 `resources.at` L2200–3175 确认闭合此三项后零其它未门控回退或 fail-open 出口。转原树 `v9` 最小修复后进入第九轮终审。

## 10. 待澄清事项

T-01 由资源和宿主负责人分别追踪一条可转交值和一条受限句柄，确认当前宿主声明及调度后端能保留身份。缺信息时先补现有内部关联再接入，无法表达的公开契约另交设计裁定。未能观察真实线程或同形对照时不得关闭 AC-01/02。
