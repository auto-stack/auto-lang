# PLAN-1336 Windows CLI 退役增量复核

2026-12-13 · 仅 T-04 的 Windows 解析改动通过。主线批量回归与联合标签另验。

1. AutoMan 基线 95cfa2d 已包含在主线 61a5239，主线同路径差量为空。aaf6db13cd6cf9ee2d4c47c7cf1a539454508477 仅修改 cli_spec.rs。两份源码 SHA-256 均为 603c904bcf69b712945373be61d451613b5eca050f6f8738500c911b489d406a。核对 T-04 台账 f98700682d 到 8b84c1fd71，AV 逐应用接收，RS 公开入口业务 28/28。内部启动不单独抵扣，AutoScape 独立 AV 单列。
2. 复读 Commands::Run 与别名。Windows clap 解析先对去空格和小写后的两个旧值报错，其余值原样传递。未改 api、server、build 或 trans。帮助去掉旧项。单测含大小写、空白和 server 对照。git diff --check 通过，未引入告警、输出或绕开调度的分支。rustfmt 在旧 install 帮助行仍报格式差异。
3. 按文件复核 plan-1336/v12-delta 下 cli-retire-tests、cli-vm-repeat、cli-av-route 的实际子项。解析 1，帮助和 split 2，VM 控制首次缺工具后显式指定成功 1，AV 准入、冲突与真实 merged 3。未计过滤为零的子进程。原 CLI 增量副本 SHA-256 eb7c12be4287898b14834c21b612b7a1fe917e60b6486bbdd068ad1abd777f72，退役后 CLI 38729a76ff27f6e2a27d11fe09a1aaaa94e32e47e672c81420159e9cc057ed5e。cli-post-rs/checks.json 旧请求均返回 2 且无后端轨迹，RS 读值 42，另核 AV 42→73。原 v12 冻结件保持不变。
4. 结论限 Windows run/r 参数。其他主线修订、Linux 与 M3 不归本增量签收。
