---
plan_id: PLAN-1380
status: archived
feature_name: M3.5 S0b · 原生编译、测试成本与并发容量
author: [Codex]
created_at: 2026-12-17
updated_at: 2026-12-18
plan_revision: 1
supersedes_spec_components: [docs/specs/auto-test-case/ace-regular-test-budget.md, docs/specs/auto-test-case/fixed-regression-baseline-and-ownership.md]
new_spec_components: []
touched_goals: [v06-m35-s0b, spark-build-and-test-cost]
affects: [auto-test-case]
current_step: 7
total_steps: 7
---

# [PLAN-1380] M3.5 S0b · 原生编译、测试成本与并发容量

## 0. 变更摘要

量化 Spark 的清洁构建、无修改构建、单点增量、测试准备与热测。给出单个和多个开发任务能共存的实测建议。

## 1. 目标

按每轮相同源码与测试集合比较时间、峰值和磁盘成本。交最先可迁移的工作清单与并发建议，明确不具可比性的结果。

## 2. 架构方案

以 `ace-syntax` 作为无需完整 AC 工具的首个测量对象。底层编译阶段与 `cargo t` 的准备、执行分别计时。按同版固定组对账成功与排除。逐步接入后继实际支持的目标，不能把首批小组当完整 ACE。

## 3. 技术栈

Bash、GNU time 或同等计量、Cargo、nextest、固定测试驱动。 [执行指南](../../guides/m35-spark-execution.md)给出证据目录和命令包装。所有拟增入口在完成对应任务前保持未执行。

## 4. 需求分析与背景调查

