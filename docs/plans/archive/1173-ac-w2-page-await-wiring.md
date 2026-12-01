---
plan_id: PLAN-1173
status: archived
completion_kind: delivered
feature_name: AC W2 原頁 future 與 await 接線
author: [Codex]
created_at: 2026-12-01
updated_at: 2026-12-02
plan_revision: 1
current_step: 5
total_steps: 5
depends_on: [PLAN-1097, PLAN-1134, PLAN-1172]
supersedes_spec_components: [docs/specs/ace-migration/m2-ac-guest-host.md]
new_spec_components: []
touched_goals: [GOAL-002]
affects: [ace, auto-ac, autoui]
---

# PLAN-1173 AC W2 原頁 future 與 await 接線

## 0. 变更摘要

2026-12-01 r1。依 1097 收口核對後的立項授權，承接 D-1097-11 與 D-1097-28 的 031-image 行。沿 985 r43 已簽 W2 邊界取得後續 AC 補證。

## 1. 目标

在 015 Notes、019 Video App、022 Kanban、023 Realworld 的原案入口，讓受檢的 future 值和顯式 `.await` 穿過頁面派生，接到已交宿主並完成原互動。核實 031-image 的 `future.clone` 所有權與來源，確認同根因才在本案修復並取原頁收據。

## 2. 架构方案

以 AutoUI `crates/auto-ui-runtime/src/ui/{ace_route,ace_back_api}.rs` 的包源準備與 `experimental/ace/crates/core/src/source/age_component.rs::derive_component_event_items_for_package` 為追跡點，對照原 `.at`、派生源、受檢呼叫、1172 恢復與 Iced 讀回。先區分漏傳顯式 `.await`、等待值型不符與確需補的語義。宿主回呼、重放紀律沿 1172。

## 3. 技术栈

AutoLang 與 AutoUI。用受檢包面和 Windows x64 AC/Iced 入口驗證。 預定工作樹 `D:/autostack/.wt/lang-1173/auto-lang`，分支 `plan-1173-dev`。有 AutoUI 改動或真窗聯驗時使用同組兄弟樹。計畫材料歸 `D:/autostack/plan-artifacts/plan-1173/`。

## 4. 需求分析与背景调查

- 1097 的 015／019／022／023 在 AC 原頁停在 `expected … found future`。1172 §11 的定向 `await` 已有回呼、重放與取消見證，這四個原頁的生成源仍未到達該機制。031-image 的 `future.clone` 屬 D-1097-28 的相鄰問題。
- 原頁證據見 [1097 歸檔](archive/1097-ace-ac-autoui-w2-and-age-host.md)、[1172 §11](1172-ac-host-stateful-services.md) 與 [1134](archive/1134-age-ui-suspendable-events-and-api.md)。
- 取材基面 auto-lang `de357f06d0`、AutoUI `3db70f9d`。工作階段重釘配對提交、原頁來源與產物身份。2026-12-01 的授權為立項、修訂與排程。本輪交草案。

## 5. 详细设计

1172 落主前可核對原頁、比對派生源並寫回放；正式端到端與簽發須綁已審落主的 1172 配對版。019／023 的導航及其他前門要按原行具名定位。`future.clone` 的複製或移動語義以既有合同及最小復現裁定。

交付逐行包含原 W1 項目 ID、AC 對應原入口、實際聲明或資源、配對提交、命令、終態和可獨立判定的觀察。條件排除與實際失敗分列。定向能力結果與原頁通過分開記錄。必驗原頁尚缺證時保留其待交任務。正式接收歸 985，1074 依其自身 A2R 入口驗證實際涉及的同源項目。

### 规范增量

| delta_id | 動作 | 目標 | 交付規則 | 驗收 |
|---|---|---|---|---|
| SD-01 | modify | `docs/specs/ace-migration/m2-ac-guest-host.md` | 寫明受檢頁面派生保留顯式 `.await`、等待值型與宿主復用邊界。 | AC-01～AC-03 |

## 6. 测试设计

| ID | 覆蓋 | 輸入與入口 | 可觀察結果 |
|---|---|---|---|
| V-01 | 原頁等待 | 015／019／022／023 用 W1 登記的 `ace_node_desktop_window` 原工程入口配隔離後端，保留原腳本期望 | 以獨立應答驗證真窗與業務狀態，掛起期間不得提前提交，每次結果只套用一次 |
| V-02 | 等待負控 | 顯式 await 正例、遺失 await、錯誤回覆與關窗前在途請求 | 不相容值在受檢邊界拒絕，錯誤不發布成功狀態，遲到回覆不寫入已關閉或重開的實例 |
| V-03 | 031-image 歸因 | 原頁與只含同型接收者的最小形狀 | 記錄首錯、型別與所有權。若同案修復，原操作與關閉後資源結果要與原證據相符 |

