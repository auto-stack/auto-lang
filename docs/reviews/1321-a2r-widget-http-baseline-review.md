# PLAN-1321 r1 桌面 HTTP JSON 独立复审

- `stage: review` · `review_scope: final` · `outcome: needs_fix` · 2026-12-10
- 复审人：本会话 Codex。原工作由独立会话完成。本次为已提交原始候选的静态完整性复审，不签发最终通过。
- 原候选：AutoLang `plan-1321-dev@ec0572fcf5ac50ce436cbd69f56ac38e6ef85ffb`，实现 `e697b29fbe`。AutoUI `codex/plan-1321-ace-a2r-http@fcd93e1c`，含 `ef8618d7`。依赖 auto-down `72e5eca`、auto-web `589326f`、auto-edit `b46d850`。
- 当前合入基面：AutoLang `d6aa2f1bdf`，AutoUI `d50a3ac3`。核对的是 [1321 §5–8](../plans/archive/1321-ace-a2r-widget-http.md#7-验收标准) 及其中 Design 005 的行为合同。

## 发现

1. **AC-01–03：候选身份过期。** `git merge-tree --write-tree master plan-1321-dev` 在 `a2x-rust/src/lib.rs`、`a2x-rust/src/module.rs` 和 `core/src/source/age_package.rs` 报冲突；AutoUI 同命令在 `ace_a2r_guest.rs` 报冲突。当前 `0dd7f87635` 和 AutoUI `f692e963` 已实现 `a2r.http.bind.v1`。旧分支的第二套二进制 JSON 桥与当前 guest/host 接缝不等价。应保留当前 ABI，并补当前缺少的实际根按钮 Rust 派发与 LiveView 状态发布。
2. **AC-02：原永久用例会在日常测试体启动 rustc。** `a2r_http_package_click_dispatches_to_rust_and_projects_state` 创建空临时目录后调用 `A2rGuestEngine::load_package`。检查原 `ace_a2r_guest.rs@fcd93e1c`，缺 `.a2rmod.json` 会经 `build_package_module` 直接执行 rustc。已命中工作规范的隐式编译条件；需要拆出显式构建，用日常用例覆盖根事件资格与负控，并以准备后的工具补真实点击、请求次数、Unicode 状态和恢复证据。
3. **固定组：原 `ace-a2x` 有未解决失败。** 原收据为 659 pass、1 fail、15 skip，A2PY 平台目录 172/180 在旧基面同样失败。1323 有独立修复在途；最终核最近基线与用例身份并遵守冻结受影响并集门。

## 复核与待验

| 合同 | 当前可证结果 | 下一次复核 |
|---|---|---|
| AC-01 | 当前主线已有 checked package HTTP route，原成功/缺后端结果绑定旧工具 | 对当前 ABI 重跑 GET、POST、无后端失败以及真实请求数 |
| AC-02 | 原 merged/split `项目🐦!` 与 Rust handler 计数有旧候选窗口证据 | 对当前工具独立验两种拓扑、状态投影与目标/世代负控 |
| AC-03 | 原 AutoEdit 下一错误为 `dyn recover to list` | 记录当前 AutoEdit 真实进展，保留更晚的首错或窗口证据 |

本轮检查 Git 树、合并冲突、代码、原断言与证据身份。未运行产品测试或新增用例。独立复审应绑定修复后的实现提交、依赖、SD-01 与正式实测，再执行合并关口。

## r2 复验与独立关口

- 结论 `pass`，`review_scope: final`，2026-12-10。原 implementation 会话与本次复审分开。复审人负责本次兼容修整，随后按冻结产物和独立输入重验。AutoUI `1b8235a43501dd61de5da61febe2b16f5c1d9c71`，与实际构建时 `a84c4745` 实现树完全一致。AutoLang 编译基面 `d6aa2f1bdf` 与合并基面 `46defd9cb6` 的差额仅为文档。依赖 `auto-down@6cdc2630`、`auto-web@60ff12fb`，应用 `auto-edit@b46d850`。
- AC-01：使用已编译测试二进制跑共享 provider 5/5，含缺后端具名失败，用时 0.08s（命令墙钟 0.230s）。实际 GET/POST 的包路径见 AC-02。
- AC-02：日常根动作资格 1/1，验证有效 action 和过期/未知目标负控，执行 0.20s。冷准备 2m28s，命令墙钟 149.584s，机器占用等待 16.573s。未单独测发现与清理。真实 UI 输出的同工具 SHA-256 `92de659d2a73993e508c12048f6f02655a79ae1eae226ce555b20a10df1fab35`。merged / split 窗口脚本分别 3.680s / 2.533s。加强版后端计数正控分别 6.613s / 5.455s，均只有一次 Rust handler，GET 与 POST 合计两次。各次在 10 秒内，包含准备和窗口退出。
- AC-03：同源候选实际进入 AutoEdit 受检包，99.619s 后报 `auto.widget.console.clear.v1` 在 compute surface 外。达到合同要求的 HTTP 后首错定位，交 1323。
- SD-01 替代范围 [m2-autoui 桌面 HTTP](../specs/ace-migration/m2-autoui.md#2026-12-10-plan-1321--受检桌面包的-a2r-http-json-点击)。复用已落地的编译器实现。本次 AutoLang 只有文档差额，受影响的 AutoUI 组件和产品入口逐项验收。原 PLAN-1321 `ace-a2x` 红项和当前已知批量回归另按版本路线 处理。
- `next: merge`。先核两个实际默认分支和上述源码树，快进交付，归档并按规则清理。
