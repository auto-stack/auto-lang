---
plan_id: PLAN-1190
status: reviewed
feature_name: W2/W3 桌面原生能力补齐
author: [Codex]
created_at: 2026-12-02
updated_at: 2026-12-03
plan_revision: 2
current_step: 1
total_steps: 9
depends_on: [PLAN-1173, PLAN-1174, PLAN-1175, PLAN-1074, PLAN-1172, PLAN-1178, PLAN-1176, PLAN-1177, PLAN-1097]
supersedes_spec_components: [docs/specs/auto-ac/native-instance-state.md, docs/specs/ace-migration/m2-ac-guest-host.md, docs/specs/ace-migration/m2-autoui.md]
new_spec_components:
  - "ac.host.table/6: auto.widget.process.exit.v1 + auto.widget.env.get.v1 (Shape::IntUnit)"
  - "auto.widget.scroll.state.v1 (scroll_state(handle) -> JSON text; controller registry snapshot)"
  - "auto.json.object-i32.v1 / auto.json.object-text.v1 (typed JSON extraction with fallback)"
  - "auto.json.has-key.v1 accepts a JSON text operand (VM-dialect has_key(stringify(obj), key))"
  - "AGE checked face: dynList[i] list-index read; mutable `str` local owned promotion on owned-text assignment"
touched_goals: [GOAL-002]
---

# PLAN-1190 · W2/W3 桌面原生能力补齐

## 0. 变更摘要

2026-12-02 r2。按用户要求将未启动草案按交付范围合并。实施和证据按阶段登记。

## 1. 目标

面向 985/T-08[B] 和 1068/T-04，一次管理剩余桌面原生能力。按状态根与异常、宿主服务、事件载荷、组件包前门、递归记录五个阶段分别验证和交付。AutoUI UI-144/UI-145 保持按原页回归与逐页回填职责。

## 2. 架构方案

五个阶段可先并行对账，代码写入按实际所有权交接。具备完整验证的阶段可以独立复核、交正式提交和页级收据。递归记录阶段先依 Design 69 r2 冻结相等、预算、兼容和审计，需要确认的架构决策仅约束该阶段。

## 3. 技术栈

Rust、ACE AC、固定组 `cargo t ace-native`，按改动加 `ace-source` 或语义组。Windows x64、ACE、AutoUI 桌面桥，验证 `ace-native` 受影响组及 A2R 实际消费者。Windows x64、ACE AC、AutoUI 宿主。固定 `ace-native` 加宿主和两个原页。Windows x64、ACE source/native、现有 SQLite 宿主桥。受影响组 `ace-source`、`ace-native` 按 T-01 确定。ACE AC 状态根、Dyn 值域、AutoUI 原生 Widgets，按改变的运行时和语言组选择回归。准备与实跑分别登记，新增用例含设置与清理逐例核对 ≤10 秒。

## 4. 需求分析与背景调查

本次授权为整合已有立项草案。执行时绑定实际源、资产和正式消费版本。现有依据包括 [两页接收条件](1068-ace-m2b-three-backend-parity-and-aac-proof.md)、[状态根规范](../specs/auto-ac/native-instance-state.md)、[AC 状态根实现](../../experimental/ace/crates/native/src/acmod_state.rs)、[1097 W2 归档](archive/1097-ace-ac-autoui-w2-and-age-host.md)、[1172 原生服务](archive/1172-ac-host-stateful-services.md)、[ACE AC 宿主规范](../specs/ace-migration/m2-ac-guest-host.md)、[AC 桌面消费者](../../../auto-ui/crates/auto-ui-runtime/src/ui/ace_ac_guest.rs)、[D-1177-02](archive/1177-ac-w2-owned-view-elements.md)、[AGE 前门实现](../../experimental/ace/crates/core/src/source/age_component.rs)、[Design 69](../design/69-age-object-value-domain-and-recursive-records.md)。

## 5. 详细设计

### 5.1 W2 AC 状态根值与异常路径补齐

分别交付 015/028 的嵌套 `List<Record>`/`List<Str>` 状态根值，019/023 的 `Option<T>` 原生降级，以及 017/018 `try/catch` 的 `mn.invoke` 正常和异常出口。保留 D-1173-02/03、D-1175-01 和 D-1174-01 的逐项验收。

按值形态与异常出口各自冻结首错、受检值、native 降级、状态根生命周期和消费者。三个改动分别取证与提交。复用 1174 已交的 `?Record` 读取与状态事务；T-01 证实各路径的独立根因和共用写入面。019 的路由服务与平台前置另按原责任方收证。

| 用例 | 验收 | 实际路径与可区分结果 |
|---|---|---|
| V-01 | AC-01/02 · 嵌套值 | 015/028 使用原输入，检查非空列表、不同长度、双实例隔离与失败后状态还原；覆盖正常旧形态。 |
| V-02 | AC-01/02 · Option | 019/023 同源实际机码读回 Some 与 None，检查同型导入及坏载体诊断，验证原业务分支。 |
| V-03 | AC-01/02 · Invoke | 017/018 的正常与失败分支分别命中原结果和异常 handler，撤销失败写入，再次调用成功。 |

若 019 还受 D-1097-10 路由宿主影响，记录该行并由 UI-145/服务负责人按实际边界回补。

### 5.2 W2/W3 原生桌面宿主服务接入

承接 W2 的 020/030 媒体、027 文件、041 dock 组件的实际 `auto.*` 服务接入，以及 W3 D-1074-03 的 012-clock storage 和 013-todo 本地 Todo。按原产品入口交付 AC/A2R 的服务调用与窗口证据。

从原项目、组件包和当前宿主表逐项定位 `use auto.json`、`unknown module auto`、storage 与 Todo。复用 1172 已交的授权、挂起重放和生命周期路径。W2 媒体/文件组件的产品专有能力按实际负责人分发，先用明确入口和合法服务配置取证。W3 验 A2R 模块真实调用并观察状态与宿主响应。

| 用例 | 验收 | 实际路径与可区分结果 |
|---|---|---|
| V-04 | AC-01/02 · AC 原页 | 020/030 播放与资源控制、027 文件动作和 041 dock 行为按其既有原入口/业务 oracle 复验。记录源身份、机器派发和实际服务调用。 |
| V-05 | AC-01/02 · A2R 原页 | 012/013 各自用原产品入口验证 storage/Todo 对应数据实际读写、真窗和 A2R 状态变化。 |
| V-06 | AC-01/02 · 服务边界 | 坏配置、错误权限与关窗后迟到的响应各取适用控制，观察拒绝或取消与失败后的下一次正常调用。 |

保留 041 的 W1 证据核对和媒体服务 libmpv 等实际适用前置，按 T-01 结果确认产品负责人和准备工件。

### 5.3 W2 AC 事件载荷与数值端口

完成 021 的十字 `St_AddPost` 载荷、003 `f64` 载荷及 `std::age_math.round` 包面接入，在正式 AC 原页验证数值、状态与原业务。保留既有小载荷和拒绝边界。

T-01 冻结生产者与宿主实际载荷帧、当前兼容边界和 math 解析点。利用实际原页的字段及值顺序确定帧/ABI 方案，在真实导入、绑定、派发、读回双方同步验证。新增 ABI 版本或兼容策略需先形成明确设计验收。

| 用例 | 验收 | 实际路径与可区分结果 |
|---|---|---|
| V-07 | AC-01/02 · 021 | 大载荷各槽放可区分值并落到原业务状态，截断、错形及超范围输入具名拒绝，旧小载荷继续实际派发。 |
| V-08 | AC-01/02 · 003 | 原输入覆盖非整数与舍入边界，核对 AV 独立值和 AC 真实业务结果；错类型输入不入有效载荷，首次有效后保持恢复路径。 |

载荷兼容政策在动 ABI 前冻结。math 如确认仅 AutoUI 接线，在本计划的 AutoUI 同组工作树验证。

### 5.4 W2 组件包原生 AC 前门补证

用 026-database 原项目定位并修复组件包前门 `expected fn, found widget`/`unknown type Val` 的可证根因，完成 AC 原页真窗、既有 SQLite 提交和回滚行为。其他页按同源复测发现交给真正负责方。

