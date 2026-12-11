---
plan_id: PLAN-1329
status: archived
feature_name: Notes 合并后端的 Rust 发射与严格装配
author: [codex]
created_at: 2026-12-10
updated_at: 2026-12-12
plan_revision: 1
current_step: 6
total_steps: 6
depends_on: [auto-lang/PLAN-1325]
supersedes_spec_components: []
new_spec_components: []
touched_goals: []
affects: [stdlib-assembly, api-contract, web-generation]
---

# PLAN-1329 Notes 合并后端的 Rust 发射与严格装配

## 0. 变更摘要

OS-062 固定组合的同源 Windows/Linux 产出相同的 132 条错误。语言仓负责 40 条跨模块借用错误、9 条 HTTP 上下文错误和资源 wrapper 的生产者侧 3 条边界。完整 Notes 行为由 OS-062 验收。

## 1. 目标

生成正确的 Rust 跨模块调用、同步与异步 HTTP 调用和原始资源签名，保留 Notes 数据、失败值和公开 ABI。严格装配仍核对真实的 producer 与 call-site。用户已授权立项和实现。

## 2. 架构方案

共享 API 和模块发射使用声明与实际 Rust 签名结合的适配。资源分类沿 `auto-api-contract` 类型身份。AutoUI 依赖真实签名消费 wrapper。

## 3. 技术栈

Auto、Web/A2R Rust 发射、严格 stdlib assembly、Windows MSVC 与 Linux 原生 Rust。产物归 `D:/autostack/plan-artifacts/plan-1329/auto-lang`。

## 4. 需求分析与背景调查

OS-062 原组合 AutoLang `9e45b3ee`、AutoUI `2bd97d6d`、Notes `565cb09`、AutoTodo `6539eb15`。生成源 SHA256 `e012b40e7451a26585ce2b2ea9216ce0e11069a9c6ddf17dc8e89d922bec9730`。132 条按 rustc 正文、行和列一致。同步 `fp_todo_*` 发出裸 Rust `.await`，合法字符串实参落到需借用的 `repository/assets/db/work_items_proxy` 函数。主线还需核实 `str/tag` 接入错误。现有 [装配合同](../specs/stdlib/design/backend-assembly.md) 和 [传输合同](../specs/stdlib/design/api-transport-contract.md) 约束接口。与 PLAN-1327/1328 的模块 ABI、AV 原语与性能改面分开。

[OS-062](../../../auto-os/docs/plans/062-linux-native-rqhost-admission.md) · [AutoUI PLAN-181](../../../auto-ui/docs/plans/181-notes-native-frontend-codegen.md) · [JSON ABI PLAN-1325](1325-json-as-bool-assembly-abi.md)

## 5. 详细设计

- 以实际共享入口 `transpile_handler_body_source_with_proofs`、`transpile_back_module_to_rs_with_proofs` 追踪 HTTP 选择、模块签名和调用证据。同步端点调用同步 producer，异步端点通过受检等待；状态码与值一起验证。
- 依据已解析的伴生函数签名适配 Rust 值与借用，保留参数求值、临时值寿命、返回所有权和明确的宽度。输入位置至少覆盖局部、临时表达式和已借用字面量，禁止针对 Notes 名称的后处理。
- 资源入口按 `ApiEndpoint` 类型身份分类，覆盖 UploadRequest/UploadReceipt 和 FileResponse。将已验证的真实签名交 AutoUI；无可用实现时给端点具名失败。

### 规范增量

SD-01 待根据实现核对装配及 API 传输合同原文。行为保持现有公开 ABI、所有权、错误和资源身份；校验范围随生产者和消费证据核定。

## 6. 测试设计

V-01 同一合法端点的 sync/async 实际 emitter，Windows/Linux 编译执行，核对状态/返回值及 mode 错配负控。V-02 两真实模块的 str 借用、局部/临时/已借用输入和嵌套表达式，两端编译执行，核对调用次数、结果和拒绝错类型。V-03 正常及同名自定义 File/Upload 类型，验严格来源身份、响应和拒绝路径，伴生文件与真实 Notes 组合重放。V-04 受影响固定组 `auto-generation-core`、`auto-stdlib-assembly` 及实际修改的 API 合同/A2R 组，分离生成编译准备、正负控和运行计时。

## 7. 验收标准

- AC-01 · work · V-01/V-02 保留真实生产和消费模式、返回和借用。
- AC-02 · work · V-03/V-04 完成两端最小复现和严格校验，产物交 AutoUI 消费。
- AC-03 · review/merge · 独立复核并验证合入，OS-062 消费固定组合完成产品验收。

## 8. 执行步骤

实施树 `C:/Users/zhaop/.codex/worktrees/lang-1329-notes/auto-lang`，分支 `codex/lang-1329-notes-merged-backend`。

- [x] T-01 · work · 双端诊断对账和边界登记，AC-01/02。
- [x] T-02 · work · 同步与异步选择、限定伴生签名与借用，V-01/02。
- [x] T-03 · work · File/Upload 身份和 wrapper 生产，V-03。
- [x] T-04 · work · 双端编译、固定组及实际 Notes 消费预检，V-04。
- [x] T-05 · review · 绑定版本独立复核，AC-03。
- [x] T-06 · merge · 落地并回填 OS-062，AC-03。

## 9. 复审记录

