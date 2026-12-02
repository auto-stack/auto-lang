---
plan_id: PLAN-1176
status: archived
completion_kind: delivered
feature_name: AC W2 視圖內事件綁定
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

# PLAN-1176 AC W2 視圖內事件綁定

## 0. 变更摘要

2026-12-01 r1。依 1097 收口核對後的立項授權，承接 D-1097-28 的 003／005。沿 985 r43 已簽 W2 邊界取得後續 AC 補證。

## 1. 目标

讓 003／005 中的有效視圖內事件經受檢包派生、穩定的事件目標綁定與 AC 機器派發成立，保原頁狀態與錯誤行為。

## 2. 架构方案

沿 `source/age_component.rs::derive_component_event_items_for_package`、`source/resolve.rs` 與 AutoUI `ace_node_desktop/package_view.rs` 的實際事件路徑取證。以原案同源事件、捕獲、目標與 payload 為基礎，復用既有受檢入口和原生載荷合同。

## 3. 技术栈

AutoLang 與 AutoUI 的 AGE 包面和 Windows AC/Iced。 預定工作樹 `D:/autostack/.wt/lang-1176/auto-lang`，分支 `plan-1176-dev`。有 AutoUI 改動或真窗聯驗時使用同組兄弟樹。計畫材料歸 `D:/autostack/plan-artifacts/plan-1176/`。

## 4. 需求分析与背景调查

- 003 Converter、005 Login 的 `oninput: () => { … }` 在 AC 入口報 `source.age.widget-view-unsupported`。D-1097-28 已列原頁與拒絕點。
- 取 [1097 轉出記錄](archive/1097-ace-ac-autoui-w2-and-age-host.md) 與 [D-1097-28](KNOWN-DEBT-AND-RISKS.md)。
- 取材基面 auto-lang `de357f06d0`、AutoUI `3db70f9d`。工作階段重釘配對提交、原頁來源與產物身份。2026-12-01 的授權為立項、修訂與排程。本輪交草案。

## 5. 详细设计

可與 Store／Dyn／所有權計畫並行。若原案需新增 1172 的宿主操作或新的載荷合約，按實際呼叫另行確認介面；定向事件正反例可先交。現有 `Str` 載荷拒絕的已簽邊界以實際版本核對。

交付逐行包含原 W1 項目 ID、AC 對應原入口、實際聲明或資源、配對提交、命令、終態和可獨立判定的觀察。條件排除與實際失敗分列。定向能力結果與原頁通過分開記錄。必驗原頁尚缺證時保留其待交任務。正式接收歸 985，1074 依其自身 A2R 入口驗證實際涉及的同源項目。

### 规范增量

| delta_id | 動作 | 目標 | 交付規則 | 驗收 |
|---|---|---|---|---|
| SD-01 | modify | `docs/specs/ace-migration/m2-autoui.md` | 沉澱 AC 視圖內事件的合法作用域、目標、載荷、具名拒絕及復驗入口。 | AC-01～AC-03 |

## 6. 测试设计

| ID | 覆蓋 | 輸入與入口 | 可觀察結果 |
|---|---|---|---|
| V-01 | 視圖事件派發 | 003／005 原 `.at`、原 W1 入口，按原腳本輸入實際欄位 | 記錄 `engine=ac`、機器派發與應變的業務欄位／頁面文本，隔離第二實例 |
| V-02 | 合法鄰例與負控 | 同型具名 handler、內聯欄位捕獲、錯目標或不適用捕獲 | 合法形態保持結果。錯目標或不適用捕獲失敗時無機器副作用，關閉後事件不上帳 |
| V-03 | 原頁恢復 | 原頁壞輸入與重開後合法輸入 | 原預期的錯誤與恢復狀態成立，核原入口與產物版本 |

固定組候選 `cargo t ace-source ace-lowering ace-native`。AutoUI 按觸面用既有 `ace_node_desktop_ac` 與原 003／005 真窗回放。T-01 核原登記入口、選組及前置工具。正反例在專樹實跑，凍結交付按實際改面選完整組及消費者。測試結果目前待執行。

- 原源為 AutoUI `examples/ui/{003-converter,005-login}/src/front/app.at`。003 用 `--source` 重放雙向編輯和非法輸入；005 取原輸入、狀態及視圖的具名預期，並保留各車道已裁定的適用範圍。

## 7. 验收标准

