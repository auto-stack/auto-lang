---
plan_id: PLAN-1177
status: archived
feature_name: AC W2 受檢元素視圖與所有權
author: [Codex]
created_at: 2026-12-01
updated_at: 2026-12-01
plan_revision: 2
current_step: 5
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
- 既有真實 W1 窗口線見 [1153](1153-age-w1-source-parsing-and-binding.md)、[1156](1156-age-029-checked-gallery-dual-lane.md)、[1159](1159-w1-av-final-regressions-and-receipts.md)；AC 缺口見 [債務帳](../KNOWN-DEBT-AND-RISKS.md)。
- 取材基面 auto-lang `de357f06d0`、AutoUI `3db70f9d`。工作階段重釘配對提交、原頁來源與產物身份。2026-12-01 的授權為立項、修訂與排程。本輪交草案。
- **2026-12-01 r2 實查（worktree `D:/autostack/.wt/lang-1177/auto-lang`，基面 master `073d326b29`，source/resolve 與 age_component 自 `de357f06d0` 起無改動）**：
  - **029 原頁**（`AUTO_UI_ENGINE=ac … --project examples/ui/029-photo-gallery/src/front/app.at`）：首錯為 `bind source.move-required: app::app:534:27`（另 `551:27`、`1177:22` 同碼），以及 `source.type-mismatch … field access requires a record-typed value, found Str`（`749:51` 等）。三個 push 點是 handler 內的 `var dlist = []`／`var plist = []`／`var rows = []` 配記錄字面量，來源是 JSON 動態值（`data.dirs ?? []`）。
  - **根因**：AC 事件車道（`compile_age_package_event_program` → 狀態根前門）把裸 `List` model 欄位按 `model_list_type` 定成 `List<Str>`；029 的 `dirs`／`photos`／`gal_records` 是列列表。元素來源 `data.dirs` 是 JSON 動態值，記錄欄位是動態投影，落到 `List<Str>` 便同時失敗。此面是 **動態元素載體**（D-1097-24/25 同族），歸 [PLAN-1175](../1175-ac-w2-dyn-state-and-text-readback.md)，不是本計畫的所有權面。
  - **026 原頁**（同入口）：`source.syntax: expected fn, found widget`；以 2026-12-01 13:02 由**未改動主檢出**建出的 `ace_node_desktop_window.exe`（sha256 `a9e73e3534ba5dfc…`）重放亦同錯，故為先於本計畫的元件包／單元面；`ac_page_units` 車道則前移到 `source.module-symbol module components::browse_data: unknown type Val`。與借用／所有權無關。
  - **本計畫可獨立承接的所有權面**：整元素記錄視圖的**顯式 owned 拼寫**缺席——`rows[i].clone()` 在 AGE 面報 `source.undefined: type Item has no method named clone`（`PLAN-782` 只把記錄 `.clone()` 綁在 TextRecord 面），`.to(Item)` 只收 str/Str，`.move` 只收具名局部；只有 `remove` 能取得 owned 元素。另一方面，**隱式**把整元素視圖當值綁定仍按 PLAN-1146 具名拒（`source.view-escape`），文字列表槽仍拒（`view-escape` ＋ `move-required`）。故 V-01 以顯式 `.clone()` 取得獨立副本，V-02 以隱式綁定／文字槽／return／異型槽為負控。

## 5. 详细设计

1166／1167 已交。原頁操作可依原批准的檔案、SQLite、照片服務和權限來源驗收。若原合法語法須改共用規範才可表達，先提交最小復現與相鄰拒絕。031-image future 語義由 1173 的歸因任務承接。

