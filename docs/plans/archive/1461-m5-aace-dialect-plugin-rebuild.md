---
plan_id: PLAN-1461
status: archived
feature_name: "M5 · AutoParser 方言插件与独立重建"
author: [Codex]
created_at: 2026-12-25
updated_at: 2026-12-25
plan_revision: 1
priority: P1
depends_on: [PLAN-1455, PLAN-1459, auto-parser/PLAN-021, auto-parser/PLAN-027]
supersedes_spec_components: [docs/specs/auto-ac/aac-source-frontend.md]
new_spec_components: []
touched_goals: []
affects: [auto-lang/auto-ac]
current_step: 6
total_steps: 6
---

# [PLAN-1461] M5 · AutoParser 方言插件与独立重建

## 0. 变更摘要

**P1 · 已归档 6/6（受审实现 `3a2a25b56d` → 变基落主线 `0a93986925`，独立终审 `PASS`）。** 已新增 `m5-dialect-rebuild.rs` 与 14 份隔离夹具/清单，采用已归档 `Parser-028@9413f741` 验通两份真实 Overlay 纯 Auto 直读、双干净目录 `env -i` 离线复建、APG1→APG2 语法实效、6 类坏包保旧、跨进程缓存隔离与回退及 1459 `.m5sdk` 贯通（8/8 ≤9.295s，前端+增量固定组 `gate_passed=true`），沉淀 SD-01 并完成归档与守卫清理。