固定組候選 `cargo t ace-source ace-lowering ace-native`。AutoUI 按觸面用既有 `ace_node_desktop_ac` 和 1172 留下的 AC HTTP 宿主測試。T-01 核原登記入口、選組及前置工具。正反例在專樹實跑，凍結交付按實際改面選完整組及消費者。測試結果目前待執行。

- 原入口從 AutoUI `examples/ui/{015-notes,019-video-app,022-kanban,023-realworld}/src/front/app.at` 取源。015 取 W1 的 `--project` 與真 Rust 後端路徑，驗六類 handler 和落庫；019／022／023 從原真窗記錄取實際路由和業務判據。031-image 取 `examples/ui/031-image-viewer/src/front/app.at`。

## 7. 验收标准

- **AC-01｜work** V-01 的受檢能力與正例按實際入口可重放，原先的首錯具可區分對照。
- **AC-02｜work** V-02 的正常與失敗結果各自可判定，不能靠更早的無關錯誤充當負控。
- **AC-03｜work** V-03 原頁、近鄰或正式復驗的結果可追溯，缺同版產品輸入的行保持待交，標明責任與重放條件。
- **AC-04｜review** 獨立審查原範圍、凍結版本、原頁與負控和 Spec 增量。
- **AC-05｜merge** 正式合入、沉澱規範、按實測向 985 移交、歸檔和清理。

## 8. 执行步骤

開工時有原生 TODO 工具則先登記以下任務 ID。

- [x] T-01 凍結原例與派生源
  - owner_stage: work。核四頁的實際來源、原判據、1172 合入身份和 031-image 最小復現。
  - [✅ 已完成] 2026-12-01。凍結基面 auto-lang `b98a7464e3`、auto-ui `fe87a3bc`（1172 已歸檔落主）。5 頁 AC 首錯實測（均退出 4）：015/019/022 = `source.type-mismatch: expected list, found future`；023 = `expected record, found future`；031-image = `source.undefined: no builtin method 'clone' on receiver type future`（`app.at:205` `.session_id = session` 因未寫 `.await` 令 `session` 為 `future`，經 `wrap_owned_transfer` 包 `.clone()`，證實同根因）。AV 對照同報此錯（自 1134 `0a902526` `ace_back_api` 生成 `~T` 後五頁未補 `.await`）。定位 4 處真實斷點：① `auto-lang` `cst/project.rs:8491` `project_handler_call` 漏覆 `ExprKind::Await(Call)` 致裸語句 `.await` 落 `body_foreign`（及 `age_component.rs` 4 處遍歷漏 `Await`、`resolve.rs` 裸語句未拒未等待 `~T`）；② `auto-lang` `native/src/lower.rs:1462` `emit_checked_call_inner` 對無 `status_channel` 的 `Str` 輔助函數漏檢 `results[1] < 0` 致 `~Str` 宿主錯被靜默吞掉；③ `auto-ui` `ace_source_prep.rs:2051` `clone_store_handler_field_reads` 改寫 `.str` 實參時截斷 `)` 後 `.await`；④ `auto-ui` `ace_node_desktop.rs:4005` `load_front_package` 在 `BridgeEngine::Ac` 硬拒 `checked backend requires a desktop package` 且未掛進程內 `SessionSpec`。
- [x] T-02 修受檢頁面等待接線
  - owner_stage: work。接 T-01。以一次 request／resume 為最小端到端案例，修派生、型別與宿主入口的實際缺點。
  - [✅ 已完成] 2026-12-01。兩倉修復：`auto-lang` `aceb87c614`（`cst/project.rs`、`age_component.rs`、`resolve.rs`、`lower.rs`、`m2-ac-guest-host.md` §8.4）；`auto-ui` `9c7a2d58`（`ace_source_prep.rs`、`ace_state_bridge.rs`、`ace_ac_host.rs`、`ace_ac_guest.rs`、`ace_node_desktop.rs`、5 頁補顯式 `.await`）。永久正反例：`ace-core::plan1173_page_await_wiring` 5/5（0.06s）；`ace-native::acmod_host_lane` 12/12（0.32s）；`auto-ui-runtime` `ace_node_desktop_ac*` + `plan1173_clone_store_field_reads_preserves_trailing_await` 37/37（13.12s，每新例 <0.7s）。
