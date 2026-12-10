---
plan_id: PLAN-1321
status: archived
plan_revision: 2
feature_name: ace-a2r-widget-http
author: []
created_at: 2026-12-10
updated_at: 2026-12-10
supersedes_spec_components: [docs/specs/ace-migration/m2-autoui.md]
new_spec_components: []
touched_goals: []
affects: [ace-a2x, auto-ui-runtime]
current_step: 3
total_steps: 3
---

# [PLAN-1321] ACE/A2R 桌面 HTTP JSON

## 0. 变更摘要

实现 auto-edit Design 005 Wave 2 的 HTTP 切片。用户在本会话明确授权实现并实测。

## 1. 目标

让受检桌面包的 Rust 前端执行 GET JSON 和 POST JSON，通过 AutoUI 现有 ACE/AV 后端完成请求。用 auto-edit 真实启动入口测到首个阻塞或可用界面。

## 2. 架构方案

受检 AGE 包 → A2X 语义与 Rust 降阶 → 生成模块的 C ABI → AutoUI HTTP provider → merged 会话或 split 回环代理。HTTP 能力继续从受检包事实获得。

## 3. 技术栈

Rust、ACE HIR、Windows 桌面运行时。对应仓库基线为 auto-lang 0f5dacd52f、auto-ui edc21f24、auto-edit b46d850。

## 4. 需求分析与背景调查

源约定见 auto-edit `docs/designs/005-ace-a2r-rs-route.md` §4.2。现有 A2R 包编译在 `auto.http.get-json.v1` 报 `a2x.unsupported-expr`。auto-ui `1b78559c` 已实现受检 AV 后端。PLAN-169 的 RenderQueue 和在途 Clipboard 改动在本切片之外。

## 5. 详细设计

GET 将 JSON 响应转换为动态值。POST 透传 JSON 文本并返回响应文本，服务请求每次调用执行一次。包入口仅授予受检 HTTP/JSON 能力。通用 compute 和旧模块入口保持既有调用约定。

受检包通过主线版本化导出 `a2r.http.bind.v1` 绑定宿主。桌面根控件的普通激活事件进入 Rust 处理器，经受检视图投影已修改的标量字段。HTTP 由共享 provider 的工作线程执行，Rust 处理器同步等待结果，沿用受检 HTTP 超时。请求和响应以 UTF-8 跨模块传输，GET 的响应在 Rust guest 中解析为动态值。

### 规范增量

- SD-01 对应 auto-edit `docs/designs/005-ace-a2r-rs-route.md` §4.2。ACE/A2R 桌面包从拒绝 HTTP JSON 变为经受检宿主执行 GET 和 POST JSON。验证见 AC-01 和 AC-02。AutoEdit Design 005 §4.2 为需求依据。实际桌面宿主契约沉淀在 AutoLang `docs/specs/ace-migration/m2-autoui.md`。

## 6. 测试设计

Windows 定向编译及回归测试。用带受检 AV 后端的页面夹具检查 GET 的 JSON 字段、POST 请求体和返回值、请求次数、merged / split 路由和错误。单独执行 auto-edit A2R 真实启动。保留标准输出和错误输出。

## 7. 验收标准

- AC-01（work，当前候选已通过）真实受检包生成可加载的 Rust 模块，GET 返回动态值，POST 返回文本，缺少后端时返回具名错误。
- AC-02（work，当前候选已通过）真实桌面窗口点击经 Rust 模块执行 GET 和 POST，merged 和 split 均将 `项目🐦!` 发布到受检视图。进程内测试计量成功链共发出两次 HTTP 请求。
- AC-03（work，当前候选已实测）使用真实 AutoEdit 入口重新定位 HTTP 之后的首个阻塞。旧候选首错为动态列表。删码后的当前候选已越过该差额，首错为 `auto.widget.console.clear.v1`，未创建窗口。

## 8. 执行步骤

- [x] T-01（work）在 auto-lang 的 `crates/core/src/source/age_package.rs` 和 `crates/a2x-rust` 接入受检 HTTP JSON 所需的校验事实、Rust 降阶和模块 ABI，验证 AC-01。
- [x] T-02（work，依赖 T-01）在 auto-ui 的 `ace_a2r_guest.rs`、`ace_node_desktop.rs` 和包桥接中接入现有 provider，检查实际按钮派发并验证 AC-02。
- [x] T-03（work，依赖 T-02）用改版工具实跑 auto-edit 并记录 AC-03。

