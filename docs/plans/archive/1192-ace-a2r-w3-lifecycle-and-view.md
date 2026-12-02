---
plan_id: PLAN-1192
status: archived
feature_name: W3 A2R 隐藏记录释放与视图验收
author: [Codex]
created_at: 2026-12-02
updated_at: 2026-12-03
plan_revision: 2
current_step: 5
total_steps: 5
depends_on: [PLAN-1074]
supersedes_spec_components: [docs/specs/ace-migration/m2-autoui.md]
new_spec_components: []
touched_goals: [GOAL-002]
---

# PLAN-1192 · W3 A2R 隐藏记录释放与视图验收

## 0. 变更摘要

2026-12-02 r2。按用户要求将未启动草案按交付范围合并。实施和证据按阶段登记。

## 1. 目标

关闭 D-1074-01，并用 1068 的正式合同判定 D-1074-02。复验 W3 实际页面、释放和视图计算来源，交版本化证据。

## 2. 架构方案

D-1074-03 的 storage/Todo 归 1190 的服务阶段。D-1074-02 是否需生产新视图状态出口按 1068 确认的 required 口径处理。

## 3. 技术栈

ACE A2R、`rustc`、AutoUI package/A2R overlay，固定 `cargo t ace-a2x` 按触面补原入口。准备与实跑分别登记，新增用例含设置与清理逐例核对 ≤10 秒。

## 4. 需求分析与背景调查

本次授权为整合已有立项草案。执行时绑定实际源、资产和正式消费版本。现有依据包括 [1074 W3 归档](archive/1074-autoui-w3-a2r.md)、[D-1074-01/02](KNOWN-DEBT-AND-RISKS.md)、[A2R 降级入口](../../experimental/ace/crates/a2x-rust/src/lower.rs)、[T-04 接收项](1068-ace-m2b-three-backend-parity-and-aac-proof.md)。

## 5. 详细设计

### 5.1 W3 A2R 隐藏记录释放与视图边界核验

关闭 D-1074-01 隐藏记录释放缺口并回补 W3。对 D-1074-02 按 1068 现行合同明确 package 视图投影与 A2R state/handler 的可接受边界。若当前 required 要求 A2R 直接供给列表和记录，交正式状态导出和消费实证。

从 1074 的 038 DFS 栈和无效泛型 free helper 复现，确认隐藏类型进入可解析记录集合并生成具名释放。对 D-02 用实际 package 页区分视图计算所属后端。T-01 提交原合同判定，让 1068 确认 required/现有支持范围。涉及新增公开状态合同的实现列在明确范围后推进。

| 用例 | 验收 | 实际路径与可区分结果 |
|---|---|---|
| V-01 | AC-01/02 · 隐藏记录释放 | 隐藏记录含 owned `str`/record/list 的定向控制观察真实释放与多轮实例关闭，能区分原 no-op。复验 038及适用 W3 页。 |
| V-02 | AC-01/02 · 视图归属 | 在原 package 页证实 state/handler 与 view/list 的运行归属。若 D-02 为 required，验证实际 A2R 导出/宿主读回和原页窗口，使用拒绝旧 package 视图代算的负控。 |

1068 确认 D-1074-02 是否为本轮 required，并记载依据。D-1074-03 的 storage/Todo 原页回补由 1190 承接。

### 规范增量

| delta_id | 类型 | 规范目标 | 变更与验收 |
|---|---|---|---|
| SD-01 | modify | `docs/specs/ace-migration/m2-autoui.md` | 按对应阶段的审定实证记入行为、适用范围和正式版本，关联 AC-01/02/04。 |

## 6. 测试设计

保存各阶段原失败、实际入口、修复后行为及适用旧输入控制。结果按源、资产、SDK/ABI、编译和运行工件绑定，记录实测范围和耗时。阶段移交包含触达生产者、宿主和公开消费端的证据。§5 所列用例待执行。

## 7. 验收标准

| ID | owner_stage | 关闭条件 |
|---|---|---|
| AC-01 | work | 每个阶段的原入口、独立判据和发布版本证据齐。 |
| AC-02 | work | 所有本计划负责的必验项及其反例通过，具名先决缺口保持待验。 |
| AC-03 | review | 对冻结修订独立复核，受影响的已交阶段按变更范围复验。 |
| AC-04 | merge | 正式合入和规范登记，向对应接收方交逐项结果。 |

## 8. 执行步骤

开工时在可用待办工具登记任务。预定工作树 `D:/autostack/.wt/lang-1192/auto-lang`、`D:/autostack/.wt/lang-1192/auto-ui`，分支 `plan-1192-dev`。实际开工核对仓、树、版本及写入范围。证据位于 `D:/autostack/plan-artifacts/plan-1192/`。

