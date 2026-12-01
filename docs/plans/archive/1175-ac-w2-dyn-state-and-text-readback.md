---
plan_id: PLAN-1175
status: archived
completion_kind: delivered
feature_name: AC W2 Dyn 列表狀態與文本讀回
author: [Codex]
created_at: 2026-12-01
updated_at: 2026-12-02
plan_revision: 1
current_step: 5
total_steps: 5
depends_on: [PLAN-1097, PLAN-1165, PLAN-1167]
supersedes_spec_components: [docs/specs/auto-ac/native-instance-state.md]
new_spec_components: []
touched_goals: [GOAL-002]
affects: [ace, auto-ac, autoui]
---

# PLAN-1175 AC W2 Dyn 列表狀態與文本讀回

## 0. 变更摘要

2026-12-01 r1。依 1097 收口核對後的立項授權，承接 D-1097-24／25。沿 985 r43 已簽 W2 邊界取得後續 AC 補證。

## 1. 目标

為 028 的 Dyn 元素列表建立可受檢、可讀回的狀態表示，讓 031-paint 的文本葉按實際 Dyn 葉型讀值。以同一能力案驗兩處證據和原頁。

## 2. 架构方案

追蹤 `native/src/{acmod_state,lower}.rs` 的狀態欄位、元素描述符與 `TextDisplay`，沿集合 Cell 及 AutoUI 的 `ace_node_desktop.rs` 宿主讀回。先實測現有四字描述符能否表示合法形狀。涉及新 ABI／回執格式時，T-01 先提出並評審相容方案，再實施變更。

## 3. 技术栈

AutoLang 與 AutoUI。依 Design 66 已交的 List cell 與宿主讀回路徑，實施前確認所需表示。 預定工作樹 `D:/autostack/.wt/lang-1175/auto-lang`，分支 `plan-1175-dev`。有 AutoUI 改動或真窗聯驗時使用同組兄弟樹。計畫材料歸 `D:/autostack/plan-artifacts/plan-1175/`。

## 4. 需求分析与背景调查

- 028 卡在 `state cell ranked has dyn elements`，031-paint 卡在 `native text display requires an integer input`。1097 已交 JSON 原語與列表元素 Cell 橋。D-1097-24／25 分別形成載體與讀取證據。
- 取 [原生狀態規範 §§3a、6、8](../specs/auto-ac/native-instance-state.md)、[動態值規範](../specs/ace-migration/m2-dynamic.md)、[1167](archive/1167-ac-list-state-carrier.md) 與 [債務帳](KNOWN-DEBT-AND-RISKS.md)。
- 取材基面 auto-lang `de357f06d0`、AutoUI `3db70f9d`。工作階段重釘配對提交、原頁來源與產物身份。2026-12-01 的授權為立項、修訂與排程。本輪交草案。

## 5. 详细设计

1165／1167 已交。原頁若再碰 D-1097-17 容量或 D-1097-20 回滾，分開綁責任與收據。D-1097-26 的遞迴記錄依 Design 69 有自己的排除與後續規劃。

交付逐行包含原 W1 項目 ID、AC 對應原入口、實際聲明或資源、配對提交、命令、終態和可獨立判定的觀察。條件排除與實際失敗分列。定向能力結果與原頁通過分開記錄。必驗原頁尚缺證時保留其待交任務。正式接收歸 985，1074 依其自身 A2R 入口驗證實際涉及的同源項目。

### 规范增量

| delta_id | 動作 | 目標 | 交付規則 | 驗收 |
|---|---|---|---|---|
| SD-01 | modify | `docs/specs/auto-ac/native-instance-state.md` | 描述允許的 Dyn 元素、讀回型別、文本表示、壽命與舊回執相容規則。 | AC-01～AC-03 |

## 6. 测试设计