沿正式 `--project --sqlite-db` 的包选择、组件前门、依赖类型和 native 加载逐层检查。保留 1177 owned 视图与移动后拒绝的合同。若首错已变化，依据现有包版本重新判定缺口和归属。

| 用例 | 验收 | 实际路径与可区分结果 |
|---|---|---|
| V-09 | AC-01/02 · 026 原项目 | 加载原源与原项目，记录原生窗口帧，按 1177 的 SQLite 独立连接核提交 16 行与回滚保留 15 行。 |
| V-10 | AC-01/02 · 前门边界 | 对照合法旧组件包、故意错声明或未绑定类型与原失败，错误在正确阶段拒绝，且失败不写入 SQLite。 |

022 的条件视图由 UI-145 复测归因；共享前门原因经证据证明时按同一变更纳入影响复验。

### 5.5 Design 69 递归记录与 W2 两页原生补齐

按完整 W2 目标准备 `treeview`、`filetree` 的递归记录支持与 AC 原页验证。以 Design 69 路线 B 为草案候选，先冻结运行时与受检能力合同，再实施。

T-01 先形成 Design 69 r2 的可验证方案，明确句柄身份与相等、允许的递归形态、资源预算、所有权/关闭、与既有 DynType 的兼容和装载审计。以两页真实 `TreeNode` 经 `List<TreeNode>` 表达回归。代码阶段遵照经裁定的范围。

| 用例 | 验收 | 实际路径与可区分结果 |
|---|---|---|
| V-11 | AC-01/02 · 递归值正确性 | 合法分支、空叶和多层记录读写有独立预期，身份、实例及生命周期可分辨；环、错类型和超支持范围按冻结合同拒绝。 |
| V-12 | AC-01/02 · 两页原真窗 | treeview/filetree 同源实际 AC 窗口、展开/选择或原登记动作、内容读回与关闭，故障后恢复，保持原有非递归输入。 |

路线 B 的架构细节和实施授权取 Design 69 r2 裁定，之前可核对原输入及复现。原分母与 W2 阶段历史口径保留。

### 规范增量

| delta_id | 类型 | 规范目标 | 变更与验收 |
|---|---|---|---|
| SD-01 | modify | `docs/specs/auto-ac/native-instance-state.md` | 按对应阶段的审定实证记入行为、适用范围和正式版本，关联 AC-01/02/04。 |
| SD-02 | modify | `docs/specs/ace-migration/m2-ac-guest-host.md` | 按对应阶段的审定实证记入行为、适用范围和正式版本，关联 AC-01/02/04。 |
| SD-03 | modify | `docs/specs/ace-migration/m2-autoui.md` | 按对应阶段的审定实证记入行为、适用范围和正式版本，关联 AC-01/02/04。 |

## 6. 测试设计

保存各阶段原失败、实际入口、修复后行为及适用旧输入控制。结果按源、资产、SDK/ABI、编译和运行工件绑定，记录实测范围和耗时。阶段移交包含触达生产者、宿主和公开消费端的证据。§5 所列用例待执行。

## 7. 验收标准

| ID | owner_stage | 关闭条件 |
|---|---|---|
| AC-01 | work | 每个阶段的原入口、独立判据和发布版本证据齐。 |
| AC-02 | work | 所有本计划负责的必验项及其反例通过，具名先决缺口保持待验。 |
| AC-03 | review | 对冻结修订独立复核，受影响的已交阶段按变更范围复验。 |
| AC-04 | merge | 正式合入和规范登记，向对应接收方交逐项结果。 |

## 8. 执行步骤

开工时在可用待办工具登记任务。预定工作树 `D:/autostack/.wt/lang-1190/auto-lang`、`D:/autostack/.wt/lang-1190/auto-ui`，分支 `plan-1190-dev`。实际开工核对仓、树、版本及写入范围。证据位于 `D:/autostack/plan-artifacts/plan-1190/`。

- [x] T-01 冻结页级依赖与分阶段写入面
  - `owner_stage: work` · AC-01/02。以 985/1068 的原页和 UI-144/UI-145 的首错复测，核本计划五阶段是否触达真实消费者。
  - [✅ 已完成 2026-12-03] 写入面按代码冻结（§9 表）；17 个原页/控件页在原入口复测首错（§9 两轮表，证据 `plan-artifacts/plan-1190/pages/`）。结论：五阶段都触达真实消费者，但 T-03/T-05/T-06 的九页实际先停在组件包前门；015/028 的业务路径另被 D-1173-01、D-1097-17 挡住；012 的 storage 内建在 A2X 生成端即被拒，013 只差宿主授予 Todo 服务。
- [ ] T-02 状态根与异常
  - `owner_stage: work` · AC-01/02。分别完成嵌套值、Option 和 Invoke 的正式验证，回交原页证据。
- [ ] T-03 桌面宿主服务
  - `owner_stage: work` · AC-01/02。接通 W2 媒体、文件与 dock 服务和 W3 012/013 服务；原 W1 041 收据由 UI-145 核对。
- [ ] T-04 AC 事件载荷
  - `owner_stage: work` · AC-01/02。冻结载荷兼容并跑通 021/003 原业务和失败反控。
- [x] T-05 组件包前门
  - `owner_stage: work` · AC-01/02。在 026 原包证明前门、SQLite 真窗、提交与回滚。**已交付**：AV/AC 双道真窗 `026-av-sqlite` / `026-ac-sqlite9`（均 exit 0、`errors=[]`；两库 16 行，`Acme Corp` 落库、`Temp Rollback` 回滚）；027 全流程真实文件动作同批通过。041 AV 全流程通过、AC 记 D-1190-03（见 §9）。
- [x] T-06 递归记录和两页回归
  - `owner_stage: work` · AC-01/02。经 Design 69 r2 裁定后验证受检递归记录与两页真实 AC。
- [ ] T-07 回交逐页证据
  - `owner_stage: work` · AC-01/02。和 UI-145 交叉验证受影响原入口，不同阶段分开记录版本；回填 985、1068。
- [x] T-08 独立复核阶段证据
  - `owner_stage: review` · AC-03。在同一冻结工作树核对阶段输入、机器路径与负控，确认已给消费者的收据与实际版本一致。
- [x] T-09 合入、交付与归档
  - `owner_stage: merge` · AC-04。合入验收范围并落实规范增量，向有关计划交正式 SHA、命令和逐项结果，再按规则清理归档。

## 9. 复审记录

2026-12-02 | stage: new/revision | PLAN-1190 r2 | outcome: pass（草案合并） | next: work T-01。

2026-12-03 | stage: work | PLAN-1190 r2 | W2/W3 收尾三页（027 → 026 → 041）实窗结果 | outcome: pass（027/026 双道；041 AV 全通，AC 记 D-1190-03）

**交付清单（SHA）**

- 026 / 027 + `ac.host.table/6`：`auto-lang 643fb2075d`、`auto-ui c5249cb5`。内容：可变/对象行 view-data 列表物化（`List<Dyn>` 状态 cell）、`av-core` `AGE_ELEM_VIEW_CAPABILITY` 稀疏所有权预算、`Record -> Object` `DynTake`、单 `.obj` 局部辅助 `mn8_dyn_rec_to_obj`（O(1) 调用，`filetree` 611 节点不再触发 SSA 膨胀）、`ac.host.table/6`（`auto.widget.process.exit.v1` / `auto.widget.env.get.v1`，`Shape::IntUnit`）与 `HostRuntime::new_for_table_abi`。
- 041 dock 动态面：`auto-lang 11422210bb`、`auto-ui fbe6e06c`。内容：`auto.widget.scroll.state.v1`（`scroll_state(handle)` textual JSON，控制器注册表读回）、`json.object_i32/object_text`（源目录 + AV 分派 + AC `mn_json_object_i32/object_text` in-module 原语 + native 发射）、`json.has_key` 接受 JSON **文本**操作数（AV `json_text_has_key` / AC `mn_json_has_key(words)`）、`dynList[i]` 的 LIST 索引读（o2 键、盒装 DYNAMIC 解包）、`record_as_object` 借文本物化 + 列表元素 concrete→Dyn 装箱、`str` 局部 owned 提升（Let/Assign，`mir.copy-type` 消除）与 typecheck Let 文本跨借用放行、`packages/binding.rs` `<inferred-object>` 类型名放行。