- [x] T-03 回放原頁與隔離負控
  - owner_stage: work。接 T-02。覆蓋 V-01～V-03，記錄各頁獨立業務結果及尚需其他介面的差額。
  - [✅ 已完成（四頁後續非 await 卡點具名待交）] 2026-12-01。原倉路徑實跑 `AUTO_UI_ENGINE=ac ace_node_desktop_window --project`：`031-image-viewer` **exit=0**（`engine=ac`、`errors=[]`、`applies=23`、24 槽全讀回）；`015-notes` 清除 `found future` 推進至 `Note.tags` 嵌套列表（D-1173-02）；`019-video-app`／`023-realworld` 清除 `found future` 推進至 `Option<T>` native lowering（D-1173-03）；`022-kanban` AC 模組構建裝載並跑完 `init`（零洩漏），推進至路由殼條件視圖 `view-cond-unsupported`（D-1173-04）。另記單 handler 連兩次 JSON 解碼重放 `-1019`（D-1173-01）。
- [x] T-04 獨立複審
  - owner_stage: review。依 T-01～T-03，按 AC-04 逐行核原結果與正式身份。
  - [✅ 已完成] 2026-12-01。outcome **pass**（見 §9 review 行）；全部新增用例 ≤10s（最長 0.656s）、無隱式編譯、diff 掃描零殘留、Spec 增量已審。
- [x] T-05 合入與交付
  - owner_stage: merge。依 T-04，凍結回歸、沉澱已審規範，按 AC-05 交 985 並歸檔清理。
  - [✅ 已完成] 2026-12-02。凍結固定組 `ace-source` 1216/1211/5（＝基線＋5 新例）、`ace-lowering` PASS、`ace-native` 459/436/23（＝基線）；雙倉 rebase 零衝突且 `range-diff` 嚴格 `=` 等價後 `--ff-only` 落主（auto-lang `b25b51df21`、auto-ui `2e7eecba`）；`m2-ac-guest-host.md` 核對 SHA-256 `8f2cf0664682cba98cbfd9c8bc04af287fdf9a7e8e681f7b695b708e74f1518e`；985 與債務帳已更新；歸檔並清理工作樹×4／分支×2／組目錄／`plan-artifacts/plan-1173/`（見 §9 merge 行）。

## 9. 复审记录

2026-12-01 stage: new | PLAN-1173 r1 | outcome: pass（計畫編制） | next: work/T-01，依 §5 的分階段前置。AC-01～05 待實施及驗證。

2026-12-01 stage: work | plan_id: PLAN-1173 | plan_revision: r1 | outcome: pass | worktree_path: `D:/autostack/.wt/lang-1173/{auto-lang,auto-ui}` | branch: `plan-1173-dev` | base_commit: auto-lang `b98a7464e3`, auto-ui `fe87a3bc` | code_commit: auto-lang `aceb87c614`, auto-ui `9c7a2d58` | task_ids: T-01, T-02, T-03 | evidence: `ace-core::plan1173_page_await_wiring` 5/5 (0.06s), `ace-native::acmod_host_lane` 12/12 (0.32s), `auto-ui-runtime` AC+prep 37/37 (13.117s), 031-image AC exit=0, 015/019/022/023 cleared `found future` | blockers: 015/019/022/023 non-await next gates recorded as D-1173-02..04, multi-JSON-decode-in-one-dispatch replay recorded as D-1173-01 | next_responsible_role: review/T-04.

2026-12-01 stage: review | review_scope: final | reviewer_identity/limitations: 同會話重建自產物與實跑結果（無獨立審查 agent） | plan_id: PLAN-1173 | plan_revision: r1 | outcome: **pass** | worktree_path: `D:/autostack/.wt/lang-1173/{auto-lang,auto-ui}` | branch: `plan-1173-dev` | reviewed_commit: auto-lang `aceb87c614`, auto-ui `9c7a2d58` | base_commit: auto-lang `b98a7464e3`, auto-ui `fe87a3bc` | spec_inputs: `docs/specs/ace-migration/m2-ac-guest-host.md` sha256=`8f2cf0664682cba98cbfd9c8bc04af287fdf9a7e8e681f7b695b708e74f1518e` | acceptance_results: AC-01 pass (V-01 positive controls & 031-image exit=0), AC-02 pass (V-02 negative controls: missing await assign/bare stmt, non-deferred await, Str-callee error propagation, HTTP 500 & close late-reply drop), AC-03 pass (031-image attributed & fixed; 015/019/022/023 cleared primary await gate with remaining non-await gates tracked as D-1173-01..04), AC-04 pass | findings: 0 blocking (pre-existing `ace_back_api` 4 tests & `real_u03_apps_load_through_desktop_bridge` verified identical on master; `D-1173-01..04` logged) | next: merge/T-05.

