---
plan_id: PLAN-1174
status: archived
completion_kind: delivered
feature_name: AC W2 Store 裸列表與可選記錄投影
author: [Codex]
created_at: 2026-12-01
updated_at: 2026-12-02
plan_revision: 1
current_step: 5
total_steps: 5
depends_on: [PLAN-1097, PLAN-1166]
supersedes_spec_components: [docs/specs/ace-migration/m2-autoui.md]
new_spec_components: []
touched_goals: [GOAL-002]
affects: [ace, auto-ac, autoui]
---

# PLAN-1174 AC W2 Store 裸列表與可選記錄投影

## 0. 变更摘要

2026-12-01 r1。依 1097 收口核對後的立項授權，承接 D-1097-27。沿 985 r43 已簽 W2 邊界取得後續 AC 補證。

## 1. 目标

恢復 017／018／021 的 Store 宣告到原生狀態欄位、初值、更新與讀回。裸列表只有唯一且可核對的元素型才投影。可選記錄要保持 `None` 與有值分支。

## 2. 架构方案

以 AutoUI `ace_route.rs` 的 `prepare_store_units` 調用及 `ace_source_prep.rs` 的 store 準備，追到 AutoLang `source/age_component.rs` 的包事件派生及 `source/age_package.rs` 受檢綁定。先分離作者源型別、型別化應答與實際狀態 cell。

## 3. 技术栈

AutoLang 與 AutoUI。落點依 T-01 證明是在受檢投影或 AutoUI 包源準備。 預定工作樹 `D:/autostack/.wt/lang-1174/auto-lang`，分支 `plan-1174-dev`。有 AutoUI 改動或真窗聯驗時使用同組兄弟樹。計畫材料歸 `D:/autostack/plan-artifacts/plan-1174/`。

## 4. 需求分析与背景调查