| ID | 覆蓋 | 輸入與入口 | 可觀察結果 |
|---|---|---|---|
| V-01 | Dyn 狀態根 | 028 對應同源資料與兩實例；空列表、文字／數值葉、合法記錄混合測例 | 列表長度、各元素型與值可讀回；改一實例另一實例不動；不支援或錯描述符受控拒絕 |
| V-02 | Dyn 文本葉 | 031-paint 原文本葉與合法標量近鄰，分別讀 Dyn 實值與錯型 | 原樣文本按已定顯示規則輸出，不使用同一個整數預設值掩蓋葉型；錯誤回到正確邊界 |
| V-03 | 資源與原頁 | 028／031-paint 原登記入口，覆蓋列表替換、失敗後讀舊值與關窗 | 恢復原業務預期並驗資源釋放；不把尚未跑到的其他能力當作通過 |

固定組候選 `cargo t ace-native ace-lowering ace-source ace-av`。AutoUI 按觸面用既有 `ace_node_desktop_ac` 與列表 Cell／模組回執定向測試。T-01 核原登記入口、選組及前置工具。正反例在專樹實跑，凍結交付按實際改面選完整組及消費者。測試結果目前待執行。

- 原入口從 AutoUI `examples/ui/{028-launcher,031-paint}/src/front/app.at` 取源。028 按 `--source` 的原操作驗查詢、方向鍵和確認；031-paint 取原真窗畫布操作及其文本與錯誤判據。

## 7. 验收标准

- **AC-01｜work** V-01 的受檢能力與正例按實際入口可重放，原先的首錯具可區分對照。
- **AC-02｜work** V-02 的正常與失敗結果各自可判定，不能靠更早的無關錯誤充當負控。
- **AC-03｜work** V-03 原頁、近鄰或正式復驗的結果可追溯，缺同版產品輸入的行保持待交，標明責任與重放條件。
- **AC-04｜review** 獨立審查原範圍、凍結版本、原頁與負控和 Spec 增量。
- **AC-05｜merge** 正式合入、沉澱規範、按實測向 985 移交、歸檔和清理。

## 8. 执行步骤

開工時有原生 TODO 工具則先登記以下任務 ID。

- [x] T-01 確定值表示與相容邊界
  - owner_stage: work。以 028／031 原形做受限對照，定案哪些元素可由既有格式承載。
  - [✅ 已完成] 2026-12-02。對照 AV `av-core/src/av.rs:8800` 與既有 `ac.state/1` 回執格式定案：`ListElemKind::Dyn | Object` 沿用既有 `"elements": {"kind": "dyn"}` 與短緩衝 `-len` 探測協議，在 `acmod.list.<n>.elem.v1` 以 `mn_json_stringify_cell` 輸出 UTF-8 JSON，宿主反序列化為真實 `AceStateValue` 葉型（零破壞舊回執）；`Dyn` 文本葉走 `mn_json_display` 輸出無引號原樣葉型，對 `Null`/`List`/`Object`/`Record` 或壞描述符以 reason 34（`-1034`）受控拒絕。
- [x] T-02 實施 Dyn 元素與文本讀回
  - owner_stage: work。接 T-01。接到 V-01/V-02，保持宿主驗收現行類型與資源限制。
  - [✅ 已完成] 2026-12-02。`auto-lang` `6582595041`：`collections-runtime/src/json.rs` 新增 `mn_json_stringify_cell` 與 `mn_json_display`；`native/src/lower.rs` 為 `MirInstr::TextDisplay` 新增 `MirType::Dyn` 臂（reason 34）；`native/src/acmod_state.rs` 為 `ListElemKind::Dyn | Object` 接入 JSON 序列化讀回並釋放暫存；`core/src/source/age_component.rs` 為動態來源賦值的裸 `List` 保持 `List<Dyn>` 狀態槽。`auto-ui` `a77bf137`：`ace_ac_guest.rs` 准入 `"dyn"`/`"object"` 並解碼為真實 `AceStateValue`。永久用例：`acmod_state_lane` 13/13（0.34s）；`ace_node_desktop_ac` 3/3（1.572s，新雙實例例 0.491s）。
