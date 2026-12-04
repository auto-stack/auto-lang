---
plan_id: PLAN-1217
status: archived               # drafting → executing → execution_done → reviewed → archived
feature_name: ace-t04-ac-dyn-and-a2r-recursive-records
author: [antigravity]
created_at: 2026-12-04
updated_at: 2026-12-04

# /auto-plan:review 结束时填写：
supersedes_spec_components: []
new_spec_components: []
touched_goals: [GOAL-ACE-M2B]

affects:
  - docs/specs/ace-migration/m2-autoui.md
  - docs/specs/auto-ac/native-instance-state.md
current_step: 6
total_steps: 6
---

# [PLAN-1217] ace-t04-ac-dyn-and-a2r-recursive-records

## 变更摘要

闭合 `PLAN-1068 T-04` 剩余的 2 项生产阻断，使 `041-auto-edit`（AC）与 `treeview`/`filetree`（A2R）在 AV/AC/A2R 三端达到正式验收一致性：
1. **Track 1（`D-1190-03`）**：修复 `041-auto-edit` 在 AC（native Cranelift + `collections-runtime`）上的动态值面回归——对齐 `json.parse` 对象条目描述符、`dynList[i].field` 链式索引读与 `MirInstr::DynTake` 物化规则（对齐 AV 的 `dyn_materialize_to` + `record_as_object`），消除业务派发回滚 `-31`（`OBJECT_MISSING`）与 `-1019`（`DynTake` trap）。
2. **Track 2（`treeview`/`filetree` A2R 递归记录，Design 69 r2）**：在 `a2x-core` / `a2x-rust`（及必要时的 `auto-ui` A2R 宿主桥）落地 Design 69 r2 递归记录合同（`TreeNode { ... children: List<TreeNode> }`），保持 `256` 类型节点 / `256` 回边 / `MAX_DYN_DEPTH = 256` 双重预算与 `(owner, name)` 名义身份规则，并完成 `auto-os/widgets-gallery` `treeview`/`filetree` 原页 A2R 实机对账验证。

## 目标

1. 关闭 `KNOWN-DEBT-AND-RISKS.md` 中的 `D-1190-03`：`probe/dock_probe` 四动作在 AC 全部返回非空候选，`041-auto-edit` 原页 AC 脚本（`Init`/`ActConsole`/`ActAbout`/`ActNew`）`errors=[]` 且与 AV 逐字段一致，永久回归用例进入 `ace-native` 固定组。
2. 落地 Design 69 r2 在 A2R 的递归记录支持：正例含 9 层深链树、宽树、`256` 边界与 `treeview`/`filetree` 原页（展开/选择/全展/全收/回读/关闭，`errors=[]`，与 AV/AC 一致）；反例覆盖非 record 自环、variant 递归载荷、超 256 类型/回边预算、运行期值深度超 256 与循环值图。
3. 将结果沉淀回 `m2-autoui.md`、`native-instance-state.md` §8、`KNOWN-DEBT-AND-RISKS.md` 与 `1068` T-04 接收台账。
4. 边界声明：`015-notes`（`D-1173-01`）与 `028-launcher`（`D-1097-17`）不纳入本计划关键路径，仍由 `1068` 按既有工程 owner 跟踪。

## 架构方案

- **Track 1（AC 动态值面）**：
  - `experimental/ace/crates/collections-runtime/src/{lib.rs, json.rs}` 与 `experimental/ace/crates/native/src/{lower.rs, collections_layout.rs}`。
  - 当前 `json.rs:691` 为 JSON 对象每个条目写入 `value_type: self.w.dynamic`，而 `mn_coll_object_get` 在 `allow_dyn == 0`（类型化目标）时直接比较 `entry.value_type != [a, b, c, d]` 报错，且 `mn_coll_object_get` 对 `LIST` 节点的整型索引仅允许 `allow_dyn != 0`，`MirInstr::DynTake` 也仅覆写了狭义单层 `List<Dyn> -> List<T>` 与 `Record -> Object`。
  - 方案：在 `mn_coll_object_get`、`mn_coll_dyn_take` 与 `MirInstr::DynTake` 中按 AV `dyn_materialize_to` / `record_as_object` 语义统一处理：当入口/条目是 `DYNAMIC` 包装时校验/拆箱其真实载荷描述符（真类型不匹配仍返回 `DYN_TYPE` `-30` / `-1019`，缺键/越界仍返回 `OBJECT_MISSING` `-31`），并补齐嵌套 `Dyn` 拆箱、`List<T> <-> List<Dyn>` 元素装箱/拆箱、`StrView -> Str` 物化与 `Record -> Object` 转换。每次修改 `collections-runtime` 后必须执行 `python scripts/fixed-tests.py ace-native --prepare-only` 重建 `ace_collections_runtime.lib`。
