# Design 63 · AC 组件宿主接缝：AutoUI 源到 AC 机器码的可加载模块与宿主派发面

2026-11-29，规划稿。承接 [PLAN-1097](../plans/1097-ace-ac-autoui-w2-and-age-host.md) 的 T-01/T-02
实测与用户 2026-11-29 裁定（先出架构设计再拆专项）。目标是让"同一 Node 源经 Schema/Checked HIR、
MIR、AC 机器函数和 typed FFI 到达同一 Iced 宿主"这件事在代码层成立；本文记录取舍、分工与验收边界。
支持状态以 current Spec 与正式交付为准，本文不含已实现声明。

## 1. 已实测的事实

来源：PLAN-1097 §5 的 T-01 冻结表与 §6 的 V-AC-DESKTOP-FEAS 首轮实跑（2026-11-29）。

| 事实 | 实测 |
|---|---|
| AV 控制面可用 | `p980_node_desktop_counter_trajectory_and_two_instance_ratio` exit 0（0.18s），0→1→0→0、两实例 2:1 全绿 |
| AC 源 profile 不收 AutoUI 源 | `ac-native build-source ace-node-counter/app.at --source-profile {core,scalar,text,record,text-record}` 五次全 exit 1，诊断同为 ``text source.syntax: expected `fn`, found `node` `` |
| 组件 lowering 已存在，但只有一个消费者 | `lower_checked_collections_age_component`（`lowering/src/hir_adapter.rs:579`）只被 `av/src/age_component.rs:355` 调用；`crates/native`、`m2-build`、`aac` 零引用 |
| native 侧无组件域 | `arm_of_domain`（`native/src/driver.rs:212-223`）= Core/Scalar→Scalar、Record→Data、Text/TextRecord→Owned、Collections/Closures→Numeric，无 component 分支 |
| AC 只出 PE exe | `link_driver.rs` 硬编 `/entry:{entry_symbol}` 与 `ac_start` 包装，无 `/DLL`、无导出表；`ace-native` 无 JIT |
| host→guest 只有标量单发帧 | 967 typed entry 载六标量、子 PE stdin/stdout 单发 `mn891.typed.frames/v1`（`native/src/typed_entry.rs:1-15`） |
| guest→host 效果面已交且可复用 | `Ui980Hooks`（`#[repr(C)]` extern "C" 表）＋`ui980.open/apply_text/apply_int/apply_bool/apply_str/poll_event/close`；`WidgetHostProvider` |
| 标量全局 cell 车道已存在 | `LowerMode::Program`（"Numeric units linked with the checked program's scalar global storage"）；`emit_program_unit_coff`、`admit_program_startup`、`emit_program_wrapper_coff` 已在；`GlobalGet/GlobalSet` 在非 Program 模式具名拒绝（`lower.rs:3444-3461`，PLAN-960 follow-up） |
| 标量全局车道的边界 | `admit_program_startup`：每个 global 必须有标量载体，initializer 必须是零参返回 `I32`，`GlobalTake` 被拒（标量车道不移交 owned 全局值） |

## 2. 差距：不是语法准入，而是产品接线

首轮把缺口笼统写成"前门准入"，实测后要分开：

1. **组件前门不需要新建**。`compile_component_event_program`（`core/src/source/age_component.rs:7758`）
   已经在共享前门收 `node` 源并过唯一 verify，产出 `checked: CheckedModule`、每 handler 的
   `def_id`、`init_def_id`、`seed_def_id`、`text_def_ids`、`cell_names`。AV 车道正是消费它。
   缺的是把这份产物接到 native 产品路径上——`ac-native`/`ac-build` 只认 source profile 与
   单文件 HIR，不认组件程序。
2. **常驻状态**。组件程序的字段 cell 是 MIR module globals；native 只支持标量全局（见 §1），
   且只在 `Program` 模式。对最小计数器（`model var count int`）这条车道够用；`Str` 类型的
   model 字段没有标量载体，被 `admit_program_startup` 拒。
