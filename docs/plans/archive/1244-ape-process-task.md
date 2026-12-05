---
plan_id: 1244
title: APE Wave VI 底座 B（process.task 受控任务执行原语、process.task/v1 与原生桥接 9947-9950）
status: archived
created: 2026-12-05
completed: 2026-12-05
depends_on: [1211, 1241]
touched_specs:
  - docs/specs/ace-migration/ape-host.md
  - docs/design/strategy/ape-delivery-roadmap.md
---

# PLAN-1244：APE Wave VI 底座 B（`process.task` 受控任务执行原语、`process.task/v1` 与原生桥接 `9947..=9950`）

> **路线图锚点**：`docs/design/strategy/ape-delivery-roadmap.md`（第三阶段 Wave VI 底座 B）
> **下游消费蓝图**：`D:/autostack/auto-edit/docs/designs/003-ape-lightweight-ide-extensions.md`（解锁 `auto-lang-dev.apepkg`、`git` CLI、formatter/linter）

---

## 1. 目标与严格边界

### 本轮范围（Wave VI 底座 B）
1. **`crates/auto-ape/src/task.rs`**：新增 `PROCESS_TASK_POINT = "process.task/v1"` 与 `CAP_PROCESS_TASK = "process.task"`；实现 `TaskSpec` 校验（白名单、SHA-256、禁 shell 元字符、敏感环境变量黑名单、工作区相对目录防逃逸）、`ManagedTaskProcess`（无 shell `Stdio::piped()` 双流增量分片、超上限持续排空防死锁、超时/取消/`Drop` 强杀与 `wait()` 回收）、`TaskManager`（并发限额、`reconcile_catalog` 撤权强杀）及内置有界 `problem_matcher`（`auto` / `rustc` / `gcc`）；
2. **`crates/auto-ape` 注册与脚手架**：登记 `process.task/v1`（仅 `Payload::Resource`，16 KiB 上限，固定 `tasks.json`）至 `ExtensionRegistry::autoedit_default()` 与 `ExtensionRegistry::automan_default()`，新增 `DevTemplate::ProcessTask`（`process-task`）；
3. **原生桥接端点 `9947..=9950`**：`auto-lang-core`（VM shim、codegen、`a2r_std::ape`、`bare_builtins`）+ 联动 `auto-ui`（`auto-ui-runtime` + `auto-ui-compiler`）。

### 明确不在本轮范围内
- 不编写 `auto-lang-dev.apepkg` 业务插件或改 `auto-edit` 前端面板；
- 不开放 `Payload::Abc`/`Source` 动态拼接未申报命令；
- 不动冻结的 `9915` / `9921` / `9924..=9928` / `9943..=9946`。

---

## 2. 任务清单

- [x] Step 0: 分配 PLAN-1244，创建 `D:/autostack/.wt/lang-1244/{auto-lang,auto-ui,auto-down,auto-web}` 兄弟 worktree 组与 `D:/autostack/plan-artifacts/plan-1244/`
- [x] Step 1: `crates/auto-ape` 实现 `task.rs`、`process.task/v1` 注册、`DevTemplate::ProcessTask` 与全套安全/流式/强杀/problem_matcher 单测
- [x] Step 2: `crates/auto-lang-core` 注册原生 `9947..=9950`（`code_editor_ape_task_{catalog,run,poll,cancel}`）与 `plan1244_ape_task_tests`
- [x] Step 3: `auto-ui`（`auto-ui-runtime` + `auto-ui-compiler`）接入 `process.task/v1` 准入、`Host.tasks`、`reconcile_catalog` 与 4 桥接端点及端到端单测
- [x] Step 4: 全量门禁验证（`auto-ape`、`ace-ape`、`auto-text-core`、`auto-lang-core`、`auto-ui-runtime`、`auto-ui-compiler`）
- [x] Step 5: 独立复审、双仓合入 `master`、沉淀 `SD-01`、更新路线图、归档并清理 worktree 与暂存目录

---

## 3. 验收与负控矩阵（实测收口）

- **交付提交**：`auto-lang@e46a6bde1c`、`auto-ui@5455dc4f`（`master`）。
- **`cargo nextest run -p auto-ape --features av`**：40/40 passed，0 skipped，0 warnings in `auto-ape`。
- **`cargo t auto-ape ace-ape auto-text-core`**：PASS（3 个固定组全绿）。
- **`cargo nextest run -p auto-lang-core --lib -E 'test(plan1244_ape_task_tests) | test(plan1241_ape_tab_tests) | test(plan1239_ape_diff_tests) | test(trans::rust::)'`**：16/16 passed（1805 skipped by filter）。
- **`cargo test -p auto-ui-runtime --features ape-av --lib ui::code_editor::core::ape::tests`**：16 passed, 0 failed。
- **`cargo test -p auto-ui-runtime --lib ui::code_editor_provider::tests`**：1 passed, 0 failed。
- **`cargo test -p auto-ui-compiler --lib ui_gen::rust::tests`**：71 passed, 0 failed, 2 ignored（既有的冷编译 ignore 用例）。
- **独立复审**：15 个计划内 `auto-lang` 文件与 5 个计划内 `auto-ui` 文件 diff 核对无绕过/临时 hack，冻结契约零变更，worktree 经 `wt-guard.ps1` 全部 `clean` 清理。
