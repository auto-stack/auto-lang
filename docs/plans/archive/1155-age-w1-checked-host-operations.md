---
plan_id: PLAN-1155
status: archived
feature_name: W1 AV 受检宿主操作补证
author: [Codex]
created_at: 2026-11-28
updated_at: 2026-11-29
plan_revision: 1
current_step: 8
total_steps: 8
depends_on: [PLAN-1071, auto-ui/PLAN-131]
supersedes_spec_components: [docs/specs/ace-migration/m2-autoui.md, docs/specs/ace-migration/m2-stdlib-io.md]
new_spec_components: []
touched_goals: [GOAL-002]
---

# PLAN-1155 W1 AV 受检宿主操作补证

## 0. 变更摘要

2026-11-28 用户要求把 985 r40 的 W1 剩余工作合成三个计划，只立项。本计划承接通知、012 包面存储及在原入口仍可复现时的 030 选档宿主动作。r1，0/8。

2026-11-29 执行中：T-01～T-05 已交付（通知三页收据、012 包面存储宿主、030 dialog_open 合同恢复、012 组件入口预算档修复并移交 D-1155-01 给在途 1153）；T-06 固定组回归进行中。实施树 `D:/autostack/.wt/lang-1155/{auto-lang,auto-ui}`（plan-1155-dev），AutoLang 侧 4 提交、AutoUI 侧 3 提交；证据 `D:/autostack/plan-artifacts/plan-1155/`。

## 1. 目标

- 原 Toast、Sonner 的受检处理器能通知正确会话，运行读回提示出现、消失或关闭。复验 alertdialog 的 Cancel／Continue 还会依原源更新状态。
- 012 的包面 `storage.get/set` 抵达拥有存储的宿主，保留隔离、失败和生命周期边界。另按 W1 登记组件入口复验 012 并登记两条结果。
- 030 按 116 登记的包面和媒体准备复验。若仍报 `dialog_open`，修回原合同的受检动作或取消表现，再重跑原播放与定位。
- 1146 保持同组件 handler 调用分工。1152 保持 index 和图表页分工。985 统一 §14 和最终签发。

## 2. 架构方案

复用 AGE 的受检宿主白名单、现有宿主和实例生命周期。通知按原名、签名、参数和效果映射，优先复用已注册通道；存储跟随拥有该会话的宿主。030 先比对 116 的已交受检选档和取消合同，再决定恢复接线还是仅补收据。三组能力单独验证。拟以 AutoLang 为写面；若复现确认缺 AutoUI 消费接线，记录准确接口和涉及文件，在后续实施合同中限定为本组最小桥接，原页面源码继续只读。

## 3. 技术栈

AutoLang `ace-core` 的 `source/age_component.rs`、AGE 包绑定和 AV 宿主能力目录，`ace-av-core/src/host.rs` 的运行边界；AutoUI 受检宿主、`ace_node_desktop_window`，AutoOS Gallery 原页。实施树拟用 `D:/autostack/.wt/lang-1155/auto-lang`、`plan-1155-dev`，同组 AutoUI 验收。证据放 `D:/autostack/plan-artifacts/plan-1155/`。

## 4. 需求分析与背景调查

本轮授权起草，状态为 `drafting`。规划基面 AutoLang `bb3880e5f`、AutoUI `bb1b3d7c`、AutoOS `e1ab981`。开工重钉原源、可执行件、后端、存储和媒体夹具。以下为归档及源核查，尚无本计划实跑。

