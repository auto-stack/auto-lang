---
plan_id: PLAN-1225
status: archived
feature_name: ACE W2 剩余原页业务与真窗验收
author: [Codex]
created_at: 2026-12-04
updated_at: 2026-12-04
plan_revision: 1
current_step: 8
total_steps: 8
depends_on: [PLAN-1097, PLAN-1172, PLAN-1173, PLAN-1175, PLAN-1177, PLAN-1190, PLAN-1217]
supersedes_spec_components: [docs/specs/ace-migration/m2-ac-guest-host.md]
new_spec_components: []
touched_goals: [GOAL-002]
affects: [ace-native, ace-core, auto-ui, auto-os]
---

# [PLAN-1225] ACE W2 剩余原页业务与真窗验收

## 0. 变更摘要

2026-12-04 接 [1190](archive/1190-ace-w2-w3-desktop-closeout.md)、[1217](archive/1217-ace-t04-ac-dyn-and-a2r-recursive-records.md) 后四个原页差额，交 [1068](1068-ace-m2b-three-backend-parity-and-aac-proof.md) T-04。

## 1. 目标

在原 985/W1 对照输入上让 015 Notes、028 Launcher、029 Gallery 和 Code Editor 以 `engine=ac` 完成原页真窗及逐项业务验证。冻结 T-04 全分母，以同版有效收据复用既已关闭页。

## 2. 架构方案

原作者源 → 受检组件包 → `acmod` 原生模块 → AutoUI 窗口及真实动作 → 业务/资源证据。多段 journal、释放容量和动态值只在实际责任层修正。Code Editor 的重复 `CursorMoved` 交 `auto-os/widgets-gallery` 页面责任方；本计划跟进同版原页复验。和 1223/1224 共用已交 runtime/包能力及原有导入边界。

## 3. 技术栈

`experimental/ace/crates/native/src/acmod/`、`native/tests/acmod_json_lane.rs`、`core/src/source/age_component.rs` 的 `model_list_type`，AutoUI `ace_node_desktop_window`/`ace_node_desktop_ac_http`，各原页的 `--project` / `--source` 入口及 W1 既有脚本。

## 4. 需求分析与背景调查

1190 真窗装载已越过 015、028 的嵌套列表类型前门，业务 `.Init` 分别报 `-1019` 和 `-31`。r19 对 `ERR_QUEUE_FULL` 负控仍观察到状态回滚。029 记录首错为 `source.move-required`，与深层动态行被当作 `List<Str>` 相关。[1221](archive/1221-ace-os064-dyn-assign-text-find-store-backtick-and-event-profile.md) 已归档（`41b0434f0f`），分别修复 029 动态字段装箱和 028 分号包面问题。T-01 在含此修复的候选上重放原页，核对 W2 原业务两项是否仍挡在后续阶段。Code Editor 既有证据已证明引擎级游标可用，原页重复处理器由页面层修。用户授权在 auto-lang 建立协调与实施计划，跨仓按各自写入规则落地。

## 5. 详细设计

| 原页 | 原债务 | 交付条件 |
|---|---|---|
| 015 Notes | `D-1173-01` | 在同一 handler 连续两次带 JSON 解码的 `.await` 完成 POST/GET 并更新真实 Notes 列表；命中两次 journal 的重放没有重复副作用。失败分支按现有事务合同回滚 |
| 028 Launcher | `D-1097-17` | 原 `Init` 加载、读取真实启动项并观察生命周期；正例容量覆盖合法循环工作量，超真实预算仍具名 `ERR_QUEUE_FULL` 且回滚 |
| 029 Gallery | `D-1177-01` | 原页越过三处 move-required，真实 JSON 动态行显示并完成冻结的 Gallery 交互，错误路径仍有一致的元素类型和借用/释放检查 |
| Code Editor | `D-1172-03` | 页面唯一 `CursorMoved` 投影，原页真窗编辑/游标读回与预期一致，重复绑定负例维持原拒绝 |

### 规范增量

| delta_id | 操作 | 目标 | 规则变化及理由 | 验收 |
|---|---|---|---|---|
| SD-01 | modify | `docs/specs/ace-migration/m2-ac-guest-host.md` | 沉淀已验证的多段重放、释放和动态状态边界 | AC-02/03 |