工作树组为 `C:/Users/zhaop/.codex/worktrees/lang-1321`，分支为 auto-lang `plan-1321-dev` 和 auto-ui `codex/plan-1321-ace-a2r-http`。auto-down 和 auto-web 用同组固定版本。

## 9. 复审记录

work 阶段完成，`plan_revision: 1`。auto-lang `e697b29fbe`，auto-ui `ef8618d7` 和 `fcd93e1c`。依赖 checkout 为 auto-down `72e5eca`、auto-web `589326f`。真实应用为 auto-edit `b46d850`，启动时使用独立 profile 和模块缓存。独立复审与合并待办。

- AC-01 使用 `cargo test -p auto-ui-runtime --features ace-bridge --lib ace_a2r_guest::tests`，7 项通过，0.47 秒。缺失后端具名失败，同一实例随后成功完成 GET、POST 与 UTF-8 响应解析，实际进程内请求计数为 2。证据为 `test-a2r-guest-reviewed.log`。
- AC-02 使用同一工具的 `--internal-vm-exec-ace`、`AUTO_UI_ENGINE=a2r` 和 `AUTO_UI_SCRIPT=2:click:0:0`。merged 为进程内，split 为回环，均录得 `guest_dispatches=1`、`frames_rendered=21` 和 `out="项目🐦!"`。负控 `probe-merged-final/evidence.json` 在修补按钮入口前记录到相同状态与 `guest_dispatches=0`。最终记录为 `proved-merged/evidence.json` 和 `proved-split/evidence.json`。按钮派发回归 `a2r_http_package_click_dispatches_to_rust_and_projects_state` 通过，0.89 秒。共享 provider 回归 5 项通过，0.02 秒。
- AC-03 使用同一真实桌面入口和 `AUTO_UI_BACK_TOPOLOGY=merged`。最终诊断 `a2x.unsupported-op`，内容为 `dyn recover to list`，指向 `crates/a2x-rust/src/lower_coll.rs` 的动态值转换。诊断见 `auto-edit-a2r-verified/stderr.txt`。
- Windows 固定组 `cargo t ace-a2x` 在编译器提交上运行，659 通过、1 失败、15 跳过。唯一失败是 A2PY 平台原语计数断言，期望 172、实际 180。在仅登记计划的主检出 `a4f84bb2c3` 单独重跑得到同样失败。测试执行 72.385 秒。证据为 `test-ace-a2x-committed.log` 和 `test-python-baseline.log`。

上述日志和真实窗口证据位于 `D:/autostack/plan-artifacts/plan-1321`。固定组详细结果也位于语言工作树的 `target/test-groups/run-ge8pd_xa/results.json`。

### 2026-12-10 独立复审交接

`stage: review`，`review_scope: final`，`outcome: needs_fix`，绑定原 r1 合同、AutoLang `ec0572fcf5` / `e697b29fbe`、AutoUI `fcd93e1c`。此次审查独立于原实施会话。删码后主线已有不同的 HTTP ABI；待复验面为 AC-01/02/03。禁止把旧冻结工具的通过记录用作当前联合候选证据。[正式复审记录](../../reviews/1321-a2r-widget-http-baseline-review.md)

恢复工作使用原工作树组，基于删码后主线复用 `a2r.http.bind.v1`，仅移植缺失的受检按钮派发与状态回写。每日用例检查当前帧根操作与负控，由独立的工具准备与窗口运行保留 GET/POST 的真实端到端断言。依次补 AutoUI 定向验证、merged/split 和 AutoEdit 实跑、受影响固定组及最终复审。

`stage: work` 部分复验。当前候选只沿用主线 `a2r.http.bind.v1` 编译器与共享 provider。AutoUI 复用 checked package 的 HTTP 能力判定、根 action 的当前帧和目标核验、Rust handler 结果的 scalar 投影。日常用例不调用 `load_package` 的隐式构建。

- `cargo test --locked --offline -j 3 -p auto-ui-runtime --features ace-bridge --lib checked_http_root_action_rejects_stale_or_unknown_targets -- --test-threads=1`，1/1，通过根动作正例与过期/未知点击反例。编译报告 2m28s，运行 0.20s，总墙钟 149.584s，机器占用等候 16.573s。发现/清理未单独计时。旧依赖警告单记。
- 同一 AutoUI 测试二进制执行 `ui::ace_state_bridge::plan1134_ --test-threads=1`，5/5，含缺后端具名拒绝、split/merged provider 与结构化请求。复用前一构建，执行 0.08s，总墙钟 0.230s，发现/清理未分测。
- 此次依赖固定在 auto-down `6cdc2630`、auto-web `60ff12fb`。AutoUI 工具构建及两种拓扑的 Rust 点击实跑待验。

