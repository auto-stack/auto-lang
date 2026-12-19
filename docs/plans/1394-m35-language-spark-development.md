---
plan_id: PLAN-1394
status: drafting
feature_name: M3.5 D2 · 通用语言开发与 AV、A2R 消费验证
author: [Codex]
created_at: 2026-12-19
updated_at: 2026-12-19
plan_revision: 1
supersedes_spec_components: []
new_spec_components: []
touched_goals: []
affects: [auto-test-case, auto-av, auto-a2r]
current_step: 0
total_steps: 7
---

# [PLAN-1394] M3.5 D2 · 通用语言开发与 AV、A2R 消费验证

## 0. 变更摘要

**主开发机　DGX Spark · Linux ARM64。** 先读取 1393 的通用组切片和 1392 回签约定。与 1395 并行。Windows 核同版共享层。Aunix 只接原 x86 目标义务，保留 1377 已登记失败。

## 1. 目标

在 Spark 走通一次从源码修改、语义与降层反馈到 AV 执行及 A2R 真编译的迭代。给出可直接采用的日常命令、需要双机验证的边界和失败时恢复原入口的方法。保持原组覆盖和 Q0 口径。

## 2. 架构方案

用现有固定组分别承担共享前端与实际消费者。先核现有测试，再补缺少的原生可移植断言。每一处变更对照修前、变体、恢复三组输入。允许准备一次后重放同配置，输入变更必须重新核身份。

## 3. 技术栈

Rust 工作区、cargo-nextest、Auto Case、AV worker、A2R worker、原生 rustc 和 readelf。复用 1383 已建立的 Linux AArch64 入口。

## 4. 需求分析与背景调查