## 6. 测试设计

以 `ace_node_desktop_window` 实际渲染原页，记录输入/组件哈希、`engine=ac`、真实帧、业务动作和状态、错误、实例卸载及适用资源证据。正反控按 §5，另验共享修改影响的 `ace-native`、必要 `ace-av ace-source` 和 AutoUI 对应宿主/窗口组。R19 已验的 W3 与其他 W2 页按本次候选身份核对，复用条件不足时补跑。0 帧环境记录作为待重放条件。

## 7. 验收标准

- AC-01（work）以 985 原页分母确认各行的版本、候选和实际剩余首错。
- AC-02（work）四页原入口真窗业务通过，负控及资源状态按 §5 可观察。
- AC-03（review）独立核各原页/动作、原生路径、跨仓身份与适用固定门禁。
- AC-04（merge）向 1068 T-04 和 985 W2 交接，归档并汇总余量及其责任。

## 8. 执行步骤

开工时在可用的任务面板登记任务。专树 `D:/autostack/.wt/lang-1225/` 下各实际写入仓，分支 `plan-1225-dev`。

- [x] T-01 冻结原页和实际首错
  - owner_stage `work`。以含 1221 的候选按 r19 与 985/W1 逐页复验，同 1223、1224 及页面维护方去重。
- [x] T-02 补 Notes 重放及端到端动作
  - owner_stage `work`。用 `ace_node_desktop_ac_http` 缩证，再跑 015 原工程及回滚。
- [x] T-03 补 Launcher 释放容量与回滚
  - owner_stage `work`。在 `acmod_json_lane.rs` 和 028 原入口分别观察合法与超限结果。
- [x] T-04 补 Gallery 动态行原页验收
  - owner_stage `work`。验证 `model_list_type` 的实际归因，区分 1221 已交场景，跑 029 原工程。
- [x] T-05 接页面修复并复验 Code Editor
  - owner_stage `work`。以页面维护方交付版本做原页游标与真窗验证。
- [x] T-06 复跑门禁与汇总 W2 原分母
  - owner_stage `work`。AC-01/02，同源 W1 对照、原入口产物和适用组。
- [x] T-07 独立复审跨仓真窗业务和生命周期
  - owner_stage `review`。AC-03。
- [x] T-08 合入、交付 W2 证据并归档
  - owner_stage `merge`。AC-04。

## 9. 复审与验证记录

- 2026-12-04 `stage: new | plan_id: PLAN-1225 | plan_revision: 1 | outcome: pass（审计可开工） | next: work/T-01`。本计划未运行真窗。
- 2026-12-04 `stage: review (T-07) | outcome: PASS`：独立复审核对 `auto-lang@d78ba723c7`、`auto-ui@c32261a8`、`auto-os@d0f2817` 全部提交 diff、4 页 `engine=ac` 真窗 JSON 收据与负控、生命周期/所有权边界与无残留 debug/workaround。

### 跨仓落主提交
- `auto-lang` (`master`): `6f63f3f722` (merge of `plan-1225-dev@d78ba723c7`)
- `auto-ui` (`master`): `dd6ff82d` (merge of `plan-1225-dev@c32261a8`)
- `auto-os` (`main`): `d4f2a09` (merge of `plan-1225-dev@d0f2817`)

