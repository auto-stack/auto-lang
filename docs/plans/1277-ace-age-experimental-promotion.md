---
plan_id: PLAN-1277
status: drafting
feature_name: ACE/AGE 实验目录扶正迁入主工作区与主 crate
author: [Antigravity]
created_at: 2026-12-07
updated_at: 2026-12-07
plan_revision: 2
depends_on: [PLAN-1275, PLAN-1252, PLAN-1143, PLAN-1276, PLAN-1273, PLAN-1297]
supersedes_spec_components: []
new_spec_components: []
touched_goals: [GOAL-002, GOAL-008]
current_step: 0
total_steps: 7
---

# [PLAN-1277] ACE/AGE 实验目录扶正迁入主工作区与主 crate

## 0. 变更摘要

2026-12-07 r1。承接 [PLAN-1274](1274-windows-ace-cli-legacy-retirement.md) 与 [PLAN-1275](1275-windows-ace-ui-vue-retirement.md) 完成默认切换及旧引擎物理删除后的最终结构扶正：将 `auto-lang/experimental/ace/` 与 `auto-ui/experimental/{age-ace-session,autographics-*}` 正式迁出 `experimental/` 并合入主工作区与主 `crates/`。

2026-12-07 r2（用户裁定）。明确与 `PLAN-1275` 的分工：本计划在在途计划（`1252`/`1143`/`1273`/`1279`）合入后，除 `experimental/` 扶正外，一并承担：①将所有依赖旧 VM/Trans 的测试用例迁移至 ACE/AutoDown 后物理删除旧测试；②仅将少量真正共享的纯类型声明（如 `vm::types` 等）迁入 ACE crate；③整库退役替换 `auto-lang-core/src/{vm,trans,interpreter,execution_engine.rs,script_entry.rs}`、`a2r-actor-tests`、`auto-playground` 旧前门及 legacy `auto-ui-runtime`（替换为 AGE/ACE 对应库）。

**严格开工门**：本计划 **必须等待 `PLAN-1275`、`PLAN-1297`（旧测试全量扫描分流与高价值回归迁入 ACE/AGE）以及所有正在重度修改 `experimental/ace/**` 的在途计划（`PLAN-1252`、`PLAN-1143`、`PLAN-1276` Wave 9、`PLAN-1273` 及其他在途 ACE/AGE worktree）全部合入 `master` 并清理完毕后** 才可进入执行，避免大面积路径重命名 rebase 冲突，且保证物理删除旧测试前已消费 `docs/specs/ace-migration/legacy-test-triage.md`（零未迁移 `MIGRATE-NOW` 项）。

## 1. 目标

1. 将 `auto-lang/experimental/ace/crates/*`（38 个 crate）、`experimental/ace/tests/*`（9 个测试 crate）、`experimental/ace/aac/`、`experimental/ace/grammars/` 正式迁入 `auto-lang` 主工作区（`crates/`、`tests/`、`aac/`、`grammars/`），合并为单一根 `Cargo.toml` workspace 并退役独立的 `experimental/ace/` workspace 外壳。
2. 将 `auto-ui/experimental/{age-ace-session,autographics-auto-driver,autographics-node2d-pilot,autographics-prototype}` 扶正迁入 `auto-ui/crates/`（或对应正式生产目录）并更新 `auto-ui/Cargo.toml` 成员列表。
3. 更新全部跨仓 `Cargo.toml` 路径依赖（`auto-man`、`auto-web`、`auto-ui`、`auto-shell`、`auto-musk`、`auto-os`、`auto-ai`）、`scripts/test-groups.toml`、`scripts/fixed-tests.py` 以及安装脚本（`man-install.py`、`web-install.py`、`install.sh`），完成全仓重编、固定测试组、仓外安装验收、独立复审、合入、归档与清理。

## 2. 架构方案

- **零功能语义改动的纯结构扶正**：保持各 crate 公开 API、package 名、schema 标识与测试期望不变，仅消除 `experimental/ace` 双 workspace 隔离壳，统一归口至根 `Cargo.toml` 与 `Cargo.lock`。
- **分仓有序迁移**：先由 `auto-lang` 迁入主 `crates/` 并更新根 `Cargo.toml`/`scripts/test-groups.toml`/`scripts/fixed-tests.py`，再同步 `auto-ui`、`auto-man`、`auto-web`、`auto-shell`、`auto-musk`、`auto-os`、`auto-ai` 的相对路径依赖与安装打包清单。

## 3. 技术栈

Rust/Cargo workspace、Git history preserving `git mv`、Windows x64、固定测试组（`scripts/test-groups.toml`）、事务安装脚本（`man-install.py`、`web-install.py`、`install.sh`）。

