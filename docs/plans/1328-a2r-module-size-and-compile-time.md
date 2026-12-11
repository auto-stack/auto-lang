---
plan_id: PLAN-1328
status: executing
feature_name: a2r-module-size-and-compile-time
author: []
created_at: 2026-12-10
updated_at: 2026-12-12
plan_revision: 1
depends_on:
  - archive/1327-a2r-codegen-record-pack-and-av-backend-builtins

# /auto-plan:review 结束时填写：
supersedes_spec_components: []
new_spec_components: []
touched_goals: []             # 引用 docs/specs/goals.md 的 GOAL-NNN

affects: [a2x-rust]
current_step: 0
total_steps: 3
---

# [PLAN-1328] a2r-module-size-and-compile-time

## 0. 变更摘要

2026-12-10 r1。针对 A2R 28 应用 120s 超时审计暴露的性能瓶颈单独立项：`028-launcher` 生成的 `.a2rmod.rs` 高达 `63.8 MB` 导致 `rustc` 冷编译超过 `120s` 超时；同类大型应用 `025-sys-monitor`（`42.5 MB`）、`013-todo`（`29.4 MB`）、`os-config`（`20.4 MB`）亦因每条可失败语句重复内联展开数十个 `a2x_*_free` 调用而显著拖慢首次启动。

## 1. 目标

把 `crates/a2x-rust` 发射的错误清理代码从「每语句 `O(N_locals)` 内联清理」收敛为「作用域 RAII Drop guard / 共享清理路径 `O(1)` 调度」，在不改变确定性清理语义与 `COLL_TRAPS_FROZEN` 契约的前提下大幅缩减 `.a2rmod.rs` 源码体积并使 `028-launcher` 在 `120s` 内冷编译出窗，推通 28/28 全矩阵。

## 2. 架构方案

- 保持每个局部的生存期/move-kill 语义与错误返回路径等价，仅将 `lower_coll.rs` / `print.rs` 中在每处 `?` / `match ... Err(e) => { ... }` 重复展开的几十行 `a2x_*_free(&mut l_k)` 替换为轻量结构化 guard 或集中退出清理块（仅跳过 `moved_locals` 与 `borrow_list_locals`）。
- 对单函数内的清理语句体积设置统计对比（前 vs 后字节数、编译时间与峰值内存）。

## 3. 需求分析与背景调查

- **实测基线（2026-12-10 28 应用 A2R 审计）**：
  - `028-launcher`：`app_app_pkg8e549751b668cda8.a2rmod.rs` = `63,818,964` bytes（`63.8 MB`），`rustc` 冷编译 `>120.23s` 超时失败。
  - `025-sys-monitor`：`42,490,728` bytes（`42.5 MB`），冷编译加后端检查耗时 `90.43s`。
  - `013-todo`：`29,435,196` bytes（`29.4 MB`），冷编译耗时 `110.88s`。
  - `os-config`：`20,453,477` bytes（`20.4 MB`），耗时 `54.40s`。
- 在当前生成的 `.a2rmod.rs` 中，每个 `?` 分支（`a2x_dyn_get`、`a2x_dyn_as_str`、`a2x_str_lower` 等）都完整重复一次当前帧所有存活局部的 `a2x_str_free`/`a2x_coll_list_free` 列表，导致语句数与存活变量数呈平方级代码膨胀。

## 4. 详细设计

- **T-01（诊断与方案定型）**：抽样分析 `028-launcher` 与 `os-config` 的 `.a2rmod.rs` 行数/字节占比，确定 `err_frees` 的零重复收敛形式（如基于状态标记位或按块栈注册的 `ScopeDrop` / 清理函数调度，保证所有既有 `plan1192_hidden_record_free` 等内存释放契约保持一致）。
- **T-02（`lower_coll.rs` & `print.rs` 实现）**：落地收敛实现并完整运行 `cargo test --offline -p ace-a2x-rust`（包含 `#[ignore]` 的 `rustc` 内存释放车道核验，如 `plan1192_hidden_record_free`）。
- **T-03（大应用体积与冷编译复测）**：重建并盖章 `auto-os/.auto/ace-candidate/`，使用冷缓存复测 `028-launcher`、`025-sys-monitor`、`013-todo`、`os-config` 的 `.a2rmod.rs` 字节数与编译时长，验证 `028-launcher` 通过 A2R 首帧审计且 4 项基线无回归。

## 5. 测试设计

- `cargo test --offline -p ace-a2x-rust`（全量常规测试 + `plan1192_hidden_record_free` `--ignored` 内存释放验证）。
- 冷缓存对照基准：记录 `028-launcher`、`025-sys-monitor`、`013-todo`、`os-config` 优化前后 `.a2rmod.rs` 字节数及 `auto-ui-tool --internal-vm-exec-ace` 冷启动时间。
- 运行 `python D:/autostack/auto-os/scripts/tests/test_v_neg_and_ba01.py`（5/5）与完整 28 应用 A2R 审计。

## 6. 验收标准

