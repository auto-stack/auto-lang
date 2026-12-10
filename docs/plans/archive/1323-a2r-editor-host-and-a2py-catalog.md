---
plan_id: PLAN-1323
status: archived
plan_revision: 1
feature_name: a2r-editor-host-and-a2py-catalog
author: []
created_at: 2026-12-10
updated_at: 2026-12-10
supersedes_spec_components: [docs/specs/ace-migration/m2-autoui.md, docs/specs/stdlib/design/ace-six-backend-matrix.md]
new_spec_components: []
touched_goals: ["GOAL-003: 受检桌面 Rust 模块可调用共享编辑器宿主", "GOAL-005: A2PY 平台端口目录随当前运行时复验"]
affects: [ace-a2x, auto-ui-runtime]
current_step: 3
total_steps: 3
---

# [PLAN-1323] A2R 桌面宿主调用和 A2PY 平台目录校验

## 0. 变更摘要

修复 auto-edit 在 ACE/A2R 启动时遇到的编辑器宿主调用缺口，并检查 A2PY 平台目录回归。

## 1. 目标

受检 A2R 桌面模块能够调用共享编辑器宿主，实测 auto-edit 的 merged 启动。A2PY 平台测试核对每个已有 port 与明确的 foreign view 边界。

## 2. 架构方案

按 `WidgetHostOp` 校验类型和 capability，生成 Rust 模块的类型化调用，经版本化 C ABI 接入 AV 已有的 `widget_host::dispatch` 和 AutoUI provider。

## 3. 技术栈

Rust、ACE/A2X、Windows、Python 目标运行时。基线 auto-lang `f81dae3668`、auto-ui `d50a3ac3`、auto-edit `b46d850`。

## 4. 需求分析与背景调查

用户授权检查并解决上轮失败。auto-edit Design 005 §4.2 与 PLAN-1322 启动证据定位到 `auto.widget.editor.set-text.v1`。主分支已有 HTTP 和列表的独立更新。A2PY 的 172 项断言早于八个 `platform.view` 原语，这些原语在 AV 中依赖外部会话 view table。

## 5. 详细设计

保留普通 compute 的原有准入。受检事件模块按目录生成文本、整数、布尔与浮点参数，宿主以同一目录验证入口，结果留在各自分配器。由现有 provider 执行编辑器操作。

### 规范增量