- [x] T-03 復驗原頁、覆蓋替換與回滾
  - owner_stage: work。接 T-02。執行 V-03，區分可讀載體、原頁完成與額外容量缺口。
  - [✅ 已完成（031-paint 過門；028 後續非 dyn 卡點具名待交）] 2026-12-02。`AUTO_UI_ENGINE=ac ace_node_desktop_window --source`：**031-paint exit=0**（`engine=ac`、`errors=[]`、`applies=13`、27 槽讀回，D-1097-25 關閉）；**028-launcher** 越過 `dyn` 列表元素拒門，推進至 `PaletteItemsRow.keywords (List<Str>)` 嵌套列表（D-1175-01 保留待交）。列表替換與 `-1034` 失敗回滾於真 PE 與 AutoUI 雙實例橋實證通過。
- [x] T-04 獨立複審
  - owner_stage: review。依 T-01～T-03，按 AC-04 逐行核原結果與正式身份。
  - [✅ 已完成] 2026-12-02。outcome **pass**；新增 2 例均 ≤10s（0.34s / 0.491s）、無隱式編譯、Spec 增量已審；並行跑中 1 條 `collections_paged_coff_hit_keeps_required_closure_and_bounds_page_reads` 隔離重放 PASS（環境波動具名留檔）。
- [x] T-05 合入與交付
  - owner_stage: merge。依 T-04，凍結回歸、沉澱已審規範，按 AC-05 交 985 並歸檔清理。
  - [✅ 已完成] 2026-12-02。凍結固定組（`--debug-tools`）：`ace-source` 1221/1216/5（＝基線）、`ace-lowering` PASS、`ace-native` 462/459/3（2 既有基線＋1 並行瞬紅隔離重放 PASS）；雙倉 rebase 與 `--ff-only` 落主（auto-lang `740ef62e2e`、auto-ui `a77bf137`）；`native-instance-state.md` SHA-256 `695e3e237090beadbed37fcaf4dd50ea4df381dbb18efd4e32c50daab34bab28`；985 與債務帳已更新；歸檔並清理工作樹×4／分支×2／組目錄／`plan-artifacts/plan-1175/`。

## 9. 复审记录

2026-12-01 stage: new | PLAN-1175 r1 | outcome: pass（計畫編制） | next: work/T-01，依 §5 的分階段前置。AC-01～05 待實施及驗證。

2026-12-02 stage: work | plan_id: PLAN-1175 | plan_revision: r1 | outcome: pass | worktree_path: `D:/autostack/.wt/lang-1175/{auto-lang,auto-ui}` | branch: `plan-1175-dev` | base_commit: auto-lang `061dd8795c`, auto-ui `4977f40e` | code_commit: auto-lang `6582595041`, auto-ui `a77bf137` | task_ids: T-01, T-02, T-03 | evidence: `acmod_state_lane` 13/13 (0.34s), `ace_node_desktop_ac` 3/3 (1.572s), 031-paint AC `--source` exit=0 (`engine=ac`, `errors=[]`, 27 cells), 028 cleared `dyn` element gate | blockers: 028 nested `List<Str>` field `PaletteItemsRow.keywords` (D-1175-01) | next_responsible_role: review/T-04.

2026-12-02 stage: review | review_scope: final | reviewer_identity/limitations: 同會話重建自產物與實跑結果 | plan_id: PLAN-1175 | plan_revision: r1 | outcome: **pass** | reviewed_commit: auto-lang `6582595041`, auto-ui `a77bf137` | spec_inputs: `docs/specs/auto-ac/native-instance-state.md` sha256=`695e3e237090beadbed37fcaf4dd50ea4df381dbb18efd4e32c50daab34bab28` | acceptance_results: AC-01..04 pass (V-01 mixed Dyn leaves + 2-instance isolation + bad descriptor refusal, V-02 raw Dyn TextDisplay + `-1034` non-displayable refusal + rollback, V-03 031-paint exit=0 & 028 remaining nested-list gate logged as D-1175-01) | findings: 0 blocking (note: `collections_paged_coff_hit_keeps_required_closure_and_bounds_page_reads` failed once under 462-test parallel load and passed on isolated replay) | next: merge/T-05.

