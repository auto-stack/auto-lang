---
plan_id: PLAN-1319
status: drafting               # drafting → executing → execution_done → reviewed → archived
feature_name: auto-lang-core 中立层拆离与非 UI 四仓全面切 ACE
author: [Antigravity]
created_at: 2026-12-10
updated_at: 2026-12-10
depends_on: [PLAN-1318]

# /auto-plan:review 结束时填写：
supersedes_spec_components: []
new_spec_components: []
touched_goals: [GOAL-002, GOAL-008]

affects: [auto-lang-core, auto-host-runtime, auto-lang-ace-host, auto-man, auto-web, auto-os, auto-shell]
current_step: 0
total_steps: 4
---

# [PLAN-1319] `auto-lang-core` 中立层拆离与非 UI 四仓全面切 ACE

## 变更摘要

2026-12-10 r1。承接 [PLAN-1318](1318-retire-rust-backend-and-vm-remnants.md)，彻底解除 `auto-os`、`auto-shell`、`auto-man`、`auto-web` 四个非 UI 仓库对旧前端包 `auto-lang-core` 的编译期与运行期依赖，同时将 `auto-lang-core` 中约一半以上与旧 `parser/ast/typeck` 无关的中立层与遗留测试框架剥离/清零（从 ~11.3 万行削减至仅余 UI 编译器过渡所需最小核心）。

## 目标

1. 将中立运行时（`host_runtime`、`file_session`、`sse`、`os_paths`、`sdk_identity`，约 5,500 行）拆出为独立 crate `auto-host-runtime`（零旧前端依赖）；将 `ace_entry`/`ace_config`/`ace_daemon`/`ace_client`/`ace_session` 收归 `auto-lang-ace-host`；
2. 清算 `auto-lang-core/src/test_cases/`（41,736 行）：有价值的 ACE 契约/认证测试迁至 `crates/{core,av,m2-build}`，删除旧 `avm.rs`/`a2r.rs` 等残余 harness；
3. 让 `auto-os`（`~8` 处引用）、`auto-shell`（`~8` 处引用）、`auto-man`（`~160` 处引用，含 `AutoConfig`/`stdlib_assembly`/`s2s`）与 `auto-web`（`~95` 处引用，含 `api.at` 契约解析与 `a2r_std`）100% 切换至 `ace-core` + `auto-lang-ace-host` + `auto-host-runtime`，彻底断绝对 `auto-lang-core` 的依赖。

## 架构方案

- **中立分层**：`auto-host-runtime` 只依赖 `auto-val` 与基础 OS/HTTP/SQLite 运行时，绝不引入 `auto-lang-core` / `auto-ast` / `auto-lex`；
- **按消费者由轻到重脱钩**：先切 `auto-os` 与 `auto-shell`，再迁 `auto-man`（将 `AutoConfig` 全量钉死至 ACE `config_document`、迁移 `stdlib_assembly` 6,899 行与 `s2s` 2,087 行），最后迁 `auto-web`（将 `api/` 1,998 行接入 `ace-core::source` 并清理 `a2r_std.rs` 1,842 行）；
- **静态门禁**：在 `auto-os`、`auto-shell`、`auto-man`、`auto-web` 的 `Cargo.toml` 与源码中施加零 `auto-lang-core` 依赖门禁。

## 需求分析与背景调查

当前非 UI 四仓对 `auto-lang-core` 的引用分布如下：
- `auto-os`：8 处（仅 `AceOutcome`/`AceRequest`/`AceEngineChoice`/`AceValue`/`run_ace`/`host_runtime`/`set_ui_host_install_hook`）；
- `auto-shell`：8 处（仅 `host`/`libs`/`AceRequest`/`ast`/`parse`/`AutoResult`）；
- `auto-man`：~160 处（主要是 `config` 81、`sdk_identity` 19、`host_runtime` 9、`stdlib_assembly` 8、`s2s` 7、`ace_*` 18）；
- `auto-web`：~95 处（主要是 `api` 36、`a2r_std` 19、`stdlib_assembly` 12、`ast` 9、`host_runtime` 7、`config` 6）；
- `auto-lang-core/src` 内部：`test_cases/`（41,736 行）、`host_runtime`+`file_session`+`sse`（5,494 行）、`stdlib_assembly`（6,899 行）、`s2s`（2,087 行）、`api`（1,998 行）、`a2r_std.rs`（1,842 行）。

## 详细设计

1. 新建 `crates/auto-host-runtime` 并将中立宿主能力与 `sdk_identity`/`os_paths` 迁入，同步迁移 `ace_*` 宿主模块至 `auto-lang-ace-host`；
2. 迁出或删清 `auto-lang-core/src/test_cases/`（41,736 行），切断 `auto-os` & `auto-shell` 对 `auto-lang-core` 的 `Cargo.toml` 依赖；
3. 迁移 `AutoConfig` / `stdlib_assembly` / `s2s`，使 `auto-man` 完全脱离 `auto-lang-core`；
4. 迁移 `api.at` 解析与收缩/移除旧 `a2r_std.rs`，使 `auto-web` 完全脱离 `auto-lang-core`；
5. 更新 `man-install.py` / `web-install.py` 的 SDK 暂存集合并执行跨仓验收。

## 测试设计

- `auto-os`、`auto-shell`、`auto-man`、`auto-web` 的 `Cargo.toml` 不含 `auto-lang-core` 依赖；
- 四仓测试套（`auto-web` `nextest`、`auto-man` 集成/单测、`auto-shell --lib`、`os-desktop`）全部通过；
- `man-install.py`（`core` / `full` / `ace-candidate`）与 `web-install.py` 全通过。

## 验收标准

| ID | owner_stage | 关闭条件 |
|---|---|---|
| AC-HOST-RUNTIME-EXTRACTED | work | `crates/auto-host-runtime` 独立编译通过且零依赖 `auto-lang-core`；`test_cases/` 从 `auto-lang-core` 清空。 |
| AC-FOUR-REPOS-ZERO-CORE | work | `auto-os`、`auto-shell`、`auto-man`、`auto-web` 的源码与 `Cargo.toml` 对 `auto-lang-core` 依赖为 **0**。 |
| AC-NON-UI-INSTALL-GREEN | review | 跨 6 仓冷编、`man-install.py` 与 `web-install.py` 全部通过，独立复审与归档完成。 |

## 执行步骤

- [ ] T-01 · work · 抽取独立 `crates/auto-host-runtime`，将 `ace_*` 收归 `auto-lang-ace-host`，迁移/清空 `auto-lang-core/src/test_cases/`（41,736 行），切换 `auto-os` 与 `auto-shell` 彻底脱离 `auto-lang-core`。
- [ ] T-02 · work · 将 `AutoConfig`、`stdlib_assembly` 与 `s2s` 切换至 ACE / 独立 crate，彻底解除 `auto-man` 对 `auto-lang-core` 的依赖。
- [ ] T-03 · work · 将 `api.at` 契约解析迁至 `ace-core::source` 并清理旧 `a2r_std.rs`，彻底解除 `auto-web` 对 `auto-lang-core` 的依赖。
- [ ] T-04 · review/merge · 四仓零 `auto-lang-core` 门禁检查、跨仓冷编、测试与安装包验收、复审归档。

## 复审记录

- 2026-12-10：stage: drafting，从 PLAN-1317 后续清场路线合并建档，依赖 `PLAN-1318`。
