# PLAN-1349 r1 · Windows ACE Native 服务复审

## 第一轮 · 2026-12-13 · needs_fix

review_scope: final。独立复审人 Codex `/root/review1349` 只读检查提交、日志和契约。主会话负责实机重放及文档。批准快照为 AutoLang `454eb64dfe:docs/plans/1349-autoweb-ace-native-windows-service.md`，Git blob `b0a5d103e1e2e70754133b4ba610b7a7d1889f09`。固定 §1–7 及任务含义。

工作树位于 `C:/Users/zhaop/.codex/worktrees/lang-1349/`，分支 `codex/plan-1349-dev`。各自 base → reviewed_commit 为 AutoLang cc8f9bd241 → 27249782d5、AutoWeb 9d26397 → 91e1e8d、AutoMan 61a5239 → 9a5e4f0。依赖 AutoUI 7f2e29ab、AutoDown 84f67df。五树 clean。三仓 diff --check 通过。

原有用例和工作证据覆盖 Win64 ABI、PE 静态链接、坏源码保旧、配置、IPv6 和 Core 启动。主会话仅重放原版、变异版独立 PE，各 12 项通过，含清理 0.819/0.787s，墙钟 0.940/1.018s，echo(11) 为 22/33。复用 Web 8/8（171 未选，准备 6.10s，运行 1.207s），新增两个用例 0.080/0.081s，无隐式构建。未宣称运行了完整 A2R 冷编。SD-02 与实现一致。SD-01 有以下问题。

| 编号 | 影响与证据 | 复验要求 |
|---|---|---|
| F-01 | AC-02。Native dispatch 使用 server_route.rs::url_decode，将 %E4%B8%AD 逐字节转字符，路径和查询的中文会乱码。代码反例，原实机只覆盖 JSON。 | GET 路径、查询的多字节 UTF-8，非法编码 400，保留原 JSON。 |
| F-02 | AC-01/02。auto-api-contract 的 plan_param 按子串匹配，/foo/:ids 的 id 被错误归入 Path，/foo/2?id=3 无法取得 5。 | 精确段匹配，GET 查询和 POST body、参数顺序和缺参。 |
| F-03 | AC-04。AutoUI 的 Web 依赖块缺少三项新增依赖。工作树 cargo metadata --locked --offline --format-version 1 --filter-platform x86_64-pc-windows-msvc 返回 101。 | 同步必要下游锁，重新检查实际工作树解析。 |

将受影响工作交回修复。合入前需刷新 Lang 1336 落地后的依赖基线，再做独立终审及完整受影响组。
