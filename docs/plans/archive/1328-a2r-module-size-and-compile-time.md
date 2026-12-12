---
plan_id: PLAN-1328
status: archived
feature_name: a2r-module-size-and-compile-time
author: []
created_at: 2026-12-10
updated_at: 2026-12-12
plan_revision: 3
depends_on:
  - archive/1327-a2r-codegen-record-pack-and-av-backend-builtins
  - archive/1329-notes-merged-backend-assembly

# /auto-plan:review 结束时填写：
supersedes_spec_components: []
new_spec_components: []
touched_goals: [GOAL-003]             # 引用 docs/specs/goals.md 的 GOAL-NNN

affects: [a2x-rust, ace-core]
current_step: 3
total_steps: 3
---

# [PLAN-1328] a2r-module-size-and-compile-time

## 0. 变更摘要

2026-12-10 r1。针对 A2R 28 应用 120s 超时审计暴露的性能瓶颈单独立项：`028-launcher` 生成的 `.a2rmod.rs` 高达 `63.8 MB` 导致 `rustc` 冷编译超过 `120s` 超时；同类大型应用 `025-sys-monitor`（`42.5 MB`）、`013-todo`（`29.4 MB`）、`os-config`（`20.4 MB`）亦因每条可失败语句重复内联展开数十个 `a2x_*_free` 调用而显著拖慢首次启动。

## 1. 目标

2026-12-12 r2。按用户授权，优先解决 Launcher、File Manager、Todo、Notes 的冷启动超时。冻结 PLAN-096 交付的 28 个 app pin 与原审计设置，以累计确认 16/28 为对照。整体适配目标为 28/28。

收敛 `crates/a2x-rust` 的事件模块错误返回路径，保留确定性释放、故障原子性与 `COLL_TRAPS_FROZEN` 契约。Launcher 保留 120 秒首帧目标。四个优先应用均使用历史 240 秒冷启动上限验证。

## 2. 架构方案

- 标准库事件模块的传播错误返回使用 Rust 作用域析构。拥有的字符串、列表及组合值由实际所有者释放。显式释放、成功路径、可捕获异常及冻结集合文件集仍按验证器计划生成。未知清理 helper 继续具名拒绝。
- 分别测量合并后端、前端 Rust 发射、原生编译和首帧，覆盖编译器输出、应用冷启动和全量对照。

## 3. 需求分析与背景调查

- **实测基线（2026-12-10 28 应用 A2R 审计）**：
  - `028-launcher`：`app_app_pkg8e549751b668cda8.a2rmod.rs` = `63,818,964` bytes（`63.8 MB`），`rustc` 冷编译 `>120.23s` 超时失败。
  - `025-sys-monitor`：`42,490,728` bytes（`42.5 MB`），冷编译加后端检查耗时 `90.43s`。
  - `013-todo`：`29,435,196` bytes（`29.4 MB`），冷编译耗时 `110.88s`。
  - `os-config`：`20,453,477` bytes（`20.4 MB`），耗时 `54.40s`。
- 在当前生成的 `.a2rmod.rs` 中，每个 `?` 分支（`a2x_dyn_get`、`a2x_dyn_as_str`、`a2x_str_lower` 等）都完整重复一次当前帧所有存活局部的 `a2x_str_free`/`a2x_coll_list_free` 列表，导致语句数与存活变量数呈平方级代码膨胀。

## 4. 详细设计

- **T-01（诊断与方案定型）**。区分四个优先样本的生成体量、Rust 编译与后端构建耗时。验证传播错误收敛方案可以编译四份原始模块。
- **T-02（标准库事件模块降阶）**。接入正常事件模块生成入口，执行 `ace-a2x` 固定组及 `plan1192_hidden_record_free` 显式构建验证。故障注入覆盖转移后的拥有字段与后续失败的传播返回。
- **T-03（候选与全量复测）**。重建并盖章冻结候选，先验证四项冷启动，再用 PLAN-096 交付 pin 全量冷跑 28 个应用。Todo 定向复验保留全量中先运行 Tetris 的共享依赖准备顺序。Sys Monitor 和设置作为大模块对照。

## 5. 测试设计

- `cargo t ace-a2x`，以及 `plan1192_hidden_record_free` 的显式 Rust 编译与释放验证。
- 记录四个优先应用的 Rust 字节数、后端构建、前端发射、编译和首帧时间。使用 `a2r`、merged、单实例、2 秒观察、240 秒启动上限和相同 mpv。
- 运行 AutoOS `scripts/tests/test_v_neg_and_ba01.py` 和完整 28 应用 A2R 审计。

## 6. 验收标准

- **AC-01**。`ace-a2x` 固定组及 `plan1192_hidden_record_free` 释放验证通过，Rust 事件模块传播错误不出现悬垂、泄漏或重复释放。
- **AC-02**。Launcher 和 File Manager 的生成 Rust 体积显著下降。Launcher 在 120 秒内出首帧。Todo、Notes 在历史 240 秒冷启动预算内出首帧。File Manager 在同一预算内完成冷编译，核对首帧或独立的下游源码诊断。
- **AC-03**。使用 [AutoOS PLAN-096](../../../../auto-os/docs/plans/archive/096-os-apps-source-cleanup-and-config-backend.md) 交付的 28 个 app pin 完成原配置全量复跑，候选及输入回读通过。基线确认的 16 项保持通过，保留原始全量结果及同配置补跑，逐个核对新增首帧。