- SD-01 对应 `crates/a2x-core/src/semantic_view.rs`、`crates/a2x-rust/src/module.rs`、AutoUI 的 `ace_a2r_guest.rs`。事件模块通过 AV 共享 provider 调用受检编辑器宿主。验证见 AC-01。[规范](../../specs/ace-migration/m2-autoui.md#2026-12-10-plan-1323--受检-a2r-桌面编辑器宿主)
- SD-02 对应 `crates/a2x-python/src/rt_sys_ext.rs`。覆盖断言保持真实 port 映射和参数检查，向外部 view table 能力保留具名拒绝。验证见 AC-02。[六后端矩阵](../../specs/stdlib/design/ace-six-backend-matrix.md)

## 6. 测试设计

分别验证生成 Rust 的实际宿主读取与写入、当前 A2PY 单元和固定组、真实 auto-edit 启动。证据目录为 `D:/autostack/plan-artifacts/plan-1323`。

## 7. 验收标准

- AC-01（work，已通过）A2R 桌面进程真正执行编辑器写入和读回，观测 Rust handler 计数及 Unicode 文本。
- AC-02（work，已通过）A2PY 平台测试覆盖所有已支持的 port 及八个具名拒绝，保留纯运行时断言。
- AC-03（work，已通过）实测 auto-edit merged，成功时确认窗口并保留，失败时定位实际错误。

### 实测记录

- A2R 桌面探针实际执行 `console.clear`、`editor.set-text` 和 `editor.text`。`widget-probe-merged-final/evidence.json` 记录 `engine=a2r`、一次 guest dispatch、22 帧、读回 `中文🦉`，无派发错误。编译器端 `editor_intrinsics_emit_typed_widget_host_imports` 通过。
- auto-edit 首次越过 widget 宿主准入后，文本绑定 `var ttitle str = title` 又导致 A2R 将后续仍需读取的 `title` 误记为已移动。修复并保留了显式移动语义。事件模块测试 6 通过、2 忽略。Windows merged 探针 `title-probe-fixed/evidence.json` 记录一次 Rust 派发和回退值 `waiting title`，无派发错误。
- `cargo test -p ace-a2x-python --lib -j 6 --offline` 5 通过。固定组 `fixed-tests.py ace-a2x` 在同一代码修订上运行 671 项，663 通过、8 失败、另有 15 跳过。A2PY 目录检查通过。七个 PLAN-981 的包用例在标量 `lower_program` 路径拒绝生成的 `hidden_widget_view` 中的 `ListNew`。另有 source-face guard 命中基线已存在的 `web_lib.rs` 中的 `a2r_std`。见 `test-fixed-a2x-final.log` 及 `fixed-ace-a2x-title/0/run.stdout`。
- 真实 auto-edit 全包编译排除了标题绑定误报，随后在 `st_fprobe_begin` 处拒绝 `i64` seed。Windows 进程线程采样显示该轮冷启动的大部分采样落在 Rust 降阶的局部量和临时量可变性判断，重复扫描同一份 verifier 清理表。现在每个函数建立一次索引，保持清理顺序。隐藏记录清理用例通过。
- 支持 `i64` seed 与 AutoUI 状态读回。真实 rustc 产出的 DLL 通过签名 `(i32, i64, i32, i32, i64)` 同时播种文本、布尔和 `-5000000000`，按导出元数据读回完整有符号整数。桌面探针 `i64-probe-merged-v2/evidence.json` 同样确认一次 Rust 派发读回 `stamp=17`，无错误。事件模块测试含手动构建腿 8 项全部通过，Rust 库 12 项全部通过。
- `auto-edit-merged-v3` 生成 396,928,449 字节 Rust 源码，真实 `rustc` 的私有内存增至 22,182,694,912 字节。为释放本机内存，终止了本次试验的 rustc 子进程。已输出的诊断包含 17 个 Dyn 文本格式化类型错配、一个动态解包列表临时量缺少可变绑定，以及未使用的借用文本 variant 的两个生命周期诊断。详见 `auto-edit-merged-v3/stderr.txt` 与 `rustc-interrupted.json`。
- 尝试按 handler 字段缩减模型复制时，真实应用暴露了 store 调用扩展阶段的隐式全量提交和读回，已撤回该方案。最终保留原有事务逻辑，在 A2R 事件模块中避免发射没有受检调用的视图场景查询函数，并修复上述三个 Rust 降阶问题。带 Rust 编译的事件模块测试 8 项全部通过，包含真实应用所用的对象属性动态文本拼接。
- 使用 auto-lang `d054df298a` 与 AutoUI `37b6c206` 构建 Windows `auto-ui-tool`，以 `AUTO_UI_ENGINE=a2r`、`AUTO_UI_BACK_TOPOLOGY=merged` 启动真实 auto-edit `b46d850`。冷启动在不到 6 分 30 秒内绘制界面。Rust 产物 69,803,530 字节，比上次少约 82%。模块 DLL 编译并加载成功，stdout 记录 `topology: merged (in-process backend, zero TCP)`。
- 实查 Windows 原生窗口、MCP 渲染快照和屏幕像素。文件树、标签页、中文编辑正文与右侧工具栏正常显示。“文件”下拉有不透明底色、菜单项标签和右对齐快捷键。关闭下拉，保留窗口。截图位于 `auto-edit-merged-v5/auto-edit-ace-a2r-merged.png`（SHA-256 `CB6B13D7CE7C3A3BFBE8C309E3E50E92FF9ACAEB6D6231BB199AE3E9F1FB25F6`）及 `auto-edit-merged-v5/auto-edit-file-menu.png`（SHA-256 `8F34B93FFA912986D3474B971E65B525470593B9A435C04EF0358927CED62C7E`）。
- auto-lang 实现提交为 `4c3f28dcb9`、`065a1df912`、`5e00854dc9`、`8a8bb248a1`、`8080a1cfa6`、`d054df298a`。auto-ui 提交为 `f30c1d37`、`37b6c206`。目标构建目录和验证产物均在登记过的计划材料目录内。

## 8. 执行步骤

- [x] T-01 接入编译器与现有 widget 宿主，验证 AC-01。
- [x] T-02 校对 A2PY 目录并运行覆盖测试，验证 AC-02。修复后的完整 `ace-a2x` 固定组通过。
- [x] T-03 基于同组 AutoUI 构建并实测 auto-edit，验证 AC-03。

工作树组为 `C:/Users/zhaop/.codex/worktrees/lang-1323`。

## 9. 复审记录

new 阶段完成，版本 1。由本会话执行 work。
2026-12-10 · stage: review · review_scope: final · outcome: needs_fix。冻结 auto-lang `efe782b213`、AutoUI `37b6c206`。保留 AC-01/02/03 的原分项证据。完整 ace-a2x 仍有 8 项失败，另发现本计划改动的一个每日用例在体内调用 rustc。下一步按 F-1323-01 至 F-1323-03 修复并复审。当前保留分支与工作树。[正式评审](../../reviews/1323-a2r-editor-host-and-a2py-catalog-review.md)

### 2026-12-10 评审修复与语言门禁

`stage: work` · F-1323-01/02/03 修复提交 `12c8c20463`，语言验证冻结在 `3f9f670243`，准备指纹 `490cb487455528df8e1169382cb3f766b1fe446f6a9cf2f1eaaf232dfc196062`。标量入口略过没有受检调用或回调引用的包内生成视图，保留初始化链。Web 源码守卫区分生成字面量与编译器的真实 Rust 标识符引用，对其他禁止项保留原检查。动态值用例在日常组验证生成代码，在显式构建腿交给真 rustc。

| 验证 | 执行结果 | 准备 | 发现 | 执行 | 清理 | 总墙钟 |
| --- | --- | --- | --- | --- | --- | --- |
| `ace-a2x-worker::conformance` 与 `ace-a2x-rust::plan1074_event_module` 定向 | 10 通过，277 未选，覆盖原 8 项及 manifest 守卫和动态值发射 | Debug 编译 106 秒 | 未单列 | 1.606 秒 | 未单列 | 115.614 秒 |
| `fixed-tests.py ace-a2x --prepare-only --debug-tools` 后 `--run-prepared` | 671 通过，16 按条件跳过 | 165.725 秒 | 未单列 | 82.509 秒 | 未单列 | 执行命令 126.663 秒 |
| `plan1074_event_module` 显式构建腿 | 动态属性编译 0.381 秒、str/bool/i64 DLL 编译加载 0.455 秒，2 通过、7 未选 | Debug 编译 31.800 秒 | 未单列 | 0.456 秒 | 含用例内清理 | 39.656 秒 |

定向资源等待 250.120 秒，固定组资源等待 57.650 秒。固定组其余本计划用例分别为 A2PY 端口目录 0.030 秒、编辑器宿主发射 0.258 秒、标题绑定 0.131 秒、动态值发射 0.239 秒。原始记录在 `D:/autostack/plan-artifacts/plan-1323/repair`。本次联合基面的 AutoUI 消费复验和实窗复验仍在进行。

PLAN-1322 落主后以 `4011765282` 为新实施基面。复用其 A2PY 目录提交 `e99704c9a9` 和标量包及 Web 边界修复 `cf00499c33`。保留主线嵌套动态列表恢复及 PLAN-1323 临时列表的可变借用。旧候选的 AutoUI 8 项及 Unicode 探针通过，旧候选的真窗试跑在窗口打开前停止，以便重新验证新联合基面。

### 最终联合候选验证

`stage: work` · `outcome: pass`。基于主线 PLAN-1322、PLAN-1326 和 AutoUI PLAN-179 冻结验证。AutoLang `7947a766bf` 保留本计划的编辑器宿主、宽整数播种、受检动态列表可变借用，并保留 PLAN-1326 的动态显示准入和静态负控。AutoUI `4a6de667` 承接 guest 接线。Windows 完整固定组 672 通过、0 失败、13 条件排除。两项显式 Rust 编译与 AutoUI 8 项集成测试通过。实机探针读回 `中文🦉`。同组 AutoEdit 使用进程内 ACE/AV 后端，约 295.324 秒完成窗口与菜单测量，编辑器及工具栏正常。重基前准备曾在格式修整前停止一次，另一次固定组在 PLAN-1326 入主后停止，均使用当前联合候选的完整新证据。

`stage: review` · `review_scope: final` · `outcome: pass` · r1。正式复审接受 AutoLang `7947a766bf` 和 AutoUI `4a6de667` 的联合证据和规范增量，F-1323-01、02、03 均关闭。下一步按冻结候选合入、归档并清理。[最终复审](../../reviews/1323-a2r-editor-host-and-a2py-catalog-review.md#最终复审--2026-12-10)

## 10. 待澄清事项

Windows ACE/A2R merged 启动与本计划回归验收通过。安装态与应用业务归 PLAN-1324。

### 合入与归档

两仓已通过本地快进合入，AutoLang 实施 0c08a624cc，AutoUI 实施 4a6de667。最终原生窗口证据约 295.324 秒。当前规范增量落地，用户的原有工作区改动独立保留。详细检查和状态见 [交付报告](../reports/1323-delivery.md)。

### 清理回执

`stage: merge` · `checkpoint: cleaned` · `outcome: pass`。归档提交 `ff4816d3c75312b41d5c3992d74e733c617fa61c`。核对归档和评审的 18 条相对链接、两份规范 blob，以及两仓主线交付祖先。四棵工作树均经 `wt-guard.ps1` 确认干净，Git 登记和空组目录均移除。删除语言和 UI 实施分支，以及已对照重放的两条语言备份引用。隔离的 AutoEdit 验证进程已正常退出。

本计划暂存目录仍有 43,066 个文件、23,497,871,705 字节。自动审批拦截了该已核对目录的递归删除。暂存目录以 `ACE-M2-1323-CLEANUP-POLICY` 登记 hold，归 AutoLang PLAN-1323 所有，待受支持的精确清理路径可用后解除。验证结果和截图摘要已写入正式复审及交付报告。
