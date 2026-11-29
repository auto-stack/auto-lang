---
plan_id: PLAN-1161
status: archived
feature_name: AC guest 宿主派发面
author: [Codex]
created_at: 2026-11-29
updated_at: 2026-11-29
plan_revision: 2
current_step: 6
total_steps: 6
depends_on: [PLAN-1097, PLAN-980]
supersedes_spec_components: []
new_spec_components: [docs/specs/ace-migration/m2-ac-guest-host.md]
touched_goals: [GOAL-002]
affects: [ace-migration, autoui]
---

# [PLAN-1161] AC guest 宿主派发面

## 0. 变更摘要

**2026-11-29 r2 交付并归档**：用户未就开工作答，依"继续完成 1097"把宿主侧作为 1097 T-02 的另一半实施（与 1160 并入 1097 同一口径），实施树沿用 `D:/autostack/.wt/lang-1097/{auto-lang,auto-ui}`、分支两仓均 `plan-1097-dev`（另为 auto-ui 工作区补了同组游离的 `auto-web` 树 `5d97406`）。落主：**auto-ui `cfc9b9ee`**（5 提交：`6b9d73aa`→`806deabe`）、**auto-lang `7a58e9f1b`**（4 提交：`6f01164be`→`66faea70c`，文本 thunk 与规范）。独立复审四轮，终轮 **pass**（H-1097-01..16：应修 7 条全关，备注留档）。规范增量 `docs/specs/ace-migration/m2-ac-guest-host.md`。

**与原合同的差额**（均已在规范与 §9 披露）：状态根为"每实例一份模块副本"而非首参；无 `acmod.call.<ordinal>.v1`／`manifest_fp`／`state.size`；`acmod.state.invalid`／`released` 未实现；带载荷 handler 拒装；四条负控由联合断言判别、无故障注入；OWNER 的借用／owned 输入与权限撤销未在 AC 臂单测；guest→host 不是 ui980 导入侧 FFI 而是宿主拉取再提交；"两实例共用一份模块"不成立。

2026-11-29 立项。依据 [Design 63](../../design/63-ac-autoui-native-host-seam.md) §5 阶段 2。
[1097](../1097-ace-ac-autoui-w2-and-age-host.md) T-01 实测确认：同一 Iced 宿主、`Component`
路由、会话·实例·代际纪律、guest→host 的 ui980 效果面与 frame/state 读回都可复用，缺的只有
"in-process、可承载 `Str` 与实例状态的 host→guest 机器派发面"。[1160](1160-ac-component-loadable-module.md)（已并入 1097 T-02）
交来可加载模块后，本计划把它接进真实窗口并取 V-AC-DESKTOP/OWNER 证据交给 1097 签发
`IF-1068-AC-DESKTOP`。当前 drafting，0/6，未实施。

## 1. 目标

让宿主在一个真实 Iced 窗口里装载 AC 模块、把 typed 事件派发进机器码、由机器码执行计数类业务
与绑定，并把状态与可见帧分别读回；同时保 980/981 已交的会话纪律与负控：

- 事件只经受检入口派发；未知消息／arity 错／类型错／权限未授在产生 UI 效果前拒。
- 两实例共用同一模块、各自状态根，互不串；关闭重开与迟到事件按代际拒绝。
- 中文文本仍走 ui980 的 `apply_text`（`(ptr, len)` 形态），进程内调用，不经序列化。
- 负控可判别：拆掉 UI 提交、宿主偷读 AV、切断 AC 派发、rustc 编 guest 四条分别判红。

## 2. 架构方案

```mermaid
flowchart TD
  RUN["run -r vm / ace_node_desktop_window<br/>AUTO_UI_ENGINE=ac"] --> ENG{"BridgeEngine"}
  ENG -->|现有| AV["AV: ComponentEventSession"]
  ENG -->|本计划| ACG["AC guest 后端"]
  ACG --> LOAD["RawLibrary::load(&lt;stem&gt;.acmod.dll)<br/>回执校验"]
  ACG --> ROOT["每实例状态根分配/释放"]
  ACG --> DISP["事件 → acmod.call.&lt;ordinal&gt;.v1<br/>（state, payload frame）"]
  DISP --> RD["读回：state.cells 标量 + evidence()"]
  DISP -->|"机器码调用导入符号"| UI["ui980.apply_text/apply_int/…"]
```