依据 [D 路线](../design/strategy/v06-m35-delivery-roadmap.md#d2)、[主机判定](../design/83-spark-native-linux-and-arm64.md#spark-first)、[执行指南](../guides/m35-spark-execution.md#d-work)及[规范总览](../specs/overview.md)。规划基面为 auto-lang `8a3944214c`，开工先核主检出最新计划、实际采用提交及依赖，不能把规划时版本当执行结果。

[1383 交付](../reports/plan-1383.md)、[语言矩阵](../specs/auto-test-case/language-feature-matrix.md)、[AV 语义](../specs/auto-av/language-parity.md)和 [D1](archive/1393-m35-fixed-group-platform-audit.md)是起点。两份 `spark_parity_1383.rs` 分别位于 `crates/av/tests/` 与 `crates/a2x-worker/tests/`。已有 1078 变体、1085 兄弟模块、1365 和 1090 及错误 ELF 控制，不复制这些测试。

ace-source 与 ace-av 会拉入 mn、运行库和 provider，不能仅凭编译依赖都在 Rust 工作区就当作 Linux 已支持。首批只验证下列候选，扩展按 D1 实际结论。1392/1393 阶段输入可提前交付，签收前复核最终版本。

用户批准 D 路线和本批立项。分派执行后只写 auto-lang 的本案文件。主检出维护计划，其他仓只读。

## 5. 详细设计

### 5.1 共享层选择

核 `scripts/test-groups.toml` 的 ace-syntax、ace-semantics、ace-lowering 具体包和表达式。分别记录语法、类型与诊断、HIR 到 MIR 的真实代表测试，回查 Rust 模块和命令。记录每组发现、执行、忽略、平台排除和未预期失败。确认真实执行机是 ARM64，独立目标目录可重建。

发现 Windows 专有路径时先定位 cfg、后缀、路径、权限、工具发现或真正 ABI 依赖。仅修可移植层和必要测试夹具。需要混合分组时，先证明原选择范围，再加显式 Linux 子入口、注册 tests 和非零见证，保留 Windows 原组；保持 all、daily、ace、perf 范围和原限制。不得利用跳过使同名组变绿。若入口本来可用，交接可重建的原组及证据即可。

### 5.2 两条消费路径

- 用 `spark_1383_av_1078_aba_distinguishes_values` 及 A2R 对应测试核 14、改变表达式后 17、旧预期拒绝及恢复。看真实源、worker 请求、变体摘要和独立预期，不把缓存命中当实际执行。
- 核 1085 兄弟文件 `lib.at` 与入口共同参与。先得到 42，移走副本中的兄弟文件必须在正确阶段失败，恢复同版后再验。审查同一次调用的多文件清单，缺消费断言时在现有对应测试补最小反例。
- AV 检查真实 worker 的 AArch64 ELF 与语言结果；A2R 同时检查发射文件、rustc 调用、生成物架构及该进程的实际输出。错架构或缺 worker 在执行前拒绝；CTE 拒绝和捕获的已有控制保留。只算实际跑过的原生子集。直接 AC 的 ARM64 等价性由 S3e 证明。

### 5.3 一次完整开发演练

每个阶段选一份可逆源输入副本，先保留旧预期触发失败，再引入独立复算的正确变体预期，恢复原件后复核摘要和结果。若已有 A/B/A 测试满足要求直接引用。核新鲜度规则，不能依赖改写 prepared 清单或手工替换 worker。分别计首次准备、增量反馈、运行与清理，注明配置和机器负载。向 D7 交推荐组、原入口、适用面及恢复方法。

### 规范增量

| delta_id | add/modify/retire | target | before/after | rationale | acceptance IDs |
|---|---|---|---|---|---|
| SD-01 | modify | `docs/specs/auto-test-case/fixed-regression-baseline-and-ownership.md` | 从 S1 原生样本到已核的共享层与消费者组合 | 明确每阶段最小有效反馈和 Windows 义务 | AC-01～03 |

只补开发入口时不改变语言或 ABI 规范。涉及语言语义偏差先交原 owner 复核，不能直接改语料预期。

设计与排期单列维护。实测后由本案负责人回填 [D 线](../design/strategy/v06-m35-delivery-roadmap.md#d2) 的状态、采用入口、版本和限制。正式采用或归档时再改链接，不能代签上游或其他平台。

## 6. 测试设计

**全部待执行。** 下表的预期来自既有合同或独立样本。拟增脚本在实现前不可用。留存首次失败、修复及重放，不以选中、零发现、未执行或条件排除代替通过。

| ID | 输入或操作 | 可核预期与反控 | 验收 |
|---|---|---|---|
| V-01 | 共享层基线 | 每组有实际代表用例与终态；仅选中和条件空组不能采用 | AC-01 |
| V-02 | 1078 及变体 | AV 取真实值，A2R 执行生成物。变体配旧预期失败，修正副本并恢复正本通过 | AC-02 |
| V-03 | 1085 多文件 | 原值 42、缺兄弟模块失败、恢复再通过，核两端来源和错误阶段 | AC-02 |
| V-04 | 错件和陈旧准备 | 错 runner/ELF 或配置摘要副本被拒，无隐式重编掩盖；有效准备仍能重放 | AC-02 |
| V-05 | 跨机回归与回退 | 同版 Windows 受影响原组有真实结果，Linux 专属项分列；恢复原入口和分母可查 | AC-03 |

### 执行与复核

在 Spark 原生 Bash 的本案专树执行，建议组内 `.wt/lang-1394/auto-lang`。按[指南 §1](../guides/m35-spark-execution.md)登记材料根，设置 `PLAN_NO=1394`、`M35_SCOPE` 和新 `RUN_ID`，初始化 `$P` 及 `run_m35`。Windows 对照在该机同一候选的干净验证树执行，材料归本计划对应仓，不能在 Windows 运行 Linux 或 WSL 用例。

先分别取选择结果；遇到已知混合平台组，先核 D1 的具名可运行部分，不盲目跑 Windows 专属工具。按实际有效组执行下列原生步骤。

```bash
python3 -B scripts/fixed-tests.py ace-syntax ace-semantics ace-lowering --select-only > "$P/frontend.json"
python3 -B scripts/fixed-tests.py ace-spark-av ace-spark-a2r --select-only > "$P/consumers.json"
cargo t ace-syntax ace-semantics ace-lowering --out "$P/frontend"
cargo t ace-spark-av ace-spark-a2r --prepare-only --out "$P/prep"
cargo t --run-prepared "$P/prep/prepared.json" --out "$P/run1"
```

用 `scripts/fixed-tests.py::verify_prepared` 核当前版本的绑定字段。坏副本只改一处已校验字段，核拒绝原因；正本用另一新目录。按实际触面核 1365、1090 和下游。Windows 用 1392/1396 办理共享组核验，不运行 ace-spark-*。共用组件修改须显式选择原 Windows 消费者；如改组驱动再验 infra-fixed。禁止声称替代全量 ACE。

记录实际命令、完整提交、源码和配置摘要、宿主与目标、实跑键、发现与执行数、首次红、跳过、用时、清理和退出。重负载、批量测试及真实桌面互斥，优先复用同身份已验结果。固定组如有内部 check 或条件过滤，逐层核对。禁止为节省时间降低原样本、需求或预期。

## 7. 验收标准

| ID | 责任 | 通过条件 |
|---|---|---|
| AC-01 | work | V-01 共享前端、语义、降层均有明确可用入口和原分母对照。 |
| AC-02 | work | V-02～04 两端真实消费、错误区分和恢复可复验。 |
| AC-03 | work | V-05 Windows 回执、迁移限度、原路径和耗时齐全。 |
| AC-04 | review | 独立追到一处源码、一份 worker 请求及真实 A2R ELF；重放一个缺文件或错预期控制。 |
| AC-05 | merge | 最终适用组与受影响消费者通过，指南可重建，原组范围及日常预算声明保持。 |

## 8. 执行步骤

预定 `plan-1394-dev`，一案一实施树，复用已有获准树。禁止目录链接。另一端只验冻结候选。任务系统如有沿用以下 ID，逐项记录执行人、采用提交和证据。实施、独立复审、合入依次交接。

- [ ] T-01 · work · 核 D0/D1 采用身份及三组选择，交差额与原命令（V-01，AC-01）。
- [ ] T-02 · work · 接 T-01。实跑三组并针对平台误假设修最小改动，核无静默缩减（V-01，AC-01）。
- [ ] T-03 · work · 接 T-01。复用两端 1383 夹具，查 1078 变体、1085 模块和真实事件，有缺口再补（V-02、03，AC-02）。
- [ ] T-04 · work · 接 T-02、03。验真实 ELF 与陈旧准备拒绝、恢复及增量成本（V-04，AC-02）。
- [ ] T-05 · work · 接 T-04。按冻结影响送 Windows、核同版回执，交 D7 与 S5c（V-05，AC-03）。
- [ ] T-06 · review · 接 T-01～05。独立按 AC-01～04 对实际差异、原始输出和反控复审，检查漏项、跨机身份、格式、告警与规范影响。缺项退回对应任务，§9 记录 reviewer 和冻结提交。
- [ ] T-07 · merge · 接 T-06。按 AC-05 核最终并集、回退与采用入口，沉淀已核规范，修归档链接。对账各机材料、仅保留具名未决项，按仓守卫清理工作树与分支。

## 9. 复审记录

2026-12-19 · stage: new · PLAN-1394 r1 · outcome: pass · next: work（T-01）。依据用户批准的 Spark First 分工及本案 §4～8 立项。仅完成静态规划核查。产品实测、跨机交接和独立复审均待执行。

## 10. 待澄清事项

若发现共享改动依赖未提供的 native 服务，记录最小失败并交 S3 或 S4；该路径不可宣称已迁。原 Windows 或 Aunix 失败沿原计划登记，未取得必要消费者证据时保留对应 AC 待验。