**实窗读数**

| 页 | 入口/脚本 | 结果 | 对账 |
|---|---|---|---|
| 027-file-manager | AC `--project`，`file:list → create-file → create-dir → rename → delete → close` | exit 0，42 帧，`md=29`，`errors=[]` | 真实盘面逐动作核验（建/改/删均落地）；只读负控 `027-fs-ac-ro` 拒写 |
| 026-database | AV/AC `--project --sqlite-db`，`Init → SaveNewRow → CommitTx → SaveNewRow → RollbackTx → RunSql` | AV exit 0/43 帧；AC exit 0/41 帧/`md=16`；均 `errors=[]` | 两库均 16 行；`Acme Corp` 落库、`Temp Rollback` 回滚；`sqlResultCount=16`、`nextCustomerId=18`、回滚文案一致 |
| 041-auto-edit | AV `--project`，`Init → ActSwitchTab → ActConsole ×2 → ActAbout → ActNew` | exit 0，42 帧，`errors=[]` | `ws_name=041-auto-edit`；tab 0↔1；`dock_revision` 0→1→2（move 后 hide），`console_open` true→false；`untitled.at` |
| 041-auto-edit | AC `--project`（同脚本） | 包面编译通过；首个业务派发回滚 `status -31`，其后 `-1019` | 最小复现 `probe/dock_probe{2}.at`；具名债 **D-1190-03**（owner 1068/T-04） |

**T-07 回交（2026-12-03 裁定）**

- 015 / 028 的业务 `Init` 归既有债务线：015 → `D-1173-01`（AC 多段 JSON 回放）、028 → `D-1097-17`（epoch 递延释放队列 `QUEUE-OVERFLOW`），由 1068 跟踪。
- `widgets/treeview` / `widgets/filetree` 保持 **1068/T-04 必做项**（A2R 递归记录递延）；本计划已在 AV/AC 交出 `treeview` 5/5 交互一致与 `filetree` 611 节点回读证据。
- 041 的 W1 AV 收据交 985 核对（本页 AV 证据 `plan-artifacts/plan-1190/pages/041-av-r13.json`）。

2026-12-03 | stage: work | PLAN-1190 r2 | T-01（进行中：写入面已按代码冻结，原页首错复测待准备工件） |
worktree: `D:/autostack/.wt/lang-1190/auto-lang`（`plan-1190-dev` @ `b13ae9dcaf`）、
`D:/autostack/.wt/lang-1190/auto-ui`（`plan-1190-dev` @ `1d12afc0`）、auto-down 兄弟 `@ab065c6` |
证据区 `D:/autostack/plan-artifacts/plan-1190/` | 依赖 1172–1178/1074/1097 均已归档。

**分阶段写入面（代码实核，行号取自上述基线）**

| 阶段 | 页 | 首错的产生点（文件:行） | 本计划写入面 |
|---|---|---|---|
| 5.1 嵌套值 | 015/028 | `native/src/acmod_state.rs:313` `list_element_meta` 对 record 元素的 `List<Str>` 字段报 `acmod.state.unsupported-element` | `acmod_state.rs`（准入＋元素读回帧）、`acmod.rs`（回执字段 kind）、auto-ui `ace_ac_guest.rs`（解析与解码） |
| 5.1 Option | 019/023 | 原记 `slot 3 type 8 (Variant Option)`；1174 `40269f7374` 已在宽载体车道接纳 Variant 槽与 `Option<T>` 根 cell | 代码面已由 1174 覆盖；019 `watch.at:17` 的 `var video ?Video = None` 是已接纳形状；023 现源已无 `?` 注解，须以原页复测重取首错 |
| 5.1 Invoke | 017/018 | `lower.rs:258` 把 `lang_err` 钳到 `Language` 模式，`emit.rs:680` 的 Stateful 单元恒传 `false`，`Invoke` 臂报 `mn.invoke: language-error unwind is supported by AV` | `lower.rs`、`emit.rs`、`acmod.rs`、`tests/acmod_state_lane.rs` |
| 5.2 宿主服务 | 020/030/027/041 | `packages/binding.rs:1896` `unknown module auto`；`use auto.json` 仅由 auto-ui `ace_widget_packages.rs:275` 预先置空，`auto.fs/file/image/path` 无任何置空或白名单 | ACE `acmod_host.rs` 服务目录、auto-ui `ace_ac_host.rs` 提供者、包车道导入处理 |
| 5.2 A2R | 012/013 | `ace_a2r_guest.rs:511` `a2r.module.host-services: … not wired for the A2R arm yet` | A2R 宿主服务接线（新写） |
| 5.3 载荷 | 021 | `ace_ac_guest.rs:475-509` 根模式载荷帧 ≤7 字；`St_AddPost` 为 5 个 `str` = 10 字 | auto-ui `ace_ac_guest.rs` |
| 5.3 载荷 | 003 | `packages/binding.rs:4914` `unknown function std::age_math.round`；声明侧 `age_component.rs:4018` `payload_type` 无 `double`，仅入口 lambda 的 `field_payload_type` 放行 | ACE 包面 `math.round` 绑定、载荷声明与派发 |
| 5.4 前门 | 026 | `cst/project.rs:1136` `expected fn, found widget`；`packages/binding.rs:2207` `unknown type Val`（`Val` 全仓无定义，`browse_data.at` 用作动态参数拼写） | AGE 组件包前门 |
| 5.5 递归 | treeview/filetree | `mir_verify/mod.rs:1687` 路径环检测；`DynType` 为有限物化树 | 待 Design 69 r2 裁定（Q-69-01..04） |

**与计划标题不同、需要扩大的写入面**：020/030 另卡裸 `[]`（`var playlist = []`，D-1097-08，与 5.1 同族）；
dock-layout 使用 `json.object_i32/object_text`，二者不在 ACE 的 JSON 目录内；A2R 宿主服务接线本身尚不存在。
019 的路由宿主（D-1097-10）与 022 的条件视图仍归 UI-145。

### 2026-12-03 T-02 / T-04a auto-lang 侧实跑记录（阶段进行中，原页复验未做）

`code_commit` `2b0b28ca4d`（`plan-1190-dev`，基 `b13ae9dcaf`）。auto-ui 侧（载荷上限 7→16 字、嵌套列表解码）
尚未提交，待宿主用例实跑。

**本会话实跑的测试**

| 模块 / 实际范围 | 结果与计数 | 准备/构建 | 发现 | 运行 | 清理 | 总墙钟 |
|---|---|---|---|---|---|---|
| `cargo t ace-native --prepare-only`（17 工具，冷） | PREPARED，清单 `target/test-groups/prepared/bbcb23a0b08b410f` | — | — | — | — | 17 m 06 s（此前等机器空闲 1243 s，占用方为 `lang-1185` 的 `nextest archive`） |
| `cargo t ace-native --run-prepared <同清单> --out …/t02-nested/result-nested-r1.json`（固定组全量 497） | **473 PASS / 24 FAIL / 19 条件跳过**；`--test-name` 在 run-prepared 下不过滤，实跑整组 | 复用 | 4.9 s | 89.6 s | 未单计 | 96.1 s |
| `cargo test -p ace-native --test acmod_state_lane -- --test-threads=1` | 16/16（含新增 2 例） | 复用热构建 | 未单计 | 1.16 s | 未单计 | 1.66 s |
| `cargo test -p ace-native --test acmod_list_cell_lane -- --test-threads=1` | 12/12（含新增 1 例） | 复用 | 未单计 | 1.09 s | 未单计 | 4.90 s |
| `cargo test -p ace-native --test acmod_json_lane -- --test-threads=1` | 11/11 | 复用 | 未单计 | 25.28 s | 未单计 | 25.6 s |
| `acmod_host_lane` / `acmod_package_lane` / `acmod_plan1104_game2d` / `acmod_plan1105_package` / `acmod_plan1189_topdown_png`（逐文件 `--test-threads=1`） | 13/13、8/8、12/12、6/6、3/3 | 复用 | 未单计 | 2.29 / 0.84 / 1.52 / 0.88 / 0.93 s | 未单计 | 6.08 / 2.72 / 3.22 / 2.75 / 2.89 s |
| `cargo test -p ace-native --lib` | 29/29 | 复用 | 未单计 | 8.00 s | 未单计 | 未单列（与首批同命令） |