- [x] T-01 冻结原问题与 D-02 口径
  - `owner_stage: work` · AC-01/02。用 1074 的 038 控制定位 no-op；和 1068 核对 D-02 当前承诺及验收范围。
  - [✅ 已完成 2026-12-03] 已定位 `D-1074-01` 根因（`collections_facts.rs:155` 对 `Object`/`Dyn` 标 `OwnedKind::Deep(tid)` → `lower_coll.rs:730-738` 未命中 `view.record`/`variant` 退回 `a2x_coll_free_T<id>` → `module.rs:540-555` 发射泛型 no-op；且 `coll.rs:681-682` `A2xDyn::a2x_elem_free` 未调用 `a2x_str_free` 释放 owned `Str` 与唯一持有的 `List`/`Object`）；已核 `1068` §T-04/§639 与 `ace_node_desktop.rs:4224-4235,6599-6630` 对 `D-1074-02` 的 `a2r_overlay` 口径，见 §9。
- [x] T-02 交付隐藏记录可观察释放
  - `owner_stage: work` · AC-01/02。实现实名释放及旧类型控制，复验 038 和受影响 W3 页。
  - [✅ 已完成 2026-12-03] 冻结提交 `3342814bfe`：`SemanticView::{is_dyn_or_object,has_dyn_or_object_types}` + `a2x_coll_dyn_free` + `impl Drop for A2xStr` + `ObjectSet` `a2x_dyn_share` + 失败关闭 `reject_unresolved_free_helpers`（`a2r.module.unresolved-free`）；`plan1192_hidden_record_free`（`--ignored` rustc 2/2 PASS, 2.97s）与 `cargo t ace-a2x`（432/432 PASS）全绿，见 §9。
- [x] T-03 完成视图证据与回填
  - `owner_stage: work` · AC-01/02。按确定的 required 口径运行实际 package 页，必要时完成真实 A2R 状态导出与宿主读回。
  - [✅ 已完成 2026-12-03] `auto-ui` `plan1074_package_module_builds_and_loads`（0.48s PASS）+ `038-minesweeper` 真窗（`AUTO_UI_ENGINE=a2r`，`engine=a2r`，`module_sha256=bfd23db3384946356d8b51240a1437270fd8a9c01f682b3ceb3b54be1fed777b`，`frames_rendered=42`，`errors=0`，`elements=175`，`dispatch_log=2`）；`D-1074-02` 归属边界交 `1068` 核定，见 §9。
- [x] T-04 独立复核阶段证据
  - `owner_stage: review` · AC-03。在同一冻结工作树核对阶段输入、机器路径与负控，确认已给消费者的收据与实际版本一致。
  - [✅ 已完成 2026-12-03] 独立只读 `research` 子代理复核冻结提交 `3342814bfe`：`outcome: pass`（`module.rs` 彻底移除泛型 no-op 兜底并失败关闭、`coll.rs`/`lower_coll.rs` 幂等释放无泄漏/无双释放、无残留调试打印/临时 hack）。
- [x] T-05 合入、交付与归档
  - `owner_stage: merge` · AC-04。合入验收范围并落实规范增量，向有关计划交正式 SHA、命令和逐项结果，再按规则清理归档。
  - [✅ 已完成 2026-12-03] `master` `--no-ff` 合入提交 `42327d952cb38a747797f6cf39e539f4e8a4723e`；已更新 `docs/specs/ace-migration/m2-autoui.md` §15 与 `KNOWN-DEBT-AND-RISKS.md`（关闭 `D-1074-01`，更新 `D-1074-02` 归属实证）；`wt-guard.ps1` 双树 clean 后移除工作树、分支与 `plan-artifacts/plan-1192/` 并归档。

## 9. 复审记录

2026-12-02 | stage: new/revision | PLAN-1192 r2 | outcome: pass（草案合并） | next: work T-01。

2026-12-03 | stage: work（T-01 冻结原问题与 D-02 口径）| PLAN-1192 r2 | status: drafting→executing | worktree: `D:/autostack/.wt/lang-1192/{auto-lang,auto-down}`（`plan-1192-dev` @ `e4155d4c02`）| artifacts: `D:/autostack/plan-artifacts/plan-1192/`：
- **`D-1074-01` 根因定位**：`experimental/ace/crates/core/src/collections_facts.rs:155` 为 `hir::TypeKind::Object { .. } | hir::TypeKind::Dyn` 赋予 `OwnedKind::Deep(tid)`；`a2x-rust/src/lower_coll.rs:730-738` `free_call` 仅查 `self.view.record(tid.0)` 与 `self.view.variant(tid.0)`，未命中时退回 `a2x_coll_free_T<id>`；`a2x-rust/src/module.rs:540-555` 对未解析 `a2x_coll_free_T*` 发射 `fn {name}<T>(_: &mut T) {}` 泛型 no-op。此外 `a2x-rust/src/coll.rs:681-682` `A2xDyn::a2x_elem_free` 仅做 `*self = A2xDyn::Nil`，未显式调用 `a2x_str_free` 递减 `live_str_bytes`，也未递归释放唯一持有的 `List`/`Object` 元素。
- **`D-1074-02` 口径核对**：`1068` §T-04（line 639）要求 1192 提交释放和视图范围证据并由 1068 核对 D-02 required 口径；`auto-ui/crates/auto-ui-runtime/src/ui/ace_node_desktop.rs:4224-4235,6599-6630` 当前通过 `a2r_overlay` 保留 package 引擎的 view/text/list 投影并由 A2R 模块接管 state/handlers，报告 `engine="a2r"`、`module_sha256`、`guest_dispatches`（T-03 按此实证归属边界，暂不新增 `auto-ui` 状态导出 API）。