- D-1097-27 記錄 017 的 `st_contacts`、018 的 `st_books` 為裸 `[]`，021 的 `st_current` 為 `?Article`。前綴來自 store→cell 投影。017 的原頁另外消費 `Http.get_json`。
- 取 [D-1097-27](KNOWN-DEBT-AND-RISKS.md)、[1166](archive/1166-ac-component-package-wiring.md)、[1097 §8](archive/1097-ace-ac-autoui-w2-and-age-host.md#8-执行步骤)。
- 取材基面 auto-lang `de357f06d0`、AutoUI `3db70f9d`。工作階段重釘配對提交、原頁來源與產物身份。2026-12-01 的授權為立項、修訂與排程。本輪交草案。

## 5. 详细设计

可獨立驗證投影與 AC runtime。017 整頁 HTTP 行為取 1172 的已交版本；其他行在各自原入口齊時即交。無法唯一證明元素型時維持具名診斷，原頁若需要新的動態值型，先記錄最小復現與適用規則。

交付逐行包含原 W1 項目 ID、AC 對應原入口、實際聲明或資源、配對提交、命令、終態和可獨立判定的觀察。條件排除與實際失敗分列。定向能力結果與原頁通過分開記錄。必驗原頁尚缺證時保留其待交任務。正式接收歸 985，1074 依其自身 A2R 入口驗證實際涉及的同源項目。

### 规范增量

| delta_id | 動作 | 目標 | 交付規則 | 驗收 |
|---|---|---|---|---|
| SD-01 | modify | `docs/specs/ace-migration/m2-autoui.md` | 記錄 store 欄位投影、裸列表元素推導與可選記錄的支援及拒絕條件。 | AC-01～AC-03 |

## 6. 测试设计

| ID | 覆蓋 | 輸入與入口 | 可觀察結果 |
|---|---|---|---|
| V-01 | 裸列表與空值 | 017／018 原欄位形狀，加一條具型別的對照，從空列表載入一個實際頁面記錄 | 起始空值、操作後記錄欄名與元素型一致，無推導資訊或型別衝突時於受檢前門具名拒絕 |
| V-02 | 可選記錄 | 021 從 `None` 到有值再清除，另送錯型記錄 | 三個狀態各自可讀回，錯型不得發布，兩實例不串 |
| V-03 | 原頁復驗 | 017／018／021 的 W1 登記入口與隔離數據 | 讀回原行要求的內容或路由狀態，017 的 HTTP 另綁 1172 同版收據 |

固定組候選 `cargo t ace-source ace-lowering ace-native ace-av`。AutoUI 按觸面用既有 `ace_node_desktop_ac` 與 store／包派生定向測試。T-01 核原登記入口、選組及前置工具。正反例在專樹實跑，凍結交付按實際改面選完整組及消費者。測試結果目前待執行。

- 原入口從 AutoUI `examples/ui/{017-chat,018-book-reader,021-blog-viewer}/src/front/app.at` 取源。017 使用 `--project`、`--back-origin` 和 `--stream-route`；018 用 `--project` 核根路由書架三本書的標題、作者和進度；021 取原真窗腳本並核選取和清除可選記錄。

## 7. 验收标准

- **AC-01｜work** V-01 的受檢能力與正例按實際入口可重放，原先的首錯具可區分對照。
- **AC-02｜work** V-02 的正常與失敗結果各自可判定，不能靠更早的無關錯誤充當負控。
- **AC-03｜work** V-03 原頁、近鄰或正式復驗的結果可追溯，缺同版產品輸入的行保持待交，標明責任與重放條件。
- **AC-04｜review** 獨立審查原範圍、凍結版本、原頁與負控和 Spec 增量。
- **AC-05｜merge** 正式合入、沉澱規範、按實測向 985 移交、歸檔和清理。

## 8. 执行步骤

開工時有原生 TODO 工具則先登記以下任務 ID。

- [x] T-01 定位 Store 投影丟型位置
  - owner_stage: work。凍結原使用處、包單元和正式的記錄定義，寫出合法與歧義的期望。
  - [✅ 已完成] 2026-12-02。凍結基面 auto-lang `c451c098b2`、auto-ui `2e7eecba`。AC 實測基線：017 `field st_contacts is []`、018 `field st_books is []`（兩者 `chat_store.at`/`book_store.at` 裸 `[]` 配 `Http.get_json`，`src/back/api.at` 均有唯一 `GET -> []Contact/[]Message/[]Book` 契约）；021 補 `.await` 後直達 `field st_current is ?Article` 與 `Variant Option` lowering（另發現 `lower.rs:4517` `DynIs` 缺 `uextend(I32)` 既有缺陷）。
- [x] T-02 接通列表與可選記錄投影
  - owner_stage: work。接 T-01。按 V-01/V-02 做受檢頁源與 AC 狀態的正反例。
  - [✅ 已完成] 2026-12-02。`auto-lang` `908e2aa179`：`age_component.rs` 新增 `infer_bare_list_fields`（裸 `[]` 僅唯一可證元素型投影，無資訊或衝突仍拒）與 `root_option_ann`（`TypeRef::Optional` 準入）；`resolve.rs` 為 `module.global.set` 裸 `None` 重標 `Option<T>`（錯型 `Some(Other)` 保持拒收）；`emit.rs`/`lower.rs`/`acmod_state.rs` 以 16B `TAGGED` 集合 Cell 承載 `Option<T>`（5 條 `Variant*` 指令降級、0/1 讀回、雙實例快照隔離）並修復 `DynIs` `I8→I32`。`auto-ui` `2beb3837`：`ace_back_api::project_store_http_lists` 按唯一 `GET -> []Record` 契约投影 Store 裸列表，021 補顯式 `.await`。永久用例：`ace-core::plan1174_store_field_projection` 5/5（0.07s）；`ace-native::acmod_state_lane` 12/12（0.30s）；`auto-ui-runtime` `plan1174_store_projection_tests` + `plan110` 控制 3/3（0.107s）；`ace_node_desktop_ac` 雙實例真橋 3/3（2.258s，新例 0.971s）。
- [x] T-03 核原頁與上游行為
  - owner_stage: work。接 T-02。在實際 Iced 入口回放，對 HTTP 額外需求保留獨立驗收行。
  - [✅ 已完成（三頁後續非投影卡點具名待交）] 2026-12-02。`AUTO_UI_ENGINE=ac ace_node_desktop_window --project` 實跑：017-chat／018-book-reader 清除 `field st_* is []` 並過全前端驗證，推進至 `try/catch` `mn.invoke`（D-1174-01）；021-blog-viewer 清除 `?Article` 並構出完整 AC PE DLL 過導入審計，推進至 `St_AddPost` 10 字載荷上限（D-1174-02）。
- [x] T-04 獨立複審
  - owner_stage: review。依 T-01～T-03，按 AC-04 逐行核原結果與正式身份。
  - [✅ 已完成] 2026-12-02。outcome **pass**（見 §9 review 行）；新增 9 例均 ≤10s（最長 0.971s）、無隱式編譯、Spec 增量已審。
- [x] T-05 合入與交付
  - owner_stage: merge。依 T-04，凍結回歸、沉澱已審規範，按 AC-05 交 985 並歸檔清理。
  - [✅ 已完成] 2026-12-02。凍結固定組（`--debug-tools`）：`ace-source` 1221/1216/5（＝基線＋5 新例）、`ace-lowering` PASS、`ace-native` 460/458/2（＝基線＋1 新例）；雙倉 rebase 與 `--ff-only` 落主（auto-lang `40269f7374`、auto-ui `4977f40e`）；`m2-autoui.md` SHA-256 `8fdac9099a84856bc075a4ad9d2f57cfd2de4cf798e9e952330ffb664534d1da`；985 與債務帳已更新；歸檔並清理工作樹×4／分支×2／組目錄／`plan-artifacts/plan-1174/`。

## 9. 复审记录

2026-12-01 stage: new | PLAN-1174 r1 | outcome: pass（計畫編制） | next: work/T-01，依 §5 的分階段前置。AC-01～05 待實施及驗證。

2026-12-02 stage: work | plan_id: PLAN-1174 | plan_revision: r1 | outcome: pass | worktree_path: `D:/autostack/.wt/lang-1174/{auto-lang,auto-ui}` | branch: `plan-1174-dev` | base_commit: auto-lang `c451c098b2`, auto-ui `2e7eecba` | code_commit: auto-lang `908e2aa179`, auto-ui `2beb3837` (amended `4977f40e` removing Cargo.lock) | task_ids: T-01, T-02, T-03 | evidence: `ace-core::plan1174_store_field_projection` 5/5 (0.07s), `ace-native::acmod_state_lane` 12/12 (0.30s), `auto-ui` store-projection 3/3 (0.107s) + AC bridge 3/3 (2.258s), 017/018/021 cleared primary `[]`/`?Article` gates | blockers: 017/018 `try/catch` `mn.invoke` (D-1174-01), 021 10-word payload cap `St_AddPost` (D-1174-02) | next_responsible_role: review/T-04.

2026-12-02 stage: review | review_scope: final | reviewer_identity/limitations: 同會話重建自產物與實跑結果 | plan_id: PLAN-1174 | plan_revision: r1 | outcome: **pass** | reviewed_commit: auto-lang `908e2aa179`, auto-ui `4977f40e` | spec_inputs: `docs/specs/ace-migration/m2-autoui.md` sha256=`8fdac9099a84856bc075a4ad9d2f57cfd2de4cf798e9e952330ffb664534d1da` | acceptance_results: AC-01..04 pass (V-01 positive & ambiguity/conflict rejections, V-02 None->Some->None + wrong-record rejection + 2-instance isolation, V-03 017/018/021 primary gates cleared with remaining non-projection gates logged as D-1174-01/02) | findings: 0 blocking (dropped accidental Cargo.lock from auto-ui commit before merge) | next: merge/T-05.

2026-12-02 stage: merge | PLAN-1174:r1 | outcome: **pass** | landed: auto-lang `40269f7374` (`--ff-only`, range-diff `908e2aa179 = 40269f7374`), auto-ui `4977f40e` (`--ff-only`) | canonical_verified: `docs/specs/ace-migration/m2-autoui.md` sha256=`8fdac9099a84856bc075a4ad9d2f57cfd2de4cf798e9e952330ffb664534d1da` | archived: `docs/plans/archive/1174-ac-w2-store-field-projection.md` | cleaned: `wt-guard.ps1` clean ×4, worktrees/branches/group dir & `plan-artifacts/plan-1174/` deleted, registry refreshed | deployment_observation: daily debug/test verification only; batch regression not due (1174 not divisible by 10).

### 本次会话测试与时序表（test-discipline）

| Test module / actual scope | Result and executed/excluded counts | Preparation/build | Discovery | Tests | Cleanup | Total wall time |
|---|---|---|---|---|---|---|
| `ace-core::conformance` (`plan1174_store_field_projection`) | 5 passed / 0 failed / 1085 filtered | 6.18s (debug) | included | 0.07s | included | ~6.3s |
| `ace-native::acmod_state_lane` | 12 passed / 0 failed / 0 ignored | 12.78s (debug) | included | 0.30s | included | ~13.1s |
| `auto-ui-runtime` (`plan1174_store_projection_tests` + `plan110_http_assigned_list_stays_dynamic`) | 3 passed / 0 failed / 3093 skipped | ~4m04s initial lib test debug | included | 0.107s | included | ~0.2s (run) |
| `auto-ui-runtime::ace_node_desktop_ac` (filtered 3 cases) | 3 passed / 0 failed / 18 skipped | 1.67s incremental debug + `--prep-only` | included | 2.258s | included | ~3.9s |
| `fixed-tests.py ace-source ace-lowering ace-native --run-prepared` (frozen `908e2aa179`; machine wait 42s; first cold prepare hit rustc 0xc0000005, re-prepared cleanly with `--debug-tools`) | `ace-source` 1221 run (1216 pass, 5 baseline fail, 1 skip); `ace-lowering` PASS; `ace-native` 460 run (458 pass, 2 baseline fail, 19 skip) | ~45s (`--debug-tools`) | included | 21.349s + <1s + 99.382s | included | ~122s (tests) |

| New case ID | What behavior and oracle it tests | Profile | Actual elapsed seconds | Result / <=10s gate |
|---|---|---|---|---|
| `ace-core::conformance::plan1174_store_field_projection::bare_store_list_with_unique_record_element_projects_cleanly` | V-01: bare `var contacts = []` with unique `Contact` pushes compiles as `List<Contact>` | debug/test | <0.07s | Pass (<=10s) |
| `ace-core::conformance::plan1174_store_field_projection::bare_store_list_without_inference_info_stays_rejected` | V-01 negative: bare `[]` without inference info fails with `source.age.component-unsupported` (`[]`) | debug/test | <0.07s | Pass (<=10s) |
| `ace-core::conformance::plan1174_store_field_projection::bare_store_list_with_conflicting_element_types_stays_rejected` | V-01 negative: bare `[]` with `Contact` + `Book` pushes fails with `source.age.component-unsupported` | debug/test | <0.07s | Pass (<=10s) |
| `ace-core::conformance::plan1174_store_field_projection::optional_record_store_field_compiles_with_none_some_and_clear` | V-02: `?Article` supports `None` -> `Some(Article)` -> `None` | debug/test | <0.07s | Pass (<=10s) |
| `ace-core::conformance::plan1174_store_field_projection::optional_record_store_field_rejects_wrong_record_type` | V-02 negative: `Some(Other)` into `?Article` fails with `source.type-mismatch` | debug/test | <0.07s | Pass (<=10s) |
| `ace-native::acmod_state_lane::a_store_bare_list_and_optional_record_roundtrip_with_instance_isolation` | V-01/V-02 real PE: dual-root isolation across `[]`/`None` -> `Some(Article{7,"Hello"})` -> `None`, plus `release` | debug/test | <0.30s | Pass (<=10s) |
| `auto-ui-runtime::ui::ace_back_api::plan1174_store_projection_tests::p1174_projects_017_and_018_bare_store_lists_from_unique_back_api` | V-01: 017 `contacts`/`messages` and 018 `books` project from unique `src/back/api.at` contracts | debug/test | 0.085s | Pass (<=10s) |
| `auto-ui-runtime::ui::ace_back_api::plan1174_store_projection_tests::p1174_leaves_unknown_or_conflicting_bare_store_lists_unprojected` | V-01 negative: unknown path and conflicting record endpoints stay bare `[]` | debug/test | 0.085s | Pass (<=10s) |
| `auto-ui-runtime::ace_node_desktop_ac::ac_node_desktop_projects_bare_store_list_and_optional_record_with_two_instances` | V-01/V-02 AutoUI AC bridge: 2-instance `load_app` `engine=ac`, `None` -> `Some(Article)` -> `None`, instance 1 isolated | debug/test | 0.971s | Pass (<=10s) |

## 10. 待澄清事项

T-01 以當前源和最小復現核對歸因、逐頁上游與現有支援邊界。有新共用語義或 ABI 的實證時，先按倉庫流程補足設計與核准依據。