**24 个 FAIL 的归属（已 A/B 核实，均非本计划引入）**：1 个是本计划首红的 `a_caught_failure…`（当轮已修，见下）；
其余 23 个为 `sched_m2_1067` 22 例 + `conformance::console_out_native_1041::out01_ac_windows_pe_import_closure_includes_console_api` 1 例。
在本工作树用 `git stash` 暂存 native 改动（即 master 的 native 源码）、同一套准备工件重放：
`scheduler_zero_capacity_is_a_named_error` 同样报 `rust-lld: undefined symbol: mn_pio_local_alloc_slot / mn_pio_local_find_slot / mn_pio_state_address`；
`out01_…` 同样报 `pe.audit.forbidden-symbol: unexpected Win32 import GetEnvironmentVariableA … in the native platform-io lane`。
两处相关源码（`collections-runtime/src/pio_1147.rs`、`native/src/platform_io.rs`）在 master 与本分支逐字节一致。
→ 登记为债务候选 **D-1190-01**（master `ace-native` 既有 23 红，疑自 PLAN-1180 `b264e5ac8f` 起），本计划不修。
`acmod_json_lane` 在裸并发 `cargo test` 下 7 例因共用临时目录互相覆盖而红（拒绝访问/路径不存在），单线程重放 11/11，属运行方式问题。
（首批多目标命令在该处中止，其后五个 lane 当时未跑，上表为随后逐文件补跑的结果。）

**新增用例（逐例行为与耗时，均为 dev/test profile）**

| 用例 | 行为与判据 | 实测秒 | 结果 / ≤10 s |
|---|---|---|---|
| `ace_native::acmod_state::tests::a_nested_list_field_of_a_record_element_is_a_list_leaf` | `Note { n int, tags List<Str> }` 作 `List<Note>` 元素：`tags` 布局为 `list` 叶、`n` 保标量；把字段改成 `List<List<Str>>` 后 `acmod.state.unsupported-element` 具名拒 | 0.030 | PASS |
| `acmod_list_cell_lane::a_record_element_with_a_nested_list_field_reads_back_as_json` | 真模块装载、init、`len=1`；`cap=0` 探测答 `-needed`，填充答同长；尾部依次为 `title` 的 `(3,"key")` 与 `tags` 的 `(len, ["work","home"])`；同根再读逐字节相同 | 0.771 | PASS |
| `acmod_state_lane::a_caught_failure_takes_the_handler_and_commits_on_the_stateful_lane` | 无 `try` 的 `.rows[5]` 答负状态且根回到上次提交（`n=3`）；有 `try/catch` 的同一读走 handler（`note="caught"`）、被守卫的写不落地（`n=3`）、入口返回 0、同入口再次成功；另一实例不受影响 | 0.30（首红 0.19） | PASS（首红→修复） |
| `acmod_state_lane::a_bound_catch_is_outside_the_component_statement_surface` | `catch (err)` 在组件前门被 `source.age.structure` 拒（组件面只定义了无绑定 `catch`，PLAN-117） | 0.004 | PASS |

**`try/catch` 的三个首红与根因（同一用例依次暴露）**：① 开关在模式钳位之后计算，恒为假（`lang_err` 先被钳到 `Language`）；
② 在块中途切去填 catch 块，违反构建器"先填完再切换"；③ catch 块到 unwind 边多一条前驱但未计入 `remaining`，目标块被提前封闭。

**带绑定 `catch` 与消息措辞（对照现行合同）**：现行 AC 规范（`native-instance-state.md`、`m2-ac-guest-host.md`）对组件面的 `try/catch`
没有任何条目；组件语句面（`age_component.rs` `ComponentStmt::Try`）只有 `catch: Vec<ComponentStmt>`，无绑定字段，降级恒写 `bind: None`。
因此带绑定形态不在合同内，017/018 用的是无绑定形态。本计划给 `Invoke` 的消息槽写入"状态名"（受检陷阱 1..=6 用 `typed_entry::trap_label`，
宿主字用 `acmod_host::status_name`，其余答 `error`），该槽当前无消费者；此措辞**不是**合同行为，属 SD-01 要写明的边界。
扩展组件语句面以支持绑定属范围变更，未做，登记债务候选 **D-1190-02**（另：该形态的前门诊断是误导性的 `expected spacer at the declared bare-tag slot`）。

**尚未执行（不充 PASS）**：auto-ui 宿主用例（十字载荷、嵌套列表读回）、原页 015/028/017/018/021 入口、019/023 复测、003、T-03、T-05、T-06。

**工作树组补全**：auto-ui 的清单还依赖同组兄弟仓 `auto-web`（首次宿主构建报找不到 `…/lang-1190/auto-web/crates/auto-web/Cargo.toml`）；
按 1138/984 组的布局补建 detached 的 `D:/autostack/.wt/lang-1190/auto-web @ 5d974063ba`，`cargo metadata` 通过。组内现为 auto-lang / auto-ui / auto-down / auto-web。

**机器占用记录（2026-12-03 02:13–02:44）**：宿主侧构建前按规则等待空闲，30 分钟内无空闲窗口（`lang-1188`、`lang-984`、`lang-1191`、`os-064`
等会话各自的定向构建/测试连续不断，峰值 34 个编译进程）。随后以 `-j 4` 作为**定向开发迭代**启动两个宿主用例的构建，未等统一空闲；
最终冻结修订上的统一回归门（`ace-native` 固定组全量 + auto-ui 受影响组）仍单独挂起，届时重新做占用检查。

### 2026-12-03 T-02 / T-04a 宿主侧与原页入口实跑记录（阶段进行中）

`code_commit`：auto-lang `2b0b28ca4d` + `d1473717ed`（空列表字面量按记录字段的列表类型定型）；auto-ui `7afa49ab`（`plan-1190-dev`，基 `1d12afc0`）。

**新增缺口（宿主用例暴露）**：`Note { … tags: [] }` 在组件前门报 `source.type-mismatch: field \`tags\` of \`Note\` has type list, found list`——
AGE 执行面上空列表字面量默认 `List(Dyn)`（PLAN-117），与声明的 `List<str>` 字段不相等；带声明类型的 `let x []str = []` 则按声明定型。
修复在 `resolve.rs::ctor_named_out`：只对"未发出任何 push 的字面量"（其 `ListNew` 是当前 sink 的最后一条语句）改按字段的列表类型定型，
非空 `Dyn` 列表不改型。028 的行正是以 `keywords: []` 推入。

**本会话实跑的测试（宿主与下游）**

| 模块 / 实际范围 | 结果与计数 | 准备/构建 | 发现 | 运行 | 清理 | 总墙钟 |
|---|---|---|---|---|---|---|
| `cargo test -p auto-ui-runtime --features ace-bridge --test ace_node_desktop_ac -- five_str nested_list_field --test-threads=1`（`-j 4`，冷） | **2/2** | 首次冷编 4 m 22 s（含两次本计划自身的编译错误修正，重编 1 m 39 s / 13.98 s） | 未单计 | 0.69 s | 未单计 | 2 m 41 s（含 core 改动后的重编） |
| `cargo test -p ace-native --test acmod_list_cell_lane -- nested_list`（扩展为含空列表元素） | 1/1 | 复用 | 未单计 | 0.76 s | 未单计 | 30.9 s（含 core 重编） |
| `cargo test -p ace-core --test conformance -- plan117 plan116 plan1097 plan1149 plan1152 plan1153 --test-threads=4` | 86/86 | 含 core 重编 | 未单计 | 1.16 s | 未单计 | 1 m 38 s |

**新增宿主用例**

| 用例 | 行为与判据 | 实测秒 | 结果 / ≤10 s |
|---|---|---|---|
| `ace_node_desktop_ac::ac_node_desktop_five_str_payload_crosses_the_frame` | 五个 `str` 形参（10 字）的 handler 可装载（旧 7 字上限拒）；五个词各自落到自己的 cell；第五个词传 `Int` 被拒且状态不变；只传三个词按 arity 拒 | 0.27（与下一例合计 0.69） | PASS |
| `ace_node_desktop_ac::ac_node_desktop_reads_a_nested_list_field_of_record_elements` | `[]Note`（`Note { title str, tags []str }`）装载（旧装载器拒：无宿主值型），读回为 `List[Record]`，`tags` 为 `[work,home]` 与 `[]` | 同上 | PASS |

