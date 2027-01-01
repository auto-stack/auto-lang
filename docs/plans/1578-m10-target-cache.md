---
plan_id: PLAN-1578
status: drafting
feature_name: m10-target-cache
author: [Codex]
created_at: 2027-01-01
updated_at: 2027-01-02
plan_revision: 1
priority: P1
milestone: v0.6-M10
depends_on: [PLAN-1577]
supersedes_spec_components: []
new_spec_components: []
touched_goals: []
affects: [auto-ac/aac-incremental-driver, auto-ac/aac-service-boundary, auto-ac/aac-certification]
current_step: 0
total_steps: 6
---

# [PLAN-1578] M10 · 缓存失效、跨目标重建与候选冻结

## 0. 变更摘要

r1 · 把 1574～1577 接入真实增量编译。区分语义复用和目标产物，重建同一 Spark 候选供 1579、1580 两站复验。联合签收归 1581。

## 1. 目标

同一工程编辑、重开、切换目标或恢复后，连续构建与独立冷建的结果、诊断位置及权限判定一致。证明实际复用和失效发生在哪一层，给两站交可重建的候选。

## 2. 架构方案

在既有查询和持久层上区分只读查询、冻结值、私有生成项及受检产物。每层由当前调用者复核准入。缓存不能恢复旧权限、绕过普通检查或让错误目标的代码进入消费者。

## 3. 技术栈

Spark Linux ARM64，AAC 增量查询与持久层、显式 AACE CLI，跨目标 ABI 对照、三代认证与恢复。仅规划 auto-lang，显式启用 AACE，保持 RACE 默认、五份手写语法和双轨兼容。

## 4. 需求分析与背景调查