**r2 實作**：
1. `source/resolve.rs` 記錄方法分派：AGE 面（`age_package` 包面／`elem_view_admission` 組件面）上，**持有資源的記錄**接收者 `.clone()`（無實參、無 `to`）綁成 `RExprKind::RecordClone`——受檢深度拷貝（owned 字段逐個 clone，標量複製）。這使 `rows[i].clone()` 成為 V-01 的 **explicit owned 拼寫**。**隱式**消費不改：整元素視圖當值綁定（PLAN-1146）、落文字列表槽、`return`、物件／`Dyn` 槽與 move 後再讀保持原有具名拒絕（V-02）。TextRecord 面既有 `.clone()` 與 collections／窄面（非 AGE）不受影響。
2. `native/src/lower.rs` 記錄元素讀橋：Stateful 車道 `def_element_from_cell` 的 `SlotRep::Agg` 分支，目標 MIR 型為 `Record` 時改由 `def_record_node` 逐字段解包元素記錄節點（`mn_coll_field_get`；標量直拷、owned 文本 `mn_coll_str_copy`＋`ac_rt_own_from_lit`、嵌套記錄遞歸、嵌套列表 `mn_coll_clone`），並釋放每個保留的字段 Cell。此前把元素 Cell 映像直接寫進記錄槽，`rows[i].clone()` 的副本是垃圾（D-1177-03，本計畫關閉）。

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

**r2 落點（永久用例）**：`ace-core::plan1177_owned_view_elements`（7 例，AC 包面事件前門）——V-01 `an_explicit_clone_of_a_whole_element_view_binds_as_an_owned_copy`、`an_explicit_clone_stores_into_an_owned_element_slot`；V-02 `an_implicit_whole_element_bind_stays_a_view_escape`、`a_text_list_slot_keeps_the_named_rejection`（顯式 clone 亦不收）、`a_returned_whole_element_view_stays_an_escape`、`a_copy_into_another_record_type_is_rejected`；`the_fixture_page_compiles`。`ace-native::acmod_state_lane`——`a_whole_element_record_view_clone_is_an_independent_copy`（真 PE：`.clone()` 後 `remove` 源元素，副本與下一元素仍正確）、`an_implicit_whole_element_bind_refuses_on_the_root_front_door`、`a_moved_local_read_is_the_named_use_after_move`。

- 原源為 AutoUI `examples/ui/{026-database,029-photo-gallery}/src/front/app.at`。026 用 `--project --sqlite-db` 核 16 行提交、15 行回滾的各自獨立連線結果；029 從 `AUTO_PHOTO_ROOT` 隔離圖根驗可見項目、搜尋、壞圖恢復及關閉。

**r2 结果（2026-12-01，見 §9 收據）**：

| ID | 結果 |
|---|---|
| V-01 | **通過**：`rows[i].clone()` 在 AC 包面事件前門成立（7/7 正反例）；真狀態根 PE 上整元素記錄視圖的 `.clone()` 得到獨立深拷貝——源元素 `remove` 後副本仍讀自己的文本，下一元素仍為 `beta`（順序與原值保留）。記錄元素讀橋（`def_record_node`）由 `acmod_state_lane::a_whole_element_record_view_clone_is_an_independent_copy` 釘住。 |
| V-02 | **通過**：隱式整元素綁定仍 `source.view-escape`（PLAN-1146）、文字列表槽仍 `view-escape`＋`move-required`（顯式 clone 亦為元素型拒）、`return` 仍 `view-escape`、異型槽仍具名拒；真 PE 前門對隱式綁定與 move 後再讀回具名錯。 |
| V-03 | **兩頁待交（D-1177-01/02）**：029 AC 入口首錯不變（`move-required` 534/551/1177，動態行元素面，歸 1175）；026 產品入口為先於本計畫的 `source.syntax: expected fn, found widget`（未改動主檢出 exe 同錯）。029 同源 AV（`engine=package`）`errors=[]`，無回歸。重放命令與關閉條件見債務條目。 |

## 7. 验收标准

- **AC-01｜work** V-01 的受檢能力與正例按實際入口可重放，原先的首錯具可區分對照。
- **AC-02｜work** V-02 的正常與失敗結果各自可判定，不能靠更早的無關錯誤充當負控。
- **AC-03｜work** V-03 原頁、近鄰或正式復驗的結果可追溯，缺同版產品輸入的行保持待交，標明責任與重放條件。
- **AC-04｜review** 獨立審查原範圍、凍結版本、原頁與負控和 Spec 增量。
- **AC-05｜merge** 正式合入、沉澱規範、按實測向 985 移交、歸檔和清理。

## 8. 执行步骤

開工時有原生 TODO 工具則先登記以下任務 ID。

