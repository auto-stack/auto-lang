---
plan_id: PLAN-1097
status: executing
feature_name: ACE AutoUI 原生 AC 宿主和 W2 交付
author: [Codex]
created_at: 2026-11-19
updated_at: 2026-11-29
plan_revision: 8
current_step: 0
total_steps: 5
depends_on: [PLAN-980, PLAN-981, PLAN-978, PLAN-1071, PLAN-1078]
supersedes_spec_components: [docs/specs/ace-migration/m2-autoui.md, docs/specs/auto-ac/native-backend-and-retirement.md]
new_spec_components: [docs/specs/auto-ac/component-loadable-module.md]
touched_goals: [GOAL-002]
affects: [ace, auto-ac, autoui]
---

# [PLAN-1097] ACE AutoUI 原生 AC 宿主和 W2 交付

## 0. 变更摘要

### 2026-11-29 r8 · T-02 编译器侧接缝交付（用户裁定：在 1097 内接着 WIP 做）

用户 2026-11-29 裁定上一会话遗留在 `plan-1097-dev` 树里的未提交 T-02 WIP 由本计划接着做，
[1160](archive/1160-ac-component-loadable-module.md)（编译器侧）的范围随之并入 1097 T-02 并归档；
[1161](1161-ac-guest-host-dispatch.md)（宿主侧）保持独立，依赖改指 1097。本轮交付并提交
`433c79034`（**未合入 master**，待独立复审与阶段合入）：

- **更正 r6 的首错归因**：`expected fn, found node` 只是 `ac-native build-source` 的 source-profile
  路径不认组件源，**不是语言/前门缺口**。共享前门 `compile_component_event_program` 已受理 `node`：
  002 Node Counter 一次 lowering 得 6 函数 + 1 cell，全部经 `Program` 车道发射成功。
- **可加载模块**（`ac.mod/1`）：`acmod::build` → `link_dll`（`/DLL /NOENTRY /NOIMPLIB` + 显式
  `/EXPORT`）→ `<stem>.acmod.dll` + `.acmod.json` 回执（入口及机器帧、cell、源哈希、文本运行时身份）。
- **装载校验** `acmod_load`：按回执核对 ABI／模块 SHA-256／PE 导出集（缺、多都拒）／导入白名单，
  `LoadLibraryExW(DLL_LOAD_DIR|SYSTEM32)` 后逐符号解析；一律具名 `acmod.module.mismatch`
  （越界导入 `acmod.module.import`），在调用前拒。
- **产品入口** `ac-native build-module <file.at> [--output <dir>]`，成功前先自校验。
- **机器读回**：真调用 DLL 内 handler，轨迹 **0→1→0→0**；两份模块副本 `(1, 2)` 互不串。
- **Q-63-01 实测定案（本切片）**：采 `state.mode: module`（Design 63 的 B2）。同一路径只映射一份
  模块、共享状态（`acmod_same_path_maps_one_module_and_shares_state` 钉住）；实例隔离靠每实例一份
  模块文件。B1（状态根作首参）需闭包内全部函数改签名透传状态指针，超出"只接产品通道"范围，
  **未实现**，需要单文件多实例时另行立项。
- **固定组** `cargo t ace-native`：339 例，**316 过／23 红／19 跳过**（36.4s；工具准备 10m45s 首次）。
  新增 7 例全 PASS，单例 0.19–1.03s。23 红与已登记基线债务逐例吻合：22 例 `sched_m2_1067`
  ＝ **D-1129-06**（默认工具档链接缺 `mn_pio_state_address` 等），1 例
  `console_out_native_1041::out01_ac_windows_pe_import_closure_includes_console_api` ＝ **D-1142-05**
  （`GetEnvironmentVariableA` 审计）；PLAN-1142 在基面记的同样是 23 红存量。对照：上回 332 例
  / 309 过 / 19 跳过 / 23 红，差值恰为本轮新增 7 例。本 diff 未触及调度器/平台 IO/文本运行时源码。
- **规范增量**（已在 worktree 备好，随合入沉淀）：新 `docs/specs/auto-ac/component-loadable-module.md`；
  `native-backend-and-retirement.md` 增"PLAN-1097：可加载模块通道"一节。

**仍未交**（T-02 保持未勾）：① 宿主侧派发面（1161）——真 Iced 窗口内由机器码 handler 接收 typed
事件、V-AC-DESKTOP/OWNER、`IF-1068-AC-DESKTOP` 签发；② 文本叶返回值出口未在机器侧调用验证
（Q-63-03）；③ 带 `msg` 载荷的 handler、多 cell、`f32/f64` 字段只有构建期覆盖；④ 本切片尚未经
独立复审与阶段合入。

