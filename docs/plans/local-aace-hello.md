---
plan_id: LOCAL-LANG-AACE-HELLO
status: execution_done
feature_name: aace-hello
author: [Codex]
created_at: 2026-12-30
updated_at: 2026-12-31
plan_revision: 10
current_step: 42
total_steps: 42
depends_on: []
supersedes_spec_components: []
new_spec_components: []
touched_goals: []
---
# auto-lang · 生成式前端与 AAV 执行

> **2026-12-31 交接**　[从 Spark 接续](../design/strategy/v06-m9-m13-delivery-roadmap.md#spark-handoff)。两仓均从 `master` 接续。以下为原 `fix-aace-hello` 的 Windows 验证基线，分别为 auto-lang [`50a862b36f`](https://github.com/auto-stack/auto-lang/commit/50a862b36fcfc490ce60d3aa9f8f54b17160d048)、auto-ui [`663a8bd032`](https://github.com/auto-stack/auto-ui/commit/663a8bd032bcbf80d4fbb7b537298c37a4adb238)。下方的旧提交、磁盘路径及“未上传”描述均对应当时的本地验证。进度到 019，020 待验。

## 0. 变更摘要
按用户更正，把首个样本从 Calc 前移到 Hello，先验证 AV。仅 Windows x64 本地试点，不上传、不并入主线、不动 Cranelift。Spark 统一取号前使用本地标识。

## 1. 目标
直接把原始 001 和 002 的 `app.at` 传给 AAV，移除临时程序投影。先验 Hello，随后在 Counter 窗口验证点击、事件、状态和重绘，最后分别记录 AAC 构建与 AA2R 发射的最早结果。

## 2. 架构方案
r2 使用显式构建的 `aav-ui.exe`。生成式 AGE 前端读取原文件。AAV 持有模型、计算文本并执行内联及具名事件。窗口桥接器将固定视图与求值结果组合，AutoUI 负责原生绘制和回传输入。启动过程中不生成 Auto 源文件。r1 的投影记录仅作历史参照。

## 3. 技术栈
Windows x64，M7 profile-age-package，M8 Windows SDK，Python 3，Auto，AutoUI/Iced。工作树分支 fix-aace-hello。证据放在 D:/autostack/plan-artifacts/fix-aace-hello。

## 4. 需求分析与背景调查
[Design 78](../design/78-v06-aace-and-product-architecture.md#desktop-parity)与[双轨路线](../design/strategy/v06-m9-m13-delivery-roadmap.md#desktop-parity)。基线 66b953f4c6。原 m8-aace-cli 的 run 入口需要普通程序入口。aac/hir/core_hir.at 的事件程序入口不负责返回视图。 两仓为同组专树。M8.5 SDK 和 M7 前端离线只读复用。

## 5. 详细设计
r4 在内存处理分隔符，保持 UTF-8 源跨度。依赖图、类型和消息参数进入组件编译。宿主负责窗口、字符串、存储与剪贴板，计算和处理器的控制流在三种目标中执行。

`scripts/build_aav_ui.py` 调用 `--aav-ui-hir` 制备带受锁定 AGE 前端的 VM。`aav/driver/aav_ui_main.at` 提供一次性求值和 `--live` 会话。`aav/host/ui_session.at` 在内存词法缓冲区按等长引号处理反引号，保留原始 UTF-8 源跨度并解释简单字段插值。每次事件先复制一份模型，整组赋值和文本求值通过后再提交。`ui_eval.at` 构造内存指令交给 `exec_module` 做整数运算与逻辑非。该子集不具备通用类型检查、完整 ABC 降低、包依赖解析或动态视图结构。

### 规范增量
本次仅更新显式实验入口，保留默认 SDK 和发行规范。

## 6. 测试设计
V-07 对照完整 Calc 入口、模块和语法负例。V-08 AAV 原始应用交互。V-09 两种原生 Release 单进程运行，按键、渲染、状态和已知计算结果逐项复核。隔离本地存储，禁止上传。

- V-01 用原始文件逐个直跑，另以普通字符串程序做阳性对照，定位最早诊断。
- V-02 用两个最小示例和完整 001 原文验生成树、执行值、身份、可见标题、首图及关闭。中文函数和替换文本区分硬编码输出。
- V-03 语法错误、类型错误、缺件、未知控件或事件不得显示旧结果。确认原文摘要未变。每项独立测时。
- V-04 原文件直入会话，检查输出无临时 `.at`，测试文字函数、中文、插值和异常输入。
- V-05 检查 Windows 窗口 PID、事件序列、模型、标题像素变化及重复状态，另测乱序、失败回滚和 1,000 次无窗递增。
- V-06 用相同文件及独立缓存执行 `--ace-impl=auto` 的 build、emit-rust 与普通 run。补测主题依赖和整数阳性对照。

V-10 Windows x64，使用 r4 原应用，编译单元、UI 清单、图标和调色板一致。预建依赖与应用制备分别报告。原始程序和性能探针分开。用交错顺序重放同一输入，区分事件、视图及首帧显示。

V-11 延用 r5 原始 Calc 及 SDK，复查三路模型、持久化、图像与性能分段。记录缓存失效、失败及退出和复用边界。

V-12 用统一的应用入口先扫描示例，再在 Windows x64 构建三路 Release。隔离存储、测试窗口事件、模型和可见内容，对比相同源文件及三路结果。

V-13 从 011 到 015 逐项检查包、树、三路编译及窗口。保留失败与边界，测试隔离数据，不修改示例或 Cranelift。

V-14 按 016 至 019 原包执行三路构建及界面检查。复核依赖和实际业务断言，不修改示例或 Cranelift。

## 7. 验收标准
AC-14 登记实际支持的页面、数据来源及宿主分工。通过须具备原包身份、可执行文件和对应场景记录。
AC-13 依序修复可见性、复合类型、定时器与 Store。通过须有原始包、实际后端执行和对应场景证据。
AC-12 推进 Calc 之外的示例，至少覆盖双向转换、无消息页面、字段校验和主题切换，保留未覆盖项。只在本地验收，应用及 Cranelift 不变。
AC-11 七项优化需在应用路径生效，保留错误语义与持久化。验证同源三路窗口和计算，相对 r5 如实报告得失与未覆盖项。
AC-10 对齐七个性能维度及计算正确性，注明样本、分位口径、操作系统干扰和宿主归因边界。仅本地，不改应用和 Cranelift。
AC-07 解析不再超时，原文件未变。AC-08 四种语法完整用于 Calc，先通过 AAV。AC-09 AAC 与 AA2R 独立运行，不含 AAV、源码与运行时编译。明确统计宿主分工。

- AC-01 完成 V-01 并保留原始失败，区分 UI 入口与普通 run。
- AC-02 V-02 取得真实 AAV 执行结果，旧实现调用数为零，无网页或 RACE 计算。
- AC-03 V-03 按层拒绝，给出可复建步骤、未验项和下一阶段。
- AC-04 两个示例可经 UI 专用 AAV 直接读取，源文件摘要不变，原入口投影已移除。
- AC-05 真实点击和键绑定共 12 次，窗口显示与模型一致。无效事件不可污染后续成功结果。
- AC-06 逐路记录首个诊断、正对照和下一步。此项只验可运行性，编译失败保留为未打通。

## 8. 执行步骤
- [x] T-01 本仓 work 核对 SDK、样例和原始入口，对应 AC-01。
- [x] T-02 本仓 work 在 T-01 后实现 §5，双仓联跑 V-02，对应 AC-02。
- [x] T-03 本仓 work 在 T-02 后做 V-03 和文档交接，对应 AC-03。复审与合入另行安排。
- [x] T-04 扩展 AAV 和 AutoUI 的直接运行路径，执行 V-04。
- [x] T-05 在 T-04 后执行 V-05，关联 13 帧证据。
- [x] T-06 在窗口验证后执行 V-06，回写路线和本机报告。

- [x] T-07 抽取共享 AGE 前端，比较 AAV 与编译入口原文树，核对主题依赖和组件表示。
- [x] T-08 从受检组件构建 AAC 原生对象和 AA2R Rust，分别链接原生窗口。
- [x] T-09 隔离所有开发工具，对两张窗口分别重放相同交互，核对三路结果。
- [x] T-10 对比变体和首个诊断，记录验证边界，再判断 Calc 试点前提。

- [x] T-11 定位解析超时，核验依赖图和语法树，执行 V-07。
- [x] T-12 生成完整窗口及事件、计算逻辑，执行 V-08。
- [x] T-13 用同一输入构建两路本机原生程序。
- [x] T-14 执行 V-09，记录差异与限制。

- [x] T-15 固定原文、SDK 与缓存状态，串行轮换重建三路，核验可执行文件与阶段时间。
- [x] T-16 在独立存储下实测无插桩窗口的启动、空闲和交互内存、按键到像素更新。
- [x] T-17 在独立测量构建中分开记录执行、事件、视图和宿主调用，用等值输入和结果做归因。
- [x] T-18 按实测值排序后续优化项，保留原始样本、未覆盖项和复现命令。

- [x] T-19 AACE 字符串、受检整数及跨单元调用，核验边界。
- [x] T-20 AAV 安全复用调用帧，验证仍通过真实 VM。
- [x] T-21 桌面持久化合并与正常退出冲刷，验证不同键、失败、重开。
- [x] T-22 控件复用和局部刷新，核验失效与画面。
- [x] T-23 同源 Release 测量并与 r5 对照，复核功能和后续工作。

- [x] T-24 扫描原始示例与已有应用入口，记录首因。
- [x] T-25 本仓实现消息、模型、原生及解释执行，补充正反例。
- [x] T-26 原始示例逐路构建和窗口验证，检查同源及状态。
- [x] T-27 Calc 回归、记录局限与后续工作，核对 AC-12。

- [x] T-28 011 原始 Calculator
- [x] T-29 012 Clock
- [x] T-30 013 Todo
- [x] T-31 014 Weather
- [x] T-32 015 Notes
- [x] T-33 回归、产物与后续工作

- [x] T-34 016 Calendar
- [x] T-35 017 Chat
- [x] T-36 018 Book Reader
- [x] T-37 019 Video App
- [x] T-38 回归、对照和交接
- [x] T-39 Spark Linux ARM64 平台适配（去 Windows 专有假设，保留 Windows 支持；ELF64 `EM_AARCH64` / `aapcs64` / `ar -M` / Linux `mn_typed_trap` / X11 `WM_DELETE_WINDOW`）
- [x] T-40 Spark Linux ARM64 复验 001 Hello、002 Counter、AutoCalc 与 016–019（含 018/019 18 场关窗压测与根因核查）
- [x] T-41 Spark Linux ARM64 逐项推进 020 Music Player、021 Blog Viewer、022 Kanban、023 RealWorld、024 Charts 三路验证
- [x] T-42 Spark Linux ARM64 三路性能对比（12 应用宏观矩阵 + AutoCalc 微基准与宿主边界归因）

## 9. 复审记录
stage: new · LOCAL-LANG-AACE-HELLO r1 · outcome: pass · next: work。用户已授权本地验证。

### 2026-12-30 · r1 历史验证

实现与证据分别见 auto-lang `6800dee85a`、auto-ui `1a22eec26` 和事件用例 `5103775b8`。两仓使用分支 `fix-aace-hello`，配套 auto-parser `ec94e23`、auto-web `f5ea253`、auto-down `ec81459`。均为本地提交或只读依赖。

- V-01 直接给 Windows M8 CLI 的 `--ace-impl=auto run --project <仅含一份原文的目录> --entry app.at` 输入普通字符串函数通过。静态节点报 `hir.unsupported`，带函数的节点报 `mir.base-profile`。001 缺模块，给 AAC 显式列入官方 themes.at 后在该模块的 `pub theme` 处报语法错误。未把普通运行命令记为通过。
- V-02 从 M7 `profile-age-package.bin` 取生成式语法树。适配器用原文的函数、表达式和样式生成单独的 Auto 入口。Windows SDK `0.6.0-m8.1` 的 AAC 产生 ABC，AAV 求值。字面量、中文函数、带主题窗口的 AAV 步数分别为 50、52、58，旧实现调用及 AAV 结束时存活分配均为 0。实际抓取客户端窗口核字形，关闭后核显示收据。另将五份 ABC 直接交 AAV，结果一致。
- V-03 生成式语法报告的 `program` 外层范围可能截在中文注释中，使用完整原文作为根的范围，子项仍逐一核字节边界。失效报告、错误输入、类型不符、未支持的事件、重复文本与缺 SDK 均有拒绝检查。修改独立副本的条件和主题后核新输出，未改作者文件。
- 补充检查对 `app-a2r.at` 原文独立发起 `events` 编译与 `aav age-dispatch`。三次 Inc 后两实例计数 2、1，三个非法请求均拒绝。未连接窗口点击。
- 原生两路仍有缺口。整数最小程序能构建 PE 和输出 Rust 工程。返回字符串时 AAC 原生构建遭 `bridge.capability` 拒绝。AA2R 前的 CLI 不能读取未带引号的 `result: str` 或表达式的 `type: str`。这些问题留作下一阶段，未改后端。AV 的通过范围限上面列出的显式适配。

[本机报告与复现命令](D:/autostack/plan-artifacts/fix-aace-hello/验证报告.md) · [三份窗口及两份对照](D:/autostack/plan-artifacts/fix-aace-hello/verified/) · [直接重放](D:/autostack/plan-artifacts/fix-aace-hello/replay.json)

stage: work · outcome: pass · next: review。仅本地试点验收，未做独立复审、合入或发布。

本仓命令为 `python -B scripts/test_aace_ui.py -v`。两项测试通过。共享入口见 [aace_ui.py](../../scripts/aace_ui.py)。

### 2026-12-30 · r2 原文会话和真窗

- V-04 通过。语言侧 3 项报告测试、跨仓 16 项集成测试通过。包括中文函数、带条件的整数参数函数和原有独立 SDK 事件回归。测试树与主工作区两个 demo 的原始文件摘要一致。
- V-05 通过。同一个窗口和 AAV 会话完成 9 次鼠标点击和 3 次窗口按键。计数为 0、1、2、1、0、−1、0、−1、0，随后切换 Solarized 和 Auto 的明暗模式。文本区域像素随状态变化，相同状态复现。另一个独立会话连续递增 1,000 次均核对通过。
- V-06 已查明两路都未打通。001 的主题导入报 `source.module-missing`，额外提供官方主题源码后在 `pub theme` 处报语法错误。002 的 `widget` 附近报 `source.syntax`。最小无主题 Hello 报 `hir.unsupported`。两路整数对照均生成且运行了本地 PE。默认 M8 run 也未接入此次独立入口。

[本机复现与证据](D:/autostack/plan-artifacts/fix-aace-hello/direct/验证报告.md) · [窗口轨迹](D:/autostack/plan-artifacts/fix-aace-hello/direct/counter/clicks.json) · [原生首败](D:/autostack/plan-artifacts/fix-aace-hello/direct/native/)。

stage: work · revision: 2 · next: review。未合入、未上传，未更改 Cranelift。

### 2026-12-30 · r3 原生窗口

用户授权在本地继续，基线 auto-lang `cce0745933`，auto-ui `ba6647c94`，复用 r2 同组工作树。不修改应用和 Cranelift，不上传。三路都需直接以同一份组件为输入，并通过真实窗口验证，再进入 Calc。

#### r3 设计与证据

共用 `aac/source/ui_frontend.at`。单独编译的 `ui-frontend.exe` 输入清单不含 AAV。语言侧 `scripts/aace_ui_hir.py` 与 UI 侧 `aace_view.py`、`aace_ui_package.py` 将字段、字面量、插值、赋值、事件、主题依赖、标题和视图结构写入带源码位置的 `aace.ui.component/1`。这个表示属于桌面驱动层。AAV 继续在进程里求值，窗口桥接器用同一表示校验。默认 SDK 仍保留 r2 记录的普通项目处理行为。

- T-07 两个原始组件的 AAV、独立解析器 AST 逐字节一致。三个入口的组件表示一致。官方主题发布清单及 pac.at 依赖在构建前核对。原生构建提前展开主题，程序只读取嵌入的数据。
- T-08 两路从同一组件表示派生相同标量编译单元。AAC 以受检函数标识映射到真实 COFF，链接 `ui.lib`。AA2R 使用实际发射的 Rust 模块。模型以整数、布尔和静态字符串编号表示，文本组装、事件路由与窗口由生成的 Rust 和 AutoUI 宿主实现。编译单元附带 SDK 要求的进程入口，该入口不进入窗口。首次样本有 3 个函数，Counter 有 13 个。未修改 Cranelift，未把原始组件直接交给普通 M8 CLI 后宣称成功。
- T-09 Windows x64 三路真实窗口的 Hello 截图一致。Counter 各自 9 次渲染按钮 press 和 3 次定向窗口按键。比较全部 13 帧模型、视图、按钮事件、主题和 PNG，逐帧一致。4 个原生 EXE 各复制到独立目录，PATH 仅 System32，窗口 PID 等于 EXE PID，Windows 作业限制及记账均为 1 个进程。物理指针测试受焦点与鼠标变化中止，未据此宣称屏幕坐标点击通过。改用 AutoUI 窗口测试协议按渲染时控件标识触发按钮。初次测试有 10.73 秒与 10.09 秒超时，固定树只查询一次控件 ID 后重测为 7.493、8.027、6.835 秒。
- T-10 独立变体改字段名、初值、步长与中文文案。两个后端的真窗均从“合计 7”变为“合计 10”，PNG 一致。`test_aace_ui.py` 3 项，`test_aace_ui_codegen.py` 3 项，`test_aace_ui_package.py` 11 项，`test_aace_component.py` 6 项，`test_aace_hello.py` 17 项通过。首次原生入口的测试脚本因焦点丢失清理超过 10 秒，缩短失败清理并在启动失败时关闭自己的窗口。`check_aace_matrix.py` 可复核三路证据。
- Calc 2.1.1 首次试验只读。完整入口两次分别在共享前端和 AAV 超过 8 秒，未生成可用应用。将导入和样式原句、带参消息和条件视图最小对照分别验证。生成式语法树已有对应节点，静态组件层尚不支持这些节点。下一步先对完整解析做耗时定位，再扩展多模块依赖、样式、带参消息、控制流和视图。未做 Calc 原生版性能比较。

[本机报告与复现命令](D:/autostack/plan-artifacts/fix-aace-hello/native/验证报告.md) · [三路核对](D:/autostack/plan-artifacts/fix-aace-hello/native/matrix.json) · [原生程序](D:/autostack/plan-artifacts/fix-aace-hello/native/Release/) · [Calc 诊断](D:/autostack/plan-artifacts/fix-aace-hello/native/calc-input/view-diagnostics.json)

stage: work · revision: 3 · next: review。分支保留在本地，未合入或上传。

### r4 · 原始 AutoCalc 桌面试点

本地 `D:/autostack/.wt/fix-aace-hello`，两仓分支均为 `fix-aace-hello`。auto-lang 从 `fb3f9eea43` 到 `91a5f68d3a`，auto-ui 从 `d45360b6f` 到 `20963cb72`。Calc 使用 `e3b63e93` 的原始七文件，源包摘要 `d551b21e27c37130a2287e1a0e8f060915391cae3e0f9cb83054ee83af332734`。仅本地，未上传，未修改应用源码或 Cranelift。

- T-11 / V-07 初始超时来自嵌套分支消费分号后仍需换行，以及反复扫描 UTF-8。内存词法副本保留字节偏移。实测 98,392 字节入口耗时 3.88–4.28 秒。依赖闭包共 255,111 字节。七个模块原文与语法树在三路逐一核对。
- T-12 / V-08 分单元转换 282 个工具函数和 109 个事件处理器，AAV 执行 ABC。核对 53 个样式、21 个带参消息、74 处条件视图、85 个计算属性和 52 个按键。宿主共享字符串、浮点、存储服务、生成的计算属性和原生视图。按事件失效缓存。加入整数越界与临时值预算保护。
- T-13 / V-09 两个独立 Release 共用同一输入。AAC 链入 COFF，AA2R 使用实际发射的 Rust。图标和主题内置。限制一个进程，PATH 仅含 System32，单文件自检成功。无 AAV 执行核心及客户端编译。
- T-14 / V-09 三路每路真窗 10 个独立场景、74 条事件、12 张截图，另有 16 条隔离自检记录。对照完整模型、消息参数、持久化、渲染树和 PNG 一致。按 AutoUI 测试协议驱动，未做物理指针测试。单个窗口场景最长 4.552 秒。语言侧 25 项、UI 侧 23 项、Hello 17 项和组件 6 项通过。早期制备出现大单元索引失败和深嵌套资源上限，最慢约 99 秒。最终拆为 10 个单元，简化逻辑链、受检整数运算和跨单元调用，原样重放。见[验证报告及命令](D:/autostack/plan-artifacts/fix-aace-hello/calc/final/验证报告.md)和[对照矩阵](D:/autostack/plan-artifacts/fix-aace-hello/calc/final/matrix.json)。

stage: work · revision: 4 · outcome: pass · next: review。仅 Windows x64 专用工程驱动。普通 M8 CLI、全部语法和平台、长时间内存和性能回归另行验证。单次调用对字符串与浮点临时值设 64 MiB 估算预算。分号后无空白的写法沿用原文法。

<a id="windows-r5"></a>

### r5 · AutoCalc 三路性能与宿主边界

两仓沿用 `D:/autostack/.wt/fix-aace-hello` 的 `fix-aace-hello` 分支。auto-lang `d6e3b6b26e` → `1f2875f874`，auto-ui `92defc16a` → `e79984aba`。原应用 `e3b63e935c`，包与 r4 一致。Windows x64 SDK `5136ca30ce5a`，rustc 1.98.0。[本机实测](D:/autostack/plan-artifacts/fix-aace-hello/calc/perf/性能报告.md)附[复现命令](D:/autostack/plan-artifacts/fix-aace-hello/calc/perf/复现.md)、[逐例耗时](D:/autostack/plan-artifacts/fix-aace-hello/calc/perf/cases.csv)与[追加对照](D:/autostack/plan-artifacts/fix-aace-hello/calc/perf/other-cases.csv)。

- T-15 / V-10 / AC-10 同源 9 次串行构建，整包中位 54.82 / 48.87 / 48.41 s，46.36 / 44.36 / 44.22 MiB，顺序 AAV、AAC、AA2R。共享机器有同期任务。温热依赖下构建累计 463.96 s，探针制备 418.13 s，构建记录另计等待 79.26 s。早期负载等待超过 180 s 中断一次，已校验原文件后续跑。
- T-16 每路 6 个独立进程，108 次投递按键后的像素掩码一致。首帧中位 975 / 970 / 953 ms。校准两次超预算和一次时钟校验失败。更换测量方式后正式窗口最长 5.440 s。另开 6 个跟踪和 6 个新旧文件复测进程。同一旧 EXE 的按键至捕获曾为 41 ms，复测约 433 ms。模型跟踪约 2–3 ms，无法把其余时间归给计算或某个后端。
- T-17 三路主测 4,257 个样本。与单独计数、数字复用和内存对照合计 192 个非窗口用例，最长 2.570 s。模型、控件节点数、存储、计算结果、分类计数一致。隔离自检每路 16 条与 r4 相同，耗时 1.274 / 0.378 / 0.364 s。汇总检查 1.420 s。
- T-18 原生数字复用对照省 17%–36%，AAV 待验证跨单元帧复用。语言侧先做字符串基本操作和有类型边界，桌面侧先做持久化与控件复用。设计与路线已记录分工。图表 8 组共 40 项切换逻辑、报告链接与源码摘要复核耗时 0.107 s。未改应用源码或 Cranelift，未上传、合入或替换本机安装。

stage: work · revision: 5 · outcome: pass · next: review。冷缓存、长会话、物理输入、呈帧精确归因和跨平台均未验证，未宣告普通 CLI 或产品发布验收。

<a id="windows-r6"></a>

### r6 · 同源优化与复测

两仓继续使用本机 `D:/autostack/.wt/fix-aace-hello` 下的 `fix-aace-hello`。auto-lang `3483a0f85a` → `917c7dede5`，auto-ui `63fd52edb` → `1d9d0ab09`。Calc `e3b63e935c` 和 SDK `5136ca30ce5a` 延用 r5。[本机对照](D:/autostack/plan-artifacts/fix-aace-hello/calc/r6/性能报告.md) · [命令与首次失败](D:/autostack/plan-artifacts/fix-aace-hello/calc/r6/复现.md) · [逐项时间](D:/autostack/plan-artifacts/fix-aace-hello/calc/r6/cases.csv)。

- T-19 / V-11 / AC-11 字符串与小型叶函数复用，受检整数保留动态乘法宿主检查。预检发现布尔分组错误，修正后 24 项组合真值及应用独立反例通过。2,535 项整数、3 项临时区与字符串检查通过。语言相关 16 项最终通过，首次缺工具路径的 1 项单独补验 2.797 s。
- T-20 真实 VM 嵌套、回收、签名、溢出、异常恢复对照 0.067 s。AAV 计算耗时降低约 54%–60%，平方根仍需约 327 ms。
- T-21 存储与锁 12 项通过，最长 1.030 s，第一次无效锁体夹具导致的失败单列。应用正常退出等待异步写入并检查文件。突然终止仍可能丢最后一批，不用于凭据。
- T-22 UI 23 项，主题、控件和布局复用专项 3 项通过。18 组差量更新对照最长 0.157 s。三路各 10 个真窗场景、74 条事件、12 张图，另有隔离 16 条事件，与旧版一致。场景最长 4.251 s。WGPU 复用绘制命令，仍提交整帧。
- T-23 新版 9 次构建累计 352.00 s，另有等待 33.76 s 和探针准备 109.10 s。每版 4,257 个主样本，18 次窗口启动，108 次按键。旧版有一例异常退出另存，原样复测通过。主检查与对照分别 0.693、0.992 s。图表 41 项、链接及源码检查 0.180 s。未改应用或 Cranelift，未上传、合并或替换本机安装。

stage: work · revision: 6 · outcome: pass · next: review。跨平台、长会话、强制关闭前的持久化、GPU 呈帧和冷启动仍需另验。

<a id="windows-r7"></a>

### r7 · AutoUI 原始示例 001–010

2026-12-30，Windows x64。本地提交 auto-lang `c68c38e498`，auto-ui `9fe8ebef3`、`741f3a260`。[报告与产物](D:/autostack/plan-artifacts/fix-aace-hello/demos/验证报告.md)和[逐路检查](D:/autostack/plan-artifacts/fix-aace-hello/demos/matrix.json)可复核。

- T-24 对照 Calc 构建入口，复现缺少显式消息、参数注解、跨包样式、只读记录和内联输入的失败。检查 35 个编号目录，另 25 个只记录包或视图预检首因。
- T-25 语言侧支持原始闭包、无消息模型初始化、声明反推参数、复合赋值、取整和打印。桌面侧分离 Calc 自检，按包区分名称与存储，校验合成事件及记录。支持主题、条件样式、数字编辑中间态、密码掩码、受控多行输入和静态遍历。最终 Python 语言 12 项 0.106 s、UI 35 项 0.903 s、Rust 宿主 4 项小于 0.01 s，另有三个后端共 30 个独立无窗事件检查。
- T-26 / V-12 每路 10 个 Release EXE。单文件、单进程自检另测。真实窗口每路含初始化 47 条事件和 19 份渲染树一致。最长通过的窗口用例 7.675 s。修复宽页窗口、徽章底色与多行编辑色彩。010 的两份 Iced 离屏截图偶发漏字，采用同一可见窗口的 Windows Graphics Capture 单会话核验，三路输入与提交两帧分别一致，内置截图差异保留。首轮自检和退出超时、双会话采集异常独立留档，原程序复测通过。
- T-27 / AC-12 原 Calc 重新构建三路，391 个函数和处理器，8 个编译单元同 r6。每路 10 场、74 条事件和 12 张截图一致。交错构建期间有锁等待和其他编译负载，本轮不作性能排序。未改示例、Calc 或 Cranelift，未发布或合并。

下一轮复审关注 Iced 离屏编辑器、整模块导入、Store、多参数与时钟任务，保留 CLI 和平台验证边界。

<a id="windows-r8"></a>

### r8 · AutoUI 011–015

2026-12-30，Windows x64。工作树 `D:/autostack/.wt/fix-aace-hello/auto-lang`，分支 `fix-aace-hello`，基点 `3cb8df1f71`，代码 `55e4509968`。对应 auto-lang `55e4509968`、auto-ui `7de1af6f5`。共用列表句柄、受检事件参数、记录数组赋值、字符串插值和时间操作。按需生成三角函数和平方根调用。

[本机报告](D:/autostack/plan-artifacts/fix-aace-hello/series2/验证报告.md)和[产物记录](D:/autostack/plan-artifacts/fix-aace-hello/series2/matrix.json)保留原始输入、窗口场景、三路构建与补丁副本。使用 `scripts/aace_app.py` 构建，`scripts/check_aace_demos.py` 分别执行及比较。验证范围为本机脚本入口。

- T-28　011 原始 Calculator 的 65 个函数及事件经三路验证，包含 2+3×4 和 HEX A+F。示例的求值器跳过函数名，原版 sqrt(9) 得到 9。独立补丁副本验证平方根、负数、嵌套和弧度三角函数。
- T-29　012 核对自动走时、世界城市、秒表、双参数闹钟、倒计时与重启。MCP 输入附加 Tick，另验无输入的三次自动累加。系统时间不同，未要求时钟截图同哈希。仅有声明而无处理器的三个消息不执行。
- T-30　013 新增、完成、过滤、编辑和重新加载一致。VM 直接调用，原生跟踪四次请求及回调。分开检查请求参数，两个原生目标一致。
- T-31　014 确认逐时和逐日记录、刷新及布局。原始 ID 与中文名称比较导致切换城市仍取默认天气，独立补丁修正 9 处后实测上海 21° 小雨、哈尔滨 -2° 小雪。
- T-32　015 新建、中文标题与正文、标签提交、搜索和重启通过。标签会话令牌逐进程独立。初次检查发现侧栏收缩，已修复。Iced 离屏编辑器截图漏字，三路另验原窗口客户区列表及正文。
- T-33 / AC-13　15 次隔离自检、15 场窗口测试、9 次重新打开均通过。原始构建时长加总 912.44 秒，含并行编译和锁等待。主窗口每场 3.595–6.878 秒，重启每场 1.407–2.230 秒。UI 53 项通过，语言 18 项通过并追加数学调用测试后重跑 IR 13 项通过，Rust 宿主 7 项通过。另复核 r7 的 30 份原始证据，未重编 001–010。初次比较器未区分服务元数据与随机令牌，已分别检查，保留原始事件。两份示例补丁仅在隔离副本应用。未修改示例、产品或 Cranelift，未上传、合并或替换安装。

stage: work · revision: 8 · outcome: pass · next: review。复审范围包括兼容前端、单实例 Store、临时数据回退、定时器与受控组件。后续从 016 Calendar 起验证多实例、跨帧开销、远程异步请求。Linux 和普通 CLI 尚未通过本轮验证。

<a id="windows-r9"></a>

### r9 · AutoUI 016–019

2026-12-30，Windows x64。工作树 `D:/autostack/.wt/fix-aace-hello/auto-lang`，分支 `fix-aace-hello`，基点 `1bc6049249`，代码 `cc8a34b3e7`。对应 auto-lang `cc8a34b3e7`、auto-ui `e12ddde9c` 和比较器 `3832442fb`。把包内声明的 HTTP 方法、路径、整数参数和记录载荷绑定到同包函数。用独立帧执行只读查询。页面匹配、初始化和状态变更共享提交点，阻止无界重定向。

[本机验证](D:/autostack/plan-artifacts/fix-aace-hello/series3/验证报告.md)包含窗口截图、日志、时长、限制和运行文件。[三路比较](D:/autostack/plan-artifacts/fix-aace-hello/series3/matrix.json)保留原包标识及 EXE 哈希。开发时以 `scripts/aace_app.py` 构建，用 `scripts/check_aace_demos.py` 及 `scripts/test_aace_pages_window.py` 核对隔离执行、交互和重启。

- T-34　016 拆分超预算编译单元和深表达式。42 格日历标题对齐，跨月、应用、非闰年拒绝、闰日成功和主题切换均验证。实例令牌分别生成。另验键盘和过期修订。
- T-35　017 验证联系人选择、输入、表情、发送、内置回复和重新打开。已修复气泡和滚动区。原例查询只更新状态，事件流只有声明，未验证远程推送。
- T-36　018 覆盖书架、详情、章节和设置四个页面，检查路由参数、翻页、进度、增加书目、保存和恢复。未绑定的 ReadChapter 不分派。一次 AAV 重启检查在状态恢复后关窗超时，保留失败日志并以同一 EXE 和时限复测，完整场景和单独重开三次均通过，未确定超时根因。
- T-37　019 以本机 libmpv 播放受控的四秒无声样片，核对命令、连续出帧、进度和暂停保持，重启核对点赞及浏览数。修正首页分类栏、卡片排版和滚动。按进程验证样片路径再比内容，错误路径反例被拒绝。交付目录另测 AAC，同目录 DLL 加载与播放正常，首次退出超时，接连三次复测正常。未覆盖在线流媒体和无动作的按钮。
- T-38 / AC-14 / V-14　28 个原始模块。12 次隔离自检、12 场主窗口与 9 场重启均通过。构建阶段记录合计 1401.14 秒，含并发和等待，未独立计量锁时间。窗口每场 3.825–8.547 秒，重启每场 1.421–2.243 秒，含启动、断言及正常退出。语言 19 项 0.354 秒，UI 67 项 16.146 秒，Rust 宿主 7 项通过。另有开发期 12 组无窗测试，复核上一轮 011–015 的原始记录。保留调试、失败及验收目录，未改示例或 Cranelift，未上传、合并或替换安装。

stage: work · revision: 9 · outcome: pass · next: review。复审范围含前端兼容转换、本地 API、路由回滚、滚动容器及原生播放。后续从 020 开始。多实例、网络订阅、Linux 与普通 CLI 仍需独立验收。

### 2026-12-31 · 跨机交接

本次集成先以 RACE 桌面分支为基底，再重放 AACE 分支。语言仓的 19 个补丁逐项等价，源码树与原两条远端工作线的独立合并结果一致。历史报告中的提交保留用于对照。当前进度只覆盖 Windows 试点，正式计划、Linux 桌面和默认 CLI 另验。

Windows r9 在 4 个原始示例上检查了三路共 12 个程序，含 12 次单进程自检、12 场窗口操作和 9 次重开。016、018、019 主场景截图一致，017 差异限于时钟数字。018 AAV 和 019 AAC 各有一次退出超时，后续复测通过，原因未定。详细场景及限制见 [r9](#windows-r9)。

两仓工作分支分别 rebase 到各自远端主线后推送。Windows 上重新执行 19 项语言和 67 项 UI 测试。旧桌面分支另有 55 项 Python 测试通过。原始 EXE、媒体样片、运行日志及截图留在验证机。以上不计入 Linux 验收，也未改变正式发布默认值。

### 2026-12-31 · Spark Linux ARM64 试点（r10：平台适配 + 020–024 + 三路性能）

在 Spark Linux ARM64（`aarch64-unknown-linux-gnu`，独立工作树 `/home/zpm/autostack/.wt/aace-spark/{auto-lang,auto-ui}`，分支 `aace-spark-lang` / `aace-spark-ui`，仅本地验证未推送）复用冻结离线 SDK `plan-1526/sdk-v1`（`sdk_digest=d44380cd6153ec87...`）构建了本机 ARM64 `ui-frontend` 与 `aav-ui`，并消除了编译/链接/窗口驱动中的 Windows 专有假设（保留 Windows x64 支持）：

- **第一阶段（平台适配与复验）**：`build_aav_ui.py`、`aace_app_codegen.py`、`aace_app_aac.py`、`aace_app_aa2r.py` 适配 `aarch64-unknown-linux-gnu`、`aapcs64/priv-i32-bool-v1`、ELF64 `EM_AARCH64` 目标校验、`ar -M` 归档 `libapp.a` 与 Linux 宿主 `mn_typed_trap`。在 Xorg `DISPLAY=:1` + `VK_ICD_FILENAMES=/usr/share/vulkan/icd.d/lvp_icd.json`（规避无头 NVIDIA Vulkan `PresentMode::Fifo` 的 1000ms/帧 VBlank 阻塞）下复验 `001`、`002`、`AutoCalc`（10 场×3 路）、`016`–`019` 全部三路通过且零 PNG 差异；`018`/`019` 连续 3 轮×3 路共 18 场（36 次启动与 `WM_DELETE_WINDOW` 关窗）18/18 通过、0 超时。
- **第二阶段（020–024 原包推进，零修改示例与 Cranelift）**：在通用 Store/组件包层补齐浮点与 `var x float = int` 强转、`??`、`for i in a..b`、通用事务 `try/catch`、`math.{floor,cos,sin,atan2}`、`str.{split,find,slice,replace,parse_float}`、深嵌套格式化/二元表达式临时变量溢出、多 Store 解析（`AuthStore`+`ArticleStore`）、多组件库按需解析、受控 `video`/`TrackedVideo` + `auto-media-core` 本地扫描、`svgdoc:` 矢量投影与 `View::MouseArea`。`020`–`024` 全部通过 AAV、AAC Release、AA2R Release 真窗交互与三路比对（`021`/`022`/`023`/`024` 零 PNG 差异；`020` 仅暂停瞬时浮点时间文本不同，VTree 与 17 步业务状态全一致）。
- **第三阶段（三路性能与下沉分析，产物见 `/home/zpm/autostack/plan-artifacts/aace-spark/bench/`）**：
  - 连续计算（AutoCalc 6 组中位 µs）：AAC 相对 AAV 快 **90×–210×**（`root`: `234.4 ms` → `1.12 ms`），AA2R 快 **111×–389×**（`root`: `0.87 ms`），AAC 已落入 AA2R 的 `1.2×–1.3×` 区间。
  - 事件/视图/同步：`Transfer` 三路仅 `1.0–2.6 µs`；`mode` 视图生成 AAV `7.02 ms` vs AAC `48.3 µs`（145×）vs AA2R `79.4 µs`；`into_iced` 共享约 `22–83 µs`。
  - 宿主调用归因（`root` 单次 `133,857` 次宿主调用）：`status` 守卫（`ahost(51)`）占 **44.5%**（59,568 次），字符串操作占 **37.1%**（49,633 次），受检整数占 **14.7%**（19,686 次），跨单元跳转占 **3.6%**（4,824 次）。优先下沉顺序：① 内联 `status`/步数守卫，② AACE 原生 UTF-8 字符串与切片，③ 原生受检整数算术，④ 跨单元直接符号调用，⑤ Store 标量/结构体去 JSON 装箱。

### 2026-12-31 · Spark Linux ARM64 试点（r11：025–029 原包推进 + AutoCalc 热点宿主下沉）

继续在 Spark Linux ARM64 独立工作树（`aace-spark-lang@ec33f7603a` / `aace-spark-ui@f57fb1ee`，未推送远端，未修改示例或 Cranelift 后端）完成两项推进：

- **AutoCalc 热点宿主下沉（`scripts/aace_app_ir.py`）**：
  1. 原生 32 位受检乘法（`|a|, |b| < 46340` 快速路径 + 四象限精确除界溢出检查），彻底消除 `ahost(62)` 宿主调用；
  2. 纯非循环叶函数省去入口 `ahost(51)` 检查；
  3. `while` 循环将 `ahost(51)` 守卫由每次迭代下沉为每 16 次迭代批量检查（宿主侧每条有副作用操作仍维持即时 `if self.failed` 保护）。
  - **功能与负例复验**：语言侧 7 套 AACE 单元/IR 测试 35/35 通过；重建 `AutoCalc` AAV/AAC/AA2R 并在 X11 实窗复验 `basic`/`scientific`/`programmer`/`precedence`/`precision`/`word64`/`limits`/`recovery` 共 24 场（3 路×8 场）全部通过。
  - **同核交错微基准（`taskset -c 0`，产物 `/home/zpm/autostack/plan-artifacts/aace-spark/bench/ab_host_pushdown.json`）**：
    - `root` 宿主总调用由 `133,857` 降至 `62,465`（**-53.3%**），其中 `integer_check`（`ahost(62)`）`19,686 → 0`（**-100%**），`status`（`ahost(51)`）`59,568 → 7,812`（**-86.9%**）；
    - `root` 中位耗时：AAC `2390.80 → 1992.08 µs`（**1.20× / -16.7%**），AA2R `1745.26 → 1307.85 µs`（**1.33× / -25.1%**），AAV `444.98 → 432.67 ms`（**1.03×**）；
    - `word` 中位耗时：AAC `94.71 → 84.77 µs`（**1.12×**），AA2R `63.47 → 50.98 µs`（**1.24×**）；其余 4 组算术（`add`/`decimal`/`precedence`/`fraction`）AAC 提速 **1.12×–1.14×**、AA2R 提速 **1.11×–1.16×**、AAV 提速 **1.04×–1.08×**。
    - 下一最大宿主热点已清晰收敛为字符串切片与拼接（`string_slice` 33,594 次 + `string_length` 8,344 次 + `string_concat` 4,805 次，合计占剩余调用的 74.8%）。
- **桌面示例 025–029 三路实窗推进**：配合 `auto-ui` 侧完成 `025-sys-monitor`、`026-database`、`027-file-manager`、`028-launcher`、`029-photo-gallery` 五个复杂多包原源码应用的三路（AAV/AAC/AA2R）真窗实测与持久化验证，详见 UI 仓 `docs/plans/local-aace-hello.md`。

### 2026-12-31 · Spark Linux ARM64 试点（r12：030–041 余下交互原例全部收官）

配合 `auto-ui`（`aace-spark-ui@37553000`，仅本地提交未推送，零修改示例与 Cranelift 后端）完成 `examples/ui/` 下剩余全部 5 个交互桌面应用（`038-minesweeper`、`031-paint`、`030-video-player`、`031-image-viewer`、`041-auto-edit`）的 AAV/AAC/AA2R 三路真窗实测与一致性验证（含 `031-paint` 与 `041-auto-edit` 重开持久化，以及 `030` 真实 `libmpv.so.2` 离线视频播放与 `041` 完整 `DockLayout` + `TreeView` + `View::CodeEditor` + `actions`/`toolbar`）。至此 `examples/ui/` 全套交互示例（`001–041`，除依赖外部慢速 HTTP 服务 `127.0.0.1:7072/slow` 的 65s 探针 `032-handler-async-probe` 外）已全部在 Spark Linux ARM64 通过三路真窗实测。

### 2026-12-31 · Spark Linux ARM64 试点（r13：正式产品应用 `auto-edit 0.5.2` 与 `auto-calendar 0.5.2` 三路实窗）

在语言侧补齐只读视图查询缓存（`scripts/aace_store_dispatch.py` 中 `query_cache`，按 `(symbol, args)` 记忆化并在每次提交状态变更时清空，保持只读纯度不变），配合 `auto-ui` 完成两款正式产品仓原生原源码（零修改产品代码与 Cranelift 后端，仅本地验证未推送）的三路（AAV / AAC Release / AA2R Release）真窗交互与持久化验证：

- **AutoEdit 0.5.2**（`auto-edit@5cb23df`，`specs/auto-edit`，16 模块 / 535 字段 / 626 单元 / 456 KB `editor_store.at`）：三路 `--self-check` 均 `100 view nodes`；体积 AAV `48.06` / AAC `45.06` / AA2R `43.75 MiB`；X11 真窗全流程含目录树读盘、双标签切换、Console 切换及真实磁盘 `auto-edit-session.json` 写入与重开恢复（AAV `909 ms` / AAC `871 ms` / AA2R `908 ms`，3 张非路径图逐像素一致、4 份渲染树与会话 JSON 路径归一后全一致）。
- **AutoCalendar 0.5.2**（`auto-calendar@2baf180`，11 模块 / 100 字段 / 545 单元，含 1900–2100 离线农历/节气/黄历运算核、`ScheduleTasksPanel` 与本地 JSON 仓库）：三路 `--self-check` 均 `600 view nodes`，接入 `query_cache` 后自检耗时分别降至 AAV `1930 ms` / AAC `401 ms` / AA2R `382 ms`（体积 `46.00` / `44.06` / `42.69 MiB`）；X11 真窗覆盖月/周/日/日程切换、跨月与 Today、新建日程落盘与重开恢复（AAV `13775 ms` / AAC `3197 ms` / AA2R `2710 ms`，**AAC 相对 AAV 提速 `4.3×`、AA2R 提速 `5.1×`，3 张截图与 3 份渲染树三路完全一致**）。

### 2027-01-01 · Spark Linux ARM64 试点（r14：AACE 字符串热路径下沉 + 1 跳叶函数共置 + 同核 A/B 基准）

在不修改应用源码与 Cranelift 后端的前提下（`aace-spark-lang@596b6cd25e`，仅本地提交未推送），针对 r11 归因的首要剩余热点（`string_slice` / `string_length` / `string_concat` / `cross_module`）实施通用编译器与宿主下沉：

- **通用下沉项（`scripts/{aace_app_ir.py,aace_app_codegen.py,aace_app_host.rs,aace_perf_host.py}`）**：
  1. `STRINGS_META` + `Arena::string_meta` + 零重扫 `put_s_meta`：将 ASCII 标志与 Unicode 字符长度元数据缓存到池表与 Arena，使 `op 7`（`.len()`）和 `op 6`（`.slice()`）完全消除 `O(N)` `is_ascii()` 扫描并直出单字节 `ASCII_KEYS`；
  2. `s.slice(i, i + 1)` 与常量单字符切片融合为 `op 83`（消除 `i + 1` 受检加调用与范围分支）；
  3. 三元串接 `a + b + c` 融合为 `op 84`（单次容量预分配与单次宿主调用）；
  4. 未重赋值 `str` 参数在循环内或 `≥2` 次调用 `.len()` 时自动提至函数入口缓存；
  5. `partition()` 支持 1 跳小叶函数共置（预算 `limit // 8`），将高频跨单元工具（如 `m_parse_int` + `m_digit_i`）收归同单元直接调用。
- **功能回归与验证**：`auto-lang` 6 套独立 AACE 测试全通过（含 `test_aace_app_ir.py` 14/14 新增字符串下沉单测）；通过正式 CLI `auto-ui-tool aace-desktop build` 重建 `AutoCalc` 三路并在 X11 实窗复验全部 24 场（3 路×8 场）100% 通过。
- **同核交替 A/B 微基准（`taskset -c 0`，3 轮交替，产物 `/home/zpm/autostack/plan-artifacts/aace-spark/bench/ab_string_pushdown.json`）**：
  - **AAV**：6 组全部显著提速 **13.7%–19.4%**（`root` `462.27 → 378.31 ms` `-18.2%`，`precedence` `-19.4%`，`add` `-18.9%`，`fraction` `-18.8%`，`decimal` `-18.4%`，`word` `-13.7%`）；
  - **AAC**：6 组全部提速 **5.3%–15.5%**（`fraction` `-15.5%`，`precedence` `-14.3%`，`decimal` `-13.8%`，`word` `-13.6%`，`add` `-9.7%`，`root` `1986.10 → 1880.53 µs` `-5.3%`）；
  - **AA2R**：5 组提速 **1.1%–9.0%**（`fraction` `-9.0%`，`precedence` `-6.0%`，`decimal` `-5.4%`，`word` `-4.6%`，`add` `-1.1%`）；`root` 如实记为 `1311.90 → 1364.55 µs`（`-4.0%`，并行 `string_meta` 向量写入与更大 `apply()` 分派表在 11k 次小串分配下略增 LLVM 内联开销）；
  - **宿主调用与分配**：`root` 宿主总调用 `62,465 → 57,478`（`-8.0%`，相对 r10 基线 `133,857` 累计下降 **-57.1%**），其中 `cross_module` `4,874 → 44`（**-99.1%**）；字符串分配在 `add`/`precedence`/`decimal`/`word` 下降 **27.0%–30.4%**。

### 2027-01-01 · Spark Linux ARM64 试点（r15：三项高风险产品桌面能力三路闭环）

配合 `auto-ui` 工作树（`aace-spark-ui@e01dda00`，零改动产品仓、示例仓、语言仓 Cranelift 后端，仅本地提交未推送），基于 `aace-spark-lang@596b6cd25e` 工具链完成三项高风险桌面能力在 AAV / AAC Release / AA2R Release 三路的端到端验证：

- **`auto-jade 0.6.2` 崩溃恢复**：三路通过 35 组路径谓词与独立进程 exit-86 检查点崩溃恢复（原文件逐字节未改、零 `.auto-jade/` 泄漏、新进程恢复独立脏副本）。
- **`auto-calendar 0.5.2` 只读异步 HTTP 挂起**：每根独立 FIFO 工作线程直接调用各路编译产物（AAV 走 `vm::run_abc`，AAC/AA2R 走原生编译函数，零回退 AAV），三路通过完整异步合同探针与 X11 真实 Iced `--iced-probe` 自动 8 ms 订阅投递及空闲停表。
- **`auto-os` 桌面壳五面**：零修改 `auto-os/shell/{shell,desktop,dashboard,notification_center,switcher}.at`，三路 15/15 独立构建与命令总线全通，`shell` 与 `desktop` 实时 X11 渲染启动 `243–270 ms`、实时点击生效且三路 AURA 树与 PNG 截图逐字节 100% 一致。

### 2027-01-01 · Spark Linux ARM64 试点（r16：多面 AAC 命名空间隔离与同进程 `aace-shell-pack` + Rust CLI 驱动收敛）

为支撑 `auto-os` 五面桌面壳在单个宿主进程内静态共链（不修改 Cranelift 后端、不推送远端）：

- **语言侧符号命名空间隔离（`scripts/{aace_app_aac.py,aace_app_codegen.py}`）**：`emit_aac` 与 `compile_app` 新增向后兼容可选参数 `namespace`（默认 `"ui"`）与 `emit_trap`（默认 `True`），使同进程内链接多个 AAC 静态库时每个面拥有互不碰撞的 `ac8.<hash>.*` 符号前缀，并由库根统一提供单一 `mn_typed_trap`。
- **跨仓联合验证**：配合 `auto-ui` 的 `aace_shell_pack.py` 与收敛后的 Rust CLI `auto-ui-tool aace-desktop`（Rust 直接接管 `cargo build`/`cargo test`/SHA-256 溯源、`--async-read` 与 `shell-pack --verify`），完成 `auto-os/shell` 五面同进程 `ShellFaces` 在 AAV / AAC Release / AA2R Release 三路 4/4 契约测试通过（双面装载 AAV `1.64 ms` / AAC `0.51 ms` / AA2R `0.62 ms`），以及 `002-counter` 三路、`auto-calendar --async-read`（AAC Release）和零回退负例全通。

### 2027-01-01 · Spark Linux ARM64 试点（r17：`partition()` 1-hop 叶子去重修复 + 宿主紧凑构建与视图热路径联合复验）

在 Spark Linux ARM64 独立工作树（仅本地提交未推送，零改动 Cranelift 与应用源码）完成语言侧去重修复并配合 UI 仓完成 r17 体积与视图优化闭环：

- **`partition()` 1-hop 叶子重复内联修复（`scripts/aace_app_ir.py`）**：当同一编译单元同时直接调用某 1-hop 辅助函数及其 0-dep 叶子函数时，`partition()` 外层循环未在每步重查 `i in inlined`，导致该叶子在同一单元内被发射两次并触发 `bind.duplicate`（在 `auto-jade@3430bde` 156 单元构建中暴露）。补齐循环内 `inlined` 去重守卫并在 `scripts/test_aace_app_ir.py` 新增 `test_partition_deduplicates_shared_1hop_leaf` 回归测试，三路（AAV / AAC / AA2R）均顺利编过 `auto-jade@3430bde` 全 156 单元。
- **跨仓联合复验**：配合 `auto-ui` 完成 opt-in `--profile compact`（7 组 A/B 体积收缩 **37.3%–39.0%**，7/7 真 X11 AURA/PNG 逐字节一致）及 Store `view()` 线程局部样式缓存 + 借用/静态样式折叠（单核三轮交错 A/B：`auto-calendar` **3.33×–3.44×**、`auto-jade` **2.12×–2.15×**、`auto-os/shell` **2.28×–2.33×**，8/8 默认/暗色/窄屏三态摘要一致）。

### 2027-01-01 · Spark Linux ARM64 试点（r18：`auto-media-core` 精简解码集 + `ui-slim` 体积减半 + `ui-desktop` 合成器三路实机验证）

配合 `auto-ui` 完成重型宿主依赖裁剪与真实 `auto-os` 合成器挂载收尾（仅本地提交未推送，零修改 Cranelift 与应用源码）：

- **`auto-media-core` 精简图像解码集（`crates/auto-media-core/Cargo.toml`）**：将可选 `image` 依赖由默认全量改为 `default-features = false, features = ["png", "jpeg", "gif", "webp", "bmp", "ico"]`，彻底消除经 `auto-media-core` 传递引入的 `rav1e`/`ravif`/`exr`/`tiff`；`cargo test --offline -p auto-media-core --features image-codec --lib` 全绿通过。
- **跨仓联合验收**：配合 `auto-ui` `ui-slim` + `--profile compact`，独立桌面包体积较标准 Release 收缩 **51.3%–53.6%**（`002-counter` `40.37 → 18.75 MiB`，`AutoCalc` `41.31 → 19.43 MiB`，`auto-calendar` `44.56 → 21.69 MiB`，`aace-shell-client` `21.42 → 12.98 MiB`），无 Vulkan 纯 `tiny-skia` 真 X11 首帧降至 `101–118 ms`；三路 `aace-shell-client`（AAV/AAC/AA2R）经 `AUTO_UI_TOOL_BIN` 在真实 `ui-desktop` 合成器 4K 桌面全数挂载渲染通过。

### 2027-01-02 · Spark Linux ARM64 试点（r19：跨单元操作码 `op >= 1000` 隔离 + AutoOS 31/32 注册应用全量三路收官）

配合 `auto-ui` 工作树（`aace-spark-ui@570fc638`，零修改应用源码与 Cranelift，仅本地提交未推送），在语言侧补齐通用宿主与本地服务能力（`aace-spark-lang@96bdea69ad`）：

- **跨单元分派操作码迁移至 `op >= 1000`（`scripts/{aace_app_ir.py,aace_app_codegen.py}`）**：将跨单元函数桩 `ahost(100 + index, ...)` 与分派表 `op < 100` / `op - 100` 统一迁移至 `1000 + index` / `op < 1000` / `op - 1000`，彻底消除与扩展宿主操作码 `100..=103`（`clipboard`/`rand`/`local_data_dir`/`sqlite`/`term`/`zip`）的碰撞（此前导致 `013-todo` 等应用调用 `op 101` 时误派发至 `au1` 引发栈溢出）。
- **本地 REST 服务绑定扩展（`scripts/aace_store_service.py`）**：支持 `Http.get`、`Http.post_json`、裸记录对象与动态 JSON 载荷以及标量字符串（`str`/`Str`）动态路径/查询参数，同步保留字面量体与非标量参数拒收契约（`test_aace_app_ir.py` 与 `test_aace_store_service.py` 21/21 全通）。
- **跨仓全量验收**：配合 `auto-ui` 5 波次实机验证，完成 `auto-os/apps.manifest` 全部已检出 **31/31 款注册应用**（新验 28 款 × 3 路 = **84/84 PASS** + 前序 4 款产品应用与 5 面桌面壳 + `op >= 1000` 抽检 9/9 PASS）在 AAV / AAC Release / AA2R Release 的真实 X11 渲染与交互闭环；仅 Spark 未检出的 `auto-musk`（`1/32`）如实记为未覆盖。

## 10. 待澄清事项
正式取号、跨平台及纳入默认入口后置。Hello 的 AV 结果不用于认定 Calc、通用 UI 或 Release 性能已通过。