3. **host→guest 机器派发面**。今天没有任何形态：无 DLL 输出、typed entry 是标量单发帧。
   AV 车道走的是进程内 Rust 调用（`engine.dispatch` → `ComponentEventSession::dispatch`），
   机器码没有对应物。
4. **`Str` 跨边界**。ui980 的 `apply_text/apply_str` 已是 `(data: *const u8, byte_len: i32)` 形态，
   进程内调用不需要新序列化；需要的是让机器码侧能按这个形态把值交给宿主，以及文本叶求值
   结果的出口形状。

## 3. 取舍：为什么是进程内可加载模块

| 候选 | 做法 | 结论 |
|---|---|---|
| A · 进程内可加载模块 | AC 出 `/DLL`（导出表按 def 名），宿主 `RawLibrary::load` 装载，事件经导出入口派发，状态在模块/调用方状态根里常驻 | **采用**。保 ui980 与 `WidgetHostProvider` 两条已交效果面；会话·实例·代际·关闭重开纪律原样复用；"宿主偷读 AV"这条负控仍可判 |
| B · 常驻子进程＋帧 | 机器码进程长驻，宿主与它按帧收发 | 不采用。guest→host 效果面要整体重做跨进程（ui980 与 widget host 都是进程内符号），1067 调度、取消、句柄语义都要重议 |
| C · 每事件一次 PE | 宿主把当前状态放进请求帧，每次事件起一个 PE 算新状态 | 不采用。状态由宿主保管、业务不常驻，"状态和绑定由 AC 业务执行"名不副实；且帧只有标量、无 `Str` |

同一条纪律沿用 [Design 62](62-ace-host-callback-lane.md)：不改 `HostCall` 的指令形状，不动
MIR/ABC ISA，新增能力走"族／产品通道"的加法。

### 实例隔离：状态根的两种做法

V-AC-DESKTOP 要两实例 2:1，因此状态必须按实例隔离。

| 做法 | 机制 | 评价 |
|---|---|---|
| B1 · 状态根作首参 | 每个导出入口多一个 `*mut State`（大小由模块回执给出），宿主按实例分配/释放；模块自身的全局只做只读常量 | **优先**。实例隔离、释放、迟到事件都落在宿主可控的生命周期上，语义与 AV 的 `link_with_globals` + `global_cells()` 对齐 |
| B2 · 每实例一份 DLL 副本 | 宿主把同一模块复制到实例专属路径再 `LoadLibrary`，模块全局天然隔离 | 退化方案。零 codegen 改动，但要文件复制与多份装载，关闭清理更脆 |

B1 需要把 `global_address` 从"模块 `.data`"扩成"调用方传入的状态块"；这是本设计里唯一触及
native 发射器的改动，作用面限于全局寻址。

## 4. 目标架构

```mermaid
flowchart TD
  SRC["AutoUI node 源<br/>ace-node-counter / W1 原例"] --> FE["共享前门 + 唯一 verify<br/>compile_component_event_program"]
  FE --> L["per-def lowering<br/>lower_checked_collections_age_component"]
  L --> U["Program 模式 units<br/>字段 cell = 标量全局"]
  U --> E["导出表：init / 每 handler / 每文本叶"]
  E --> LNK["链接为可加载模块<br/>/DLL + /EXPORT + 无 ac_start"]
  LNK --> MOD["&lt;stem&gt;.acmod.dll + 回执<br/>def 表 / cell 清单 / per-unit sha256"]
  MOD --> HOST["auto-ui-runtime AC guest 后端<br/>RawLibrary::load + 状态根分配"]
  HOST --> WIN["同一 Iced 窗口 / Component 路由<br/>实例 / 代际 / 关闭重开"]
  WIN -->|"typed 事件：msg + 实例 + 载荷"| HOST
  HOST -->|"导出入口派发（机器码执行）"| MOD
  MOD -->|"ui980.apply_text / apply_int / …（导入侧 FFI）"| WIN
```

