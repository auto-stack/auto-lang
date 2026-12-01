---
plan_id: PLAN-1172
status: archived
feature_name: AC 模块宿主态服务与异步执行（AC-HOST B 层）
author: [Codex]
created_at: 2026-12-01
updated_at: 2026-12-01
plan_revision: 1
current_step: 7
total_steps: 7
depends_on: [PLAN-1067, PLAN-1097, PLAN-1165, PLAN-1166]
supersedes_spec_components: [docs/specs/auto-ac/component-loadable-module.md, docs/specs/auto-ac/native-instance-state.md, docs/specs/ace-migration/m2-ac-guest-host.md]
new_spec_components: []
touched_goals: [GOAL-002]
affects: [ace, auto-ac, autoui]
---

# [PLAN-1172] AC 模块宿主态服务与异步执行（AC-HOST B 层）

## 0. 变更摘要

2026-12-01。按用户要求单独立项，承接 [Design 67 §5](../../design/67-ac-host-service-face.md#5-b-层设计方向宿主态服务另评审后实施) 和 [1097](1097-ace-ac-autoui-w2-and-age-host.md) 的 D-1097-13 B 层及 D-1097-11 的 AC 事件车道部分。先独立评审模块与宿主的接口及异步生命周期，再交原生 HTTP 和所需的部件、路由与文件服务。

1171 保留给 1170 已登记的 AC 语言源前端与多文件交接计划。

## 1. 目标

让 AutoUI 中由 AC 编译的 handler 能调用已授权的宿主服务，在真实 Iced 宿主中完成请求、返回值读回与状态发布。宿主按实例和世代管理挂起、恢复、取消和迟到结果。先交 025 Sys Monitor 所需 HTTP 路径，再支持 code-editor 的行列读回及 W2 原用例实际需要的 router/file 操作。1097 接本计划的正式证据，按原 W1 源码及预期复验相关页面。

## 2. 架构方案

沿用现有 AC 状态根、包入口和宿主事件路由。按 Design 67 的受控回调表方向，模块回执声明服务标识、签名和所需能力，宿主在首次 handler 调用前完成实例绑定。编译器发射经已绑定服务表调用的机器入口，宿主 provider 执行授权的服务，返回值按现有 owned 约定交回模块。T-01 独立评审后冻结回执和帧版本、绑定时机及向后兼容规则。

即时完成的服务走短调用。HTTP 等待由宿主异步完成。源语言的同步取值与显式 `await` 共用宿主请求的生命周期，分别保留各自的源码语义。设计须明确恢复点、错误与取消如何返回，以及状态事务、帧和 owned 值如何在挂起期间保活。沿用现有装载导入限制，模块通过受控回调与宿主交互。

## 3. 技术栈

Windows x64，ACE native/Cranelift、`ac.mod/1`、`ac.state/1`、AutoUI `AcGuestEngine`／`NodeDesktopBridge` 和既有 AV 参考路径。AutoLang 实施树 `D:/autostack/.wt/lang-1172/auto-lang`，AutoUI 配套同组树，分支 `plan-1172-dev`。证据置于 `D:/autostack/plan-artifacts/plan-1172/`。

## 4. 需求分析与背景调查

- 1097 已签最小宿主收据 `IF-1068-AC-DESKTOP`，且 T-03c 的 A 层已落主 `c865bf73e9`。本计划从这两项阶段交付取证，1097 的全量 W2 签发是本计划的下游。
- 025 在 A 层合入后首错为 `http.client/1`。code-editor 缺 `auto.widget.editor.cursor-line.v1`。015／019／022／023／031-image 有 `future` 相关记录，T-01 按现配对版本逐页重确认触发点，区分共用异步桥与页面独有的类型或 lowering 问题。
- 复核 [1067](1067-ace-ac-native-async-and-task-parity.md) 的调度与取消合同、[1165](1165-ac-native-instance-state.md) 的状态根和入口事务、[1166](1166-ac-component-package-wiring.md) 的包接线及 [Design 62](../../design/62-ace-host-callback-lane.md) 的宿主回调经验。D-1097-17 的延迟释放队列和 D-1097-20 的回滚问题沿现有归属推进，涉及专项验收的行在真实修复上复验。
- 开工钉 AutoLang／AutoUI 配对提交、真实窗口入口、AV 原动作与独立预期。候选触面为 AutoLang `experimental/ace/crates/native/src/{acmod,acmod_load,acmod_state,lower}.rs` 和 AutoUI 的 AC guest 与宿主桥，实际文件由 T-01 核定。

## 5. 详细设计

评审先冻结以下合同，再分别接入服务：

| 范围 | 设计与交付判据 |
|---|---|
| 回执和绑定 | 指定服务目录、签名、能力与绑定版本。必需服务缺项、签名不符或授权不足，产生效果前具名拒绝。沿现有 ABI 接纳已交模块。 |
| 请求生命周期 | 每个请求绑定实例、世代和调用身份，明确截止、资源字节预算及重入规则。成功、失败、取消和超时只结算一次。 |
| 挂起、恢复和关闭 | 明确挂起帧及 owned 槽的唯一持有者、恢复点与事务边界。关窗、撤权或重开后，旧世代完成结果不能写状态或发布帧。区分可取消请求和已发生的外部副作用。 |
| 服务切片 | 025 的 `back.api` HTTP 和触发 D-1097-11 的异步用例使用同一套宿主请求接线。随后接 code-editor 行列读取，以及逐页确认的 router/file 操作。router 可复用已有事件请求，file 沿现有授权根和读写合同。 |

交接表逐条记录原 Case/check、源与宿主路径、服务签名和权限、命令、产物版本、调用／完成观测、状态与真窗结果、首错及剩余 owner。025、code-editor 和所选异步原例交给 1097。涉及另外根因的页面继续保原预期，并附首错和关闭归属。

| delta_id | 操作与目标 | 验收 |
|---|---|---|
| SD-01 | 更新 `component-loadable-module.md` 和 `native-instance-state.md`，登记实际交付的模块回执、服务绑定与帧生命周期。 | AC-01、AC-02 |
| SD-02 | 更新 `m2-ac-guest-host.md`，登记实际交付的服务、权限、关闭行为与 1097 的消费证据。 | AC-02、AC-03 |

## 6. 测试设计

| ID | 原生实跑及判据 |
|---|---|
| V-01 | 真模块绑定与装载。核既有模块仍可装载，服务缺席、签名或版本错误、未授权调用和重入具名拒绝且无宿主效果。 |
| V-02 | 在受控本地 HTTP 服务上跑 025 原调用路径，核真实请求、响应解码、机器 handler 恢复和真窗状态读回。再取至少一个 D-1097-11 原例的显式异步路径，按原预期核结果。 |
| V-03 | 用可控延迟驱动两实例、超时、撤权、关窗重开与迟到结果。核旧代零状态写入、零帧发布、所有权清理、活实例仍可完成。 |
| V-04 | code-editor 原页的 cursor-line/col 刷新后由宿主真实读回。原 W2 行实际需要的 router/file 复用真实宿主，验证原动作与拒绝路径。文件变更只作用于隔离夹具。 |
| V-05 | 按触面跑 `cargo t ace-native ace-source ace-abi` 和 AutoUI `ace_node_desktop_ac` 及所用宿主固定组。原页逐项保 AV 对照、机器派发证据和错误预期。 |

## 7. 验收标准

- AC-01　设计评审确认绑定及兼容规则、帧生命周期、取消、迟到结果和实例隔离，V-01 有正反控。
- AC-02　HTTP 和显式异步的真实 AC 调用可恢复并读回，V-02/V-03 的原预期和资源边界得到验证。
- AC-03　编辑器及实际所需 router/file 操作通过 V-04，V-05 回归按实际影响覆盖。各原页结果可供 1097 按版本复验。
- AC-04　独立复审通过，计划范围、实际支持边界、规范增量与证据一致。
- AC-05　两仓适用变更及规范落地，向 1097 交可复现收据，完成归档与材料对账。

## 8. 执行步骤

- [x] T-01 冻结来源和原页矩阵，完成 B 层独立设计评审。钉回执/ABI、实例绑定、请求终态、恢复与事务归属。V-01，AC-01。
  - 独立评审四轮（只读代理，逐条对代码）：r1 `needs_revision`（列表/`storage` 不在事务内）→ r2 `needs_revision`（快照时序等 5 条）→ r3 `needs_revision`（提交后二次还原等 2 条）→ r4 **`pass`**（auto-lang `63bdf39f46`、auto-ui `4d4a3eae`）。
  - 具名限制（评审确认可接受）：L7 `GlobalTake` 之后回滚使运行时 `invalid` 计数上升（查找落空、无二次释放）；L8 两个根 cell 共享同一列表节点时，回滚后各自持有快照克隆、别名关系丢失（无重复释放）。
  - 待 T-03 核实：storage 提交失败在宿主侧的报错文案（根已提交却报"rolled back"）；借读另一根 cell 的列表后 `GlobalSet` 是否形成双重持有。
- [x] T-02 实现两侧服务目录与绑定。接通最小即时调用，运行兼容、未绑定、错签名、权限和重入负控。依赖 T-01，V-01，AC-01。
  - auto-lang `4a43dbc467`（3 提交）：`acmod_host.rs`（目录 27 项/`HostFrame`/`HostTable`/状态字/挂起能力分析）、回执 `host`+`host_services[]` 与装载解析、导出 `acmod.host.bind.v1`、根宿主区与列表快照区、入口包装的挂起/列表快照/storage 暂存、`lower/host.rs` 的表调用与挂起传播、集合运行时 `mn_coll_epoch_lists_*`/`mn_coll_drop_deferred`/`mn_coll_storage_*`、文本运行时回滚补释放与 `ac_rt_epoch_poison`。新用例 `acmod_host_lane` 6/6（0.7s）。
  - auto-ui `d2756867`：`ace_ac_host.rs`（`AcHostProvider`、按派发日志、`HostRuntime`）与引擎集成（`set_host_provider` 校验、`run_init` 后逐实例绑定、`dispatch` 的 InFlight/HttpBusy、`poll_host`）、桥的 `stage_ac_host` 与 `step_ac_host` 泵。新用例 `ace_node_desktop_ac_host` 5/5（0.6s）。
  - 回归：`acmod_state_lane` 7、`acmod_list_cell_lane` 11、`acmod_json_lane` 11、`acmod_storage_host` 2、`acmod_package_lane` 7、`acmod_loadable_module` 13、`acmod_publish` 3 全过；`ace_node_desktop_ac` 20/20。
- [x] T-03 实现 HTTP 和异步请求生命周期。用 025 与 D-1097-11 原例取机器调用、响应、真窗和取消证据。依赖 T-02，V-02/V-03，AC-02。
  - auto-lang `a25314c8a7`：`HttpCall` 在 Stateful 车道落为可挂起的宿主调用；挂起穿过被调帧传播（挂起集合同时收录链接名 `fn:<name>`；宿主区偏移由构建上下文传入，不再按函数单元布局推导——两者在 helper 持有 HTTP 调用的页面上必错，032 因调用直接在 handler 里才未暴露）。顺带修 A 层 `json.number-f32` 的结果载体（Design 67 §4.6 记为"未验"，025 首次走到）。
  - auto-ui `5453ce9b`、`6aaf6d07`、`074cc842`：真实 provider `UiAcHostProvider`（HTTP 经受检 `UiHttpProvider` 与受检超时，编辑器经共享 `UiWidgetHostProvider`）， adoption 时默认提供；撤权（`revoke_ac_host`）与关窗（`close_lane`）取消在途；AC 臂合成 Tick 的载荷按 handler 帧决定（此前不收载荷的 Tick handler 每拍被拒）。
  - **V-02**：`ace_node_desktop_ac_http::an_async_http_handler_keeps_the_instance_live_and_commits_once`——原异步探针页 `ui/032-handler-async-probe` 经真实桥与本机 HTTP 服务：`Load` 的 `POST /slow`（body `q=1`）在途时派发挂起零提交；`Bump` 立即提交、Tick 持续计数；应答后重放提交一次，`result` 落账，`Load` 仅发布一次，服务端请求数恒为 1。显式 `await`：`acmod_host_lane::an_await_and_a_text_helper_suspend_through_the_callee`（`~int` 延迟函数被 `await`，及无状态通道的文本 helper；7 次表调用、3 次尝试）。
  - **V-03**：`a_request_past_the_checked_timeout_fails_by_name_and_the_late_answer_is_dropped`（`AUTO_UI_CHECKED_TIMEOUT_MS=250`，具名 `ac.host.deadline`，零提交，迟到应答丢弃，实例仍可用）；`a_closed_lane_cancels_the_parked_dispatch_and_the_late_answer_is_dropped`（关窗取消在途，重开后迟到应答不落账不发布）；引擎级：两实例日志互不串、第二个挂起派发按 AV busy 规则让位且不发请求、撤权具名拒绝、引擎释放取消 job。
  - 新用例耗时：async 0.54s、timeout 1.05s、close-lane ≈0.6s、宿主侧 6 条合计 0.6s。
  - **025 真页**：首错自 `http.client/1 calls are outside the native surface` 前移到 `PLAN-1167 T-01b2: str/record list elements need the owned-node bridge`（D-1097-15 缺口 2，归属不变）。其 HTTP 调用形状（`Http.get_json` → 解码为记录）由受控夹具覆盖；带 `await` 的 015/019/022/023 仍停在前门 `expected … found future`（D-1097-11：生成的页面源缺 `.await`），未到 await。
  - 全量普查（装载+init，宿主表可用，`plan-artifacts/plan-1172/wave2-1172.txt`）：84 → **86/107**，新增 `widgets/code-editor`、`ui/032-handler-async-probe`，零回退。
- [x] T-04 接入编辑器和原页所需的 router/file 服务。即时服务完成 T-02 后可与 T-03 并行，异步服务消费 T-03 的正式接口。V-04，AC-03。
  - 逐页核定（107 输入源码扫描）：router 在 W2 原页里只以隐藏 navigation cell 出现，**无需宿主服务**；`File.read_text`/`write_text` 只出现在 027-file-manager 与 041-auto-edit，两页均在更早处被其它债务挡住（027：`module components::native_directory` 缺失；041：前门 `expected fn, found widget`），未到文件调用。
  - auto-ui `a89ff0b7`、`5e1381c2`：编辑器经共享 `UiWidgetHostProvider`；文件服务在 `UiAcHostProvider` 内按实例持 `FileSession`（`grant_read`/`grant`/`revoke`），模块给的相对路径按授权根补全后经受检 `with_open_target`，新建文件走会话的 `CreateFile`（需 `create` 权限）。桥的 `grant_ac_file_read`/`grant_ac_file_writes`/`revoke_ac_file`。
  - **V-04**：`the_code_editor_page_reads_the_real_cursor_through_the_host`——原页 `widgets/code-editor` 的 `CursorMoved` 经宿主表调用生产编辑器注册表，读回 `Ln 8, Col 3`，移动游标后再派发读回 `Ln 3, Col 4`（每次派发 2 次宿主调用；需 `code-editor` feature）。`file_services_follow_the_checked_grant_of_the_instance`——隔离夹具：无授权拒绝、按实例授权（i0 可读、i1 拒绝）、只读授权下写入被拒且不产生文件、`../` 越界拒绝、授权后新建文件内容正确、撤权后再次拒绝。
- [x] T-05 冻结回归和交接矩阵，补齐组门及原页复验。依赖 T-03/T-04，V-05，AC-03。
  - **V-05 固定组**（`cargo t ace-native ace-source ace-abi`，工作树，预备清单后单实例；结果 `target/test-groups/run-8cqt912y`）：ace-native 442 跑／419 过／23 红／19 跳过（65.6s 级）；ace-source 1203／1201／2／1；ace-abi 380／351／29／8。**master 基线对照**（`822d2a6921`，主检出，`run-wmy8lquj`）：435／412／23／19、1203／1201／2／1、380／351／29／8。逐名比对：**0 条新增失败、0 条被修掉**（23 条＝22 `sched_m2_1067`＋1 `console_out_native_1041`；2 条 `ace-core source::packages`；29 条 `source_foreign::*`＋`py_binop_1137`，均既有红，与本计划无关）；唯一差异＝新增 7 条 `acmod_host_lane`，全绿。机器占用：起跑前等待他人 `cargo test -p auto-ui-runtime` 作业结束（3 轮 × 20s）。
  - **V-05 auto-ui**：`ace_node_desktop_ac_host` 8/8（`ace-bridge,code-editor`）、`ace_node_desktop_ac_http` 3/3、`ace_node_desktop_ac` 20/20。
  - **真窗**（`ace_node_desktop_window --source …/032-handler-async-probe/src/front/app.at --instances 1 --hold-ms 12000 --script "20:click:0:0,70:click:0:1,110:click:0:1,260:click:0:1"`，本机慢服务持 2s；证据 `plan-artifacts/plan-1172/window-evidence.json`）：`engine=ac`、`frames_rendered=250`、`machine_dispatches=26`、`errors=[]`、`applies=60`；服务端恰 1 个 `POST /slow`（12:07:48 收、12:07:50 答）；`dispatch_log` 依次 `Bump(ticks 5)`、`Bump(ticks 8)`、`Load(result=window-answer, ticks 11)`、`Bump(ticks 20)`；窗口显示模型 `result: window-answer / bumps: 3 / ticks: 22`。窗口工具在脚本走完时即退出，脚本需留尾步让窗口活到应答之后（前两次试跑因此只见请求、连接被进程退出重置）。
- [x] T-06 独立实施复审。核机器调用、ABI 兼容、错误前无效果、迟到结果和运行资源。依赖 T-05，AC-04。
- [x] T-07 合入、规范沉淀、收据交接与归档。向 1097 逐行移交正式证据，依赖 T-06，AC-05。

## 9. 复审记录

2026-12-01，stage: new／r1。记录已确认的交付范围、来源、执行与复验顺序。独立设计评审、实现、测试和签收均待执行。

2026-12-01 07:30，`/goal 完成计划1172`（auto-plan-goal）。授权：work（含建树）→ review → 合同内有界修复 → merge 全链，一次授予、各阶段继承；不含改目标/验收/范围/预算，不含绕过 worktree 与证据政策。

- worktree 组 `D:/autostack/.wt/lang-1172/`：auto-lang 分支 `plan-1172-dev` 基 master@`65153b7cca`；auto-ui 分支 `plan-1172-dev` 基 master@`28203cea`；auto-down detached@`456c86a`（只读依赖）。暂存区 `D:/autostack/plan-artifacts/plan-1172/`（owner PLAN-1172，在途）。
- 主检出预检：改动仅在 `docs/**` 与 `docs/plans/**` 簿记，无代码 WIP。

`stage: goal | plan_id: PLAN-1172 | plan_revision: r1 | round: 1 | from: drafting | to: work | status: executing | outcome: pass | worktree: D:/autostack/.wt/lang-1172/auto-lang | commit: 65153b7cca (base) | next: work`

**2026-12-01 work 检查点（阶段未完，T-01 确认复核与 T-03～T-05 待续）。**

T-01 设计评审。设计稿 r1/r2/r3 在 `plan-artifacts/plan-1172/t01-design-b-layer.md`。独立评审（只读代理，逐条对代码）：

- r1 `needs_revision`：重放模型可行，但既有回滚只对标量/`str`/record cell 是事务性的——列表 cell 与 `storage.set` 不在事务内；`PENDING` 传播与同实例派发策略未定。
- r2 `needs_revision`（对实现 `774bdf573e`）：①列表快照在文本 epoch 之后才做，快照文本会被回滚清扫误释放；②提交未释放快照；③storage 暂存按函数判定有漏；④同一 attempt 内被替换的暂存值未释放；另指出延迟释放队列里"进入 epoch 之前分配、attempt 内丢弃"的缓冲在回滚时泄漏、退役表满时静默退化。五条与两条残余均已在 `4a43dbc467` 落实。
- r3 `needs_revision`（`storage_commit` 失败后二次还原会清空已提交列表；文本 epoch 开启失败未还原快照）→ 均已在 `63bdf39f46` 落实。
- r4 **`pass`**：T-01 设计冻结。

冻结的合同（实现即文档，规范沉淀在 T-07）：

| 项 | 定稿 |
|---|---|
| 回执/ABI | `ac.mod/1`、`ac.state/1` 不升版。模块触面宿主服务时回执新增 `host{bind_entry, table_abi:"ac.host.table/1", suspend_status:1}` 与 `host_services[]{symbol,sig,capability,suspend}`，并导出 `acmod.host.bind.v1 (state, table:i64)->i32`；不触面的模块字节不变 |
| 表 | `HostTable{abi=1,count=27,ctx, call(ctx,service,seq,*mut HostFrame)->i32}`；`HostFrame{argc,status,args[4],out}`，`HostArg{kind,a,b}`（1 借用文本、2 i64、3 f64、4 bool） |
| 服务 id | 目录 `acmod_host::SERVICES` 的下标：HTTP 9 项（可挂起）、editor 13 项、file/fs 5 项（即时） |
| 入口状态 | `0` 提交、`1` 挂起（已回滚，可重放）、负值失败 |
| 状态字 | `-1101` unbound `-1102` unsupported `-1103` denied `-1104` reentry `-1105` deadline `-1106` cancelled `-1107` host-failure `-1108` frame `-1109` budget `-1110` journal-mismatch `-1111` attempt-limit `-1112` already-bound |
| 恢复模型 | **重放式**：每次服务调用取 attempt 内递增的 `seq`；遇 PENDING 置根标志并以状态 `1` 出口结束本次尝试（事务回滚）；宿主结果就绪后从入口重放，日志命中的调用不再执行 ⇒ 外部副作用恰一次、状态写入恰一次 |
| 四件事 | ① 无帧跨挂起存活，唯一持有者是宿主的按派发日志（纯宿主内存）；② 超时/取消/撤权以具名失败结算恰一次并写入日志，未发出的请求不发出；③ 实例世代在宿主侧，引擎释放即取消在途 job，迟到结果无日志可落；④ 日志/job/世代每实例各一份，挂起期间无 epoch 打开 |
| 事务扩展 | 仅"可达挂起点"的入口：入口处对全部列表 cell 深快照（先于文本 epoch），回滚还原、提交释放；`GlobalSet` 列表臂改 `mn_coll_drop_deferred`（旧节点退役引用，释放恰一次）；`storage.set` epoch 内暂存、提交落地 |
| 派发策略 | 与 AV 一致：挂起期间同实例其它派发照常提交；每实例 1 个在途挂起派发，第二个静默让位（`Dropped(HttpBusy)`）且不向 provider 发请求 |

具名差异与决定（供用户复核，可逆）：

- D1 **交错重放的读差异**：重放时挂起点之前对状态 cell 的读会读到交错派发提交后的新值（AV 保留帧内局部值）。若重放走到与日志不符的调用（服务或实参不同）→ `ac.host.journal-mismatch (-1110)` 具名失败并回滚。
- D2 `time.now-sec` 不入日志，重放重读。
- D3 `.Init ->` 是普通消息 handler，可挂起重放（页面在 `on Init` 取数）；生成的根初始化入口、seed 与文本叶不得到达挂起点（具名拒）。
- D4 回执能力名不带版本后缀（`http.client`），授权比较按去后缀的名字。

实测发现（既有，非本计划引入；候选债务）：

- F1 单源 `node` 一旦 model 含列表 cell，front door 把 profile 翻成 `Auto`，`storage`/`Http`/`json` 原语不再被接纳（`resolve.rs` 的 `admits_age_host_primitives`）；`widget` 节点经包车道不受影响。本计划的夹具走包车道。
- F2 空列表字面量 `var rows []str = []` 在单源车道同样使原语解析失败。

开发环（不入库）：`plan-artifacts/plan-1172/run-native.sh`、`run-ui.sh`。

**2026-12-01 work 交接（T-01～T-05 完成；T-06 复审、T-07 合入归 review/merge）。**

`stage: work | plan_id: PLAN-1172 | plan_revision: r1 | outcome: pass | worktree_path: D:/autostack/.wt/lang-1172/auto-lang（auto-ui 同组）| branch: plan-1172-dev（两仓）| base_commit: auto-lang 65153b7cca、auto-ui 28203cea（master 其间已前进到 822d2a6921）| code_commit: auto-lang 2aa277c6bc、auto-ui f4130ddf | dependency_revisions: auto-down 456c86a（只读）、auto-web 5d97406（只读）| task_ids: T-01..T-05 | blockers: 无 | next_responsible_role: review`

就绪核对（AC-01～AC-03，work 自有部分）：

- **AC-01**：设计冻结经四轮独立评审（r4 `pass`）；V-01 正控＝无服务模块回执/行为不变（`a_module_without_host_services_is_unchanged`）、绑定后即时服务读回；负控＝未绑定 `-1101`、表形状错 `-1108`、二次绑定 `-1112`、无 provider 在任何 handler 前拒、未授予 `ac.host.unauthorized`、未提供 `ac.host.service-missing`。
- **AC-02**：V-02＝032 原异步探针页（真实桥＋本机 HTTP＋**真窗**）、显式 `await` 与文本 helper 两级传播；V-03＝两实例隔离、受检超时具名、撤权、关窗迟到、引擎释放、AV busy 规则。资源边界：每调用文本 1 MiB、日志 4096、每派发重放 64 次、每实例在途 1。
- **AC-03**：V-04＝code-editor 原页真实游标读回、文件服务的动作与拒绝路径（隔离夹具）；V-05＝三固定组对 master 基线逐名零新增失败，auto-ui 三套件 8/8、3/3、20/20。交接矩阵见 §11。
- **未决的合同内发现：无。** 评审留下的非阻断注记两条转 T-06：① storage 提交失败时宿主文案仍写"rolled back"（根其实已提交，L9）；② 借读另一根 cell 的列表后 `GlobalSet` 是否形成双重持有（既有路径，与 `mn_coll_drop_deferred` 无关）未核。
- **具名限制**：L1/L2/L3/L7/L8/L9/L10（§9 与规范 `native-instance-state.md` §9.5）。

本会话实跑的测试（工作树冻结提交；格式化提交后重跑的以 † 标）：

| 测试模块／实际范围 | 结果（执行／排除） | 准备 | 发现 | 测试 | 清理 | 合计 |
|---|---|---|---|---|---|---|
| `cargo t ace-native ace-source ace-abi`（工作树 `a25314c8a7`＋规范，预备清单后） | 三组 gate FAIL（既有红）：442/419/23/19、1203/1201/2/1、380/351/29/8；对 master 基线逐名 0 新增 | 预备清单单独一次，未计时 | 未单独观测 | 44.3s／8.1s／53.2s | 未单独观测 | 墙钟未观测（后台） |
| master 基线同三组（`822d2a6921`） | 435/412/23/19、1203/1201/2/1、380/351/29/8 | 同上 | 未观测 | 65.6s／10.0s／69.2s | 未观测 | 未观测 |
| † `acmod_host_lane` | 7/7 | cargo 增量，未分列 | — | 1.40s | — | — |
| † `acmod_state_lane`、`acmod_list_cell_lane`、`acmod_storage_host`、`acmod_package_lane`、`acmod_loadable_module`、`acmod_publish` | 7、11、2、7、13、3 全过 | 同上 | — | 1.17／2.03／0.61／1.17／3.76／0.04s | — | — |
| † auto-ui `ace_node_desktop_ac_host`（`ace-bridge,code-editor`） | 8/8 | cargo 增量，未分列 | — | 2.33s | — | — |
| † auto-ui `ace_node_desktop_ac_http` | 3/3 | 同上 | — | 2.06s | — | — |
| † auto-ui `ace_node_desktop_ac` | 20/20 | 同上 | — | 4.06s | — | — |
| 全量页面普查（107 输入，装载＋init） | 86 OK／21 BUILD；对基线 84：新增 2、回退 0 | 构建探针 | — | 未计时 | — | — |
| 真窗 `ace_node_desktop_window`（032，脚本 4 步） | exit 0；250 帧、26 次机器派发、`errors=[]`、服务端 1 请求 | 重建 example 19.1s | — | 窗口 ≈6s（12:07:47–12:07:53） | — | — |

新增用例（18 条，均为 debug/test profile，含各自夹具与清理）：

| 用例 | 行为与判据 | 实测秒 | 结果 |
|---|---|---|---|
| `acmod_host_lane$an_immediate_service_crosses_the_bound_table` | 未绑定 `-1101` 且宿主零效果；绑定后即时服务读回 `42`、`10`；`seq` 每次尝试从 1 起 | 0.50 | ≤10s ✓ |
| `…$bind_refuses_a_foreign_table_and_a_second_binding` | 错 abi／错 count／空 call 均 `-1108`；二次绑定 `-1112`；首次绑定仍生效 | 0.80 | ✓ |
| `…$a_pending_call_suspends_the_attempt_and_the_replay_commits` | 挂起返回 `1`、零采纳；日志命中后提交；已结算失败按状态字回传 | 1.00 | ✓ |
| `…$a_suspended_attempt_rolls_back_lists_storage_and_scalars` | 挂起后列表/标量/文本不变；重放后各生效恰一次 | 0.88 | ✓ |
| `…$an_init_message_handler_can_suspend_and_replay` | `.Init` 消息 handler 挂起→重放提交；绑定存活 | 0.80 | ✓ |
| `…$an_await_and_a_text_helper_suspend_through_the_callee` | `~int` 被 `await`（状态字传播）与文本 helper（标志传播）：调用方不采纳零值；7 次表调用 3 次尝试 | 0.87 | ✓ |
| `…$a_module_without_host_services_is_unchanged` | 无服务模块回执无 `host`、无绑定导出、宿主零调用 | 0.93 | ✓ |
| `ace_node_desktop_ac_host::a_host_module_is_refused_before_any_handler_without_a_provider` | `run_init` 报 `ac.host.no-provider` 并点名服务；宿主零调用 | ≈0.1 | ✓ |
| `…::a_provider_unserved_or_ungranted_is_refused_by_name` | 未授予→`ac.host.unauthorized`；未提供→`ac.host.service-missing`；合格后即时服务读回 | ≈0.3 | ✓ |
| `…::a_pending_call_stays_in_flight_and_the_replay_commits_once` | InFlight；provider 恰 1 次；非挂起派发照常提交；第二个挂起派发 `Dropped(HttpBusy)` 且不发请求 | ≈0.2 | ✓ |
| `…::suspended_dispatches_of_two_instances_do_not_mix` | 两实例各自挂起、各自结算，结果不串 | ≈0.2 | ✓ |
| `…::a_released_engine_cancels_its_open_jobs` | 引擎释放→在途 job 被取消 | ≈0.1 | ✓ |
| `…::a_revoked_instance_is_refused_by_name_and_its_late_answer_is_dropped` | 撤权后在途丢弃、后续 `-1103`、他实例不受影响、恢复授予后可用 | ≈0.2 | ✓ |
| `…::the_code_editor_page_reads_the_real_cursor_through_the_host`（需 `code-editor`） | code-editor 原页两次 `CursorMoved` 读回生产注册表的真实游标 | ≈0.6 | ✓ |
| `…::file_services_follow_the_checked_grant_of_the_instance` | 无授权拒、按实例授权、只读拒写零副作用、越界拒、授权后新建落在夹具、撤权后再拒 | ≈0.3 | ✓ |
| `ace_node_desktop_ac_http::an_async_http_handler_keeps_the_instance_live_and_commits_once` | 032 原页：真实 POST 在途、`Bump`/Tick 照常、恰 1 请求、`Load` 发布 1 次 | 0.54 | ✓ |
| `…::a_request_past_the_checked_timeout_fails_by_name_and_the_late_answer_is_dropped` | 具名 `ac.host.deadline`、零提交、迟到应答丢弃 | 1.05 | ✓ |
| `…::a_closed_lane_cancels_the_parked_dispatch_and_the_late_answer_is_dropped` | 关窗取消在途，重开后迟到应答不落账不发布 | ≈0.6 | ✓ |

复用的未变证据：统一回归之后仅做了 rustfmt（`2aa277c6bc`／`f4130ddf`），ace-source／ace-abi 未触及故沿用 `run-8cqt912y`；ace-native 与 auto-ui 三套件在格式化后†重跑全绿。既有编译警告两条（`ace_ac_guest.rs` 的 `root_mut` 未使用、`let mut engine`）在基线 `28203cea` 已存在，非本计划引入。


`stage: goal | plan_id: PLAN-1172 | plan_revision: r1 | round: 2 | from: work | to: review | status: execution_done | outcome: pass | worktree: D:/autostack/.wt/lang-1172/auto-lang | commit: auto-lang 2aa277c6bc / auto-ui f4130ddf | next: review`

**2026-12-01 T-06 独立实施复审 r1：`needs_fix`。**

`stage: review | review_scope: final | reviewer_identity: 独立子代理上下文（与实现上下文分离；只读两树，探针置于 `plan-artifacts/plan-1172/review-r06-probe/`）| plan_id: PLAN-1172 | plan_revision: r1 | outcome: needs_fix | worktree_path: D:/autostack/.wt/lang-1172/{auto-lang,auto-ui} | branch: plan-1172-dev | reviewed_commit: auto-lang 2aa277c6bc1bd76ab333b6cb0321d8528b50899e / auto-ui f4130ddf5047f463e5d8b5d7c2ac2ea8423b34c4 | base_commit: 65153b7cca / 28203cea | dependency_revisions: auto-down 456c86ac8、auto-web 5d974063b | spec_inputs: component-loadable-module c83bc01860a22b01、native-instance-state 9caef48396a0a9e7、m2-ac-guest-host 8ff24291edc976c0 | acceptance_results: AC-01 partial、AC-02 partial、AC-03 fail、AC-04 fail、AC-05 未评（merge 负责）| pending_closeout_gates: 修复后对新冻结对复审；真窗 code-editor 复跑；规范文本更正；KNOWN-DEBT 记账 | findings: R-01..R-16 | evidence: 复审者重放 native 7 个目标 54 条全过、auto-ui 三套件 8/8、3/3；逐名比对两份 results.json 确认 54 条失败集合与 master 相同 | next: work`

复审确认成立的部分：挂起传播覆盖全部 `Call` 形态；入口包装的开启/还原顺序、二次还原空操作、storage 提交失败不还原；退役表溢出毒化；旧车道全绿；健康检查无新增警告、rustfmt 干净、无调试残留；18 条新用例均 ≤10s；统一回归证据与"仅格式化"的差异声明属实；支持边界（025 不绿、带 `await` 的四页未到 await）在 §11 如实陈述，不构成未批准的缩减。

发现（文件行号以被审提交为准）：

| ID | 级别 | 影响 | 发现 | 最小复现 / 修复方向 |
|---|---|---|---|---|
| R-01 | **阻断** | AC-03/T-04 | `ace_ac_host.rs:736-758`：只读授权下 `File.write_text` 覆盖**已存在**文件并提交（`CreateFile` 是唯一权限门；已有文件经 `with_open_target` 只校验读打开在根内，随后按路径写） | 探针 P1：只读授权 + 写已存在文件 → `Delivered`、文件被改。修复：已有目标也须写权限；补"已存在文件"用例 |
| R-02 | 应修 | AC-02/T-03 | `ace_ac_host.rs:294-305,403-416`：`Fetch` 挂起（日志 {1}）→ 交错 `Bump` 提交 → 重放因条件变化跳过该调用并**提交**：副作用已发生、结果被丢、无具名错误 | P2。修复：记录本次尝试到达的最大 `seq`，提交时若日志里有未重访的条目 → `ac.host.journal-mismatch` |
| R-03 | 应修 | AC-01/T-03 | `services()` 报 13 个编辑器服务，`start()` 只服务 3 个，其余在 handler 内才 `-1107` | 修复：`services()` 只列真正服务的 |
| R-04 | 应修 | AC-03 | `lower/host.rs:346-349`：`set-text.v1` 签名 `(str,str)->bool` 却按 `Text2Unit` 存常量 0 | 增 `Text2Bool` 形状 |
| R-05 | 应修 | AC-01/02 | (a) 事务用例没读回 storage；(b) 缺负控：重入、`ac.host.signature`、journal-mismatch、attempt-limit、budget、三个构建期拒绝 | 补断言与用例 |
| R-06 | 应修 | AC-03 | code-editor 用例默认读仓外绝对路径，缺文件时静默算通过 | 页面入夹具 |
| R-07 | 应修（具名） | AC-02 | 即时外部副作用不在事务内：超限派发仍向 provider 发即时调用；文件写后挂起失败则文件已写而状态回滚。规范 §9.3"外部副作用恰一次"表述过强 | 有副作用的即时调用在超限派发中让位；规范写明限制 |
| R-08 | 应修 | AC-01/兼容 | `lower.rs:4925`：所有 stateful 模块的 `GlobalSet` 列表臂都改导入 `mn_coll_drop_deferred`，带列表的无服务模块回执不再字节不变 | 按是否有宿主表选符号 |
| R-09 | 注记 | — | `dispatch()` 里 `runtime.begin(..)?` 出错会丢掉 runtime | 先归还再 `?` |
| R-10 | 注记 | 规范 | §10 写"按符号升序"，实为目录序 | 更正 |
| R-11 | 注记（用户决定） | — | adoption 默认授予三项能力，能力检查因此空转 | 与 AV 臂同一策略；登记为 D5 供复核 |
| R-12 | 注记 | — | `UiAcHostProvider` 未实现 `cancel()`，被取消 job 的 `issued` 条目不回收 | 实现 cancel |
| R-13 | 注记 | — | `fs.join` 处注释不实 | 更正 |
| R-14 | 注记 | — | `LISTS_OPEN`/`RETIRED`/`STAGING` 为进程级静态 | 规范写明（单线程派发前提既有） |
| R-15 | 未检 | — | record 内嵌列表句柄、原地替换元素文本后挂起、"借读后 GlobalSet 双重持有" | 仅推理未探；T-06 r2 复审者声明 |
| R-16 | 注记 | 计划 | §10 为 T-01 前旧文；§11 配对提交号过期 | 更新 |

**2026-12-01 T-06 r1 修复（work 回合 1／3）。**

`stage: work | plan_id: PLAN-1172 | plan_revision: r1 | outcome: pass（修复就绪，待 r2 复审）| worktree_path: D:/autostack/.wt/lang-1172/{auto-lang,auto-ui} | branch: plan-1172-dev | base_commit: 65153b7cca / 28203cea | code_commit: auto-lang 369c867466、auto-ui 0f197add | dependency_revisions: auto-down 456c86ac8、auto-web 5d974063b | task_ids: T-02..T-05（R-01..R-14）| evidence: 见下 | blockers: 无 | next_responsible_role: review`

修复闭包行（finding → 不变量 → 触面 → 修复与永久用例 → 当前结果 → 剩余缺口）：

| ID | 不变量 | 触面 | 修复 | 永久用例 | 结果 | 剩余 |
|---|---|---|---|---|---|---|
| R-01 | 文件的创建**或替换**都需要 `create` 授权 | `UiAcHostProvider::file_call` | provider 记录每实例被授予的写权限；`write-text` 先查 `create`，新建再走 `CreateFile` | `file_services_follow_the_checked_grant_of_the_instance` 增 `Overwrite`：只读下拒且文件不变；授权后替换成功 | 绿 | — |
| R-02 | 重放提交必须重访日志里的每个调用 | `HostRuntime::{on_call,begin_replay,replayed}` | 每次尝试记 `reached`（最大 `seq`）；提交时日志里有未重访条目 → `Replay::Refused(-1110)`，不发布 | `a_replay_that_skips_a_journaled_call_is_refused_by_name`（含不交错的对照）；`a_replay_that_changes_a_journaled_call_argument_is_refused_by_name` | 绿 | — |
| R-03 | 准入处声明的服务必须真被服务 | `UiAcHostProvider::{services,start}`，新增纯函数 `admit_services` | `services()` 只列 16 项（HTTP 9、编辑器读 3、文件 3、`fs.join`） | 单测 `the_default_host_serves_exactly_what_it_lists`、`admission_refuses_a_foreign_signature_an_ungranted_capability_and_an_unserved_service` | 绿 | — |
| R-04 | 结果形状与目录签名一致 | `acmod_host::Shape`、`lower/host.rs` | 增 `Text2Bool`；`set-text.v1` 改用 | —（默认宿主不服务 `set-text`） | 编译 | lowering 臂无页级用例 |
| R-05a | 事务用例须读回 storage | `acmod_host_lane` TX 夹具 | 增 `Peek`（独立派发读 `storage.get`） | 挂起后读回空、重放后读回 `v` | 绿 | — |
| R-05b | V-01 点名的拒绝都须有负控 | 两仓 | 重入（表调用不在派发内）、签名不符、journal-mismatch（两条）、尝试上限、文本预算、构建期拒绝（文本叶／模型初始化器） | 单测 `a_table_call_outside_a_dispatch_is_refused_as_reentry`、`an_argument_past_the_text_budget_is_refused_before_the_host`；集成 `a_dispatch_that_suspends_past_the_attempt_limit_is_refused_by_name`；native `a_text_leaf_and_an_initializer_cannot_reach_a_pending_call` | 绿 | seed 入口的独立源形未单造（初始化器命中的是 init/seed 之一，断言接受两者） |
| R-06 | 用例不得因夹具缺席而静默通过 | `ace_node_desktop_ac_host` | 页面入库 `tests/fixtures/plan1172/code-editor.at`（原件 sha256 `955d84b26fda302e10060be7eedbf11c1151568b203d6027db470ed5cb097a24`），缺席即 panic；环境变量可覆盖 | 同名用例 | 绿 | — |
| R-07 | 让位的派发不得留下外部副作用 | 目录 `effect`、`on_call` | 可挂起**或有副作用**的调用在超限派发中让位、不发出（纯读仍应答）；规范写明 L11 | `a_dispatch_that_must_give_way_issues_no_external_effect` | 绿 | — |
| R-08 | 无宿主表的模块不依赖新的运行时入口 | `lower.rs::list_drop_symbol` | 按是否有宿主表选 `mn_coll_drop_deferred`／`mn_coll_drop` | 单测 `the_deferred_drop_is_chosen_only_for_a_module_with_a_host_table`；集成 `a_module_with_lists_but_no_host_service_declares_no_binding` | 绿 | **字节不变不成立**（任何模块）：静态链接的文本运行时变了。三方对照 `plan-artifacts/plan-1172/r08-check`：无列表源 13312＝13312 字节；列表源 master 55808 → 分支 56320；同侧两次构建摘要亦不同（构建不可按摘要复现）。规范改为"回执结构不变、行为不变" |
| R-09 | 出错路径归还 runtime | `AcGuestEngine::dispatch` | `begin` 前取回、出错即放回 | 代码路径（今日不可达） | 已改 | — |
| R-10/13/14/16 | 文档与代码一致 | 规范、计划 | 目录序、`fs.join` 注释、L12 进程级静态、§10/§11 更新 | — | 已改 | — |
| R-11 | 默认授予须是登记的决定 | `adopt_engine` | 登记为 D5（与 AV 臂装载默认装 provider 同策略） | — | 已登记 | 用户复核 |
| R-12 | 取消的 job 须回收 | `UiAcHostProvider::cancel` | `issued → expired`，线程结束后回收 | 代码路径 | 已改 | 无直接断言 |

未处理（转 r2 复审者）：R-15 的三项（record 内嵌列表句柄；原地替换元素文本后挂起；借读后 `GlobalSet` 是否双重持有）仅推理未探。

修复后的回归（冻结 auto-lang `369c867466`）：`cargo t ace-native ace-source ace-abi`（`run-h4cfoqq9`）445／422／23／19、1203／1201／2／1、380／351／29／8；对 master 基线逐名 **0 新增失败**，ace-native 多出的 10 条为 `acmod_host_lane` 9 条＋单测 1 条，全绿（单条 0.04–0.79s）。auto-ui：`ace_node_desktop_ac_host` 12/12（2.1s）、`ace_node_desktop_ac_http` 3/3（2.3s）、`ace_node_desktop_ac` 20/20（4.9s）、库内 `ace_ac_host::tests` 4/4（0.4s，单条 0.08–0.10s）。起跑前机器空闲（0 个 cargo 进程）；写记录时机器上有三位他人作业在跑，未再起新的构建。

修复回合新增用例的逐条实测（debug/test profile，含各自夹具与清理）：

| 用例 | 行为与判据 | 实测秒 | 结果 |
|---|---|---|---|
| `acmod_host_lane$a_suspended_attempt_rolls_back_lists_storage_and_scalars`（扩展） | 增 storage 读回：挂起后为空、重放后为 `v` | 0.79 | ✓ |
| `…$a_module_with_lists_but_no_host_service_declares_no_binding` | 带列表的无服务模块无绑定、列表照常替换 | 0.78 | ✓ |
| `…$a_text_leaf_and_an_initializer_cannot_reach_a_pending_call` | 文本叶与模型初始化器到达挂起点即具名拒 | 0.26 | ✓ |
| `ace_native::lower::plan1172_tests::the_deferred_drop_is_chosen_only_for_a_module_with_a_host_table` | 符号选择 | 0.04 | ✓ |
| `ui::ace_ac_host::tests::a_table_call_outside_a_dispatch_is_refused_as_reentry` | 派发外的表调用 `-1104` | 0.10 | ✓ |
| `…::admission_refuses_a_foreign_signature_an_ungranted_capability_and_an_unserved_service` | 三种准入拒绝逐字 | 0.09 | ✓ |
| `…::an_argument_past_the_text_budget_is_refused_before_the_host` | 超 1 MiB 实参 `-1109`，宿主零调用 | 0.08 | ✓ |
| `…::the_default_host_serves_exactly_what_it_lists` | 默认宿主恰服务 16 项 | 0.10 | ✓ |
| `ace_node_desktop_ac_host::a_replay_that_skips_a_journaled_call_is_refused_by_name` | 跳过日志调用的提交被拒，对照提交 | 0.47 | ✓ |
| `…::a_replay_that_changes_a_journaled_call_argument_is_refused_by_name` | 实参不符 `-1110` | 0.40 | ✓ |
| `…::a_dispatch_that_suspends_past_the_attempt_limit_is_refused_by_name` | 第 64 次重放后 `ac.host.attempt-limit` | 0.51 | ✓ |
| `…::a_dispatch_that_must_give_way_issues_no_external_effect` | 让位派发零副作用，纯读仍应答 | 0.30 | ✓ |
| `…::file_services_follow_the_checked_grant_of_the_instance`（扩展） | 增"只读下覆盖已存在文件被拒；授权后可替换" | 0.28 | ✓ |
| `…::the_code_editor_page_reads_the_real_cursor_through_the_host` | 改读入库夹具 | 0.83 | ✓ |
| `ace_node_desktop_ac_http` 三条（重测） | 原页 0.67、超时 1.11、关窗 0.63 | ≤1.11 | ✓ |

（auto-ui 集成用例的逐条数字取自已构建可执行文件的直接运行——距冻结提交仅差一处未用导入清理；逐条 ≤1.11s。）

`stage: goal | plan_id: PLAN-1172 | plan_revision: r1 | round: 3 | from: work | to: review | status: execution_done | outcome: pass | worktree: D:/autostack/.wt/lang-1172/auto-lang | commit: auto-lang 369c867466 / auto-ui 0f197add | next: review`

**2026-12-01 T-06 独立实施复审 r2：`needs_fix`（剩一处有界修复）。**

`stage: review | review_scope: final | reviewer_identity: 独立子代理上下文（与 r1 同一复审上下文；他人构建作业持续占用，未跑 cargo，只直接运行已构建的测试可执行文件）| plan_id: PLAN-1172 | plan_revision: r1 | outcome: needs_fix | worktree_path: D:/autostack/.wt/lang-1172/{auto-lang,auto-ui} | branch: plan-1172-dev | reviewed_commit: auto-lang 369c867466 / auto-ui 0f197add | base_commit: 65153b7cca / 28203cea | dependency_revisions: auto-down 456c86ac8、auto-web 5d974063b | spec_inputs: 8ec0f988037105ed / 4bf01298312eefbf / 4d9a8589b94a07e6 | acceptance_results: AC-01 pass、AC-02 pass、AC-03 pass（已交付边界）、AC-04 fail（R-08 未关）| findings: R-01..R-07、R-09、R-10、R-13、R-16 关闭；R-08 未关；R-12 半关；N-1..N-3；R-15(a)(b)(c) 仍仅推理 | next: work`

- **R-08 未关（修复空转）**：我用 `host_offset().is_some()` 判"有宿主表"，但构建上下文对每个模块都安装（无表时偏移为 0），谓词恒真——规范与计划里"无宿主表的模块保持 `mn_coll_drop`"当时为假。应改用 `host_present()`。
- **R-12 半关**：`cancel` 把 job 挪进待回收表，但其派发已消失、再无人轮询，槽位永不回收。
- **N-2（注记）**：重放合法地少发调用（如依赖重读的 `time.now` 的分支）也会被完整性检查拒绝——具名且安全，但规范只归因于交错派发。
- **R-15**：(a) record 内嵌列表句柄；(b) 原地替换元素文本后挂起；(c) 借另一 cell 的列表后 `GlobalSet`——均"需探针"。
- 其余：回归对 master 逐名一致；rustfmt 0 差异；无调试残留；新增用例均 ≤10s。

**2026-12-01 T-06 r2 修复（work 回合 2／3）。**

`stage: work | plan_id: PLAN-1172 | plan_revision: r1 | outcome: pass（修复就绪，待 r3 复审）| code_commit: auto-lang 5c270ee518、auto-ui 9a9e442d | task_ids: T-02..T-05 | blockers: 无 | next_responsible_role: review`

| ID | 修复 | 永久用例 | 结果 |
|---|---|---|---|
| R-08 | 谓词改 `host_present()` | 纯函数单测不变；一次性实测（`r08-check`，`ACE_DUMP_MIR` 追踪）：无服务的列表源 `LIST-DROP host_table=false symbol=mn_coll_drop`，模块大小回到与 master 相同的 55808 字节（之前多出的 512 字节正是空转修复引入的；我在回合 1 把它归因于文本运行时是**错的**，规范已更正） | 绿 |
| R-12 | trait 增 `reap()`，`settle()` 每拍先调；`UiAcHostProvider::reap` 回收已结束的待回收 job | 单测 `a_cancelled_job_is_reaped_by_the_next_pump`（真实本机连接，取消后 5s 内回收） | 绿 0.02s |
| R-15(c) | **真缺陷**：借用句柄的快照只存借用，回滚时拥有它的节点已被释放 → 写回悬垂句柄。改为**按节点拍快照**：同一节点只深克隆一次，其余 cell 经 `mn_coll_share` 各持一个引用；借用句柄经"视为拥有"的视图克隆；前 64 个列表 cell 参与去重 | `a_suspended_attempt_restores_two_cells_naming_one_list`；**突变检查**：换回按 cell 克隆后该用例变红（`a` 未被还原，长度 3≠2），恢复后绿 | 绿 |
| R-15(b) | 读码：本 epoch 分配的元素文本先被文本清扫释放，节点释放时再释放一次——文本运行时对未知指针只计 `invalid_frees` 并忽略，无二次释放。规范 L7 据此改写（`invalid`／`invalid_frees` 上升是预期，不能当判据） | `an_in_place_element_replace_before_a_pending_call_is_rolled_back`（挂起后元素回到 `seed`，重放后为 `new`） | 绿 |
| R-15(a) | 读码：根内的 record cell 若含列表字段，`layout()` 在构建期即具名拒（"holds a nested list field, which has no root-cell form"），故根 cell 不会出现；局部 record 不参与还原 | 既有拒绝对照 | 无需新用例 |
| N-2 | 规范 §9.3 写明"合法少发调用同样被拒" | — | 已改 |

回归：native 车道 11／7／11／11／2／7／13／3 全绿；auto-ui `ace_node_desktop_ac_host` 12/12、`ace_node_desktop_ac_http` 3/3、`ace_node_desktop_ac` 20/20、库内单测 5/5；无新增编译警告；三固定组在 `5c270ee518` 上的重跑见下一条记录。

**回归（冻结 auto-lang `5c270ee518`，`run-bo_7ne26`）**：`cargo t ace-native ace-source ace-abi` 447／424／23／19、1203／1201／2／1、380／351／29／8（测试 60.0s／9.8s／58.4s）；对 master 基线逐名 **0 新增失败**；多出的 12 条为 `acmod_host_lane` 11 条＋单测 1 条，全绿，单条 0.08–0.81s。起跑前机器被他人作业占用，等待 33 轮（约 11 分钟）后空闲才起。

**两次终审未过后的诊断（送 r3 前）。**

| 遗留项 | 之前的检查为何漏掉 | 受影响路径 | 这次的调整与验证 |
|---|---|---|---|
| R-08 符号门控 | r1 时我用"模块字节里搜符号名"作判据——运行时是静态链接的，该判据不可能判别；单测只测了纯函数，没有核对传给它的谓词在真实构建里取什么值 | `lower.rs` 列表 `GlobalSet` 臂；`acmod.rs` 的上下文安装 | 谓词改为 `host_present()`；在 `ACE_DUMP_MIR` 下输出实际选择的符号，用一次性构建实测 `host_table=false symbol=mn_coll_drop`，模块大小回到与 master 相同 |
| R-12 回收 | 修复只把条目挪了位置，没有为它建立任何轮询路径 | provider 的待回收表 | `settle()` 每拍先 `reap()`；真实本机连接的单测证明取消后被回收 |
| R-15 三项 | 从未被任何人实测，只停留在推理 | 列表快照与回滚 | (c) 实测为真缺陷（借用句柄悬垂），已按节点拍快照修复，并用"换回旧写法即变红"的突变检查证明用例能判别；(b) 实测良性并写入 L7；(a) 读码确认构建期已拒 |

自查每一闭包行现在都有一条"去掉修复就会红"的检查：R-01、R-02 的用例以复审者的探针 P1／P2 为蓝本（修复前必红）；R-03 的单测断言精确清单；R-08 有实测追踪；R-12、R-15(b)(c) 有新增用例。

`stage: goal | plan_id: PLAN-1172 | plan_revision: r1 | round: 4 | from: work | to: review | status: execution_done | outcome: pass | worktree: D:/autostack/.wt/lang-1172/auto-lang | commit: auto-lang 5c270ee518 / auto-ui 9a9e442d | next: review`

**2026-12-01 T-06 独立实施复审 r3：`pass`。**

`stage: review | review_scope: final | reviewer_identity: 独立子代理上下文（与 r1／r2 同一复审上下文；他人构建作业在场，未跑 cargo，直接运行已构建的测试可执行文件）| plan_id: PLAN-1172 | plan_revision: r1 | outcome: pass | worktree_path: D:/autostack/.wt/lang-1172/{auto-lang,auto-ui} | branch: plan-1172-dev | reviewed_commit: auto-lang 5c270ee518 / auto-ui 9a9e442d | base_commit: 65153b7cca / 28203cea | dependency_revisions: auto-down 456c86ac8、auto-web 5d974063b | spec_inputs: component-loadable-module 285398e2b1d41b54、native-instance-state c5bf5ccc523bdade、m2-ac-guest-host 3e0a66006b59929b | acceptance_results: AC-01 pass、AC-02 pass、AC-03 pass（交付边界见 §11）、AC-04 pass、AC-05 归 merge | pending_closeout_gates: code-editor 真窗复跑；D5 用户复核；KNOWN-DEBT 记账（D-1097-17／-20、64 cell 去重上限、L7 的 FREE-INVALID 计数）；向 1097 移交 | findings: R-01..R-16 全部关闭或登记；修复 2 未引入新缺陷 | evidence: 复审者重放 acmod_host_lane 11/11（1.17s）、ace_node_desktop_ac_host 12/12（2.05s）、ace_node_desktop_ac_http 3/3（1.77s）、库内单测 5/5（0.02s）；逐名比对 `run-bo_7ne26` 与 master 基线：54 条失败集合相同、0 新增；rustfmt 0 差异；仅有的新增打印是 `ACE_DUMP_MIR` 门控的 `LIST-DROP` 行 | next: merge`

闭包核对（复审者逐项对代码）：R-08 谓词 `host_present()` 与 `layout()` 的 `host_off` 同源；R-12 `reap()` 每拍先调；R-15(c) 按节点快照的引用计数在提交与回滚两条路径上都精确、失败路径无半成品、`mn_coll_share` 前置条件成立、单一拥有者路径行为不变；R-15(b) 良性（清扫与节点释放之间无分配，地址不会被重用）；R-15(a) 构建期已拒；N-2 已入规范。

**遗留（均归 merge 或用户，不阻断）：** code-editor 的真窗复跑；D5（adoption 默认授予）待用户复核；KNOWN-DEBT 记账；向 1097 移交；`ace_node_desktop_ac` 20/20 为 work 在修复 2 后的实跑数字（复审者未重跑）。

`stage: goal | plan_id: PLAN-1172 | plan_revision: r1 | round: 4 | from: review | to: merge | status: reviewed | outcome: pass | worktree: D:/autostack/.wt/lang-1172/auto-lang | commit: auto-lang 5c270ee518 / auto-ui 9a9e442d | next: merge`

**2026-12-01 T-07 合并（进行中）。**

`stage: merge | plan_id: PLAN-1172 | plan_revision: r1 | outcome: 进行中 | worktree_path: D:/autostack/.wt/lang-1172/{auto-lang,auto-ui}`

- `prepared`：复审基线 auto-lang `5c270ee518`／auto-ui `9a9e442d`；规范增量三文件的哈希 `285398e2b1d41b54`／`c5bf5ccc523bdade`／`3e0a66006b59929b`。master 自基点起分别前进 142／10 个提交（auto-lang 侧含 PLAN-1097 T-03 W2 落地，触及 `lower.rs`、`collections-runtime/src/lib.rs`、`native-instance-state.md`）。
- 变基：两仓 `git rebase master` 均无冲突；`git range-diff` auto-lang 11/11、auto-ui 10/10 提交全等（`=`）。变基后尖端 auto-lang `165997aa7f`、auto-ui `a47d2615`（旧→新：`5c270ee518`→`165997aa7f`，`9a9e442d`→`a47d2615`）。
- 合并方门禁（变基后尖端；起跑前机器空闲）：`cargo t ace-native ace-source ace-abi`（`run-eutxifzb`，测试 82.8s／17.1s／83.9s）450／427／23／19、1204／1199／5／1、380／351／29／8。ace-native 与 ace-abi 的失败集合与 master 基线逐名相同（0 新增）；ace-source 的 5 条红与**当前 master** 的新基线（`run-u7chpqk6`，1204／1199／5）逐名相同——多出的 3 条（`p1072_untyped_scalar_field_stays_rejected`、`p981_age_package_grammar_id_is_frozen`、`p981_grammar_ids_match_the_recorded_frozen_values`）是 master 前进中带来的，本分支未触及 `ace-core`。auto-ui（`a47d2615`，链接变基后的 auto-lang）：`ace_node_desktop_ac` 20/20（2.5s）、`ace_node_desktop_ac_host` 12/12（2.0s）、`ace_node_desktop_ac_http` 3/3（1.7s）、库内 `ace_ac_host::tests` 5/5（0.02s）——032 原页与 code-editor 夹具页经真实桥在变基后的配对上通过。

**2026-12-01 T-07 code-editor 真窗复跑（合并门禁的最后一项）。**

- 原页 `widgets/code-editor`（入库夹具）在真窗工具里**被桥的视图投影拒绝**：`source.age.component-duplicate: duplicate on CursorMoved handler`——页面自身有两个 `CursorMoved` handler（T-01 普查时该页的首错即此项）。引擎级装载（`AcGuestEngine::load`）不经过该投影，故 §11 的引擎级游标用例仍然成立。
- 用去掉那一个重复 handler 的净化副本（`plan-artifacts/plan-1172/code-editor.sanitized.at`）在变基后的配对上跑真窗：`engine=ac`、`frames_rendered=90`、`machine_dispatches=4`、`errors=[]`、`applies=16`；四次按钮派发（`ToggleWrap`×2、`ToggleVi`×2）在机器码里提交，`wrap`/`vi` 状态按点击翻转并读回。页面带着宿主表装载成功——未绑定会在装载期失败，故这条同时证明绑定在真窗链路上生效。
- **未覆盖**：游标移动（`Ln/Col`）需要真实输入事件，窗口工具的脚本无法合成 `oncursor`；`line`/`col` 保持初值 1。引擎级用例已用生产编辑器注册表的真实游标覆盖该读回。

**2026-12-01 T-07 合入与落地（最终）。**

| 检查点 | 证据 |
|---|---|
| `prepared` | 复审基线 auto-lang `5c270ee518`／auto-ui `9a9e442d`；规范增量哈希 `285398e2b1d41b54`／`c5bf5ccc523bdade`／`3e0a66006b59929b` |
| 变基等价 | 两仓 `rebase master` 无冲突；`range-diff` auto-lang 11/11、auto-ui 10/10 提交全等 |
| 落地 | auto-lang master `22625092bd`（后前进至 `f1aa7d3890`，只新增无关的计划文档）；auto-ui master `a47d2615`。两仓均 `merge --ff-only`，无合并提交 |
| 规范源校验 | `component-loadable-module.md` 与 `m2-ac-guest-host.md` 与复审输入**逐字节相同**；`native-instance-state.md` 的 §9 共 80 行与复审件**逐字节相同**（整体哈希不同，因 master 自己在 §8 加了 PLAN-1097 r55 的递归记录边界，原样保留） |
| 落地后冒烟 | 主检出 `f1aa7d3890` 上 `cargo t ace-native`：450／427／23／19（执行 74.4s）。23 红＝22 `sched_m2_1067`＋1 `console_out_native_1041`，与 master 基线同形；本计划的 12 条用例全绿 |
| 守卫 | `wt-guard.ps1` 对组内四个工作树均输出 clean |

落地时的一处对账：主检出上 `docs/specs/auto-ac/native-instance-state.md` 有另一会话（PLAN-1097 收尾）的未提交修改；为让 `--ff-only` 通过，我把**该文件**单独 stash、快进、立即 pop，并核对两边内容都在。其余主检出上的未提交改动（`docs/design/*`、`docs/plans/*`、`docs/specs/ace-migration/m2-autoui.md`）我未触碰、未提交、未丢弃。

## 11. 交接矩阵（向 1097 移交，2026-12-01）

配对版本：auto-lang `5c270ee518`、auto-ui `9a9e442d`。产物 `ac.mod/1`＋`ac.state/1`
（加法：`host`、`host_services[]`、`acmod.host.bind.v1`、表 `ac.host.table/1`）。复验命令见各行。

| 原页 / 用例 | 源与宿主路径 | 服务签名与权限 | 命令 | 调用／完成观测 | 状态与结果 | 首错 / 剩余 owner |
|---|---|---|---|---|---|---|
| `ui/032-handler-async-probe`（PLAN-702 原异步探针） | handler 内 `Http.post_json` → `auto.http.post-json.v1`；宿主 `UiHttpProvider` | `(str,str)->str`；`http.client` | `cargo test -p auto-ui-runtime --features ace-bridge --test ace_node_desktop_ac_http -- --test-threads=1` | 服务端恰 1 个 `POST /slow`（body `q=1`）；挂起期间 `Bump` 即时提交、Tick 计数；应答后 `Load` 发布 1 次 | `result` 由 `(idle)` 变为应答体；`errors=[]` | **已交**。真窗证据见 §9 T-05 记录 |
| 同上，超时 | 同上 | 同上 | 同上（`AUTO_UI_CHECKED_TIMEOUT_MS=250`） | 请求数 1；超时结算 `-1105` | 零提交；迟到应答丢弃；实例仍可用 | **已交** |
| 同上，关窗 | 同上 | 同上 | 同上 | 关窗取消在途 | 重开后迟到应答不落账不发布 | **已交** |
| 显式 `await`（`~int` 延迟函数）＋文本 helper | `native/tests/acmod_host_lane.rs` | `auto.http.get.v1`；`http.client` | `cargo t ace-native`（目标 `acmod_host_lane`） | 7 次表调用、3 次尝试；`seq` 逐次 | 两级传播下调用方不采纳零值 | **已交**（定向夹具） |
| `widgets/code-editor` | `CursorMoved` → `auto.widget.editor.cursor-line/col.v1`；宿主 `UiWidgetHostProvider`（页面已入库为夹具） | `(str)->i32`；`widget.editor` | `cargo test -p auto-ui-runtime --features ace-bridge,code-editor --test ace_node_desktop_ac_host code_editor -- --test-threads=1` | 每次派发 2 次宿主调用 | `Ln 8, Col 3` → `Ln 3, Col 4`（生产编辑器注册表的真实游标） | **已交**（无窗；真窗待复跑） |
| 文件读写（隔离夹具） | `File.read_text`/`write_text` → `auto.widget.file.*`；宿主 `FileSession` | `(str)->str`、`(str,str)->unit`；`widget.host` | 同上 `file_services` | 无授权 0 次到达文件系统 | 授权后读回、新建落在夹具内；越界/撤权拒绝 | **已交** |
| `ui/025-sys-monitor` | `back.api` 客户端内 `Http.get_json` + `json.*` | `http.client`、`json.value` | 普查 `plan1172_probe`（`plan-artifacts/plan-1172/wave2-1172.txt`） | HTTP lowering 通过 | init 未过 | 首错前移至 `PLAN-1167 T-01b2: str/record list elements need the owned-node bridge` → **D-1097-15 缺口 2** |
| `ui/015-notes`、`019`、`022`、`023` | `back.api` `.await` | — | 同上 | 未到 | 未到 | 前门 `verify source.type-mismatch: expected … found future`（生成的页面源缺 `.await`）→ **D-1097-11** |
| `ui/041-auto-edit` | `code_editor_*` ×26、`File.*` | — | 同上 | 未到 | 未到 | 前门 `text source.syntax: expected fn, found widget` → owner 待定（非本计划） |
| `ui/027-file-manager` | `write_text` ×1 | — | 同上 | 未到 | 未到 | `bind source.module-missing: components::native_directory` → owner 待定（非本计划） |
| router（018/019/021/023、widgets/filetree、sidebar） | 隐藏 navigation cell | 无需服务 | — | — | — | 无宿主服务需求；各页首错为其它债务 |

## 10. 待澄清事项与设计决定

T-01 的待澄清项（事件队列与事务的可复用程度、可取消与已提交副作用的区分、兼容版本策略、W2 原页实际使用的 router/file 符号）已在设计评审中定清（§9 冻结合同）。以下决定**供用户复核，可逆**：

| ID | 决定 | 理由 |
|---|---|---|
| D1 | 挂起期间允许同实例其它派发交错提交；每实例 1 个在途挂起派发，第二个在下一个可挂起或有副作用的调用处静默让位（`Dropped(HttpBusy)`） | 与 AV 停放规则一致 |
| D2 | `time.now-sec` 不入日志，重放重读 | 日志只保证外部副作用 |
| D3 | `.Init ->` 是普通消息 handler，可挂起重放；生成的根初始化入口、seed、文本叶不得到达挂起点 | 页面在 `on Init` 取数 |
| D4 | 回执能力名不带版本后缀，授权比较按去后缀的名字 | 回执取自宿主导入声明 |
| D5 | adoption 时默认提供 `UiAcHostProvider` 并授予 `http.client`、`widget.editor`、`widget.host` 三项能力 | 与 AV 臂装载时默认装 HTTP／控件 provider 同一策略；收紧时由宿主先 `stage_ac_host` |
| D6 | 文件服务的创建与替换都需要 `create` 授权 | `FileSession` 无独立的"覆盖"权限位 |

具名限制（规范 `native-instance-state.md` §9.5）：L1 重放重读挂起点前的状态、L2 `time.now` 重读、L3 路径或实参不符即 `journal-mismatch`、L7 `GlobalTake` 后回滚使 `invalid` 计数上升、L8 共享列表节点回滚后失去别名、L9 storage 提交失败时根已提交、L10 带列表的单源 `node` 不接纳宿主原语、L11 即时副作用不在事务内、L12 列表快照／退役表／暂存表为进程级静态。

候选债务（既有，非本计划引入；merge 时记入 KNOWN-DEBT）：F1/F2（§9 T-01 记录）；`ace_ac_guest.rs` 两条既有编译警告（`root_mut` 未使用、`let mut engine`）。

**材料对账（2026-12-01 收尾）。** `plan-artifacts/plan-1172/` 内的原始证据已在 §9 折叠为命令、退出码与关键数字；保留内容：设计稿与四轮评审结论（§9）、页面普查（86/107 与两份基线对照）、真窗证据（`window-evidence.json` 的 250 帧／26 派发／服务端 1 请求；code-editor 净化副本的 90 帧／4 派发）、R-08 三方字节对照（13312＝13312、列表源 55808＝55808）、`run-eutxifbo`／`run-bo_7ne26`／`run-u7chpqk6` 等 gate 结果。构建中间产物随工作树删除，不回收。无具名未解决项需要保留本地作用域（三条债务已入 KNOWN-DEBT）。

**2026-12-01 T-07 清理与收据（最终）。**

| 检查点 | 证据 |
|---|---|
| `archived` | `docs/plans/archive/1172-ac-host-stateful-services.md`，`status: archived`，7/7 任务；四个相对链接从 `archive/` 解析通过；引用方（985、KNOWN-DEBT）已指向归档路径并入库 |
| `cleaned` | 四个工作树移除前 `wt-guard.ps1` 均 clean；两仓开发分支尖端均已是 master 祖先且工作树零脏；`plan-1172-dev`（两仓）已删；组目录 `D:/autostack/.wt/lang-1172/` 已删；`plan-artifacts/plan-1172/`（8.9 GB、11 505 个文件）已删，登记表记 `deleted-at-merge` |
| 主检出状态 | 本计划的改动均已入库；主检出上其余未提交改动属其他会话，未触碰 |

`stage: merge | plan_id: PLAN-1172 | plan_revision: r1 | outcome: pass | delivery_commit: auto-lang 22625092bd（master 现状 f1aa7d3890 起算已含）、auto-ui a47d2615 | canonical_specs: docs/specs/auto-ac/component-loadable-module.md、docs/specs/auto-ac/native-instance-state.md、docs/specs/ace-migration/m2-ac-guest-host.md | archive: docs/plans/archive/1172-ac-host-stateful-services.md | cleanup: done`

**部署观察（landing ≠ deployment）**：本次未触发任何 release／打包／生产重启——它们不在本计划的授权交付范围内。AC 模块由宿主在使用前从源码构建（`acmod::build_root`），故已落地的代码在下一次装载/构建时即生效；`plan-artifacts` 中曾用的 `runtime-release` 运行时库是仓库既有工具配方产物，随工作树删除，下次 `cargo t` 会按需重建。

**批量回归到期检查**：`cargo t all` 的到期触发条件是「新交付计划编号为 10 的倍数，或达成具名里程碑」。1172 不是 10 的倍数；本次未新增具名里程碑。**不到期**，不触发批量回归（主检出上已跑过 `ace-native` 单组冒烟作为落地主检的可用性检查）。

## 12. 完成摘要

**已交付（2026-12-01）。** AC 机器码经宿主注入的受控回调表调用宿主态服务，并在真实 Iced 宿主里完成请求、返回值读回与状态发布；宿主按实例与世代管理挂起、恢复、取消与迟到结果。

- 契约（加法，`ac.mod/1`／`ac.state/1` 不升版）：回执 `host`／`host_services[]`、导出 `acmod.host.bind.v1`、表 `ac.host.table/1`、入口状态 `1`＝挂起、宿主状态字 `-1101..-1112`。
- 恢复模型：重放式（不做帧挂起）。每次服务调用取尝试内递增 `seq`，遇 PENDING 回滚并以 `1` 退出；宿主结果就绪后从入口重放，日志命中不再执行 ⇒ 已发出的外部副作用恰一次、状态写入恰一次；重放少发或多改调用都具名拒（`ac.host.journal-mismatch`）。
- 事务扩展：可挂起入口对列表按**节点**深快照（先于文本 epoch，多 cell 指向同一列表时共享克隆、别名保留）、`GlobalSet` 旧节点退役引用、`storage.set` epoch 内暂存、回滚补释放进入 epoch 前分配的缓冲、退役表溢出毒化。
- 宿主侧：`AcHostProvider`／`HostRuntime`、按派发日志、逐实例绑定与世代、AV busy 规则（第二个挂起派发在下一个可挂起或有副作用的调用处让位且不发请求）、撤权、关窗取消、取消 job 回收；默认 `UiAcHostProvider` 经既有 `UiHttpProvider`（受检超时）与共享 `UiWidgetHostProvider`，文件按实例 `FileSession` 授权（创建与替换都需 `create`）。
- 证据：`acmod_host_lane` 11 例、`ace_node_desktop_ac_host` 12 例、`ace_node_desktop_ac_http` 3 例、库内单测 5 例，全部 ≤1.11s；原异步探针页 `032` 与 `code-editor` 页在真实桥与真窗中实跑；全量页面普查 84 → 86/107 无回退。
- 三轮独立复审后 `pass`；两仓快进落地、规范逐字节校验、守卫 clean、材料已对账删除。

**未覆盖／转出**：025 真页首错前移至 D-1097-15 缺口 2（归属不变）；带 `await` 的四页（015/019/022/023）仍停在前门（D-1097-11），本计划的 await 通路以同形夹具验证；`code-editor` 游标移动需真实输入，真窗只验到装载与按钮派发；router 在 W2 走隐藏 navigation cell，无需服务；文件服务在 027/041 两页因更早的其它债务未到调用点。债务登记见 KNOWN-DEBT `D-1172-01..03`。

## 附录：PLAN-1074 W3 转出接收（2026-12-01 用户裁定）

PLAN-1074 `UI-W3-A2R` 以 **80 通 ＋ 2 转出**签收；下列两页自 W3 分母转出到本计划（AC-HOST B 层）线，原 W3 证据不充 PASS：

| 页 | 首错 | 需要的 B 层面 |
|---|---|---|
| `012-clock` | `auto.widget.storage.get.v1` 在 A2R compute surface 外 | A2R/宿主的 storage get/set 桥接与作用域 |
| `013-todo` | `ace.desktop.todo-binding: host has not granted the local Todo service` | 本地 Todo 服务授权（ASE M0 ServiceBinding）接入产品窗口/包桥 |

两页的 A2R 模块已能构建（012 走 collections lane；013 的 state cell 已由模块 static 派生），卡在宿主服务。接收方须按 W1/W2 原行在原产品入口真窗复验（帧、交互、错误、资源），完成后回补 W3 台账；本计划已归档，实际执行由后续 host-service 计划承接。债务登记见 `KNOWN-DEBT-AND-RISKS.md` D-1074-03。
