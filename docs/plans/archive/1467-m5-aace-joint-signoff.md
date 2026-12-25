---
plan_id: PLAN-1467
status: archived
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
current_step: 6
total_steps: 6
---

# [PLAN-1467] M5 · Spark 联合冻结、复验、签收与 M4/M5 收尾打标

## 0. 变更摘要

**P1 · archived 6/6 · M5（Spark Linux ARM64）已由统一主线候选 `M5-1467-C1` 完成有条件联合签收并归档，三仓已建立本地联合里程碑标签 `v0.6-M5`。** 见[联合签收报告](../../reports/plan-1467.md)与[独立终审](../../reviews/plan-1467.md)。

- **合流现状确认**：M4 已于 [PLAN-1454](1454-m4-aace-joint-signoff.md)（`aace-dev@a62544e3e8`）签收并经 [PLAN-1455](1455-m4-aace-mainline-integration.md) 合入 `auto-lang/master@67eb8bdc2d`（`aace-dev` 按规约只读保留）；M5 三仓 15/15 实施案（语言仓 13/13、解析器仓 Parser-028 1/1、UI 仓 UI-292 1/1）及十倍号 1460 主线批量回归（`master@16fe0633b0`）均已落地各仓默认分支。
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

[M5 签收条件](../../design/strategy/v06-m5-delivery-roadmap.md#signoff) · [M4 收尾与 1455 合流](../../design/strategy/v06-m4-delivery-roadmap.md#entry) · [Design 78](../../design/78-v06-aace-and-product-architecture.md) · [1454 签收报告](../../reports/plan-1454.md) · [1455 合流报告](../../reports/plan-1455.md)

- **前置全齐（15/15 已归档）**：
  - 前置与首批（5/5）：[1439](../../reports/plan-1439.md)、[1441](../../reports/plan-1441.md)、[1442](../../reports/plan-1442.md)、[1443](../../reports/plan-1443.md)、[1444](../../reports/plan-1444.md)。
  - 第二批（6/6）：[1457](../../reports/plan-1457.md)（`4399769018`）、[1458](../../reports/plan-1458.md)（`8267d6e1f1`）、[1459](../../reports/plan-1459.md)（`6dcd2ce92c`）、[1460](../../reports/plan-1460.md)（`da56e1b784`）、[1461](../../reports/plan-1461.md)（`f069d22c87`）、[1462](../../reports/plan-1462.md)（`4ad1610d37`）。
  - 第三批（4/4）：[1463](../../reports/plan-1463.md)（`c2c3f9a30f`）、[1464](../../reports/plan-1464.md)（`941f026eec`）、[Parser-028](../../../../auto-parser/docs/reports/plan-028.md)（`auto-parser/main@9413f7411e`）、[UI-292](../../../../auto-ui/docs/reports/plan-292.md)（`auto-ui/master@1940ef376b`）。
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

- [x] T-01 · work · 冻结 `M5-1467-C1`，建立五仓隔离专树与材料目录 `P`，按统一主线提交现场制备工具、三份前端包、双模式 Gen1 与回放包。AC-01～06。
- [x] T-02 · work · 在 `M5-1467-C1` 实跑 V-01、V-02、V-03，记录完整套件、逐例/总墙钟耗时与身份摘要。V-01～03，AC-01～03。
- [x] T-03 · work · 在 `M5-1467-C1` 实跑 V-04、V-05（含只读 `auto-parser@9413f74` 与 `auto-ui@1940ef37` 实跑），记录完整证据。V-04～05，AC-04～05。
- [x] T-04 · work · 核机器独占后在 `M5-1467-C1` 实跑 V-06（Spark 固定组并集、批次对账、开放债务与 M6/M7/M8/M8.5 缺口核验），写全 §9 并在 `plan-1467-dev` 提交计划更新。V-06，AC-06。
- [x] T-05 · review · 独立上下文复审子代理复核 §9 证据、抽检重放关键交点/负控并审阅 M6/M8 交接与债务台账，写入并提交 `docs/reviews/plan-1467.md`（`PASS`）。AC-07。
- [x] T-06 · merge · 发布 `docs/reports/plan-1467.md`，同步 M4/M5 路线、版本路线、Design 78 与 `auto-parser` 路线，归档 `PLAN-1467` 并 `--ff-only` 合回 `master`，守卫清理五仓专树与 `P`，登记保留策略，在三仓创建并回读本地带注释标签 `v0.6-M5`。AC-08。

## 9. 复审记录

2026-12-25 · stage: new · PLAN-1467 r1 · outcome: pass · next: work / T-01。M5 三仓 15/15 实施案与十倍号 1460 主线批次回归（`master@16fe0633b0`）已齐备，于 Spark `master` 取号立案并准备在 `M5-1467-C1` 统一主线组合上执行跨仓联合复验与收尾打标。本次仅立案，未运行 §6。

---

### 2026-12-25 · stage: work (T-01～T-04) · PLAN-1467 r1 · outcome: pass · next: review / T-05

- **执行环境与约束核查**：Spark Linux ARM64（`Linux spark-805f 6.11.0-1014-nvidia aarch64`）、`rustc 1.100.1 (20ddd0171 2026-11-25)`、`cargo 1.100.1 (3acc79c0c 2026-11-05)`、`Python 3.12.3`；隔离五仓专树 `G=/home/zpm/.codex/worktrees/lang-1467`（`find "$G" -type l` 恒为 **0 符号链接**），材料根 `P=/home/zpm/autostack/plan-artifacts/plan-1467`；**零产品代码改动**，四只读兄弟仓 `git status --short` 始终为空（`auto-parser` 离线运行后均立即 `git checkout -- Cargo.lock` 还原已知 1 行 `rustix` 漂移）。完整冻结清单落盘于 `$P/freeze/manifest.txt`。

#### 1. `M5-1467-C1` 统一冻结清单与 C4 / 1455 基线对照（T-01）

| 仓 / 工件 | `M5-1467-C1` 冻结值 | 与 M4 C4（`a62544e3e8`）/ 1455（`67eb8bdc2d`）对照 |
|---|---|---|
| `auto-lang` | `plan-1467-dev@9c642cd295200e58f4a028ab8dd12c4b59c9baba` | 距 C4 `346` 提交；距 1455 M2 `71` 提交（`111 files, +31090/-1311`）；距批次覆盖点 `f069d22c87` 仅 3 个 `docs/plans/` 文档文件（0 代码漂移） |
| `auto-parser` | detached `9413f7411e2f8ffb95b49a1fb9a18924aa696bb9` | 含 Parser-028（`939d0eb2`）；`git diff c72274ca..HEAD -- crates/auto-parser-{core,dialect,cli}/src` 为空（生成器源码 0 改动） |
| `auto-ui` | detached `1940ef376b292372411b740cf748c8a5ebf4ce7a` | 含 UI-289/290/291/292（`a7d27487`）；与 C4 `Cargo.lock` 逐字节一致 |
| `auto-web` / `auto-down` | `f5ea2536d59ec9147fb449eab28cabcbab81c5ae` / `ec81459e1beb996235032d3f077124276cb858ab` | 只读同级构建依赖，0 diff |
| `auto-lang/Cargo.lock` | `sha256: aba6d7b21335277eb69633b699d50dda64beb3b8b4ddf07e5c7fbf33533016e3` | 与 1455 M2 (`67eb8bdc2d`) **0 diff** |
| `auto-parser/Cargo.lock` | `sha256: e33f47a62a0d4be5f1cfaf0cabdb25ee9507015da83c0143189a8848b6eca640` | 与 Parser-028 冻结锁一致（运行后均还原 0 diff） |
| `auto-ui/Cargo.lock` | `sha256: 6f07ec9ccbb3ffb2375a906de8e28b798ffae9b285623fae78ef808369cb3894` | 与 C4 (`5edaca1e`) **逐字节一致** |
| `grammars/auto-source.at` | `sha256: f5d5b424d6fb98207410b9eab2d0864fd2b5ab8d7f977f0bfdef66fa1a55a988` | Git blob `c11b03e0…`：C4 == 1455 M2 == C1（4 份 overlays 亦三方 100% 一致：`auto-age` `57851d77…`、`auto-config` `29d5dfb6…`、`auto-file-mode` `256f3241…`、`auto-ui-component` `b953c248…`） |
| `m4-project-check` 前端三包 | `rules-v1`: `d7aba38612bd0ff7c4a90e70ebbb66281cd5728c0744e01bffa6aca7d61a9e17`<br>`rules-age-component-v1`: `1da2f35d68ba6a0fc4635781c6f5276d4ea380203f3aabc769c017ea7ab2f124`<br>`rules-age-package-v1`: `a43411696c035b8ba76f1091f9b556031c3ea213719102c44db0170e62956d20` | **三包均与 M4 C4 及 1455 M2 逐字节一致**（制备耗时 `21.661s` / `16.225s` / `17.674s`） |
| `m5-project-session` 前端两包 | `rules-v1`: `4b38015fd11b4257bc96d8532992e506ec2f44bb63f570d641bced7ee6ffe07c`<br>`rules-age-component-v1`: `f434e255aa035a48f7f38b8b04d171ed0ece11da54b0d68eef2876bd87ba9456` | **两包均与 PLAN-1458 / 1462 逐字节一致**（制备耗时 `31.745s` / `26.348s`） |
| Gen1 `debug`（`direct-ac`/`cranelift`） | package `d08210d6a83371fcc6ef66e670a288257060ace998cc205af842a066254da494`<br>compiler `7416a23b8bd80d3dfa27c27d7db8b903f1dfc31896f89ea8738022fc6c67057c` | package 与 PLAN-1462/1463 一致（较 C4 变化源于 1463 `ct_domains_{win,lnx}.at`）；冷建 `17.226s`（`m4ce-id` `0.204s`） |
| Gen1 `release`（`a2r`/`rustc-llvm`, `opt-level=3`） | package `d08210d6a83371fcc6ef66e670a288257060ace998cc205af842a066254da494`<br>compiler `28f1aeb38d77668c3ce0f210ccbaa82bf7d97ee1bf870ffc46674df78711ea2c` | **compiler 与 M4 C4 / 1455 M2 逐字节一致**；冷建 `72.333s`（`m4ce-id` `0.171s`） |
| 8 份 1452 回放包（`$P/replay-artifacts/generated-replay`） | `generated-scalar` `cb499b6f…`、`generated-auto` `1e5a4881…`、`native-generated-{scalar,auto,age-h0,age-component}` `74c8b0cb…`/`77e978ce…`/`273089a3…`/`bdf188bc…`、`native-handwritten-{scalar,auto}` `0b0e63e4…`/`04a4d178…` | 现场由 `m4-generated-replay` 统一制备（合计 `114.008s`） |
| 关键工具二进制 SHA-256（节选，全表见 `manifest.txt`） | `ace-aac-bridge` `b649d22f…`、`gen1-worker` `e565d226…`、`prepare-gen1(rel)` `95dc7528…`、`prepare-m4-profile` `3d640aac…`、`m4-project-check` `25bf85f3…`、`m4-checked-events` `b920ed04…`、`m5-module-inputs` `21afa752…`、`m5-project-session` `89f04b7a…`、`m5-host-session` `68ec0e12…`、`m5-dialect-rebuild` `0a1b90b2…`、`m5-ace-impl` `9218dcc4…`、`auto-parser(rel)` `6af95f28…`、`libace_collections_runtime.a` `48dd5f5e…` | 全部由 `M5-1467-C1` 现场构建（`runtime-dev` `1.174s`、gen1 debug `33.199s`、`prepare-gen1` rel `64.219s`、syntax tools `16.042s`、`m5-ace-impl` `34.425s`、`auto-parser` rel `129.379s`；UI-291 harness `0.107s`） |

#### 2. 统一候选六组复验实测结果（V-01～V-06，T-02～T-04）

| 组别 | 套件 / 检查项 | 通过 / 失败 / 忽略 | 墙钟耗时（执行耗时） | 日志路径（`$P/logs/`） |
|---|---|---:|---:|---|
| **V-01** | `profile_identity.rs` 纯 `std` `rustc --test` | **6 / 0 / 0** | `0.227s` (`0.00s`) | `v01-profile-identity.log` |
| **V-01** | `prepare-m4-profile` (`aac` + `auto-plain`) + `m5-module-inputs --identity` | **PASS**（25/25 OK ×2） | `0.223s`+`0.170s`+`13.760s` | `t01-prep-profile-*.log` / `t01-prep-module-inputs-identity.log` |
| **V-01** | `aace-module-dependencies.py --assembled ×2 --identity ×2 --check` | **PASS**（231+2=233 导入/档，0 违例，0 缺口） | `15.631s` | `v01-module-deps-check.log`（图/摘要 `v01-dep-{graph,summary}.json`） |
| **V-01** | `test_aace_module_dependencies.py`（`--prepare` `81.988s` 后实跑） | **39 / 0 / 0** | `104.839s` (`105.775s`) | `v01-module-deps-test-{prepare,run}.log` |
| **V-01** | `ace-aac-syntax-conformance --example m5-semantic-modules`（层 F/T） | **18 / 0 / 0** | `45.380s` (`8.21s`) | `v01-m5-semantic-modules.log` |
| **V-01** | `m5-frontend-cache`（prepare `auto` `24.312s` + `auto-plain` `24.036s`） | **23 / 0 / 0** | `16.512s` (`14.03s`) | `v01-m5-frontend-cache.log` |
| **V-02** | `ace-aac-bridge --test m5_spark_ct_entry`（`--test-threads=1`，`gen1/debug`） | **8 / 0 / 0** | `24.084s` (`14.45s`) | `v02-m5-spark-ct-entry.log` |
| **V-02** | `ace-aac-bridge --test spark_hosted`（`--test-threads=1`） | **2 / 0 / 0** | `5.326s` (`2.67s`) | `v02-spark-hosted.log` |
| **V-02** | `portable_frontend m4::checked_events`（`gen1/debug` vs `gen1/release`） | **12 / 0 / 0** · **12 / 0 / 0** | `11.192s` (`6.52s`) · `0.320s` (`0.18s`) | `v02-checked-events-{debug,release}.log` |
| **V-02** | `ace-aac-gen1-conformance --features spark-integration --test spark_gen1`（双模式） | **5 / 0 / 0** · **5 / 0 / 0** | `37.074s` (`32.93s`) · `24.557s` (`24.42s`) | `v02-spark-gen1-{debug,release}.log` |
| **V-03** | `auto-host-runtime --lib`（净 RACE，无 `AAC1053_GEN1_DIR`） | **148 / 0 / 0** | `12.194s` (`0.30s`) | `v03-auto-host-runtime.log` |
| **V-03** | `auto-lang-ace-host --lib --test m5_ace_impl`（净 RACE） | **12 / 0 / 0**（10 lib + 2 test） | `40.206s` (`0.30s`) | `v03-auto-lang-ace-host.log` |
| **V-03** | `auto-lang-ace-host --example m5-ace-impl`（`--test-threads=1`） | **8 / 0 / 0** | `22.111s` (`18.06s`) | `v03-m5-ace-impl.log` |
| **V-03** | 37 处调用点与 10 处待判台账核对（`docs/guides/aace-module-dependencies.md`） | **PASS**（37 条、10 待判、与 `master` 0 字节差） | `<0.1s` | `v01-dep-summary.json` |
| **V-04** | `ace-aac-syntax-conformance --example m5-frontend-sdk` | **19 / 0 / 0** | `20.278s` (`17.51s`) | `v04-m5-frontend-sdk.log` |
| **V-04** | `ace-aac-syntax-conformance --example m5-dialect-rebuild`（`--test-threads=1`） | **8 / 0 / 0** | `53.176s` (`49.79s`) | `v04-m5-dialect-rebuild.log` |
| **V-04** | 只读 `auto-parser@9413f74`：`plan028_overlay_reader`（`PARSER028_INPUT_ROOT=$G/auto-lang`） | **4 / 0 / 0** | `1.794s` (`0.23s`) | `v04-autoparser-plan028.log` |
| **V-04** | 只读 `auto-parser@9413f74`：`auto-parser-cli --test plan021_m5_sdk_and_plugins` | **2 / 0 / 0** | `2.232s` (`0.60s`) | `v04-autoparser-plan021.log` |
| **V-05** | `ace-aac-syntax-conformance --example m5-project-session` | **9 / 0 / 0** | `8.280s` (`5.97s`) | `v05-m5-project-session.log` |
| **V-05** | `ace-aac-syntax-conformance --example m5-host-session`（`--test-threads=4`） | **8 / 0 / 0** | `9.814s` (`7.36s`) | `v05-m5-host-session.log` |
| **V-05** | `m5-host-session verify-joint`（CLI 联合见证） | **PASS**（`status=ok`, `m5ps_executed=3`, `m4ce_calls=3`, `final_stats` 全归零） | `7.103s` | `v05-m5-host-session-verify-joint.log` |
| **V-05** | 只读 `auto-ui@1940ef37` UI-289：`auto-lsp --test m4_aace_diagnostics`（`M4_AACE_LSP=1`） | **10 / 0 / 0**（0 skip） | `51.867s` (`9.02s`) | `v05-ui289-m4-aace-diagnostics.log` |
| **V-05** | 只读 `auto-ui@1940ef37` UI-292：`auto-lsp --test m5_aace_component_diagnostics` | **7 / 0 / 0**（0 skip） | `16.429s` (`8.06s`) | `v05-ui292-m5-aace-component-diagnostics.log` |
| **V-05** | 只读 `auto-ui@1940ef37` UI-290：`age-ace-session --test m4_aace_checked_events` | **10 / 0 / 0**（0 skip） | `28.309s` (`6.77s`) | `v05-ui290-m4-aace-checked-events.log` |
| **V-05** | 只读 `auto-ui@1940ef37` UI-291：`auto-ui-tools --features linux-x11 --test m4_aace_component_event_arguments` | **10 / 0 / 0**（0 skip） | `82.016s` (`5.76s`) | `v05-ui291-m4-aace-component-event-arguments.log` |
| **V-05** | 只读 `auto-ui@1940ef37` 默认 RACE LSP：`integration_test` + `lsp_protocol_test` | **8 / 0 / 0**（4 + 4） | `5.243s` (`0.01s`) | `v05-ui-default-race-lsp.log` |
| **V-06** | Spark 适用冻结固定组并集（6 组，单实例空闲机） | **410 / 0 / 16**（`gate_passed=true`） | 制备 `124.984s` / 运行 `224.310s`（驱动 `222.422s`） | `v06-fixed-{prep,run}.log` & `$P/fixed-run/results.json` |

- **V-06 固定组并集逐组明细**（`AAC1053_GEN1_DIR=$P/gen1/debug`、`AUTO_PLAN_ARTIFACTS=$P/replay-artifacts`、`source_state == prepared_source_state == 660160701cc75099d9c8dc8cd5e76a340c949d917281839f936532a442848dea`、`config_sha256: 2f9da792…`、`results_sha256: de2241dd…`、`not_run=0`）：
  - `auto-host-runtime`：PASS，**148** 执行 / 0 失败 / 0 排除（`0.585s`）
  - `auto-ace-config`：PASS，**1** 执行 / 0 失败 / 0 排除（`0.236s`）
  - `ace-aac-frontend`：PASS，**156** 执行 / 0 失败 / 3 既有 ignored（`202.782s`）
  - `ace-aac-incremental`：PASS，**41** 执行 / 0 失败 / 0 排除（`9.659s`）
  - `ace-aac-bridge`：PASS，**11** 执行 / 0 失败 / 0 排除（`1.124s`）
  - `ace-aac-gen1`：PASS，**53** 执行 / 0 失败 / 13 既有 Windows/PE/全量自举 ignored（`7.953s`）
- **十倍号主线批量回归零代码漂移核对**：`docs/plans/.last-batch-regression.json`（`master@16fe0633b0`）已覆盖 `f069d22c873482e1b66909e0dc652e4655c022b1`（全部 13/13 语言仓 M5 实现提交；32/35 PASS、1 `NOT_APPLICABLE` `infra-meter`、2 FAIL 为 `a2r-std` 隔离重放 121/121 PASS `6.765s` 与既有 `D-BATCH-1440-WEB-MIGRATION-HISTORY-PIN`，0 新增红项）；`git diff --stat f069d22c87..9c642cd295` 仅含 `docs/plans/.last-batch-regression.json`、`docs/plans/.next-id`、`docs/plans/1467-m5-aace-joint-signoff.md`（严格零代码漂移）。
- **执行期命令参数校准透明记录（零产品/测试失败）**：(1) V-02 首次调用 `m4::checked_events` 误用 `--test conformance` 且 `spark_gen1` 缺 `--features spark-integration`，补齐 `--features portable-frontend --test portable_frontend` 与 `--features spark-integration` 后全绿；(2) V-04 首次调用 `plan028_overlay_reader` 未设 `PARSER028_INPUT_ROOT`，实证其 fail-closed 拒绝回退默认路径，显式传入 `$G/auto-lang` 后 4/4 PASS（且 `plan021_m5_sdk_and_plugins` 归属 `-p auto-parser-cli`）；(3) V-06 包装脚本首跑误用 Bash 只读内建变量名 `GROUPS`，改名 `FIXED_GROUPS` 后单次通过。

#### 3. 开放债务与 M6 / M7 / M8 / M8.5 交接台账核验（V-06）

- **开放债务（3 项，均已透明登记于 `docs/plans/KNOWN-DEBT-AND-RISKS.md`，不阻塞 Spark M5 有条件签收）**：
  1. `D-M4-1454-LOCKED-PROFILE-SUBSET`（OPEN，1429/1451 文法与重锁维护方）：锁定生成 profile 是手写 `aac` 文法子集，1450 `component-selectday` 继续由 `m4-checked-events` 与 UI-291 覆盖。
  2. `D-M4-1455-AUTOPARSER-1436-EOF`（OPEN，`auto-parser` AACE codegen + 重锁维护方）：`auto-parser@c72274ca` `p_end_list_step` 缺 `top == 0 &&`，`generated_profiles.rs` 仅对 `config-document` 保留精确 3 行暂行守卫。
  3. `D-BATCH-1440-WEB-MIGRATION-HISTORY-PIN`（OPEN，主线测试治理维护方）：`web-delivery-controls` 18/19，Spark 检出缺历史对象 `e45399a63`。
- **M6 交接清单**（来源：1457、1460、1462、1463、1464）：
  - **1462 五类契约缺口**：(a) `age_session_core.rs`/`checked_events.rs`/`m5-host-session.rs` 对 `ace_core`/`ace_av_core` 私有 Rust 布局与非标量 owned 全局单元所有权规则的依赖；(b) 四套并存错误/诊断编码（`M5PS/1`、`M4CE/1` JSON、`ace_core::Diagnostic`、`AceOutcome`）待统一版本化 ABI；(c) `check_session.at` 固定容量表与跨进程不透明句柄/引用计数/取消传播（含 1462 复审 O-1 `request_id` 交叉校验）；(d) `HostExecPermit` 上升为服务边界 ABI 与 Rust↔Auto 进程内双向调用评估；(e) **`auto-ui` 生产宿主目前仍走 `M4PC/1`/`M4CE/1` 单次调用，尚未在产品路径采纳 `M5PS/1` 持有会话（如实登记，未代签）**。
  - **1463 保留受限 Rust 服务清单**：`ace-aac-bridge`（`--exchange`/`--worker`、AQ01/AR01 帧校验与进程树回收）、`ace-av-core`/`ace-av` CT 受检执行与 ABC 重验、`ace-collections-runtime` 与 `ace-native`（ARM64 ELF 发射）。
  - **1460 / 1457 / 1464 边界**：37 处调用点与原 10 条待判已全部归位（6 条 1463 实证保留桥服务、2 条 RACE 产品运行入口归 M8/M8.5、2 条 `inventory::collect!`/`load_backend_cdylib` 维持待判）；`ace-source-query`/`ace-source-cte` 拆分与层 F/T 是否升格为稳定服务接口归 M6。
- **M7 / Parser-022 交接清单**（来源：1459、1461、Parser-028）：
  - **同配置更换第二个获准生成器（具名未验）**：当前仅有一个获准生成器 `auto-parser@c72274ca`，未伪造第二生成器；
  - `c72274ca` 在 `age-h0` 拒绝 `samples/age-component.at` 时与 Rust 存在 1 条内层 `contextual-slot` 诊断差额；
  - Parser-028 为首版纯 Auto Overlay 直读子集（`auto-file-mode.at`/`auto-config.at` 等返回 `ERR_UNSUPPORTED`），完整纯 Auto 文法读取与五文件纯 Auto 发射归 M7/Parser-022。
- **M8 / M8.5 / M13 交接清单**：
  - M8：无 RACE 前端净仓重建；
  - M8.5：产品 CLI `--ace-impl=rust|auto` 接线与 `HostBackendSelection` 对齐、1460 保留待判两项核定、Windows/Aunix 跨平台实机验收、真实 IDE/Wayland 交互及默认 RACE→AACE 切换（Spark Linux 上 `ace-host`/`ace-facade` 因 `toolchains.json` Windows `.lib` 命名继续明确标记为平台不适用）；
  - M13：最终 `v0.6` 正式里程碑标签。

---

### 2026-12-25 · stage: review (T-05) · PLAN-1467 r1 · review_scope: final · outcome: pass · next: merge / T-06

- **受审基线**：`plan-1467-dev@e4d53f47b924a07ef7c4f9136293ea624ca636cd`（base `9c642cd295`），五仓只读/隔离树全干净、0 符号链接、零代码变动、零 SD 增量；三仓 `Cargo.lock`、`grammars/auto-source.at` 与 `$P/fixed-run/results.json` SHA-256 及 V-01～V-06 证据全项吻合。
- **独立重放抽检**：Replay A（`aace-module-dependencies.py --check` PASS `15.707s`）、Replay B（`m5_ace_impl` 2/2 `0.543s` + `m5-ace-impl` 缺件 fail-closed 与 8/8 PASS `18.419s`）、Replay C（跨仓 `auto-parser` `plan028_overlay_reader` 无 `PARSER028_INPUT_ROOT` 0/4 fail-closed + 传入后 4/4 PASS `1.954s` 并立即还原 `Cargo.lock`）、Replay D（`m5-host-session verify-joint` PASS `7.145s` + 跨仓 `auto-ui` UI-292 7/7 PASS `8.295s` + `m4-checked-events` `baseline-a2r` 负控 `exit 3` 拒绝 + release `m4::checked_events` 12/12 PASS `0.339s`）。
- **结论与下步**：`AC-01`～`AC-07` 全部达成，3 项开放债务与 M6/M7/M8/M8.5/M13 边界核实无阻塞发现；详见正式复审记录 [plan-1467.md](../../reviews/plan-1467.md)。推荐推进 **T-06（merge）** 发布报告、同步文档、归档清理并在三仓打本地标签 `v0.6-M5`。

---

### 2026-12-25 · stage: merge (T-06) · PLAN-1467 r1 · outcome: archived (6/6)

- **发布与同步**：已发布联合签收报告 `docs/reports/plan-1467.md`，同步更新 `docs/roadmap-v0.6.md`、`docs/design/strategy/v06-m4-delivery-roadmap.md`、`docs/design/strategy/v06-m5-delivery-roadmap.md`（r17）、`docs/design/78-v06-aace-and-product-architecture.md` 与 `auto-parser/docs/design/roadmap.md`（r11）。
- **合回与变基说明**：`plan-1467-dev` 为纯文档提交（零生产代码改动、零 SD 增量），合回 `master` 时在并行合入的独立 `PLAN-1466`（`20cc15202b`，M5 范围外）之上线性变基并 `--ff-only` 落地，保留 `crates/auto-host-runtime/src/host_runtime/time_shims.rs` 未暂存改动与只读 `aace-dev@a62544e3e8`。
- **归档、清理与打标**：已归档至 `docs/plans/archive/1467-m5-aace-joint-signoff.md`，守卫清理五仓专树 `/home/zpm/.codex/worktrees/lang-1467`（0 符号链接）与 `/home/zpm/autostack/plan-artifacts/plan-1467`，更新保留策略登记，并在 `auto-lang/master`、`auto-parser/main`、`auto-ui/master` 三仓建立并回读本地带注释标签 `v0.6-M5`（未推送远端）。