2026-12-03 | stage: work（T-02/T-03 完成）| PLAN-1192 r2 | frozen_commit: `3342814bfecdc2561e2b95fdcf99063a9d593589`（`.wt/lang-1192/auto-lang` @ `plan-1192-dev`）：
- **T-02 实现**：① `a2x-core/src/semantic_view.rs` 新增 `is_dyn_or_object` 与 `has_dyn_or_object_types`；② `a2x-rust/src/coll.rs` 新增 `a2x_coll_dyn_free`（释放 `A2xStr` 并对 `Rc::strong_count == 1` 的 `List`/`Object` 递归清元素）、接线 `A2xDyn::a2x_elem_free` 并为 `A2xStr` 实现幂等 `Drop`；③ `a2x-rust/src/lower_coll.rs` 在 `owned_kind_of_ty`/`free_call` 为 `Object`/`Dyn` 发射 `a2x_coll_dyn_free`，并在 `ObjectSet` 对 `Object`/`Dyn` 局部值改用 `a2x_dyn_share`；④ `a2x-rust/src/module.rs` 将含 `Object`/`Dyn` 的模块纳入 collections 车道，并移除 `a2x_coll_free_T*<T>` 泛型 no-op 兜底，改为 `reject_unresolved_free_helpers` 失败关闭（`a2r.module.unresolved-free`）。
- **T-02 验证**：
  - `cargo test --manifest-path experimental/ace/Cargo.toml -p ace-a2x-rust --lib p1192_unresolved_free_helper_is_rejected_not_emitted_as_noop`：1 passed（≤1s）。
  - `cargo test --manifest-path experimental/ace/Cargo.toml -p ace-a2x-rust --test plan1192_hidden_record_free`：1 passed（≤1s，确认无 `a2x_coll_free_T*` 兜底且发射 `a2x_coll_dyn_free`）。
  - `cargo test --manifest-path experimental/ace/Cargo.toml -p ace-a2x-rust --test plan1192_hidden_record_free -- --ignored --nocapture`：**2 passed, 0 failed**（2.97s，每例 ≤10s）：`p1192_hidden_object_owned_str_releases_live_bytes_across_rounds`（5 轮 `live_str_bytes() == 0`）与 `p1192_hidden_object_scalar_dfs_runs_multiple_rounds`（多轮累计 `12`）。
  - `cargo t ace-a2x`：`PASS: ace-a2x`（432/432 passed，0 failed，含 `lang_a2r_1115::v02_b_dynamic_named_traps` 2.10s）。
- **T-03 实证（`D-1074-02` 视图归属）**：
  - `auto-ui`：`cargo test -p auto-ui-runtime --features ace-bridge --test ace_node_desktop_a2r --locked --offline plan1074_package_module_builds_and_loads -- --ignored --nocapture` **1 passed**（0.48s）。
  - `038-minesweeper` 真窗（`AUTO_UI_ENGINE=a2r`，`ace_node_desktop_window.exe --project .../038-minesweeper/src/front/app.at --instances 1 --hold-ms 2500 --min-frames 2 --script "3:click:0:4"`）：`exit=0`、`engine="a2r"`、`module_sha256="bfd23db3384946356d8b51240a1437270fd8a9c01f682b3ceb3b54be1fed777b"`、`frames_rendered=42`、`errors=0`、`elements=175`、`states=17`、`dispatch_log=2`。运行归属确认：state/handler 由编译期 A2R 模块承载，view/list 投影由宿主 package 引擎（`a2r_overlay`）承载，证据交 `1068` 裁定 `D-1074-02` required 口径。

2026-12-03 | stage: review & merge（T-04/T-05 完成）| PLAN-1192 r2 | status: executing→archived | frozen_commit: `3342814bfecdc2561e2b95fdcf99063a9d593589` | merge_commit: `42327d952cb38a747797f6cf39e539f4e8a4723e`：
- **T-04 独立复审**：只读 `research` 子代理对冻结提交 `3342814bfe` 逐项核对 AC-01..AC-04，`outcome: pass`（零阻塞项，无 workaround/调试残留）。
- **T-05 落盘与清理**：`docs/specs/ace-migration/m2-autoui.md` §15 已更新；`KNOWN-DEBT-AND-RISKS.md` 已关闭 `D-1074-01` 并更新 `D-1074-02`；`wt-guard.ps1` 检查 `.wt/lang-1192/{auto-lang,auto-down}` 均 clean 后移除工作树、`plan-1192-dev` 分支及 `D:/autostack/plan-artifacts/plan-1192/`，计划归档至 `docs/plans/archive/1192-ace-a2r-w3-lifecycle-and-view.md`。

## 10. 待澄清事项

1068 明确 D-1074-02 的验收要求后再开始新增公共状态出口的工作。
