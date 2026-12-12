# PLAN-1336 r4 · AutoShell GUI 阶段复审

2026-12-13 · review_scope: phase · pass · 仅 T-02 与 AC-02。Codex 同会话独立复核当前提交、旧失败及产品证据；未作跨平台签收。复核位置 C:/Users/zhaop/.codex/worktrees/lang-1336/auto-shell，codex/plan-1336-dev，base b337962c7023a6e3f5e68b002cb904839bba7aa5，reviewed_commit cd0d3a27c43c3cd207f1bc7d5cff531f07e938b3。

- 对照 V-02 检查 run_vm.ps1、run_vm.sh、pac.at、前端轮询、worker 和 conftest。保留入口名，桌面实际执行 AV。启动前检查 CLI 与预构建后端。Vue 使用独立 HTTP 后端。SD-02 已写入 ash-gui/ash-gui-auto/README.md。检查受影响文件与 diff --check，无未提交实现与新增调试出口。
- 原阻塞是后端已加载但旧事件接线无法显示实际输出。对照 1324 归档 §7 与 plan-artifacts/plan-1336/recheck-*。Windows 在 v7 SDK 使用 cd0d3a2 重新构建的后端，消费 SHA256 86a42959e006db58f9167f14a7c370ead83db402e6ab6bfd50b43d0099ca5c79，Rust 24 项。两份 pytest 日志分别 17 通过 3 跳过、2 通过 1 跳过，不能累计为 19 个不同用例。CMD-12 旧条件不计通过。
- recheck-stream 可见退出码 7，宿主 9.228 秒退出 0。boot、multi、cancel 退出 0，分别 6.505、12.852、10.328 秒，取消后输入恢复。错误 DLL、错误 CLI 和请求退役 VM 均受控退出。web15.log 记录 progress、history 200 与重跑通过。未提升旧抽屉和全键盘等范围。1324 接收了业务验收，保留分轮身份，不把早期工具哈希写成 v12。
- 合入只限上述 AutoShell 提交。T-04 仍须核对最终 Windows 来源及旧选项退役负控，T-05 负责整体复审。
