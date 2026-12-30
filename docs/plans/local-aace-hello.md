---
plan_id: LOCAL-LANG-AACE-HELLO
status: execution_done
feature_name: aace-hello
author: [Codex]
created_at: 2026-12-30
updated_at: 2026-12-30
plan_revision: 1
current_step: 3
total_steps: 3
depends_on: []
supersedes_spec_components: []
new_spec_components: []
touched_goals: []
---
# auto-lang · 生成式前端与 AAV 执行

## 0. 变更摘要
按用户更正，把首个样本从 Calc 前移到 Hello，先验证 AV。仅 Windows x64 本地试点，不上传、不并入主线、不动 Cranelift。Spark 统一取号前使用本地标识。

## 1. 目标
区分普通 run、UI 声明投影与真实 AAV 执行，保留 AAC 诊断、ABC 及运行收据。

## 2. 架构方案
语言仓提供基于 M7 生成式语法程序的原文 AST、显式 SDK 调用和执行核对。UI 仓从语法树提取受限视图并生成临时 Auto 入口。AAC 编译，AAV 执行返回视图数据，Rust 窗口只消费数据。保留直接运行原文件的结果，适配入口单独说明。

## 3. 技术栈
Windows x64，M7 profile-age-package，M8 Windows SDK，Python 3，Auto，AutoUI/Iced。工作树分支 fix-aace-hello。证据放在 D:/autostack/plan-artifacts/fix-aace-hello。

## 4. 需求分析与背景调查
[Design 78](../design/78-v06-aace-and-product-architecture.md#desktop-parity)与[双轨路线](../design/strategy/v06-m9-m13-delivery-roadmap.md#desktop-parity)。基线 66b953f4c6。原 m8-aace-cli 的 run 入口需要普通程序入口。aac/hir/core_hir.at 的事件程序入口不负责返回视图。 两仓为同组专树。M8.5 SDK 和 M7 前端离线只读复用。

## 5. 详细设计
新增 scripts/aace_ui.py，校验语法程序清单、诊断、字节范围与树结构。只在唯一输出目录中制备临时工程，核实现、工具、对象摘要、执行步数与分配余额。

### 规范增量
本次为显式实验入口，不改变产品默认、发行规范或已签收的 SDK。更新相应路线的前置样本及证据边界。

## 6. 测试设计
- V-01 用原始文件逐个直跑，另以普通字符串程序做阳性对照，定位最早诊断。
- V-02 用两个最小示例和完整 001 原文验生成树、执行值、身份、可见标题、首图及关闭。中文函数和替换文本区分硬编码输出。
- V-03 语法错误、类型错误、缺件、未知控件或事件不得显示旧结果。确认原文摘要未变。每项独立测时。

## 7. 验收标准
- AC-01 完成 V-01 并保留原始失败，区分 UI 入口与普通 run。
- AC-02 V-02 取得真实 AAV 执行结果，旧实现调用数为零，无网页或 RACE 计算。
- AC-03 V-03 按层拒绝，给出可复建步骤、未验项和下一阶段。

## 8. 执行步骤
- [x] T-01 本仓 work 核对 SDK、样例和原始入口，对应 AC-01。
- [x] T-02 本仓 work 在 T-01 后实现 §5，双仓联跑 V-02，对应 AC-02。
- [x] T-03 本仓 work 在 T-02 后做 V-03 和文档交接，对应 AC-03。复审与合入另行安排。

## 9. 复审记录
stage: new · LOCAL-LANG-AACE-HELLO r1 · outcome: pass · next: work。用户已授权本地验证。

### 2026-12-30 · 本地验证

实现与证据分别见 auto-lang `6800dee85a`、auto-ui `1a22eec26` 和事件用例 `5103775b8`。两仓使用分支 `fix-aace-hello`，配套 auto-parser `ec94e23`、auto-web `f5ea253`、auto-down `ec81459`。均为本地提交或只读依赖。

- V-01 直接给 Windows M8 CLI 的 `--ace-impl=auto run --project <仅含一份原文的目录> --entry app.at` 输入普通字符串函数通过。静态节点报 `hir.unsupported`，带函数的节点报 `mir.base-profile`。001 缺模块，给 AAC 显式列入官方 themes.at 后在该模块的 `pub theme` 处报语法错误。未把普通运行命令记为通过。
- V-02 从 M7 `profile-age-package.bin` 取生成式语法树。适配器用原文的函数、表达式和样式生成单独的 Auto 入口。Windows SDK `0.6.0-m8.1` 的 AAC 产生 ABC，AAV 求值。字面量、中文函数、带主题窗口的 AAV 步数分别为 50、52、58，旧实现调用及 AAV 结束时存活分配均为 0。实际抓取客户端窗口核字形，关闭后核显示收据。另将五份 ABC 直接交 AAV，结果一致。
- V-03 生成式语法报告的 `program` 外层范围可能截在中文注释中，使用完整原文作为根的范围，子项仍逐一核字节边界。失效报告、错误输入、类型不符、未支持的事件、重复文本与缺 SDK 均有拒绝检查。修改独立副本的条件和主题后核新输出，未改作者文件。
- 补充检查对 `app-a2r.at` 原文独立发起 `events` 编译与 `aav age-dispatch`。三次 Inc 后两实例计数 2、1，三个非法请求均拒绝。未连接窗口点击。
- 原生两路仍有缺口。整数最小程序能构建 PE 和输出 Rust 工程。返回字符串时 AAC 原生构建遭 `bridge.capability` 拒绝。AA2R 前的 CLI 不能读取未带引号的 `result: str` 或表达式的 `type: str`。这些问题留作下一阶段，未改后端。AV 的通过范围限上面列出的显式适配。

[本机报告与复现命令](D:/autostack/plan-artifacts/fix-aace-hello/验证报告.md) · [三份窗口及两份对照](D:/autostack/plan-artifacts/fix-aace-hello/verified/) · [直接重放](D:/autostack/plan-artifacts/fix-aace-hello/replay.json)

stage: work · outcome: pass · next: review。仅本地试点验收，未做独立复审、合入或发布。

本仓命令为 `python -B scripts/test_aace_ui.py -v`。两项测试通过。共享入口见 [aace_ui.py](../../scripts/aace_ui.py)。

## 10. 待澄清事项
正式取号、跨平台及纳入默认入口后置。Hello 的 AV 结果不用于认定 Calc、通用 UI 或 Release 性能已通过。
