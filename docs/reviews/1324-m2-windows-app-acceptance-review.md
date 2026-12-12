# PLAN-1324 r2 Windows M2 验收复审

- review_scope: final
- reviewer: Codex，本会话在冻结后另行执行复审。未指派另一位终审人，复审与实施为同一会话。
- reviewed_commit: `5777161d19110b630a3b932d06200961d9da2334`
- 复审依据为 [PLAN-1324 r2](../plans/archive/1324-m2-windows-app-acceptance.md) 的 §5–8，批准范围含 Todo R6、保留 v12 与端到端单独计时。复审前计划快照 `103dc0d6edaa6ab47e144d8ad22b7e53ffff4c96`，文件 SHA256 `e8e10d25aab345a7933ed8b39ce986a1a2fa502ed7968faa0d07818d1b1534b3`。
- 冻结清单 SHA256 `498d1ee9063100a48408adf8309700660831163e9899489d3aae901dc8242c54`。独立核验汇总 SHA256 `26fe595eb2ca7cb6fb0fd3a6159d5bdf3077c703a948030aede62915e2046534`。

## 复审范围

复查正式安装与应用矩阵，按源、锁、命令、真实进程终态和业务断言交叉核实。保留有相同输入与判据的既有收据，逐项复核差量。未切换冻结发行物，未重跑 29 次完整桌面派发。附表记录原包及同源补证，新增业务、失败重放、细项时长与条件以计划 §9 的具名记录为准。Windows 签收不代表 PLAN-1336 跨平台或里程碑通过。

## 冻结代码

runtime 和初期两组分别位于 `C:/Users/zhaop/.codex/worktrees/lang-1324-runtime/<仓库>` 与 `C:/Users/zhaop/.codex/worktrees/lang-1324/<仓库>`。标为“提交”的历史检出已不在 Git 清单，复核本地提交及基点、差异、对应业务收据和合入树。表中基点为本地主线与实施端的共同祖先。合入前快照 `85d1ef6895c9a3eb0f0b92215d1303adccaf5d975010ecb342b07f30fe6e6156`，28 仓共 205 个有效差异路径。另消费 AutoShell cd0d3a2 与 Notes 78d2b4a 的已验 Windows 输入，归 1336 管理。

