---
plan_id: PLAN-1467
status: executing
feature_name: "M5 · Spark 联合冻结、复验、签收与 M4/M5 收尾打标"
author: [Antigravity]
created_at: 2026-12-25
updated_at: 2026-12-25
plan_revision: 1
priority: P1
depends_on: [PLAN-1439, PLAN-1441, PLAN-1442, PLAN-1443, PLAN-1444, PLAN-1454, PLAN-1455, PLAN-1457, PLAN-1458, PLAN-1459, PLAN-1460, PLAN-1461, PLAN-1462, PLAN-1463, PLAN-1464, auto-parser/PLAN-028, auto-ui/PLAN-292]
supersedes_spec_components: []
new_spec_components: []
touched_goals: []
affects: []
current_step: 0
total_steps: 6
---

# [PLAN-1467] M5 · Spark 联合冻结、复验、签收与 M4/M5 收尾打标

## 0. 变更摘要

**P1 · executing 0/6 · M5 三仓 15/15 实施案已全部归档并合回各自主线，按 [M5 签收条件](../../design/strategy/v06-m5-delivery-roadmap.md#signoff) 立案执行 Spark 联合签收、M4/M5 文档终版对账与本地联合里程碑标签 `v0.6-M5`。**

- **合流现状确认**：M4 已于 [PLAN-1454](../archive/1454-m4-aace-joint-signoff.md)（`aace-dev@a62544e3e8`）签收并经 [PLAN-1455](../archive/1455-m4-aace-mainline-integration.md) 合入 `auto-lang/master@67eb8bdc2d`（`aace-dev` 按规约只读保留）；M5 三仓 15/15 实施案（语言仓 13/13、解析器仓 Parser-028 1/1、UI 仓 UI-292 1/1）及十倍号 1460 主线批量回归（`master@16fe0633b0`）均已落地各仓默认分支。
- **零产品代码改动**：本案仅做统一候选复验、签收报告与复审记录发布、M4/M5 路线与设计文档收口同步、归档清理及本地带注释标签 `v0.6-M5`（不改生产代码、不新增 SD 规范项、不切换产品默认 RACE、不删除 `aace-dev`、不向远端 `git push`）。

## 1. 目标

在 Spark Linux ARM64（`aarch64-unknown-linux-gnu`）上冻结**同一套三仓主线候选组合（`M5-1467-C1`）**，对照 M4 C4（`aace-dev@a62544e3e8`）与 1455 主线合流点（`master@67eb8bdc2d`），端到端复验 M5 三批全部交点与外仓真实采用结果；列明保留的 Rust 调用及替代条件、M6 服务接口/错误/所有权/资源缺口、M7/M8/M8.5 边界及全部开放债务；经独立复审 `PASS` 后归档、同步 M4/M5 路线文档，并在 `auto-lang`（`master`）、`auto-parser`（`main`）、`auto-ui`（`master`）三仓建立可回读的本地联合里程碑标签 **`v0.6-M5`**。

## 2. 架构方案

1. **单一主线候选冻结**：从 `auto-lang/master`（本案立案提交，相对 `master@16fe0633b0` 零代码增量）建立专树 `plan-1467-dev`，同级只读检出 `auto-parser@9413f7411e`、`auto-ui@1940ef376b`、`auto-web@f5ea2536d5`、`auto-down@ec81459e1b`（零符号链接），在独立材料根 `P=/home/zpm/autostack/plan-artifacts/plan-1467` 下按该唯一主线提交重新制备工具、前端生成包、双模式 Gen1 与回放包。
2. **三批交点统一复验**：按「模块装配与依赖 → Spark CT 入口 → 实现选择与隔离 → 离线 SDK / Parser-028 直读 / 方言插件复建回退 → 工程会话 / UI-289～292 三类宿主 → 冻结固定组并集与批量回归对账」六组（V-01～V-06）在单一提交上实跑，不允许用单案历史日志代替统一候选实测。
3. **独立复审与收口打标**：由全新独立上下文复审者完成 T-05 核查并提交 `docs/reviews/plan-1467.md`；通过后在 T-06 发布 `docs/reports/plan-1467.md`，统一修正 M4/M5 路线、版本路线、Design 78 与 `auto-parser` 路线中的滞后状态，归档并守卫清理专树，最后在三仓默认分支创建带注释标签 `v0.6-M5`（沿用 `v0.6-M3.5` 格式，显式声明 Spark 有条件签收范围、开放债务与 M8.5/M13 边界）。

## 3. 技术栈

Spark Linux ARM64（`aarch64-unknown-linux-gnu`）、Rust `cargo` / `nextest`（`--offline --locked`、日常 dev/debug 档，Gen1 另验 `release`）、Python 3.12（`scripts/fixed-tests.py`、`scripts/aace-module-dependencies.py`）、三仓隔离 worktree（无符号链接）。

## 4. 需求分析与背景调查

[M5 签收条件](../design/strategy/v06-m5-delivery-roadmap.md#signoff) · [M4 收尾与 1455 合流](../design/strategy/v06-m4-delivery-roadmap.md#entry) · [Design 78](../design/78-v06-aace-and-product-architecture.md) · [1454 签收报告](../reports/plan-1454.md) · [1455 合流报告](../reports/plan-1455.md)

- **前置全齐（15/15 已归档）**：
  - 前置与首批（5/5）：[1439](../reports/plan-1439.md)、[1441](../reports/plan-1441.md)、[1442](../reports/plan-1442.md)、[1443](../reports/plan-1443.md)、[1444](../reports/plan-1444.md)。
  - 第二批（6/6）：[1457](../reports/plan-1457.md)（`4399769018`）、[1458](../reports/plan-1458.md)（`8267d6e1f1`）、[1459](../reports/plan-1459.md)（`6dcd2ce92c`）、[1460](../reports/plan-1460.md)（`da56e1b784`）、[1461](../reports/plan-1461.md)（`f069d22c87`）、[1462](../reports/plan-1462.md)（`4ad1610d37`）。
  - 第三批（4/4）：[1463](../reports/plan-1463.md)（`c2c3f9a30f`）、[1464](../reports/plan-1464.md)（`941f026eec`）、[Parser-028](../../../auto-parser/docs/reports/plan-028.md)（`auto-parser/main@9413f7411e`）、[UI-292](../../../auto-ui/docs/reports/plan-292.md)（`auto-ui/master@1940ef376b`）。
- **十倍号主线批量回归**：`docs/plans/.last-batch-regression.json`（`master@16fe0633b0`）已覆盖 `f069d22c87`（全部 13/13 语言仓 M5 代码提交）：32/35 PASS、1 `NOT_APPLICABLE`（`infra-meter`）、2 FAIL（`a2r-std` 已知回环偶发，隔离重放 121/121 PASS `6.765s`；`web-delivery-controls` 既有 `D-BATCH-1440-WEB-MIGRATION-HISTORY-PIN`），0 新增红项。
- **滞后文档待同步**：`docs/roadmap-v0.6.md`（L163 仍记 `9/13`、`0/2`）、`docs/design/strategy/v06-m4-delivery-roadmap.md`（L22～25 仍记 1457 执行中 3/6 及外仓 0/6）、`docs/design/strategy/v06-m5-delivery-roadmap.md`（§4/§5 尚待登记签收号与结果）、`docs/design/78-v06-aace-and-product-architecture.md`、`auto-parser/docs/design/roadmap.md`。
- **工作区保护**：`auto-lang` 主检出保留无关脏文件 `crates/auto-host-runtime/src/host_runtime/time_shims.rs`（绝不暂存或还原）；`auto-ui` 主检出位于 `spark-desktop-parity` 且含大量无关在途改动（绝不触碰其工作树，只读 worktree 验证及在 `refs/heads/master` 打标）。

## 5. 详细设计

1. **组合冻结与历史对照**：记录 `M5-1467-C1` 的三仓提交、Cargo 锁 SHA-256、生成器源码与文法摘要、前端包/Gen1/工具摘要，并与 M4 C4（`a62544e3e8`）及 1455 合流点（`67eb8bdc2d`）逐项对照。
2. **统一候选六组复验（V-01～V-06）**：所有制备件均由 `M5-1467-C1` 单一主线提交现场生成，禁止复用旧案或跨提交预制目录。`auto-parser` 在 Linux ARM64 离线构建后立即还原已知的 1 行 `Cargo.lock`（`rustix`）漂移并核树干净。
3. **缺口与债务台账完整交接**：
   - 开放债务继续透明登记：`D-M4-1454-LOCKED-PROFILE-SUBSET`、`D-M4-1455-AUTOPARSER-1436-EOF`、`D-BATCH-1440-WEB-MIGRATION-HISTORY-PIN`。
   - M6 交接：1462 五类契约缺口（Rust 私有布局、四类诊断/错误编码、跨进程不透明句柄与引用计数、`HostExecPermit` 边界 ABI、以及 `auto-ui` 真实宿主尚未在产品路径采用 `M5PS/1` 的边界）、1463 保留的 `ace-aac-bridge`/`ace-av-core` CT 服务清单、1460 的 37 处调用归位及 `ace-source-query`/`ace-source-cte` 拆分边界。
   - M7 / Parser-022 交接：同配置第二获准生成器替换仍具名未验（1459/1461）、`c72274ca` 在 `age-h0` 上 1 行内部上下文槽诊断差额、Parser-028 首版子集（`auto-file-mode.at`/`auto-config.at` 返回 `ERR_UNSUPPORTED`）及完整纯 Auto 文法读入与五文件发射。
   - M8 / M8.5 交接：无 RACE 前端干净重建、产品 CLI `--ace-impl` 接线、1441/1460 保留待判的 `inventory::collect!` 与 `load_backend_cdylib`、Windows/Aunix 跨平台实测与默认 RACE→AACE 切换（最终 `v0.6` 标签留给 M13）。
4. **文档同步与 `v0.6-M5` 联合标签**：T-05 通过后，同步三仓/路线文档并归档本案；确认三仓默认分支干净落点后，分别创建本地带注释标签 `v0.6-M5` 并回读 `git show --no-patch v0.6-M5`。不执行 `git push`。

### 规范增量

本案无生产代码或契约变更（`new_spec_components: []`），不产生 SD 条目。各 M5 实施案已沉淀的 SD 规范（1442/1443/1457/1458/1459/1460/1461/1462/1463/1464 及 Parser-028）按既有文本核验。

## 6. 测试设计

只在 Spark Linux ARM64 验收。所有命令使用 `M5-1467-C1` 统一主线提交与现场预制件执行，统一并集前核对全机无并发 `cargo`/`rustc`/`nextest` 进程；逐项记录实际命令、通过/失败/忽略数与墙钟耗时。

| 用例 | 同版重放及独立判据 | 验收 |
|---|---|---|
| V-01 | **模块化、装配与依赖图（1441 + 1457 + 1464）**：`profile_identity` 纯 `std` 独立测试（6/6）；`prepare-m4-profile` 现场装配 `aac` 与 `auto-plain` 两档及 `--identity`；`python3 scripts/aace-module-dependencies.py --assembled x2 --identity x2 --check`（PASS，233 条导入/档）及依赖单元测试（39/39）；`m5-semantic-modules`（18/18）；`m5-frontend-cache`（23/23） | AC-01 |
| V-02 | **Spark CT 入口与双模式 Gen1（1463 + 1449）**：现场制备 `gen1/debug` 与 `gen1/release`；运行 `m5_spark_ct_entry`（8/8，真实 ELF `invoke_ct` 返回 `I32(42)` 与 8 类负控全拒）、`spark_hosted`（2/2） | AC-02 |
| V-03 | **ACE 实现选择与隔离（1460）**：`auto-host-runtime --lib`（148/148）、`auto-lang-ace-host --lib --test m5_ace_impl`（12/12）、`m5-ace-impl`（8/8，默认 RACE 离线无 AACE、显式 AACE 核工具/包、伪造/缺件/错代/异目标全拒且对侧启动 0）；核 37 处调用与原 10 待判在主线一致 | AC-03 |
| V-04 | **离线 SDK、Parser-028 直读与方言插件复建回退（1459 + Parser-028 + 1461）**：`m5-frontend-sdk`（19/19）、`m5-dialect-rebuild`（8/8，含 `env -i` 离线复建、APG1→APG2 效果、6 类坏包保旧、缓存隔离与回退、`.m5sdk` 贯通）；只读 `../auto-parser@9413f74` 跑 `plan028_overlay_reader`（4/4）与 `plan021_m5_sdk_and_plugins`（2/2），运行后还原 `Cargo.lock` 确认树干净 | AC-04 |
| V-05 | **工程会话与三类宿主 UI 集成（1458 + UI-292 + 1462）**：现场制备三份前端包（`rules-v1`、`rules-age-component-v1`、`rules-age-package-v1`）；运行 `m5-project-session`（9/9）、`m5-host-session`（8/8 + CLI `verify-joint`）；只读 `../auto-ui@1940ef37` 以本轮主线生成包与 `gen1/debug` 实跑 UI-289 `m4_aace_diagnostics`（10/10）、UI-292 `m5_aace_component_diagnostics`（7/7）、UI-290 `m4_aace_checked_events`（10/10）、UI-291 `m4_aace_component_event_arguments`（10/10）及默认 RACE LSP（8/8） | AC-05 |
| V-06 | **统一冻结固定组并集、批次对账与缺口交接**：现场制备 8 个 1452 回放包；单实例运行 Spark 适用固定组并集 `auto-host-runtime`、`auto-ace-config`、`ace-aac-frontend`（156/0/3）、`ace-aac-incremental`（41/0/0）、`ace-aac-bridge`（11/0/0）、`ace-aac-gen1`（53/0/0）确认 `gate_passed=true`；核 `docs/plans/.last-batch-regression.json`（`16fe0633b0` 覆盖 `f069d22c87`）对本案零代码漂移；逐条核准开放债务与 M6/M7/M8/M8.5 交接清单 | AC-06 |

## 7. 验收标准

- AC-01 · work · V-01 全部通过：纯 `std` 身份模块、九模块语义装配（F/T）、依赖检查与解析缓存于统一主线提交上可复验。
- AC-02 · work · V-02 全部通过：Spark 原生 ELF CT 入口与双模式 Gen1 在统一主线提交上实跑通过。
- AC-03 · work · V-03 全部通过：默认 RACE 与显式 AACE 选择、隔离与负控实跑通过，37 处调用与原 10 待判归位可追溯。
- AC-04 · work · V-04 全部通过：离线 SDK、Parser-028 纯 Auto 直读、1461 方言插件离线复建与回退在统一主线与 `auto-parser@9413f74` 上实跑通过；同配置第二获准生成器具名保留为未验项。
- AC-05 · work · V-05 全部通过：工程会话、三类宿主联验及 `auto-ui@1940ef37` 四套真实 AACE 套件＋默认 RACE 对照均使用本轮主线生产件实跑通过；`auto-ui` 未在产品宿主采用 `M5PS/1` 的边界如实登记。
- AC-06 · work · V-06 全部通过：Spark 适用固定组并集 `gate_passed=true`，批次回归零代码漂移，开放债务与 M6/M7/M8/M8.5 交接清单完整准确。
- AC-07 · review · 独立复审者独立复核版本组合、V-01～V-06 证据、开放债务与边界，抽检重放关键交点与负控，给出 `PASS` 结论并提交 `docs/reviews/plan-1467.md`。
- AC-08 · merge · 发布 `docs/reports/plan-1467.md`，同步 M4/M5 路线、版本路线、Design 78 与 `auto-parser` 路线文档，归档本案并完成零符号链接守卫清理；在 `auto-lang/master`、`auto-parser/main`、`auto-ui/master` 三仓建立并回读本地带注释标签 `v0.6-M5`（无远端推送，保留无关工作树改动与只读 `aace-dev`）。

## 8. 执行步骤

专树组 `/home/zpm/.codex/worktrees/lang-1467/`（`auto-lang` 分支 `plan-1467-dev`，同级只读检出 `auto-parser@9413f74`、`auto-ui@1940ef37`、`auto-web@f5ea253`、`auto-down@ec81459`，严禁任何符号链接）；材料目录 `P=/home/zpm/autostack/plan-artifacts/plan-1467`。`auto-lang` 提交一律使用 `LC_ALL=C git commit`。

- [ ] T-01 · work · 冻结 `M5-1467-C1`，建立五仓隔离专树与材料目录 `P`，按统一主线提交现场制备工具、三份前端包、双模式 Gen1 与回放包。AC-01～06。
- [ ] T-02 · work · 在 `M5-1467-C1` 实跑 V-01、V-02、V-03，记录完整套件、逐例/总墙钟耗时与身份摘要。V-01～03，AC-01～03。
- [ ] T-03 · work · 在 `M5-1467-C1` 实跑 V-04、V-05（含只读 `auto-parser@9413f74` 与 `auto-ui@1940ef37` 实跑），记录完整证据。V-04～05，AC-04～05。
- [ ] T-04 · work · 核机器独占后在 `M5-1467-C1` 实跑 V-06（Spark 固定组并集、批次对账、开放债务与 M6/M7/M8/M8.5 缺口核验），写全 §9 并在 `plan-1467-dev` 提交计划更新。V-06，AC-06。
- [ ] T-05 · review · 独立上下文复审子代理复核 §9 证据、抽检重放关键交点/负控并审阅 M6/M8 交接与债务台账，写入并提交 `docs/reviews/plan-1467.md`（`PASS`）。AC-07。
- [ ] T-06 · merge · 发布 `docs/reports/plan-1467.md`，同步 M4/M5 路线、版本路线、Design 78 与 `auto-parser` 路线，归档 `PLAN-1467` 并 `--ff-only` 合回 `master`，守卫清理五仓专树与 `P`，登记保留策略，在三仓创建并回读本地带注释标签 `v0.6-M5`。AC-08。

## 9. 复审记录

2026-12-25 · stage: new · PLAN-1467 r1 · outcome: pass · next: work / T-01。M5 三仓 15/15 实施案与十倍号 1460 主线批次回归（`master@16fe0633b0`）已齐备，于 Spark `master` 取号立案并准备在 `M5-1467-C1` 统一主线组合上执行跨仓联合复验与收尾打标。本次仅立案，未运行 §6。