- 131 记录外部 `toast()` 令处理器缺席，Toast／Sonner 只取到展示级。原 Toast 页还有具名变体及 `position`、`duration`，选受检原源实际出现的形状覆盖。alertdialog 同一个 handler 更新 `show` 并调用通知。[131 归档](../../../auto-ui/docs/plans/archived/131-w1-av-missing-row-receipts.md) · [Toast 源](../../../auto-os/widgets-gallery/src/front/pages/toast.at) · [alertdialog 源](../../../auto-os/widgets-gallery/src/front/pages/alertdialog.at)
- 012 包面历史首错为 `storage calls require the owning host`。W1 登记的组件入口带 `P105_MEM_BACKEND=1`，两次 `ADnH` 的读回为 `a_h 7→6→5`。组件面的列表字段门已由 131 T-20 放行，有效性按本例重跑；1151 修的是裸 `List` 值参数。若后续只剩同组件 handler，交 1146 T-04。[105 原验收](../../../auto-ui/docs/plans/archived/105-autoui-u03-local-interactive-apps-av-vue.md#L1213) · [1146 T-04](1146-age-component-notes-015-av-replay.md#L105)
- 030 的包面曾报 `unknown function dialog_open`，组件面曾报列表字段。登记入口是 116 的包面窗口，包含媒体行为和选档按取消合同的具名边界。[116 原入口](../../../auto-ui/docs/plans/archived/116-autoui-media-players-av-vue.md#L869) · [985 r40](985-ace-m2-certification.md) · [移交台账](KNOWN-DEBT-AND-RISKS.md#L5781)

## 5. 详细设计

通知闭包限原页实际调用的受检名和签名，保留其它外部处理器具名边界。测试从作者消息到宿主动作、可见通知和关闭状态的完整链。存储先确认所有者、作用域和退出后的状态，使用隔离临时数据验证读写及权限拒绝。复验 012 的 `--source` 和 `--project` 分开记录。030 的组件首错用于定位共享能力，正式验收仍绑定原包面、真实媒体和已有选档／取消规则。遇到可共用的列表或 handler 缺口，用实际首错和入口证据移交给对应计划。

### 规范增量

| ID | 动作 | 目标 | 拟登记规则 | 验收 |
|---|---|---|---|---|
| SD-01 | modify | `docs/specs/ace-migration/m2-autoui.md` | 通知通过受检名派发的限定效果、窗口可见结果和失败边界，及 030 若需改动的已验接线 | AC-01/03/04 |
| SD-02 | modify | `docs/specs/ace-migration/m2-stdlib-io.md` | 012 所需包面存储的宿主归属、数据隔离和缺宿主诊断 | AC-02/04 |

## 6. 测试设计

AutoLang 固定组 `cargo t ace-source ace-av ace-host`。实际宿主签名和未授权用例将由 T-02/T-03/T-04 定稿。窗口回放采用单实例，记录 `--evidence`、事件与宿主效果的独立读回。以下全部待跑。

| 用例 | 入口及依赖 | 可观察验收 |
|---|---|---|
| V-01 · Toast | 原 `auto-os/widgets-gallery/src/front/pages/toast.at`，131 的窗口 `--source`、`P105_MEM_BACKEND=1`，复用原触发和读回路径 | 实际按钮触发后，通知文字、原例涉及的类别、位置和时长可核对，按时消失。未登记宿主名、错误签名和其它窗口隔离作负控 |
| V-02 · Sonner | 原 `sonner.at`，同 Gallery `--source` | 点击后看到 `Event has been created`，一条通知、可依原交互关闭；关闭后无晚到提示 |
| V-03 · alertdialog | 原 `alertdialog.at`，同 Gallery `--source` | 分别打开再 Cancel／Continue。各自产生一次通知，`show=false`，遮罩退出，原取消及确认行为可读回 |
| V-04 · 012 包面 | 原 `012-clock/src/front/app.at` 用 `--project`，按当前受检接口接拥有存储的会话和隔离临时输入 | 装载、读回已知闹铃数据、合法写入可重新读到；缺宿主和越出作用域具名拒绝，无侧写 |
| V-05 · 012 W1 | 同一原项目用 105 的 `--source`、`P105_MEM_BACKEND=1`，沿原点击脚本或冻结后的等价实际站点 | 装载后走 `ADnH` 两次，字段 `a_h 7→6→5`。若停在共同 handler，按 1146 T-04 跟踪并复跑 |
| V-06 · 030 | 原 `030-video-player/src/front/app.at`，116 的 `--project`、媒体根、原后端及已准备 libmpv。组件面另取低成本首错对照 | 记录包面的原首错或通过。原样播放、定位、停止或关闭有状态读回，选档保持 116 的取消合同。只有登记入口仍报 `dialog_open` 才实施该动作的恢复 |
| V-07 · 宿主边界 | 分别用有／无宿主、非法参数、关闭会话或第二会话的最小案跑受检执行与派发路径 | 只对授权实例产生适用效果；拒绝具名、无残留派发，既有外部处理器边界保持 |

## 7. 验收标准

- **AC-01 · work** V-01～03 取得原页操作和读回收据。
- **AC-02 · work** V-04 与 V-05 各按自身入口验收，存储所属宿主、读写和权限边界可复验。
- **AC-03 · work** V-06 保有原媒体与取消口径，记录 `dialog_open` 是否实际需要修。
- **AC-04 · work** V-07、固定组和相关 AutoUI 用例通过，规格候选覆盖实际能力。
- **AC-05 · review** 独立复核宿主授权、调用与效果、原入口和规范。
- **AC-06 · merge** 落地核验、沉淀规格和按例回填 985 §5／债务，归档供 985 消费。

## 8. 执行步骤

开工前有原生 TODO 工具时登记任务 ID。T-01 各入口可分别取证。T-02 通知、T-03 存储、T-04 030 复验互相可并行，窗口使用单实例错峰。同一宿主目录或 binder 文件的改动串行整合。

T-01 与 [1153](1153-age-w1-source-parsing-and-binding.md)、[1154](archive/1154-age-w1-av-types-and-ownership.md) 的基线可同步取证。通知和包面存储不以 1146 T-04 为开工前提，T-05 仅在复验确认同因时挂对应回放依赖。

- [x] T-01 冻结原入口和现有宿主能力
  - work，AC-01～03。核版本、首错、原页动作和当前可用的宿主入口。
  - [✅ 2026-11-29] 版本钉：AutoLang worktree `D:/autostack/.wt/lang-1155/auto-lang`（`plan-1155-dev`，base f970f35cd = master HEAD）；AutoUI 主检出 38a40b7a（自规划基面 bb1b3d7c 漂移，期间 ace_source_prep 仅 1154 一个相关提交）；AutoOS e1ab9815（未漂移）。原页形状已核：toast.at 6 角 position/duration 具名变体、sonner.at `Event has been created`、alertdialog.at 同一 handler 更新 `show` 并 toast；012 包面 `clock.alarms.0..4` 字面键；030 `player_store.at:427` `dialog_open(...)`。现有宿主入口：受检目录 `WIDGET_HOST_OPS`（core/widget_host_ops.rs）+ AV 镜像 `av-core/src/widget_host.rs` + AutoUI `ace_widget_host.rs` provider；legacy `__toast` 通道（`\x1E`/`\x1F` 4 段编码，host.rs:1624）受检面无对应；存储包面仿真 `rewrite_host_storage`（ace_source_prep.rs:3127，模型字段非真宿主存储）；`dialog_open` 已被 116 合同改写为空串（首错静态面已吸收）。详证 `D:/autostack/plan-artifacts/plan-1155/t01-baseline.md`。
- [x] T-02 接通通知并取三页收据
  - work，AC-01/04。依赖 T-01 的 Gallery 基线。关闭 V-01～03。
  - [✅ 2026-11-29] 路线判定：受检宿主效应（AutoLang 目录+AV op）实测被事件道双重边界拒（Atom 描述子无 `eval` 语句形/`unit` 类型；授予集固定无 `widget.host/1`）——即 116 R-23 记过名的语言面，按 §2/§10 预案改走状态桥最小接线（AutoUI 单仓，AutoLang 仓零改动，详证 `plan-artifacts/plan-1155/t02-design.md`）。实现：prep `rewrite_toast_notify`（toast 家族→`__toast` 追加赋值+字段注入）；桥 `diff_and_apply` 水位线尾巴消费；宿主 `checked_toast_step`（BridgeTick 编排：压栈/到期/日志）；evidence 增 `checked_toasts`/`checked_toast_stack`。V-01 toast.at 13 处理器全派发、类别/位置/时长正确、2s 通知 +2115ms 到期、在栈快照正确；V-02 sonner 连发同文不重复去重；V-03 alertdialog 同 handler 状态更新+通知、Cancel/Continue 各一；负控 `toast.custom` 处理器具名丢弃（`no on cancelAction handler is declared`）。单测 4/4（prep 形状/边界、邮箱生命周期）。证据 `plan-artifacts/plan-1155/t02/`。
- [x] T-03 接通 012 包面存储
  - work，AC-02/04。依赖 T-01 的包面基线。独立验所有者、成功与拒绝，关闭 V-04。
  - [✅ 2026-11-29] 复现原首错：`--project` 装载报 `source.age.handler-effect: storage calls require the owning host`（包面 widget 单元不过 105 的存储仿真）。修：AutoLang 目录登记 `storage.get/set`（dotted 接收者 `storage`）+ `Time.now_sec`（dotted 接收者 `Time`，同页下一首错）为 `widget.host/1` 宿主 op；age_component 存储守卫对**已登记**动词放行、未登记仍具名拒；av-core spec/dispatch/trait + provider 进程级宿主存储（作者命名空间键、空键/保留分隔符键/超长值具名拒、未写键回空串=legacy 口径、生命周期=进程级随宿主）；TS runtime 回退图（无宿主不 trap）。V-04 回放：装载 errors=[]；Init 读空存储回 ""（5 槽）；AAdd 写 "07:30" 后经宿主两次 Init 重读仍为 "07:30"（写→宿主→读回闭环）；单测 4/4。边界：持久化=进程级（不跨重启，具名记入债务候选）。证据 `plan-artifacts/plan-1155/t03/`。
- [x] T-04 复验 030 并按需续接宿主动作
  - work，AC-03/04。依赖 030 的 T-01。V-06 原入口已通过时直接留证；实际首错为 `dialog_open` 时恢复 116 合同。
  - [✅ 2026-11-29] 登记入口实跑**仍报原首错** `source.module-symbol: unknown function dialog_open`（`--project`/load_app 单元链只过 `prepare_store_units`，不过带 `rewrite_vm_natives` 的 `prepare_package_source`，116 R-23 的改写在该链上漏挂）。恢复 116 合同：`load_front_package` 对每单元补 `rewrite_vm_natives`（幂等）。V-06 回放（AUTO_MPV_LIB + E:/Video 真实媒体）：装载 errors=[]（14 视频 3 组）；TogglePlay→OnDuration 49.429→OnTime 0.26s 步进；SeekFraction 0.5 落到 24.7145（=49.429×0.5 逐位一致）；二次 TogglePlay 后时间冻结在 5.188（暂停生效）；close 后 closed=true、stale/late 全 0；LocalPick（选档）按 116 取消合同空操作无状态损坏。证据 `plan-artifacts/plan-1155/t04/`。
- [x] T-05 复验 012 组件登记入口
  - work，AC-02。依赖 012 的 T-01，可与 T-02～T-04 并行。若命中 1146 T-04 则只在最终回放依赖它的实际修复。若为列表字段或 owned clone，附最小复现给 AV 类型与所有权计划。
  - [✅ 2026-11-29] 复验实跑：登记入口（`--source` + `P105_MEM_BACKEND=1`）首错曾是 D-1154-05 的 16MB 冻结预算拒（`VerifyMemory`）。修复：组件**事件文档**的 Auto/owned  lowering 腿补挂 `ac.age.elem-view.v1` 标记（W110 裁定给 AGE 组件面 64MB 档，collections 变体已有同纪律；`component_event_sessions.rs::lower_and_admit`），D-1154-05 关闭。下一首错 `mir.use-after-move: read of moved slot slot#108 (view source)`（Tick 巨型 handler）——四行最小形状（f-string→条件前缀→字段赋值→拼接复用）**不**复现，全量 Tick 上下文才触发；该形状是 **PLAN-1153 在途**登记的同族（其 253/291 行 `retarget_moved_list_locals`），按 T-05 路由规则移交：D-1154-05 关闭记录 + 新债 **D-1155-01**（owner 1153，关闭条件=012 `--source` 装载退出 0 且 `ADnH` 两次 `a_h 7→6→5`）。V-05 被在途兄弟计划阻断，非本计划范围缺口。证据 `plan-artifacts/plan-1155/t05/`。
- [x] T-06 冻结验收与规范候选
  - work，AC-01～04。依赖 T-02～T-05 的适用结果，收齐 V-07 与职责组。
  - [✅ 2026-11-29] 验收冻结见 `plan-artifacts/plan-1155/t06-freeze.md`：V-01～04、V-06、V-07 全过；V-05 阻断已移交 D-1155-01（1153 在途）。V-07 补两负控（未登记 toast 变体具名缺席；错误签名 `source.widget-host-argument: storage.get has no overload for (str, str)`）。职责组：ace-source 2 红=D-1154-03 先存红；ace-av 15 红=provider 制备缺席（补制备后 15/15 定向复绿）；ace-host 12 红=release 工件缺席/master 漂移/墙钟超时，逐项具名归因，均非本计划触面。SD-01/SD-02 已起草（m2-autoui 新节 + m2-stdlib-io §5.1，lang worktree `bd8c22ad3`）。统一全量回归留 final review/merge。
- [ ] T-07 独立复审
  - review，AC-05。依赖 T-06。
- [x] T-08 落地与逐例回填
  - merge，AC-06。依赖 T-07。985 §14 统一沉淀和 W1 签发交 985。
  - [✅ 2026-11-29] 双仓 ff-only 落地（auto-lang 交付提交 63b770ecc＝rebase 后 022c49aaf，patch 等价已证；auto-ui fae71113）；canonical 源核验（m2-autoui.md blob 98f858d7/sha256 cca5ceb4…；m2-stdlib-io.md blob 4c8c0e1f/sha256 5cffc28d…）；主检出 smoke 双绿（auto-ui plan1155 单测 4/4；ace-av-core 编译运行干净）；逐例回填=§9 验证记录汇总表（985 §5 消费）；归档 docs/plans/archive/；W1 签发与 985 §14 统一沉淀按分工归 985。

stage: goal | plan_id: PLAN-1155 | plan_revision: r1 | round: 3 | from: merge | to: merge | status: archived | outcome: pass | worktree: removed（lang-1155 组四树全删，guard clean） | commit: auto-lang 63b770ecc / auto-ui fae71113（归档记账 4388b0bd9） | next: done（985 消费与 D-1155-01 关闭在各自 owner）

stage: merge | plan_id: PLAN-1155:r1 | outcome: pass | prepared: final pass@auto-lang 022c49aaf/auto-ui fae71113，冻结基线 f970f35cd/38a40b7a | landed: auto-lang master=63b770ecc（ff-only）、auto-ui master=fae71113（ff-only）；rebase 旧→新 022c49aaf→63b770ecc，diff 补丁逐字节等价 | canonical_verified: 两规范路径/blob/sha256 见 T-08 行，落在交付提交内 | archived: docs/plans/archive/1155-age-w1-checked-host-operations.md，status=archived，docs 已提交默认分支 | cleaned: wt-guard 两树 clean → worktree/branch 已删；plan-artifacts/plan-1155 全量删除；登记表已刷新（见下） | 部署观察: 本计划只触库与示例宿主源码，无发行/部署工件；auto-ui-runtime 为库，真窗二进制属开发档，不随合并隐式重建（ landing≠deployment）| regress due check: 1155 非 10 倍数、无新具名里程碑 → 批量回归不触发 | next: 985 消费（§14 统一签发）；D-1155-01 由 PLAN-1153 关闭

## 9. 复审记录

### 验证记录汇总（merge 收尾折叠，原证据目录已按 2026-10-31 裁定删除）

T-06 冻结验收表（原始证据曾存 `plan-artifacts/plan-1155/`，merge 时折叠于此）：

| 用例 | 结果 | 关键读回 |
|---|---|---|
| V-01 Toast | ✅ | 13 处理器全派发；类别/位置/时长正确；2s 通知 +2115ms 到期；在栈快照 shown_ms 正确（exit 0、errors=[]） |
| V-02 Sonner | ✅ | showToast×2 + showSuccess×1；同文连发不去重 |
| V-03 alertdialog | ✅ | openDialog×3/Cancel×2/Continue×1；show 真值往返；同 handler 状态+通知；通知到期 |
| V-04 012 包面 | ✅ | 装载 errors=[]；空存储读回 ""；AAdd 写 07:30 后两次 Init 重读不回退（写→宿主→读回闭环） |
| V-05 012 组件 | ⚠ 移交 | D-1154-05 由本计划关闭（事件文档 elem-view 标记，64MB 档）；下一墙 mir.use-after-move = D-1155-01，owner 在途 PLAN-1153 |
| V-06 030 | ✅ | dialog_open 合同恢复后装载通过；播放/定位（24.7145=49.429×0.5 逐位）/暂停冻结/关闭清空（stale/late=0）；LocalPick 取消合同 |
| V-07 宿主边界 | ✅ | 未登记 toast 变体具名缺席；错误签名 `source.widget-host-argument: storage.get has no overload for (str, str)`；畸形存储键/provider 缺席具名拒 |

固定组（worktree 冻结基线，run-_mw367as）：ace-source 1170 执行 2 红（即 D-1154-03 先存红，PLAN-1150 owner）；ace-av 1902 执行 15 红全为 provider 制备缺席，补跑 prepare-av-providers 后 15/15 定向复绿；ace-host 145 执行 12 红全部环境/master 漂移（7 governance 缺 release av-worker；a2r 工件/钉字节漂移 2；abi_recipe 与 AP-16 已搬迁 015-notes 路径为 master 漂移 2；墙钟超时 1）。AutoUI `auto-ui-runtime` lib（ace-bridge）27/30，3 红 = plan111_* 先存红（master 同红）。统一全量回归归 merge/batch 纪律；新增 4 单测 ≤0.01s。

2026-11-28 stage: new | plan_id: PLAN-1155 | revision: r1 | outcome: pass（入口与并行边界已核对） | next: 按用户指令停在立项，获开工指令后从 T-01 开始 | evidence: 归档和源核查，尚无实施结果。

2026-11-29 stage: work | plan_id: PLAN-1155 | revision: r1 | outcome: pass | worktree_path: `D:/autostack/.wt/lang-1155/{auto-lang,auto-ui}` | branch: plan-1155-dev（两仓同分支名；auto-web/auto-down 组内 detached 依赖树） | base_commit: auto-lang f970f35cd / auto-ui 38a40b7a | code_commit: auto-lang bb4829108→3d549dc6(仓内)→aae78e0f8→bd8c22ad3，auto-ui 00904953→3f6f9c1e | dependency_revisions: AutoOS e1ab9815（原源只读） | task_ids: T-01～T-06 | evidence: `D:/autostack/plan-artifacts/plan-1155/`（t01-baseline、t02-design、t06-freeze、各回放证据 JSON） | blockers: V-05（012 组件入口）阻断于 D-1155-01（mir.use-after-move，owner PLAN-1153 在途，已移交）；ace-host 12 红=release 工件缺席/master 漂移（具名逐条归因于 t06-freeze）；统一全量回归留 final review/merge | next_responsible_role: review（T-07）

2026-11-29 stage: goal | plan_id: PLAN-1155 | plan_revision: r1 | round: 1 | from: work | to: work | status: execution_done | outcome: pass | worktree: D:/autostack/.wt/lang-1155/{auto-lang,auto-ui} | commit: auto-lang bd8c22ad3 / auto-ui 3f6f9c1e | next: review

2026-11-29 stage: goal | plan_id: PLAN-1155 | plan_revision: r1 | round: 2 | from: review | to: review | status: reviewed | outcome: pass | worktree: D:/autostack/.wt/lang-1155/{auto-lang,auto-ui} | commit: auto-lang 022c49aaf / auto-ui fae71113 | next: merge

2026-11-29 stage: review | review_scope: final（本计划无分角复审工作流，普通独立验收复审即 final） | reviewer_identity/limitations: 实施会话内复审（非独立上下文，如实声明）；结论以提交工件+独立抽验重建，非执行摘要转述 | plan_id: PLAN-1155 | plan_revision: r1 | outcome: pass | worktree_path: `D:/autostack/.wt/lang-1155/{auto-lang,auto-ui}` | branch: plan-1155-dev | reviewed_commit: auto-lang 022c49aaf / auto-ui fae71113 | base_commit: auto-lang f970f35cd / auto-ui 38a40b7a | dependency_revisions: AutoOS e1ab9815（只读原源） | spec_inputs: `docs/specs/ace-migration/m2-autoui.md`（SD-01 新节，复审修正 2 处：改写面=组件面 prep、8 条上限仅 desktop shell 腿）、`docs/specs/ace-migration/m2-stdlib-io.md`（SD-02 §5.1）；frontmatter supersedes=[m2-autoui, m2-stdlib-io]、new=[]、touched_goals=[GOAL-002] 核对无误 | acceptance_results: AC-01 pass（V-01～03 证据磁盘抽验：push/expire 配对、位置/类别/时长、连发不去重、alertdialog 状态+通知同 handler）；AC-02 pass-with-deferral（V-04 宿主读写闭环 07:30 两次 Init 重读不回退；V-05 按 T-05 路由规则移交 D-1155-01，owner=在途 PLAN-1153，关闭条件具名）；AC-03 pass（V-06 seek 24.7145=49.429×0.5 逐位、暂停时间冻结、close 后 stale/late=0、LocalPick 取消合同）；AC-04 pass-with-named-exclusions（V-07 两负控具名拒；ace-source 2 红=D-1154-03 先存红；ace-av 15 红=provider 制备缺席，补制备后 15/15 定向复绿；ace-host 12 红=release 工件缺席/master 漂移/墙钟超时，逐条归因见 t06-freeze；统一全量回归=merge owner 待办）；AC-05=本条；AC-06=merge | pending_closeout_gates: merge 统一回归（ace-host release 工件腿）、plan-artifacts 全量折叠与删除、985 §5 逐例回填（T-08） | findings: 无 needs_fix 项；复审期修正 2 处规范文本失准（已提交 022c49aaf）+2 处本计划新增行 rustfmt（fae71113）；健康检查：新增 hunk 零警告零散逸打印，新增 4 单测 ≤0.01s | evidence: `D:/autostack/plan-artifacts/plan-1155/t06-freeze.md`、证据 JSON 抽验脚本输出（V-01/V-04/V-06 关键值断言通过）、两仓 diff 全文目检（lang 166 行/ui 547 行） | next: merge（T-08）

## 10. 待澄清事项

T-01 明确现有宿主接线可复用的范围。012 包面存储和 030 本机选档分别保留宿主所有权与原验收，不从旧首错直接推断需要新合同。若实测需要扩大既有能力或跨仓写面，提交带最小证据的范围确认后再改。