| 仓库 | 检出 | 分支 | 基点 | 复审提交 | 差异文件 |
|---|---|---|---|---|---:|
| auto-ai | 提交 | codex/plan-1324-windows-auto-ai | `b6417a8418fcc75d0f0f25ff9705c4b2b5821b55` | `f1cac46ac74beea7da0c6ea9e7cdbbfeac65590b` | 1 |
| auto-blog | runtime | codex/plan-1324-windows-auto-blog | `bb0b5915f86a97b07872334719d11c6e381e3d58` | `de362710e5121d2f7a189f71c9d3a702fea19799` | 6 |
| auto-calendar | runtime | codex/plan-1324-windows-auto-calendar | `27318d5e8206d56f245eb06eae309234fb58c7f2` | `37d88a34f9f96bcd159c148b3b97c6bd6a3f1bb4` | 4 |
| auto-charts | runtime | codex/plan-1324-integrate-charts | `805258fff3bf2b659750c42c498acd1854caa4a1` | `b30693504e52907b9bc5d937b9adc1b62c9d039b` | 4 |
| auto-chat | 提交 | codex/plan-1324-dev | `3b433f53ff95ea19299236d27e1a88182c2c6cd6` | `7849a0a0410d3ff4415982d80be77499d8b3a266` | 3 |
| auto-coder | runtime | codex/plan-1324-windows-auto-coder | `367db8b54c1f06d8d9c568a0f36c9f08f8a4df48` | `0c7f62285688da2655e4e7c1d100cfaf33b6945c` | 2 |
| auto-database | 提交 | codex/plan-1324-windows-auto-database | `4074075c2d2141de5265c2eb41079df7799b8f03` | `45e33c042331683399b24095271a9a21b4d714f0` | 1 |
| auto-down | runtime | codex/plan-1324-windows-auto-down | `51331328cec483bc388aa8c61fc5ec00a14c9602` | `84f67df7be8546eaece576146506f46a5fa128b2` | 2 |
| auto-edit | 初期 | codex/plan-1324-editor-fidelity | `b46d85067da3876da9e35bf364d0ec35812f61cc` | `16fed8dfe28982948ed910a2b2e8fd73cdbf5d8e` | 3 |
| auto-explorer | 提交 | codex/plan-1324-windows-auto-explorer | `62152dea563087ea2522f3387a6751e47872bac6` | `47d26b49ebda806f83a6e63fabba76e8dec1f275` | 3 |
| auto-gen | runtime | codex/plan-1324-windows-auto-gen | `da146820067b56b850828d88f43fc507d61a0492` | `fe252723f4622089dc203a517c304eda8e659f32` | 4 |
| auto-get | runtime | codex/plan-1324-windows-auto-get | `e0f88ad0b1dd0e18290d97157be60ad343ef983d` | `0b49579e97f08d701b1271f3b40519bd17c5209c` | 6 |
| auto-lang | runtime | codex/plan-1324-windows-auto-lang | `4bddac4023f1eae4dd49b83914de3c21b5a2523b` | `5777161d19110b630a3b932d06200961d9da2334` | 13 |
| auto-launcher | runtime | codex/plan-1324-windows-auto-launcher | `92ff75c33267a1dd2ea4a49fd8826e844d8f2cf3` | `7d20c1e88695e70d51382507754e8831cdc14dcf` | 2 |
| auto-man | runtime | codex/plan-1324-windows-auto-man | `e7f219c98bd6554fa1e754a486fbe1914a7a3cad` | `4cac66cc62071e4084c5236ee8bec34e003dae7c` | 12 |
| auto-monitor | 提交 | codex/plan-1324-windows-auto-monitor | `5b3a43c1a439e7cd0ecc5c0c5e8c4df00767aca9` | `8472ea24a3526caa5a370ec5fe6e85cd6ff3b9f9` | 1 |
| auto-music | 提交 | codex/plan-1324-windows-auto-music | `60aa1a244a3176c6e861378281238e8a9d4c1688` | `34a1666ccaaedd6b57015fcbd2389e597d12a6f7` | 2 |
| auto-musk | 提交 | codex/plan-1324-windows-auto-musk | `ff1c8a4655922744fae6d77f0b879eb48f71d1e6` | `fc432952ed023e0b91d133d6bcf1cf06ee8f71a3` | 1 |
| auto-os | runtime | codex/plan-1324-windows-auto-os | `7aa8dc02cb011569d774ff64f1df426c8451b93d` | `9b901459d8072166856e05416e855e093a8f9303` | 19 |
| auto-os-config | 初期 | codex/plan-1324-config-backend | `2e1b8cda10a6f65c1381ab4ec5fab20ec37d830e` | `1bfcd8da180e9d5ffc67f05513af9aff43cba82c` | 14 |
| auto-paint | runtime | codex/plan-1324-windows-auto-paint | `bea698c920bb11c2076e38c54615402159c10d23` | `f1dc3513fb8ab55d67bc95832f555b71ce31ae03` | 2 |
| auto-photos | runtime | codex/plan-1324-windows-auto-photos | `d9b0b96bb6161eda4783b175b2e552945157d3cf` | `c15238564f1e08680213eaf57f3ed9ff053baf12` | 2 |
| auto-reader | 提交 | codex/plan-1324-reader-epub | `1bd2025e3cb71f556e4e92961fdb80175be67931` | `970d04edc2a0a5d2a693f5365220899ef5e5b00d` | 23 |
| auto-scape | runtime | codex/plan-1324-windows-auto-scape | `36686d59936b9bb50ebd7855bd72bfdd715be8b0` | `5ce4c9bb9d81f02c689452c6fa0f2fa885866d42` | 13 |
| auto-ui | runtime | codex/plan-1324-windows-auto-ui | `98da347711c4e25a4a281437b091c5ca70461d07` | `d3a4d21dda8aed702118c9d315f53e33e82e02ed` | 56 |
| auto-vscode | 提交 | codex/plan-1324-windows-auto-vscode | `fc4cb9d264ba928dd1d232df4ca709a7926db356` | `81040d5723504942ad8de62947fa5de414c616c9` | 2 |
| auto-weather | runtime | codex/plan-1324-windows-auto-weather | `d8952aa7d51cd7b5abf9598fc80fd4c91f182550` | `bdbc070de64ec1b2f6f75cd2c1938f2e78d38029` | 3 |
| auto-web | runtime | codex/plan-1324-windows-auto-web | `dab82d54870e0c04b171b0097cedf83ac28d5105` | `ca1fd8a26685c892901c377a2fdf955a97333ed1` | 1 |

