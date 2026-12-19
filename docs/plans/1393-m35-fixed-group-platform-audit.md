---
plan_id: PLAN-1393
status: drafting
feature_name: M3.5 D1 · 固定测试组平台依赖与可迁移清单
author: [Codex]
created_at: 2026-12-19
updated_at: 2026-12-19
plan_revision: 1
supersedes_spec_components: []
new_spec_components: []
touched_goals: []
affects: [auto-test-case]
current_step: 0
total_steps: 7
---

# [PLAN-1393] M3.5 D1 · 固定测试组平台依赖与可迁移清单

## 0. 变更摘要

**主开发机　DGX Spark · Linux ARM64。** 可立即开始，与 1392 并行。只在 Windows 核该机适用的组及条件。先给 1394、1395、1396 交试点清单，再补齐所有固定组。

## 1. 目标

对语言仓固定组建立可重建的静态分母，分清可直接实跑、混合平台、仅 Windows、仅专用 Linux 和缺证。验证每一条推荐入口有对应证据。无需在 Spark 盲跑全量。

## 2. 架构方案

读取现有固定组配置，复用现有选择器并附人工核查依据。独立审计脚本输出可比较的结果。生产调度仍以原 TOML 与驱动为准。脚本只读，不调用测试或构建。

## 3. 技术栈

Python 3.11+ 标准库、tomllib、unittest、nextest 固定组、Case 原入口，Git 版本和 SHA-256。

## 4. 需求分析与背景调查

