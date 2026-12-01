---
plan_id: PLAN-1177
status: drafting
feature_name: AC W2 受檢元素視圖與所有權
author: [Codex]
created_at: 2026-12-01
updated_at: 2026-12-01
plan_revision: 1
current_step: 0
total_steps: 5
depends_on: [PLAN-1097, PLAN-1166, PLAN-1167]
supersedes_spec_components: [docs/specs/ace-migration/m2-dynamic.md]
new_spec_components: []
touched_goals: [GOAL-002]
affects: [ace, auto-ac, autoui]
---

# PLAN-1177 AC W2 受檢元素視圖與所有權

## 0. 变更摘要

2026-12-01 r1。依 1097 收口核對後的立項授權，承接 D-1097-28 的 026／029。沿 985 r43 已簽 W2 邊界取得後續 AC 補證。

## 1. 目标

讓 026／029 的原頁合法元素讀取、欄位投影和需要 owned 的消費能經 AC 受檢執行。保留真正借用外逃與 move 後使用的具名拒絕。

## 2. 架构方案

沿 AutoLang `source/{age_component,age_package,resolve}.rs`、`av-core/src/mir_verify/` 及 `native/src/lower.rs` 核借用來源、聚合元素存放與 native `Cell` 邊界。先查原例能否用既有投影／顯式 owned 政策在正確位置承接。

## 3. 技术栈

AutoLang 共用視圖／所有權檢查與 AC lowering，AutoUI 用於原頁驗收。 預定工作樹 `D:/autostack/.wt/lang-1177/auto-lang`，分支 `plan-1177-dev`。有 AutoUI 改動或真窗聯驗時使用同組兄弟樹。計畫材料歸 `D:/autostack/plan-artifacts/plan-1177/`。

## 4. 需求分析与背景调查

- 026 首錯包含 `source.view-escape` 與 `source.move-required`。029 有三處 `source.move-required`。兩者列在 D-1097-28，與 003／005 的事件綁定是可分別驗收的路徑。
- 既有真實 W1 窗口線見 [1153](archive/1153-age-w1-source-parsing-and-binding.md)、[1156](archive/1156-age-029-checked-gallery-dual-lane.md)、[1159](archive/1159-w1-av-final-regressions-and-receipts.md)；AC 缺口見 [債務帳](KNOWN-DEBT-AND-RISKS.md)。
- 取材基面 auto-lang `de357f06d0`、AutoUI `3db70f9d`。工作階段重釘配對提交、原頁來源與產物身份。2026-12-01 的授權為立項、修訂與排程。本輪交草案。

## 5. 详细设计

1166／1167 已交。原頁操作可依原批准的檔案、SQLite、照片服務和權限來源驗收。若原合法語法須改共用規範才可表達，先提交最小復現與相鄰拒絕。031-image future 語義由 1173 的歸因任務承接。

交付逐行包含原 W1 項目 ID、AC 對應原入口、實際聲明或資源、配對提交、命令、終態和可獨立判定的觀察。條件排除與實際失敗分列。定向能力結果與原頁通過分開記錄。必驗原頁尚缺證時保留其待交任務。正式接收歸 985，1074 依其自身 A2R 入口驗證實際涉及的同源項目。

### 规范增量

| delta_id | 動作 | 目標 | 交付規則 | 驗收 |
|---|---|---|---|---|
| SD-01 | modify | `docs/specs/ace-migration/m2-dynamic.md` | 沉澱受檢元素視圖可消費形狀、owned 取得與外逃拒絕，核 AV 與 AC 各自適用規則。 | AC-01～AC-03 |

## 6. 测试设计

| ID | 覆蓋 | 輸入與入口 | 可觀察結果 |
|---|---|---|---|
| V-01 | 正確的欄位與 owned 複製 | 026／029 原形萃取的受檢列表元素與合法欄位讀 | 讀回欄位和獨立副本，保留元素順序與原值；正例觸達實際 AC lowering |
| V-02 | 所有權負控 | 借用整個元素出作用域、原樣存入 owned 槽、move 後再次讀取 | 驗具名錯誤及作用位置，不把真外逃轉成靜默 clone；失敗既無部分寫入也無資源洩漏 |
| V-03 | 原頁行為 | 026 原 SQLite 交易入口、029 原隔離相冊工程和對應圖根 | 沿 W1 判據核提交／回滾、搜尋／壞圖恢復及窗口終態，對照同源 AV |

固定組候選 `cargo t ace-source ace-lowering ace-native ace-av`。AutoUI 按觸面用既有 `ace_node_desktop_ac` 和原頁定向用例。T-01 核原登記入口、選組及前置工具。正反例在專樹實跑，凍結交付按實際改面選完整組及消費者。測試結果目前待執行。

- 原源為 AutoUI `examples/ui/{026-database,029-photo-gallery}/src/front/app.at`。026 用 `--project --sqlite-db` 核 16 行提交、15 行回滾的各自獨立連線結果；029 從 `AUTO_PHOTO_ROOT` 隔離圖根驗可見項目、搜尋、壞圖恢復及關閉。

## 7. 验收标准

- **AC-01｜work** V-01 的受檢能力與正例按實際入口可重放，原先的首錯具可區分對照。
- **AC-02｜work** V-02 的正常與失敗結果各自可判定，不能靠更早的無關錯誤充當負控。
- **AC-03｜work** V-03 原頁、近鄰或正式復驗的結果可追溯，缺同版產品輸入的行保持待交，標明責任與重放條件。
- **AC-04｜review** 獨立審查原範圍、凍結版本、原頁與負控和 Spec 增量。
- **AC-05｜merge** 正式合入、沉澱規範、按實測向 985 移交、歸檔和清理。

## 8. 执行步骤

開工時有原生 TODO 工具則先登記以下任務 ID。

- [ ] T-01 定位借用與 owned 邊界
  - owner_stage: work。凍結兩頁及近鄰控制，用同一原例標出借用源、投影與消費槽。
- [ ] T-02 修合法投影與 owned 消費
  - owner_stage: work。接 T-01。用 V-01/V-02 對齊驗證器與實際 native 路徑。
- [ ] T-03 驗原業務與 AV 近鄰
  - owner_stage: work。接 T-02。跑 V-03，按原行記錄原頁復驗及共享語義回歸。
- [ ] T-04 獨立複審
  - owner_stage: review。依 T-01～T-03，按 AC-04 逐行核原結果與正式身份。
- [ ] T-05 合入與交付
  - owner_stage: merge。依 T-04，凍結回歸、沉澱已審規範，按 AC-05 交 985 並歸檔清理。

## 9. 复审记录

2026-12-01 stage: new | PLAN-1177 r1 | outcome: pass（計畫編制） | next: work/T-01，依 §5 的分階段前置。AC-01～05 待實施及驗證。

## 10. 待澄清事项

T-01 以當前源和最小復現核對歸因、逐頁上游與現有支援邊界。有新共用語義或 ABI 的實證時，先按倉庫流程補足設計與核准依據。
