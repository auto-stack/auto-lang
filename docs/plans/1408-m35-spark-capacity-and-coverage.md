---
plan_id: PLAN-1408
status: execution_done
feature_name: "M3.5 S5c · Spark 测试容量、排期与可迁移工作量"
author: [Codex]
created_at: 2026-12-20
updated_at: 2026-12-20
plan_revision: 1
current_step: 6
total_steps: 8
supersedes_spec_components: [docs/specs/auto-test-case/fixed-regression-baseline-and-ownership.md]
new_spec_components: []
touched_goals: []
affects: [auto-test-case]
---

# PLAN-1408 · M3.5 S5c · Spark 测试容量、排期与可迁移工作量

## 0. 变更摘要

P1。给开发者一张按任务选择测试入口和运行时段的表，并向 [1409 / D7](1409-m35-spark-defaults-and-rollback.md) 交可复算的同版成本和缺口。本轮仅立项。未预约资源、未测量、未调整并发或默认入口。

## 1. 目标

记录常见改动在 Spark 上从准备到拿到结果的时间，区分本机可独立完成的工作与仍需 Windows 或 Aunix 验收的工作。交付样本版本、口径、原始数值摘要、覆盖差集与排期建议。允许结论为有条件可用或证据不足。

## 2. 架构方案

| 责任 | 产出与消费方 |
|---|---|
| 语言仓 | 核完整固定组清单，按实测职责归类。为日常、受影响组、批量、独占计量各列入口、负责人、前置和退出条件。 |
| UI、Man 负责人 | 从各仓正式入口取得同场景记录，单列编译、工具注入、真窗和回收。不得由语言组通过推断外仓已验。 |
| Windows / Aunix | 按原职责交同源独立结果或具名未测，保留本机专属样本。 |
| S5c → D7、S5d | 交分母、运行身份、成本表、缺失原因、重测触发与原路径。工作分配与回退判定归 D7。 |

## 3. 技术栈

Cargo、nextest、现有分组驱动、Python 3、Git、GNU time 与 Linux 进程或控制组统计。授权后使用 `~/.codex/worktrees/lang-1408/auto-lang`、`plan-1408-dev`，按需配同组依赖。临时数据按仓登记在 `~/autostack/plan-artifacts/plan-1408/`，每轮新目录，冷测 target 只用本案空缓存。主检出只更新簿记。不创建树内链接。

## 4. 需求分析与背景调查

