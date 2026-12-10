# PLAN-1321 · Windows ACE/A2R 桌面 HTTP JSON 交付

2026-12-10 · r2。AutoUI `1b8235a43501dd61de5da61febe2b16f5c1d9c71`、AutoLang `324dc6be649701a3e7f8cf7c72817296ecff36e0` 已进入各自 `master`。根控件的合格激活事件进入 Rust handler，GET/POST 使用当前共享 HTTP provider，标量结果经受检视图发布。已有的主线生成器和版本化 ABI 作为交付基线。

| 验证 | 实际结果 | 时间 |
|---|---|---|
| AutoUI 根动作资格 | 1/1，过期帧和未知目标负控通过 | 测试 0.20s，编译 2m28s，命令 149.584s |
| 共享 HTTP provider | 5/5，含缺后端、split、merged 和结构化请求 | 测试 0.08s，命令 0.230s |
| 工具构建 | debug `auto-ui-tool`，rc=0 | 104.596s |
| 实窗原始 HTTP 探针 | merged/split 各一次 Rust handler，正确 Unicode 状态，rc=0 | 3.680s / 2.533s |
| 实窗后端计数控制 | 两拓扑 GET+POST 合计两次，附只读计数查询，rc=0 | 6.613s / 5.455s |
| AutoEdit 真实源码入口探针 | merged 首错为 `auto.widget.console.clear.v1`，交 1323 | 99.619s，rc=1 |

首次定向编译等待 16.573s。窗口记录为含准备和退出的总时间，发现与清理未单独计时。Plan §9 保存命令和源、实现树与工具摘要。1322 消费同一主线 HTTP 路径。AutoEdit 完整 A2R 业务和发布候选签收仍由 1323/1324 交付。

[归档计划](../archive/1321-ace-a2r-widget-http.md) · [复审](../../reviews/1321-a2r-widget-http-baseline-review.md) · [正式规范](../../specs/ace-migration/m2-autoui.md#2026-12-10-plan-1321--受检桌面包的-a2r-http-json-点击)