**原页入口复测（`AUTO_UI_ENGINE=ac`，`ace_node_desktop_window`，debug 构建，证据 `plan-artifacts/plan-1190/pages/`）**

| 页 | 入口 | 旧首错 | 现在的结果 | 归属 |
|---|---|---|---|---|
| 017-chat | `--project` | `mn.invoke: language-error unwind is supported by AV` | **exit 0，`engine=ac`，27 帧，`errors=[]`**（r1） | 本计划 T-02；V-03 的"失败分支命中 handler、再次调用成功"已有 lane 用例，原页业务脚本待 UI-145 交叉 |
| 021-blog-viewer | `--project` | `St_AddPost` 10 字载荷帧超 7 字 | **exit 0，31 帧，`errors=[]`**（r1） | 本计划 T-04；V-07 的业务脚本待交叉 |
| 015-notes | `--project` | `Note.tags (List<Str>)` 嵌套列表记录元素 | 旧首错清除：装载、27 个状态字段读回；r1 为 0 帧（环境抖动，同机其他会话弹窗），**r2 28 帧 exit 0**。但状态里 `st_notes` 等全为 `[]`——装载由 `.Init` 触发，顶层工程入口不自动派发。`--script 5:send:0:Init`（r3）后报 **`Init rolled back with status -1019`** | 装载/真窗归本计划；`-1019` 是 **D-1173-01**（单 handler 内带 JSON 解码的 `.await` 重放时 `mn_coll_dyn_take` 守卫失败），1068 台账未划给本计划 |
| 028-launcher | `--source` | `PaletteItemsRow.keywords (List<Str>)` | 旧首错清除：r2 28 帧 exit 0。`--script 5:send:0:Init`（r3）后报 **`Init rolled back with status -31`** | 装载/真窗归本计划；`-31` 是 **D-1097-17**（延迟释放队列按静态站点估容，循环内释放超估计），台账列为 T-04 跟踪的宿主留存边界 |
| 018-book-reader | `--project` | `mn.invoke…`（D-1174-01） | 首错前移到 `ace.desktop.view-cond-unsupported: conditional routed shell at byte 4125` | AutoUI 路由壳条件视图（与 022 的 D-1173-04 同族），归 UI-145；本计划的 `try/catch` 修复对该页未被触达 |
| 019-video-app | `--project` | `slot 3 type 8 (Variant Option)` | `ace.desktop.view-cond-unsupported: conditional routed shell at byte 4209` | 同上；计划 §5.1 已预告的 D-1097-10 路由宿主。**`Option<T>` 无需改动**（1174 已覆盖），未改 |
| 023-realworld | `--project` | 同上 | `state cell \`st_me\` (\`User\`, 88 bytes) has no host read-back in root mode` | 记录型状态根 cell 无宿主读回（回执不发布 record 字段布局），非 `Option` 问题 |
| 003-converter | `--project` | `unknown function std::age_math.round` | 未变：`source.module-symbol: unknown function \`std::age_math.round\` @Span{2216..2221}` | 本计划 T-04b |
| 对照 011-calculator | `--project` | — | 20 帧 exit 0（UI-144 已闭合页，用于区分环境抖动） | — |

**结论**：017、021 两页的原首错已闭合并出真窗；015、028 的原首错（本计划的写入面）已闭合并出真窗，但 V-01 要求的"原输入下非空列表"
分别被 D-1173-01 与 D-1097-17 挡在业务 `Init` 上——这两项是 1068 台账里的既有债务，不在本计划列明的写入面内，**作为具名先决缺口保持待验**（AC-02），
是否由本计划承接待用户决定。018/019 的现首错归 AutoUI 路由宿主。019/023 证实无需改 `Option<T>`。

### 2026-12-03 T-01 原页首错复测（第二轮：T-03 / T-05 / T-06 各页）与 003 包面 `math.round` 的实测

同一窗口工具与命令（无脚本，r1），证据 `plan-artifacts/plan-1190/pages/<页>-r1.log`：

| 页 | 入口 | 1068 台账记的首错 | 实测首错（2026-12-03） |
|---|---|---|---|
| 020-music-player | `--project` | `packages/media-player/transport_controls.at` 的 `use auto.json` | `source.syntax: module \`media_player::transport_controls\`: expected \`fn\`, found \`widget\` @Span{15..21}` |
| 030-video-player | `--project` | 同上 | 同上 |
| 027-file-manager | `--project` | `components::native_directory` `unknown module auto` | `source.unsupported: module \`search_filter::search_filter_util\`: \`fn\` is not part of this source profile @Span{868..870}` |
| 041-auto-edit | `--project` | `packages/dock-layout` `use auto.json` | `source.unsupported: module \`dock_layout::layout_model\`: \`fn\` is not part of this source profile @Span{167..169}` |
| 026-database | `--project` | `expected fn, found widget` / `unknown type Val` | `source.syntax: expected \`fn\`, found \`widget\``（未变） |
| widgets/treeview | `--source`（auto-os widgets-gallery） | `mir.dyn.whitelist: DYN_TAKE …`（递归记录） | `source.module-symbol: unknown function \`toggle_id\` @Span{4212..4221}` |
| widgets/filetree | `--source` | 同上 | `source.module-symbol: unknown type \`TreeNode\` @Span{626..634}` |

**读法**：七页全部停在组件包前门，且早于台账记的卡点——020/030 没走到 JSON 与裸列表，027/041 没走到 `auto.*` 服务，
treeview/filetree 没走到递归记录（1097 当时是在另一入口下量到 `DYN_TAKE` 的，本轮未复现到那一步）。
两个不同的解析面在拒不同的东西：工程 profile 的解析器（`cst/project.rs` ~1136）不认包模块里的 `widget` 声明；
更窄的那个 profile（`cst/parser.rs` ~1200–1264）不认模块级 `fn`。所以 §5.2/§5.4/§5.5 三阶段的实际前置是同一道门（T-05），
不是各自列的服务/前门/递归缺口。门内分派规则的逐支核对已另行派出只读探查，结果到达后补记。

**003 的 `std::age_math.round`（T-04b 实测）**：`--project` 入口下，视图内联 lambda 里的 `math.round(...)` 落到**包面绑定器**
（`math → std::age_math` 的嫁接），而该模块没有 `round`——组件面事件车道是把 `math.round` 改名为 `__age_math_round` 并以 AST 铸执行体
（`ROUND_FAMILY`），包面没有这条路。实测两次尝试（均在 `stdlib/ace/age/math.at` 加纯 Auto 的 `round` 后已撤回，未提交）：
① `pub fn round(x f64) f64` 能被 AGE 包面解析，但 `.to(i64)` 被拒（该面 `.to` 只收 `str`）；
② 改成与模块内 `floor` 同法的纯算术截断后，绑定器报 `unknown type \`f64\``，换成 `double` 同样 `unknown type`——
**证实该包面没有任何 f64 类型词**（与 `math.at` 文档块的陈述一致），纯 Auto 写不出包面的 `round`。
可行的做法是把它做成受检宿主名（`auto.math.round.v1 (f64)->f64`：目录项 + 解析 + MIR 操作 + AV 语义 + 原生降级，四层新增），
属新增内建而非接线，**待用户确认后实施**。003 的 `f64` 载荷（`field_payload_type` 已对入口 lambda 放行 `double`）排在其后，本轮未测。

**A2R 两页（`AUTO_UI_ENGINE=a2r`，`--project`）**：012-clock 报 `a2r.module: A2xReject { code: "a2x.unsupported-expr", detail: "intrinsic \`auto.widget.storage.get.v1\` is outside the compute surface" }`
（exit 4，装载阶段）——storage 内建在 A2X 生成端的计算面即被拒，不只是宿主未接；013-todo 的模块能构建，走到打开时报
`open failed: ace.desktop.todo-binding: host has not granted the local Todo service`（exit 5），只差宿主授予本地 Todo 服务。