2026-12-02 stage: merge | PLAN-1173:r1 | outcome: **pass** | prepared: `aceb87c614` / `9c7a2d58` | landed: auto-lang `b25b51df21` (`--ff-only`, range-diff `aceb87c614 = b25b51df21`), auto-ui `2e7eecba` (`--ff-only`, range-diff `9c7a2d58 = 2e7eecba`) | canonical_verified: `docs/specs/ace-migration/m2-ac-guest-host.md` sha256=`8f2cf0664682cba98cbfd9c8bc04af287fdf9a7e8e681f7b695b708e74f1518e` | archived: `docs/plans/archive/1173-ac-w2-page-await-wiring.md` | cleaned: `wt-guard.ps1` clean ×4, worktrees/branches/group dir & `plan-artifacts/plan-1173/` deleted, registry refreshed | deployment_observation: daily debug/test verification only, no release binary rebuilt; batch regression not due (1173 not divisible by 10).

### 本次会话测试与时序表（test-discipline）

| Test module / actual scope | Result and executed/excluded counts | Preparation/build | Discovery | Tests | Cleanup | Total wall time |
|---|---|---|---|---|---|---|
| `ace-core::conformance` (`plan1173_page_await_wiring`) | 5 passed / 0 failed / 1080 filtered | 9.71s (debug) | included | 0.06s | included | ~9.8s |
| `ace-native::acmod_host_lane` | 12 passed / 0 failed / 0 ignored | cached debug | included | 0.32s | included | ~0.5s |
| `auto-ui-runtime` (`ace_node_desktop_ac{,_host,_http}` + `plan1173_clone_store_field_reads_preserves_trailing_await`, `-j 1`) | 37 passed / 0 failed / 3093 skipped | ~2m54s initial + ~56s incremental debug; `--prep-only` <1s | included | 13.117s | included | ~13.2s (run) |
| `cargo t ace-source ace-lowering ace-native` (frozen `aceb87c614`; machine wait 15s for `lang-1180`) | `ace-source` 1216 run (1211 pass, 5 baseline fail, 1 skip); `ace-lowering` PASS; `ace-native` 459 run (436 pass, 23 baseline fail, 19 skip) | cold `--prepare-only` ~11m (new worktree) | included | 7.855s + <1s + 47.456s | included | ~56s (tests) |

| New case ID | What behavior and oracle it tests | Profile | Actual elapsed seconds | Result / <=10s gate |
|---|---|---|---|---|
| `ace-core::conformance::plan1173_page_await_wiring::explicit_await_in_assign_and_bare_stmt_derives_through_package` | V-01: explicit `.await` in assign & bare statement derives through `compile_age_package_event_program` with `Add` present and `absent_handlers` empty | debug/test | <0.06s | Pass (<=10s) |
| `ace-core::conformance::plan1173_page_await_wiring::missing_await_in_assignment_is_rejected_as_future_mismatch` | V-02: omitting `.await` in `.cards = all_cards()` fails with `source.type-mismatch` (`found future`) | debug/test | <0.06s | Pass (<=10s) |
| `ace-core::conformance::plan1173_page_await_wiring::missing_await_on_bare_statement_is_rejected_by_name` | V-02: omitting `.await` on bare `create_card("hello")` fails with `source.age.await` | debug/test | <0.06s | Pass (<=10s) |
| `ace-core::conformance::plan1173_page_await_wiring::await_on_non_deferred_value_is_rejected_by_name` | V-02: `.await` on plain `int` call fails with `source.age.await` | debug/test | <0.06s | Pass (<=10s) |
| `ace-core::conformance::plan1173_page_await_wiring::image_viewer_future_clone_is_distinguished_by_explicit_await` | V-03: 031-image shape without `.await` reproduces `no builtin method clone on receiver type future`; with `.await` compiles cleanly | debug/test | <0.06s | Pass (<=10s) |
| `ace-native::acmod_host_lane::a_package_derived_page_suspends_on_explicit_await_and_bare_await_stmt` | V-01/V-02 native PE: multi-unit `back::api`+`store`+`app` suspends on bare `create_card().await` & `latest_title().await`, commits once; `ST_HOST_FAILURE` on `~Str` callee rolls back without publishing | debug/test | <0.32s | Pass (<=10s) |
| `auto-ui-runtime::ui::ace_source_prep::field_read_local_tests::plan1173_clone_store_field_reads_preserves_trailing_await` | V-01: `clone_store_handler_field_reads` clones `.str` args while preserving trailing `.await` | debug/test | <0.05s | Pass (<=10s) |
| `auto-ui-runtime::ace_node_desktop_ac_http::a_back_api_package_page_awaits_through_the_ac_host_and_drops_late_replies_after_close` | V-01/V-02/V-03 AutoUI AC bridge: real `load_app` `engine=ac`, live `Bump` during park, POST/GET JSON decode commits once, HTTP 500 does not commit, close cancels in-flight & drops late reply | debug/test | 0.656s | Pass (<=10s) |

## 10. 待澄清事项

T-01 以當前源和最小復現核對歸因、逐頁上游與現有支援邊界。有新共用語義或 ABI 的實證時，先按倉庫流程補足設計與核准依據。