[总览](../specs/overview.md) · [Design 88](../design/88-v06-amp-comptime-and-generation.md#m10) · [M10 分案与依赖](../design/strategy/v06-m9-m13-delivery-roadmap.md#m10) · [M9 语义交接](../design/42-semantic-metadata-inference-and-comptime.md#amp-m9-m10)。

[查询](../../aac/driver/query.at) 有 `fact_key`、`pos_read_key`、`neg_read_key` 和 `reuse_decision`。[存储](../../aac/store/store.at) 提供 `six_axis_key`、`admit_code`、`restore_bound_admit` 和 `publish_guarded_code`。按 [增量驱动](../specs/auto-ac/aac-incremental-driver.md) 核 [显式 CLI](../../crates/auto-lang-ace-host/examples/m8-aace-cli.rs) 到实际消费者，单独执行决策函数不能证明产品命中。

[1514](../reports/plan-1514.md) 是旧执行和恢复对照。以 1539 已交的读集、撤权、重开入口及 1577 的普通回检为基面，重制 [三代认证](../../tests/aac-gen1/tests/m7_c1_three_gen_certification.rs) 与受影响的 [三路恢复](../guides/m8-three-path-recovery.md)。

[现有 Linux 执行域](../../aac/host/cte-entry/ct_domains_lnx.at)字面指定 ARM64，[gen-next](../../tests/aac-gen1/src/bin/gen-next.rs#L398)的代际目标仅有 linux-arm64 与 windows-x64-msvc。分离执行宿主和编译目标，不能根据宿主常量或 SDK 包名推导目标布局。

## 5. 详细设计

1. 按 Design 88 §5 将本次声明、代换、签名、候选、正负依赖、可见域与实际读取关联。值另核入口体、实参、传递效果与借用、编码、预算和已读布局。生成项另核辅助函数、配置、来源与引用。产物保留 schema、target、stdlib、grammar、pass、bridge 六轴和工具链、受检快照及引用闭包。
2. 在实际读取处区分查找、命中、重算与拒绝。重新绑定当前调用点，复核身份、权限和预期类型。即使复用生成结果也要经 1577 普通检查。对同一架构不同 ABI 分别读取目标配置；未读取布局的算术只在既有键允许时共享。不得以宿主值补缺失目标信息。
3. 私有暂存、完整性与语义核验、代次比较后提交。拒绝过期、撤权、损坏和旧请求晚到。仅缓存失效允许从可信输入重算，语义错误直接报告。故障后核旧页和产物，再重算、重开并观察下一次真实使用。
4. 以同一候选重建 1574～1577 及本案输入，核上一代到当前代的过渡、固定点与恢复。交源码提交、依赖锁、种子、前端、工具及运行库身份、命令、目标配置、语料、预期与实测、排除项和复建步骤。1579、1580 独立领取同源材料，不依赖本案清理后的路径。候选改动按影响重验。

合入时回填 [M10 进度](../design/strategy/v06-m9-m13-delivery-roadmap.md#m10)和 Design 88 的实交边界，单列未验项。

### 规范增量

| delta_id | 操作 | 目标 | 变化与理由 | 验收 |
|---|---|---|---|---|
| SD-01 | modify | [docs/specs/auto-ac/aac-incremental-driver.md](../specs/auto-ac/aac-incremental-driver.md) | 将正负依赖和代次守卫接到查询、值、生成与产物的实际读写，隔离目标身份 | AC-01、02、03 |
| SD-02 | modify | [docs/specs/auto-ac/aac-service-boundary.md](../specs/auto-ac/aac-service-boundary.md) | 把当前权限与预算复核延伸至命中、恢复和发布，阻止旧许可复活 | AC-01、03 |
| SD-03 | modify | [docs/specs/auto-ac/aac-certification.md](../specs/auto-ac/aac-certification.md) | 在既有逐代和恢复合同中补编译期复合值与生成候选的重建条件和交接依据 | AC-04 |

## 6. 测试设计

以下均未执行。T-01 在专树按[共用制备约定](../design/strategy/v06-m9-m13-delivery-roadmap.md#m9-gates)核定源版、依赖锁、前端、目标、工具及语料。每轮显式制备同源离线 SDK、CLI 和所需双模式 Gen1，绑定 `M7_C1_DIR`、`AAC1053_GEN1_DIR` 与本案绝对路径。专测拟新增于 `tests/m10/product/1578/`，`OUT` 每轮取 P 下新目录。制备和显式集成分列，新日常单例及包装含子进程与清理各 ≤10 秒。

```bash
python3 -B scripts/m8_sdk_package.py --validate-sdk "$SDK"
python3 -B tests/m10/product/1578/replay.py --cli "$CLI" --sdk "$SDK" --out "$OUT"
export M7_AAV_BIN="$SDK/bin/aav" M7_AA2R_BIN="$SDK/bin/aa2r"
cargo test --offline --locked -p auto-host-runtime --lib service_authority
python3 -B scripts/m8_c1_three_path_recovery.py --run --out "$P/recovery" --previous-ace "$PREV" --seed-snapshot "$SEED" --bridge "$BRIDGE" --lld "$ACE_LINUX_ELF_LINKER" --runtime-release-lib "$RUNTIME_RELEASE" --runtime-dev-dir "$RUNTIME_DEV" --prepare-aav "$PREP_AAV" --prepare-aa2r "$PREP_AA2R" --cli "$CLI" --template-s-project "$S_PROJECT" --template-boot-project "$BOOT_PROJECT" --auto-parser-root "$AUTO_PARSER_DIR"
python3 -B scripts/m8_c1_three_path_recovery.py --validate-receipt "$P/recovery/three-path-recovery.json"
python3 -B scripts/m8_isolation_audit.py --validate-recovery "$P/recovery/three-path-recovery.json"
cargo t ace-aac-incremental ace-aac-syntax ace-aac-frontend ace-aac-gen1 ace-semantics ace-comptime ace-facade ace-spark-av ace-spark-a2r ace-aac-bridge ace-av
python3 -B scripts/aace-module-dependencies.py --check --check-m8-isolation
```

逐案重放 1574～1577 §6，所有外部路径重定向到本案 P 的独立子目录。T-01 对照恢复指南为上述变量绑定已验前代、离线种子、桥接和链接工具、运行库、制备工具及模板工程，显式交叉核对目标和摘要。

记录输入、实际子进程、返回码、产物摘要、各阶段次数与耗时。零用例、缺观察或回退 RACE 不能通过。首败与重放分记，条件跳过单列。work 与独立 review 均核定向用例、受影响完整组及必要集成。

| 用例 | 输入、实际入口与独立判据 | 验收 |
|---|---|---|
| V-01 | 真实 CLI 同源连续请求、进程重开与独立空缓存并行比对。无编辑应观察实际复用且不重复执行。只移中文注释重绑位置，改已读函数体保签名重算值，新增公开 revision 再恢复依次为 42、43、42。核枚举和未命中读集、普通回检与后端结果。 | AC-01 |
| V-02 | 热页上更换作用域、预算、预期类型，分别撤去读取、求值、生成许可。核相应阶段拒绝、无越权交付。恢复后对照冷建。换成非法借用时核 1577 当前原文诊断和后端零派发。 | AC-01、03 |
| V-03 | 固定 Spark 执行器，目标 AAPCS64 → Linux AMD64 SysV → AAPCS64，另试 Win64。分别测纯算术 42 与读布局函数。按独立目标探针或已核 ABI 资料比结构大小、对齐、偏移及可区分的调用约定或库符号，核所选代码。两站实跑另验。 | AC-02 |
| V-04 | 分别替换同形异名实例、错目标载荷、删除依赖再重算校验，另试截断与旧请求晚到。核恢复准入、真实重算、拒绝覆盖及修复后下一进程命中。中断暂存和提交，检查旧页、旧产物字节、残留路径与下一次实际读取。 | AC-03 |
| V-05 | 同版运行 1574～1577 及三代认证四项。compiler、Boot 的 Gen2/Gen3 逐字节一致，迁址后真执行。按三路恢复分别核可重建、隔离和错误种子反控。以全新目录按清单复建并复验摘要工程。 | AC-04 |

## 7. 验收标准

- AC-01 work · V-01、02 逐层证明复用、必要失效、当前回检与权限隔离。
- AC-02 work · V-03 目标轮换与各自冷建一致，区分算术与布局依赖。
- AC-03 work · V-02、04 证明错误、撤权和中断不会污染良品，修复可持久重用。
- AC-04 work · V-05 形成可交给两站的同版候选，列明待实机验证项。
- AC-05 review · 停写后独立复核冻结提交、V-01～05、SD-01～03 与 AC-01～04，核对实跑、遗漏、回退和告警，定稿规范影响。
- AC-06 merge · 在最新共同候选复核 §6 适用固定组并集与集成，核周期批验是否到期，更新规范和交接记录，归档并核清理。

## 8. 执行步骤

获准实施且前置合入后，从 Spark 已提交主线建 `~/autostack/.wt/lang-1578/auto-lang` 与 `plan-1578-dev`。登记 `P=$HOME/autostack/plan-artifacts/plan-1578`、用途与在途状态，组内只读兄弟仓不建链接。主检出只做簿记。

- [ ] T-01 work · 接 1577。核 1577 及上游实交接口。在 `tests/m10/product/1578/` 固定 V-01～05 变体、目标判据、冷暖目录与恢复输入。
- [ ] T-02 work · 接 T-01。从已核的构建配置贯通 `aac/driver/query.at`、`aac/semantics/domains/domains.at` 和实际编译读者。核 `aac/host/cte-entry/ct_domains_lnx.at` 对执行域和目标的来源，消除目标读取对宿主常量的依赖。目标资料不全时明确拒绝，补齐三种目标事实再验 V-01～03。
- [ ] T-03 work · 接 T-02。在 `aac/store/store.at` 与显式 CLI 实现恢复、核权和代次发布。完成 replay.py，实跑 V-01～04。
- [ ] T-04 work · 接 T-03。冻结同版源码、工具及语料，按 §6 完成 V-05 与受影响并集，交 1579、1580 可复建清单。
- [ ] T-05 review · 接 T-04。独立重放 §6，按 AC-05 记录结论和复现依据。修复回原树，重核受影响项。
- [ ] T-06 merge · 接 T-05。按 AC-06 复验、合入、沉淀、归档，核材料去向和专树守卫后清理。

## 9. 复审记录

2027-01-01 · `stage: new` · PLAN-1578 r1 · `outcome: pass`（规划）。以 `abb849267f` 的 Design 86 §2.2～3 与 Design 88 §1～2 为起点。用户已确认规划方向，尚未实施或验收。`next: work` 待 r1 获准并核 §8 前置交件。

2027-01-02 · 用户确认 M9 收官与 M10 分案，PLAN-1578 r1 按 `9fcbd43757` 的 §5～8 实施。`next: work` 待 1577 合入并核实交件。当前未开工。

## 10. 待澄清事项

T-01 由本案核可独立区分目标的 ABI 探针及已验种子。Spark 交叉检查与站端实测分别记录。若存在代际兼容断点，先报告可复现输入和所需过渡代，不用旧收据补签。