### 2026-12-10 删码后候选复验与最终复审

r2 按目前已落地主线归并重复实现。AC-03 的既有「通过 HTTP 前门并记录首错」目标不变，结果从早期 `dyn recover to list` 更新为实际更晚的 console 宿主缺口。编译器与 `a2r.http.bind.v1` 底座已经落主。此次 AutoLang 的交付差额是收据和契约，部署实现为 AutoUI `1b8235a43501dd61de5da61febe2b16f5c1d9c71`，测试时为同内容的 `a84c4745`。`git range-diff` 两个变更等价，`HEAD:crates` 均为 `6376e80b502baa1d7c485e54613076ce511afec7`。测试基础 AutoLang `d6aa2f1bdf` 至 `46defd9cb6` 的差额为文档。AutoEdit 源 `b46d85067da3876da9e35bf364d0ec35812f61cc`。

- 工具准备 `cargo build --locked --offline -j 3 -p auto-ui-tools --bin auto-ui-tool`，rc=0，墙钟 104.596s。exe SHA-256 `92de659d2a73993e508c12048f6f02655a79ae1eae226ce555b20a10df1fab35`。
- `auto-ui-tool --internal-vm-exec-ace <probe>/src/front/app.at`，`AUTO_UI_ENGINE=a2r`、`AUTO_UI_SCRIPT=2:click:0:0`。merged 3.680s / 36 帧，split 2.533s / 37 帧，各 rc=0 / Rust handler 1 次 / 点击后显示 `项目🐦!`。
- 带后端状态的加强控制中，GET `read()` 和 POST `echo()` 各增加一个计数。额外只读 `countHits()` 验证准确计数为 2。merged 6.613s / 36 帧，split 5.455s / 35 帧，各 rc=0 / Rust handler 1 次 / `项目🐦!`。入口 traces 核对实际拓扑，脚本自动退出。每项时间包含其本次准备和清理，各阶段未单独计时。
- 同一新工具实跑 `D:/autostack/auto-edit/specs/auto-edit/src/front/app.at` merged，99.619s / rc=1。首错为 `intrinsic auto.widget.console.clear.v1 is outside the compute surface`，实质归 1323 宿主能力范围。该结果满足本计划的诊断口径，保留 AutoEdit 实窗验收于 1323/1324。
- `stage: review` · `review_scope: final` · `outcome: pass`。核实 r2 三条 AC、受影响代码与文档增量，冻结修复后的跨仓身份。旧工具收据与旧组红按历史保留。此前独立于原实现的基线审查及本次复验签发见 [1321 复审记录](../../reviews/1321-a2r-widget-http-baseline-review.md)。`next: merge`。

### 2026-12-10 交付

`stage: merge` · `landed` · `canonical_verified`。AutoUI `1b8235a43501dd61de5da61febe2b16f5c1d9c71` 与 AutoLang `324dc6be649701a3e7f8cf7c72817296ecff36e0` 快进进入各自 `master`。AutoLang `HEAD:crates` 与删码后原基面一致。AutoUI `HEAD:crates` 与实际工具构建源码树一致。验证与复审见 §9，[交付报告](../reports/1321-delivery.md)和[当前规范](../../specs/ace-migration/m2-autoui.md#2026-12-10-plan-1321--受检桌面包的-a2r-http-json-点击)。归档后检查工作树、原始证据归属和清理预条件。

交付后对 AutoLang、AutoUI、AutoDown、AutoWeb 工作树分别验证已落主、`wt-guard.ps1` 为 clean 后移除。已删除两个合并分支。`D:/autostack/plan-artifacts/plan-1321` 的根路径、归属和 reparse point 均已核查，实存 45,440 文件、23,222,609,420 字节。自动命令策略拒绝了含递归产物移除的调用，暂存区清理待获可用的受管删除途径，原始材料完整保留。该清理记录随归档保留。

## 10. 待澄清事项

AutoEdit 的 console 与编辑器宿主调用归 PLAN-1323。产品完整验收见 PLAN-1324。