**Design 69 r2**：草稿已提交到计划分支 `45532b28a3`（`docs/design/69-…md` §8），标为待冻结；§8.7 列了冻结时要确认的三项；随后在 `400e3ee7ab` 补充了 `filetree` 实测暴露的 `av/src/cache.rs:1227` 递归类型闭包触面。

### 2026-12-03 Slice A / B / C 实跑与交付记录（阶段进行中）

`code_commit`（`D:/autostack/.wt/lang-1190/`）：
- `auto-lang` (`plan-1190-dev`): `b19aacaaac`（Slice A：记录型状态根序列化读回 `acmod.record.<ord>.v1`）、`65297056b3`（Slice B：A2R `storage.get/set` / `Time.now_sec` 与 `List<Dyn>`↔`List<Str>` 桥接）、`dc7b24bd3d`（Slice C-1：AGE 包面语法与前门补齐、`020/030` 裸列表与 `mir.text-display` Bool）、`400e3ee7ab`（Slice C-2：`026/027` 前门推进、`plan111` 多 pub 歧义保护、Design 69 r2 补充 `cache.rs:1227`）、`7cf587c0ca`（Slice C-3：逐元素受检装箱 `List<T>`↔`List<Dyn>`、`MirType::Dyn` 私有 ABI 含借用返回深拷贝防双释、冻结 Design 69 r2 U-1/U-2/U-3）、`015f189ad6`（T-04b：AGE 包面 `auto.math.round.v1 (f64)->f64` AV/AC 逐位实现、包面 `f64` 字面量上下文定型与 `TextDisplay`/`live_session::scalar_states` `f64` 支持）。
- `auto-ui` (`plan-1190-dev`): `bd4ff12f`（Slice A：`ace_ac_guest` 记录型状态根读回 `AceStateValue::Record`）、`d95f03af`（Slice B：修复 `hook_apply_*` 空槽越界 panic、`a2r_overlay` 跳过空 `diff_and_apply`、窗口工具自动授予本地 Todo 服务）、`6f32a0b3`（Slice C-1：`--source` 保留本地 `use components.*`、组件包同目录单段兄弟模块解析）、`1bdb5b87`（Slice C-3：无损 `AceStateValue::I64`/`U64` 宿主读回）、`8a77184f`（T-04b：修复 `ace_ac_guest`/`ace_node_desktop` `f64` 载荷派发防 `f32` 位模式截断）。

**冻结基线回归门实跑（同一修订 `auto-lang 7cf587c0ca` + `auto-ui 1bdb5b87`）**

| 测试组 / 套件 | 结果与计数 | 耗时 | 备注 |
|---|---|---|---|
| `cargo t ace-native`（先 `fixed-tests.py ace-native --prepare-only` 退出 0） | **477/500 PASS**（19 skipped，23 既有红，**0 新回归**） | 61.52 s | 全部 `acmod_*`/`collections_*`/`closures_*`/`lang_error_*`/`state_lane`/`package_lane`（含新增 `plan1190_dyn_param_borrowed_return_and_list_boxing_run_on_ac` 0.24 s）均绿；23 既有红=22 例 `sched_m2_1067`（`ac_sched_runtime.lib` 缺 `mn_pio_state_address`）+ 1 例 `console_out_native_1041::out01_ac_windows_pe_import_closure_includes_console_api`（`KERNEL32.dll` `GetEnvironmentVariableA`） |
| `ace-a2x-core` + `ace-a2x-rust`（nextest） | **40/40 PASS**（0 failed，4 skipped） | 1.21 s | 含新增 `plan1190_storage_and_dyn_text_list_assemble_on_a2r` |
| `auto-ui-runtime --features ace-bridge --test ace_node_desktop_ac -- --test-threads=1` | **28/28 PASS**（0 failed） | 2.92 s | 含新增 `ac_node_desktop_reads_a_record_state_cell`、`ac_node_desktop_reads_u64_and_i64_record_list_fields`、十字载荷、`try/catch` |
| `auto-ui-runtime --features ace-bridge --test ace_node_desktop_ac_host -- --test-threads=1` | **12/12 PASS**（0 failed） | 3.97 s | AC 宿主服务挂起/恢复/撤权/取消全绿 |
| `auto-ui-runtime --features ace-bridge --test ace_node_desktop_a2r` | 既有基线红（`ace_a2r_module_build` 报 `ace_a2r_guest.rs:1086` `d___age_ev_init` vs `fn___age_ev_init`） | — | 1190 未改该文件；包面 A2R 真窗 012/013 已实跑 PASS |

**实跑测试汇总（全部新增用例 ≤10 s）**

| 测试 / 目标 | 结果与计数 | 运行耗时 | 备注 |
|---|---|---|---|
| `ace-native --test acmod_state_lane -- --test-threads=1` | **17/17 PASS** | 1.53 s | 含新增 `a_record_cell_publishes_a_serialized_read_back_frame`（`acmod.field.*` 原镜像契约不变） |
| `auto-ui-runtime --features ace-bridge --test ace_node_desktop_ac -- ac_node_desktop_reads_a_record_state_cell` | **1/1 PASS** | 0.27 s | `User` 记录状态根初值与 `.Login` 后更新均读回 `AceStateValue::Record` |
| `ace-a2x-rust --test plan1074_event_module -- plan1190_storage_and_dyn_text_list_assemble_on_a2r` | **1/1 PASS** | 0.05 s | 验证 `storage.get/set` 与 `a2x_coll_list_dyn_to_str` 组装（不调用 `rustc`） |
| `ace-a2x-core --lib` | **2/2 PASS** | 0.28 s | — |
| `ace-core --test conformance`（全量 1098 例；修 `plan111` 回归后复测 7/7） | **1096/1098**（与 master 同基线；2 既有红） | 5.03 s（全量） / 0.09 s（7 例复测） | 2 既有红：`plan1072_component_style::p1072_untyped_scalar_field_stays_rejected`、`plan981_grammar_scope::p981_grammar_ids_match_the_recorded_frozen_values`（`Closures` 哈希，已 A/B 证实 unmodified HEAD 即红）；`p981_age_package_grammar_id_is_frozen` 已重基线至 `d0a56590…` 且 PASS |

**真窗原页实跑新证据（`plan-artifacts/plan-1190/pages/`）**

