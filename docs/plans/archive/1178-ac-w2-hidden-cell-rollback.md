---
plan_id: PLAN-1178
status: archived
completion_kind: delivered
feature_name: AC W2 失敗派發的隱藏狀態回滾
author: [Codex]
created_at: 2026-12-01
updated_at: 2026-12-02
plan_revision: 1
current_step: 5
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
- 取 [狀態根事務規範](../../specs/auto-ac/native-instance-state.md#6-调用事务入口级)、[1165](1165-ac-native-instance-state.md)、[985 r43](../985-ace-m2-certification.md) 與 [債務帳](../KNOWN-DEBT-AND-RISKS.md)。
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

- [x] T-01 縮小失敗派發與快照反例
  - owner_stage: work。確認回滾前後值、哨兵位置與最早錯點，對照 1172 是否有同一修復。
  - [✅ 已完成] 2026-12-02。基面 auto-lang `ac5b2ef4c3`。最小復現（`acmod_state_lane`，包面車道）：`Set(str)` 先提交文本並向出站隱藏隊列 `__age_p_hidden_outbound` 壓一行；`Go(str)` 改文本、克隆到第二個 cell、再壓隊列，最後越界取列表元素觸發運行期失敗（`-1014`）。**實測缺陷在當前 master 不可復現**：文本、隊列長度與隊列行（`Out`／`committed`，不是 `from-go`）全部回到快照，`RT-FAIL` 0 條，同一根再派發成功。對照 1172：`ac_rt_epoch_rollback` 已改為整表 `memcpy` 恢復 ＋ ledger 保留集清掃，不再逐葉克隆文本；D-1097-20 記的「對長度為負的 cell 再 `ac_rt_own_clone`」路徑已不存在。單源車道（`build_root`）不鑄帶出站發送的 handler，復現須走包面車道。
- [x] T-02 修正依欄位種類回滾
  - owner_stage: work。接 T-01。先保 V-01 一致性，再核既有文本、列表和宿主發布邊界。
  - [✅ 已完成（無需代碼修復）] 2026-12-02（`auto-lang 4f00fb9118`）。回滾本身不區分字段種類（字節恢復），無可修之處。交付改為：① 規範增量 `native-instance-state.md` §6a 寫明隱藏 cell 的快照／回滾規則、owned 葉表只作指針相等保留集、每派發隊列語義、失敗與掛起同律；② 永久回歸兩條（見 T-03）。**變異檢查**：把回滾改成清零 cell 表 → 兩條新用例均紅（判定力成立）；把隱藏 cell 登記進 owned 葉表（債務原意的類型誤用）→ 兩套 27 例全綠、0 條 `RT-FAIL`，印證該機制在現實現下無路徑。教訓：首次變異「去掉快照恢復」看似無效，一半是操作問題——帶列表的模塊鏈的是集合運行時（內嵌一份文本運行時），只重編獨立文本庫變異進不了模塊；改正後確認「去掉恢復」仍不使新用例變紅（文本另有恢復路徑未查清），故判定力以「清零」變異為準，如實記錄。
- [x] T-03 驗雙實例與失敗後可重跑
  - owner_stage: work。接 T-02。完成 V-02/V-03 的實際派發、快照讀回與資源證據。
  - [✅ 已完成] 2026-12-02。`acmod_state_lane::a_failed_dispatch_restores_text_and_hidden_queue_cells_to_the_snapshot`（V-01／V-02：失敗後同一根 `Set` 再成功、隊列為每派發不累積、實例 B 全程不動、兩根 `release` 均 0）與 `acmod_host_lane::a_suspended_attempt_restores_the_hidden_queue_and_text_then_commits_once`（V-03／1172 掛起路徑：掛起時隊列 0 行、文本 `init`，重放後恰一次提交 `Out`／`queued`、`saved=done`）。既有近鄰 `a_record_cell_round_trips_and_rolls_back`、`a_failing_entry_returns_a_status_and_keeps_the_last_commit`、`a_suspended_attempt_rolls_back_lists_storage_and_scalars` 保持綠。套件：`acmod_state_lane` 14/14（0.35s）、`acmod_host_lane` 13/13（1.00s）。順帶修 `acmod_host_lane` 原有的隔離缺陷（進程級全局宿主狀態，普通 `cargo test` 並行互相踩、本次崩過一次 `STATUS_STACK_BUFFER_OVERRUN`）：13 例加串行鎖。
- [x] T-04 獨立複審
  - owner_stage: review。依 T-01～T-03，按 AC-04 逐行核原結果與正式身份。
  - [✅ 已完成] 2026-12-02。outcome **pass**。凍結固定組（`4f00fb9118`，確認機器空閒後 `--run-prepared`）：`ace-native` 466 跑／463 過／3 紅／19 skip（54.806s；2 條既有基線 D-1129-06／D-1142-05，第 3 條 `collections_paged_coff_hit_keeps_required_closure_and_bounds_page_reads` 首跑紅、隔離重放 PASS 4.803s，與 1175／1176 同形）；`ace-lowering` PASS。新增 2 例遠低於 10s；測試體不觸發編譯；diff 無調試殘留（實驗用 `DBG`／scratch 已刪）。限制：複審與實作同一會話。
- [x] T-05 合入與交付
  - owner_stage: merge。依 T-04，凍結回歸、沉澱已審規範，按 AC-05 交 985 並歸檔清理。
  - [✅ 已完成] 2026-12-02。rebase 後 `range-diff` 等價（`4f00fb9118 = c9b84add4d`）並 `--ff-only` 落主 auto-lang `c9b84add4d`。`native-instance-state.md` SHA-256 `c263977ddaace5fefcb6d1b944b2db959552b57823f3dbf6f9a250b0120abb86`。D-1097-20 關閉；985 §0 更新。`wt-guard.ps1` ×4 clean 後移除 worktree×4、分支、組目錄與 `plan-artifacts/plan-1178/`（20 檔、1,070,712 B）。

## 9. 复审记录

2026-12-01 stage: new | PLAN-1178 r1 | outcome: pass（計畫編制） | next: work/T-01，依 §5 的分階段前置。AC-01～05 待實施及驗證。

2026-12-02 stage: work | plan_id: PLAN-1178 | plan_revision: r1 | outcome: pass | worktree_path: `D:/autostack/.wt/lang-1178/auto-lang` | branch: `plan-1178-dev` | base_commit: auto-lang `ac5b2ef4c3` | code_commit: auto-lang `4f00fb9118` | task_ids: T-01, T-02, T-03 | evidence: 兩條永久回歸綠（14/14、13/13，0 條 RT-FAIL）；清零變異兩條均紅；類型變異無可觀察影響 | blockers: 無（缺陷已由 1172 帶走） | next_responsible_role: review/T-04。

2026-12-02 stage: review | review_scope: final | reviewer_identity/limitations: 同會話重建自產物與實跑結果 | plan_id: PLAN-1178 | plan_revision: r1 | outcome: **pass** | reviewed_commit: auto-lang `4f00fb9118` | spec_inputs: `docs/specs/auto-ac/native-instance-state.md` sha256=`c263977ddaace5fefcb6d1b944b2db959552b57823f3dbf6f9a250b0120abb86` | acceptance_results: AC-01 pass（失敗派發後文本與隱藏隊列與快照一致，無 RT-FAIL）；AC-02 pass（雙實例隔離、失敗後重派）；AC-03 pass（掛起路徑與既有回滾近鄰）；AC-04 本行 | findings: 0 阻斷；1 條首跑紅隔離重放 PASS | next: merge/T-05。

2026-12-02 stage: merge | PLAN-1178:r1 | outcome: **pass** | landed: auto-lang `c9b84add4d`（`--ff-only`）| canonical_verified: `docs/specs/auto-ac/native-instance-state.md` sha256=`c263977ddaace5fefcb6d1b944b2db959552b57823f3dbf6f9a250b0120abb86` | archived: `docs/plans/archive/1178-ac-w2-hidden-cell-rollback.md` | cleaned: 見 T-05 | deployment_observation: 僅日常 debug/test 驗證；批量回歸未到期。

### 本次会话测试与时序表（test-discipline）

| Test module / actual scope | Result and executed/excluded counts | Preparation/build | Discovery | Tests | Cleanup | Total wall time |
|---|---|---|---|---|---|---|
| `ace-native::acmod_state_lane`（全套） | 14 passed / 0 failed | 運行時庫各 1.6s／2.8s ＋ 測試增量 51.8s | included | 0.35s | included | ~0.4s（run） |
| `ace-native::acmod_host_lane`（全套） | 13 passed / 0 failed | 無新增編譯 | included | 1.00s | included | ~1.0s（run） |
| 變異檢查（清零回滾 ×2 條；類型變異 ×2 套；另做過去掉恢復、`epoch_begin` 恆失敗兩個校準變異，各重編運行時 1–3s） | 清零：2 條新用例紅；類型：27 例全綠 | 運行時重編合計 <20s | included | <3s | 還原後重編並全套重跑綠 | ~1.5 分鐘 |
| `fixed-tests.py ace-native ace-lowering --run-prepared`（凍結 `4f00fb9118`） | `ace-native` 466 run（463 pass，3 fail，19 skip）；`ace-lowering` PASS | `--debug-tools` 準備；資源等待約 9 分鐘 | included | 54.806s + <1s | included | ~56s（tests） |
| 隔離重放 1 條首跑紅 | 1 passed | 無 | included | 4.804s | included | ~5s |

| New case ID | What behavior and oracle it tests | Profile | Actual elapsed seconds | Result / <=10s gate |
|---|---|---|---|---|
| `ace-native::acmod_state_lane::a_failed_dispatch_restores_text_and_hidden_queue_cells_to_the_snapshot` | V-01／V-02：`str` 載荷 handler 改文本、克隆、壓隱藏隊列後越界失敗；文本／隊列長度／隊列行回到快照，同根再派發成功，實例 B 不動，release 0 | debug/test | <0.35s（套件計） | Pass (<=10s) |
| `ace-native::acmod_host_lane::a_suspended_attempt_restores_the_hidden_queue_and_text_then_commits_once` | V-03：掛起路徑同樣恢復隱藏隊列與文本；重放恰一次提交 | debug/test | <1.00s（套件計） | Pass (<=10s) |

2026-12-02 stage: merge (archive verification) | PLAN-1178:r1 | outcome: pass | `git range-diff` 確認 `4f00fb9118 = c9b84add4d`，交付在 `master` 第一父鏈，原歸檔提交 `be8d00351d`；已審、落地及當前規範的 SHA-256 相同。修正歸檔相對鏈接及債務帳回鏈；Python 路徑／錨點／任務數檢查（6 條鏈接，5/5 任務）及 `git diff --check` 通過。四倉無 1178 工作樹或分支，組目錄與暫存目錄均不存在，保留登記為 `deleted-at-merge`。本次僅修歸檔簿記，沿用凍結測試證據，未重跑 Rust 測試或部署。

2026-12-02 stage: goal | plan_id: PLAN-1178 | plan_revision: r1 | round: 1 | from: merge | to: done | status: archived | outcome: pass | worktree: `D:/autostack/.wt/lang-1178/auto-lang` (removed) | commit: `c9b84add4d` | next: done

## 10. 待澄清事项

T-01 以當前源和最小復現核對歸因、逐頁上游與現有支援邊界。有新共用語義或 ABI 的實證時，先按倉庫流程補足設計與核准依據。