- **AC-01｜work** V-01 的受檢能力與正例按實際入口可重放，原先的首錯具可區分對照。
- **AC-02｜work** V-02 的正常與失敗結果各自可判定，不能靠更早的無關錯誤充當負控。
- **AC-03｜work** V-03 原頁、近鄰或正式復驗的結果可追溯，缺同版產品輸入的行保持待交，標明責任與重放條件。
- **AC-04｜review** 獨立審查原範圍、凍結版本、原頁與負控和 Spec 增量。
- **AC-05｜merge** 正式合入、沉澱規範、按實測向 985 移交、歸檔和清理。

## 8. 执行步骤

開工時有原生 TODO 工具則先登記以下任務 ID。

- [x] T-01 核原頁事件與載荷
  - owner_stage: work。凍結兩頁原 W1 入口、獨立輸入預期與 AC 首錯，確定合法形態。
  - [✅ 已完成] 2026-12-02。凍結基面 auto-lang `62ace81b25`、auto-ui `a77bf137`。AC 實測：003／005 的 `--source` 入口早已 `exit=0`（`age_component.rs` 自 PLAN-131 T-22 起把視圖內聯 lambda 合成 `__age_view_lambda_<index>` handler）；兩頁的 `--project`（包面）入口均報 `source.age.widget-view-unsupported: cannot execute this event binding in a widget view`（003 span 2181–2269，005 span 2873–2929）。定位：包面 `age_package/live_view.rs::event` 只認「消息呼叫」與 `self.<msg>` 兩種綁定，對 `ComponentEntryValue::Lambda` 一律拒；且包綁定從不調用組件面的 lambda 合成。合法形態＝事件位上語句面完整（非 `foreign`）的 lambda，含 `if { … }` 嵌套塊，宿主 widget 可無 `msg`/`on` 塊。
- [x] T-02 接通受檢視圖事件
  - owner_stage: work。接 T-01。保留捕獲、事件辨識和宿主邊界，加入能識別錯綁定的正反例。
  - [✅ 已完成] 2026-12-02（`auto-lang dc0489a7ea`、`auto-ui c7610a33`）。`age_component.rs`：把 lambda 合成抽成冪等的 `synthesize_view_lambda_handlers`（事件派生與包綁定共用，`double` 載荷型別在檢查函數鑄造處放行）；`packages/binding.rs`：在 `bind_widget_packages`／`add_widget_runtime_state` 之前對每個組件調用合成；`live_view.rs::event`：為合成消息發射 `event` 行（`input`/`textarea` 的 `oninput` 另發 `input-text` 行），`foreign` lambda 仍拒。永久用例：`ace-core::plan1176_inline_view_events` 4/4（0.08s）；`auto-ui-runtime::ace_node_desktop_ac::ac_node_desktop_dispatches_inline_view_lambdas_from_the_package_face`（0.444s，包面 `load_app` 後直接派發合成消息並讀回機器狀態），該套件 23/23（9.195s）。近鄰：`ace-av` 的 `plan131_math_round`／`plan980_lambda_if`／`plan980_web_6p_channel_call`／`plan981_age_package_av`／`plan118_join` 55 例中 54 過，1 紅為 master 基線紅 D-1097-19（`p107_chart_empty_model_list_uses_the_handler_record_shape`）。
- [x] T-03 復驗 003／005
  - owner_stage: work。接 T-02。依 V-01～V-03 取原頁機器態與畫面，單獨記載尚需的載荷能力。
  - [✅ 已完成（003 後續卡點具名待交）] 2026-12-02。`AUTO_UI_ENGINE=ac ace_node_desktop_window --project`：**005-login exit=0**（`engine=ac`、`errors=[]`、`applies=6`、4 個按鈕與 6 個 model cell 全部由機器碼讀回）；**003-converter** 越過視圖綁定拒絕（兩個 lambda 已在包面綁定，含無 `msg`/`on` 塊的形態），推進到 `source.module-symbol: unknown function std::age_math.round`；其 `double` 綁定 lambda 的 `f64` 載荷另受 AC 載荷幀合同（僅 `i32` 與借用 `Str`）具名拒，以 `F32` 載荷在橋用例中釘住（`acmod.call.rejected: a F32(100.0) cannot cross as i32`，不提交）。兩道門均先於本計畫，記 D-1176-01。本會話為非互動桌面，`frames_rendered=0`，真窗畫面未取。
