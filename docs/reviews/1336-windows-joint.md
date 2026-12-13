# PLAN-1336 r5 · Windows ACE/AGE 联合复审

2026-12-13。Codex 在同一会话内按独立步骤复核 [1336 的五项验收条件](../plans/archive/1336-m2-retirement-tail-and-joint-acceptance.md#7-验收标准)。范围为 Windows。Linux 发行、安装与桌面全面验证交 M3 另立计划，未计通过。签收仅涉及本地交付。

## AC-01 · 交付入口

对照[前段实现](1336-windows-front.md)、[交付方](1336-delivery-owners.md)和[发现阶段签章](1336-discovery-binding.md)复查 22 份清单与 203 份依赖扫描。原仓外检查的身份、错误路径、子进程失败和工具重链负控保留。SD-01 已进入[四仓规范](../specs/repository-boundaries/web-four-repository-delivery.md)，提交 aced761904。

重新校验 admit12/receipt.json 的 SHA-256 为 acf042d59dcee9d741915f17dd72f791b681d912b9df737a2976116466a92f02。前后身份相同。复算语言 488 项，另有 Web 192、UI 2373、Man 302/32/267/43、UI 生成及集成 915/28、lang-web-e2e 111。九个外部执行退出均为 0，合计 4751 次，跨组未去重。用户批准的历史 ID 对账保留退役项和具名排除，不计成功。以下取实际分段收据，逐项与相应 Git 对象核对。AutoDown 无根锁文件，末项为验收器的 consumer-locked-dependency 标记摘要。

| 仓 | 四仓入口采用的提交 | 锁文件或标记 SHA-256 |
|---|---|---|
| auto-lang | 68a75599281ad8061d09bf95acfae5e6f281519e | f5eecabe5c8764389f3123f00075d90bfb179ea9ad05818eb841aaf3ba2024c1 |
| auto-web | cbef76435f552f0ce663f4e53b5b6960962f354a | 345c599358c15ee3e9325f0844c4d2de067ae2eeae4eec9c83cd01f7d215dc2f |
| auto-ui | c4d54e330716b47aa4232417bc9cc4b6cef0ed8f | 49df1335180819bba37f9e389bd63f9d685b20d7974db3698cfb6543c4bcb1e3 |
| auto-man | 95cfa2d8bc4d789eebdf2c56e3d5bbbe8ba88eff | 9cc9e3a9a580863461a6f7a0fd9ee4ed0c4a0972d159f02874bea6aa2ccab69f |
| auto-down | 6cdc26304a4c5273a33fe8ab7b13cd5729fd8207 | 54dd7a571598f31f5e33bcd053a60f2bafa52c4322831b2de3be7b55bd8f8ee5 |

## AC-02 · AutoShell

[阶段复审](1336-autoshell-phase.md)与 [1324](../plans/archive/1324-m2-windows-app-acceptance.md) 的 CLI-SHELL 记录吻合。cd0d3a2 到 361eaca 源树无差异。桌面启动器与测试实际调用 AV，ash-server 真实输出、退出 7、历史、开机参数、多窗隔离、取消和关窗回收均有实证。Vue 独立 HTTP、缺 DLL、错误 CLI 和旧请求各自核对。SD-02 已沉淀于 [GUI 说明](../../../auto-shell/ash-gui/ash-gui-auto/README.md)。采用原 v7 SDK 与最终后端 86a42959e006，按已验来源复用。CMD-12 保持原条件，未将旧轮 GUI 记成 v12 重跑。

## AC-03 · 同源与预期

复核 [1337 结论](1337-windows-test-closure.md)及[语义边界](../specs/ace-migration/m2-windows-parity.md)。固定 716 Case，三个执行后端共 648 个不同 ID，其中 506 个三端共同 ID。AV 628、直接 AC 530、A2R 545 合计 1703 项。AV 首次 627 项通过，torch-lr-computed 超出原预算，按同执行键单独重放通过。AC 输出 114 项中，25 个 PE 仅时间戳变化，另 89 个实际重放。620 和 630 的首次非法转移在各后端均拒绝。仍区分阶段差、诊断差和不适用项。1124 与 1079 已恢复。Python 对照、历史 VM 单线覆盖与 ACE 正式压力档另列。空运行、超时和跳过均未抵扣。三端检查、原生及宿主门的输入和首败见 [1337 归档](../plans/archive/1337-m2-test-discovery-and-regression-closure.md)。

## AC-04 · 产品与旧参数

- 原始 freeze-v12.json 为 498d1ee9063100a48408adf8309700660831163e9899489d3aae901dc8242c54，清单内 5798 个文件核对长度和 SHA-256。保留安装原件。接收 [1324 交付](../reports/plan-1324-delivery.md) 的 29 个注册入口、安装、业务与恢复，以及 [UI-180](../../../auto-ui/docs/plans/archive/180-av-71-gallery-and-dual-lane-reverification.md) 的 71 项 AV 首屏和 28 项内部 A2R。159 的原图及耗时缺失，按用户批准的归档逐项对账。相册 AV 路径修复按独立输入记载。
- 以 f98700682d 的逐应用映射为起点，公开 AV 首屏与同源包业务按原判据合并核销。独立 AutoScape 不占 RS 分母。公开 RS 按应用、入口、源归档、模块、实帧、退出和子进程重验 30 份收据，对应 28 个应用。计算器和监视器各有两份。俄罗斯方块的 PID 再用按原进程与后继进程的时间边界判定。公开 RS 通过数不由内部 A2R 启动次数推算。
- public-matrix-final.json 的 SHA-256 为 3b03e318b1d1fd5ba19d886d27f3295ea77ac7ecfb6c534c7ab7db72d573ece1。命令行和工具进程均核对过。CLI 20e3591c98aa 用于 25 份，路径修复 eb7c12be4287 用于 5 份。UI 工具 d207573581e5、dbe6cdfd16a3、1c5eff85b4c4、adcfd9bf7749、3fdf4683a53c 分别用于 6、2、6、1、15 份。原件与增量分别签章。
- 8b84c1fd71 已记录公开入口全部适用项。[旧参数独立复核](1336-run-renderers.md)确认 AutoMan aaf6db1 只修改 Windows run 的参数解析。退役后 CLI 38729a76ff27f6e2a27d11fe09a1aaaa94e32e47e672c81420159e9cc057ed5e 的两个旧值均退出 2。保留 server 与 api 后端，复验 AV 读回和 RS 生成执行。未换安装包。

### 退役语料的正式归属

原 24 项中，13 个 VM 检查和 11 个转译器金样检查全部在第一次批次报 1317 的退役错误。用户批准旧 Rust 格式的逐字节重新生成退役。91dd49c85d 的 7 个路径均在落主预演中核对。旧 runner、原始输入与金样保留，未用错误状态替代行为通过。

- 逐行比对 legacy-map.tsv、原始 win-all2-run/29、两份现役目标报告与两份真实 C ABI 执行结果。21 个源 ID 对应的 24 个键完全匹配，AV 13/13 和 A2R 9/9 各自退出 0，未重复计入其他目标的 NOT_RUN。静态及动态两项均对照原 Rust 块摘要，用 v12 对应的真实 AutoTerm 库运行。各 Job 4 个进程、退出 0、存活 0。新增检查及复验命令见[试点说明](../../crates/auto-lang/test/cases/pilot/README.md)。
- 旧实施树扩大到整包后 11 个历史内容标记仍红，逐名核实主线 1337 已修复。对照新旧主线运行，核查分组发现、所有原测试终态、准备时的来源绑定与执行后来源。调度器仍按原配置合并。原子测试与嵌套业务检查分别统计。

### Windows 主线批量回归

[批量台账](../plans/.last-batch-regression.json) 9eb099a814 覆盖 AutoLang cae97b7a8f1d86cdab21446c894b642d15ef9828。Windows 默认主检出单实例 cargo t all --prepare-only，61.916 秒。win-all3-prep/prepared.json SHA-256 32b5b8081450f12b523469eb86279a7fbb1f86042b2f95d0b1aec0bbd885f657。配置 01a804bd1479c1eb0917ef4e3623f32d06ddb83532c7ec8f6df33b0ad24a8e7f。准备和执行来源均为 e1a12bc1e78a52bb245dc894f12e08aa8ff13742c7df59ac646caf2ac514c1be。

- cargo t all --run-prepared 首跑 247.399 秒，退出 1。34/35 次通过，auto-tool-execution 的 deadline_covers_blocked_stdin_with_unowned_holder 未在两秒内观察到孙进程心跳。win-all3-run/results.json SHA-256 35910901a9463b6ba83ca35a2ddc42a5aa90191d75cb59e2682c7e99cfe94ac5。没有证据将其归为确定的代码或环境缺陷。
- 其他重编结束后，只调整外层 NEXTEST_TEST_THREADS=1，复用同一 prepared.json。未改断言、超时或编译输入。win-all3-replay/results.json SHA-256 814ef2a4c2a474435cc16ff0690df05fa67fee24674d5aef85c2b05c7efb4745，218.562 秒，退出 0。单列计量的发现合计 12.055 秒，测试执行 203.057 秒，整轮另含校验与清理。心跳用例 5.149 秒通过。逐一比对两轮 ID、执行事件、子项、进程退出码及报告，36 个固定组共 35 次调度，1606 项通过。auto-media-core 2、auto-text-core 3、auto-macros 9 原排除未计。无缺项。
- 复核原有 35 个非 pilot 组全部 ID，完整保留。auto-test-cases 与 case-pilot 计 40 项，infra-fixed 115、auto-generation-core 58、auto-tool-execution 50。独立子报告保留 24 条退役 ERROR，未计行为通过。1010 准备记录和 1255 旧批结果均保留。Linux/WSL 不计执行。

## AC-05 · 落主及已知限制

逐项检查 git merge-base --is-ancestor。AutoLang d89ca1ba64、1233183448、3dc01b425c、c4b4342b98、cae97b7a8f，AutoWeb 9d26397，AutoMan 61a5239、bf2d976、caf1e82，AutoUI 7b307539、02722d41、20ade868，AutoShell 361eaca 与 AutoOS bed43f9 均已在对应本地主线。1336 和 1337 交付分段分别绑定实际版本，AutoMan 的 cli_spec.rs 在 bf2d976 与 aaf6db1 逐字节相同。此后 1349 对该文件仅改 Service 帮助及 Install 属性排版，未触及 Run 解析。未将后续无关主线改动并入 v12。签收标签绑定上述主线实测提交，跨仓身份按本报告与归档的来源解析。

- 再查新增忽略、弱化断言、吞错、残余调试输出和格式告警。原有 rustfmt 差异及存量告警见阶段审查。按用户裁定实窗、打包和跨进程冷编等端到端单列，保留原超时和耗时。未扩展到正式性能档。
- [遗留项](../plans/KNOWN-DEBT-AND-RISKS.md) D-1336-01 为 Jade Garden 旧 VM 可选分支阻断外部服务源码重建，业务使用既有正式 axum 服务。D-1336-02 为默认 SendInput 未能移动光标，采用用户批准的 Windows 原生命令与真实位移、起止事件。视频的 OpenGL 与默认 D3D12 首播超时分列。上述差异均保留原失败记录。

**独立复审通过。** 对照工作树与主线检查 91dd49c85d 的七份文件，逐项内容相同。原 24 条退役记录、两次主线首败、显式入口和最终低并发完整重放均已核对。联合标签限定在上方实际执行提交，保留 v12 与原阶段标签。

## T-06 标签回读

2026-12-13，归档 a011b4e29e 后创建本地附注标签 v0.6-M2。标签对象 0130d86677e1a4c12a7e8efcc42f09bd8fe703ae，git rev-parse v0.6-M2^{} 回读 cae97b7a8f1d86cdab21446c894b642d15ef9828，与批量台账 covered_commit 完全相同。跨仓交付版本见上表与 1324 报告，原阶段标签仍指向 58a1046b52。未推送远端。