关键决定：AC guest 与 AV 并存为 `BridgeEngine` 的第三臂，**不改 AV 臂**；窗口、路由、
实例簿记、证据 JSON 与负控骨架全部复用，新代码集中在装载、状态根、派发与读回四处。

## 3. 技术栈

auto-ui `crates/auto-ui-runtime/src/ui/ace_node_desktop.rs`（`BridgeEngine`、`NodeDesktopBridge`、
`Ui980Hooks`、`evidence()`）、`examples/ace_node_desktop_window.rs` 驱动；auto-lang
`crates/auto-lang-ace-host`（`RawLibrary::load` 既有装载路径、provider 受理）与 1097 T-02 的模块回执。
实施跨两仓：`D:/autostack/.wt/lang-1161/auto-lang` 与同组 `auto-ui` 工作树，分支 `plan-1161-dev`；
证据归 `D:/autostack/plan-artifacts/plan-1161/`。

## 4. 需求分析与背景调查

| 事实 | 证据 |
|---|---|
| 宿主入口与窗口路径已交 | `auto-ui-tools/src/run_vm.rs:65-94,188`；`auto-ui-runtime/src/ui/ace_node_desktop.rs:6161-6210` |
| 事件路由与会话纪律已交 | `NodeDesktopBridge::dispatch_event`、`push_event`、`push_late_event`、`close_host_session` |
| guest→host 效果面已交 | `Ui980Hooks`＋`ui980.*` 符号；`WidgetHostProvider` |
| 读回面已交 | `states(instance)`、`evidence()`（frames_rendered/applies/texts/labels/states） |
| 已有装载能力 | `RawLibrary::load`（`ace_node_desktop.rs:1402`、`ensure_ui980_provider`） |
| 缺的只有 host→guest 机器派发 | 1097 §5 T-01 冻结表；Design 63 §1 |
| AV 控制面独立预期 | `p980_node_desktop_counter_trajectory_and_two_instance_ratio` exit 0 |

## 5. 详细设计

### 后端形态

| 项 | 契约 |
|---|---|
| 选择 | `AUTO_UI_ENGINE=ac`（与既有 `ace` 并列；`ace` 不动）；缺模块或回执不合法时**不静默降级**到 AV，直接具名失败 |
| 装载 | 按回执校验 `manifest_fp`、导出集、`state.size/align`；不一致拒装 |
| 实例 | `open` 分配状态根并跑 init 一次；两实例两状态根；`close` 释放并令该代入口失效 |
| 派发 | 事件按 `msg` → 回执 ordinal → `acmod.call.<ordinal>.v1(state, frame)`；返回状态与错误分态 |
| 文本 | 文本叶入口返回值经 ui980 `apply_text` 提交；借用只在调用期有效，提交前复制 |
| 读回 | `states(instance)` 读状态根标量 cell；`evidence()` 增加 `engine: "ac"` 与模块指纹 |
| 迟到事件 | 关闭后到达的事件按代际拒，不改新实例状态 |

### 负控（沿用 1097 V-AC-DESKTOP 的判别式）

| 负控 | 期望 |
|---|---|
| 拆掉 UI 提交（只算状态不 apply） | 状态对但 `frames_rendered`／`applies` 判红 |
| 宿主偷读 AV（用 AV 结果填状态） | 机器码未派发即被 `entry_seqs` 类计数抓到，判红 |
| 切断 AC 派发（不调入口） | 状态不前进，判红 |
| 用 rustc 编 guest 顶替机器码 | 模块指纹／回执不符，拒装 |

### 规范增量

| ID | 动作 | 目标 | 验收 |
|---|---|---|---|
| SD-1161-01 | new | `docs/specs/ace-migration/m2-ac-guest-host.md`（AC guest 后端的装载、状态根、派发、读回、拒绝面） | AC-01～AC-04 |

