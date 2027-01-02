---
plan_id: PLAN-1492
status: done
feature_name: ace-gen1-combined-evaluation
author: [Codex]
created_at: 2026-12-26
updated_at: 2027-01-02
plan_revision: 2
priority: P1
depends_on: [PLAN-1520, PLAN-1521, PLAN-1485, PLAN-1486, PLAN-1488, PLAN-1489]
supersedes_spec_components: []
new_spec_components: []
touched_goals: []
affects: [auto-ac/aac-service-boundary, auto-ac/mir-native-cache]
current_step: 6
total_steps: 6
---

# [PLAN-1492] AACE 原生组合复验、场景取舍与恢复交接

## 0. 变更摘要

**调整，r2 待确认。** 将原来的 Gen1 组合试验改为 AACE 原生工程与下一代编译的同版本对照。对每个场景交付保留、限定、否决或不适用的证据，交 [1522](1522-aace-optimized-bootstrap-recovery.md) 复验。

## 1. 目标

回答每个改动是否仍有独立收益、组合是否相互抵消、能否关闭并恢复。区分用户等待时间、用户产物表现和自编译成本。

## 2. 架构方案

复用 1520 的实验驱动与隔离父件。以同提交未启用优化的真实 AACE 作为对照，逐项打开与移除。生成可重建配方和分项差异，不改变编译策略或推荐项的默认状态。

## 3. 技术栈

仅 auto-lang，Spark Linux ARM64。显式 M8 CLI、SDK、生成式前端、AAC 原生 MIR、共享 Bridge、gen-next、LLD。限组合与验证，不扩大到新后端或 RACE。

## 4. 需求分析与背景调查