依据 [D 路线](../design/strategy/v06-m35-delivery-roadmap.md#d1)、[主机判定](../design/83-spark-native-linux-and-arm64.md#spark-first)、[执行指南](../guides/m35-spark-execution.md#d-work)及[规范总览](../specs/overview.md)。规划基面为 auto-lang `8a3944214c`，开工先核主检出最新计划、实际采用提交及依赖，不能把规划时版本当执行结果。

[固定组所有权](../specs/auto-test-case/fixed-regression-baseline-and-ownership.md)、[1381](../reports/plan-1381.md)、[1380](../reports/plan-1380.md)交付当前入口与初步计量。规划时 `scripts/test-groups.toml` 有 173 个 group（nextest 80、case 82、python 11），另有 sets.ace 和默认 daily。开工按采用提交重算，不能把 173 写成永久常量。`--list` 还显示集合别名。`all`、`ace` 和测试默认范围互不等同。

重点核 `scripts/fixed-tests.py` 的 configuration、select、invocations、case_inventory、run_case、prepare_plan、execute_plan，`scripts/test-governance/prepare_tools.py`、nextest 配置和实际 Cargo 测试源码。混合组里即使一个用例通过，也可能有 Windows 条件排除了其余用例。

用户批准 D 路线和本批立项。分派执行后只写 auto-lang 的本案文件。主检出维护计划，其他仓只读。

## 5. 详细设计

### 5.1 分母与分类

拟增 `scripts/m35_group_audit.py` 与 `scripts/tests/test_m35_group_audit.py`，先查有无等价实现。以 TOML 原生 name 为主键，集合与默认入口单列，逐组保留 runner、domain、workspace、包或文件、表达式、工具、超时、all 属性和 ignore 条件。静态读取优先复用 configuration/select，若导入带副作用则以静态解析加原驱动对照。禁止调用构建、自动发现或改写原组。产物附配置和脚本版本、来源行、相对路径、主办仓与下游负责人。

每组分别记录 host、target、执行机、条件与证据等级。区分“候选可跑”“同版已实跑”“混合需分端”“专属平台”“未知”。静态候选与实测分开。每个明确受限项给源码位置和原因。核 cfg、运行时 if、真实工具、MSVC/PE、动态库、图形、服务、目标 triple、宿主路径及条件提前返回。未知输出缺口及下一步，禁止靠名字自动判绿。平台限定测试保留原范围，不能统一忽略。

### 5.2 优先交付三份切片

1. D2 核 ace-syntax、ace-semantics、ace-lowering、ace-source、ace-av 与四个 ace-spark-* 的工具差异，标出 AV/A2R 原生子集和未覆盖的通用消费者。
2. D3 核 ace-aac、ace-aac-host、ace-aac-bridge、ace-aac-syntax、ace-aac-incremental、ace-aac-gen1、case-aac-gen1-language-parity。区分编译可用、用例实际出现和需 Windows 预制件。
3. D6 只推荐有准确 Windows 调用身份与真实原生验证的最小集合。用 ace-syntax 首发，区分原始组与 aggregate alias。D6 自行审定允许项，报告不能直接变成运行许可。

### 5.3 验证与维护

输出按 name 排序，稳定字段与机器、时间、绝对路径等观察值分列。审计目录不进入 Git。表的复建命令和未迁类别可沉淀到既有规范。比较两个版本时明确新增、删除、改工具和改平台的组，旧证据只在来源与输入不变时沿用。试点真实执行至少覆盖一项通用正控和一项 Spark 专属正控，再以真实 Windows 专属源码核排除。Case、Python、nextest 各检查一条真实调用定义。找不到适用实跑环境则保留未知及责任方，不运行有副作用的自动发现。

### 规范增量

| delta_id | add/modify/retire | target | before/after | rationale | acceptance IDs |
|---|---|---|---|---|---|
| SD-01 | modify | `docs/specs/auto-test-case/fixed-regression-baseline-and-ownership.md` | 补固定组平台审计入口、分类证据和失效条件 | 防止静态推断替代测试 | AC-01～03 |

设计与排期单列维护。实测后由本案负责人回填 [D 线](../design/strategy/v06-m35-delivery-roadmap.md#d1) 的状态、采用入口、版本和限制。正式采用或归档时再改链接，不能代签上游或其他平台。

## 6. 测试设计

**全部待执行。** 下表的预期来自既有合同或独立样本。拟增脚本在实现前不可用。留存首次失败、修复及重放，不以选中、零发现、未执行或条件排除代替通过。

| ID | 输入或操作 | 可核预期与反控 | 验收 |
|---|---|---|---|
| V-01 | 配置与集合 | 每个 TOML group 唯一出现，默认、ace 和 all 展开对照原选择器，别名不占分母 | AC-01 |
| V-02 | 混合与未知 | cfg Windows 片段和手动条件保留，删掉工具来源的副本变成待核，不自动推荐 | AC-02 |
| V-03 | 错误与确定性 | 重复组、非法 runner、越界 workspace 和丢一组逐项拒绝；同版两次稳定字段相同 | AC-01 |
| V-04 | 实跑与假绿 | 通用和 Spark 原生均有真实终态。给仅 --select-only、空例、错版本回执均不能升级为已验 | AC-02 |
| V-05 | 三份切片 | D2/D3/D6 拿到可复建版本及具体限制，旧 Windows 和 Spark 结果分别标注 | AC-03 |
| V-06 | 变化对照 | 在副本新增、删除组和修改工具依赖，差异可定位，变更项撤销原推荐 | AC-03 |

### 执行与复核

在 Spark 原生 Bash 的本案专树执行，建议组内 `.wt/lang-1393/auto-lang`。按[指南 §1](../guides/m35-spark-execution.md)登记材料根，设置 `PLAN_NO=1393`、`M35_SCOPE` 和新 `RUN_ID`，初始化 `$P` 及 `run_m35`。Windows 对照在该机同一候选的干净验证树执行，材料归本计划对应仓，不能在 Windows 运行 Linux 或 WSL 用例。

下列为拟定审计 CLI，D1 实现后执行。`--out` 为本案新文件，禁止覆盖。始终在专树根用原选择器交叉核对。

```bash
python3 -B scripts/fixed-tests.py --list > "$P/groups.txt"
python3 -B scripts/fixed-tests.py ace-syntax ace-spark-av --select-only > "$P/select.json"
python3 -B scripts/fixed-tests.py case-aac-gen1-language-parity --select-only > "$P/gen1.json"
python3 -B scripts/m35_group_audit.py --out "$P/inventory.json"
python3 -B -m unittest discover -s scripts/tests -p 'test_m35_group_audit.py' -v
cargo t ace-syntax ace-spark-av --out "$P/probes"
```

Case 选择结果用 stdout，不对该选择传 --out。若原工具不能合并运行，保留首败后分组用新目录。核 `select` 在 Windows 对 daily-core 的追加与 Spark 的差异。Windows 复核 D0 的同版 ace-syntax 证据。审计专测中用替身证明静态模式不会启动 Cargo，禁止抹掉原组告警与截止。若实际改动原驱动或其配置，再核 `cargo t infra-fixed` 和被改组。

记录实际命令、完整提交、源码和配置摘要、宿主与目标、实跑键、发现与执行数、首次红、跳过、用时、清理和退出。重负载、批量测试及真实桌面互斥，优先复用同身份已验结果。固定组如有内部 check 或条件过滤，逐层核对。禁止为节省时间降低原样本、需求或预期。

## 7. 验收标准

| ID | 责任 | 通过条件 |
|---|---|---|
| AC-01 | work | V-01、03 分母无漏、无重，可重建。 |
| AC-02 | work | V-02、04 静态与实跑身份分明，有能检出误判的反例。 |
| AC-03 | work | V-05、06 三份切片可消费，新增/失效项可追。 |
| AC-04 | review | 独立复算三类 runner 各一组并核一个条件空集和错误证据。 |
| AC-05 | merge | 冻结审计工具和测试，在原单一分组来源下交规范与回退说明。 |

## 8. 执行步骤

预定 `plan-1393-dev`，一案一实施树，复用已有获准树。禁止目录链接。另一端只验冻结候选。任务系统如有沿用以下 ID，逐项记录执行人、采用提交和证据。实施、独立复审、合入依次交接。

- [ ] T-01 · work · 核 Git、清单及 selection，作为独立预期先列三份切片（V-01，AC-01）。
- [ ] T-02 · work · 接 T-01。实现静态清点及配置错误专测，不改入口（V-01、03，AC-01）。
- [ ] T-03 · work · 接 T-02。逐组标平台依据、工具与混合面，先交 D2/D3/D6 具名切片（V-02、05，AC-02、03）。
- [ ] T-04 · work · 接 T-03。在专树实跑两组，接 Windows 回执，补空集和假绿控制（V-04，AC-02）。
- [ ] T-05 · work · 接 T-04。全表对账，做版本增删与失效对照，交更新步骤（V-05、06，AC-03）。
- [ ] T-06 · review · 接 T-01～05。独立按 AC-01～04 对实际差异、原始输出和反控复审，检查漏项、跨机身份、格式、告警与规范影响。缺项退回对应任务，§9 记录 reviewer 和冻结提交。
- [ ] T-07 · merge · 接 T-06。按 AC-05 核最终并集、回退与采用入口，沉淀已核规范，修归档链接。对账各机材料、仅保留具名未决项，按仓守卫清理工作树与分支。

## 9. 复审记录

2026-12-19 · stage: new · PLAN-1393 r1 · outcome: pass · next: work（T-01）。依据用户批准的 Spark First 分工及本案 §4～8 立项。仅完成静态规划核查。产品实测、跨机交接和独立复审均待执行。

## 10. 待澄清事项

遇到运行时生成的工具列表或无法静态确定的条件，交相应 runner 维护人，保留未知。若组定义改变，按实际版本重算并通知 D2/D3/D6，不强行维持旧数字。