原 Man 48c0008 已是交付端祖先。原 Lang 83aa3e9c42、9847f87d28 对应 faf1164f06、86ae24603b，patch-id 相同，cbe9701b36 的 SDK 准入由 31eae8dd54 合并后实现。UI 原 13 项中 5 项 patch-id 一致，工具选路、store 归属、签名、Todo 生成、清单 5 项分别核 ab4d193f、fb5f6571、d2fc90fd、4101231b、b09c4395。另 3 项分别核 host.rs 的 sys 导入、终端分派与 JSON 键序、d3a4d21d 的原设置测试。早期冲突分支不重复合入。

## 应用验收

| 行 | 入口 | 原核验源 | 首轮清单去重通过或另证 |
|---|---|---|---:|
| A02 | auto-musk | `fc432952ed02` | 4 |
| A03 | jade-garden | `84f67df7be85` | 4 |
| A04 | auto-term | `a6a554bbc18b` | 3 |
| A05 | 037-klondike | `55ee475ee96d` | 4 |
| A06 | 036-tetris | `7d6f83758dc4` | 4 |
| A07 | 038-minesweeper | `d73328bc766e` | 9 |
| A08 | 028-launcher | `92ff75c33267` | 4 |
| A09 | 039-syslog | `4b9448dd11a3` | 4 |
| A10 | jade-edit | `ec88a9b33d2b` | 4 |
| A11 | 011-calculator | `685888623f67` | 15 |
| A12 | 012-clock | `bb8684d01ce4` | 计时实窗 |
| A13 | 013-todo | `6333ada05566` | 4 |
| A14 | 014-weather | `44d3f7365315` | 4 |
| A15 | 015-notes | `78d2b4a77a9a` | Notes 三项 |
| A16 | 016-calendar | `511558437aa3` | 4 |
| A17 | 017-chat | `3b433f53ff95` | 2 |
| A18 | 018-book-reader | `1a43f34942fa` | 2 |
| A19 | 023-realworld | `de362710e512` | 3 |
| A20 | 030-video-player | `d42318bb279f` | 9 |
| A21 | 020-music-player | `34a1666ccaae` | 4 |
| A22 | 029-photo-gallery | `d9b0b96bb616` | 4 |
| A23 | 031-paint | `bea698c920bb` | 4 |
| A24 | 025-sys-monitor | `8472ea24a352` | 4 |
| A25 | 026-database | `45e33c042331` | 4 |
| A26 | 027-file-manager | `47d26b49ebda` | 4 |
| A27 | 024-charts | `008d8d5fb9fa` | 4 |
| A28 | os-config | `1afc7198ae9d` | 4 |
| A29 | auto-scape | `c53af8dcb403` | 4 |
| A30 | auto-get | `d601ef964c70` | 4 |