- [x] T-04 獨立複審
  - owner_stage: review。依 T-01～T-03，按 AC-04 逐行核原結果與正式身份。
  - [✅ 已完成] 2026-12-02。outcome **pass**。凍結固定組（`dc0489a7ea`，`--run-prepared`，機器確認空閒後啟動）：`ace-source` 1225 跑／1220 過／5 紅／1 skip（9.170s；5 紅＝既有基線：2 條 `source::packages::*`、p1072、2 條 p981 grammar；比 1175 多出的 4 例即本計畫新增 4 例）；`ace-lowering` PASS；`ace-native` 462／459／3（62.353s；2 條既有基線 D-1129-06／D-1142-05，另 1 條 `collections_paged_coff_hit_keeps_required_closure_and_bounds_page_reads` 首跑紅、隔離重放 PASS 5.863s）；`ace-av` 2093／2067／26（215.904s；紅集＝既有環境紅族：c provider ×8、py lane ×7、import fixture ×5、p107/p1100/p1101、sys_d01 ×1、kv_zip ×2；其中 kv_zip ×2 與 sys_d01 ×1 隔離重放皆 PASS 6.808s／7.500s／15.237s）。首次紅與隔離重放分列，不充 PASS。新增 2 例 0.08s／0.444s，均 ≤10s；測試體不觸發編譯；diff 掃描無 `eprintln!`／`dbg!`／`#[ignore]`（僅用例標準 `SKIP:` 提示行）。限制：複審與實作同一會話，判決由產物與實跑重建。
- [x] T-05 合入與交付
  - owner_stage: merge。依 T-04，凍結回歸、沉澱已審規範，按 AC-05 交 985 並歸檔清理。
  - [✅ 已完成] 2026-12-02。雙倉 rebase 後 `range-diff` 嚴格等價並 `--ff-only` 落主：auto-lang `38c6199787`（`dc0489a7ea = 38c6199787`）、auto-ui `9d4f90d2`（`c7610a33 = 9d4f90d2`）。`m2-autoui.md` 增量隨提交落主，SHA-256 `206580b0dd22a3fc793cfd0eb991cb681dc3c18336051bb05fd18c1a50046f7a`。985 §0 與債務帳（D-1176-01）已更新。歸檔；`wt-guard.ps1` ×4 clean 後移除 worktree×4、分支×2、組目錄與 `plan-artifacts/plan-1176/`。

## 9. 复审记录

2026-12-01 stage: new | PLAN-1176 r1 | outcome: pass（計畫編制） | next: work/T-01，依 §5 的分階段前置。AC-01～05 待實施及驗證。

2026-12-02 stage: work | plan_id: PLAN-1176 | plan_revision: r1 | outcome: pass | worktree_path: `D:/autostack/.wt/lang-1176/{auto-lang,auto-ui}` | branch: `plan-1176-dev` | base_commit: auto-lang `62ace81b25`, auto-ui `a77bf137` | code_commit: auto-lang `dc0489a7ea`, auto-ui `c7610a33` | task_ids: T-01, T-02, T-03 | evidence: `ace-core::plan1176_inline_view_events` 4/4 (0.08s), `ace_node_desktop_ac` 23/23 (9.195s; 新例 0.444s), `ace-av` 近鄰 55 例 54 過（1 紅＝D-1097-19）, 005-login `--project` AC exit=0 | blockers: 003-converter `math.round` 未接線與 `float` 載荷幀（D-1176-01，先於本計畫） | next_responsible_role: review/T-04。

2026-12-02 stage: review | review_scope: final | reviewer_identity/limitations: 同會話重建自產物與實跑結果 | plan_id: PLAN-1176 | plan_revision: r1 | outcome: **pass** | reviewed_commit: auto-lang `dc0489a7ea`, auto-ui `c7610a33` | spec_inputs: `docs/specs/ace-migration/m2-autoui.md` sha256=`206580b0dd22a3fc793cfd0eb991cb681dc3c18336051bb05fd18c1a50046f7a` | acceptance_results: AC-01 pass（003／005 形態經包綁定與 AC 事件前門編譯，合成目標確定）；AC-02 pass（具名 handler 行為不變；文法不能表達的 lambda 體仍拒並有通過對照；`float` 載荷在機器碼前具名拒且不提交）；AC-03 pass（005 `--project` AC exit=0 並實際派發；003 越過首錯，餘門記 D-1176-01；真窗畫面未取，本會話 `frames_rendered=0`）；AC-04 本行 | findings: 0 阻斷；4 條首跑紅隔離重放 PASS（見 T-04）| next: merge/T-05。