- **Track 2（A2R 递归记录，Design 69 r2）**：
  - `experimental/ace/crates/a2x-core/src/semantic_view.rs` 与 `experimental/ace/crates/a2x-rust/src/{lower.rs, lower_coll.rs, print.rs, coll.rs, module.rs}`（以及必要时的 `auto-ui/crates/auto-ui-runtime/src/ui/ace_a2r_guest.rs`）。
  - Rust `Vec<Rec_TreeNode>`（`A2xList<Rec_TreeNode>`）天然打破 struct 大小环，真正需要对齐的是：类型遍历/闭包收集/零值初始化/深拷贝/释放/打印中的环保护与 `256`/`256` 预算计数、运行期 `MAX_DYN_DEPTH = 256` 深度保护与 `A2xDyn` 对递归记录的支持（同时严格保持 `D-1190-06`：`collections_runtime_source` 绝对不引用 `A2xDyn`）。

## 需求分析与背景调查

- `PLAN-1190`（`73e9777fdb`）已交付 AV/AC 的 Design 69 r2 递归记录与 `041` AV 全流程，并把 `D-1190-03` 与 `treeview`/`filetree` A2R 递归记录显式移交 `PLAN-1068 T-04`。
- `PLAN-1068 r18`（`462729b627`）已完成 `D-1190-06` 修复与 AAC CL `T-16/T-17` 合入；按 `PLAN-1068 §10` 与用户裁定（2026-12-04 方案 A），单独立项 `PLAN-1217` 推进上述 2 项 `T-04` 生产阻断，保持 `1068` 在 `executing`。

## 详细设计

1. **Track 1（`D-1190-03`）**：
   - 在 `acmod_package_lane.rs` / `acmod_json_lane.rs` 先行编写复现用例（覆盖 `dock_validate_layout`、`dock_find`、`json.parse`、typed `List<Record>` 传参给 `List`、`dynList[i].field` 链式访问）。
   - 修复 `collections-runtime/src/{lib.rs, json.rs}` 与 `native/src/lower.rs`（必要时含 `collections_layout.rs`）。
   - 复跑 `041-auto-edit` 原页（`--engine av --project` 与 `--engine ac --project`）。
2. **Track 2（A2R 递归记录）**：
   - 对照 `415ef4fd10` 中 AV/AC 的 `mir_verify/mod.rs`、`dynamic.rs` 规则，在 `a2x-core`/`a2x-rust` 补齐递归记录类型校验、环安全遍历与运行期深度预算。
   - 编写 `experimental/ace/crates/a2x-rust/tests/plan1217_recursive_records.rs`（正例 + 反例 + `rustc` 编译实跑）。
   - 验证 `auto-os/widgets-gallery/src/front/pages/{treeview,filetree}.at` 在 A2R 的加载、展开/选择/全展/全收、节点回读与关闭，如需要则补齐 `auto-ui` `ace_a2r_guest.rs` 宿主适配。

## 测试设计

- `auto-lang` 固定组（`CARGO_INCREMENTAL=0`）：
  - `python scripts/fixed-tests.py ace-native --prepare-only`
  - `cargo t ace-native`（含新增 `D-1190-03` 正反例）
  - `cargo t ace-a2x`（含 `collections_and_language_runtime_sources_both_compile_with_rustc` 与 `plan1217_recursive_records`）
  - 如触及 `av-core` / `ace-core` / `ace-lowering`，补跑对应 `cargo t ace-av` / `ace-core`。
  - `rustfmt --edition 2021 --check` 覆盖所有修改/新增 `.rs`。