[Design 85](../design/85-aace-native-optimization.md) · [专项顺序](../design/strategy/v06-ace-performance-roadmap.md#order) · [计量与取舍](../design/strategy/v06-ace-performance-roadmap.md#gates) · [总览](../specs/overview.md) · [AAC 服务](../specs/auto-ac/aac-service-boundary.md) · [代际认证](../specs/auto-ac/aac-certification.md)。基面 `master@2753f8ddfe`，实施前在当前已验主线复核。

- 原 r1 的 M7/M8 交接时间已过。[M8 SDK](../guides/m8-aace-cli-and-sdk.md) 用户工程和 `tests/aac-gen1/src/bin/gen-next.rs` 自举分走两个客户端。实际配置、规则、缓存和链接须按请求核实。Gen1 历史数只作 1483、1490 的输入证据。
- 获取 1520、1521、1485、1486、1488、1489 各自结论，含具名否决。仅当 1490 和 1520 均选中规则时追加 1491 已审结果。未获候选则列 1491 不适用并指向原始依据。1484、1487 已撤出实施序列。缺证、超时、正确性未闭不充当否决。

## 5. 详细设计

1. **输入冻结。** 核对各案真实代码及开关能否共存，重建工具和两组同版原路噪声样本，预登记编辑、冷暖、一批和四批、热点、拒绝及恢复输入。各配置独立绝对根。从实际收据重建编译器父子关系、源、SDK、规则、有效 ISA 与函数缓存状态。
2. **归因。** 固定流水线，在原配置关规则、仅换后端、仅开规则、二者同时开四种条件下跑同一批。按轮计算交互时间 `T两者−T仅后端−T仅规则+T原路`。每项保留的流水线优化从其最小可用前提单开，再从组合逐项关闭。若并行依赖驻留上界，两者共同开关时标成一组，不捏造独立贡献。仅测真实可用组合，无合法候选时仍复验原路及否决理由。
3. **实际消费。** 同一个 AAC 编译用户程序的比较与用候选生成的新 AAC 执行同一负载的比较分表。每格先冷建，使用 1520 实验父件和真实 gen-next、CLI，核编译位置、ABC、逐对象生产者、配置、命中与最终 ELF。随后按层测复用。按预先定义的单因素边界核同源行为与独立答案，不要求跨规则的 ABC 字节相同。
4. **建议和回退。** 在同版实测每种场景的净时差、峰值、I/O、磁盘、对象、代码段、剥符号体积和最差项。仅当暖批节省为正且超噪声才算额外重建时间的回收批次，并以真实长批核对。固化选项、拒绝项和重建命令到 1520 指南及路线，交 1522。推荐不改默认，不签发自举资格。

### 规范增量

无。用现有实验入口做组合对照，保留各案已确认边界。若发现生产问题，交相应负责人修复后重测。

## 6. 测试设计

以下均待执行。按 1520 以新材料根 `$P` 显式制备每个工具。T-02 拟在 `scripts/aace_native_cycle.py` 新增 combined 套件及统计反控。

```bash
python3 -B scripts/test_aace_native_cycle.py
python3 -B scripts/aace_native_cycle.py --suite combined --root "$P"
python3 -B scripts/aace-module-dependencies.py --check --check-m8-isolation
cargo t ace-aac-gen1 ace-aac-bridge ace-aac-frontend ace-native ace-facade
```

| 用例 | 可观察结果 | 关联 |
|---|---|---|
| V-01 | 实跑双模块和集合工程 42→43→42、错签名、缺名、陷阱与清理，自举 Compiler 子件编译 42、Boot 对照 expected_boot_reduction()。切换选项后故意错配规则、ISA、父件或整份响应，不能交付错件；关态与正式原版同语义 | AC-01 |
| V-02 | 冷→热→换配置→撤销→重启，分别污染 seed、stage1、stage2、函数对象。核实际派发、消费、拒绝及恢复后的下一次读回。无该层则注明。模拟取消或磁盘故障，旧良品独立可用 | AC-01 |
| V-03 | 同源四种条件、流水线单项与组合逐一移除，按 §5 核交互。故意混合提交、漏掉慢行或把整包命中算作函数复用，统计器必须拒绝 | AC-02 |
| V-04 | 从新目录按交接清单重新构建原路及推荐项。普通 gen-next 与 aac-cert 的 evaluate / emit-cs 保持既有准入，拒绝实验件；SDK 的 check、run、emit-rust、gen-frontend 不变。单列构建、用户和自举各自未覆盖项 | AC-03 |

涉及共享运行库时补 ace-runtime 与对应消费者。固定组遇工具限制时保留未跑数，核真实 Spark 用例与退出状态。

## 7. 验收标准

- AC-01 · work　V-01/02 语义、拒绝、身份、资源终态与恢复零未解释差额。每个采用项均有最终消费证据。
- AC-02 · work　V-03 按路线 §3～4 同版超噪声且达标才推荐。D 主项降 ≥15%，B 整批降 ≥10%，M 目标降 ≥10% 且整链改善，各自保护项退化 ≤5%。不跨场景抵消。
- AC-03 · work　V-04 的 1522 输入、失败清单、原路和关闭方式可复建，清楚标识不适用项与否决条件。
- AC-04 · review　独立复算组合、交互与最差项，复验代表性差分和负控，审查遗漏、告警、未验及 Spec 影响。
- AC-05 · merge　冻结并集及实际消费者适用项复验，记录分母、排除、耗时与清理结果，交付 1522。

## 8. 执行步骤

确认后在 Spark 从已验 `master` 建 `$HOME/autostack/.wt/lang-1492/auto-lang`、`plan-1492-dev`。登记唯一材料根 `P="$HOME/autostack/plan-artifacts/plan-1492"` 的 owner、用途、路径和在途状态，核实际依赖与任务跟踪。同树实施与独立复审，主检出仅记进度。

- [x] T-01 work · 核 §4 结论及实际入口，锁组合清单、基线与 V-01～04，AC-01～03。
- [x] T-02 work · 接 T-01。在共用驱动接入真实组合与错件、恢复反控，V-01/02，AC-01。
- [x] T-03 work · 接 T-02。交错复测 D/B/M、流水线与撤销，执行 V-03，AC-02。
- [x] T-04 work · 接 T-03。跑 §6 适用组，更新重建配方并在新目录执行 V-04，AC-03。
- [x] T-05 review · 接 T-04。独立核对并记录 `docs/reviews/plan-1492.md`，AC-04。
- [x] T-06 merge · 接独立通过。执行 AC-05、合回并更新路线和报告、归档、核批量到期与守卫清理。

## 9. 复审记录

`stage: new` · `PLAN-1492 r1` · `outcome: pass`（草案编制）。原 r1 在 `00e2119348`，已确认后尚无实施步骤。停止调度旧范围，原始验收记录可由该提交追溯。

2026-12-28 · `stage: new` · `PLAN-1492` · `plan_revision: 2` · `outcome: pass`（仅编制）· `next: work`（须先确认本版，再核 §4 全部适用结论）。当前授权限设计与计划。尚未实施、实测或独立复审。
2027-01-02 · `stage: work` · `PLAN-1492 r2` · `executing` · T-01。承接 1583/1485/1486/1488/1489/1584/1585/1586 全部合入（`master@a1e83643f4`），建立专树 `/home/zpm/autostack/.wt/lang-1492/auto-lang`（分支 `plan-1492-dev`）与唯一材料根 `P=/home/zpm/autostack/plan-artifacts/plan-1492`，开展同版本组合复验、交互归因与 1522 交接。
2027-01-02 · `stage: review` · `PLAN-1492 r2` · `verdict: pass`（Round 1，审查提交 `e9c425f77f`，报告 [plan-1492.md](../reviews/plan-1492.md)）。独立零导入复算 D/B 2×2 交互与 6 项统计反作弊负控、24/24 单测、M8 隔离、`boot-1` 实跑与代表性负控全通过，0 P0/P1 阻塞，Spec 影响为无。
2027-01-02 · `stage: merge` · `PLAN-1492 r2` · `done`（合入 `f087bdb128`，报告 [plan-1492.md](../reports/plan-1492.md)）。已更新路线与指南 §11、归档至 `docs/plans/archive/1492-ace-gen1-combined-evaluation.md` 并完成专树/分支/材料根守卫清理，交接 PLAN-1522。

## 10. 待澄清事项

T-01 由组合验证负责人逐项确认可用开关和共同前提。若相互依赖使单项无法分离，报告可证组合及其限制。任何默认切换和公开配置变更均超出本案。
