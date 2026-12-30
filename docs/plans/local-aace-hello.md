---
plan_id: LOCAL-LANG-AACE-HELLO
status: execution_done
feature_name: aace-hello
author: [Codex]
created_at: 2026-12-30
updated_at: 2026-12-30
plan_revision: 2
current_step: 6
total_steps: 6
depends_on: []
supersedes_spec_components: []
new_spec_components: []
touched_goals: []
---
# auto-lang · 生成式前端与 AAV 执行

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
`scripts/build_aav_ui.py` 调用 `--aav-ui-hir` 制备带受锁定 AGE 前端的 VM。`aav/driver/aav_ui_main.at` 提供一次性求值和 `--live` 会话。`aav/host/ui_session.at` 在内存词法缓冲区按等长引号处理反引号，保留原始 UTF-8 源跨度并解释简单字段插值。每次事件先复制一份模型，整组赋值和文本求值通过后再提交。`ui_eval.at` 构造内存指令交给 `exec_module` 做整数运算与逻辑非。该子集不具备通用类型检查、完整 ABC 降低、包依赖解析或动态视图结构。

### 规范增量
本次仅更新显式实验入口，保留默认 SDK 和发行规范。

## 6. 测试设计
- V-01 用原始文件逐个直跑，另以普通字符串程序做阳性对照，定位最早诊断。
- V-02 用两个最小示例和完整 001 原文验生成树、执行值、身份、可见标题、首图及关闭。中文函数和替换文本区分硬编码输出。
- V-03 语法错误、类型错误、缺件、未知控件或事件不得显示旧结果。确认原文摘要未变。每项独立测时。
- V-04 原文件直入会话，检查输出无临时 `.at`，测试文字函数、中文、插值和异常输入。
- V-05 检查 Windows 窗口 PID、事件序列、模型、标题像素变化及重复状态，另测乱序、失败回滚和 1,000 次无窗递增。
- V-06 用相同文件及独立缓存执行 `--ace-impl=auto` 的 build、emit-rust 与普通 run。补测主题依赖和整数阳性对照。

## 7. 验收标准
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

## 10. 待澄清事项
正式取号、跨平台及纳入默认入口后置。Hello 的 AV 结果不用于认定 Calc、通用 UI 或 Release 性能已通过。