- [总览](../specs/overview.md)、[Design 83 §1、§6](../design/83-spark-native-linux-and-arm64.md)、[联合路线 S5c](../design/strategy/v06-m35-delivery-roadmap.md#s5c)、[固定组规范](../specs/auto-test-case/fixed-regression-baseline-and-ownership.md)、[Spark 指南 §8～9](../guides/m35-spark-execution.md#d-work)。规划依据为本地主线 `8eaecce28` 及后续簿记，实施时重核本地与远端差异。
- [1380](../reports/plan-1380.md) 有空缓存、复建、单点和同组测量，原任务使用 12 个构建作业。旧数据只作对照。[1393 审计](../../scripts/m35_group_audit.py) 的静态分类不能证明实跑。当前 [组表](../../scripts/test-groups.toml) 仍定义无参 `daily` 与 `ace` 集合，实际准备和执行见 [驱动](../../scripts/fixed-tests.py)。
- [1407](../reports/plan-1407.md) 的四组 48/48 与语言 1979 通过、80 失败、115 跳过属于不同集合。B10 Hello 衡量样本启动，不能代表整个开发迭代。D-1407-01/02、D-1405-01 保留至相应责任方给出关闭证据。
- 跨仓参考 [UI-277](../../../auto-ui/docs/reports/plan-277.md)、[Man 入口](../../../auto-man/README.md)、[OS-101](../../../auto-os/docs/reports/m35-linux-product-inventory.md) 和 [OS-103](../../../auto-os/docs/reports/plan-103-delivery.md)。应用分母为 29 入口、28 产品、5 款首发。ARM64 来宾的软件渲染和补库结果单列，不折成 x64 发行能力。

## 5. 详细设计

### 5.1 冻结工作量

以组名、命名用例或业务动作、目标、构建配置、来源字节、依赖锁与验收预期建立工作量表。保留原始入口和每轮唯一 ID。相同输入的多机观测共享对照键，记录各自的工具与平台差异。每次比较列相同项、仅 Spark、仅对端、排除、失败和未知。组名相同而选择集合不同须下钻到用例。T-01 在看到结果前冻结样本与自然观察区间。

| 场景 | 拟核范围 | 不能外推的边界 |
|---|---|---|
| 日常反馈 | 查看无参定义；同版测 ace-syntax、ace-lowering 的冷、热和单点变化 | 两组不能代表整个日常或 ACE |
| 实际改动 | D2 语义与降层接 AV/A2R，D3 三组，D4 按 1406 已验入口，S1 四个 Spark 组 | 真实负例、未支持 provider、跨目标样本单列 |
| UI / Man | UI 真窗与无头检查分行，Man 核本仓 CLI 和实际消费者各一项 | 非图形通过不推断真窗，其他仓的二进制不充作本版 |
| 批量和独占 | 核最近一次有效批次覆盖提交、范围、耗时、入口与到期条件；B10、真窗、来宾和重构建各列资源冲突 | 缺同版结果留空。正式压力、全仓批量仍按各自触发条件执行 |

### 5.2 测量与计算

1. 先查机器占用，记录 CPU、可用内存、交换、磁盘、图形负载、工具版本、并发配置及等待。冷、无改动、单点增量各用已声明的相同环境。注释变动仅测重编，业务变体须能改变预期且可恢复。禁止清共享缓存。受竞争污染的轮次保留并另择独占窗口复测。
2. 每轮分别列准备、发现、运行、清理、排队、传输与墙钟。内含阶段未分测时标明包含关系，禁止重复相加。记录实际启动数、终态、子检查、首次失败、重放和退出码。单进程最大 RSS、并发进程树或控制组峰值、磁盘增量与 GPU 占用分列。采不到的量写明原因。
3. 对冻结区间内每个真实任务轮次，分为 Spark 可独立完成、仍需异机、证据不足。轮次占比为可独立完成的首轮任务数除以全部首轮任务数；另列含重试的实际轮数。机时占比按同一批工作、同一参考机的已核占用秒加权。并行重叠的同机时间只算一次，未能归属的区间单列。缺权重或缺真实频次时只报覆盖子集与绝对值，不发布总体比例。重试和失败的资源消耗另计，不从总成本中抹去。
4. 输出拟新增的 `docs/reports/plan-1408.md`。按场景列样本分母、实跑交集、不可比理由、时间、机时、峰值、上次良好入口及复测条件。60 秒日常、300 秒 ACE 热测和 80%～90% 迁移比例仅作观察目标。保持测试规模、预算、平台和原判据。报告可独立重算，不能依赖收尾已删的临时文件。

### 规范增量

| ID | 拟修改路径 | 变化 | 验收 |
|---|---|---|---|
| SD-01 | docs/specs/auto-test-case/fixed-regression-baseline-and-ownership.md | 从分组与原生准入补到同版计量、不可比条件及互斥时段，原命令语义不变 | AC-01～04 |

路线另回填实测范围和缺口。不得据草案修改 `build.jobs`、组成员、平台过滤或默认开发主机。

## 6. 测试设计

命令待执行。授权后进入专树，按指南登记全新轮次 `P`，先核固定版本、目录和工具。示例以一组演示准备与实跑，其他样本按同一方法分目录，不把各组单跑之和充作联合耗时。先按指南显式设置本案材料目录及 TMPDIR。

```bash
cargo t --list
cargo t --select-only
python3 -B scripts/m35_group_audit.py --out "$P/groups.json"
cargo t ace-syntax --select-only
cargo t ace-syntax --prepare-only --out "$P/prep"
cargo t ace-syntax --run-prepared "$P/prep/prepared.json" --out "$P/run"
```

审计时先在同轮确认源码、工具、组定义和制备身份。驱动的 `source_state` 不能代替 Git 提交号。按 [1393 专测](../../scripts/tests/test_m35_group_audit.py) 的 `m35-audit-receipt/1` 结构生成 `$P/receipt.json`，绑定实测时记录的 40 位 `revision`、实测 `host.system/machine/rustc_host` 和 `run_result_path`（取 `run/results.json`，指向原始报告）。用 `python3 -B scripts/m35_group_audit.py --receipt "$P/receipt.json" --out "$P/observed.json"` 复核接受行和拒收原因。缺身份时不得事后补猜。

| 编号 | 未来验证动作 | 可复核判据 |
|---|---|---|
| V-01 | 对照 TOML、`select`、完整清单和审计五态。另给错版本、零执行和旧组定义副本 | 每组可追到原入口；变更项撤销复用，拒收副本不能提升状态。 |
| V-02 | 按 1380 以 `cargo build --locked -p ace-syntax-runtime --lib --message-format=json` 做冷/复建/可逆单点。再按上表准备与热跑 | 从 fresh/rebuilt、源码还原哈希、逐例终态与独立墙钟区分真正增量、空跑及陈旧结果。 |
| V-03 | 按 1394、1395、1406 样本核消费者，联合用 `cargo t ace-spark-platform-io ace-spark-av ace-spark-a2r ace-spark-stdlib` 的显式准备及运行形式 | 核 1078 变体 14→17→14、1085 的 42→43→42，区分能力失败与环境，完整保留平台特有行。 |
| V-04 | UI 责任仓按 277 执行 `python3 -B -m unittest discover -s scripts/tests -p 'test_spark_counter_matrix.py'` 并另取真实窗口轮次。Man 按自身 `.cargo/config.toml` 核 `cargo tc` 和 `cargo ti` 的适用性与工具准备 | 核工具绑定、实际动作与回收。缺目标环境留待验，不代签、不把 UI/Man 计入语言组。 |
| V-05 | 独立复算一个分母。设四个串行首轮占用 2、3、5、10 秒，前三个可迁、第四个专属；插入一条重复回执和一次 4 秒重试 | 去重后首轮 3/4，参考机时 10/20；实际 5 轮，重试 4 秒另列。删掉一个权重后不得继续报告总体机时比。 |
| V-06 | 对照 1396 的双方原始用例键与当前 W1/W2、UI-278、OS-102 分项。复核并发区间 [0,4) 与 [2,5) | 同机合计 5 秒；身份或负载不符的样本降为历史。覆盖表不能遗漏 x64、Windows 和未支持项。 |

若需改现有分析脚本，先记录理由与反控，按触面补 `test_m35_group_audit.py` 和 `cargo t infra-fixed`。本案不主动触发 `cargo t all`、`cargo t ace-perf` 或任何已有人执行的批次。按原台账核是否另有到期义务。

## 7. 验收标准

- AC-01 · work · V-01 冻结清单、版本、适用条件和去重规则可复算。
- AC-02 · work · V-02、03 有真实的语言构建、增量和消费者观测，记录失败与恢复。
- AC-03 · work · V-04 外仓样本可追溯，独占与常规分列，未取得必需样本时保留阻断。
- AC-04 · work · V-05、06 可还原两个比例或得出证据不足的限定结论，提交排期表给 D7。
- AC-05 · review · 独立抽一个重叠区间、一条错版及一组真实结果复算，核 SD-01。
- AC-06 · merge · 冻结后复核差额、来源身份和接收路径，归档与专属材料清理有记录。

## 8. 执行步骤

- [x] T-01 · work · 读取组表、驱动和审计输出，冻结完整分母与样本。V-01 / AC-01。
- [x] T-02 · work · 接 T-01，按 1380 复建计量和冷暖对照。V-02 / AC-02。
- [x] T-03 · work · 接 T-02，核语言和 AAC 真实消费、重放及平台差额。V-03 / AC-02。
- [x] T-04 · work · 接 T-01，与外仓按采用版本核对 UI、Man、真窗和排队，错开 T-02、03。V-04 / AC-03。
- [x] T-05 · work · 接 T-03、04，复算分母和重叠，审查批量及异机义务。V-05、06 / AC-04。
- [x] T-06 · work · 接 T-05，交报告、排期、重建命令与未迁原因，核 V-01～06 / AC-01～04。
- [ ] T-07 · review · 冻结提交独立审查原始证据与缺口。AC-05。
- [ ] T-08 · merge · 按冻结版本复验受影响并集，沉淀规范、回填路线、核守卫后清理。AC-06。

## 9. 复审记录

- 2026-12-20 · stage: new · PLAN-1408 r1 · outcome: pass（草案核对）· next: 等待用户授权。0/8。
- 2026-12-20 · stage: work · PLAN-1408 r1 · outcome: execution_done (6/8) · worktree: `/home/zpm/.codex/worktrees/lang-1408/auto-lang` (`plan-1408-dev`) · base: `e461e27a86f37af9aa86dabc74a08e7720453a97` · scope: `/home/zpm/autostack/plan-artifacts/plan-1408/auto-lang`。
  - **V-01（PASS）**：174 组（`case`:82、`nextest`:81、`python`:11；`candidate_runnable`:44、`mixed_split_required`:105、`platform_exclusive`:15、`unknown`:10）；`config_sha256=2f9da792...`、`stable_sha256=8c2a19b8...`；合法回执接收 1/0，错版/零执行/旧配置全拒收；`test_m35_group_audit.py` 7/7 PASS（30.600s）。
  - **V-02（PASS，独占 `CPU_FREE`）**：`ace-syntax-runtime --lib` cold `1.807s`（`0/9`、`269,496 KB`、`41.1 MB`）、noop `0.137s`（`9/0`）、edit `0.326s`（`8/1`，SHA 已还原）；`ace-syntax` prep `28.937s`（`2,650,068 KB`）、warm1 `2.522s` / warm2 `2.526s`（`180/180 PASS`）。
  - **V-03（PASS，独占 `CPU_FREE`）**：`ace-lowering` prep `28.710s` / run `0.735s`（`12/12 PASS`）；联合 Spark 四组 prep `181.573s` / run `93.212s`（`12+4+19+13 = 48/48 PASS`）。S3e 语料与 D4 沿已归档限定未重跑全量。
  - **V-04（PASS）**：`auto-ui` `test_spark_counter_matrix.py` 30/30 PASS（0.035s）；`auto-man` 核 `.cargo/config.toml`（Linux 实跑待专项）。真窗受会话 `9776` 锁屏限制，保留待验。
  - **V-05 / V-06（PASS）**：算术反控 `3/4`、`10/20`、重试 `4s` 单列、缺 `r4` 权重拒绝总体机时比；重叠 `[0,4)∪[2,5)=5s`。因缺同版 Windows/Aunix 全权重，不发布总体 80%～90% 迁移比例。
  - **产出**：`docs/reports/plan-1408.md`、SD-01（`docs/specs/auto-test-case/fixed-regression-baseline-and-ownership.md`）。未修改脚本或 `build.jobs`，未触发 `cargo t all` / `ace-perf`。next: T-07 独立复审。

## 10. 待澄清事项

T-01 由各入口负责人确认真实运行区间和可比输入。T-04 由 UI、Man 提供实际窗口和消费者范围。缺同版 Windows 或 Aunix 数据时按绝对成本报告，D7 保留该项原入口。不得仅因排队或性能不符预期缩小样本。