- [x] T-01 定位借用與 owned 邊界
  - owner_stage: work。凍結兩頁及近鄰控制，用同一原例標出借用源、投影與消費槽。
  - [✅ 已完成] 2026-12-01 r2。AC 產品入口實查（18 單元）：029 首錯 `source.move-required` `app::app:534:27/551:27/1177:22`（JSON 動態行 → 裸 `List` 被定成 `List<Str>`，D-1177-01，歸 1175）；026 首錯 `source.syntax: expected fn, found widget`，未改動主檢出建出的 exe 同錯（D-1177-02，先於本計畫）。可獨立承接的所有權面：`rows[i].clone()` 報 `source.undefined: type Item has no method named clone`；隱式整元素綁定仍 `source.view-escape`（PLAN-1146），文字槽仍 `view-escape`＋`move-required`。近鄰：029 AV（`engine=package`）`errors=[]`。
- [x] T-02 修合法投影與 owned 消費
  - owner_stage: work。接 T-01。用 V-01/V-02 對齊驗證器與實際 native 路徑。
  - [✅ 已完成] 2026-12-01 r2（`72afffe86a`）。AGE 面持有資源的記錄接收者 `.clone()` → `RecordClone`（`source/resolve.rs` 記錄方法分派；TextRecord 面既有分支保留）。永久用例：`ace-core::plan1177_owned_view_elements` **7/7**（顯式副本正例 2、隱式綁定／文字槽／return／異型槽負控 4、fixture 1）；`acmod_state_lane` 新增 3 例全綠（記錄值 clone 之真 PE 獨立性、隱式綁定前門拒、move 後再讀具名錯）。`cargo t ace-source` 1211 跑／1206 過／5 紅（＝基線：2 lib＋p1072＋2 grammar）／1 skip；`cargo t ace-native` 454 跑／431 過／23 紅（＝基線：22 D-1129-06＋1 D-1142-05）／19 skip；`cargo t ace-lowering` PASS；`cargo t ace-av` 2002 跑／1979 過／23 紅（＝基線：20 provider 環境＋p107/p1100/p1101）／33 skip。零新增紅。
- [x] T-03 驗原業務與 AV 近鄰
  - owner_stage: work。接 T-02。跑 V-03，按原行記錄原頁復驗及共享語義回歸。
  - [✅ 已完成（兩頁待交具名）] 2026-12-01 r2。029 AC 入口（`AUTO_UI_ENGINE=ac`，18 單元）：首錯仍 `move-required` `534:27/551:27/1177:22`（D-1177-01，歸 1175）。026 AC 入口：`source.syntax: expected fn, found widget`，與未改動主檢出建出的 exe（sha256 `a9e73e3534ba5dfc…`）同錯（D-1177-02）。029 同源 AV（`engine=package`）`errors=[]`、`frames_rendered=0`（非互動桌面，與 W1 同因）。
- [x] T-04 獨立複審
  - owner_stage: review。依 T-01～T-03，按 AC-04 逐行核原結果與正式身份。
  - [✅ 已完成] 2026-12-01 r2（`1d1462fd8d`）。outcome pass（附具名待交 D-1177-01/02），收據見 §9 review 行；勾選框於 2026-12-01 補記。
- [x] T-05 合入與交付
  - owner_stage: merge。依 T-04，凍結回歸、沉澱已審規範，按 AC-05 交 985 並歸檔清理。
  - [✅ 已完成] 2026-12-01。合併 `29f8706704`（`--no-ff`）、規範增量落主；合併後樹門禁四組（`ace-source` 1211/1206/5、`ace-native` 454/431/23、`ace-lowering` PASS、`ace-av` 2002/1979/23，皆基線）；985 §0 移交註記（026/029 待交 D-1177-01/02）；歸檔 `d492540e7f`；worktree×4／分支／組目錄／`plan-artifacts/plan-1177`（47 檔、155,823,538 B）清理並刷新 registry。

## 9. 复审记录

2026-12-01 stage: new | PLAN-1177 r1 | outcome: pass（計畫編制） | next: work/T-01，依 §5 的分階段前置。AC-01～05 待實施及驗證。

## 10. 待澄清事项

