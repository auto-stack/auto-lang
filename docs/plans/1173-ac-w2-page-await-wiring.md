---
plan_id: PLAN-1173
status: drafting
feature_name: AC W2 原頁 future 與 await 接線
author: [Codex]
created_at: 2026-12-01
updated_at: 2026-12-01
plan_revision: 1
current_step: 0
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

- [ ] T-01 凍結原例與派生源
  - owner_stage: work。核四頁的實際來源、原判據、1172 合入身份和 031-image 最小復現。
- [ ] T-02 修受檢頁面等待接線
  - owner_stage: work。接 T-01。以一次 request／resume 為最小端到端案例，修派生、型別與宿主入口的實際缺點。
- [ ] T-03 回放原頁與隔離負控
  - owner_stage: work。接 T-02。覆蓋 V-01～V-03，記錄各頁獨立業務結果及尚需其他介面的差額。
- [ ] T-04 獨立複審
  - owner_stage: review。依 T-01～T-03，按 AC-04 逐行核原結果與正式身份。
- [ ] T-05 合入與交付
  - owner_stage: merge。依 T-04，凍結回歸、沉澱已審規範，按 AC-05 交 985 並歸檔清理。

## 9. 复审记录

2026-12-01 stage: new | PLAN-1173 r1 | outcome: pass（計畫編制） | next: work/T-01，依 §5 的分階段前置。AC-01～05 待實施及驗證。

## 10. 待澄清事项

T-01 以當前源和最小復現核對歸因、逐頁上游與現有支援邊界。有新共用語義或 ABI 的實證時，先按倉庫流程補足設計與核准依據。