## 7. 执行步骤

- [x] **T-01** 确认热点并完成四份原始 Rust 诊断副本的独立编译。
- [x] **T-02** 实现标准库事件模块传播错误收敛并完成释放和固定组校验。
- [x] **T-03** 盖章候选，记录四项定向冷启动并全量复跑 28 个交付 pin。

## 8. 复审记录

2026-12-10 · `stage: new | plan_id: auto-lang/PLAN-1328 | plan_revision: 1 | status: drafting`。与功能修复 [PLAN-1327](1327-a2r-codegen-record-pack-and-av-backend-builtins.md) 解耦单列，避免性能优化改动与功能修复互相阻塞复审。

2026-12-11 · 用户确认冷编译超时由本计划跟进。PLAN-1327 的固定候选（AutoLang `8023082a24`、AutoUI `06567f76`）在同一全量审计中复现以下数据。T-01 对三例统计字节与清理调用构成，T-03 用同 pin 复测超时及首帧，并保留原计划的控制应用。

| 应用 | 生成 Rust 字节 | 进程耗时 | 结果 |
|---|---:|---:|---|
| Launcher | 63,453,247 | 240.416 秒 | 达到启动预算 |
| Jade Edit | 53,907,050 | 240.220 秒 | 达到启动预算 |
| File Manager | 79,793,912 | 240.302 秒 | 达到启动预算 |

2026-12-11 · PLAN-1327 同步 PLAN-175 后，以相同 app pin 和 240 秒冷启动预算复验。上述三例均生成与历史记录字节数一致的 Rust 文件，耗时分别为 Launcher 240.209 秒、Jade Edit 240.199 秒、File Manager 240.412 秒。固定输入与原始报告见 `D:/autostack/plan-artifacts/plan-1327/audit-28-review.md` 和 `audit-28-review/report.json`。

## 9. 待澄清事项

- `err_frees` 收敛后是否同步减少 `rustc` debuginfo（或维持当前 debuginfo 合同），T-01 实测字节构成后再定，优先消除源码重复膨胀本身。

2026-12-11 · PLAN-1327 合并候选的 28 应用原条件审计已完成。Launcher 全量冷启动 240.173 秒到预算。Jade Edit 本轮在 170.011 秒进入后端源码诊断，File Manager 在 231.733 秒进入 Rust `E0382`，三例各自的生成 Rust 与历史摘要完全一致。按原计划复测模块体量、冷编译与首帧。源码及生成 Rust 诊断见 [PLAN-1327 交付报告](../reports/1327-delivery.md) 和[逐应用审计](../../../../plan-artifacts/plan-1327/phase4-product-merge/report.md)。

2026-12-11 · AutoOS PLAN-096 交付候选 `1327-f` 完成同配置 28 应用审计，逐仓与候选 SHA-256 回读通过。用下列样本对照后端构建、前端 Rust 发射与生成模块编译；Todo 和 Notes 的合并 Rust 后端已构建，前端 Rust 文件分别在 216.134 秒和 215.103 秒写出。Launcher、Jade Edit、File Manager 和 Todo 的生成 Rust 与 PLAN-1327 合并候选逐字节相同。保留 Jade Edit 的 `back::wsys` 源码诊断及 File Manager 在 PLAN-1327 的 `E0382`，以便在性能复测中继续跟踪。 [原始报告](../../../../plan-artifacts/plan-096/audit-28-after-delivery/delivered/report.json) · [生成文件摘要](../../../../plan-artifacts/plan-096/audit-28-after-delivery/generated-rust-comparison.json)

| 应用 | 生成 Rust 字节 | 本轮耗时 | 结果 |
|---|---:|---:|---|
| Launcher | 63,453,247 | 240.289 秒 | 启动预算耗尽，已写出前端 Rust |
| Jade Edit | 53,907,050 | 221.941 秒 | 已生成 DLL，后端源码拒绝 `has` |
| File Manager | 79,793,912 | 240.229 秒 | 启动预算耗尽，已写出前端 Rust |
| Todo | 15,464,981 | 240.272 秒 | 启动预算耗尽，已构建合并后端 |
| Notes | 16,478,814 | 240.197 秒 | 启动预算耗尽，已构建合并后端 |

2026-12-12 · stage: work | status: executing | owner: 排查 AutoOS Rust 适配问题。开工前核对活动聊天、分支和工作树，未发现其他实施者。优先实测 Launcher、File Manager、Todo 和 Notes；全量回归以 PLAN-096 交付 pin、单 app 240 秒、2 秒首帧窗口和累计确认 16/28 为固定对照。