依据 [v0.6 总路线](../../roadmap-v0.6.md#v06-m35)、[Design 83](../../design/83-spark-native-linux-and-arm64.md#delivery)、[S0b 排期](../../design/strategy/v06-m35-delivery-roadmap.md#s0b)、[规范总览](../../specs/overview.md)和[Q1 历史交付](../../reports/q1-tests.md)、[普通组预算](../../specs/auto-test-case/ace-regular-test-budget.md)。规划基面 auto-lang `b18d7d97e5`，采用时重新核对。

Q1 原 Windows 热测 756.815 秒与 300 秒目标相差 456.815 秒。测试和代码仍在演进。该值只作历史参考。`scripts/test-groups.toml` 的 ace-syntax 覆盖四个语法包，build.jobs=12 不是 Spark 已验并发。

**接手条件**　先接 1379 的工具与源码清单。有可运行命令即可量编译，完整组需 1381 提供可用入口。1381 无需等待本案最终结果。本案不改调度器、超时、固定组或测试样本。 按[共享文件分工](../../design/strategy/v06-m35-delivery-roadmap.md#writers)交接。用户已批准规划，实施分派后仅改 auto-lang 本案范围。外仓依赖按实际采用提交只读核对，需改动时交责任仓。

## 5. 详细设计

### 5.1 固定控制变量

记录提交、编译器、锁、CPU 可用数、内存与磁盘、GPU 负载、缓存策略、编译任务数和 nextest 并发。对照以下四类。首次准备有依赖下载时分列网络时间，预取后使用同样缓存规则。严禁删除共享 target 来模拟冷构建。

| 场景 | 实施与观测 |
|---|---|
| 冷构建 | 新的本案专属 target，记录空目录与本地依赖缓存状态。按 §6 同一命令建语法包。 |
| 无改动 | 原 target 立即重跑，核重编包数量和产物新鲜度。 |
| 增量 | 仅在无其他修改的专树对 `crates/syntax-runtime/src/lib.rs` 添加一行可辨注释，记录前后哈希和重编集合。只恢复自己该行，核字节与原件相同。说明这是文件变化成本，不能代表大范围语义修改。 |
| 热测 | 恢复干净源码后按 1381 实际验证的同组入口准备一次，同一 manifest 在不同输出目录重放。记录实际测试名哈希、数量、首败和清理。 |

### 5.2 找可承担的负载

先取空闲时一个任务，用较低并发与仓库默认配置对照。保持一种变量不变再换另一种。以可用 CPU、磁盘余量和内存压力为约束。多任务场景只使用已批准的独立作业或协调观测其他计划的资源汇总，禁止重复开同一计划的树或同时跑整套。发生交换、磁盘接近登记上限、持续排队或真实超时则暂停加压，先查占用和收尾。不结束其他任务。

每组保留原始样本，建议同一热配置至少复跑一次以辨别冷启动。若只有单次数据，标明不确定性。记录墙钟、CPU 时间、可用内存最低值、峰值 RSS、页故障、磁盘占用变化、准备/执行/清理。GNU time 的进程峰值不可当作并发全树总峰值，系统总内存变化也需注明其他任务。缺工具时标明替代计量的范围。

**下游交接**　交 1381 的计量建议、UI-263 的独占时段与 S5c 的复验模板。把正常开发与迁移试算、目标与实测分别列示。 合入后同步[联合排期](../../design/strategy/v06-m35-delivery-roadmap.md#s0b)的状态、提交和归档入口。

### 规范增量

下列是拟沉淀内容。review 核实交付范围后才填写前置元数据。仅补实测而未改变合同的部分记原因，不用规划结果替代当前事实。

| delta_id | add/modify/retire | target | before/after | rationale | acceptance IDs |
|---|---|---|---|---|---|
| SD-01 | modify | `docs/specs/auto-test-case/ace-regular-test-budget.md` | 增加独立机器的基线口径与实际适用范围 | 避免混用旧预算结果 | AC-01、AC-02 |
| SD-02 | modify | `docs/specs/auto-test-case/fixed-regression-baseline-and-ownership.md` | 补同组对照与环境负载记录方式 | 保持组覆盖 | AC-03 |

## 6. 测试设计

**全部待执行。** work 逐项给出正反控和原始结果，review 独立核对，merge 验冻结输入与实际影响并集。所有计量都注明平台、准备、发现、运行和清理范围。

| ID | 输入与路径 | 预期及能识别的错误 | 验收 |
|---|---|---|---|
| V-01 | 空 target 与同目录无改动 | 分别报告真实编译与新鲜度，路径不同的结果不可冒充热样本 | AC-01 |
| V-02 | 单文件改动与恢复 | 记录受影响包和重编时间，恢复后文件与基线同哈希 | AC-01 |
| V-03 | 固定组准备和同版重复运行 | 选中测试名与数量守恒。零命中或漏组不能参与比较 | AC-02 |
| V-04 | 少一项测试的结果副本、改工具摘要和改变并发 | 前两者拒绝合并统计，第三项单独列配置 | AC-02 |
| V-05 | 一任务与安全的并行场景 | 按真实负载给建议，记录未测规模、资源限度和重验触发条件 | AC-03 |

### 操作顺序

在获准的 Spark 原生 Bash 会话、本案专树根目录，先按[指南 §1](../../guides/m35-spark-execution.md)设置已登记的 `M35_SCOPE`、`PLAN_NO=1380` 与新一轮 `RUN_ID`，执行初始化段定义 `P` 和 `run_m35`。以下要求 GNU time 可用。`CARGO_TARGET_DIR` 仅用于编译对比阶段。若会话已有 target 设置先记录，单独子 shell 中覆盖。

```bash
test -x /usr/bin/time
run_m35 compiler rustc -vV
run_m35 groups python3 -B scripts/fixed-tests.py ace-syntax --select-only
(
  export CARGO_TARGET_DIR="$P/cold-target"
  test ! -e "$CARGO_TARGET_DIR"
  run_m35 cold /usr/bin/time -v -o "$P/cold.time" cargo build --locked -p ace-syntax-runtime --lib --message-format=json
  run_m35 same /usr/bin/time -v -o "$P/same.time" cargo build --locked -p ace-syntax-runtime --lib --message-format=json
  run_m35 size du -sk "$CARGO_TARGET_DIR"
)
run_m35 prep /usr/bin/time -v -o "$P/prep.time" cargo t ace-syntax --prepare-only --out "$P/prepared"
for i in 1 2; do
  run_m35 "warm-$i" /usr/bin/time -v -o "$P/warm-$i.time" cargo t ace-syntax --run-prepared "$P/prepared/prepared.json" --out "$P/test-$i"
done
```

增量轮在同一专用 target 再做一次 §5 的单点改动，重用 build 命令但更换输出名。比较 JSON compiler-artifact 的 fresh 与有效包集合。若 nextest 或包装入口被阻断，先交首错给 1381，恢复后补测。正式性能组不在这些命令中。保留原 Windows 测试门，不跑全仓来填空。

按[指南 §2](../../guides/m35-spark-execution.md#groups)核本次适用固定组。原生入口未就绪时保留诊断，不用选组或编译成功代替实跑。 Windows 只验自身与获准交叉制备，不在 Windows 或 WSL 执行 Linux 用例。

## 7. 验收标准

| ID | owner_stage | 通过条件 |
|---|---|---|
| AC-01 | work | V-01、02 工程输入可复核，三类构建成本独立，修改已复原。 |
| AC-02 | work | V-03、04 真实热测与准备独立记账，三个错误混算控制可检出。 |
| AC-03 | work | V-05 并发建议有实测上限与不适用条件，未承诺未经测试的收益。 |
| AC-04 | review | 核测试集合、缓存身份、RSS 量纲、错误样本及是否有隐含预热。 |
| AC-05 | merge | 冻结基线与可重建命令交 S5c。核十号批量触发，既有压力预算不变。 |

## 8. 执行步骤

一案一树，预定 `plan-1380-dev`。分组参考 `D:/autostack/.wt/lang-1380/auto-lang` 或宿主已关联的本案专树，Spark 采用经核实的对应原生检出。已有实施树不重复创建。主检出维护本文件。登记 `D:/autostack/plan-artifacts/plan-1380/` 与远端实际路径，区分仓名，沿用下列任务 ID。

- [x] T-01 · work · 接 1379，锁定硬件、工具、取样集合及独占时段（V-01，AC-01）。
- [x] T-02 · work · 接 T-01，采三类构建、磁盘与重编集合，恢复文件（V-01、02，AC-01）。
- [x] T-03 · work · 接 T-02 和 1381 可用小组，核准备、热测与逐项发现（V-03，AC-02）。
- [x] T-04 · work · 接 T-03，构造错集合对照并测资源允许的并发，排除干扰（V-04、05，AC-02、03）。
- [x] T-05 · work · 接 T-04，出可迁移清单、建议起始配置和 S5c 重测条件（V-05，AC-03）。
- [x] T-06 · review · 接 T-01～05。独立复核 AC-01～04、从输入到真实消费者的证据、反控、平台排除、警告与遗漏。失败退回对应工作项，记录复审提交和 SD 结论。
- [x] T-07 · merge · 接 T-06。按 AC-05 验冻结并集、核合入身份及下游接收，沉淀规范、修归档链接、对账材料和受保护工作树，按本仓守卫与批量台账办理。本案是十号交付点。由主检出按上次覆盖提交错峰安排单实例批次，不能由 Spark 计量替代。

## 9. 复审记录

2026-12-17 · stage: new · PLAN-1380 r1 · outcome: pass · next: work（T-01 等 1379 首个真实构建）。仅完成规划核查，未连接 Spark，未执行产品测试。按[指南 §4](../../guides/m35-spark-execution.md)记录后续任务和未验项。

2026-12-18 · stage: review & merge · PLAN-1380 · outcome: archived（基面 `e71e4827f`，零产品代码变更，报告 [plan-1380](../../reports/plan-1380.md)）。
- **T-01..T-05 独占计量汇总（`1380-r01`）**：
  - 主机与锁：DGX Spark 20 核 / 130.67 GB RAM（可用 `52.78 GB`）/ `RUSTC_WRAPPER=unset` / `[build] jobs = 12` / `rustc 1.100.1` / `Cargo.lock` SHA-256 `f5eecabe5c...`。
  - `V-01`/`V-02`（`ace-syntax-runtime --lib` 隔离 `$P/cold-target`，占用 `40,068 KB`）：`cold` `0:01.76`（`fresh=0 / rebuilt=9`, RSS `274,276 KB`）、`same` `0:00.11`（`fresh=9 / rebuilt=0`）、`inc` `0:00.28`（仅重编 `syntax-runtime` 1 crate，`crates/syntax-runtime/src/lib.rs` 前后还原同哈希 `af3e84de...`）。
  - `V-03`（`ace-syntax` 175 tests）：`--prepare-only` `Preparation: 30.164s`（`0:30.50`, RSS `2,707,604 KB`）；`warm-1` `2.207s`（`0:02.40`）、`warm-2` `2.202s`（`0:02.43`），两轮均 `175/175 PASS`、选中集摘要一致（`b2fe18e61fb0a0c6`）、`target/test-groups/active` 无残留。另单独记录 Spark 4 原生组并集：`spark_prep` `178.124s`、`spark_warm` `91.865s`（`48/48 PASS`）；`infra-fixed` `4.044s`（`132/132 PASS`）。
  - `V-04`/`V-05`（负控与并发）：副本缺项 `175 vs 174` 与篡改 `config_sha256` 均拒收；`-j 4/8/12/20` 分列计量（`0:01.86 / 0:01.77 / 0:01.72 / 0:01.76`）。建议 Spark 维持默认 `build.jobs = 12`、同刻单重编译任务，`/usr/bin/time -v` Max RSS 仅代表单进程峰值。
- **规范、十号批量边界与清理**：`SD-01` 沉淀至 [ace-regular-test-budget.md](../../specs/auto-test-case/ace-regular-test-budget.md)、`SD-02` 沉淀至 [fixed-regression-baseline-and-ownership.md](../../specs/auto-test-case/fixed-regression-baseline-and-ownership.md)、路线图同步 `#s0b`；十号全量 `cargo t all`（含 Windows 组）留归 Windows 主检出单实例错峰执行（2026-11-14 裁定）；`plan-artifacts/plan-1380` 已删除，`.wt/lang-1380/{auto-lang,auto-down}` 经 `scripts/check-junctions.sh` 检查 clean 后连同 `plan-1380-dev` 一并移除。

## 10. 待澄清事项

并发只按可用窗口和机器负责人给出的上限探索。若无多任务窗口，保留单任务结论和待测项，禁止凭核心数给出已验证容量。
