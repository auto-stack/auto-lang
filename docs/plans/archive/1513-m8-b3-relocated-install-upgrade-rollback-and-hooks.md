---
plan_id: PLAN-1513
status: archived
feature_name: "M8 B3 · 无源码树安装、跨版升级保数据、故障回退与 AutoOS 宿主打包及 CS-34..37 对账"
author: [Antigravity]
created_at: 2026-12-27
updated_at: 2026-12-27
plan_revision: 1
priority: P1
depends_on: [PLAN-1507, PLAN-1510]
supersedes_spec_components: []
new_spec_components: []
touched_goals: []
affects: [auto-lang/auto-host-runtime, auto-os, auto-man]
current_step: 6
total_steps: 6
---

# [PLAN-1513] M8 B3 · 无源码树安装、跨版升级保数据、故障回退与 AutoOS 宿主打包及 `CS-34..37` 对账

## 0. 变更摘要

在 Spark Linux ARM64 上对 M8 脱 RACE 净仓候选的 **安装、跨版本升级保用户数据、损坏/错目标/缺库拒控、整包回退恢复** 及 **`CS-34..37` 产品运行钩子** 进行无源码树隔离演练：
1. 在完全脱离仓库源码树的干净安装根（`$P/install-root`，最小 `PATH`、`CARGO_NET_OFFLINE=true`）将 `m8.aace-sdk/1` 工具链与 AACE 候选应用包（含静态 ELF64 与 `aav` 载荷 + 用户配置/数据目录）安装落地并校验零符号链接、零绝对路径、零 RACE/手写源码依赖；
2. 演练完整生命周期：**冷装 v1 → 写入并校验用户持久化数据 → 升级到 v2（新 `sdk_digest`/应用摘要 + 独立缓存槽）并验证用户数据逐字节保留与新功能生效 → 注入 3 类损坏升级包（二进制 1B 篡改、`EM_X86_64` 错目标归档、缺运行库/缺清单）全部安装前 fail-closed 拒控且不破坏 v2 与用户数据 → 显式回退至 v1 并验证用户数据完好与复跑通过**；
3. 结合只读 `auto-os`（`main` / `v0.6-M3.5`）、`auto-man@599270eb` 与 `auto-ui@7628a783` 完成 `SVC-13` `CS-34..37` 产品运行钩子的 M8 实态对账（保持 RACE 默认，不提前删钩子、不改 `auto-man` 默认入口）。

## 1. 目标

1. 交付 `scripts/m8_b3_install_upgrade_verify.py`，以真实 `PLAN-1510` SDK 与 `m8-aace-cli` 在仓外干净根完整演练安装、持久化、跨版升级、3 类损坏拒控与原子回退（含 `m8_isolation_audit.py` 零违例校验与省略 `--ace-impl` 仍保持默认 RACE 证明）；
2. 完成 `CS-34`、`CS-35`、`CS-36`、`CS-37`（`SVC-13` 产品运行钩子）与只读 `auto-os` 打包脚本/清单映射的实盘对账，明确每一条钩子在 M8 期间的保留理由与 M8.5-E 切换处置路径；
3. 交付快速负控自测 `scripts/test_m8_b3_install_upgrade_verify.py`（`<= 10.000s`，零隐式构建）与 `docs/guides/m8-install-upgrade-and-hooks.md`。

## 2. 架构方案

1. **`scripts/m8_b3_install_upgrade_verify.py`**：
   - `--run --out "$P/m8-b3"`：
     * 构造仓外隔离安装根 `$P/m8-b3/install-root`（不含任何仓库源码目录，环境变量清空仓库路径），从 `$P/sdk-v1`（可显式传 `--sdk`）打包安装候选版本 `v1`（工具链 + 2 个真实多模块 AACE 应用包 `notes-core` / `settings-core`，分别由 `aac` 静态 ELF64 与 `aav` ABC 驱动）及持久化用户数据文件（UTF-8 中文笔记 + JSON 配置）；
     * 运行安装后冷启与业务操作（读写并校验用户数据 SHA-256），再用 `m8_isolation_audit.py` 审计已安装目录；
     * 构建 `v2` 候选包（更新应用行为与 `sdk_version`），执行原子目录切换升级，验证：① `v2` 生效；② 用户数据逐字节无损保留；③ `v1`/`v2` 缓存命名空间物理隔离；
     * 依次注入 3 类损坏升级包（`tampered_binary`、`wrong_target_x86_64`、`missing_runtime_archive`），强制在切换指针前 fail-closed 拒绝，验证当前激活版本仍为 `v2` 且用户数据 SHA-256 未变、业务复跑通过；
     * 执行显式回退至 `v1`，验证 `v1` 恢复运行且用户数据完好无损；
     * 执行 `CS-34..37` 只读跨仓实态扫描（`auto-lang`、`auto-ui`、`auto-man`、`auto-os` 只读检索，绝不修改任何外仓）并输出结构化收据 `$P/m8-b3/b3-install-upgrade-report.json`（`schema = "m8.b3-install-upgrade/1"`）。