- AC-01 对照 OS-064、安装注册和 13 个外部消费者。A01 旧卡片按 A13 实际恢复，A10 与 AutoEdit 分开，A12 真实计时、A15 以 Notes 锁重试及重开单列。27 项 123 个具名用例，旧 pin、桌面 29 入口和额外 AutoEdit 各自核验。A25 保持只读。未将非活动图书格或实验路线记为通过。
- AC-02 追查到设置模块的原生注册、editField 及 OpRes。核实主题与策略重开、非法值保留原字段、坏配置和后端缺失拒绝。v12 的 DLL 与回环分别核验，缺代理日志时用相同模块集、真实分组与独立 daemon 响应核对。
- AC-03 对照 AutoEdit 8 份原始收据及关闭，AV、A2R 各两拓扑，每组合 5 项正向，另含路径拒绝及写入拒绝后重试。013 实际 R6 A、损坏 B 拒绝后 A、B、恢复 A 各从 4 到 5 并勾选读回。坏包退出 1，活动与 A 身份都未改变，A、B 各 3150 文件复核。
- AC-04 核 6 仓源锁、4 件候选、5750 个安装文件含 staging 标记、32 份归档、12 个安装与构建记录。安装、重装、v8 回退再恢复 v12 的 6 次 verify 及实际 auto.exe 均通过。旧路径负控 5/5。视频保留 D3D12 超时和 OpenGL 9/9，未声称 D3D12 首播通过。CLI、GUI、默认及全特性路径见计划 V-04。
- AC-05 复算 windows-audit.py，逐一核 5 个应用覆盖文件的 SHA 与父提交、启动器和日志的父会话、回收、重开及补测日志。图表在 b306935 的集成结果另验 6/6。增量与原安装包分别交接，保留原始哈希。联合门不得据此省去 Linux 和最终批量回归。

## 发现与处置

- 首轮 needs_fix。AV 集成目标重复定义 6 项，Web 库测同名函数 E0428。分别去重，保留两边全部不同断言。12 示例混合流在 017-chat 的非流入口报 source.unsupported，7dcc46a3 对已分类流解包 Future。保持 SSE 拒绝。原设置测试从历史分支恢复。AutoUI 首轮 24/25，修复后对应集成目标 13/13、恢复用例后 14/14。Web 2/2、Man 2/2、AutoAI 实际 ash 子进程单例 1/1。新增日常用例以 10 秒含子进程审核。仅符合用户指定条件的端到端另列。
- 检查全部有效差异的 git diff --check 与 17 处输出、延期及规避关键词。Reader 5 处属空字段注释，Scape 2 处为链接选项，Man 1 处为用户进度。UI 9 处含示例错误、证据开关内的记录、Linux 反例、注释和 Todo 标识。没有以默认回退或空断言代替业务。告警定位到实际新增行并追溯旧定义，track_input_text 及 Outcome.elapsed 在原主线已存在。保留依赖与既有警告。
- 仓库交付时核对合入树、相关锁与文档，保留独立 stash。SD-01 将 R6 A 及损坏 B 的保全判据写入 RC-UI-01，D-1015-UI-ADD 记录有界关闭。同步 M2 AutoUI 与路线进展，保留 M1、002 及历史限制。现有验收合同不扩大。
- 第二轮 needs_fix。比较 1324 语法与基点，只有规则名共享改变了 AGE package 身份。用同一编译器复原两条名称，生成的 GrammarProgram 与原包逐字段相等。5777161d19 增加原哈希复原和现哈希断言，保留解析正反例。rustfmt 单文件检查、原失败用例及 ace-source 1363/1363 通过，1 项原 ignore。新代码没有引入未处理的告警。
- 固定组按受影响的运行时、生成器、语法、源码、AV 与 A2X 选取。七组首次退出 1，含上述 AGE 身份失败、AV 在原 1800 秒时限退出 124。AV 真实通过 2087，供应库准备问题 23，计时失败 4，未终结 384。同一归档下按唯一 ID 复核，补齐供应库后原 27 项通过。补验中又有一次 1800 秒时限退出，保留当次 88 项通过终态。原组和八批重放逐一核实选择集、结果事件和子验证，原清单 2498/2498 均取得成功终态，无失败或缺终态遗留。分批耗时、命令和摘要见计划 §9。不能据此声称原组一次运行在时限内通过。Windows 不执行 Linux 或 WSL 用例。

## 结论

2026-12-12 · PLAN-1324 r2 · stage: review · review_scope: final · outcome: pass · next: merge

本次复审覆盖 AC-01～04 的 Windows 范围及 AC-05 的合入前核验。按表中候选以及 v12 原件和已注明增量签收。落主时逐仓核分支、合入结果树、旧锁备份和文档沉淀，回交 1336。共享代码若再次变化，按实际触面复验。此处不签发 M2 标签。