2026-12-02 stage: merge | PLAN-1176:r1 | outcome: **pass** | landed: auto-lang `38c6199787`, auto-ui `9d4f90d2`（均 `--ff-only`）| canonical_verified: `docs/specs/ace-migration/m2-autoui.md` sha256=`206580b0dd22a3fc793cfd0eb991cb681dc3c18336051bb05fd18c1a50046f7a` | archived: `docs/plans/archive/1176-ac-w2-inline-view-events.md` | cleaned: 見 T-05 | deployment_observation: 僅日常 debug/test 驗證，未重建 release 產物；批量回歸未到期（1176 非 10 的倍數）。

### 本次会话测试与时序表（test-discipline）

| Test module / actual scope | Result and executed/excluded counts | Preparation/build | Discovery | Tests | Cleanup | Total wall time |
|---|---|---|---|---|---|---|
| `ace-core::conformance` (`plan1176_inline_view_events`) | 4 passed / 0 failed / 1090 filtered | 含於 lib 增量 debug 編譯 | included | 0.08s | included | 未單獨計時 |
| `auto-ui-runtime::ace_node_desktop_ac`（全套 23 例，`-j 1`） | 23 passed / 0 failed / 0 skipped | 窗口 example 4m09s + 測試增量 + `--prep-only` | included | 9.195s | included | ~9.2s（run） |
| `ace-av::conformance` 近鄰 5 模組（`plan131_math_round`／`plan980_lambda_if`／`plan980_web_6p_channel_call`／`plan981_age_package_av`／`plan118_join`） | 55 run / 54 passed / 1 failed（D-1097-19 基線） / 1804 skipped | 含於既有 debug 產物 | included | 0.651s | included | ~0.7s（run） |
| `fixed-tests.py ace-source ace-lowering ace-native ace-av --run-prepared`（凍結 `dc0489a7ea`） | 見 T-04 四組數字 | `--debug-tools` 準備（空閒窗口內完成）；資源等待：約 55 分鐘（其他會話持續編譯） | included | 9.170s + <1s + 62.353s + 215.904s | included | ~289s（tests） |
| 隔離重放 4 條首跑紅（`ace-native` 1 條、`ace-av` 3 條） | 4 passed / 0 failed | 無新增編譯 | included | 5.866s + 15.246s | included | ~21s |

| New case ID | What behavior and oracle it tests | Profile | Actual elapsed seconds | Result / <=10s gate |
|---|---|---|---|---|
| `ace-core::conformance::plan1176_inline_view_events::converter_inline_double_oninput_lambdas_compile_through_package_and_ac` | V-01：兩個字段綁定 `oninput` lambda 經包視圖投影與 AC 事件前門編譯，合成 `__age_view_lambda_0/1` 存在 | debug/test | <0.08s | Pass (<=10s) |
| `ace-core::conformance::plan1176_inline_view_events::login_inline_nested_if_oninput_and_named_handler_compile_together` | V-01/V-02：含嵌套 `if` 的 `oninput` lambda 與具名 `Submit` handler 共存並各自綁定 | debug/test | <0.08s | Pass (<=10s) |
| `ace-core::conformance::plan1176_inline_view_events::inline_onclick_lambda_binds_deterministically` | V-02：無載荷 `onclick` lambda 綁定到 `__age_view_lambda_0` | debug/test | <0.08s | Pass (<=10s) |
| `ace-core::conformance::plan1176_inline_view_events::unsupported_inline_view_lambda_body_is_still_refused` | V-02 負控：含 `let` 的 lambda 體被拒，去掉 `let` 後通過（對照） | debug/test | <0.08s | Pass (<=10s) |
| `auto-ui-runtime::ace_node_desktop_ac::ac_node_desktop_dispatches_inline_view_lambdas_from_the_package_face` | V-01～V-03：包面 `load_app` 後派發合成消息，鍵入值寫入綁定字段且嵌套 `if` 體生效；`F32` 載荷具名拒且不提交；無 `msg`/`on` 的 widget 亦裝載，實例 1 隔離 | debug/test | 0.444s | Pass (<=10s) |

## 10. 待澄清事项

T-01 以當前源和最小復現核對歸因、逐頁上游與現有支援邊界。有新共用語義或 ABI 的實證時，先按倉庫流程補足設計與核准依據。