2. **`scripts/test_m8_b3_install_upgrade_verify.py`**（`<= 10.000s`，零隐式构建）：校验 Schema、用户数据漂移负控、坏包误激活负控、缺失 `CS-34..37` 登记负控及 `docs/guides/m8-install-upgrade-and-hooks.md` 一致性。
3. **`docs/guides/m8-install-upgrade-and-hooks.md`**：记录无源码树安装目录布局、升级/回退原子状态机、实测摘要、`CS-34..37` 实态对账表及 M8.5-B/D 来宾安装交接边界。

## 3. 技术栈

Spark Linux ARM64（`aarch64-unknown-linux-gnu`）、Python 3、M8 离线 SDK（`PLAN-1510`）、`m8-aace-cli`、`m8_isolation_audit.py`。严禁触碰 `time_shims.rs`、外仓工作区及并行的 `1511`/`1512`/`1514` 写面。

## 4. 需求分析与背景调查

- [M8 专项路线图 §3](../design/strategy/v06-m8-delivery-roadmap.md#batch2) · [M8 候选台账](../guides/m8-candidate-inventory.md) · [M6 统一服务签收清单 `SVC-13`](../guides/m6-service-signoff-checklist.md) · [PLAN-1510 报告](../reports/plan-1510.md)
- `PLAN-1510` 已交付可重定位离线 SDK 与基本 v1→v2 升级回退；本案将其扩展为完整无源码树安装根（工具链 + 候选应用包 + 用户持久化数据 + 原子升级/坏包拒控/回退 + `CS-34..37` 实态对账），为 M8.5-B（Aunix ARM64 KVM）与 M8.5-D（VMware Aunix x64）安装器交接奠定可复建模板。

## 5. 详细设计

1. **`scripts/m8_b3_install_upgrade_verify.py`**：封装原子安装/升级/回退事务器（`releases/v1`, `releases/v2`, `current.json` 原子 `os.replace`，严禁符号链接以守恒 `symlinks == 0`）、用户数据目录 `user-data/` 与 `releases/` 物理分离、安装前预校验门禁（`validate_sdk_dir` + 应用包 SHA-256 + `EM_AARCH64` 检查）及 `CS-34..37` 审计器。
2. **`scripts/test_m8_b3_install_upgrade_verify.py`**：快速单元测试与负控（`<= 10.000s`，零隐式构建）。
3. **`docs/guides/m8-install-upgrade-and-hooks.md`**：权威安装升级与产品钩子对账文档。

### 规范增量

- **SD-1513-01**：目标文件 [docs/guides/m8-install-upgrade-and-hooks.md](../guides/m8-install-upgrade-and-hooks.md) 与 [docs/guides/m8-candidate-inventory.md](../guides/m8-candidate-inventory.md)。冻结 M8 无源码树安装/原子升级保数据/三类坏包拒控/回退协议及 `CS-34..37` 实态对账台账（保持默认 RACE 至 M8.5-E）。关联 `AC-01`、`AC-02`、`AC-03`。

## 6. 测试设计

```bash
set -euo pipefail
P="$HOME/autostack/plan-artifacts/plan-1513"
mkdir -p "$P/tmp" "$P/m8-b3"
export AUTO_PLAN_ARTIFACTS="$P" TMPDIR="$P/tmp" CARGO_BUILD_JOBS=4 RUSTC_WRAPPER="" CARGO_NET_OFFLINE=true

python3 -B scripts/m8_b3_install_upgrade_verify.py --run --out "$P/m8-b3"
python3 -B scripts/test_m8_b3_install_upgrade_verify.py
python3 -B scripts/aace-module-dependencies.py --check --check-m8-isolation
```

- V-01 / AC-01：仓外无源码树安装根通过 `m8_isolation_audit.py`（0 违例、0 符号链接），冷装 `v1` 实跑用户数据读写成功。
  * **实测（2026-12-27，Spark Linux ARM64）**：`$P/m8-b3/install-root` 位于仓外（`outside_repo = true`、`symlinks_count = 0`），冷装 `v1`（`0.6.0-m8.1`, `sdk_digest = 2d33ca91844c6757…`）通过 `m8_isolation_audit.py`（`79` 文件、`0` 违例、`0` 符号链接）；`notes-core.elf`（`4,712 B`, 静态 `EM_AARCH64`）实跑退出码 `41`，`settings-core` `s.abc`（`743 B`）经 SDK 纯 Auto `bin/aav` 实跑 `i32:101`（`LIVE_ALLOCS = 0`, `race_invocations = 0`）；写入 UTF-8 中文笔记 `user-data/notes/welcome.md`（`225 B`）与 `user-data/settings/prefs.json`（`163 B`），聚合 SHA-256 = `55291a6f4cd0c377d32f9a99ea78611d2baff09e47b39f3f80bf896c805cab12`。
- V-02 / AC-02：`v1 → v2` 升级生效且用户数据 SHA-256 逐字节保真；3 类损坏升级包全部安装前 fail-closed 拒绝且不破坏 `v2` 与用户数据；显式回退 `v1` 成功且数据完好。
  * **实测（2026-12-27，Spark Linux ARM64）**：`v2`（`0.6.0-m8.2`, `sdk_digest = 973952f2709f02e2…`）通过预校验与 `m8_isolation_audit` 后经 `os.replace` 原子激活（`generation = 2`），`notes-core` 实跑 `52`、`settings-core` 实跑 `i32:202`（`race_invocations = 0`），`user-data/` SHA-256 精确保持 `55291a6f4cd0c377…`，`v1`/`v2` 缓存命名空间物理隔离且 `race-cache-sentinel` 零写入；3 类损坏候选 `tampered_binary`（`aace.sdk/digest-mismatch`）、`wrong_target_x86_64`（`aace.sdk/wrong-target`）、`missing_runtime_archive`（`aace.sdk/missing-file`）3/3 于激活前 fail-closed 拒绝（CLI 交叉验证均 `rc = 2`、`race_invocations = 0`、`aace_invocations = 0`），`current.json` 维持 `v2` 且 `user-data/` 无变化；显式回退至 `v1`（`generation = 3`）复跑 `41` / `i32:101` 通过且 `user-data/` 仍逐字节一致。
- V-03 / AC-03：`CS-34..37` 四项实盘对账完整落盘，`default_race_preserved=true`，`test_m8_b3_install_upgrade_verify.py` `<= 10.000s` 全绿。
  * **实测（2026-12-27，Spark Linux ARM64）**：只读 `git` 跨仓扫描 `auto-lang@f7943b9dbb`、`auto-ui@master(05c8068f)` & `7628a783`、`auto-man@599270eb`、`auto-os@main(5c9024a8)` & `v0.6-M3.5(c748e1d0)` 完成 `CS-34..37` + `CS-43` 及 `auto-os` 打包契约落盘（`sibling_repos_modified = 0`）；省略 `--ace-impl` 实测 `ace_impl = "rust"`, `origin = "default_omitted"`, `race_invocations = 1`, `aace_invocations = 0`, `sdk_probed = false`（`default_race_preserved = true`）；`$P/m8-b3/b3-install-upgrade-report.json` 全链 `16.008s` PASS、`test_m8_b3_install_upgrade_verify.py` 8/8 PASS（`0.034s <= 10.000s`）、`aace-module-dependencies.py --check --check-m8-isolation` PASS（0 违例）。

## 7. 验收标准

- AC-01 · work：无源码树隔离安装根完成冷装 `v1`、`v1→v2` 原子升级保数据、3 类损坏包拒控与回退 `v1` 全链实跑（0 符号链接、0 RACE 调用）。
- AC-02 · work：完成 `CS-34..37` 产品运行钩子只读实盘对账，确认默认 RACE 零改动、零提前删除。
- AC-03 · work：交付 `scripts/m8_b3_install_upgrade_verify.py`、`scripts/test_m8_b3_install_upgrade_verify.py`（`<= 10.000s`）与 `docs/guides/m8-install-upgrade-and-hooks.md`，`--check-m8-isolation` PASS。
- AC-04 · review / merge：独立复审在独立产物目录复跑核验通过，合入 `master`、发布报告并归档清理。

## 8. 执行步骤

- [x] T-01 · work · 核查 `PLAN-1510` SDK 结构、`CS-34..37` 跨仓实存调用点及只读 `auto-os` 打包契约，锁定 `m8.b3-install-upgrade/1` Schema。
- [x] T-02 · work · 实现 `scripts/m8_b3_install_upgrade_verify.py` 与 `scripts/test_m8_b3_install_upgrade_verify.py`（`<= 10.000s`）。
- [x] T-03 · work · 在 Spark Linux ARM64 实跑 `m8_b3_install_upgrade_verify.py --run --out "$P/m8-b3"`，取证安装、升级、3 类坏包拒控、回退与 `CS-34..37` 对账收据。
- [x] T-04 · work · 编写 `docs/guides/m8-install-upgrade-and-hooks.md`，复核 `test_m8_b3_install_upgrade_verify.py` 与 `--check-m8-isolation`，提交至专树 `plan-1513-dev`（worktree `~/.codex/worktrees/plan-1513`）。
- [x] T-05 · review · 独立复审复跑脚本与负控并核对零残留/外仓零改动，记录 `docs/reviews/plan-1513.md`。
- [x] T-06 · merge · 合入 `master`、落 `SD-1513-01`、同步路线图、发布报告并归档清理。（已合入 `master`，报告 [plan-1513.md](../reports/plan-1513.md)）

## 9. 复审记录

- 2026-12-27 · stage: new · PLAN-1513 r1 · outcome: pass · next: work（semantic baseline: `auto-lang@f9608acf78`, Batch 1 4/4 archived, authorized by user `/goal` + `启动实施`）。
- 2026-12-27 · stage: work · PLAN-1513 r1 · outcome: execution_done · next: review（worktree: `~/.codex/worktrees/plan-1513` on `plan-1513-dev` from `master@f7943b9dbb`；交付 `scripts/m8_b3_install_upgrade_verify.py`、`scripts/test_m8_b3_install_upgrade_verify.py` 与 `docs/guides/m8-install-upgrade-and-hooks.md`；Spark ARM64 全 5 阶段实跑 `$P/m8-b3/b3-install-upgrade-report.json` 16.008s PASS、0 符号链接、3/3 坏包安装前拒控、跨版升级与回退 `user-data/` SHA-256 `55291a6f4cd0c377…` 逐字节保真、`default_race_preserved = true`、只读 `CS-34..37`/`CS-43` 与 `auto-os` 打包对账完备、`test_m8_b3_install_upgrade_verify.py` 8/8 PASS（`0.034s`）、`aace-module-dependencies.py --check --check-m8-isolation` 0 违例）。
- 2026-12-27 · stage: review · PLAN-1513 r1 · outcome: pass · next: merge（`review_scope: final` · `reviewed_commit: a745838657ad6f53ba513e86daf8e39e7ce041e4` · 独立复审落盘于 `$P/review-r1`，复跑全 5 阶段 `15.838s` PASS、`--validate-report` 0 违例、`test_m8_b3_install_upgrade_verify.py` 8/8 `0.032s` PASS、`--check-m8-isolation` 0 违例、活执行 `notes-core.elf` `41→52→41` 与 `aav` `101→202→101`、0 符号链接、兄弟仓前后零改动；见 [docs/reviews/plan-1513.md](../reviews/plan-1513.md)）。

## 10. 待澄清事项

- 无阻断性待澄清事项；Aunix KVM/VMware ISO 实装与默认切换留 M8.5-B/D/E。
