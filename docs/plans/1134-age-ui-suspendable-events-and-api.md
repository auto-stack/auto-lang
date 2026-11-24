---
plan_id: PLAN-1134
status: drafting
feature_name: AGE 可挂起事件与异步 API（025）
author: [codex]
created_at: 2026-11-24
updated_at: 2026-11-24

plan_revision: 1
supersedes_spec_components: [docs/specs/ace-migration/component-event-sessions.md, docs/specs/stdlib/design/api-transport-contract.md]
new_spec_components: []
touched_goals: [GOAL-002, GOAL-007]

affects: [ace-migration, stdlib, auto-lang/vm]
current_step: 0
total_steps: 6
---

# PLAN-1134 · AGE 可挂起事件与异步 API（025）

## 0. 变更摘要

r1 待审。实现 [Design 61 §2–3](../design/61-age-ui-async-and-viewport-query.md)，以 025 的真实系统采集和结束进程操作验证。交付的普通请求/应答客户端由 [PLAN-1135](1135-age-ui-viewport-query-photo-gallery.md) 消费。

## 1. 目标

- 保持 `on event -> { … }` 写法，以 `.await` 显式等待，允许同一实例的无关事件在等待期间提交。
- UI 从同一份 `api.at` 获得异步客户端。同步和异步服务实现分别可走 merged 与 split，主线程等待时仍能交互。
- 正式 ACE/AV + Iced 打开原 025，保留真实刷新、选择、排序、授权结束进程和关闭。受检 A2Vue 实际生成与 Chrome 验证 split 客户端及等待语义。首期只交普通有限载荷请求/应答，保留 HTTP 流和上传的既有入口。

## 2. 架构方案

复用受检组件会话的增量派发、事件世代、挂起/续跑。每个实例的状态归 owner，每次事件有独立终态。UI 导入适配器生成 `~T`，HTTP agent 或进程内服务 owner 执行请求，通过同一完成与唤醒契约返回。短 handler 在 owner 上执行，持续解释器计算按预算切片。服务 owner 或有界 worker 承担同步阻塞原生调用。

## 3. 技术栈

Auto 源与受检 ACE/AV 事件程序、Rust 宿主、Iced/Windows、受检 A2Vue、生成 TS 和 Chrome。语言及 `api.at` 契约归 AutoLang，组件宿主、生成端接线和 025 归 AutoUI。外部生成依赖先按已钉版本消费，由 T-01 核实实际 owner。

## 4. 需求分析与背景调查

- 设计基面为 AutoLang `c48b84974`、AutoUI `3a933aa9`。语言、UI 与工具边界见 [总览](../specs/overview.md)、[ACE 组件会话](../specs/ace-migration/component-event-sessions.md)、[后端装配](../specs/stdlib/design/backend-assembly.md)。现行 `host_bridge::call_host` 直接调用注册函数。
- [AutoUI PLAN-112](../../../auto-ui/docs/plans/archived/112-autoui-sys-monitor-av-vue.md) 的真实桌面验收选择旧 VM/Iced。原项目受检 AV 入口有历史准入缺口，T-01 以当前版本复核并定位正式 AV/Iced、双模式服务 owner 及最小接线。超出计划范围的上游缺口附原入口、最小复现、实际 owner 与交接顺序。
- `examples/ui/025-sys-monitor/src/front/{app,sys_store}.at` 的 Tick/Refresh 调用 `system_snapshot`，并触发排序、选择和确认。`src/back/api.at` 的 `system_snapshot`、`kill_process` 当前返回普通值。既有 `plan112_av_upstream_status`、`plan112_*sys_kill_policy`、`plan112_a2vue_lane_store` 和 `plan108_http_lane` 可复用。
- 本轮授权为设计与验收草拟，等待用户审阅后执行。拟用 `D:/autostack/.wt/lang-1134/{auto-lang,auto-ui}`，每仓 `plan-1134-dev`。实施与证据路径遵循仓库约定。

## 5. 详细设计