- `auto-ui` 跨仓真窗/运行验证（在 `D:/autostack/.wt/lang-1217/auto-ui` 执行）：
  - `ace_node_desktop_ac`、`ace_node_desktop_a2r`
  - `041-auto-edit` 原页 AV vs AC（`Init`/`ActConsole`/`ActAbout`/`ActNew` + `dock_probe` 四动作）
  - `treeview`、`filetree` 原页 A2R vs AV/AC（展开/选择/全展/全收/回读/关闭）

## 验收标准

1. `D-1190-03` 闭合：`dock_probe` 四动作 AC 返回非空候选；`041-auto-edit` 原页 AC 脚本 `errors=[]` 且与 AV 逐字段一致；缺键 `-31`、类型不匹配 `-30`/`-1019`、循环 `-32` 反例保持拒收；永久用例入 `ace-native`。
2. A2R 递归记录闭合：`plan1217_recursive_records`（9 层深链、宽树、256 边界正例 + 非 record 自环 / variant 递归载荷 / 超 256 预算 / 运行期超深反例）全部通过；`treeview`、`filetree` 原页 A2R 实跑 `errors=[]`，与 AV/AC 对账一致。
3. 冻结提交上全量受影响固定组、跨仓 `auto-ui` 测试与独立只读复审全部 `pass`。
4. 规范（`m2-autoui.md`、`native-instance-state.md`）、`KNOWN-DEBT-AND-RISKS.md`、`PLAN-1068` T-04 台账已更新，worktree 与 `plan-artifacts/plan-1217` 清理完毕。

## 执行步骤

- [✅] **T-01｜bookkeeping**：刷新 `1068` r18 摘要，创建并提交 `PLAN-1217` 骨架，建 `D:/autostack/.wt/lang-1217/{auto-lang, auto-down, auto-ui, auto-web}` 与 `D:/autostack/plan-artifacts/plan-1217/`。
- [✅] **T-02｜work（Track 1 复现与修复）**：在 `native` 编写 `D-1190-03` 最小复现并修复 `collections-runtime` + `native/src/{lower.rs, acmod.rs, acmod_state.rs, collections_layout.rs}` + `ace-core/src/source/{resolve.rs, age_component.rs}` + `auto-ui` `ace_ac_host.rs`，重建 `ace_collections_runtime.lib`。
- [✅] **T-03｜verify（Track 1 实窗对账）**：验证 `ace-native` 回归与 `041-auto-edit` 原页 AV vs AC（`Init`→`ActSwitchTab`→`ActConsole`×2→`ActAbout`→`ActNew`）均 `errors=[]`。
- [✅] **T-04｜work（Track 2 A2R 递归记录）**：在 `a2x-core/src/semantic_view.rs` + `a2x-rust/src/{lower_coll.rs, lower.rs, print.rs, coll.rs}` + `ace-core/src/source/age_package.rs` + `auto-ui` `ace_a2r_guest.rs` 实现 Design 69 r2 递归记录与双重预算，补 `plan1217_recursive_records.rs` 与 `ace_node_desktop_a2r.rs` 正反例。
- [✅] **T-05｜verify（Track 2 原页对账 + 冻结门禁 + 独立复审）**：完成 `treeview`（AV/AC/A2R 4 动作逐状态一致）与 `filetree`（AV/AC/A2R 均 `errors=[]`）原页对账、冻结提交固定组/定向门禁，并通过独立只读 `research` 子代理复审（`pass`）。
- [✅] **T-06｜merge & archive**：rebase 后 `--ff-only` 合入 `master`（`auto-lang@a68fe28060` + `auto-ui@9b2c1d21f5`），沉淀 `m2-autoui.md` / `native-instance-state.md` / `KNOWN-DEBT-AND-RISKS.md` / `1068` T-04，归档 `1217`，`wt-guard.ps1` 检查 clean 后清理 worktree 与 `plan-artifacts/plan-1217/`。