`m2-autoui.md` 的 AC 宿主条款仍由 1097 的 `SD-AC-DESKTOP` 在 W2 阶段统一沉淀；本计划只提供
已验证事实与收据，不重复占用该组件的 supersede 权。

## 6. 测试设计

| 验证 | 真实输入与判据 |
|---|---|
| V-AC-DESKTOP | `ace_node_desktop_window.exe --source …/ace-node-counter/src/front/app.at --evidence … --script "3:click:0:2,5:click:0:2,7:click:1:2"`：真窗、state 轨迹 `0→1→0→0`、两实例 `2:1`、`frames_rendered ≥ min-frames`、`errors=[]` |
| V-AC-DESKTOP-OWNER | 借用/owned 输入、错 ABI 或类型、权限、代际、关闭重开与旧代迟到：错误前拒、保旧、复原、最后 owner 释放 |
| V-AC-NEG | §5 四条负控分别判红 |
| V-AC-AV-PARITY | 同源 AV 控制面 `p980_node_desktop_counter_trajectory_and_two_instance_ratio` 与 `p980_node_desktop_hello_sources_av_texts_through_ffi` 保持绿 |
| V-AC-CLOSE | 关闭后释放状态根、重开取新代、迟到事件不复活；进程退出无泄漏句柄 |

真窗单实例错峰；每行独立 `--evidence` 路径。固定组：auto-lang 侧按触面选
`cargo t ace-abi`／`ace-host`；auto-ui 无固定组，按现有 ACE 桥测试入口逐条运行并记命令与退出码。

## 7. 验收标准

| AC | 阶段 | 通过条件 |
|---|---|---|
| AC-01 | work | V-AC-DESKTOP 真窗通过：机器码 handler 真接收 typed 事件，状态与可见帧分别读回 |
| AC-02 | work | V-AC-DESKTOP-OWNER 通过：双实例、错 ABI、代际、关闭重开、迟到、释放 |
| AC-03 | work | 四条负控分别可判别地红；AV 控制面未回归 |
| AC-04 | review | 独立复核装载/派发/读回证据与模块身份，核负控真实性 |
| AC-05 | merge | 后端落主，向 1097 交 V-AC-DESKTOP* 收据（供 `IF-1068-AC-DESKTOP` 签发）与提交号 |

## 8. 执行步骤

| task | owner_stage | depends_on | 工作及结果 |
|---|---|---|---|
| [x] T-01 装载与回执校验 | work | 1097 T-02 合入版本 | `AUTO_UI_ENGINE=ac` 通道、模块装载、回执校验、拒装面 **2026-11-29 已完成**：`AcGuestEngine::load_from`＋`SourceBinding`；拒装面 5 类。`ac_node_desktop_refuses_a_module_its_receipt_does_not_describe`、`ac_node_desktop_binds_the_module_to_the_source`。 |
| [x] T-02 状态根与实例生命周期 | work | T-01 | `open`/`close` 分配释放、两实例隔离、代际失效、重开取新代 **2026-11-29 已完成**：每实例一份映射副本（staging→终名）、`run_init`、析构卸载并删副本、清扫。`ac_node_desktop_two_engines_never_share_state`、`ac_node_desktop_sweep_leaves_fresh_staging_copies_alone`、`ac_node_desktop_staging_copies_are_dated_when_written`。 |
| [x] T-03 事件派发与文本提交 | work | T-02 | `msg`→ordinal 派发、载荷 frame、文本叶经 ui980 提交、错误分态 **2026-11-29 已完成**：`msg`→handler `() -> i32`；文本经 thunk；载荷／未知消息具名拒。`ac_node_desktop_counter_runs_in_machine_code`、`ac_node_desktop_refuses_before_ui_effects`。 |
| [x] T-04 读回与证据面 | work | T-03 | `states()` 读状态根、`evidence()` 加 engine/模块指纹，供 1097 引用 **2026-11-29 已完成**：`read_all`／`read_texts`；`evidence()` 增 `engine`／`module_sha256`／`machine_dispatches`。同上用例与 `ac_node_desktop_state_comes_from_the_machine_module_not_the_av_engine`。 |
| [x] T-05 真窗与负控 | work | T-04 | 跑 §6 五条验证，取真窗证据与四条负控；AV 控制面回归 **2026-11-29 已完成**：真窗：`engine=ac`、3 次机器派发、帧 7–9、状态 2:1、`errors=[]`、轨迹 `LIT`／`FREE` 各 10；AV 控制面 5 例绿；套件 9/9（1.2–1.6s）。 |
| [x] T-06 合入与收据交接 | merge | 独立复审 pass | 落主并向 1097 交收据与提交号；规范增量沉淀 **2026-11-29 已完成**：落主 auto-ui `cfc9b9ee`／auto-lang `7a58e9f1b`；规范 `m2-ac-guest-host.md`；收据记入 1097 §0 r12／§9。 |