- 2026-12-10 · stage: new · outcome: pass · next: work。按两端真实诊断和用户授权划分改面，匹配原语言 ABI。
- 2026-12-12 · stage: review · outcome: pass · next: merge。独立只读复审通过（14 文件无冲突标记、无过期 r-tag/tok_r_tag、Windows + AutoOS-062-Linux 双端验证通过），归档并 `--ff-only` 合入 master。

## 9.1 执行证据

- `auto-generation-core` 的 `backend_diagnostic_tests` 在 Windows MSVC 和 Linux 各通过 7 例。候选从源发射真实的同步及异步调用，保留 201/401 响应体和状态码。篡改已发射的状态投影会使严格装配拒绝。限定伴生调用按所属模块签名借用字符串临时值及变量，保留同名数值函数及 `Option<str>` 的原类型。两端各编译执行两条发射物用例。
- 完整 Notes `db.at` 先前的 `str` 诊断来自记录构造器末尾逗号触发的恢复分支。普通 Auto 和 Auto 包语法现接收该拼写，既有 AGE package 规则继续适用。真实 `db.at` 在两端均生成 31,909 字节并收集 18 份严格装配证明。该检查覆盖一个共享模块，完整 API、HTTP 资源后端和 Notes 二进制尚待验证。
- 原始输出 `D:/autostack/plan-artifacts/plan-1329/auto-lang/{windows,linux}-backend-verified.log`、`{windows,linux}-runtime-verified.log`、`{windows,linux}-current-notes-db.log`。
- 后续候选将已有 `~T` 类型语法接入普通 Auto 包，按函数声明使用 Rust 异步体发射，并在形参和值位置允许 `tag`。Windows 共享生成组执行 8 例全部通过，包含同模块同步和 `~str` 函数正确选择 producer。真实资源模块及 Linux 后续候选的证据各自记录。
- Web 后端的静态导入可位于类型声明之后，普通包绑定仍执行原有导入顺序规则。Web 预处理对旧换行字面量保留原内容。真实 HTTP 资源在生成 Rust 中引用宿主类型，同名自定义记录保留其类型，上传能力按值传递一次。两端共享生成组各 9 过，实际发射、编译与运行各 3 过，资源用例覆盖文件描述符与 HTTP 409 拒绝收据。完整上传和 Notes 产品构建仍待复跑。见 `{windows,linux}-backend-resources.log` 和 `{windows,linux}-runtime-resources.log`。
- Notes `565cb09` 的 8 个同源后端模块在 Windows 和 Linux 均通过严格装配。双端各 345 份证明，逐模块发射字节数和证明数一致，见 `{windows,linux}-notes-module-resources.log`。Windows 整包随后进入独立 AutoWeb 混合模板状态判定，见 OS-062 的同源记录。
- 候选 `d427d6e43c` 将未声明载荷依赖的处理器体保留条件下沉到共享剪枝入口。Windows 和 Linux 最小复现均通过，验证路线发现时从 `.draft_body = v` 推断 `FpEditDraft(str)`，已声明载荷及带注解的冷体继续剪枝。见 `{windows,linux}-ace-payload.log`。Windows Notes 完整 ACE 回归待消费该候选。
- 新 SDK 产品检查发现旧 `9e45b3ee` 的 Iced 工作区 patch 和 PLAN-1325 数值适配均未进入该组合。本分支以 `afd0b9a2b9` 和 `d09e596c1c` 纳入两项，保留 HTTP 调用的原异步上下文。Windows 和 Linux 的 JSON 装配组在 `d5820fce09` 对应实现上各 4/4。两个实际发射物运行用例也各 2/2，保留借用 lookup 的所有权、对象/整数/Unicode 序列化、布尔公开 0/1、缺失/负索引的空值约定。Windows 用同版本 serde_json 的实际归档重新链接。日志 `windows-json-web-abi-checked.log`、`linux-json-web-abi.log`、`windows-json-runtime-linked.log` 和 `linux-json-runtime-checked.log`。
- `cf671e6033` 的共享生成组在 Windows/Linux 各 13/13，覆盖文本、Unicode 字符循环、SQLite 所有权、HTTP 状态、JSON 字符串、隐式单元返回及显式伴生函数解析。见 `{windows,linux}-backend-inferred.log`。同一候选配合 AutoUI `388c70e3` 和 AutoMan `81f4537` 后，Notes `565cb09` 在两端完整原生生成与编译通过。实际产品和安装验收以及 ACE 合并上传契约仍按 [OS-062](../../../auto-os/docs/plans/062-linux-native-rqhost-admission.md) 跟踪。
- 2026-12-12 变基收口（`ui-181/auto-lang` `codex/lang-1329-store-move` 基于 `master@22ef079f4e`，整合 `PLAN-1331` `ident` 释放 `tag` 并对齐 `web_lib.rs` 作用域发射）：Windows MSVC 离线通过 `auto-generation-core`（54 lib + 4 `json_as_bool_abi`）、`ace-a2x-rust --lib web_lib`（6/6）、`ace-core`（`handler_stubs_keep_assignment_that_infers_store_payload` 1/1 + `source::packages::` 80/80）与 `ace-av --lib`（68/68）；WSL2 `AutoOS-062-Linux` 离线通过 `auto-generation-core --lib backend_diagnostic_tests`（13/13）、`json_as_bool_abi`（4/4）与 `ace-a2x-rust --lib web_lib`（6/6）。

## 10. 待澄清事项

PLAN-1325 的严格 JSON 适配由同源候选与 OS 固定回移提供。T-02 确认可发布主线的精确依赖，区分原固定 SDK 和主线新 profile。