## 验证记录

- **冻结复审基线**（rebase 前）：`auto-lang@5a72f858a6c5508c09936548f3017991fa465099`、`auto-ui@b5e3ed476bbb08bbb10a9d4b421003da48b0edd4`：
  - `cargo t ace-a2x` (`CARGO_INCREMENTAL=0`): **PASS**（含 `plan1217_recursive_records` 3/3 与 `collections_and_language_runtime_sources_both_compile_with_rustc`）。
  - `cargo t ace-source`: **1255/1258 passed, 3 failed, 1 skipped**（3 失败均为 `master` 既有红：`age_package_legacy_list_default_types_match_their_elements`、`p1072_untyped_scalar_field_stays_rejected`、`p981_grammar_ids_match_the_recorded_frozen_values`；`p1217_*` 3/3 PASS）。
  - `cargo t ace-native`: **489/515 passed, 26 failed, 19 skipped**（26 失败均为 `PLAN-1190` 记录之 `master` 既有红：22 `sched_m2_1067` + `console_out_native_1041` + 3 `D-1190-04`/`D-1097-17`；`acmod_package_lane` 14/14 PASS）。
  - `auto-ui`: `ace_node_desktop_ac_host` **12/12 PASS**；`ace_node_desktop_ac -- --test-threads=1` **30/30 PASS**；`ace_node_desktop_a2r -- --ignored plan1217_` **1/1 PASS**。
  - 原页实跑（`ace_node_desktop_window.exe`，`errors=[]`）：`041-auto-edit` AC (`frames=8`) vs AV (`frames=8`)；`treeview.at` A2R (`frames=8`) / AV (`frames=8`) / AC (`frames=42`) 4 动作（`TvExpandAll`→`TvSelect:src`→`TvCollapseAll`→`TvToggle:src`）状态全一致（`tvCount`: `12→12→0→1`, `tvSelected`: `""→"src"→"src"→"src"`）；`filetree.at` A2R (`frames=7`, `.a2rmod.rs` ~4.8 MB) / AV (`frames=7`) / AC (`frames=42`) 均 `errors=[]`。
- **rebase 合主提交**（`auto-lang@a68fe28060ed29f718b77ee1ecc2ae78595c0545` + `auto-ui@9b2c1d21f5bd4066bba182a055af46525f8e71d2`，仅解决 `collections-runtime/src/lib.rs` 与 `PLAN-1164` `last_trap_kind` 2 处合并冲突）：
  - `cargo test -p ace-native --test acmod_package_lane`: **14/14 PASS**
  - `cargo test -p ace-a2x-core plan1217_`: **1/1 PASS**
  - `cargo test -p ace-a2x-rust --test plan1217_recursive_records`: **3/3 PASS**
  - `cargo test -p ace-a2x-rust collections_and_language_runtime_sources_both_compile_with_rustc`: **1/1 PASS**
  - `auto-ui` `ace_node_desktop_ac_host`: **12/12 PASS**；`ace_node_desktop_a2r -- --ignored plan1217_`: **1/1 PASS**。

## 复审记录

2026-12-04 | stage: review | PLAN-1217 | 独立只读 `research` 子代理（`e236912f-0f63-4bb9-b56d-a82a8893f389`） | **outcome: `pass`**
- 核对冻结提交 `auto-lang@5a72f858a6` 与 `auto-ui@b5e3ed47` 全量 diff、Track 1（`D-1190-03`）、Track 2（Design 69 r2 `256/256` + `MAX_DYN_DEPTH=256`）、`D-1190-06` 不变量（`collections_runtime_source` 零 `A2xDyn`）、`rustfmt` 与原页实窗证据，无 workaround 与未授权延迟。

## 路径对账

- 所有暂存证据与探针产物均收容于 `D:/autostack/plan-artifacts/plan-1217/`，无外部散落目录；merge 收尾已将关键验证摘要折叠入本计划并删除 `D:/autostack/plan-artifacts/plan-1217/` 及 4 个 worktree。

## 待澄清事项

- 无（已由用户于 2026-12-04 确认方案 A）。
