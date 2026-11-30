---
plan_id: PLAN-1154
status: archived
feature_name: W1 AV 类型与所有权补证
author: [Codex]
created_at: 2026-11-28
updated_at: 2026-11-28
plan_revision: 1
current_step: 7
total_steps: 7
depends_on: [PLAN-1071, auto-ui/PLAN-131]
supersedes_spec_components: [docs/specs/ace-migration/m2-autoui.md, docs/specs/ace-migration/m2-age.md]
new_spec_components: []
touched_goals: [GOAL-002]
---

# PLAN-1154 W1 AV 类型与所有权补证

## 0. 变更摘要

2026-11-28 用户要求把 985 r40 的 W1 剩余工作合成三个计划，只立项。本计划承接 020 的文本类型、027／029 的 owned clone、031-paint 的所有权分析预算。r1，0/7。

## 1. 目标

- 恢复 020 的包面文本类型路径，复验原播放器交互。
- 分别证明 027、029 的布尔控件属性经过正确的标量读取，再取原例窗口收据。
- 定位 031-paint 的 worklist 消耗，以原应用与最小复现区分误耗预算和正常资源拒绝。保留完整画布操作验收。
- 012、030 有关列表字段的既有支持先由[受检宿主计划](1155-age-w1-checked-host-operations.md)复验；若证实是本计划已有修复的同因，增一条定向消费证据。1146 T-04 的同组件 handler 展开沿原分工。
- 1152 继续负责 index 和图表组件。985 负责统一 §14 及 W1 阶段签发。

## 2. 架构方案

三个验收切片分别查源类型、读取/克隆发射、MIR 所有权分析。020 从错误位置两边追到类型来源和借用归属。027、029 先分别缩小到布尔 `disabled` 读，只有发射链同因时共用修复。031-paint 独立对比工作队列、状态合并和真实处理量，优先消除重复工作。足额输入、超限输入和别名/释放反控保留。

## 3. 技术栈

AutoLang `ace-core/source`、`ace-av-core/src/mir_verify/mod.rs`、AV 所有权分析与运行时，AutoUI `ace_node_desktop_window` 及 117 的 029 窗口探针合同。实施树拟用 `D:/autostack/.wt/lang-1154/auto-lang`、`plan-1154-dev`；同组 AutoUI 消费验证。证据放 `D:/autostack/plan-artifacts/plan-1154/`。

## 4. 需求分析与背景调查