2026-12-12 · T-01。四份原始模块的诊断副本收敛错误清理后，单独 rustc 均退出 0。Launcher 63,453,247 → 6,380,518 字节，58.001 秒。File Manager 79,793,912 → 8,648,240 字节，34.179 秒，旧 `E0382` 未复现。Todo 15,464,981 → 7,048,499 字节，19.571 秒。Notes 16,478,814 → 10,860,297 字节，50.627 秒。首次诊断副本因样本文本替换的嵌套 match 匹配错误被 rustc 拒绝，原始日志保留。实施树为 `codex/plan-1328-dev`，基面 `f533179c33`。编译对照从 PLAN-096 工具生产者 `cd46a78e9c` 应用同一补丁。此阶段尚未验证应用首帧。

2026-12-12 · r3 保持用户指定的冷启动范围。File Manager 冷编译成功后可能出现独立的后端源码诊断，该诊断保留在全量与债务台账中，按实际帧计数。已复用主线 PLAN-1329 的语言能力，补充本轮固定 pin 实测触发的 AGE 包记录字段声明逗号。局部绑定 task 的兼容试验未通过语法回归并已撤回，固定 File Manager pin 的后端诊断保留。

首次真实候选 T-03 四项有两个首帧。Launcher 44.755 秒，Todo 223.798 秒。Notes 240.190 秒耗尽预算。File Manager 编译成功并在 97.670 秒进入后端字段逗号诊断。第二候选 Launcher 53.575 秒、Notes 231.445 秒出首帧。Todo 在未先运行 Tetris 的独立生成 target 上到达 240.225 秒，生成 Rust 字节数与前版相同。File Manager 通过逗号后暴露后端 let task 声明诊断。保留两轮完整失败收据。

2026-12-12 · T-02 显式原生测试在固定候选的工具源与最终测试夹具上通过 3/3（包含子编译共 2.55 秒）。故障注入覆盖后续分配失败与已转移记录字段的释放。初次运行的临时目录丢失引发链接失败，补建专用目录后完整重跑。候选 v2 冻结，原复测顺序保留。证据目录 D:/autostack/plan-artifacts/plan-1328。

2026-12-12 · T-03 首次全量开始后，固定审计组的七个兄弟检出陆续消失，保留 runs/all-v2/report.json 和 invalid-inputs.json。Reader、Music Player、Photo Gallery 等缺依赖结果不计入全量验收。已从冻结提交重建七个检出，锁定并关联到本聊天，在相同候选、28 个 pin 和新冷缓存下以 runs/all-locked 重跑。首次全量中 Launcher 87.069 秒出帧，Todo 238.908 秒产出 DLL，240.316 秒到截止且无首帧收据。此轮数据仅作诊断，最终结论以输入回读通过的运行及独立补跑为准。

2026-12-12 · stage: work | outcome: pass | status: execution_done。冻结候选按原顺序跑完 28 项，SHA-256 和 28 个 app 输入回读通过。首帧 19/28，原 16 项全部保持，新增 Launcher、Todo、Notes。Launcher 36.535 秒，Todo 123.201 秒，Notes 134.107 秒。File Manager 在 50.856 秒生成 DLL，51.672 秒到 `back::downloads` 的 `let task` 源码诊断。全量 865.188 秒，准备 4.031 秒，最终轮无超时。 [可复跑审计](../../../../plan-artifacts/plan-1328/report.md)

首次固定组 2,037 项有 2 个失败。PLAN-1074 用例要求旧的 `match` 渲染，PLAN-981 用例警报新增逗号引起的 AGE 包文法摘要改动。原 AGE 文法在同一冻结用例通过。保留失败收据，检查显示 helper 和 `?` 传播，核对有效字段逗号及无效双逗号。其余冻结 profile 摘要用例通过。最终 `ace-a2x` 674/674、`ace-source` 1,363/1,363，排除 16，未运行终态 0。正式准备 76.642 秒，测试命令 112.466 秒。显式构建验证 3/3，新故障注入单例实际 0.54 秒。 [初次固定组](../../../../plan-artifacts/plan-1328/fixed-union-run/results.json) · [最终固定组](../../../../plan-artifacts/plan-1328/fixed-union-final-run/results.json)

2026-12-12 · stage: review | scope: final | outcome: pass | reviewed_commit: 8de0a06b6d | next: merge。AC-01/02/03 和现有 Spec 增量均已复核，源码诊断按固定输出记录。 [正式复审](../../reviews/1328-a2r-module-size-and-compile-time-review.md)

2026-12-12 · stage: merge | outcome: pass | landed: 2d7266edbf708733e7c3b95e292abed8f7eb6194。快进合入 master，已回读复审提交的生产代码和 Spec，文档 blob 2d8885575cf8df5e1c4b3a0ed9672ed866c0cec0。19/28 为本次冻结输入下的实际首帧覆盖率。 [交付报告](../reports/1328-delivery.md)

2026-12-12 · stage: cleanup | worktree: removed | scratch: cleanup-pending。实现工作树通过 reparse point 检查后已移除，已合并的实施分支也已删除。File Manager 的固定输入与原始审计按 OS095-A2R-STARTUP-COVERAGE 留存。自动审批拒绝递归清理本计划的四个临时构建目录，返回原因 blocked by policy，缓存清理登记待续。