### 2026-11-29 r7 · W1 外部条件解除（宿主阶段仍待 1160→1161）

985 r42（master `6fbdecaf7`/`d785ecf45`/`b1df7a8f5`）终账示例 **35/35**、Widgets 页 **70/70**，
正式签发 `UI-W1-AV`，D-985-W1-06 关闭。Q-1097-02 与 Design 63 的 Q-63-04 随之关闭：T-03 的
W1 分母前提已成立，**不再需要**局部 W2 探测的例外裁定。T-03/T-04/T-09 现仅剩一项前置——
T-02 交出的正式 `IF-1068-AC-DESKTOP`；T-02 仍等 [1160](archive/1160-ac-component-loadable-module.md)
→ [1161](1161-ac-guest-host-dispatch.md) 合入（两计划 `drafting`，0/6）。本轮仅计划簿记，未改
产品代码、未跑固定组、未签收据。

### 2026-11-29 r6 · T-01 事实冻结与 T-02 首轮实测（宿主阶段仍阻塞）

T-01 冻结了源、宿主入口、AC CLI/产物与两侧 ABI，并对最小 Node Counter 跑了双向实测：
AV 控制面同源同预期全绿，AC 面五个 source profile 全部在**前门语法**处拒 `node`，且
`ace-native` 侧不存在组件 lowering 消费者与 host→guest 机器入口。原 r5 假设"宿主、ABI
可复用、只接机器函数"与实际代码层不符：宿主/窗口/事件/读回可复用（约 60%），缺的是
**一个 in-process、可承载 Str 与实例状态的 host→guest 机器派发面**，另加 AC 前门准入与
组件 MIR→native 编译路径。按 §5 "同一共用能力阻塞多页即提议专项立项"，本轮提出立项建议，
未改产品代码、未签任何收据。T-03 另受 985 `UI-W1-AV` 未签发阻塞（985 r41：35 示例已全有
AV 收据、70 个 Widgets 页已 69 页有页级收据，唯一未收为画廊首页 `index`，已收窄为 AGE view
文法的文本叶臂最小复现 D-985-W1-06 并由
[1162](archive/1162-age-view-text-leaf-attr-literal-body.md) 承接；签发仍待该页关闭）。详见 §5/§6/§10。

**用户 2026-11-29 裁定**：先出正式架构设计再拆专项。已入册
[Design 63](../design/63-ac-autoui-native-host-seam.md)，并拆出
[1160](archive/1160-ac-component-loadable-module.md)（编译器侧：可加载模块与状态根）与
[1161](1161-ac-guest-host-dispatch.md)（宿主侧：AC guest 派发面）。1097 保留宿主切片验收与
`IF-1068-AC-DESKTOP` 签发职责，T-02 改为消费两份交据后取 V-AC-DESKTOP/OWNER。

### 2026-11-29 r5 · 最小 AC 宿主交付与逐页差额

先用已交 A/W1 子面完成 T-01/T-02，独立复审并阶段合入最小宿主，签发 `IF-1068-AC-DESKTOP`。该阶段可与 [1159](1159-w1-av-final-regressions-and-receipts.md) 的 W1 收尾并行。T-01 建逐页 AC 差额表，T-02 回填首批实跑并把直接 AC 语言缺口按批交给 [1144](1144-ace-ac-language-corpus-parity.md)。T-03 取得 [985](985-ace-m2-certification.md) 正式 `UI-W1-AV` 后完成全量验收，再签 `UI-W2-AC`。

### 原规划记录

2026-11-19。本计划独立交原生宿主与 W2。原 T-05/T-06 及对应 T-07/T-08 的 AGE 实施、验证、复审合入迁 [公共域](1102-age-ac-gallery-fusion-and-capabilities.md)、[G2](1104-age-ac-game-2d.md)、[G3](1105-age-ac-game-3d.md)。

### 2026-11-19 r3 · 接收AV-ONLY阶段与非AV检查恢复

用户已明确1078–1096只验AV，公共语料中AC/A2X等检查先以检查级#ignore暂缓。其未实现/未运行/失败不阻AV计划，不充PASS；本包进入对应后端开发/验证阶段后，逐check接手、移除本阶段标记并真实执行。共享源码、原oracle/条件/owner和本包完整验收门保持；不得要求AV计划先交非AVPASS。本轮仅修订规划。

### 2026-11-19 r2 · 公共语言语料按特性共源（仅规划）

按用户要求接[共享语料设计](../design/testing/ace-feature-organized-autodown-corpus.md)与1078的`IF-ACE-FEATURE-CORPUS/1`。AC所用公共语言切片复用language同Case、同source/project指纹，独立运行机器产物和诊断/资源检查。W2 完整源与 GUI/GPU/宿主负控保原门，实际 AV 子面已交可先行。 原任务ID/数量/进度与已有证据边界保持，本轮不施工、不迁实际测试。