## 9. 复审记录

2026-11-29 stage: review | plan_id: PLAN-1161 | plan_revision: r2 | round: 4（宿主切片，auto-ui `806deabe`／auto-lang `66faea70c`） | from: work | outcome: **pass**（1 备注 H-16） | findings: 累计 H-1097-01..16——应修 7 条全关：循环体文本叶与 `Tick` 改为具名拒装；"宿主偷读 AV"补判别性 oracle（初值 7 的模块配初值 0 的源）；文本 thunk 泄漏 guest `Str` 且分配失败时从空指针拷贝 → thunk 释放并以 `i32::MIN + code` 报错；清扫竞态 → staging 名＋映射后改名＋按时间判定；模块未与源绑定 → `source_sha256` 核对；`fs::copy` 保留 mtime 使新副本被视为陈旧 → 按字节写入（变异验证：改回 `fs::copy` 用例即红）。备注留档：H-09 进程退出不清副本、H-10 负控无注入、H-13 运行时 `LIT` 追踪打到 stdout、H-16 清扫里"跳过本进程暂存副本"的判断恒为假（无害）。| next: merge。

2026-11-29 stage: merge | plan_id: PLAN-1161 | plan_revision: r2 | outcome: pass | master: auto-ui `cfc9b9ee`、auto-lang `7a58e9f1b` | receipt: V-AC-DESKTOP（002 Node Counter 真窗）**已交**，V-AC-DESKTOP-OWNER **部分**（缺借用／owned 输入与权限撤销在 AC 臂的单测） | gate: 合并后树上 `acmod` 两套 15/15、`ace_node_desktop_ac` 9/9 | status: archived | 后续见 1097 Q-1097-05 与 KNOWN-DEBT D-1097-04/05。

2026-11-29 stage: new | plan_id: PLAN-1161 | plan_revision: r1 | outcome: pass（设计 63 阶段 2 的可执行合同；复用面与缺口均由 1097 T-01 实测支撑） | next: work（待 1097 T-02 编译器侧切片合入后从 T-01 启动） | 本轮只立项，未实现、未运行、未建树。

## 10. 待澄清事项

- 1097 T-02 的状态根定案（`state.mode: module`，每实例一份模块文件）决定本计划 `open` 的分配形态：每实例复制模块到专属路径后装载；B1 状态根作首参未实现。
- **1097 r9 交接（编译器侧切片 `2ce8c8148`）**：① 装载器不按 ordinal／arity／类型核对，`entries[].params`/`result` 只是信息性——宿主派发前必须自行核对帧并具名拒（`acmod.call.rejected`）；② 每实例一份模块副本路径（同路径只映射一份模块、共享状态）；③ `LoadedModule::symbol` 返回借用模块的`Symbol<'_>`，取裸地址是 `unsafe`；④ W1 全量 107 页中 72 页的 `str` model 字段在原生状态车道被拒（D-1097-01）、15 页含 `use`（D-1097-03）——宿主侧能实跑的当前只有 `ace-node-counter` 与 `widgets/kitchen-sink` 两页。
- 真窗证据的窗口单例与错峰窗口按仓内既有纪律执行；若与 1159 的原页复验冲突，按时间片排队。