- **业务与绑定**在机器码里；宿主只做窗口、控件、路由、资源与实例簿记。
- **事件载荷**沿 967 已交的 typed 边界形态，但线程内直接调（不经 stdin/stdout 帧），
  因此可承载 `Str`：指针＋长度，只在调用期有效，宿主要在返回前复制/促升。
- **状态读回**：宿主按实例读状态块里的标量 cell（等价于 AV 的 `global_cells()`），
  可见帧仍走既有 `evidence()` 面。
- **错误与拒绝**：未知 def／arity 错／错类型／权限未授／状态根为空都在产生 UI 效果前具名拒；
  机器码陷阱经既有 trap 面成为带源的运行错误。

## 5. 阶段与计划拆分

| 阶段 | 交付 | 承接缺口 | 计划 |
|---|---|---|---|
| 1 · 编译器侧 | 组件程序 → 可加载模块：驱动路径、导出表、状态根（B1 优先，B2 退化）、文本叶出口、回执与负控 | §2 的 1/2/3/4 | [PLAN-1160](../plans/archive/1160-ac-component-loadable-module.md) |
| 2 · 宿主侧 | `AUTO_UI_ENGINE` 级的 AC guest 后端：装载、open/apply/poll/close、实例与代际、ui980 效果面、读回；取 V-AC-DESKTOP/OWNER 证据交 1097 | §2 的 3 | [PLAN-1161](../plans/archive/1161-ac-guest-host-dispatch.md) |
| 3 · 全 W2 | `UI-W2-AC`：W1 全量页的 AC 机器业务＋同窗交互 | 由 985 签发 `UI-W1-AV` 后启动 | 归 [PLAN-1097](../plans/1097-ace-ac-autoui-w2-and-age-host.md) T-03 |

阶段 1 与阶段 2 各自独立实施、独立复审、独立合入；阶段 2 只在阶段 1 的合入版本上开工。
`IF-1068-AC-DESKTOP` 仍由 1097 签发，两阶段计划交的是"可用模块"与"可用宿主后端"及其收据。

## 6. 边界与不做

- 不改 MIR/ABC 指令集形状，不做 JIT，不把 `iced::Element`、Rust trait/闭包、`String`
  借用布局跨 ABI。
- 不改 AV 车道与 A2R 车道；AC 差额不得用 AV 结果回填。
- 不承诺 `Str`／record 类型的 model 字段成为原生全局（标量车道边界见 §1）；此类字段在阶段 1
  具名拒绝，扩 owned 全局车道另行立项。
- Linux 腿按 2026-11-14 裁定不在 Windows 环境跑，归专用 Linux 环境。
- 不替代 1144 的直接 AC 语言缺口修复：非组件面、纯语言/标准库的缺口仍按批交 1144。

## 7. 未决事项

| ID | 未决 | 关闭条件 |
|---|---|---|
| Q-63-01 | 状态根作首参（B1）与每实例 DLL 副本（B2）的最终选择 | 阶段 1 的 T-01 用最小计数器实测两种做法在实例隔离、关闭释放、迟到事件上的行为后定 |
| Q-63-02 | 组件 lowering 的 capabilities 族（`ac.runtime.text.v1` + `AGE_ELEM_VIEW_CAPABILITY`）在 native 审批面的映射 | 阶段 1 的 T-02 把 `arm_of_domain` 的判定与能力位对齐后写进 Spec |
| Q-63-03 | 文本叶返回值在导出边界的形状（out 指针＋长度 vs 回执缓冲） | 阶段 1 的 T-03 实测后定，并同步 ui980 的既有形态 |
| Q-63-04 | 985 `UI-W1-AV` 未签发期间，阶段 3 是否可先做已收 W1 行的局部 W2 探测 | 用户裁定（见 1097 §10 Q-1097-02） |