拆分前，2026-11-19 从 [1068](1068-ace-m2b-three-backend-parity-and-aac-proof.md) 原 T-04 接过 AC 领域实现和独立交付。收据协议保留 `IF-1068-AC-DESKTOP`、`UI-W2-AC` 与 `IF-AGE-GFX-AC/<cap>`，各收据记录实际生产计划和版本。现为草案，所有验证待执行。

## 1. 目标

以真实 Windows AC 机器码运行同源 AutoUI/Widgets，通过已有 Iced 宿主验窗口、输入、资源和生命周期，交 IF-1068-AC-DESKTOP 与 UI-W2-AC。

## 2. 架构方案

同一 Node 源经 Schema/Checked HIR、MIR、AC 机器函数和 967 typed Rust FFI 到达同一 Iced 宿主。宿主事件按版本路由到机器码 handler，状态和绑定由 AC 业务执行。原有 Rust 宿主、renderer、资源和入口可复用。共享语言、普通标准库和通用机器 lowering 的问题回对应 AAC、标准库或 ABI 生产任务修复。

## 3. 技术栈

复用 ACE native/Cranelift、967 typed ABI、978 候选 SDK、980/981 宿主与 AGE renderer、现有 TestCase/AutoDown 语料。实现时使用 `D:/autostack/.wt/lang-1097/auto-lang` 和需要的同组 `auto-ui` 工作树、分支 `plan-1097-dev`。证据归 `D:/autostack/plan-artifacts/plan-1097/`。

## 4. 需求分析与背景调查