- **AC-01**：`ace-a2x-rust` 全部测试（含 `plan1192_hidden_record_free` 等释放验证）通过，无悬垂/泄漏/重复释放回归。
- **AC-02**：`028-launcher` 等 4 个大应用的 `.a2rmod.rs` 体积实现数量级下降，冷编译时间显著收敛（`028-launcher` 在 120s 阈值内完成编译并渲染首帧）。
- **AC-03**：配合 [PLAN-1327](archive/1327-a2r-codegen-record-pack-and-av-backend-builtins.md) 与 [AutoOS PLAN-096](../../../auto-os/docs/plans/archive/096-os-apps-source-cleanup-and-config-backend.md) 推送 28 应用 A2R 审计达 **28/28** 目标，并纳入 [AutoUI PLAN-180](../../../auto-ui/docs/plans/180-av-71-gallery-and-dual-lane-reverification.md) 双轨交付候选。

## 7. 执行步骤

- [ ] **T-01** 分析 `028-launcher` / `os-config` `.a2rmod.rs` 体积热点并定型零重复清理方案（保持 `COLL_TRAPS_FROZEN` 与释放顺序）。
- [ ] **T-02** 在 `crates/a2x-rust` 实现清理代码收敛并通过 `ace-a2x-rust`（含 `plan1192_hidden_record_free`）全套校验。
- [ ] **T-03** 重建并盖章候选，复测 4 个大应用体积/冷编译时长与 28 应用 A2R 审计（`028-launcher` 过关），复审后归档。

## 8. 复审记录

2026-12-10 · `stage: new | plan_id: auto-lang/PLAN-1328 | plan_revision: 1 | status: drafting`。与功能修复 [PLAN-1327](archive/1327-a2r-codegen-record-pack-and-av-backend-builtins.md) 解耦单列，避免性能优化改动与功能修复互相阻塞复审。

2026-12-11 · 用户确认冷编译超时由本计划跟进。PLAN-1327 的固定候选（AutoLang `8023082a24`、AutoUI `06567f76`）在同一全量审计中复现以下数据。T-01 对三例统计字节与清理调用构成，T-03 用同 pin 复测超时及首帧，并保留原计划的控制应用。

| 应用 | 生成 Rust 字节 | 进程耗时 | 结果 |
|---|---:|---:|---|
| Launcher | 63,453,247 | 240.416 秒 | 达到启动预算 |
| Jade Edit | 53,907,050 | 240.220 秒 | 达到启动预算 |
| File Manager | 79,793,912 | 240.302 秒 | 达到启动预算 |

2026-12-11 · PLAN-1327 同步 PLAN-175 后，以相同 app pin 和 240 秒冷启动预算复验。上述三例均生成与历史记录字节数一致的 Rust 文件，耗时分别为 Launcher 240.209 秒、Jade Edit 240.199 秒、File Manager 240.412 秒。固定输入与原始报告见 `D:/autostack/plan-artifacts/plan-1327/audit-28-review.md` 和 `audit-28-review/report.json`。

## 9. 待澄清事项

- `err_frees` 收敛后是否同步减少 `rustc` debuginfo（或维持当前 debuginfo 合同），T-01 实测字节构成后再定，优先消除源码重复膨胀本身。

2026-12-11 · PLAN-1327 合并候选的 28 应用原条件审计已完成。Launcher 全量冷启动 240.173 秒到预算。Jade Edit 本轮在 170.011 秒进入后端源码诊断，File Manager 在 231.733 秒进入 Rust `E0382`，三例各自的生成 Rust 与历史摘要完全一致。按原计划复测模块体量、冷编译与首帧。源码及生成 Rust 诊断见 [PLAN-1327 交付报告](reports/1327-delivery.md) 和[逐应用审计](../../../plan-artifacts/plan-1327/phase4-product-merge/report.md)。

2026-12-11 · AutoOS PLAN-096 交付候选 `1327-f` 完成同配置 28 应用审计，逐仓与候选 SHA-256 回读通过。用下列样本对照后端构建、前端 Rust 发射与生成模块编译；Todo 和 Notes 的合并 Rust 后端已构建，前端 Rust 文件分别在 216.134 秒和 215.103 秒写出。Launcher、Jade Edit、File Manager 和 Todo 的生成 Rust 与 PLAN-1327 合并候选逐字节相同。保留 Jade Edit 的 `back::wsys` 源码诊断及 File Manager 在 PLAN-1327 的 `E0382`，以便在性能复测中继续跟踪。 [原始报告](../../../plan-artifacts/plan-096/audit-28-after-delivery/delivered/report.json) · [生成文件摘要](../../../plan-artifacts/plan-096/audit-28-after-delivery/generated-rust-comparison.json)

| 应用 | 生成 Rust 字节 | 本轮耗时 | 结果 |
|---|---:|---:|---|
| Launcher | 63,453,247 | 240.289 秒 | 启动预算耗尽，已写出前端 Rust |
| Jade Edit | 53,907,050 | 221.941 秒 | 已生成 DLL，后端源码拒绝 `has` |
| File Manager | 79,793,912 | 240.229 秒 | 启动预算耗尽，已写出前端 Rust |
| Todo | 15,464,981 | 240.272 秒 | 启动预算耗尽，已构建合并后端 |
| Notes | 16,478,814 | 240.197 秒 | 启动预算耗尽，已构建合并后端 |

2026-12-12 · stage: work | status: executing | owner: 排查 AutoOS Rust 适配问题。开工前核对活动聊天、分支和工作树，未发现其他实施者。优先实测 Launcher、File Manager、Todo 和 Notes；全量回归以 PLAN-096 交付 pin、单 app 240 秒、2 秒首帧窗口和累计确认 16/28 为固定对照。