- T-01 从真实启动链追踪源入口、受检 handler、客户端适配器、服务 owner 和重绘，冻结两仓与依赖身份。在范围内复核正式执行链及同步阻塞调用的线程归属，给出可复查入口和接线清单。超出范围的缺口须明确处置后才能关闭相关验收。
- T-02 为每实例管理有界队列与每事件终态。挂起、切片和续跑共享生命周期。增量提交保留无关字段，同字段冲突拒绝提交。释放旧代次与已终结事件的结果。读取按键合并，确认和写按键串行或具名过载。
- T-03 在受检 `api.at` UI 导入和生成路径上落实 `~T`。merged 发给进程内服务 owner，split 走真实 HTTP，统一普通结果、业务拒绝、超时和过载。迁移 025 读取和确认入口，沿现有结束进程能力检查。

### 规范增量

| delta_id | 方式 | 目标 | 规则变化与理由 | 验收 |
|---|---|---|---|---|
| SD-01 | modify | `docs/specs/ace-migration/component-event-sessions.md` | 从既有 HTTP 支持扩展已验组件事件挂起、并发续跑、字段提交及终态 | AC-01、AC-03、AC-04 |
| SD-02 | modify | `docs/specs/stdlib/design/api-transport-contract.md` | 记录客户端 Future 的类型生成、双拓扑执行、取消与权限以及适用端点 | AC-02、AC-03、AC-04 |
| SD-03 | modify | `auto-ui/docs/specs/runtime/ace-package-widgets.md` | 记载受检宿主入口、唤醒与非阻塞派发的已验范围 | AC-01～AC-04 |

## 6. 测试设计

以下验证均待实施。准备、构建、运行和清理分开计时，记录路径、版本、候选产物和已执行用例。真窗性能用固定窗口、同输入和同仪表配置，分别报告旧 VM 对照和 AV 交付结果。

| 用例 | 任务与验收 | 实际入口与输入 | 可判别结果 |
|---|---|---|---|
| V-01 | T-02 / AC-01 | 受检编译及真实组件会话。保留原 `on`，直接/嵌套 helper 内等 Future，增加无 await 地把 Future 当 `T` 的输入和短同步 handler。 | 事件语法不变，合法路径正确完成，错型在源位置具名拒绝。一个在途事件期间另一个事件提交，空闲宿主在完成时被唤醒。 |
| V-02 | T-03 / AC-02 | 通过实际生成的客户端调用分别返回 `T` 和 `~T` 的端点，merged 走进程内，split 走真实回环 TCP。为同步原生服务设置门闩，记录 UI 与服务执行线程、服务入参与调用次数。 | 客户端均为单层 `~T`，业务结果与错误一致，同一调用只执行一次。门闩未释放时 UI 仍完成一次输入到绘制。merged 服务在独立 owner 上执行，split 代理记录真实请求。 |
| V-03 | T-02/03 / AC-03 | 真实事件桥接与服务入口。让 A 后回、B 先回，覆盖不同字段和同字段交错、关闭、重挂载、超时、队满和写在途取消。用长解释器计算验证切片。 | 各序号终态一次。无关字段均保留，同字段陈旧提交具名冲突。合并读只发布最新值，已开始的写只执行一次。过载可观察且 UI 入队返回。旧结果不写入新代，资源可回收。切片之间可处理输入。 |
| V-04 | T-04 / AC-04 | 正式受检 Windows AV/Iced 入口运行原 025，两种拓扑各执行。真实采集进程并交互。经同一生产调度点延迟采集，门闩保持至少 1 秒，在确认采集已开始后注入选中/切视图等控件输入。单独重放等待中关窗。拒绝和放行使用专用测试进程。 | 实际行与稳定 PID 匹配，确认有授权时只操作目标进程，拒绝时目标存活并完成对话框收尾。慢采集期间发生可见提交和绘制，关闭后旧结果零发布。记录输入到绘制 P50/P95/最大、耗时分段和消息泵结果。 |
| V-05 | T-04 / AC-04 | 受检 A2Vue 正式生成、生产构建和 Chrome。使用绑定同端点的定向页面，经真实 HTTP 延迟响应。重放 025 的旧 VM 路径。 | TS 客户端和调用端按声明生成。网络未完成时另一交互改变可见状态，迟到结果受版本约束。旧 VM 的刷新、选中、拒绝与收尾可复现。 |