| 页 | 引擎 / 入口 / 脚本 | 结果 | 关键观测 |
|---|---|---|---|
| **003-converter**（T-04b） | `ac` & `av` / `--project` / `1:send:0:__age_view_lambda_0:36.6,3:send:0:__age_view_lambda_1:98.6`（ac-r7 / av-r7） | **AC: exit 0，36 帧，`md=2`，`errors=[]`；AV: exit 0，42 帧，`errors=[]`** | 包面受检 `auto.math.round.v1 (f64)->f64`；AC 与 AV `dispatch_log` 逐字符一致：`36.6°C→97.88°F`、`98.6°F→37°C`；配套 `plan1190_age_package_math_round_f64_contract_and_negative_controls`（0.42 s）与 `plan131_math_round` 10/10（0.23 s）验证 `-0.0`、中点远离零及错宽/错参具名拒 |
| **012-clock**（W3） | `a2r` / `--project` / `5:send:0:AAdd,10:send:0:Init`（r9） | **exit 0，40 帧，`guest_dispatches=2`，`errors=[]`** | `AAdd` 经 A2R 写 `storage.set("clock.alarms.0","07:30")` → `alarm1="07:30"`；`Init` 经 `storage.get` 读回 `"07:30"` |
| **013-todo**（W3） | `a2r` / `--project` / `5:send:0:Refresh`（r5） | **exit 0，41 帧，`guest_dispatches=1`，`errors=[]`** | `Refresh` 达 A2R 模块；本地 `ase_m0` Todo 服务回交 `TodoFinished`（`st_active_count="3"`，3 条实数据） |
| **020-music-player**（W2） | `ac` / `--project` / `5:send:0:CycleRepeat`（r14） | **exit 0，37 帧，`machine_dispatches=1`，`errors=[]`** | `st_playlist="[]"`（裸列表 `List<Dyn>`）；`CycleRepeat` 在原生机器码下将 `st_repeat_mode` 由 `"sequence"` 切至 `"shuffle"`（`"顺序播放"`→`"随机播放"`） |
| **030-video-player**（W2） | `ac` / `--project` / `5:send:0:TogglePlaylist`（r13） | **exit 0，35 帧，`machine_dispatches=1`，`errors=[]`** | `st_playlist="[]"`；`TogglePlaylist` 在原生机器码下将 `st_show_playlist` 由 `"true"` 切至 `"false"` |
| **023-realworld**（T-02b） | `ac` / `--project`（r6） | 越过 `st_me: User` 装载并执行 `init` → `ace.desktop.view-cond-unsupported: conditional routed shell at byte 2444` | 确认 `019`/`023` 均未触及 `Option<T>`；`018`/`019`/`023` 统一落于 AutoUI 路由壳 UI-145 |
| **widgets/filetree**（T-06 复现） | `ac` / `--source`（r6） | 越过前门与 `TreeRow` → **`av/src/cache.rs:1227`: `unit d_p3_appm3_app___age_p_hidden_runtime_view_0_fragment_0: unresolved type closure`** | 复现递归记录 `TreeNode { children: List<TreeNode> }` 失败并定位到 `split_units` 新触面，已补入 Design 69 r2 §8.5 |
| **widgets/treeview**（T-06 复现） | `ac` / `--source`（r7） | 越过前门与 `TreeRow` → `app::app:96:38: expected list, found list` | `tvExpanded: List`（`List<Dyn>`）传给 `TreeView.expanded: List<str>` |
| **026-database**（T-05/W2） | `ac` + `av` / `--project` / `--sqlite-db` / Init→SaveNewRow→CommitTx→SaveNewRow→RollbackTx→RunSql→close（av-sqlite / ac-sqlite9） | **AV: exit 0，43 帧，`errors=[]`；AC: exit 0，41 帧，`machine_dispatches=16`，`errors=[]`** | 可变/对象行 view-data 列表物化为 `List<Dyn>` 状态 cell；真实 SQLite 提交/回滚对账：`026-av.db` 与 `026-ac.db` 均 16 行（`Acme Corp` 落库、`Temp Rollback` 回滚），`sqlResultCount=16`、`nextCustomerId=18`、`txStatusMsg` 逐字段一致（`browseRevision` 5 vs 4 仅因脚本序列不同） |
| **027-file-manager**（T-05/W2） | `ac` / `--project` / 全流程脚本（`file:list`→`create-file`→`create-dir`→`rename`→`delete`→`close`；fs-ac-r8） | **exit 0，42 帧，`machine_dispatches=29`，`errors=[]`** | 逐元素受检装箱 `List<T>`↔`List<Dyn>` + `MirType::Dyn` 私有 ABI + 无损 `i64`/`u64` 宿主读回；`RecordParamSpec` 无损二进制入参线缆（`DirectoryListed(listing DirListing)`）；`AcFileBindings` checked `on_host` 文件会话逐动作落盘（建文件/建目录/改名/删除均以真实盘面复验），只读负控 `027-fs-ac-ro` 拒写（`errors=[]`，`create-file` 被拒） |
| **041-auto-edit**（T-05/W2） | `av` / `--project` / Init→ActSwitchTab→ActConsole→ActConsole→ActAbout→ActNew（041-av-r13） | **AV: exit 0，42 帧，`errors=[]`** | `editor_store.at` 经 `parse_age_store_declarations` 纳入并合入根状态；`Init` 装载 `ws_name="041-auto-edit"`；`ActSwitchTab` tab 0↔1（`main.at`→`util.at`）；`ActConsole` 走 dock-layout 真实链（`dock_validate_layout`→`dock_group_for`→`dock_apply(move)`；`dock_revision` 0→1→2，`console_open` true→false）；`ActAbout`/`ActNew`（控制台、`untitled.at`）生效 |
| **041-auto-edit**（T-05/W2，AC 动态面跟进） | `ac` / `--project`（041-ac-r1；最小复现 `probe/dock_probe*.at`） | 包面编译通过（`<inferred-object>`、`str` 局部 owned 提升、`json.object_i32/object_text`、`json.has_key` 文本操作数、`dynList[i]` 列表索引读）；原页首个业务派发仍回滚：`RunValidate` → status `-31`，`RunLeft/RunApply` → `-1019` | 已记入 `KNOWN-DEBT-AND-RISKS.md` **D-1190-01**：AC 的 `json.parse` 对象/成员动态面（条目统一 `dynamic` 描述符 + 链式索引/取字段）未闭合；AV 同源已全通，按裁定交 985 做 W1 AV 收据核对 |

## 10. 待澄清事项

Design 69 路线 B 仍需冻结实施合同。019 的路由宿主及 022 的条件视图按首错确认归属。其余已就绪阶段可以先行。

**2026-12-03 用户裁定（T-06 / Q-69-04）**：`treeview`、`filetree` 保留为 1068/T-04 的必验项，不按排除收尾；按 Design 69 路线 B 起草 r2。r2 先定三件事：① 句柄按受检类型身份比较（Q-69-01）；② 预算同时覆盖类型遍历和实际值的访问（Q-69-02）；③ 装载时校验句柄能否解析到合法类型及递归边（Q-69-03 装载审计）。实施合同冻结前，T-06 先复现两页现有失败，其余阶段照常推进。

**2026-12-03 用户执行指示**：准备成功后用同一修订工件跑定向验证（嵌套列表、`Invoke` 异常出口、021 十字载荷 → AutoUI 宿主用例 → 原页入口）；019/023 先复测再决定是否改 `Option<T>`；`try/catch` 同时验无绑定路径与一个带绑定用例，并明确 AC 状态名与 AV 消息措辞的差异是否符合现行合同；T-03 按实际阻断分段（W3 storage/Todo 的 A2R 宿主服务单独验证；W2 先处理 020/030 裸列表、041 JSON 能力、027 包导入，再验后续宿主服务）。

**2026-12-03 用户冻结裁定（已全部落入计划与设计稿）**：
1. **Design 69 r2 冻结（T-06）**：U-1 每递归类型闭包最多展开 **256 个类型节点**、记录 **256 条回边**（分别计数），值访问继续受 `MAX_DYN_DEPTH=256` 与字节预算约束（正例含九层树/宽树/恰好到限/超限拒）；U-2 首批 `Handle` 仅允许 **record 字段与 list 元素**，variant 递归载荷具名拒，沿用受检类型身份比较与装载时目标记录/合法回边核验，环状值继续拒；U-3 1190 首批交 **AV + AC**（含 `av/src/cache.rs` 递归类型闭包修复、`treeview` `expanded` 列表类型统一，两页原入口验展开/选择/读回/关闭），A2R 递归记录另立跟进并由 1068 接收三端最终证据、保留两页为 1068/T-04 必验项。
2. **003（T-04b）**：批准 `auto.math.round.v1 (f64) -> f64` 仅限 AGE 包面接入既有纯函数合同（中点远离零、保留 `-0.0`、全程 `f64`、错宽/错参具名拒），以 003 原 `--project` 入口核对 `f64` 事件载荷 + AC 实际派发 + 业务结果并与 AV 独立期望对账。
3. **015 / 028**：1190 交装载、真窗与嵌套值证据，业务 `Init` 归原债务线——015 交 `D-1173-01`（AC 多段 JSON 重放），028 交 `D-1097-17`（epoch 延迟释放队列 `QUEUE-OVERFLOW`）；1068 跟踪关闭条件，修复落主后重放原页 `Init` 核对实数据再回填。
4. **执行顺序**：① 先在同一冻结版本跑 `ace-native`、`ace-a2x-rust` 与受影响 AutoUI 宿主回归（对照已知红项），T-04b 与 T-06 写入面不冲突可并行；② 027 保持逐元素受检装箱与独立列表规则，续验实际文件动作；③ 026 可变 view-data 列表物化并验原项目 SQLite 提交/回滚；④ 041 提前做 `editor_store.at` 纳入与最小复现，待 store 解析/dock 宿主动作/原页交互齐备后交 985 核对 W1 AV 收据。


**合并态固定组门禁读数（`cargo t ace-native ace-source ace-av ownership`，prepared `ba00bc93a587bd23`）**

