---
plan_id: PLAN-1176
status: drafting
feature_name: AC W2 視圖內事件綁定
author: [Codex]
created_at: 2026-12-01
updated_at: 2026-12-01
plan_revision: 1
current_step: 0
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

- [ ] T-01 核原頁事件與載荷
  - owner_stage: work。凍結兩頁原 W1 入口、獨立輸入預期與 AC 首錯，確定合法形態。
- [ ] T-02 接通受檢視圖事件
  - owner_stage: work。接 T-01。保留捕獲、事件辨識和宿主邊界，加入能識別錯綁定的正反例。
- [ ] T-03 復驗 003／005
  - owner_stage: work。接 T-02。依 V-01～V-03 取原頁機器態與畫面，單獨記載尚需的載荷能力。
- [ ] T-04 獨立複審
  - owner_stage: review。依 T-01～T-03，按 AC-04 逐行核原結果與正式身份。
- [ ] T-05 合入與交付
  - owner_stage: merge。依 T-04，凍結回歸、沉澱已審規範，按 AC-05 交 985 並歸檔清理。

## 9. 复审记录

2026-12-01 stage: new | PLAN-1176 r1 | outcome: pass（計畫編制） | next: work/T-01，依 §5 的分階段前置。AC-01～05 待實施及驗證。

## 10. 待澄清事项

T-01 以當前源和最小復現核對歸因、逐頁上游與現有支援邊界。有新共用語義或 ABI 的實證時，先按倉庫流程補足設計與核准依據。