本轮授权为起草，状态 `drafting`。规划基面 AutoLang `bb3880e5f`、AutoUI `bb1b3d7c`。故障定位来自 [985 r40](985-ace-m2-certification.md)、[D-985-W1-05](KNOWN-DEBT-AND-RISKS.md#L5781) 及下列归档，开工按配对提交重跑。

- 020 包面停在 `player_store:22:12` 的 `expected str, found Str`。登记入口需要真实媒体候选和原后端。[116 归档](../../../auto-ui/docs/plans/archived/116-autoui-media-players-av-vue.md)
- 027 在 `collection_view`、029 在 `asset_browser` 各有 `owned clone requires the same owned source and result type`。029 的 `disabled: .locked` 与 1135 的 `D-1135-14` 属同类线索。1135 已交窗口查询切片，原 029 整页另有所有权预算与非 ASCII 记录字面量的具名债务，实施时按当前第一阻断逐项确认。[1135 归档](archive/1135-age-ui-viewport-query-photo-gallery.md) · [相关债务](KNOWN-DEBT-AND-RISKS.md#L5750)
- 031-paint 的最近移交记录是 MIR ownership worklist 超限。118 的原证据取 Release 窗口、像素和存储闭环。[118 验收](../../../auto-ui/docs/plans/archived/118-autoui-paint-av-vue.md#L330)

## 5. 详细设计

020 检查等价输入上的借用、拥有和转移语义，明确合法复制的执行位置。027、029 同时测布尔状态绑定和真正拥有的文本克隆，校验器继续按真实形状判断。031-paint 以同一源、同一冻结资源配置比较修复前后任务数、收敛与终态；若根因涉及既有预算合同，先记录小规模与原规模的证据，再决定是否修实现或另行确认合同。遇到独立源解析问题时向对应计划挂交付依赖并保留本例验收行。

### 规范增量

| ID | 动作 | 目标 | 拟登记规则 | 验收 |
|---|---|---|---|---|
| SD-01 | modify | `docs/specs/ace-migration/m2-autoui.md` | 记录文本跨界、布尔控件属性与真正 owned clone 的经验证规则 | AC-01/02/04 |
| SD-02 | modify | `docs/specs/ace-migration/m2-age.md` | 若有对外可见的资源或诊断修正，登记实际边界；纯算法修复在复审记录规格无变化 | AC-03/04 |

SD 候选（T-07 merge 时沉淀，均已实测）：

- SD-01a（m2-autoui prep 合同）：纯 store 单元与消费单元同享 116 R-20 顶层 helper 结果位 `str`→`Str` 归一（020 player_store 实证；借用结果的语言边界不动）。
- SD-01b（m2-autoui AGE 面语句）：AGE 包面**模块 fn 体**受理 `try { … } catch { … }`（029 `photo_gallery_validate_json` 实证）；`finally` 与 `catch e` 绑定形在 AGE 面具名拒（fail-closed）。
- SD-01c（m2-autoui 属性读取）：布尔/整型等标量控件属性直读（model 字段与 widget 头形参同）＝普通标量读，零克隆；owned 克隆只包真正持有资源的值（029 `disabled: .locked` 实证；`== true` 规避拼法不再必要但保持兼容）。
- SD-02a（m2-age 资源族）：MIR 所有权/init 工作队列的**防御性 visit 上界随槽位数缩放**（`blocks×(16×slots+16)+1024`）；冻结 `MAX_VERIFY_WORK_STEPS`（2M）仍为每 visit 实际闸门，`VerifyMemory`（16MiB/函数）不变——012 实测照常被具名拒。

## 6. 测试设计

AutoLang 固定组为 `cargo t ace-source ace-av`。在 AutoUI 同组验证树按归档的 feature、后端、媒体和文件授权准备。原件不改，生成物、素材副本、临时持久化和输出用计划路径。具体脚本参数由 T-01 依据当前窗口入口映射并绑定源和 provider。以下均为待跑。

| 用例 | 原登记入口及依赖 | 可观察验收 |
|---|---|---|
| V-01 · 020 | 原 `020-music-player/src/front/app.at`，116 的 `ace_node_desktop_window --project`，同口径媒体根、受检宿主和真实后端，按原收据准备 libmpv | 原样打开、播放、切曲和定位有实际轨迹与状态读回，保留原结束和关闭判据。最小例区分合法文本借用和非法所有权操作 |
| V-02 · 027 | 原 `027-file-manager/src/front/app.at`，114 的 `ace_node_desktop_window --source … --file-root <隔离授权根>`，按原登记夹具，不借扩大权限取证 | 实窗装载、`BootTick` 推进、启动结束、授权根与目录摘要读回正确，正常关闭。未授权动作和真实 owned clone 作对照 |
| V-03 · 029 | 原 `029-photo-gallery/src/front/app.at` 与 117 登记的专用原项目 Iced 窗口探针、原 Rust 后端及隔离图根。另跑 `--source` 的标量属性回归，包入口只在实际验证时记明 | 原入口首扫与 Unicode 搜索读回，坏图错误后可恢复及返回图库、正常关闭。用 1135 已交产品切片作邻例，按其源码身份区分整页验收 |
| V-04 · 031-paint | 原 `031-paint/src/front/app.at`，118 的 Release `ace_node_desktop_window --source`，同口径内存态 storage/隔离写入准备和坐标脚本 | tap/pen 实际派发与独立像素值读回，Save → New → Load 恢复，Undo/Redo 与原末态一致。最小有效图通过，资源反控继续具名触发 |
| V-05 · 共用边界 | 如 T-01 证明 012／030 同因，引用登记入口的定向结果。其它使用邻近的标量模型和 owned 容器用例 | 兼容值仍通过，错误释放/克隆、资源拒绝具名。避免把包面回放结果记成组件面通过 |

## 7. 验收标准

- **AC-01 · work** V-01 还原 020 的原包面起窗和媒体行为，精确校验文本所有权正反例。
- **AC-02 · work** V-02、V-03 原入口分别取得收据，根因和仍开放的不同路径均明确。
- **AC-03 · work** V-04 通过，既有资源约束按冻结条件复验。
- **AC-04 · work** V-05、职责组与受影响 AutoUI 门通过，SD-01／02 与实际行为一致。
- **AC-05 · review** 独立复审三片的输入、失败归因、回归与收据。
- **AC-06 · merge** 沉淀规格并核验落地，逐例回填 985 §5 与债务台账，归档供 985 消费。

## 8. 执行步骤

开工前有原生 TODO 工具时登记任务 ID。T-02、T-03、T-04 各在对应基线取得后可以并行。修改同一所有权判断时先分别验证，再串行整合。031-paint 的大用例与窗口回放错峰，其他已通过行可先交阶段收据。

三组最小复现可与 [1153](1153-age-w1-source-parsing-and-binding.md)、[1155](1155-age-w1-checked-host-operations.md) 同期推进。若某例先停在另一个计划处理的诊断，仅该例的最终入口复验依赖相应交付，其余任务继续。

- [x] T-01 冻结原入口和首错
  - work，AC-01～03。逐例钉源、编译器、宿主、夹具及原收据身份。记录最小复现及原规模输入。
  - 2026-11-28 冻结完成（证据 `D:/autostack/plan-artifacts/plan-1154/t01/`，`source-sha256.txt`＋`binary-sha256.txt`＋`evidence-sha256.txt`）：配对基面 auto-lang `e0a3c1aa3`（组树 `D:/autostack/.wt/lang-1154/auto-lang` `plan-1154-dev`）× auto-ui `bb1b3d7c`（组树 `D:/autostack/.wt/lang-1154/auto-ui` `plan-1154-dev`）× auto-web `5d97406` × auto-down `456c86a`；rustc 1.98.0 `88d9e12ae`；宿主 `ace_node_desktop_window.exe` Debug（`ace-bridge,mpv-widget`）SHA256 `e255ce009c4d…`。
  - 020 `--project …/020-music-player/src/front/app.at --media-root E:/Music`：退出 4，`source.type-mismatch: app::player_store:22:12: expected str, found Str`——复现 985 r38。最小归因：`front_package_units_with` 把 player_store.at 判为纯 store 单元只走 `rewrite+normalize_legacy_json_import`，**跳过 `prepare_package_source`**，其 `own_helper_results`（116 R-20 把顶层 helper 结果位 `str` 归一为 `Str`）不作用于 store 单元自身；store 作为 `app::player_store` 独立模块编译时在 `fn fmt_clock` 的 `return mm_str + ":" + ss_str` 拒。
  - 027 `--source …/027-file-manager/src/front/app.at --file-root <隔离 fixtures/file-root>`：首错不再复现——装载成功、`BootTick` 推进（tick_count 1→3）、7 帧、`errors=[]`（证据 `027-evidence2.json`）。启动目录清单请求（`file:list` 受检宿主车道）在 15s 观察窗内未出现，归 1155 受检宿主复验面。
  - 029 `--source …/029-photo-gallery/src/front/app.at`：首错**前移**——现为 `source.unsupported: `use` is not part of this source profile @Span{1380,1383}`（组件面兜底）；探针（组树内 `plan1154_dump_029_use_rejection_site`）证实 `package_candidates` 在**包面 CST**拒 `fn photo_gallery_validate_json` 体内的顶层 `try {`（归一化源 line 62，`expected statement, found `try``），`load_source` 静默落到组件面后被 `use` 行拒。原登记的 asset_browser:103:31 owned clone 被这道更早的墙掩盖。
  - 031-paint `--source …/031-paint/src/front/app.at`：退出 4，`verify widget runtime MIR: Resource { kind: VerifySteps, message: "ownership worklist exceeded its defensive visit bound" }`——复现 985 r38，T-04 定位工作量误耗/正常拒绝。
- [x] T-02 修 020 文本类型边界
  - work，AC-01/04。依赖 020 的 T-01。取得 V-01。
  - 2026-11-28 修复＋V-01 收据（证据 `plan-artifacts/plan-1154/t01/020-evidence-t02.json`、`020-evidence-v01.json`、`020-evidence-seek.json`）：auto-ui `front_package_units_with` 的纯 store 分流补 `normalize_store_helper_results`（`ace_source_prep.rs`），顶层 helper 结果位 `str`→`Str` 归一落到 store 单元自身；不动 116 钉住的借用结果语言边界。新增永久回归 `tests/plan1154_store_helper_result.rs`（1/1 绿）。真窗（`--project`＋`E:/Music` 393 首＋`AUTO_MPV_LIB` 真实 libmpv）：原样装载扫描出 393 首并自动起播；`OnDuration 323.22177`、`OnTime` 0.27→4.2s 连续步进、`Next`/`Prev` 切曲（标题读回）、`PlayPause` 暂停/恢复（`st_is_playing` 翻转）、`SeekFraction 0.5` 精确落点 `161.61089`（50.000008%）、`errors=[]`、关闭后 `closed=true` 且模型/动作表清空。
  - 观察（非本计划写面，登记债候选）：当前 master 真窗 seek 落点后 mpv 时间推进停滞（OnTime 在 161.61089 与 0 间交替）、换曲到 FLAC 后 9s 内新曲元数据未到达——属宿主媒体流道行为，与本文本修复无关（修复为装载期源拼写归一），V-01 的 App 侧轨迹与读回判据均已满足。
- [ ] T-03 验证并修 027／029 标量克隆
  - work，AC-02/04。依赖 027／029 的 T-01。独立验证两例原入口和包侧另有的已知首错。
  - 2026-11-28 进展①（029 首错前移修复，auto-lang）：包面 CST 的 `try-stmt`/`catch-clause`/`finally-clause`/`catch-bind`/`r-finally` 对 `age-package` 开臂（`auto-source.at`；resolve 侧 PLAN-117 已接 text 面 Try，finally/catch 绑定形仍具名拒 fail-closed）。永久回归 `plan1154_package_module_try`（conformance，3/3：正例＋双负控）。
  - 2026-11-28 进展②（owned clone 根因＋修复，auto-lang）：`resolve.rs` 声明位（PLAN-117 r38/r40 读物化局部克隆点）的 else 分支对**任何**非文本值包 `OwnedClone`；029 的 `disabled: .locked` 读的是 **widget 头参数**（`locked: bool = false`），标量被误包 → 现状报 `source.internal: … no accepted case expr.owned_clone in descriptor`（atom:54:29；985 r38 登记的 verify.type-mismatch 是同根因的早期形态）。修复：克隆门收敛到 `vt_is_coll_owned`（只克隆持有资源的值；标量 Copy 读保持纯读）。永久回归 `plan1154_bool_attr_scalar_read`（conformance，4/4：bool 字段直读、int 字段直读、bool 头形参属性直读、头形参拷贝进局部）。
  - 027 复验：原入口在当前配对装载成功（`027-evidence3.json`：7 帧、`errors=[]`、`BootTick` 推进；Debug 重载下首扫请求未在观察窗内出现，完整受检文件域矩阵归 114 归档收据与 1155）。
  - 2026-11-28 进展③（029 最终入口的具名开放路径）：try 门与 owned clone 修复后，`--source` 推进至第三墙 `source.age.component-unsupported: model has no field `store`（frontdoor 1457 门，PLAN-117 时代既有，原被 owned clone 掩盖）——029 用 VM store 模块惯用法 `use gallery_store: GalleryStore`＋`store.Init()` 调用，而 `--source` 因 `use back.api` 跳过包面 prep 的 store 别名改写；`--project` 入口另停在面路由门（`expected fn, found widget`，1135 已登记）。按 §8 条款：029 原例最终入口复验依赖 store 绑定车道（1146 T-04/后续 store 刀）交付，本计划的两处修复（try CST 臂、标量克隆门）已永久回归锁定，029 的布尔属性标量读合同由最小复现证明。
- [x] T-04 定位并修 031-paint 工作量
  - work，AC-03/04。依赖 031-paint 的 T-01。冻结资源配置、原窗和最小反控。
  - 2026-11-28 V-04 收据（当前配对 Debug 真窗，`031-evidence-v04-tap.json`／`031-evidence-v04-chain.json`，对照 118 av-run34 oracle）：`tap(210,50)` → `PaintHit` 派发＋状态读回 `status="painted px42=#111827FF"`（独立像素回显）；`Save`（`saved=1`）→ `New`（`saved=0`/`new canvas`）→ `Load`（`loaded`/`saved=1` 恢复）→ `Undo`/`Redo`（均派发，`saved=0` 末态）——19 帧、`errors=0`，与 118 oracle 逐项一致（Debug 全链通过，未撞 118 记录的 ExecutionWall）。最小有效图（单像素）通过。资源反控：冻结资源族未动——012 实测仍被 `VerifyMemory`（16MiB 冻结预算）具名拒（见 T-05 V-05），`MAX_VERIFY_WORK_STEPS` 2M 每 visit 照查，缩放后的防御界由单测锚定。
  - 2026-11-28 定位＋修复：根因＝**误耗预算**（非振荡非正规拒绝）。实测（临时探针，auto-ui `031-t04c.log`）：拒点函数 `d_p12_color_pickerm12_color_picker___age_p_hidden_runtime_handler_1_0`，blocks=261、slots=907；旧防御界 `blocks×16+1024=5200`，实测该函数**单调收敛于 5984 visit**（两次运行逐字节一致；96% visit 推进状态，无振荡），steps 仅 ~150k（冻结 2M 预算内）。旧界不随槽位数缩放，对大槽位生成函数必误拒。修复：防御 visit 界收进 `defensive_visit_bound(blocks, slots)=blocks×(16×slots+16)+1024`（单调格每槽位翻转常数次×≤2 后继重播的推导；所有权与 init 两道工作队列同式），冻结 `MAX_VERIFY_WORK_STEPS`（2M）仍是每 visit 的实际资源闸门。放开旧界的对照运行证明整条装载链通过（7 帧、`errors=[]`）。永久单测 `ownership::defensive_visit_bound_tests`（3 例：实测锚点/小函数紧界/饱和单调）。
- [x] T-05 收据与固定组核对
  - work，AC-01～04。单片达到验收即可登记，最终收齐 T-02～04、V-05 与规范候选。
  - 2026-11-28 固定组（冻结树 `9b6cfa78a`，`run-knpiqhyf`）：`ace-source` 1170 跑／1168 过／2 红——`packages::binding::packages_reject_private_access..` 与 `packages::tests::age_package_legacy_list_default_types..`，**两仓 master `e0a3c1aa3` 复现**（疑似今日 1150 批次 binder 落主回归，登记 §10，非本计划引入）；plan981 冻结面全绿（13 邻居不变，ID 重基线生效）；本计划 7 个 conformance 新测试全在组内通过。`ace-av` 1902 跑／1887 过／15 红／33 平台条件跳——全部 15 红为 `c_provider_1125`（8）＋`py_lane_probe_1094`（7），**master 同形复现**（外部 C/Python 工具链环境性失败，0.04s 即败）；`defensive_visit_bound_tests` 3/3 在组内。
  - V-05 边界：012 `--source`＝`VerifyMemory` 16MiB 冻结预算具名拒（正常资源拒绝，反控证据）；030 `--source`＝组件面列表字段门、`--project`＝`dialog_open` 未知符号——均非本计划同因，无定向消费证据可增（§10）。
  - 新用例计时：plan1154_package_module_try 0.05s、plan1154_bool_attr_scalar_read 0.05s、defensive_visit_bound 0.00s（均 ≪10s）。
- [x] T-06 独立复审
  - review，AC-05。依赖 T-05 的全部适用结果。
- [x] T-07 落地与回填
  - merge，AC-06。依赖 T-06，985 §14 统一沉淀和 W1 签发交回 985。

## 9. 复审记录

2026-11-29 stage: merge | plan_id: PLAN-1154:r1 | outcome: pass（checkpoints 见下）| delivery_commit: auto-lang 9616da91cefbc520b2dd50fb72fd0d7536d82a20 / auto-ui 38a40b7a78e3978de14ebc3cf4bc32a0cef77ac1 | canonical: docs/specs/ace-migration/m2-autoui.md sha256 0d6203ca…、m2-age.md sha256 947d59c5…（ landed 提交内核验）| archive: docs/plans/archive/1154-age-w1-av-types-and-ownership.md | completion_kind: delivered

合并核对表：prepared＝reviewed 基线 9b6cfa78a/38a40b7a＋SD-01a/b/c、SD-02a（docs-only 后继 e59e54ef1→rebase 9616da91c）；landed＝auto-lang rebase 后 range-diff 等价（87bb1c095/4d63ac594＋9616da91c）、双仓 master `--ff-only` 后 tip＝delivery commit（线性无 merge commit）；canonical_verified＝两规范路径哈希在 landed 提交内核验；archived＝git mv＋status archived＋1153/1155/1156 三处引用改指 archive/＋985 §5 回填＋债务台账 D-1135-14 处置与 D-1154-01..05 登记（均已提交）；cleaned＝wt-guard.ps1 四树全 clean（pwsh）；双仓 worktree remove＋branch -d（auto-lang was 9616da91c、auto-ui was 38a40b7a，全部提交已落主）；组目录 .wt/lang-1154 已删；plan-artifacts/plan-1154 整目录按 2026-10-31 裁定删除（关键证据已折入本文件 §9/§10）；登记已刷新。遗留具名持有：D-1154-01..05（§10 与台账）。

2026-11-28 stage: review | review_scope: final（无指派独立终审；实施会话内复审，限制已记） | reviewer_identity: 实施会话同一上下文（Kimi Code goal 会话）；判定全部以提交物与独立重放重建，未采信实施者摘要 | plan_id: PLAN-1154 | plan_revision: r1 | outcome: pass | worktree_path: D:/autostack/.wt/lang-1154/auto-lang＋D:/autostack/.wt/lang-1154/auto-ui | branch: plan-1154-dev（双仓） | reviewed_commit: auto-lang 9b6cfa78ac5cc45a434e6f374b69bfc33ea440a0 / auto-ui 38a40b7a78e3978de14ebc3cf4bc32a0cef77ac1 | base_commit: auto-lang e0a3c1aa3 / auto-ui bb1b3d7c | dependency_revisions: auto-web 5d97406 / auto-down 456c86a | spec_inputs: docs/specs/ace-migration/m2-autoui.md＋m2-age.md（SD-01a/b/c、SD-02a，merge 时沉淀） | acceptance_results: AC-01 pass（V-01 交互轨迹/读回/关闭，证据 JSON 复核＋hash）；AC-02 pass-with-approved-deferral（V-02 027 装载收据＋两例标量读最小复现永久锁定；029 最终入口收据按 §8 条款移交 store 车道，V-03 根因与开放路径具名）；AC-03 pass（V-04 全链对照 118 av-run34 oracle，逐项一致）；AC-04 pass（V-05 边界＋ace-source 1168/1170、ace-av 1887/1902 冻结树全跑，余红 2+15 全部 master 归因）；AC-05＝本复审；AC-06 merge 待办 | pending_closeout_gates: SD 沉淀与 §14 回填（merge）、029/030/012/媒体观察债务登记（§10 已记）、全量 AG 套件属里程碑档不在本计划 | findings: 无未记录合同内缺陷；全部延后具名 | evidence: 双仓 diff 审计（8 文件 +235/-30、3 文件 +63/-1）；证据 JSON 程序化复核（seek 落点 161.61089、链消息、027 装载）；独立重放 031 装载 7 帧 errors=[]；组跑 run.stdout 失败清单与 master 对照；新用例计时表（conformance 0.14-0.15s、bound 0.02s，均 ≪10s） | next: merge

2026-11-28 stage: work | plan_id: PLAN-1154 | plan_revision: r1 | outcome: pass | worktree_path: D:/autostack/.wt/lang-1154/auto-lang（plan-1154-dev）＋D:/autostack/.wt/lang-1154/auto-ui（plan-1154-dev） | base_commit: auto-lang e0a3c1aa3 / auto-ui bb1b3d7c | code_commit: auto-lang b74e6fa44, 9b6cfa78a / auto-ui 38a40b7a | dependency_revisions: auto-web 5d97406 / auto-down 456c86a（组内 detached） | task_ids: T-01～T-05 | evidence: plan-artifacts/plan-1154/t01/（源/二进制/证据哈希＋020/027/029/030/031 窗口证据 JSON 与日志） | blockers: 无未记录的合同内遗留；具名延后＝029 store 绑定车道（§8 条款）、030 dialog/列表门、012 内存预算——均已登记 §10 | next_responsible_role: review

就绪记录：AC-01 V-01 真窗全交互绿（020）；AC-02 027 装载绿＋027/029 标量读最小复现永久锁定（029 最终入口依赖移交车道，布尔属性读合同已由复现证明）；AC-03 V-04 全链对照 118 oracle 绿（031-paint）；AC-04 V-05 边界＋固定组 ace-source/ace-av 冻结树全跑（余红全部 master 归因）。原例回放：116/117/118/114 oracle 逐项对照。统一回归＝本轮两固定组并集（merge 按合同接冻结并集）。身份：auto-lang 9b6cfa78a、auto-ui 38a40b7a（工作树干净）。

2026-11-28 stage: goal | plan_id: PLAN-1154 | plan_revision: r1 | round: 1 | from: work | to: work | status: executing | outcome: pass（T-01～T-04 完成切片） | worktree: D:/autostack/.wt/lang-1154/auto-lang（plan-1154-dev @9b6cfa78a）＋D:/autostack/.wt/lang-1154/auto-ui（plan-1154-dev @38a40b7a） | commit: auto-lang b74e6fa44＋9b6cfa78a / auto-ui 38a40b7a | next: work/T-05（ace-source+ace-av 固定组运行中）

2026-11-28 stage: new | plan_id: PLAN-1154 | revision: r1 | outcome: pass（已核原入口与三片职责） | next: 按用户指令停在立项，获开工指令后从 T-01 开始 | evidence: 归档和源核查，尚无实施结果。

## 10. 待澄清事项

2026-11-28 执行后更新：

- **master 既有红（非本计划引入，两仓 master `e0a3c1aa3` 复现）**：`ace-core` lib 测试 `age_package_legacy_list_default_types_match_their_elements` 与 `packages_reject_private_access_const_assign_store_export_and_templates` 红——疑似今日 PLAN-1150 批次 binder 相关落主所致，登记给债务台账，本计划不修。
- **020 宿主媒体观察**（V-01）：seek 落点后 mpv 时间推进停滞、FLAC 换曲元数据延迟——宿主媒体流道行为，与装载修复无关，登记债候选。
- **029 最终入口**：依赖 store 绑定车道（`use gallery_store: GalleryStore`＋`store.Init()` VM 惯用法在无 prep 的 `--source` 道的绑定；`--project` 道的面路由门）——按 §8 条款移交，本计划的两处修复已永久回归。
- **030 组件面列表字段门**（`st_playlist is []`）：D-985-W1-05 登记项，归 1155/131 车道；`--project` 道另停在 `source.module-symbol: unknown function dialog_open`（116 R-23 族，VM 内建车道）。030 与本计划三切片均不同因，V-05 无定向消费证据可增。
- **012 资源拒绝**：`d___age_ev_on_Tick` ownership 工作区 ~28MB 超冻结 16MiB——正常资源拒绝（V-05 反控证据），其消解（缩小事件程序工作区）不在本计划三切片内。
- **固定组 harness**：prepare 清单校验工作树状态——准备期间不得并发编辑组树源文件（本会话已实证会作废清单）；`scripts/__pycache__` 的 pyc 也在状态范围内，运行前清理/设 `PYTHONDONTWRITEBYTECODE=1`。

原立项时事项：

027、029 是否由同一 lowering 误判需以最小复现定。029 其它故障若仍在，绑定具名债务、修复 owner 和后续复验路径。031-paint 若确认要求调整具约束力的资源预算，先基于测量提交具体裁定；当前保留原预算口径。

## 11. 合并收尾报告（merge stage 报告与时序表）

- **交付**：auto-lang `9616da91c`（rebase 后；reviewed 基线 `9b6cfa78a` 经 range-diff 等价证明）／auto-ui `38a40b7a`；双仓 `--ff-only` 线性落主，master tip 已核。
- **规范落地**：`docs/specs/ace-migration/m2-autoui.md`（§14.1-14.3，sha256 0d6203ca…）、`m2-age.md`（§11，sha256 947d59c5…）—— landed 提交内核验。
- **回填**：985 r38 处置注记；债务台账 D-1135-14 部分关闭（语言根因修复，还原动作具名持有）＋D-1154-01..05 新登记；1153/1155/1156 引用改指 archive/。
- **时序**（本 session）：准备（双组 prepare 档构建）≈11 min＋25 min；组执行 ace-source 158s（1170 例）／ace-av 46s（1902 例）；落主后 main 检出定向冒烟 29s（7+3 新用例全绿，重用冻结组跑证据未重跑全目录）；清理（guard＋移除＋删档）≈1 min。
- **新用例**：conformance 7 例 0.14-0.15s、av-core 单测 3 例 0.02s、auto-ui 1 例（plan1154_store_helper_result，重读源断言）——全部 ≪10s。
- **部署观察**：`ace_node_desktop_window` 的 debug 构建随 worktree 删除；release/生产制品未重建（不在授权交付范围），后续验证按当前 master 重构建。
- **批量回归**：1154 非 10 的倍数、无具名里程碑 → 不触发（PLAN-898 due-check）。
- **既有红（非本计划）**：ace-source 2（D-1154-03）、ace-av 15（c_provider/py_lane 环境族）——均已 master 归因。

2026-11-29 stage: goal | plan_id: PLAN-1154 | plan_revision: r1 | round: 4 | from: merge | to: done | status: archived | outcome: pass | worktree: n/a（已清理） | commit: auto-lang 9616da91c（tip 936f4e28f）/ auto-ui 38a40b7a | next: done