**[第三批交接](../design/strategy/v06-m5-delivery-roadmap.md#third)（2026-12-25）。** 可与 Parser-028 并行做独立重建与插件准备。[Parser-028](../../../auto-parser/docs/plans/028-m5-auto-overlay-source-reader.md) 交付后在 V-01、02 用其已验提交重放两份真实 Overlay 的 Auto 直读、字节区间、变体和 Rust 对照，记录相对 C4 的原文、宿主与锁差额。未交前保留待验，不以 021 的简化行式原型代签。028 不构成第二个获准生成器。本案仍验实际生成、插件效果、升级与回退。

## 1. 目标

干净目录仅凭声明输入离线重建方言和前端。从可观察语法变化、诊断位置与旧版本恢复三方面证明消费方实际采用了新插件。

## 2. 架构方案

解析器仓拥有 HIR、Schema、插件格式与生成器。语言仓拥有接收、独立装配及外部消费。固定同源文法、配置、插件与版本清单，把 Auto 读取路径接到实际生成前端，用独立 Rust 结果和人工预期核对。

## 3. 技术栈

Spark Linux ARM64，Auto 文法读取、AutoParser 生成工具、APG1/APG2、OVM1、AV 和 1459 离线消费工程。M4～M8 不安排 Windows 或 Aunix 验收。产品默认保持 RACE，正式替换归 [M8.5](../design/strategy/v06-m4-m13-platforms.md#m85)。

## 4. 需求分析与背景调查

[Design 78](../design/78-v06-aace-and-product-architecture.md#m5-second) · [M5 第二批](../design/strategy/v06-m5-delivery-roadmap.md#second) · [规范总览](../specs/overview.md) · [当前契约](../specs/auto-ac/aac-source-frontend.md)

[Parser-021 r3](../../../auto-parser/docs/plans/archived/021-aace-frontend-integration-and-m4-m5-parity.md#m4-handoff) 已交独立消费和插件更新试验。核含 027 的 `c72274ca`、`bootstrap/auto-parser-auto/direct_reader.at` 与 `crates/auto-parser-cli/tests/plan021_m5_sdk_and_plugins.rs`。这些实测尚需关联语言仓实际装配与 Overlay 行为。

[1459](archive/1459-m5-aace-offline-sdk-upgrade.md) 已合回 `master@6dcd2ce92c` 并归档 6/6，按[交付报告](../reports/plan-1459.md)复建 `.m5sdk` 和 `v05-*` 用例。该案验证了同一生成器的不同配置，同配置更换生成器仍缺第二个获准来源，保留为未验项。按 1451 和 1455 的采纳记录钉解析器提交与锁，差异须复核。只读同级解析器专树，不在此案改外仓、重新打开 021 或提前实施 M7 的 Parser-022。

## 5. 详细设计

1. 从版本清单重建两组受信输入。分别记录源文法、Schema、域映射、插件容器、Overlay、生成模块及目标身份。新增 `tests/aac-syntax/examples/m5-dialect-rebuild.rs`、隔离的方言夹具与复建说明。
2. 按读取器实际支持的子集，比较同一文法的 Auto 读取与 Rust 独立读取。明确未支持项且具名拒绝。连接 1459 的独立工程，清空旧表和构建缓存，禁止回读工作仓或静默借用旧生成结果。
3. 准备基础文法、真实 Auto Overlay 和有意冲突的输入。以 APG1→APG2 升级前后的可区分样本验证新增接受、预期拒绝及恢复，逐项查实际载入来源、CST、AST、诊断和字节范围。
4. 坏包、版本不符、映射或 Overlay 错配不得破坏活动版本。跨进程检查旧代保留、成功更新、缓存隔离和显式回退。把格式缺口交解析器仓裁定并关联对应提交。

**交付记录。** 复审通过后按 SD-01 更新对应小节，保留其他案的规范。回填 Design 78、M5 第二批、复审及报告，注明实际调用、未验与恢复路径。不改派生索引。

### 规范增量

| delta_id | add/modify/retire | target | before/after | rationale | acceptance IDs |
|---|---|---|---|---|---|
| SD-01 | modify | `docs/specs/auto-ac/aac-source-frontend.md` · 独立方言重建与插件准入 | 生成包可安装 → 插件、Overlay 与外部复建可联合验证 | 需要以语法实效核实插件选择 | AC-01、AC-02、AC-03 |

## 6. 测试设计

均待执行。按本案真实提交准备独立依赖、工具与输出根。运行前端固定组时按 [1449](../reports/plan-1449.md) 在本树制备 Gen1 并单独设置 `AAC1053_GEN1_DIR`，默认 RACE 对照清除该变量。以下给出入口和判据，原样本、预算和平台条件保留。空集、跳过及工具准备失败单列。

| 用例 | 操作、输入与独立判据 | 验收 |
|---|---|---|
| V-01 | 在同级 `auto-parser` 专树跑 `cargo test --release --offline --locked -p auto-parser-cli --features dialect --test plan021_m5_sdk_and_plugins`。再从空目录执行新增复建入口，核输入清单、独立读取和实际加载。 | AC-01 |
| V-02 | `cargo test --offline --locked -p ace-aac-syntax-conformance --example m5-dialect-rebuild`。用同源语料在基础与扩展配置间切换，核真实差异和 Rust 对照。 | AC-02 |
| V-03 | 替换容器版本、映射、目标或 Overlay，坏包拒绝且旧版仍能解析。合法更新及回退后重开，错误代不得命中。 | AC-02 |
| V-04 | 第二个干净消费目录不见源码和旧工具，离线重复重建，比较规范化产物及输出，复验 1459 升级与拒绝场景。 | AC-03 |

冻结组 `cargo t ace-aac-frontend ace-aac-incremental`，另验解析器同源对照、SDK 隔离和真实插件生命周期。 work、review 定向验证，merge 在最终受审提交核受影响固定组并集与必要消费者。按 `covered_commit` 对账到期批次，`cargo t all` 仅按仓规在 Spark 主检出单实例运行。

## 7. 验收标准

- AC-01 · work · 同一清单可独立重建，Auto 实际读取与 Rust 对照有可核结果。
- AC-02 · work · 插件升级有真实语法效果，坏升级不污染，回退恢复原行为。
- AC-03 · work · 第二个空工程能离线复建，无未声明读取，适用文法边界可复核。
- AC-04 · review · 独立核对 AC-01～03、源码差额、契约、告警和未验项。重放一次 Overlay 生效和一次坏插件保旧。记录受审提交，不能以自测摘要代替。
- AC-05 · merge · 主线最终提交的受影响并集通过，SD-01 与实际行为一致，已交独立复建与回退说明。无未解释的必验失败。

## 8. 执行步骤

从含 1455、1459 的最新已验 `master` 建树。专树 `~/.codex/worktrees/lang-1461/auto-lang`，分支 `plan-1461-dev`。Spark 主检出仅做计划簿记、接收已审提交和规定批次。登记 `P=~/autostack/plan-artifacts/plan-1461`，材料和外置缓存只写本案目录。真实同级依赖不建链接。任务跟踪器和 §9 按任务号记录命令、提交、首败、复验、执行和排除数、耗时及证据摘要。

- [x] T-01 · work · 接 §4，核两仓锁和 1459 版本清单，复现 021 交接，确定子集正反例。 V-01，AC-01。
- [x] T-02 · work · 接 T-01，新增重建入口及方言夹具，接真实插件和 SDK，采集独立差分。 V-01、02，AC-01、02。
- [x] T-03 · work · 接 T-02，补错误升级、回退及第二目录重建，记录解析器边界。 V-03、04，AC-02、03。
- [x] T-04 · work · 接 T-03，冻结两仓输入，在无旧缓存的目录复跑 V-01～04，逐项交接 M7。 AC-01～03。
- [x] T-05 · review · 接 T-04，独立重放 §7 指定用例，复核 §5，写 `docs/reviews/plan-1461.md`（新增）。AC-04。
- [x] T-06 · merge · 接 T-05 通过，核最终主线差额和冻结并集，按 §5 合回 `master`、沉淀规范，写 `docs/reports/plan-1461.md`（新增），更新路线、归档、守卫清理本案专树和材料。AC-05。

## 9. 复审记录

2026-12-25 · stage: new · PLAN-1461 r1 · outcome: pass · next: 待 1455 生效和 1459 交付后 work / T-01。用户已同意以 `master@42e84986f5` 的 M4 §§6～7、M5 §2 及本轮七案分工立案。Spark 取号 `ee43ccb635`。仅立案，未实施或运行 §6。

**2026-12-25 · 排期复核。** 下一步为 T-01。Parser-028 仍为 drafting 0/6，真实直读对照待交付后复验，其余独立项目可启动。

2026-12-25 · stage: work · PLAN-1461 r1 · outcome: execution_done（T-01～T-04 完成）· next: T-05 独立复审。
- **专树与提交**：`~/.codex/worktrees/lang-1461/auto-lang`（`plan-1461-dev`，base `master@7f98e9c2a6`，提交 `3a2a25b56dd33023b9ee0ab11a9a997008123b12`）；只读同级 `../auto-parser@9413f741`（含 Parser-028 `939d0eb2e3`，生成器源码相对 `c72274ca` 0 diff，完后恢复 `Cargo.lock` 0 diff）。仅新增 15 文件（`m5-dialect-rebuild.rs` + 14 夹具/清单，`+5775/-0`），0 告警、`rustfmt --edition 2021 --check` 全绿、0 符号链接。
- **验证摘要（dev/test）**：`m5-dialect-rebuild` 8/8（逐例 `0.261s–9.358s ≤ 10.000s`）；`env -i` 双干净目录离线复建 4/4（0 字节差）；只读 `auto-parser` 中 `plan021_m5_sdk_and_plugins` 2/2、`t05` 1/1、`plan028_overlay_reader` 4/4 全绿；负控 `M5DIALECT-PREPARE-MISSING` 实败。明确记录同配置第二获准生成器未验、`c72274ca` 内层 slot 诊断差额及 Parser-028 子集边界。

2026-12-25 · stage: review · PLAN-1461 r1 · review_scope: final · outcome: pass（reviewed 5/6）· next: T-06 merge。
- **复审文档**：[docs/reviews/plan-1461.md](../../reviews/plan-1461.md)（原 doc-only commit `2aa654bb4f`，变基等价 `25adef52c8`），冻结 `reviewed_commit: 3a2a25b56d`（变基 `range-diff` 精确 `=` → `0a93986925`）。
- **独立重放**：8/8 单测逐例 `--exact` 全绿（`0.322s–9.295s ≤ 10.000s`），独立 CLI 15/15 PASS/REJECT（实证真实 Overlay AST 效果与 APG2 1 字节篡改保旧），`../auto-parser` 上 `plan028_overlay_reader` 4/4（`0.695s`）与 `plan021_m5_sdk_and_plugins` 2/2（`1.017s`）通过，零阻塞发现（O-2 描述校准已体现在 SD-01 与报告）。

2026-12-25 · stage: merge · PLAN-1461 r1 · outcome: pass（archived 6/6）· next: 三仓 M5 15/15 归档完成，执行主检出批量回归覆盖 1460 并收尾。
- **变基与合并门禁（含 1457+1460+1462）**：`git range-diff` 两提交精确 `=`；`m5-dialect-rebuild` 8/8（`35.40s`）通过；冻结固定组 `ace-aac-frontend` 156/0/3（`203.982s`）+ `ace-aac-incremental` 41/0/0（`9.692s`）`gate_passed=true`（`source_state == prepared_source_state == e9f83d2e…`）。
- **沉淀、归档与守卫清理**：SD-01 写入 `docs/specs/auto-ac/aac-source-frontend.md#plan-1461-dialect-plugin-rebuild`，发布 [docs/reports/plan-1461.md](../../reports/plan-1461.md)，更新 Design 78 与 M5 路线（三仓 15/15 已归档），`git mv` 至 `docs/plans/archive/1461-m5-aace-dialect-plugin-rebuild.md` 并 `--ff-only` 合回 `master`；守卫清理 `lang-1461` 两棵工作树、`plan-1461-dev` 分支与 `plan-artifacts/plan-1461`，刷新 `.retention/policy.json`。

## 10. 待澄清事项

若实际 Overlay 需要解析器仓新能力，由方言集成负责人登记最小失败样本与外仓负责人。待真实联测通过再交付。