T-01 以當前源和最小復現核對歸因、逐頁上游與現有支援邊界。有新共用語義或 ABI 的實證時，先按倉庫流程補足設計與核准依據。

2026-12-01 stage: work | plan_id: PLAN-1177 | plan_revision: r2 | outcome: pass | worktree: `D:/autostack/.wt/lang-1177/auto-lang` | branch: `plan-1177-dev` | base_commit: `073d326b29` | code_commit: `72afffe86a` | dependency_revisions: AutoUI/AutoWeb 只作同组兄弟树構建，无提交 | task_ids: T-01, T-02, T-03 | scope: AGE 面显式记录 `.clone()` → `RecordClone`；隐式消費与真外逃保持具名拒 | evidence: `ace-core::plan1177_owned_view_elements` 7/7；`acmod_state_lane` 新 3 例绿；`cargo t ace-source` 1211/1206/5（基线）；`cargo t ace-native` 454/431/23（基线）；`cargo t ace-lowering` PASS；`cargo t ace-av` 2002/1979/23（基线，20 provider 环境红具名排除）| blockers: 029 页首错（D-1177-01→1175）、026 页首错（D-1177-02 先于本计划）| next: review/T-04。

2026-12-01 stage: review | plan_id: PLAN-1177 | plan_revision: r2 | round: 1 | object: `plan-1177-dev@1d1462fd8d`（相对 `073d326b29`）| outcome: **pass**（附具名待交）| ①清單: AC-01/02/03 逐條核對——`plan1177_owned_view_elements` 7/7、`acmod_state_lane` 新 3 例綠、**變異檢查**（把記錄 `.clone()` 臂改為 false → 4 例紅：2 正例 + 2 依賴 clone 可用的負控）、頁面證據與四組門禁見 §9 work 行；AC-04 本行；AC-05 待 T-05 | ②掃描: 無 `eprintln`/`dbg!`/TODO/FIXME/`#[ignore]`；無未經批准的延後——129/026 兩頁首錯具名為 D-1177-01/02（owner+重放+關閉條件），元素讀橋缺口 D-1177-03 已在本計畫內修復並關閉；無 workaround | ③健康: 觸碰檔案無新增警告（`ace-core` 既有 25 條不在本 diff）；本計畫 hunk 風格與周邊一致；全域 rustfmt 基線本就不潔（未觸碰檔案亦有 diff），未做整檔重排 | ④spec-impact: frontmatter `supersedes_spec_components` 已填，`m2-dynamic.md` 增量隨 `1d1462fd8d` 提交 | 門禁（`1d1462fd8d`）: `ace-source` **1211 跑 / 1206 過 / 5 紅**（＝基線：2 lib＋p1072＋2 grammar）、`ace-native` **454 / 431 / 23**（＝基線：22 D-1129-06＋1 D-1142-05）、`ace-lowering` **PASS**、`ace-av` **2002 / 1977 / 25**（23 基線＋2 條 wall-budget 環境紅，隔離重放皆 PASS）| 限制: 本複審與實作同一會話（非獨立 agent），判決由產物重建並以變異檢查、隔離重放、未改動主檢出基線比對自證 | next: T-05 merge。

2026-12-01 stage: merge | plan_id: PLAN-1177 | plan_revision: r2 | outcome: **pass** | master: auto-lang **`29f8706704`**（`--no-ff` 合入 `plan-1177-dev@1d1462fd8d`，6 文件 +595/−1；計 29f 前另有 docs 簿記 `ac220088cd`）| 合併後樹門禁（worktree 已同步 master `29f8706704`）: `ace-source` **1211/1206/5**（＝基線）、`ace-native` **454/431/23**（＝基線）、`ace-lowering` **PASS**、`ace-av` **2002/1979/23**（＝基線：20 provider 環境＋p107/p1100/p1101）| spec: `m2-dynamic.md` 增量隨 `1d1462fd8d` 落主 | 985: 依實測移交——026/029 兩行保留待交（D-1177-01/02），能力面與定向用例已交 | 清理: worktree/分支/組目錄與 `plan-artifacts/plan-1177/` 已刪（registry 記錄）| 未 push | next: 歸檔完成。