## 4. 需求分析与背景调查

1. `auto-lang/experimental/ace/Cargo.toml` 当前作为独立 workspace 包含 38 个 `crates/*` 与 9 个 `tests/*`，并被根 `Cargo.toml` 的 `exclude = ["experimental"]` 排除在主工作区之外。
2. `auto-man`、`auto-web`、`auto-ui`、`auto-shell` 等下游通过相对路径 `../../../auto-lang/experimental/ace/crates/...` 引用这些正式生产 crate。
3. `auto-ui/experimental/` 下仍驻留 `age-ace-session` 与 `autographics-*` 生产/演示包。

## 5. 详细设计

1. **前置清空核查（T-01）**：核对 `git -C D:/autostack/auto-lang worktree list` 与 `D:/autostack/.wt/`，确认 `PLAN-1275`、`1297`、`1252`、`1143`、`1276`、`1273` 等在途 `experimental/ace/**` 工作树已全部合入并移除，并按 `docs/specs/ace-migration/legacy-test-triage.md` 核销旧测试删除清单（零未迁移 `MIGRATE-NOW`）。
2. **主工作区扶正（T-02）**：`git mv` 迁移 `experimental/ace/{crates,tests,aac,grammars}` → 主仓对应目录；合并 workspace 成员与 `[workspace.dependencies]` 至根 `Cargo.toml`，移除 `experimental/ace/Cargo.toml` 及 `exclude` 条目；更新 `scripts/test-groups.toml`、`scripts/fixed-tests.py` 与 `CARGO_MANIFEST_DIR` 相对路径。
3. **UI 与下游路径同步（T-03 / T-04）**：扶正 `auto-ui/experimental/{age-ace-session,autographics-*}`；批量更新所有下游仓 `Cargo.toml`、`Cargo.lock` 与安装脚本中的 `experimental/ace` 路径；更新 `docs/specs/` 与测试中的路径引用。

## 6. 测试设计

- `cargo metadata --offline --format-version 1` 在 `auto-lang` 及全下游仓退出 0；
- `cargo t all` 单实例批量回归无新增失败；
- `man-install.py`、`web-install.py` 与 `ac-build` 仓外安装/验证/运行闭环通过。

## 7. 验收标准

| ID | owner_stage | 关闭条件 |
|---|---|---|
| AC-GATE | work | 开工前 `PLAN-1275`、`1252`、`1143`、`1276`、`1273` 已落主且无在途冲突树。 |
| AC-PROMOTE | work | `auto-lang/experimental/ace` 与 `auto-ui/experimental/{age-ace-session,autographics-*}` 全部迁入主工作区与主 `crates/`，零旧路径残留。 |
| AC-REBUILD | work | 全下游仓从空 target 冷编与 `man-install.py`/`web-install.py` 仓外验证通过。 |
| AC-REVIEW | review | 独立只读复审通过，规范与路径索引一致。 |
| AC-MERGE | merge | 跨仓 `--ff-only` 落主、归档、`wt-guard.ps1 clean` 清理完成。 |

## 8. 执行步骤

- [ ] T-01 · work · 核对 `PLAN-1275`/`1252`/`1143`/`1276`/`1273` 已全部合入并清树，冻结全部跨仓路径引用清单（AC-GATE）。
- [ ] T-02 · work · 将 `auto-lang/experimental/ace/{crates,tests,aac,grammars}` 扶正迁入主目录，合并根 `Cargo.toml` workspace 与测试配置（AC-PROMOTE）。
- [ ] T-03 · work · 扶正 `auto-ui/experimental/{age-ace-session,autographics-*}`，同步所有下游仓 `Cargo.toml`/`Cargo.lock` 与安装脚本路径（AC-PROMOTE）。
- [ ] T-04 · work · 运行单实例 `cargo t all`、下游编译及仓外安装 E2E 验证（AC-REBUILD）。
- [ ] T-05 · review · 独立只读复审（AC-REVIEW）。
- [ ] T-06 · merge · 跨仓 `--ff-only` 合入、更新规范路径与归档（AC-MERGE）。
- [ ] T-07 · merge · `wt-guard.ps1` 校验与 worktree / `plan-artifacts/plan-1277` 清理（AC-MERGE）。

## 9. 复审记录

2026-12-07，stage: new，PLAN-1277 r1，created via `scripts/new-plan.sh`。等待前置计划（`PLAN-1275`、`1252`、`1143`、`1276`、`1273`）完成后启动执行。

## 10. 待澄清事项

无（严格按前置清空门顺序执行）。