2026-12-02 stage: merge | PLAN-1175:r1 | outcome: **pass** | landed: auto-lang `740ef62e2e` (`--ff-only`, range-diff `6582595041 = 740ef62e2e`), auto-ui `a77bf137` (`--ff-only`) | canonical_verified: `docs/specs/auto-ac/native-instance-state.md` sha256=`695e3e237090beadbed37fcaf4dd50ea4df381dbb18efd4e32c50daab34bab28` | archived: `docs/plans/archive/1175-ac-w2-dyn-state-and-text-readback.md` | cleaned: `wt-guard.ps1` clean ×4, worktrees/branches/group dir & `plan-artifacts/plan-1175/` deleted, registry refreshed | deployment_observation: daily debug/test verification only; batch regression not due (1175 not divisible by 10).

### 本次会话测试与时序表（test-discipline）

| Test module / actual scope | Result and executed/excluded counts | Preparation/build | Discovery | Tests | Cleanup | Total wall time |
|---|---|---|---|---|---|---|
| `ace-core::conformance` (`plan1174_store_field_projection` regression) | 5 passed / 0 failed / 1085 filtered | 43.33s (debug) | included | 0.06s | included | ~43.4s |
| `ace-native::acmod_state_lane` | 13 passed / 0 failed / 0 ignored | 2.87s (`collections-runtime`) + 4.63s (`text-runtime`) + 34.30s debug | included | 0.34s | included | ~42s |
| `auto-ui-runtime::ace_node_desktop_ac` (filtered 3 cases) | 3 passed / 0 failed / 19 skipped | ~4m28s + 20.49s debug + `--prep-only` | included | 1.572s | included | ~1.6s (run) |
| `fixed-tests.py ace-source ace-lowering ace-native --run-prepared` (frozen `6582595041`; machine waits ~258s total) | `ace-source` 1221 run (1216 pass, 5 baseline fail, 1 skip); `ace-lowering` PASS; `ace-native` 462 run (459 pass, 2 baseline fail + 1 parallel env fail `collections_paged_coff_hit...` isolated replay PASS, 19 skip) | ~45s (`--debug-tools`) | included | 15.546s + <1s + 128.941s | included | ~145s (tests) |

| New case ID | What behavior and oracle it tests | Profile | Actual elapsed seconds | Result / <=10s gate |
|---|---|---|---|---|
| `ace-native::acmod_state_lane::a_dyn_list_cell_and_dyn_text_display_read_back_on_the_stateful_lane` | V-01/V-02/V-03 real PE: empty `List<Dyn>`, mixed str/int/bool/object JSON read-back, raw `Dyn` `TextDisplay` `"alpha\|42\|true"`, list replace `"gamma"`, 2-instance isolation, `-1034` trap & rollback on non-displayable Dyn object | debug/test | <0.34s | Pass (<=10s) |
| `auto-ui-runtime::ace_node_desktop_ac::ac_node_desktop_reads_dyn_list_elements_and_text_display_with_two_instances` | V-01/V-02/V-03 AutoUI AC bridge: 2-instance `load_app` `engine=ac`, typed `AceStateValue` read-back of `List<Dyn>` mixed leaves & records, list replace, `-1034` `DispatchRefused` + rollback, instance 1 isolated | debug/test | 0.491s | Pass (<=10s) |

## 10. 待澄清事项

T-01 以當前源和最小復現核對歸因、逐頁上游與現有支援邊界。有新共用語義或 ABI 的實證時，先按倉庫流程補足設計與核准依據。
