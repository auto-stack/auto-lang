# PLAN-1324 Windows 应用验收交付

2026-12-12 · [归档计划 r2](../plans/archive/1324-m2-windows-app-acceptance.md) · [最终复审](../reviews/1324-m2-windows-app-acceptance-review.md) · [联合签收](../plans/archive/1336-m2-retirement-tail-and-joint-acceptance.md)

## 验收结果

Windows 按 v12 原安装包和逐项列明的增量签收。29 个桌面注册入口完成启动与退出，27 项共 123 个用例，Clock 和 Notes 另有实窗证据。A01 的已停用入口按 A13 恢复核验。AutoEdit 独立于 Jade Edit，四种部署组合均验证编辑、保存和重开。设置验证 DLL 与回环后端。Todo 013 验证 R6 A、损坏 B 拒绝、B 和恢复 A，已按 [RC-UI-01](../plans/reports/split-refactor-recovery-objects.md#rc-ui-01ui独立交付包) 关闭 D-1015-UI-ADD。视频以 OpenGL 通过 9/9，D3D12 首播超时仍保留。

AutoShell 真实命令、错误和关闭证据由 1336 T-02 提供。按 2026-12-13 的范围调整，1336 负责 Windows 三端诊断、完整四仓、批量回归和 M2 标签。Linux 全面支持、发行版构建和最终验证由 M3 另立计划承接。Windows v12 未更换。首轮语言固定组退出 1，AV 原组超时后按相同二进制和原始 ID 取并集 2498/2498，修正两处字段规则名称的测试后 ace-source 1363/1363。详情与原失败、复验命令和耗时见计划 §9。

## 交接件

保留目录为 `D:/autostack/plan-artifacts/plan-1324/`。原始清单 `freeze-v12.json` 的 SHA-256 为 `498d1ee9063100a48408adf8309700660831163e9899489d3aae901dc8242c54`。其中安装树 5750 项，构建和安装记录 12 项，源码 tar 32 件。原包的四项候选文件如下。

- `windows-1324-install-v12/candidate/ace-candidate.json`，619 字节，SHA-256 `d85dca64532f112510b7089f1309a0368e162f650839dac9cbbe7200562c548d`。
- `windows-1324-install-v12/candidate/auto-ui-tool.exe`，170002944 字节，SHA-256 `d207573581e5a15a6bf58710e4475a8dd95be113dd5f88f17beb679d345960a5`。
- `windows-1324-install-v12/candidate/auto.exe`，143906816 字节，SHA-256 `20e3591c98aaf3bad59006cae737a50f076e6b9edc20cfaacdaa319216179f53`。
- `windows-1324-install-v12/candidate/ui-desktop.exe`，151375360 字节，SHA-256 `307e18dda9ffbe72e3b8f908a88847261e8bc1fd9f20852289d92dd63b84f7b3`。

增量逐文件与入口摘要见 `windows-audit.json`（SHA-256 `26fe595eb2ca7cb6fb0fd3a6159d5bdf3077c703a948030aede62915e2046534`）及计划 §9。保留设置应用供 1336 复用。两份旧锁留在原仓 Git stash，AutoScape `f367d632e69a673ed6a90fe6794b4b6bf72d0c12`、AutoOS Config `05b8138471ad8ce162eda3cd5834d495171d905e`。早期桌面测试曾写入默认状态，保留原文件，后续隔离。Auto Code 生成的配置移入 `t04-cli-code-rs/reclaimed-default-settings.json`。

## 本地主线

按候选及交付树分别核验。28 仓的实际树均等于预演树，合入前后的未提交跟踪文件差异摘要相等。未推送远端。应用的发行 pin 及修复版本以计划和复审表为准。

| 仓库 | 主线 | 方式 | 落地提交 |
|---|---|---|---|
| auto-ai | main | 快进 | `f1cac46ac74beea7da0c6ea9e7cdbbfeac65590b` |
| auto-blog | main | 快进 | `de362710e5121d2f7a189f71c9d3a702fea19799` |
| auto-calendar | main | 快进 | `37d88a34f9f96bcd159c148b3b97c6bd6a3f1bb4` |
| auto-charts | main | 快进 | `b30693504e52907b9bc5d937b9adc1b62c9d039b` |
| auto-chat | main | 快进 | `7849a0a0410d3ff4415982d80be77499d8b3a266` |
| auto-coder | master | 快进 | `0c7f62285688da2655e4e7c1d100cfaf33b6945c` |
| auto-database | main | 快进 | `45e33c042331683399b24095271a9a21b4d714f0` |
| auto-down | master | 快进 | `84f67df7be8546eaece576146506f46a5fa128b2` |
| auto-edit | main | 快进 | `16fed8dfe28982948ed910a2b2e8fd73cdbf5d8e` |
| auto-explorer | main | 合并 | `885fdfc79979a0763d7960fe876a78bbed68f9a9` |
| auto-gen | master | 快进 | `fe252723f4622089dc203a517c304eda8e659f32` |
| auto-get | main | 快进 | `0b49579e97f08d701b1271f3b40519bd17c5209c` |
| auto-lang | master | 合并 | `70c2b6c0fc9a29ccd9192c122f3ce7766213978d` |
| auto-launcher | main | 快进 | `7d20c1e88695e70d51382507754e8831cdc14dcf` |
| auto-man | master | 快进 | `4cac66cc62071e4084c5236ee8bec34e003dae7c` |
| auto-monitor | main | 快进 | `8472ea24a3526caa5a370ec5fe6e85cd6ff3b9f9` |
| auto-music | main | 快进 | `34a1666ccaaedd6b57015fcbd2389e597d12a6f7` |
| auto-musk | main | 合并 | `52a442dfb2aa94939f4fc5678c7e8b8217f3e3f8` |
| auto-os | main | 快进 | `9b901459d8072166856e05416e855e093a8f9303` |
| auto-os-config | main | 快进 | `1bfcd8da180e9d5ffc67f05513af9aff43cba82c` |
| auto-paint | main | 快进 | `f1dc3513fb8ab55d67bc95832f555b71ce31ae03` |
| auto-photos | main | 快进 | `c15238564f1e08680213eaf57f3ed9ff053baf12` |
| auto-reader | main | 快进 | `970d04edc2a0a5d2a693f5365220899ef5e5b00d` |
| auto-scape | main | 快进 | `5ce4c9bb9d81f02c689452c6fa0f2fa885866d42` |
| auto-ui | master | 合并 | `073c6f3be990ff0728d040ab3dbaa98008d92557` |
| auto-vscode | master | 快进 | `81040d5723504942ad8de62947fa5de414c616c9` |
| auto-weather | main | 快进 | `bdbc070de64ec1b2f6f75cd2c1938f2e78d38029` |
| auto-web | master | 快进 | `ca1fd8a26685c892901c377a2fdf955a97333ed1` |

## 清理核对

25 处工作树登记已清除，另移除 166,382,452,519 字节临时文件，冻结原件 5,798 项校验通过。保留 1336 依赖与用户状态备份。自动审批拒绝后仍保留 review1324、两条早期移植分支及两个空组目录，详见归档计划 §9。A29 早期验收的孤立下载服务已核实身份并关闭。
