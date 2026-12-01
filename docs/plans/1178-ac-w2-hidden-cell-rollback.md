---
plan_id: PLAN-1178
status: drafting
feature_name: AC W2 失敗派發的隱藏狀態回滾
author: [Codex]
created_at: 2026-12-01
updated_at: 2026-12-01
plan_revision: 1
current_step: 0
total_steps: 5
depends_on: [PLAN-1097, PLAN-1165]
supersedes_spec_components: [docs/specs/auto-ac/native-instance-state.md]
new_spec_components: []
touched_goals: [GOAL-002]
affects: [ace, auto-ac, autoui]
---

# PLAN-1178 AC W2 失敗派發的隱藏狀態回滾

## 0. 变更摘要

2026-12-01 r1。依 1097 收口核對後的立項授權，承接 D-1097-20。沿 985 r43 已簽 W2 邊界取得後續 AC 補證。

## 1. 目标

按正確的欄位種類保存和復原隱藏 cell。一次失敗派發後，可觀測狀態、待發效果與受檢快照一致，既有 owned 文本和列表的釋放紀律成立。

## 2. 架构方案

確認 `experimental/ace/crates/native/src/{acmod_state,lower}.rs` 的快照／回滾與狀態根欄位，沿現有 `acmod_state_lane` 和 AutoUI `ace_node_desktop_ac` 引出帶隱藏事件隊列的真反例。對照 1172 當前快照寫面，避免兩案同時修改同一復原路徑。

## 3. 技术栈

AutoLang native 狀態根事務。AutoUI 用於驗證實際派發與生命週期。 預定工作樹 `D:/autostack/.wt/lang-1178/auto-lang`，分支 `plan-1178-dev`。有 AutoUI 改動或真窗聯驗時使用同組兄弟樹。計畫材料歸 `D:/autostack/plan-artifacts/plan-1178/`。

## 4. 需求分析与背景调查

- D-1097-20 的失敗派發追蹤出現 `RT-FAIL code=-2`。帶長度哨兵的隱藏 cell 被當成文字克隆。歸檔尚未驗明該次恢復寫入的是快照還是錯值。1172 另有掛起和列表快照修復。
- 取 [狀態根事務規範](../specs/auto-ac/native-instance-state.md#6-调用事务入口级)、[1165](archive/1165-ac-native-instance-state.md)、[985 r43](985-ace-m2-certification.md) 與 [債務帳](KNOWN-DEBT-AND-RISKS.md)。
- 取材基面 auto-lang `de357f06d0`、AutoUI `3db70f9d`。工作階段重釘配對提交、原頁來源與產物身份。2026-12-01 的授權為立項、修訂與排程。本輪交草案。

## 5. 详细设计

本案從現有 AC root 失敗路徑即可驗收。若可重現問題只出現在 1172 新的掛起路徑，則該回歸使用 1172 已審落地版驗證。D-1097-17 的延遲釋放容量依其各自風險和最小探針追蹤。

交付逐行包含原 W1 項目 ID、AC 對應原入口、實際聲明或資源、配對提交、命令、終態和可獨立判定的觀察。條件排除與實際失敗分列。定向能力結果與原頁通過分開記錄。必驗原頁尚缺證時保留其待交任務。正式接收歸 985，1074 依其自身 A2R 入口驗證實際涉及的同源項目。

### 规范增量

| delta_id | 動作 | 目標 | 交付規則 | 驗收 |
|---|---|---|---|---|
| SD-01 | modify | `docs/specs/auto-ac/native-instance-state.md` | 明確隱藏 cell 的快照與回滾種類，以及失敗或取消後的恢復和釋放責任。 | AC-01～AC-03 |

## 6. 测试设计

| ID | 覆蓋 | 輸入與入口 | 可觀察結果 |
|---|---|---|---|
| V-01 | 失敗後恢復原值 | 含 `Str` 載荷和至少一個有長度哨兵的隱藏隊列，更新後觸發可控失敗 | 隱藏 cell、前次提交文字和隊列與快照完全一致，無 `ERR_LEN_NEGATIVE`，沒有該次失敗的宿主發布 |
| V-02 | 隔離與下一次派發 | 同模組雙實例、A 失敗／B 正常，之後 A 重派成功 | B 的狀態不受影響；A 的下一事件可讀寫，舊隊列不重放，釋放可核對 |
| V-03 | 近鄰與舊行為 | 普通文字／List 回滾近鄰、成功派發與已發生的外部效果 | 現有事務行為及其效果邊界成立，沒有重複釋放或抹除既有已提交項 |

固定組候選 `cargo t ace-native ace-lowering`。AutoUI 按觸面用既有 `ace_node_desktop_ac` 的兩實例、撤權或關閉定向回歸。T-01 核原登記入口、選組及前置工具。正反例在專樹實跑，凍結交付按實際改面選完整組及消費者。測試結果目前待執行。

- 最小原生失敗用例先落到既有 `acmod_state_lane`。AutoUI 的真派發沿 `ace_node_desktop_ac` 接配對程式與 prepared provider，斷言狀態快照和遲到結果；成功路徑作相鄰對照。

## 7. 验收标准

- **AC-01｜work** V-01 的受檢能力與正例按實際入口可重放，原先的首錯具可區分對照。
- **AC-02｜work** V-02 的正常與失敗結果各自可判定，不能靠更早的無關錯誤充當負控。
- **AC-03｜work** V-03 原頁、近鄰或正式復驗的結果可追溯，缺同版產品輸入的行保持待交，標明責任與重放條件。
- **AC-04｜review** 獨立審查原範圍、凍結版本、原頁與負控和 Spec 增量。
- **AC-05｜merge** 正式合入、沉澱規範、按實測向 985 移交、歸檔和清理。

## 8. 执行步骤

開工時有原生 TODO 工具則先登記以下任務 ID。

- [ ] T-01 縮小失敗派發與快照反例
  - owner_stage: work。確認回滾前後值、哨兵位置與最早錯點，對照 1172 是否有同一修復。
- [ ] T-02 修正依欄位種類回滾
  - owner_stage: work。接 T-01。先保 V-01 一致性，再核既有文字、列表和宿主發布邊界。
- [ ] T-03 驗雙實例與失敗後可重跑
  - owner_stage: work。接 T-02。完成 V-02/V-03 的實際派發、快照讀回與資源證據。
- [ ] T-04 獨立複審
  - owner_stage: review。依 T-01～T-03，按 AC-04 逐行核原結果與正式身份。
- [ ] T-05 合入與交付
  - owner_stage: merge。依 T-04，凍結回歸、沉澱已審規範，按 AC-05 交 985 並歸檔清理。

## 9. 复审记录

2026-12-01 stage: new | PLAN-1178 r1 | outcome: pass（計畫編制） | next: work/T-01，依 §5 的分階段前置。AC-01～05 待實施及驗證。

## 10. 待澄清事项

T-01 以當前源和最小復現核對歸因、逐頁上游與現有支援邊界。有新共用語義或 ABI 的實證時，先按倉庫流程補足設計與核准依據。