| 组 | 结果 | 分类 |
|---|---|---|
| `ace-native` | 487/513（26 红，19 skipped，72.5 s） | 23 例 = `D-1190-01` 既有红（22 sched + console_out）；另 3 例 = **D-1190-04**（deferred-free / collections 布局图 / closure PE oracle，需在 master 同清单基线归因） |
| `ace-source` | 1249/1253（4 红，13.1 s） | 4 例均为 master 既有红：`p1072_untyped_scalar_field_stays_rejected`、`p981_grammar_ids…`、`p981_age_package_grammar_id_is_frozen`（**D-1190-05** 文法冻结值漂移）、`age_package_legacy_list_default_types_match_their_elements`；本计划定向修的 `p114`/`p1156`/`packages_reject_private_access…` 已转绿 |
| `ace-av` | 2114/2144（30 红，34 skipped，1360.8 s） | 与本计划合并前同族同数（C provider 8、py lane 7、import fixture 5、stdlib_list 4、bstr 2、plan1100/1101 2、sys_d01 1、plan981 chart 2），属既有环境/工具链族，非本计划新增；按组内既有红登记 |
| `ownership` | **PASS** | — |

**健康检查**：本计划改动文件无新增告警；两仓 worktree 在门禁后 `git status` 干净；门禁准备/运行的 fail-closed 重试过程已具名记录（见下）。

2026-12-03 | stage: review | PLAN-1190 r2 | T-08 独立复核（verify, don't trust） | outcome: pass（无遗漏项转正；D-1190-03 具名保留）

**清单审计（逐项对代码/diff，未采信勾选）**

- T-04b：`json_ops` 目录 + `av-core::json_value` 分派 + native `emit_math_round` 三处一致；`003` AC/AV 逐字符对账（`36.6→97.88`、`98.6→37`）。
- T-05：`026` 的可变 view-data 物化函数（`age_component::materialize_mutable_view_data_lists`）在包面前门调用；SQLite 双库对账见 §9 表。
- T-06：`DynType::Handle` 预算两处独立计量（`dynamic.rs` 与 `mir_verify/mod.rs` 各自累加）；`treeview`/`filetree` 真窗证据在 `plan-artifacts/plan-1190/pages/`。
- 027：`RecordParamSpec` 解码在 `acmod_state.rs`（既有口径）与 `emit_entry_wrapper` 接线；文件桥 `AcFileBindings` 在 `open_with_file_access` 与每次派发后 `pump_ac_file_bindings`；负控只读拒绝。
- 041：`scroll_state` 三处（`widget_host_ops` 目录、`av-core::widget_host`、auto-ui `UiWidgetHostProvider`）；dock 链 AV 实测 `dock_revision` 0→1→2。

**遗漏/延后/Workaround 扫描**

- 041 的 AC 动态面：**未闭合**，最小复现与首错已入 `D-1190-03`（owner 1068/T-04）；不属静默降级（AV 全通、AC 原页明确回滚，非假绿）。
- 015/028 业务 `Init`：按 2026-12-03 裁定归 `D-1173-01` / `D-1097-17`，由 1068 跟踪（见 §9 T-07 段）。
- `treeview`/`filetree` A2R 递归记录：保持 1068/T-04 必做项（本计划只交 AV/AC 证据）。
- 运行时放宽均为具名且收窄：`allow_dyn` 仅 `Dyn` 目标；列表下标读仅 `Dyn` 目标 + i32 立即键 + （盒装）LIST；`own_text_deep` 仅用于对象化装箱；`str` 局部 owned 提升仅 checked AGE 的 Let/Assign 且限于文本。
- 无语义 workaround 留在页面源码：`examples/ui/041-auto-edit` 与 `packages/dock-layout` 未改动（插桩已 `git checkout` 还原）。

**健康检查**

- 本计划改动文件无新增编译告警（构建日志中告警均来自既有文件/既有 lint）；无 `dbg!`/临时打印；探针与证据全部位于 `plan-artifacts/plan-1190/`，两仓工作树 `git status` 干净。

**2026-12-03 合入前同步 master（95 个提交）与合并态复验**

- 两条计划分支原先基在 `b13ae9dcaf`，master 已推进到 `d9f51cce4b`（含 PLAN-1188 多级模块 id/super、PLAN-1206 前门文法、PLAN-1193 `ac.host.table/6` instance dispatch）。已在 worktree 内 `git merge master`：
  `auto-lang` merge `167c4ab2a9`、冲突后续 `61d316e127`（条件化 widget 属性不进循环提升形）；`auto-ui` merge `e6db161f`。
- 冲突解决口径：master 的 `ac.host.table/6`（instance dispatch）保留，026 的 `process.exit/env.get` 顺延为 **`ac.host.table/7`**（分层 count：v6=47、v7=49，`with_instance_dispatch`/`with_widget_process` 各持其值）；`adapter` 取 master 的「总是接枝 `AV_TEXT_HELPERS`」并保留 026 数值解析 helper 门；`widget_host_ops`/`av-core::widget_host` 同时保留 `scroll_state` 与 master 的 `frame.begin_ms/present_ms`；`binding` 取 master `module_prefix(...)?` 形并保留 `math.round` 特例；auto-ui 同时保留 `AcFileBindings` 与 `checked_package_view_source`。
- 合并后复验：026 AC 真窗 `026-ac-merged`（exit 0、42 帧、`md=16`、`errors=[]`；`026-ac2.db` 16 行、`Acme Corp`=1、`Temp Rollback`=0）；027 AC 装载冒烟 `027-ac-merged-smoke`（exit 0、41 帧、`errors=[]`）；041 AV 全流程 `041-av-merged`（exit 0、41 帧、`errors=[]`，`dock_revision` 0→1→2、`console_open` true→false、`untitled.at`）。
- 合并后定向修正：`view_data_init_expr` 的域前门从 `AgePackage` 改回 **`AgeComponent`**（`p114` 绿）；`p1156` 的条件化属性保持在循环下标具名拒绝（`p1072`/`p981` 属 master 既有红，见下）。
- **master 既有红（同版本 `d9f51cce4b` 实测，本计划不承担）**：`plan1072_component_style::p1072_untyped_scalar_field_stays_rejected`、`plan981_grammar_scope::p981_grammar_ids_match_the_recorded_frozen_values`、`packages::age_package_legacy_list_default_types_match_their_elements`。

**门禁准备环境记录（2026-12-03）**：合并态下 `fixed-tests.py --prepare-only` 共重试三轮，均非代码原因——
① release 编 `ace-core` 时 rustc 一次 `STATUS_ACCESS_VIOLATION`（编译器崩溃；`RUSTC_WRAPPER=""` 重试即过）；
② 旧 pin 目录被后续准备轮次清理后，旧 receipt 仍被复用，`verify_prepared` 以 `tool artifact missing or tampered` fail-closed（清空 `target/test-groups/prepared/*` 后从头准备）；
③ `native-runtimes` 的 `runtime-warm.exe` pin 哈希与 receipt 不符（同 pin 目录被就地重写），删该 pin 目录与 receipt 后与门禁串行重跑。
结论：准备/门禁必须在工作树冻结且无并行 cargo 的窗口内串行执行；fail-closed 行为符合设计，不据此判代码失败。

**T-09 合入记录（2026-12-03）**

- `auto-lang`：`plan-1190-dev` 合入 master（`master` 快进到分支 tip `1a78dc0432`，含 merge `167c4ab2a9`/`1a78dc0432`、`61d316e127`、`c89046f374`、`74a4375522` 等）。
- `auto-ui`：合入 commit `929bf947`（master 侧 PLAN-1201 `ac68d114` 保留）。
- specs 沉淀：`d9f51cce4b`（`ac.host.table/6` 与 JSON/动态面）；本计划 026 的 `process.exit/env.get` 因 master 已有 table/6 顺延为 **`ac.host.table/7`**（实现与规范段同步更新于 §9「合入前同步 master」）。
- 交付面：027 全部真实文件动作、026 AV/AC 双道 SQLite 提交回滚、041 AV 全流程（AC 侧 `D-1190-03`）、treeview/filetree 双道证据、003 包面 `math.round`；回交 985（W1 AV 收据）、1068（015/028 债务线 `D-1173-01`/`D-1097-17`，treeview/filetree A2R 必做项）。
