---
plan_id: PLAN-1468
status: drafting
feature_name: "M6 · 服务清单、迁移依赖与成本样本"
author: [Codex]
created_at: 2026-12-26
updated_at: 2026-12-26
plan_revision: 1
priority: P0
depends_on: [PLAN-1441, PLAN-1460, PLAN-1462, PLAN-1463, PLAN-1464, PLAN-1467]
supersedes_spec_components: []
new_spec_components: []
touched_goals: []
affects: []
current_step: 0
total_steps: 6
---

# [PLAN-1468] M6 · 服务清单、迁移依赖与成本样本

## 0. 变更摘要

把 M5 的依赖图、调用点、FFI 既有能力和新主线差额合成可执行的服务清单。输出为 [M6 后续拆案](../design/strategy/v06-m6-delivery-roadmap.md#services)和 M7 三组件共用的验收依据。

## 1. 目标

对一个具体调用回答谁发起、为何跨语言、使用哪份数据、谁释放、哪种失败会阻塞迁移。给出可重放输入、独立预期和成本比较方法。允许查出未实现能力，禁止把缺证据记为不需要。

## 2. 架构方案

从消费方沿调用追到实际执行点，再从 Cargo 闭包、Auto 装配与生成物反查遗漏。按服务组织多处调用，保留每个原始位置、调用方向和独立适用性。构建工具、仅测试、参考对照、保留原生服务和手写前端依赖分列。

## 3. 技术栈

Spark Linux AArch64，Git、Cargo 离线锁、Python 3、1441 依赖检查、1457 身份读取与 M5 实际宿主。沿用现有工具，交付 Markdown 清单。

## 4. 需求分析与背景调查

[Design 78 §3.1](../design/78-v06-aace-and-product-architecture.md#m6-gate) · [M6 首批](../design/strategy/v06-m6-delivery-roadmap.md#first) · [M5 交接](../reports/plan-1467.md) · [规范总览](../specs/overview.md)

规划基线为 Spark `auto-lang/master@0a43610bb3`。当前授权限规划。确认后只在语言仓实施，产品默认 RACE、显式 AACE，`aace-dev` 只读。外仓按提交只读。Windows、Aunix 和默认切换归 M8.5。

- [1441 指南](../guides/aace-module-dependencies.md)的六个 Cargo 根、两档装配和手工调用清单覆盖不同事实。[1460](../reports/plan-1460.md) 原 37 处含 10 条曾待判的调用，其中 6 条保留桥服务、2 条 RACE 运行入口、2 条注册与动态库装载仍待判。
- [1462 §4](../reports/plan-1462.md) 五项、[1463 §4](../reports/plan-1463.md) 保留服务、[1464](../reports/plan-1464.md) F/T、[现行会话合同](../specs/auto-ac/aac-service-boundary.md)与 [AutoABI L-01～08](../specs/auto-abi/ffi-capability-gap-audit.md)共同定初始范围。核现行代码，例如 `crates/a2x-rust/src/foreign_bridge.rs::structured_i32` 已特判一种结果，不能直接套用 L-05 历史描述。
- `crates/source-query/Cargo.toml` 消费 core 和中立求解器，`crates/source-cte/Cargo.toml` 依赖 query、lowering 与 av-core。两者已有职责分工。M6 要定位仍需移出的 Rust 私有数据、手写前端或执行依赖，避免重复拆包。

## 5. 详细设计

新增 `docs/guides/m6-service-inventory.md`。既有 `aace-call-sites` 块继续维护文件与符号，M6 清单按来源键引用，另记服务归属和实测差额。按服务分表，每行保留稳定键、文件和符号、生产者与消费者、阶段和能力、传输与版本、ABI/目标、借用或转移、取消/最后释放、后端、重放命令、独立预期、现有证据、适用判定、缺口、责任方及关闭条件。将“必需且已验、必需待验、可替代待验、不适用、待判”分开。替代方案须过同一验收才可消除依赖。

1. 逐条映射 37 处，记录删除、改名、新增和一对多。核 `inventory::collect!`、`load_backend_cdylib` 的实际调用者与外仓证据，无新实证维持待判交 M8.5。按 `9c642cd295..HEAD` 核 Shell 流式输出、A2R 时间与文件接口、Decimal 等差异。未进入 AACE 的条目写明排除依据。
2. 从 AAC、AAV、AA2R、AGE、UI、LSP、SDK/插件、Man 与实际运行库回看。核前端 F/T、查询、CT、编译器自身和运行期授权，保留桥帧及子进程回收。逐一关联 L-01～08、D-1405-01、1462 五项、1469～1471 与 M7 领取条件。外仓按其主线提交读源码，分开样例与实际产品使用。
3. 冻结大模块发射、工程冷暖编译、图形帧批量提交和长期宿主各一份可重放输入，记录大小、批次、循环次数、结果摘要或人工判据、直接 Rust 基准和各适用后端、计时区段、复制/调用计数、峰值与终态。沿用既有预算并注明来源。没有已定阈值时列基线、建议上界及确认人，须在正式比较前确定，禁止看完候选再挑门槛。

合入后更新路线首批、后续依赖和待判项，链接清单。后续实施案维护自己改变的行。

### 规范增量

无。只交付可复核的调用与工作量清单，不改变现行编译、加载或权限行为。

## 6. 测试设计

全部待执行。work 在专树设置 `P` 后运行。准备输出用新目录，重复验证换目录。

```bash
set -e
P="$HOME/autostack/plan-artifacts/plan-1468"
mkdir -p "$P/tmp"
export AUTO_PLAN_ARTIFACTS="$P" TMPDIR="$P/tmp"
git diff --name-status 9c642cd295 HEAD -- crates tests aac scripts Cargo.lock
cargo tree --offline --locked -p ace-source-cte -e normal
cargo build --offline --locked -p ace-aac-syntax-conformance --features m4-generated-driver --bin prepare-m4-profile --example m5-module-inputs
target/debug/prepare-m4-profile aac "$P/aac"
target/debug/prepare-m4-profile auto-plain "$P/auto-plain"
python3 -B scripts/aace-module-dependencies.py --assembled "aac=$P/aac" --assembled "auto-plain=$P/auto-plain" --identity "aac=$P/aac" --identity "auto-plain=$P/auto-plain" --check --graph-out "$P/graph.json"
python3 -B scripts/test_aace_module_dependencies.py
```

- V-01 / AC-01　核两档真实装配与正反向边。C1 每档 233 导入及 25/25 身份只作参照。用独立 `cargo tree`、源码和依赖工具既有负控验证错误方向或缺件会被识别。
- V-02 / AC-02　逐条交叉核 `scripts/aace-module-dependencies.py`、[1441 指南](../guides/aace-module-dependencies.md)的 `aace-call-sites`、[1460 归档](archive/1460-m5-aace-implementation-selection.md)及现行调用。先取 `ui=$(git -C "$HOME/autostack/auto-ui" rev-parse master)`，再用 `git -C "$HOME/autostack/auto-ui" grep -n -E 'M5PS/1|M4PC/1|M4CE/1' "$ui" -- crates` 核对宿主，勿读取其他分支工作区。抽查从调用点到代码及从新代码到清单各一条，验证误列 UI 已采用、遗漏新增调用会失败。
- V-03 / AC-03　每类成本样本核入口、输入摘要、预期与现有基准的对应。能运行的最小正控按源案准备后验证，未具备消费者则交具体阻断和恢复命令。无性能达标结论。
- V-04 / AC-04　独立复核四类样本和每个待判项，抽一项错误归属反查。纯文档交付核链接、命令和 `git diff --check`，不跑日常全组。

## 7. 验收标准

- AC-01 · work　两档装配、查询依赖方向和差异有实证，异常无静默跳过。
- AC-02 · work　37 处及增删逐条可回查，10 条历史归属、五项宿主缺口、L-01～08 与桥均有结论。三组件可分别读出必需、已验和受阻项。
- AC-03 · work　四类成本样本可定位、可区分错误结果，有预算来源或明确的待决门槛。
- AC-04 · review / merge　独立复核后按冻结提交更新清单、交接与归档，不宣称 M6 已签收。

## 8. 执行步骤

确认后从当时已验 `master` 建 `$HOME/autostack/.wt/lang-1468/auto-lang`（`plan-1468-dev`），核对实际基面、锁与同级依赖。计划簿记留主检出。登记 `P=$HOME/autostack/plan-artifacts/plan-1468`，日志和夹具副本仅存此处。复审沿用同树冻结提交。合回 `master` 后按仓规核对输出、守卫和清理。

- [ ] T-01 work · 核 1467 冻结值、当前主线及外仓提交，按 V-01 重建六根与两档图，AC-01。
- [ ] T-02 work · 接 T-01，在新清单逐项核调用与外仓实际采用，V-02、AC-02。
- [ ] T-03 work · 接 T-02，补 L 项、三组件依赖和后续任务归属，按 V-02 反查，AC-02。
- [ ] T-04 work · 接 T-03，锁四类成本输入与预算依据，合并 T-03 差额，V-03、AC-03。
- [ ] T-05 review · 接 T-04，在同树独立复核 V-01～04、AC-01～04，记录遗漏与判定。
- [ ] T-06 merge · 接 T-05 通过，复核冻结文档和引用，更新路线、报告、归档及清理，AC-04。

## 9. 复审记录

`stage: new` · `PLAN-1468 r1` · `outcome: pass`（草案已备）· `next: work`（待确认）。尚未实施、实测或独立复审。确认时登记批准版本与提交，按 §8 任务号同步原生任务跟踪器（如有）。执行时记录首败、重放、命令及子项、排除项、分段耗时和证据摘要。复审逐条核 AC、遗漏、绕行、债务、格式与警告。合入前在冻结提交验证，主线批次按实际交付另核。

## 10. 待澄清事项

由服务负责人在 T-03 说明每一项待判的证据缺口。性能负责人在 T-04 提出无历史预算项的比较条件，正式成本验收前确认。此案不预先承诺速度或移除 Rust 服务。