语言最终门禁按实际改面用 `cargo t ace-source ace-av api auto-api-gen`，改到共享 lowering 或旧 VM 时纳入 `ace-lowering` 或 `vm`。AutoUI 定向使用既有测试目标和 T-02～04 的实际入口回归。Windows 按仓库裁定具名排除 Linux/WSL。原 025 真窗和浏览器分别登记，定向夹具用于补充断言。

## 7. 验收标准

| ID | owner_stage | 标准 | 验证 |
|---|---|---|---|
| AC-01 | work | 默认可挂起的 `on` 支持源内与调用链等待，保持短事件派发及显式 `.await` 规则。等待期间可提交独立输入。 | V-01 |
| AC-02 | work | 两种部署使用同一生成客户端类型。同步慢后端在 merged 远离 UI 线程，split 实际走 HTTP，业务返回和错误一致。 | V-02 |
| AC-03 | work | 并发、过载、冲突、超时和卸载有明确终态，旧回包不覆盖当前状态，写按真实终态处理，事件资源可回收。长解释器计算可让出 UI。 | V-03 |
| AC-04 | work | 原 025 在受检 AV/Iced 两种模式完成刷新、排序、选择、授权拒绝/放行与关窗。每模式至少 20 次门闩期间的真实输入到绘制样本，逐次在门闩释放前呈现。拟定同机门槛为输入到绘制 P95 ≤250 ms，`WM_NULL` 250 ms 探测零超时。受检 A2Vue split 和旧 VM 兼容对照通过。 | V-04、V-05 |
| AC-05 | review | 从冻结代码和实际入口独立复核 AC-01～04，重建线程与终态证据，确认原授权、可复现失败对照和规范增量。 | 逐条绑定评审提交与证据 |
| AC-06 | merge | 交付源和生产入口身份可复查，沉淀已验规范。归档时更新设计和后续计划指向本计划的链接，完成工作树及材料清理。 | 收据、规范、交付提交核对 |

## 8. 执行步骤

实施前有原生 TODO 工具时登记下列任务 ID，按依赖执行。

- [ ] T-01 复核 025 受检启动与服务接点
  - work。覆盖 V-02/V-04 的入口准备。冻结同机旧 VM 基线与 AV/Iced 两种拓扑，给出真实接点、当前阻断和最小接线设计。
- [ ] T-02 接通默认可挂起的事件派发
  - work，依赖 T-01。编译、owner 唤醒、增量提交和多事件终态。执行 V-01、V-03 的事件断言。
- [ ] T-03 交付生成客户端和双拓扑适配
  - work，依赖 T-01/02。执行 V-02、V-03 的服务断言，迁移 025 的读/写入口。
- [ ] T-04 重放 025 真窗与受检 Vue
  - work，依赖 T-02/03。使用生产产物执行 V-04/05，按 AC-04 记录全部样本及原行为。
- [ ] T-05 独立复审调度、服务与授权
  - review，依赖 T-04。复核 AC-05 和 SD-01～03。
- [ ] T-06 合入并交接 PLAN-1135
  - merge，依赖 T-05。执行冻结改面并集并沉淀规范，登记可消费的生成客户端与双拓扑交付身份，按 AC-06 收尾。

## 9. 复审记录

- 2026-11-24，`stage: new` · `PLAN-1134:r1` · `outcome: blocked`（待用户审阅设计和验收，尚无实施授权）。本稿新增 T-01～T-06、AC-01～AC-06。确认后进入 work/T-01。

## 10. 待澄清事项

- 审阅项为原 025 的双模式受检 AV 真窗门、等待期间的字段增量提交规则，以及 AC-04 的实窗采样口径。原 025 的当前受检准入与服务适配器路径由 T-01 实测。相关缺口影响已确认范围时，按实际 owner 提交证据与修订选项。