### W2 剩余四页原工程真窗收据（`AUTO_UI_ENGINE=ac`，`ace_node_desktop_window.exe`）
- `015-notes`（`D-1173-01`，`--project .../015-notes/src/front/app.at --script "5:send:0:Init,15:send:0:NewNote"`）：`exit 0`，`engine=ac`，`errors=[]`，`frames_rendered=44`，`machine_dispatches=2`；`Init` 加载 6 条种子笔记，`NewNote` 追加第 7 条笔记（`st_draft_id="6"`，`st_tag_context="note-6"`）。
- `028-launcher`（`D-1097-17`，`--script "5:send:0:Init,10:send:0:Init"`）：`exit 0`，`engine=ac`，`errors=[]`，`frames_rendered=43`，`machine_dispatches=2`；12 个启动项与 `gcount="1 / 12 apps"` 正常填充。
- `029-photo-gallery`（`D-1177-01`，`AUTO_PHOTO_ROOT=.../029-photo-gallery/src/front/tests/screenshots` 7 张真实 PNG，`--project .../029-photo-gallery/src/front/app.at --script "5:send:0:Init,15:send:0:OpenGallery,30:send:0:ReloadDir,45:send:0:ToggleFavSelected"`）：`exit 0`，`engine=ac`，`errors=[]`，`frames_rendered=43`，`machine_dispatches=4`，`backend_wakes=2`，终态 `total=7`（越过 `mir.use-after-move` 与动态行路径）。
- `widgets/code-editor`（`D-1172-03`，`--source .../widgets-gallery/src/front/pages/code-editor.at --script "5:send:0:ToggleWrap,8:send:0:ToggleVi,11:send:0:SourceChanged,14:send:0:CursorMoved"`）：`exit 0`，`engine=ac`，`errors=[]`，`frames_rendered=43`，`machine_dispatches=4`（`wrap=true`、`vi=true`、`edits=1`、`line=1`、`col=0`）；重复 `.CursorMoved` 负控 `code-editor-dup-neg.at` `exit 4`（`source.age.component-duplicate`）。

### 固定门禁与回归结果
- `cargo test -p auto-lang-core --lib value_json`：`1 passed; 0 failed`（`heap_object_to_json_serializes_auto_val_node`）。
- `cargo test --manifest-path experimental/ace/Cargo.toml -p ace-core --test conformance plan1216_wave4c`：PASS（含 `plan1225_try_store_call_preserves_widget_list_state_across_unwind` 与 `plan1225_user_local_moved_in_try_still_rejected`）。
- `cargo test --manifest-path experimental/ace/Cargo.toml -p ace-core --test conformance plan1177`：`7 passed; 0 failed`。
- `cargo test --manifest-path experimental/ace/Cargo.toml -p ace-native --test acmod_package_lane`（`t03-prep` env）：`16 passed; 0 failed`（含 `plan1225_try_store_call_preserves_widget_list_state_and_releases_cleanly` `release()==0` 与 `plan1225_user_local_moved_before_read_still_rejected_by_mir_verify`）。
- `cargo test --manifest-path experimental/ace/Cargo.toml -p ace-native --test acmod_json_lane -- --test-threads=1`（`t03-prep` env）：`12 passed; 0 failed`（含 `pre_epoch_deferred_free_overflow_still_returns_err_queue_full_and_rolls_back` `-31` + 回滚）。
- `auto-ui`: `ace_node_desktop_ac_host` `12 passed; 0 failed`；`ace_node_desktop_ac_http` 定向 3 例（`a_handler_with_two_consecutive_json_awaits_commits_once_and_rolls_back_on_error`、`plan1225_015_notes_back_proxy_roundtrip`、`a_back_api_package_page_awaits_through_the_ac_host_and_drops_late_replies_after_close`）均 `1 passed; 0 failed`；`ace_source_prep` `100 passed; 2 failed`（基面既有无关失败 `p112_normalizes_the_real_025_store_model`、`real_u03_apps_load_through_desktop_bridge`）；`ace_back_api` `15 passed; 4 failed`（基面既有 PLAN-1134 `~T` 签名断言未同步项，与本 diff 无关）。

### 规范沉淀与清理对账
- SD-01 已沉淀至 `docs/specs/ace-migration/m2-ac-guest-host.md` §8.5；`1068` T-04 收据已更新。
- 工作树 `D:/autostack/.wt/lang-1225/{auto-lang,auto-down,auto-ui,auto-web,auto-os}` 经 `wt-guard.ps1` 全检 `clean` 后移除；`plan-1225-dev` 分支已删；暂存目录 `D:/autostack/plan-artifacts/plan-1225/` 已整目录删除，未留任何仓外散落输出。

## 10. 待澄清事项

Code Editor 先由页面 owner 修，T-01 核其承接版本。四页之后的新首错按原 required 和真实根因归属，不将已过的首阶段扩报为整页通过。