985/A 已在 `95c7fbad8` 正式交 M2A-08。980/981 已有 HELLO/AXR0/SOURCE，原窗口与源接口可复用。完整 W2 取正式 W1 的全分母。归档 [1071](archive/1071-autoui-w1-av.md) 提供已交 U01、原分组与生产入口子面。其余 U02–U06 和关联 Widgets 取 [AutoUI 逐例交付表](../../../auto-ui/docs/plans/README.md#u04u06-逐例交付) 汇总实际 AV/Iced 阶段收据。U02 取 104，U03 取 105 正式汇总（含已交 124/125 的适用来源），U04–U06 按原 demo 和 Widget 页逐行接收各自正式 AV 收据。完整 W2 仍核完整 W1；A2Vue 走各自交付条件。宿主接缝最小切片可先取 A 的接口和正式同源用例。1067 已交的调度路径按实际用例消费，所需后续调度切片按 [AAC 归属表](../design/59-aac-native-bootstrap-and-compiler-subject.md#现有-ac-差额的实施归属) 接收。扩展 AGE 域另取 [1075](archive/1075-age-av-content-and-fusion.md) 对应同源 AV cap、原 981 类型及资源合同。进度以正式来源为准。

## 5. 详细设计

### AV-ONLY接收与本目标启用

1078的IF-ACE-FEATURE-CORPUS/1和1096的AV语言证书允许携带非AV#ignore/NOT_RUN行，接收时只核AV声明和迁移义务未丢，不以非AVpending回卡AV独立出口。本包实际验证自己的后端/代际时，由原生产任务逐check去掉AV阶段#ignore，保原平台/ignore与oracle，按当前同源/工具/SDK身份运行；失败属于本目标任务，必须修到本目标required齐才签其完整出口。1068/985的最终多端门及AAC独立门不接受忽略充PASS；AV阶段通过从不冒多端通过。

规范影响：公共作者/引用/选择/迁移协议由1078统一在拟`docs/specs/auto-test-case/feature-organized-corpus.md`沉淀；本消费者只在自身原SD/模块Spec记录实际Case引用、目标动作和正式证据，不再各写一套公共协议。AC-FC属于本包验收增量，原SD与目标义务全部保留。

### FC · canonical语言输入与旧义务承接

AC所用公共语言切片复用language同Case、同source/project指纹，独立运行机器产物和诊断/资源检查。W2 完整源与 GUI/GPU/宿主负控保原门，实际 AV 子面已交可先行。

由原T-01/T-02/T-03按其职责消费/迁移对应行，保原source/expected/check及条件，重复仅在完整输入闭包/语义等价时合并，原义务→canonical Case/check映射不得丢；既有固定组/suite/worker读者按1078接口切换，不新建按后端/代际维护的Auto副本。缺字段/目标接口由1078和实际producer在原框架有界补接，不要求本包先等全AV/全AAC完成。

| 交付 | 输入及边界 | 下游 |
|---|---|---|
| `IF-1068-AC-DESKTOP` | 980/981 已验接面、同版 ABI/SDK、同源最小中文函数与 002 Node Counter。T-02 取得 V-AC-DESKTOP 和 OWNER 实跑证据，经宿主切片独立复审及阶段合入后签发。 | W2、AGE 实际域、1068/985 |
| `UI-W2-AC` | 正式 W1 全 U01–U06、Widgets 加已验宿主切片，每行真机器业务、同窗操作、错误及资源。按阶段独立复审并合入，可在 W3 开工前交。 | 1074、OS064、1068/985 |

W2 独立签发。AGE 域由 [1102](1102-age-ac-gallery-fusion-and-capabilities.md)、[1104](1104-age-ac-game-2d.md)、[1105](1105-age-ac-game-3d.md) 消费正式宿主及 W2。宿主/W2 收据记录 source/Schema/compiler/ABI/SDK/机器产物/宿主 hash、oracle 和适用范围。

### 最小宿主的独立交付

T-01 从 M2A-08、980/981 正式接口和已交 W1 子面固定最小源码、CLI/SDK 入口、机器产物和 ABI。T-02 用原中文函数与 002 Node Counter 跑真实 Iced 窗口，核机器码处理器实际接收 typed 事件，业务状态与可见帧分别读回。按原 V-AC-DESKTOP/OWNER 验双实例、借用和 owned 输入、错误 ABI 或类型、关闭重开、迟到事件和最终释放。

两项验证齐后，沿原 review/merge 流程对宿主切片独立复审、合入并签发 `IF-1068-AC-DESKTOP`。收据固定源码、命令、ABI/SDK、机器产物与宿主版本、独立预期和负控。宿主阶段与 1159 并行，前者由 1097 交宿主，后者逐例向 985 交 W1 收据。985 签发 `UI-W1-AV` 后进入 T-03 全量验收。两阶段各自保留复审和合入证据。

### T-01 冻结的接缝事实（2026-11-29 实核）

| 接缝 | 冻结事实 | 证据 |
|---|---|---|
| 最小源 | `auto-ui/examples/ui/ace-node-counter/src/front/app.at`（sha256 `6016EB863F94499E…`，25 行：`node Counter`＋`msg Inc/Dec/Reset`＋`model var count int`＋`view`＋`on`）与 002 原计数业务同源 | 文件哈希；980 B-NATIVE-I 派生副本 |
| 宿主入口（已交 AV 线） | `ace_node_desktop_window.exe --source <app.at> --evidence <out.json> [--script] [--instances] [--min-frames]`；`AUTO_UI_ENGINE=ace` → `run_ace_node_desktop_app_entry_with_access`；窗口 `run_app_with_theme::<AceNodeDesktopWindow>` | auto-ui `run_vm.rs:65-94,188`；`auto-ui-runtime/src/lib.rs:117-157`；example 头注释 |
| AV 独立预期（控制面） | `cargo test -p auto-ui-runtime --features ace-bridge --test ace_node_desktop p980_node_desktop_counter_trajectory_and_two_instance_ratio` → **ok**（轨迹 0→1→0→0、两实例 2:1 全绿） | 本次实跑 exit 0，0.18s（前置 `--prep-only` + `ACE_NODE_DESKTOP_PREPARED_RUSTC`） |
| AC CLI 与产物 | `ac-native build-source <file.at> --source-profile <core\|scalar\|text\|record\|text-record> --entry <name> --output <exe>`；产物 `<exe>` ＋ `<stem>.ac-link.txt`（含 backend/mir-lowering/units/manifest-fp/per-unit sha256）；五 profile 均为 `mn` 后端 `mn:msvc-x64/priv-i32-bool-v1+mir-v5` | `experimental/ace/target/debug/ac-native.exe`（2026-11-26 build，sha256 `96B03FD382A7632C…`）；`ac-native backend --json` |
| host→guest 机器入口 | **不存在**。`ace-native` 只出 COFF→PE exe，无 JIT/DLL；967 typed entry 仅载六标量、子 PE stdin/stdout 单发帧 `mn891.typed.frames/v1`，无可承载 `Str`／实例状态的常驻派发面 | `native/src/typed_entry.rs:1-15`；`link_driver.rs` 无共享库输出 |
| guest→host 效果面 | 已存在可复用：`Ui980Hooks`（`#[repr(C)]` extern "C" 表）＋`ui980.open/apply_text/apply_int/apply_bool/apply_str/poll_event/close` 符号；`WidgetHostProvider` trait | `ace_node_desktop.rs:141-244`；`av-core/src/widget_host.rs:155` |
| AC 对组件面 | `lower_checked_collections_age_component` 存在，但**仅** `ace-av` 消费；`crates/native`、`m2-build`、`aac` 零引用；`arm_of_domain` 无 component 分支 | grep 实测；`native/src/driver.rs:212-223`；`av/src/age_component.rs:355` |

**首轮判别结论**：可复用的窗口/renderer、`Component` 路由、会话·实例·代际纪律、guest→host 效果面、
负控与 frame/state 读回都在；缺的是三件编译器侧接缝——① 组件程序到 native 的产品通道
（**不是**语法准入：共享前门已受理 `node`，见 Design 63 §2），② 可加载模块与调用方状态根
（含常驻字段 cell 的寻址），③ 一个 in-process、可承载 `Str` 与实例状态的 host→guest 机器派发面。

### 逐页 AC 差额表（T-01/T-02）

T-01 在本计划材料目录建立下表，逐条导入已交 W1 的 U01–U06 示例和 Widgets 页。以原验收行、Case/check ID 为主键，引用原源码、预期、动作、资源/权限和平台条件。一页有多个原检查时分别登记。W1 收据逐批到达即追加，T-03 用正式 `UI-W1-AV` 核齐全量。

| W1 原例／检查 | 原源码与独立预期 | AC 入口与版本 | 首个失败点 | 修复责任 | AC 结果与复验 |
|---|---|---|---|---|---|
| U01 · 002 Node Counter 的原窗口与事件检查 | 980/1071 原入口与状态预期；0→1→0→0、两实例 2:1 | `ac-native`（2026-11-26 build，sha256 `96B03FD3…`），五 source profile 全测 | 诊断 ``text source.syntax: expected `fn`, found `node` ``，exit 1（五 profile 同错） | 组件程序到 native 的产品通道归 [1160](archive/1160-ac-component-loadable-module.md)；宿主侧归 [1161](1161-ac-guest-host-dispatch.md) | 未通过。AV 控制面同源同预期 PASS（见上表） |
| 980 MIN-A-UI 最小副本 `ace-node-counter` | 同上独立预期，最小 Node 业务面 | 同上 | 同一源首错（前门拒 `node`） | 同上 | 未通过；前门准入后仍需 host→guest 机器入口 |
| W1 全量（35 示例＋70 Widgets 页中的已收行） | 逐页原 source/oracle/动作/资源条件，按 `m2-autoui.md` §14 登记 | — | 共用阻塞：前门准入＋组件 MIR→native＋host→guest 机器派发三缺一即全页不可跑 | 按 §5 提议专项立项；宿主切片仍由 1097 承担 | 未跑。待共用阻塞清除后按页探测并回填首个失败点 |


T-02 用已交原例实跑并回填。失败行记录失败阶段、诊断码或运行现象、可复现命令和工件身份。污染复验结果的环境或工具问题也按实登记。每行标明一个实施责任方；同一根因影响多页时，关联各原行。宿主、ABI/库或领域问题交对应现有计划；可独立复现的直接 AC 语言缺口按批交 1144，附原行 ID、最小同源复现、预期、实际结果和受影响页面。1144 交回修复版本及定向收据后，1097 用该版本复验原页并登记结果。

若首批实跑证实同一个共用能力阻塞多个页面，且现有计划均无实施归属，再凭跨页复现和影响范围提议专项立项。

| delta_id | 操作 | 目标 | 设计变化 | 验收 |
|---|---|---|---|---|
| SD-AC-DESKTOP | modify | m2-autoui.md 的实际支持条款 | Windows W2 与 typed guest/source/host 按真实交付登记 | AC-HOST、AC-W2 |

## 6. 测试设计

### V-FC-CONSUMER（work / 原T-01/T-02/T-03，未执行）

同一canonical source变化必须使本包实际目标/代际依赖失效并用独立oracle重验；单目标oracle变异、遗留旧活入口、删原义务映射、零选中/缺required检查和emit冒run分别判红。公共语言输入去重不减少旧资源/错误/恢复/平台条件；typed IR/后端专项及外仓完整产品保原owner。实际结果按Case＋check＋编译器/目标/动作＋source/SDK/provider身份记录，不以AV或其它代结果回填。

| 验证 | 真实输入与判据 |
|---|---|
| V-AC-DESKTOP | 980 项目入口，原 Hello/function 中文、002 Node Counter，主线程真窗口和机器码事件，分别验 CPU/可见文本、0→1→0→0、两实例 2:1。拆 UI submit、宿主偷读 AV、切断 AV/A2R guest dispatch 或 rustc guest 编译进行判别。Rust 预构建宿主合法。 |
| V-AC-DESKTOP-OWNER | borrowed/owned 输入、错类型或 ABI、权限、代际、关闭重开及旧代迟到，错误前拒、保旧、复原、最后 owner 释放；保源位置。 |
| V-AC-WAVE2 / NOCYCLE | 正式 W1 全组和原 oracle、同版 ABI，全 U 组和 Widgets 机器业务＋同一 Iced 窗口/交互/错误/生命周期；删必需组或改为 AV fallback 必红。完整 W2 且 W3 待交时可签 W2。 |

#### V-AC-DESKTOP-FEAS 首轮实跑（2026-11-29，未通过）

| 序 | 命令（工作目录） | 结果 |
|---|---|---|
| 1 | `./target/debug/ac-native.exe backend --json`（`experimental/ace`） | exit 0，五 profile 均 `mn` / `mn:msvc-x64/priv-i32-bool-v1+mir-v5` |
| 2 | `ac-native.exe build-source …/ace-node-counter/src/front/app.at --source-profile {core,scalar,text,record,text-record} --entry Counter --output …/plan-1097/probe-<p>.exe`（`experimental/ace`） | **五次全 exit 1**，诊断同为 ``text source.syntax: expected `fn`, found `node` ``；无产物 |
| 3 | `cargo run -p auto-ui-runtime --features ace-bridge --example ace_node_desktop_window -- --prep-only`（`auto-ui`） | exit 0，ui980 provider 就绪 |
| 4 | `cargo test -p auto-ui-runtime --features ace-bridge --test ace_node_desktop p980_node_desktop_counter_trajectory_and_two_instance_ratio -- --test-threads=1`（`auto-ui`，`ACE_NODE_DESKTOP_PREPARED_RUSTC=rustc 1.98.0 (88d9e12ae 2026-08-18)`） | **ok**，1 passed，0.18s——AV 控制面同源同预期全绿 |

判据：序 2 的拒绝码在**语法前门**而非组件语义，说明 AC 线尚未把 AutoUI 源纳入准入；
序 4 排除"源或宿主本身有问题"，把唯一差额定位在 AC 编译器侧三接缝与 host→guest 派发面。
本条不构成任何 PASS，也不替代 V-AC-DESKTOP／OWNER。


## 7. 验收标准

- [ ] **AC-FC｜owner_stage: work**：V-FC-CONSUMER及§5 FC逐原义务满足，公共语言唯一作者/本目标真实动作与独立结果/迁移映射均可追溯；原独立review复核，merge只接真实落主来源。未交required目标保pending，不因共享目录、少文件或另一端通过而降门。

| AC | 阶段 | 通过条件 |
|---|---|---|
| AC-HOST | work | V-AC-DESKTOP 和 OWNER 真执行通过。宿主切片经独立 review 和阶段合入后正式交 `IF-1068-AC-DESKTOP`。 |
| AC-W2 | work | 全 W1 源/行对应 AC 独立 oracle，正式 W2 释放 1074。 |
| AC-REVIEW | review | 独立核源、机器产物、宿主与运行证据、覆盖和负控。 |
| AC-LAND | merge | 已审变更与支持范围合入，保可定位收据、更新各下游交接。 |

## 8. 执行步骤

| task | owner_stage | depends_on | 工作及结果 |
|---|---|---|---|
| [ ] T-01 来源与矩阵 | work | M2A-08、已交 A/W1 子面 | 钉最小宿主的源、入口、SDK、ABI 和独立预期。按 §5 建立逐页 AC 差额表，随 W1 收据补行。可与 1159 并行。**2026-11-29 部分完成**：源/宿主入口/AC CLI 与产物/两侧 ABI/AV 独立预期已冻结，逐页表已建并回填共用首错与三接缝；**未勾**——逐页行须待共用阻塞清除后按页探测才有真实首错。 |
| [ ] T-02 机器 guest 与 typed 宿主 | work | T-01 的最小切片 | 跑通原中文函数和 002 Node Counter，取 V-AC-DESKTOP/OWNER 证据，经宿主切片独立 review 和阶段合入签发 `IF-1068-AC-DESKTOP`。回填首批逐页差额，将直接 AC 语言缺口按批交 1144 并追踪原页复验。**2026-11-29 阻塞**：AC 五 profile 全在前门拒 `node`（exit 1），且 `ace-native` 无组件 lowering 消费者、无 host→guest 机器派发面；V-AC-DESKTOP 的"真窗＋机器码事件"前提不成立，未取得任何收据证据。见 §10。 **2026-11-29 r8**：编译器侧接缝已交（`433c79034`，见 §0 r8）——Node Counter 可构建/装载/机器读回 `0→1→0→0`、两实例隔离；宿主侧派发面（1161）与独立复审/阶段合入未做，故不勾。 |
| [ ] T-03 全 W2 | work | 正式 `IF-1068-AC-DESKTOP`、985 签发的 `UI-W1-AV` | 对账 W1 全量，逐项跑原组件、示例/Widgets 的机器路径与交互，核 V-AC-WAVE2/NOCYCLE 和每行复验结果。**2026-11-29 r7**：`UI-W1-AV` 已由 985 r42 签发（35/35 示例、70/70 页），此前置解除；仍阻塞于 `IF-1068-AC-DESKTOP`（待 T-02）。 |
| [ ] T-04 W2 复核 | review | T-03 | 独立阶段复核 T-03 的全量结果。 |
| [ ] T-09 W2 合入与归档 | merge | T-04 | 落主并签发完整 `UI-W2-AC`，引用正式宿主收据，登记消费者版本并归档清理。 |

## 9. 复审记录

2026-11-29 stage: work | plan_id: PLAN-1097 | plan_revision: r8 | round: 4 | outcome: pass（T-02 编译器侧切片，未交整体） | status: executing | worktree: `D:/autostack/.wt/lang-1097/auto-lang`（`plan-1097-dev`，base `d73215390`，code `433c79034`，树 clean） | dependency_revisions: auto-lang master `b1df7a8f5`（未合入，树落后 5 个文档提交）；文本运行时库 blake3 `877557e9c0cffd77…`（worktree 内 `target/runtime-release/ac_text_runtime.lib`） | task_ids: T-02（部分） | evidence: 新增 7 例全 PASS（`acmod_loadable_module`，单例 0.19–1.03s，套件 5.1s/4.1s 两次）；`cargo t ace-native` 316/339 过、23 红＝D-1129-06（22）+ D-1142-05（1）基线存量、19 跳过，36.4s；clippy 对新增代码无告警；rustfmt 对新增/触及文件干净。**oracle 判别力**：轨迹用例以真调用读回，两实例用例在"同路径"条件下由 `acmod_same_path…` 给出相反事实（cell 地址相等、状态共享），即状态实现写错时两者不能同时通过；负控七条各自具名拒。原始输出 `D:/autostack/plan-artifacts/plan-1097/t-ace-native-{prep,r2,r3}.log`（合入时折叠删除）。**机器上并发**：准备前有他会话 `cargo build --release -p ace-av --bin av-worker`（等待 295s 至静默）；组运行期间他会话在跑 `ace-av import_fixture_1148` 与 `auto-shell` 测试。 | 未交: 宿主侧派发面（1161）、文本叶出口机器调用（Q-63-03）、带载荷 handler/多 cell/浮点字段的读回用例、独立复审与阶段合入 | next: review（对本切片做独立复审）→ 1161 宿主侧 → T-02 取 V-AC-DESKTOP/OWNER。

2026-11-29 stage: work | plan_id: PLAN-1097 | plan_revision: r7 | round: 3 | outcome: blocked（仅 T-02 及其下游） | status: executing | worktree: `D:/autostack/.wt/lang-1097/auto-lang`（`plan-1097-dev` @ `d73215390`，落后 master 5 个文档提交；`.git` 指针原为 WSL 路径 `/mnt/d/...`，本轮改回 `D:/autostack/auto-lang/.git/worktrees/auto-lang20`） | commit: 工作区簿记 | task_ids: T-02 及其下游 | evidence: 985 §9 r42 签发行与终账行（master `b1df7a8f5`）实读核对；1160/1161 frontmatter 均 `status: drafting`、0/6。**树内发现未提交、未登记的 T-02 WIP**（mtime 2026-11-29 15:24–15:28，r6 簿记之后，上一会话中断遗留）：`experimental/ace/crates/native/src/acmod.rs`（新，385 行，文件头自标 `PLAN-1097 T-02`，可加载模块 lowering＋导出表）、`src/link_driver.rs`（+124，`link_dll`：`/DLL /NOENTRY`）、`src/emit.rs`（+37）、`src/lib.rs`（+1）、`examples/acmod_probe.rs`（新，89 行探针）。内容落在 1160 T-02～T-04 的范围，与 r6「T-02 等 1160→1161 合入」的口径不一致；本轮未改动、未提交、未构建这些文件，处置待用户裁定。 | next: user。本轮未改产品代码、未跑固定组、未签收据。

2026-11-29 stage: goal | plan_id: PLAN-1097 | plan_revision: r6 | round: 2 | from: work | outcome: pass（设计/拆分交接） | status: executing | worktree: 未建（仅设计文档、计划簿记与探针） | commit: `fcf517980` | next: user（等 1160→1161 合入后回本计划 T-02；T-03 仍等 985 `UI-W1-AV`）。本轮按用户裁定落 Design 63 并按 L2 拆 1160/1161；未改产品代码、未跑固定组、未签收据。

2026-11-29 stage: goal | plan_id: PLAN-1097 | plan_revision: r6 | round: 1 | from: work（T-01 事实冻结） | outcome: blocked | status: executing | worktree: 未建（本轮仅实测探针与计划簿记，无产品代码改动） | commit: 工作区未提交 | next: user。本轮实跑：`ac-native` 五 profile 对最小 Node Counter 全 exit 1（`text source.syntax: expected fn, found node`）；AV 控制 `p980_node_desktop_counter_trajectory_and_two_instance_ratio` exit 0（0.18s）。结论：AC 编译器侧三接缝（前门准入／组件 MIR→native／host→guest 机器派发）缺一即不可跑，宿主其余面可复用；T-03 另受 985 `UI-W1-AV` 未签发阻塞。

- 2026-11-29 r6 工作轮。T-01 冻结源/入口/CLI+产物/两侧 ABI/AV 独立预期并建逐页表；T-02 首轮探测定位共用阻塞并提议专项立项。未改产品代码、未签收据、未跑固定组（仅 AC CLI 探针与 AV 定向控制）。

- 2026-11-29 r5 规划修订。增补 T-01/T-02 宿主阶段交付、与 1159 的并行条件、逐页差额及 1144 交接。T-03 取 985 正式 W1 收据及最小宿主收据。当前仍为草案 0/5，实施与实跑待执行。

- 2026-11-19 r3规划交接：明确AV路线只选AV，非AV#ignore由本目标实施阶段逐项恢复；原任务/状态/进度、完整门与原预期保持，本轮没有实现或运行。

- 2026-11-19 r2：`stage: new/revision`，`outcome: pass`（规划静态预检），`next: work`待后续指令/所需来源。新增FC/V-FC-CONSUMER/AC-FC，原T-01/T-02/T-03补接同源语言/迁移合同，任务/进度不变；未移动用例、修改expected、运行或合入。

2026-11-19 草案接手原 1068 T-04。W2 与三端最终验收分属不同计划，原检查尚待执行。

## 10. 待澄清事项

### Q-1097-01（T-02 前置，2026-11-29 已裁定）

AC 宿主阶段（`IF-1068-AC-DESKTOP`）的前置不是"接机器函数"，而是要补三件编译器侧接缝：
① 组件程序到 native 的产品通道；② 可加载模块与调用方状态根；③ in-process、可承载
`Str` 与实例状态的 host→guest 机器派发面。用户 2026-11-29 裁定先出架构设计再拆专项：
[Design 63](../design/63-ac-autoui-native-host-seam.md) 已入册（§7 留 Q-63-01～04），
拆分 [1160](archive/1160-ac-component-loadable-module.md) 与 [1161](1161-ac-guest-host-dispatch.md)。
T-02 的启动条件改为"1160 合入 + 1161 合入"，本计划消费其收据取 V-AC-DESKTOP/OWNER。

**2026-11-29 r8 更新**：用户裁定编译器侧接缝（1160 范围）直接在 1097 内做，1160 归档并入本计划
T-02。三接缝现状：① 组件程序到 native 的产品通道 **已交**（`acmod::build` / `ac-native build-module`）；
② 可加载模块与状态 **以 `state.mode: module` 交付**（每实例一份模块文件即隔离；B1 状态根作首参
未实现，见 §0 r8）；③ host→guest 机器派发面 —— 编译器侧的导出入口与回执机器帧已交，**进程内
派发、实例生命周期、ui980 效果面归 [1161](1161-ac-guest-host-dispatch.md)**（未做）。r6 记的
"前门准入"缺口不成立（见 §0 r8 更正）。

### Q-1097-02（阻塞 T-03/T-04/T-09，外部条件）——**2026-11-29 r7 关闭**

r41 时 `UI-W1-AV` 因画廊首页 `index`（D-985-W1-06）未收而不签发。r42（2026-11-29）由
[1162](archive/1162-age-view-text-leaf-attr-literal-body.md) 补齐 index（实现 `28a636eb5`、复审补丁
`8610fcff7`），985 终账 **35/35 示例、70/70 Widgets 页**，`UI-W1-AV` **已签发**，D-985-W1-06 关闭；
逐行 canonical 台账见 `m2-autoui.md` §14「W1 分母逐行台账」。T-03 的 W1 入口条件按原顺序成立，
局部 W2 探测的例外路径作废。T-03 现唯一前置为 T-02 的正式 `IF-1068-AC-DESKTOP`（见 Q-1097-01）。

由 T-01 按当前 CLI 和 SDK 冻结真实 AC 选择器、产物及宿主 ABI，录入当时的正式来源（r6 已完成，见 §5）。
