---
plan_id: PLAN-1336
status: archived
feature_name: m2-retirement-tail-and-joint-acceptance
author: []
created_at: 2026-12-11
updated_at: 2026-12-13
plan_revision: 5
supersedes_spec_components: [repository-boundaries/web-four-repository-delivery, auto-test-case/fixed-regression-baseline-and-ownership]
new_spec_components: [auto-man/cli/windows-run-renderers]
touched_goals: [v0.6-M2]
affects: [web-delivery-controls, generated-delivery-controls, ace-m2-build, case-av-language-parity, case-ac-language-parity, case-a2r-language-parity, auto-shell]
current_step: 6
total_steps: 6
---

# [PLAN-1336] M2 旧链尾项与 Windows ACE/AGE 联合签收

## 0. 变更摘要

2026-12-11 r1。承接本次 M2 核查。T-01 迁移仍指向已删除 crate 的验收夹具和运行入口，T-02 迁移 AutoShell GUI 的旧 VM 启动链，T-03 补同源三路线证据，T-04～T-06 接 Windows 和 Linux 的产品与安装收据，独立复核后签收。

2026-12-11 r2。用户指定 AutoShell GUI 一律先迁到 `auto run -r av`，并为 `-r vm` 与 `-r rust` 的删除设独立通过条件。T-02 启动实施。

2026-12-12 r3。补充 [1337 r2](1337-m2-test-discovery-and-regression-closure.md#corpus-baseline) 的交接条件。T-01/02 和平台验收照常推进，T-03 可先执行定位与基线检查。主要功能改动落主后开展 1337，接收结论后完成 T-03 最终签收和 T-04 批量回归。保留原 1068 范围、已完成的 T-02 与全部既有收据。

2026-12-13 r4。用户收窄本轮签收平台为 Windows。Linux 桌面、发行与安装态归 M3 新计划，现有计划不再要求这些验证。保留三后端、四仓、Windows 产品、旧选项退役和主线回归要求。

2026-12-13 r5。用户批准 24 项 pilot 验收迁移。旧引擎和旧 Rust 格式重新生成退役，原输入、金样与负控保留，显式运行 13 AV、9 A2R 和 2 份 C ABI 快照。主线全量与显式验收共同签收。

## 1. 目标

正式发行入口、构建依赖和有效验收链均可在旧引擎已删的环境工作。各适用下游按 ACE/AGE 已承诺入口基本可用。AV、AC、A2R 的版本公共能力在同源检查中满足同一行为合同。联合候选所有门通过后才建立 `v0.6-M2`。

## 2. 架构方案

复用 ACE/AGE 正式入口、AutoShell 的 AV 引擎与原生 `ash-server` 后端、四仓验收器和各产品现有入口。以 985/986/987、1068、1274/1275、1320 的正式合同与原义务定义分母。[1324](1324-m2-windows-app-acceptance.md#8-执行步骤) 接收 AutoShell GUI 的实际安装收据并负责 Windows 逐 App 核销，[OS-062](../../../../auto-os/docs/plans/archive/062-linux-native-rqhost-admission.md) 与发行版 001 的 Linux 验证均由 M3 新立计划。

## 3. 技术栈

Windows 正式 SDK/安装件、NixOS + COSMIC/Wayland、AutoLang 固定组与 AutoDown 同源语料、AutoShell GUI、Cargo、AutoMan、AutoUI、AutoWeb 和发布清单。

## 4. 需求分析与背景调查

- [v0.6-M2 关口](../../roadmap-v0.6.md#v06-m2-tag-gate)、[ACE M2 路线](../../design/strategy/ace-m2-delivery-roadmap.md#ace-m2-delivered-and-next)、[Design 55 §16.4a](../../design/55-ace-m2-complete-language-and-product-replacement.md#windows-m2-retirement-followup) 和 [全局总览](../../specs/overview.md) 定义版本范围。旧引擎技术基线见 [1320](1320-autoui-ace-frontend-and-core-deletion.md#验证记录)，原支持格见 [1274](1274-windows-ace-cli-legacy-retirement.md) 与 [1275](1275-windows-ace-ui-vue-retirement.md)。
- 2026-12-11 核查的 AutoLang `master@e2662b4fe3` 中，22 份 `test/fixtures/**/Cargo.toml` 声明已删除的旧 crate。`scripts/test-governance/four_repository.py::run` 实际构建 `test/fixtures/modularity/lang-web-e2e`。`cargo metadata --locked --offline --format-version 1 --manifest-path test/fixtures/modularity/lang-web-e2e/Cargo.toml` 已复现缺少 `crates/auto-lang-core/Cargo.toml`。四仓固定组中的源码准入负控和四仓真实执行分别取证。
- AutoShell `main@b337962` 的脚本引擎默认 AV。`ash-gui/ash-gui-auto/{run_vm.ps1,run_vm.sh,tests/conftest.py,README.md}` 仍有真实 `auto run -r vm` 调用或用户入口说明。盘点 `pac.at`、后端形态及正式分发引用，按发行支持合同迁移。
- [1068](1068-ace-m2b-three-backend-parity-and-aac-proof.md) 和 [冻结能力矩阵](../../specs/ace-migration/m2-three-backend-parity.md) 已有历史三路线实证。ACE Linux 标准库/语言/FFI、AGE AG-031、Wayland 153 按可追溯身份复用。批量收据仍止于 1255，最终主线须实际复跑。
- 用户已授权登记两处尾项、三路线验收及最终打标条件。r2 授权实施 AutoShell GUI 的 AV 入口迁移，并规定旧渲染选项在对应矩阵通过后才删除。实施按 T-01/T-02 文件归属进行，本轮优先 Windows，共享文件同一时间只由其负责计划写入。

## 5. 详细设计

<a id="m2-retirement-fixtures"></a>

### T-01 失效夹具与四仓入口

AutoLang 的测试与交付维护者负责。冻结 22 份清单的原路径、工作区/脚本入口、用例与断言。现役夹具接正式 ACE/AGE SDK、Cargo 包和实际宿主，继承测试的业务与反例判据。已有等价替代的历史夹具经入口与断言对账后从当前版本删除，历史内容可在 Git 中追溯。对 `scripts/web-four-repository.py`、`scripts/test-governance/four_repository.py` 及旧三仓入口的可达性逐项核对。交付收据逐项列出迁移、等价覆盖或删除依据，并记录所有现役引用扫描及运行结果。

<a id="m2-autoshell-gui"></a>

### T-02 AutoShell GUI

AutoShell GUI 维护者负责 `ash-gui/ash-gui-auto` 的启动脚本、清单、测试和用户入口。Windows/Bash 启动器与 GUI 测试明确执行 `auto run -r av`，装入真实 `ash-server`。沿用已有脚本文件名，方便现有调用者进入 AV。在 Windows 正式入口验证默认启动、真实命令输出与退出码、历史或补全、关闭回收。正式提供 merged、split 或 Web 的入口各按其合同验证。保留开机脚本参数传播、会话隔离和缺后端诊断。旧选项在退役条件满足前保持当前分派或退役诊断。最终版本验证旧选项具名拒绝或作为未知选项拒绝，且无旧执行回退。把命令、候选 SHA、实际引擎和后端、业务及回收收据交 1324 T-04，适用 Linux 格交 OS-062/Autonix 发行清单。

### T-04 两个旧渲染选项的删除条件

AutoMan CLI owner 按两个入口各自交付。`-r av` 的受支持 UI 应用须全部从正式候选通过实际启动和基本业务，之后才从公开 CLI 中删除 `-r vm`。`-r rust` 为历史 Rust 渲染入口；ACE A2R 使用 `-r rs`。`-r rs` 的受支持应用须全部通过实际生成、冷编译、启动和基本业务，之后才删除 `-r rust`。每次删除前保留受支持的入口和已有诊断，删除后复验公开帮助、旧参数受控失败及新入口无回归。`api: "rust"` 与 `--server rust` 各按自己的后端合同。

<a id="m2-same-source-parity"></a>

### T-03 三路线与 T-04 联合候选

以 1068 原 required 范围为分母，冻结 Case ID、Auto 源及输入摘要、依赖和工具身份、支持平台/模式、公开入口和独立预期。每个共同必做格在 AV、真 AC 产物、真 A2R Rust 产物上分别运行。核对语言值与副作用、标准库/FFI、异步取消、桌面/AGE 事件与状态、适用的持久化/失败回滚及关闭回收。AC/A2R 的目标产物与实际执行路径必须可追溯。依原合同接受已批准的调度、平台或宿主边界，逐项列出理由与所用判据。共同适用格要求实际通过，失败、跳过、未运行和缺证逐项列出，按所属计划闭合。提交、输入、配置或断言有变化时复验受影响格。

1337 交回旧 VM 义务的现役映射、AC 排除与跳过的依据、诊断差异及 D-1145-04 的判定。逐项映射到 1068 的支持范围。对共同必做格核原业务断言、错误种类、阶段与可观察副作用，尤其是首次及重复 `.move`。各后端分别满足互相矛盾的预期时，保留阻塞，直至修复或取得明确范围裁定。A2PY 作差异参照，A2C 按既有 ABI 和适用平台义务验收。M3-A 扩展和 runner 优化独立安排。

共同候选固定各仓提交、App gitlink、锁文件、工具/安装件摘要、公开入口记录与验收矩阵。Windows 接 1324 完整逐格收据。UI-180 提供同指纹双轨对照。正式发布入口、旧路径拒绝、失效夹具迁移与版本恢复均需同版证据。Windows 的 `cargo t all` 使用主检出单实例，排除 Linux/WSL，M3 全面支持后另立计划核验。

### 规范增量

- SD-01（AC-01）由现役仓外验收入口与交付合同 owner 更新相应规范。记录夹具原依赖、ACE/AGE 正式替代依赖、实际运行入口和原断言保留情况。
- SD-02（AC-02）更新 `auto-shell/ash-gui/ash-gui-auto/README.md` 与该仓采用的正式启动说明。把旧 VM 启动和测试改为受支持的 ACE/AGE 入口，并写明实际后端及支持的部署形态。
- 三路线公共能力以既有规范为准。T-03～T-06 补交付收据与路线状态，语义或支持范围变更交原 owner 复核。

## 6. 测试设计

| 用例 | 正式入口与判据 | 对应 |
|---|---|---|
| V-01 | 对每个现役迁移夹具跑 `cargo metadata --locked --offline` 与原构建/业务检查。运行 `cargo t web-delivery-controls generated-delivery-controls` 及 `python scripts/web-four-repository.py --out <new-output-dir>`。核 `lang_web_e2e.run_exit=0`、真实测试数、四仓 owner 腿和结果身份。沿用错误依赖/错误身份与子失败传播负控。 | AC-01 |
| V-02 | 正式安装 SDK，从 `auto run -r av` 的 GUI 启动器及测试 harness 运行真实 shell 后端操作，核 stdout/stderr、退出码、状态和关闭；用缺 DLL／服务、错误路径及显式旧 VM 请求验证诊断和退出。 | AC-02 |
| V-03 | 在支持的平台运行 `cargo t case-av-language-parity case-ac-language-parity case-a2r-language-parity` 和所涉 `case-ac-native`、`ace-native`、`ace-a2x` 及实际共享库/宿主/AGE 产品门。现有语料覆盖不到的承诺由原真实 App/独立原生入口补证。接收 1337 AC-05～07，按 Case ID、检查 ID、源与预期摘要比对所选集合及三端真实终态。用错提交、少一条必做检查或将跳过计作通过的收据均拒收。 | AC-03 |
| V-04 | 正式候选的 Windows 逐格、安装与恢复、两项旧渲染选项删除前后的检查及主检出单实例 `cargo t all`。记录子进程实跑终态、环境排除和已批准差异，最终覆盖采用的提交。 | AC-04、AC-05 |

起草时仅复现 V-01 的旧依赖失败。执行中的分项结果见 §9，最终结论以同版联合候选为准。

## 7. 验收标准

- **AC-01（work）**：22 份命中逐文件对账，迁移后的现役入口可干净解析、构建和执行，旧 crate 活跃依赖零命中。四仓真实入口含 `lang-web-e2e` 的所有适用检查通过，原业务与负控均有可核证据。
- **AC-02（work）**：AutoShell GUI 默认启动、测试和文档已迁移。无旧 SDK 的正式安装上，各承诺拓扑连接真实后端，业务、退出回收与错误负控通过，1324 T-04 接收 Windows 结果。
- **AC-03（work/review）**：所选三端共同 required 格全部以同源和独立预期通过。每格有后端实际执行、版本、输入、预期、实际输出和终态；报告具名保留原适用边界。已对账 1337 的适用结论，必做格无未决语义冲突、未解失败或缺证。
- **AC-04（work/review）**：同版 Windows ACE/AGE App 启动、业务、安装、故障恢复、旧链负控和批量回归齐备。候选清单、依赖和交付物可复核。AV 全部适用格通过才删除 `-r vm`，`-r rs` 全部适用格通过才删除 `-r rust`。正式必做格无未解失败。
- **AC-05（review/merge）**：独立复核 AC-01～04、版本签章和落地主线身份，验明最终清单全部通过后归档并在已签收提交建立 `v0.6-M2`。

## 8. 执行步骤

- [✅] **T-01（work）** AutoLang 测试与交付维护者迁移失效夹具及现役四仓/三仓入口，验证 V-01，关闭 AC-01。可与 T-02 和平台准备并行。
- [✅] **T-02（work）** AutoShell GUI 维护者把正式启动脚本与 GUI 测试改为 `auto run -r av`，同步文档并验证 V-02，交 1324 T-04，关闭 AC-02。
- [✅] **T-03（work）** 三端维护者先核基线、定位和修复。接收 1337 交付并冻结共享改动后，按 V-03 复验受影响格，逐项确认同版有效证据，关闭 AC-03。
- [✅] **T-04（work）** 汇合 T-01～03、1337 的修复与复验清单、1324 正式 Windows 收据与 UI-180 双轨对照，按各自 AV／A2R 矩阵通过结果执行旧渲染选项删除，重放失效证据并在最终主线完成 V-04，关闭 AC-04。
- [✅] **T-05（review，依赖 T-04）** 独立复核最终候选、实际执行证据、适用范围和遗留项，绑定提交、锁、安装件哈希与 AC-01～05。
- [✅] **T-06（merge，依赖 T-05）** 核实交付落主、更新路线和台账、归档。仅在同一最终候选全部关口通过后建立 `v0.6-M2` 并回读标签目标。

实施使用 `C:/Users/zhaop/.codex/worktrees/lang-1336` 同组专属工作树，各修改仓分支使用 `codex/plan-1336-dev`。T-02 已创建 `auto-shell` 和 `auto-ui`，T-01 开工时补 `auto-lang`。验证材料归 `D:/autostack/plan-artifacts/plan-1336/`，Windows 批量回归按仓规在主检出单实例执行。

## 9. 复审记录

2026-12-13 · T-04 / V-04 待执行。用户指定将 PLAN-1010（归档 bc1f92ab6f）触发的 Windows 批量回归并入本步。首次预构建 36 组期间主线文档提交改变了 HEAD，实际运行 0 组。[批量记录](../.last-batch-regression.json)保留覆盖点 3f9a9926f3。最终主线按 V-04 重新准备并单实例执行 `cargo t all`，按实际结果更新收据，Windows 排除 Linux/WSL。

2026-12-11 · `stage: new` · `PLAN-1336 r1` · `outcome: pass` · `next: work`。批准依据为本次用户要求及 §4 的已复现事实。T-01/T-02 可先行，最终候选须消费 §8 的已验证产品与平台收据。

2026-12-11 · `stage: new` · `PLAN-1336 r2` · `outcome: pass` · `next: work T-02`。按用户指令先切 AutoShell GUI 到 AV，再按两个 UI 矩阵分别起算旧选项删除。AutoMan `master@e7f219c` 的 Windows `vm` 保留具名退役诊断，公开 `rs` 实现在 1324 的 AutoMan 候选 `48c0008`，随正式交付消费。

### 2026-12-11 · T-02 工作记录

- AutoShell `c99530755ac14583e3c567afc0d0c63851cd3eb3` 已在专用工作树把 PowerShell、Bash 和 pytest GUI harness 改为 `auto run -r av`。沿用脚本原文件名。后续提交 `58294afbf8694fde240617248782187b2be4475f` 保留 Bash 的相对 `AUTO_BIN` 路径，隔离探针已核对。脚本校验通过。隔离参数探针核对了 `run -r av`、真实项目工作目录、PowerShell 开机脚本变量、Bash 参数转发及子进程退出码，分别用时 0.655s 和 0.247s。pytest 收集原套件 138 项，收集 0.31s，未计运行通过。
- Windows 实跑 `python -B -m pytest -p no:cacheprovider -q -s ash-gui/ash-gui-auto/tests/test_smoke.py::test_mcp_server_responds`。1324 正式安装候选 `rs-route-desktop-external-backend-1324` 的 `auto.exe` SHA-256 `562c3079ec3c4ebd427f2d4ff554f275567ddf0c3d0fdf256b3b60aa7d069355`；工具 SHA-256 `e62ff1b29761679aa486c65d33a283b5c9b8b505dc57bb67653c7d555ac6595b`。确认 `engine=ace`、`topology=merged` 并识别 `ash-server`。旧候选的 `extract_quoted_toml_path` 在 Cargo 清单 description 的长破折号上发生 UTF-8 字节切片 panic，工具退出 101，公开入口退出 1。pytest 为 1 项启动错误，未到窗口/MCP，墙钟 93.331s。用同候选执行旧 `-r vm` 得到具名 `ace.ui/vm-retired`，退出 1。
- AutoUI `ce9a98ea13ac615c97b8ea7b328520d3b7faf238` 以字节比较扫描 `path` 并在现有清单重写用例增加含长破折号的 description。提取实际生产函数，用 AutoShell 清单行和有效 `path` 对照复验。旧实现重现 rc=101，准备 0.744s、测试 0.350s，新实现 rc=0，准备 0.287s、测试 0.097s。原始结果位于 `plan-artifacts/plan-1336/focused-verification.json`。
- 源码与定向控制已提交，仍待以重建的同版 AutoUI 工具与准备好的 `ash-server` 运行真实 GUI、命令操作及回收后续验收。两仓的 `codex/plan-1336-dev` 保留。T-02 继续开放，进度保持 0/6。
### 2026-12-12 · T-02 Windows 交接与 T-01 开工

用户已指定本会话按依赖顺序接续两计划。1336 T-02 的 Windows 结果先交 1324 T-04，1324 归档后的 Windows 清单再交 1336 T-04。OS-062 实施树 D:/autostack/.wt/os-062/auto-os 的计划为 executing 4/13，主检出为旧草稿。Autonix 001 路线记录 5/10，未取得同版安装、启动、更新回退收据。1329、AutoUI 181–185 已见归档，未据此推断下游通过。Windows 不运行 Linux/WSL。

AutoShell 58294af → **c7f164a6f6ec59b5a28b7762b30778cf528992e5**，沿用 lang-1336/auto-shell。已逐字节对照实际消费的入口、前端、测试、后端源码及清单和锁。独立外部消费根 plan-artifacts/plan-1336/candidate，target 同 scope，cargo build --offline --locked 为 dev，原始依赖构建 114s，最后增量 4.31s。Cargo.lock SHA256 ff76bcc01e4cb5bf3b875f9729cee030af8344738b7b724ce016aa5b0b8fe221，ash_server.dll f5d32341e251aae3a2b117b5fc75bbd542f859047f7f7beb2dcd667b116bed1e。正式安装身份见 [1324 v7](1324-m2-windows-app-acceptance.md#windows-shell-v7)。

- 受检 Store 订阅同一 worker 的 command_progress，按 block_id 匹配，保留 HTTP SSE。ToolEntry 去掉真实返回缺失的 usage。初跑 POST 遇推导、Unit 和 Str 所有权错误，逐轮由 1324 修复。Windows 外部命令继承宿主输入管道时，Python 脚本首行直到关窗才执行，延长至 38s 仍失败。独立命令现使用已有 Both 通道并给 stdin 发送 EOF。管线保留原始 stdout 串接。显式 python.exe 的 PATH 查找、带空格开机脚本和参数均实测。
- cargo test --locked --offline --no-run 3.383s，随后串行测试 2.109s，11 单测、5 HTTP 防护、7 引擎用例均通过，0 忽略。新增 progress::tests::streamed_result_replaces_chunks_and_isolated_failure_preserves_exit 随整个单测进程 <0.01s，覆盖分块、整包去重、切命令清空、失败码及取消。上游 auto-shell 首构仍有既存 warnings，未授最终健康检查。
- 在 v7 以 python -B -m pytest -p no:cacheprovider 执行 test_smoke、test_command_exec、test_command_lifecycle、test_boot_script。默认 17 通过、3 条件排除，43.145s，pytest 42.75s 含启动 3.54s、回收 0.24s。开机轮 2 通过、1 条件排除，pytest 5.31s 含启动 5.06s、回收 0.19s。两轮并集 19 项，打开 OS 窗口的 CMD-12 原跳过。pytest 进程树强制清理与下列正常关闭分开计。
- 正式 run_vm.ps1 + v7，MCP 实窗独立轮。accept-boot 5.601s，start space.ash 的两行输出含 arg-is-hello。accept-stream 8.360s，先 Running + out-1336，后 err-1336、Failed、av exit 7，History 读回。accept-multi 10.877s 为手工集成连跑，Alpha 重跑两块、Beta 第三块，删除、清屏。accept-cancel 7.485s，真实持续输出按 Stop 至 Cancelled。四个隔离 HOME 的历史为 1/1/3/1 条且互不混入，入口 trace 均 completed，逐次向自有窗发 WM_CLOSE 后 exit 0，进程和监听端口释放。缺 DLL、错误 CLI、旧 vm 均 rc=1，对应 1.102/0.351/0.080s，旧入口 ace.ui/vm-retired。原始材料在同 scope 的 accept-*、av31/32。
- Vue 最初无法解析 command_list，迁回同源 ShellStore 后生成通过。旧 JSON 客户端把 SSE 误生成为未定义 Future/Stream，HTTP /api/stream 仍由服务端独立提供。清洁 auto gen 1.989s，npm run build 通过，Vite 1.14s，浏览器曾在重跑按钮报 unknown operation view-event，1324 修复后 Chromium + 真实 ash-server / Vite 2.272s，执行 echo Browser1336、输出、exit 0、重跑第二块和历史读回均过。详见 web13、vue-build4.log、web14.log。Linux 未执行。src/rich 为旧组件迁移参考，现役结构化输出为文本，未核销原表格增强、AI 抽屉和完整键盘交互。未把 138 项收集数计入通过。T-02 仍开放。

T-01 同组补齐 auto-lang@9badc775a4 (codex/plan-1336-dev)、AutoUI 原分支 ce9a98ea、只读兄弟 auto-down@6cdc263、auto-man@e7f219c、auto-web@dab82d5。fixtures-22.json 记录原清单、缺失依赖、源 SHA256 与 290 个静态 test 标记（含条件项，非执行数）。lang-web-e2e 单项占 162 个，原四仓脚本实际执行该工程。后续逐项对账。

### T-01 · 外部消费夹具阶段验证（2026-12-12）

AutoLang 2e23f670c5。独立 workspace 各自锁定，在 plan-1336/fixture-target 逐一 cargo metadata --locked --offline --format-version 1、cargo test --no-run 后实跑。各自 normal/build 依赖树未见旧内核或 UI 污染。新建锁首次选中缓存缺失的 system-configuration 0.8.0，改按根锁选择，UI 按同组 AutoUI 锁选择。

- language-sdk-consumer 从单体内核改用 ACE 解析、公开 AV 控制台、MIR 降低、ABC 编解码校验与执行和 A2R 文件集。初次 2/5，main 需要明确返回类型。补 void / int 后 5/5，无忽略，核 add(2,40) 和 6*7 实际输出 42、真实文件生成 main 和 sdk-trans、拒绝 msg、普通语言解析。冷 build 136s，修后测试编译 5.219–5.241s，最终运行 0.918s（用例 0.18s）。
- diagnostics-consumer 经 auto-diagnostics::error 导入 LexError 和 Pos。原五组 5/5，无忽略，编译 9.066s、运行 0.210s。three-repository-consumer 原管理规则与协议往返通过，SDK 首轮漏返回类型。修复后 3/3 无忽略，编译 2.512s、运行 0.294s。three-repository-fixture.py selftest 及 run --phase ace --require-complete 各通过，后者 metadata/唯一依赖树/实跑共 3 项，证据 three-ace.json。旧 832 各阶段保留其当时的安装与来源判据。
- host-assembly-consumer 原 5 种独立进程均实跑。首轮中立和 lang 两项成功，UI 依赖 gpu-allocator 与 wgpu-hal 所选 Windows API 身份不同，第二轮缺 UI 的 iced_widget、iced_wgpu 工作区补丁。锁与补丁对齐后，最终三次 build 4.814/3.999/55.637s，纯宿主 absent 0.010s、lang absent 0.009s、ui default 0.020s、ui explicit 0.016s、ui thread-exit 0.016s。前四项退出 0，最后一项按原合同输出 ok 并退出 23。v01a/b/c-host 日志保留，最终准备等待 269.058s。上游原有编译警告仍待复核。

### T-02 · NixOS 首次原生构建（2026-12-12）

实际访问授权客体，COSMIC/Wayland 已活动，仅见一块已使用的系统盘。客体保留的 Autonix 001 候选副本进度 5/10，OS-062 工作树 4/13。未改系统、未改现有桌面或安装盘。Linux 伴随材料放在该用户 ~/plan-artifacts/plan-1336 下，已登记。AutoShell a317629 将通用 Tokio、Serde、Axum 从 Windows 条件中移出。cargo vendor --versioned-dirs --locked 离线供料，首轮压缩误滤 cc/src/target 源码，被 Cargo 校验拒绝，补全原始包文件后 cargo metadata 和 cargo build --locked --offline 成功。原生 rustc/Cargo 1.95.0、OpenSSL 3.6.5，构建 288s，libash_server.so SHA256 b1ec14fcd976c925d6999ef4855e916cb70be209c015e61717058fc31fa23419。v7 对应五仓归档已传输核验，构建 Linux CLI 与 AutoUI 工具。尚未核销 GUI 或联合 Linux 关口。

### T-02 · Linux NixOS/COSMIC 开发态实窗（2026-12-12）

原生环境同上。AutoShell cd0d3a2 修复 sh 带脚本被误作交互终端，保留无参数与交互模式。ash-c 锁定离线编译 18s，库测试 12/12，Linux 直连 http-c 实测 echo、Python3 子进程 stdout Running → stderr Failed/7、历史及释放 1.241s，报告 f32fc02c78a57f85b26f1be24191d04e3b7f14ba8e8a927d7d547570b83f053d。缺 CLI 和缺 so 分别退出 1。CLI 首次 rustc SIGSEGV 加栈后报 20 项编译错误，AutoMan afbc917 修复平台依赖和 ace_value_repr，栈 64MiB 单工 cargo build --offline --locked -p auto --bin auto 23s。隔离 HOME 首轮默认索引无法获取，以原索引 1d34e1d7d8de16eb18358e5bca501d931b2c6469 的 Git bundle 独立克隆。AutoUI 首次实跑因注册目标硬编码 Windows 被 UI980 拒绝，从 v7 合入 af9203fb 后 680fa33b 两处使用 host_rust_target，重编 72s。SHA256 分别为 auto 2b1f75d8348bcaac9e734d4d2878db83d4e85b97c5a81e761b0e81e809066014、auto-ui-tool 2ca14a088a0b2d7b31f41b8ae01cf74ded48db98d02ba88d9d0732714a262a89、libash_server.so a8ae9c89794f188c9170461cde1d93548a2a2fb5df3bdb10f3e367f81afdf0d7。

run_vm.sh → auto run -r av，实查 /proc 映射、每轮一个新窗。gui-e 启动 1.071s，总计 5.674s，PID 338170，echo/0、流式输出/7、历史回取。gui-g 带空格 .ash 与参数 hello，PID 338495，3.033s，Success/0。均 COSMIC 关窗后退出 0，SID 无残留且端口已释放。receipt.json SHA256 分别 6a11a1c13610635b5a4638ee11dbb3046afa8e43b7734db30af9760e69b1d10e 和 a489b6dc50d37a82a84378f6a7a9abd579cc7fd7966c713892aac9ee6da42208。早期 gui-d、f 探针进程组或窗口枚举时序错误，按实际会话清理残留 PID 337959、338320，改验 SID 并等合成器可见。Linux 显式 -r vm 仍按原 split 分派，生成后端报 Module not found: types，未命中 Windows 专属 vm-retired。按 r2 保留分派，最终拒绝负控未通过。以上不替代安装态、OS-062 或 Autonix 001。

### T-04 · Linux 发行依赖核对（2026-12-12）

本机 E:/AutoOS/src/auto-os-distro 主线 48e7b77 的 001 仍为 5/10，VMware 活动机使用 79e1435 介质，既有系统盘不重装。OS-062 的独立打包树 14c8953 与客体 flake-candidate-uOCa2T 的 apps.nix 哈希相同，6d6ae4911a7a756c4d7e6b46142b30ea9b2b70ca679c8f2a2087028b33a9ecb2。固定应用归档 b40a556cd13e419d3f416faef8110e1341877d6c4087050dcb81ea6dc0c0add0 在 Nix store 实测相符。原 final-source-build 日志中 Counter 缺 ../../../packages/themes，Notes 显式 CARGO_TARGET_DIR 未建立。已有另一份 Nix store launcher 指向 os062-notes 开发闭包，不能计入同版安装。独立 C:/Users/zhaop/.codex/worktrees/lang-1336/auto-os-distro，codex/plan-1336-dev 基于 14c8953，修正该发行依赖并在客体独立目录离线重放。未改 OS-062 工作树或活动系统。

### 2026-12-12 · Windows 复验与发行包进展

- AutoShell cd0d3a2 复核。在既有候选根用 cargo build --offline --locked 8.20s，ash_server.dll 与消费副本同哈希 86a42959e006db58f9167f14a7c370ead83db402e6ab6bfd50b43d0099ca5c79。准备等待 596.203s。cargo test --locked --offline --no-run 3.702s、-- --test-threads=1 2.582s，12+5+7 全过。v7 的四次 run_vm.ps1 都实见 loaded、merged、completed，正常关窗和监听端口释放。recheck-stream 9.228s 先 stdout Running 后 stderr Failed/7，recheck-boot 6.505s 复验带空格脚本和参数，recheck-multi 12.852s、recheck-cancel 10.328s 复验删除重跑和阻止子进程（PID 51208 不再存活），历史各 1/1/3/1 条无串扰。后两项为集成复跑时长，不报 ≤10s。缺 DLL、错误 CLI、显式 vm 各具名退出 1，1.603/0.452/0.098s。pytest 默认 17 通过 3 条件排除/49.94s（含存量 CMD-06 用时 15.19s），开机轮 2 通过 1 排除/5.35s。web15 重建后端 exe e77451bcc3a1d3f5b6a16fec6efdc02367f2be324832e91e1f526053d6c61b07，浏览器复跑 echo、exit 0、重跑、History 4.563s。
- 发行树 9febe6d。NixOS 实机恢复 Counter 缺失的相对主题依赖，使用固定归档内 auto-ui/packages/themes；两包在生成前建立 target。nix build --offline --no-write-lock-file --no-link --max-jobs 1 --cores 2 --keep-going 三包退出 0，749.423s，外部依赖身份与锁分别 784/788 项完全一致，rqhost 为同源已有 store 产物。nix-a.log SHA256 db37e8c8d0d60faf71fcf3a706b416e41d2a41ef8ee342625bb33c6e39a380fa。/nix/store 下 k4hnb8jaxvrdyh1rl5hwidkvx6i64d27-autonix-counter-1.0.0、a7bjxhhk8q51f2zpmril9izy3rp2d989-autonix-notes-1.0.0、gjicagczbmlglwpjk88dbpnyyzxqnd6a-autonix-rqhost-0.1.0。dist01-* 按 .desktop 实际 Exec 以独立的 HOME、XDG、数据根和端点启动。Counter independent/rq 为 3.733/2.153s，Notes 为 1.839/2.030s，均出现具名新窗、COSMIC 关闭退出 0，两个 rq 均 first frame 且末窗退出，四轮无残留。属既有用户的固定产物启动检查，未核销 V05–12 全量业务和干净安装。
- Autonix 001 空盘专机取得用户专项许可，仅 E:/AutoOS/vms/PLAN-001/verify-1336/verify-1336.vmdk，已登记。独立 EFI，2 vCPU/4GiB，ISO 79e1435、3791650816 字节，SHA256 52ec7ed3df8938dfc564b358d89e864c9b28355908f27026de826f6865c1c04b，与 SHA256SUMS 相符。vmware-vdiskmanager 创建 60 GiB 单文件稀疏盘，无 parent，lsblk 唯一 disk 60G 无分区，另有 sr0 和 loop0。COSMIC Live 自动登录并运行 autoos-install，欢迎页 American English 且允许 Next。原机未重启。

### T-01 阶段对账与 T-02 交接（2026-12-12）

AutoLang 31d13e33f3，累计 11/22 完成定向迁移运行。Windows 统一 fixture-target，cargo metadata --locked --offline、预编译与 cargo test --locked --offline。web-foundation-consumer 构建 167.247s、运行 0.185s，核 Arc 身份、坏字段、42、生成。web-shared-generation-probe 首轮真实子运行缺 auto-host-runtime 报 E0433，修复消费清单和锁，原 2 个单测加 1 个实编集成（类型身份、导入签名两次 E0308 后恢复）全过，构建 13.757s，运行 96.901s，原集成含子编译 95.63s。ui-runtime-consumer 编译 91.568s、运行 2.503s，5/5；已删除的动态组件入口改从当前编译器消费正式 desktop.at 资产生成 Vue，运行时组件与 AV 输出另测。不能据此声称旧动态 API 仍在。

lex 4/4、ui-declarations 10/10（初次文档注释截断、MsgDecl/ModelBlock 所属模块错误均修复，末次编译 4.502/2.306s，运行 0.621/0.830s）、ui-grammar 6/6、dialect-api 3/3。按 verify-deps 的原约束用 cargo tree --locked --offline --workspace --edges normal,build,dev 复核四份闭包，均有正式方言包且无已删内核、自动管理或桌面运行时。另两份 AST 夹具仍缺 ToAtom、ToNode 和 SceneDecl 等，金样未改。三仓 ace 阶段再次通过 3/3，12.147s 含重编。Codex startup-cleanup 曾回收 3 份工作树，按 2e23f670c5、6cdc263、dab82d5 原位恢复，用 e0cc70599e 比对恢复的 14 份文件完全一致，已加锁。

四仓组合面改为实际清点、锁定离线执行、逐例 started/terminal 与唯一 summary 双核。cargo t --list 正常，首次 --select-only 与控制组因外置目标目录退出 2。改在专用 worktree/target，等待 627.465s，八组 --select-only 通过，cargo t web-delivery-controls generated-delivery-controls --out .../controls-b 退出 0，3.260s，分别 14/14（1.062s）、15/15（0.442s），无忽略。补跑 test_web_test_ownership 2/2（0.069s）。仅控制组，四仓真运行仍待 lang-web-e2e 等。

T-02 的现役入口合同以 pac.at 外置 ash-server、启动脚本、pytest、README 核定为 ACE/AV merged 与 Vue 独立 HTTP，未声明 AV split。Windows 正式 v7 的 1324 T-04 已接收，Linux 开发态的同源 CLI、工具、so 及 COSMIC 结果交联合清单。按 r2 保留两个旧参数的原行为，删除及其最终负控属 T-04。当前签入范围为 AC-02 指定的基本业务，未扩展为原富交互全量认证。


### T-04 发行安装与恢复实测（2026-12-12，Autonix 001）

用户仅授权新建独立 VMware 机 E:/AutoOS/vms/PLAN-001/verify-1336/ 的唯一 60 GiB 稀疏空盘 verify-1336.vmdk。原开发机 .131 未做安装、重启或系统配置变更。使用 79e1435598b0367481919e1a7486d83e599ee358 的 ISO，SHA256 52ec7ed3df8938dfc564b358d89e864c9b28355908f27026de826f6865c1c04b，UEFI/NAT/2 vCPU/4 GiB/3D。Live 中 lsblk 和安装器先核唯一 /dev/sda 空盘，摘要屏 live-30.png SHA256 5956F2132E3980543E5606D2D7BC87A13D74931FDEACE78772CD29B747C93854。Calamares 分区 sda1 1 GiB EFI、sda2 59 GiB 根，完成页 live-36。软关机后 SATA 光驱 present/startConnected 均 FALSE。密码登录新用户 autotest（uid 1000），实际为 COSMIC Wayland，.139，零 failed units。目标无 Live 自动登录，sudo 要求认证。

- 第 1 代原系统 mahvj1w1klnp390mbl1bhjc3bsi247w7。配置中新增 pkgs.jq，sudo nixos-rebuild switch --flake /etc/nixos#autoos 返回 0，第 2 代 jq-1.8.2。原说明 switch --rollback 返回 1，安装器主机名 nixos 与唯一 flake 属性 autoos 不同。显式 sudo nixos-rebuild switch --rollback --flake /etc/nixos#autoos 返回 0，恢复第 1 代，jq 消失，配置源与用户 marker 保留。发行分支 aaf856a 修订 INSTALL.zh-CN.txt 与 M1-CHECKLIST.md。
- 同命令换 pkgs.hello 生成第 3 代，重启后 /run/booted-system 与 /run/current-system 相同，hello 输出 Hello, world!，网络在线。运行中回退到 2 再到 1 均退出 0。重新应用第 3 代并核默认项，systemctl reboot --boot-loader-menu=100s 真实菜单选第 1 代（menu02），登录后 booted/current 均为首代，hello 不可用，默认 profile 仍为第 3 代。恢复配置备份后再次 rebuild 返回 0，第 4 代重启回首代路径。原配置 SHA256 3b190893d9b7c017df066fb99a9614f6c60e8939878299eb44ab3d804c57b9a5，flake.lock aef717f9cd42bf03f57c9479f27b21108fce2a5e9e2ef4e62d718695c8fcd7ba，stateVersion 26.05，用户文件、账号均保留（target-56）。以上覆盖此介质的安装启动和恢复，不能替代 001 其余介质故障演练、OS-062 四格和最终同版签章。


### 2026-12-12 诊断与安装态追验

T-01：66b71b5083、44f9fb0fde，diagnostics-interop-consumer 使用 auto-host-runtime 的诊断再导出和 auto-diagnostics 同型互传，用 auto-ui-dialect 的核心解析与 UI 会话、auto-ui-compiler 的路由错误，解析恢复后由外部消费者显式 attach_source，原 7 个阶段、源文件、错误码与传播断言均保留。cargo metadata --locked --offline 及 cargo test --locked --offline --no-run / -- --test-threads=1 退出 0，编译 53.560 秒，运行命令 2.113 秒，7/7，无过滤。至此 12/22。

T-04：9febe6d 固定 Nix 构建的三包在 .131 通过 nix-store --export 导出闭包 863 条，gzip SHA256 270ce57926cd1ca87ef7fe834dccfbf23e841661a115a4b402d5b35ca1986a61。经主机 VMnet8 单文件单次传给测试机 .139，核哈希、导入和普通账户空 profile 离线安装成功，PATH 无 Cargo/rustc。独立 Counter 真实点击 0→1→2→1→0（target-101/102、107～110），关闭重开归零；Tab/Enter 尚未证实激活。RQ 版首帧有窗但缺 Inter 数字和英文，复用 OS-062 AutoUI 8c70ead7 的生产代码修复对冻结包回补。第一次构建 520.295 秒在 cargoInstallPostBuildHook 复制 incremental 时空间不足，后续禁用 Nix 全新构建的增量缓存。
- 同一用户 Notes 空库实窗写入 Verify-1336-A，SQLite 只读 n-1 rev 2，关闭重开一致。使用 fcitx5 拼音真实预编辑与提交“中文”，追加 -1336 并保存，Wayland commit_string 与 n-1 rev 3、重开界面一致。独立测试库位于测试机 ~/plan-artifacts/plan-1336/notes-data。另开 SQLite BEGIN IMMEDIATE 后 UI 草稿 Verify-1336-B 触发 second_writer，DB 仍 rev 3 且中文内容不变，UI 误报服务器更新，释放写锁后原样保存仍失败。源归因与修复在 78d2b4a，未复验前保留首次红。桌面关联工具 transport closed，Git 实施树 C:/Users/zhaop/.codex/worktrees/lang-1336/auto-notes，分支 codex/plan-1336-notes。

### 2026-12-12 · 三仓接口与 Linux 安装态候选 D

- UI 仓外消费方 PLAN-831 原 TYP-C01～C16 以 previous 留原名，当前路径、声明来源和别名退役按 1320/898 对账。AutoLang 7a4ea84217、AutoUI 15b485b6。首次显式 UI 编译发现 228 条缺 auto_ape，补上常驻 editor 依赖后再发现焦点操作两处受已退役选择器限制。修正后 compile-probe 中 cargo run --offline --locked 三组全过（core 9，core+ui 17，default 19，分别 2.03/20.71/39.15 秒）。双来源桩 0.1.0 与真方言 0.2.0 错位，缺缓存退出 101 不算负控。同步后明确 package collision 101。driver.py selftest 退出 0、type --compile-probe 24/24 退出 0。全族初次 20 红已收敛至 RCPT-ID/RCPT-ID-F 两条缺同版 distribution、792 与 switch-drill，未签收。已开放 --receipt-root 在本计划材料根严格绑定，仍需源码冻结后复验。依赖已有告警保留，显式 UI 256、默认 253，未声称零告警。
- Autonix ebdd8be 输入的 9 个 os-062 文件 SHA256 与专用构建机 dist-d 对齐。C 包关闭无用增量缓存、带 AutoUI 8c70ead7 字体补丁，nix build --offline 三产物 17m06.523s 退出 0。D 仅把 Notes 78d2b4a 的两文件差量打入应用冻结包，4m32.726s 退出 0。Counter i86y2fqmfsv7liy27rcn8j6wwhm0wb4b、Notes zqyvi9qn5q0ph77kvv8s48kzh8cy3gvg、RQHost z2r3i69mllplaxicqwx2fhk2669ar6w3。原 863 路径替换 9 条，增量包 SHA256 de5474f741d539161bfb3791491b472fb0c630cab33c8cc280e3b47121d09ef5 构建机、Windows、独立安装机比对一致。仅在获准新机导入，nix-store --import 和离线 profile 重装退出 0。
- 新机 target-200～220。Counter --render-mode rq，真实客户端 17381、宿主 17432，鼠标 +/+/-/Reset 对应 0→1→2→1→0，后续 + 得 1，最大化保留 1，关闭两进程退出，重开 0。Tab/Enter/Space 未激活，V-05 仍缺键盘。target-221～242。Notes independent 读回 n-1/3/中文-1336，Fcitx5 拼音输入后保存 中文-D1 至 4。真实 BEGIN IMMEDIATE 占锁 41 秒，UI 保留 Verify-1336-D2 并显示 Save failed，日志 second_writer，SQLite 只读仍 4。锁释放退出 0，原草稿点击 Save 一次，n-1/5/Verify-1336-D2，req_seq=5，关闭后 RQ 重开同标题。RQ 窗最大化可见正文，换行可输入，拼音被当作英文，WAYLAND_DEBUG 记录 enter/leave/disable 而无 enable。faaa3b39 的 RqIme 固定零尺寸触发 Stack::push 对 is_void 的过滤，E 差量正在复验。上述仅覆盖对应子项。

### 2026-12-12 · 发行增量 E 与输入回收

- AutoUI 19a924e3 把 RqIme 的零尺寸提示改为 Shrink，保留空布局而使真实 Stack 接纳监听器。专用 Linux 同源覆盖包 SHA256 b5fa350c3723e759f4cc8e6ea2fc872904a2e3880cd851031e8dd147f902e035，cargo test --offline -j 2 -p auto-ui-runtime --lib -- stack_keeps_the_ime_listener --test-threads=1 原生 1/1，过滤 1043。发行 e22227c 在 D 上纳入同一修正。nix build --offline 15m00.204s 退出 0，Counter 66yjfgjd22b48fgf5ia140c6v5m7x7r9、Notes 333a3bfsm8zclb2a3qv5c2ck8mziip5h、RQHost 5107jamzw9lxrakz3ikqfa7z6bm763pm，9/863 路径替换，三地 delta SHA256 d3cc2d4c4c63d3e169f65e2b695d27b8aebc45d836cf61dae3351b2fbbb3f668，独立安装机离线导入重装。
- target-270～307。RQ 客户端 22515/宿主 22576，真实拼音 preedit → 中文、换行、Line-2-🙂，SQLite n-1/6。BEGIN IMMEDIATE 阻塞 41 秒可见 Save failed，second_writer 3 次，-retry 保留且原版字节稳定；解锁后一次保存 n-1/7。关闭客户端和末窗宿主均退出。独立窗重开读回两行，追加换行与 I-中文🙂，保存退出，只读 n-1/8/Verify-1336-D2，三行 hex 与 UTF-8 相符。nqE.log/niE.log SHA256 ee215195c3244592342bcd15897a30ebd91165b5fe7bb45fa314bf0ceeb5c60a / b39886c6ebbf084b8282b2bc850101bc08aba4fb166a421615f1b664a2370eb4。仅计安装态，Counter 键盘及开发态另验。
- 在途缓存清理限 fixture-target，cargo clean --offline --locked -p ace-core -p ace-av-core -p ace-av 删除 7841 项、20.4 GiB。
### 2026-12-12 · T-01 方言和 IR

- AutoUI 23d41ec5、AutoLang b0de21a94e。现有 DomainDialect<Output=Infallible> 支持核心语句扩展，复用带作用域的检查点，保留回退、递归注册和错误上下文。UI/Core 同文件混合派发、注册顺序、session 跨端口、scope 过期及其余原案例以当前端口运行，历史 ID 保留，未恢复旧 SDK。修正 scene 声明门与普通调用分流。ui-dialect-consumer 依次 6+12+8+12+4+3+3=48/48。Windows cargo metadata --offline --locked，cargo test --offline --locked --no-run -j4 91.262s（含共享 target 等待），实际运行 1.017s。UI 根锁补 ace-foreign-contract/libc，831 compile-probe 锁同步 libc。
- AutoUI 77b55954、AutoLang 1b26faf142。迁移旧模型的 Display/ToAtom/ToNode 到当前 IR，HashIf、MacroCall 仅数据与投影，未恢复旧编译器。修正 UiStmt writer 递归，自 10c914c2dc^ 和 f1df03b0^ 核投影。初轮 39 条编译错误、WidgetDecl 缺 design，补足后按相同入口，ast-model-consumer 4/4（构建 8.465s、运行 0.652s），ui-ast-model-consumer 1/1（2.792s、0.573s）。原 v02-golden.txt 36 段 SHA256 1e74a8df6a9eb0f9ca68296223d974795052ba29a05b415fd858893e3f1ac964 未动。AutoUI cargo test --locked --offline -p auto-ui-dialect --lib 88/88，cargo build --locked --offline -p auto-ui-compiler 52.34s 退出 0。方言、编译器仍有 54/48 条告警，未签零告警。其余夹具与四仓门另计。

### 2026-12-12 · 安装态 Counter 两窗

- AutoUI d0b3956b，发行 e4b234d。RQ 仅对控件未捕获的按键走独立窗同一快捷键映射。专用 Linux 原生 cargo test --offline -j2 -p auto-ui-runtime --lib -- native_headless_ --test-threads=1 3/3，过滤 1042，0.54s。离线 nix build 增量 F 7m51.356s 退出 0，8/863 路径变，Counter skj9b4by6gszhp99zg2vvcwwjxi0nnzz、Notes cszqjnjhgpyhbdg4w8b7ljq386kb9mm1、宿主同 E。三地 SHA256 3ea90a9fc516307c015d150909e6860a06af840052335ec0b4c44499a5bc4f77。发行 patch 提交前规范空白上下文标记，专用 Linux 对原归档分别 patch -p1 后 diff -qr 完全一致。源码分支单独整理新增代码格式。
- target-308～350，仅批准的新安装机。离线更新后 n-1/8，Counter 真实 RQ 客户端 26913、宿主 26963。上下键和 Home、鼠标 +/+/-/Reset 各 0→1→2→1→0；再加一，最大化 1280×732 保留 1。末窗关闭，daemon 和客户端退出，重新打开 0。独立窗 28060，无 RQHost，同键盘和鼠标两次全序，最大化保留 1，关闭无残留，重开 0。仅计实窗行为，OS-062 开发态、准入驱动和发行全部关口未据此签收。
### 2026-12-12 · Linux 共享宿主与故障隔离

- 仅限已批准的独立安装机及新建空盘。target-351～371，F 同时启动 Counter 29468、Notes 29469 共用宿主 29507。Counter 0→1，关闭后 Notes 再保存 n-1/9。抢锁落败的 daemon 29509 留在 defunct 62 秒。原因是丢弃 spawn 返回的 Child。AutoUI 24534556、发行 b538ab8，Unix 在 spawn 前就绪等待线程，回收早退进程。专用 Linux cargo test --offline -j 2 -p auto-ui-runtime --lib -- rqhost_reaps_early_exit --test-threads=1 实跑 1/1，过滤 1045，0.02s，核真实进程 /proc 消失。
- nix build --offline 三包退出 0。增量 G 8/863 路径变，三地 SHA256 a2a756aedd404ab6095c96dad1ac2b3ba4d1cdb65b1ab5e108ae178e43f198e1。Counter sf9zpbvpwv0cxzf8i7bcx9ag919dvw84、Notes qs61aszacpqkpda34hl557c9k9sf0nlw、RQHost 5107jamzw9lxrakz3ikqfa7z6bm763pm。target-372～404，离线更新后 n-1/9。并发打开两窗，4s、40s 仅 Counter 31929、Notes 31930 和宿主 31994。抢锁落败方无僵尸。Counter 0→1 后关闭，宿主 PPID 1，Notes 最大化编辑并保存 -G，SQLite n-1/10。关末窗后二者退出。
- target-405～428，核 PPID 和命令行后仅终止测试宿主 34071，Notes 34012 报 HostLost，3s 内二者退出。独立旁观者 Counter 33727 仍能 0→1。RQ 重开实窗与 SQLite 只读均为 n-1/10，标题 Verify-1336-D2，正文三行「中文」「Line-2-🙂-retry-F-G」「I-中文🙂」。target-429～434，核子进程及 /proc/exe 后仅强杀共用宿主中的 Notes 35764，宿主 35445 记录单窗回收，Counter 35369 仍能 0→1，末窗退出后无残留，SQLite 未变。
- target-435～447，单进程指定 NOTES_DATA_DIR 为本测试已存在的普通日志文件。RQ 点击创建，日志 storage_error op=write phase=open err=storage_unavailable，未报成功，但空列表未显示可见错误。恢复正常路径用独立窗重开，原三行完整。此项只证后端拒绝与旧库隔离，缺错误提示单列，未签 OS-062 全部门槛。

### 2026-12-12 · 联合验收版本约束

- 用户冻结 Windows v12。安装包及哈希按 [1324 记录](1324-m2-windows-app-acceptance.md) 保留，不再同步无关提交或滚动换包。修复只交具名增量并按实际影响复验，基线替换须先交用户裁决。原 29 个注册入口取得同版通过收据，含 os-config 首红后的单项复验。尚未签全部业务或删除旧选项。

### 2026-12-12 · 公开宿主会话与真实 AV 控制台

- AutoLang be953bde0a，native-provider、clipboard-provider、dialog-dnd-provider 消费方沿用原用例 ID。DesktopSession 快照、覆盖、合并及绑定修订独立于旧 VM。ACE WidgetProgram 实编、开会话并 dispatch，frame / clipboard_set_text 从 AV 调用宿主，剪贴板读取、对话框结果和拖拽经类型化事件送入 AV。控制台行由 AV 发出，跨更新留存的文本由 model 保存。旧字节码、栈、NI 实现已退役，ID 只作宿主操作标识。含原生驱动的打开、取消和中文表情路径。
- 起初 UI 选项 gpu-allocator 误连 windows 0.57，改用 UI 锁后发现组件补丁缺失，应用同版 iced_widget / iced_wgpu。AV 首轮直接插值 i64 被 mir.text-display 拒，改用合同规定的 int 和显式布尔分支。host09 cargo metadata --locked --offline，cargo test --offline --locked --no-run -j 2 和串行实跑 native 6/6、clipboard 10/10、dialog-dnd 7/7，编译 14.102/4.585/2.096s，运行 1.895/1.769/1.614s。host08 同命令加 ui-host、ui-dialog-host（AUTO_LANG_DIALOG_E2E=1），10/10、8/8，编译 70.526/3.601s，运行 2.790/3.346s。四仓、Web 余项另核。Windows v12 安装件无改动。

### 2026-12-12 · 安装态 Notes 故障恢复

- 首次创建遇到存储故障时没有可回退的草稿，旧 UI 进入 conflict 后没有提示且重试受阻。AutoNotes 742d235 限定空列表显示创建失败，恢复后允许原进程重试。存量编辑冲突保护不变。AutoOS-distro 3297080 在 os-062 补丁中同步。仅 Linux 发行增量 H，不改 Windows v12。
- 专用 Linux 机离线 Nix 构建退出 0，344.943s。863 个闭包路径中变更 4 个，Notes /nix/store/zp3r2prakpcsp2wrz4wnhkjhw6r2vx37-autonix-notes-1.0.0。安装源 notes_store.at SHA256 a79330220216a0d991dcf6cb339ce4f10a83ea9031d1facdafc24b0be31b7873，工作树 566c5663c03325c31fcd5ece659434ec5a69ea7752c95ce04d1bc48e3a9133dd，两份底本在既有 Fp 消息声明处有差异。installed-h.gz 在构建机、中转和独立测试机 SHA256 均为 785fd164fd627fd838fb865b1fed5559ff2b6b8c48189c19e9d892bea598765a。
- 仅更换安装态 Notes，target-454～481。RQ PID 37818 与 independent PID 38747 各用独立 NOTES_DATA_DIR，目录 0500 时点击首建，日志 storage_unavailable，未生成库，实窗出现 Could not create note. Please retry.。改 0700 后同 PID 再点，错误消失且各自 SQLite 仅 n-1 第 1 版，原库中文与 emoji 文本仍在第 10 版。两窗关闭。未将该用例外推为 OS-062 全矩阵完成。

### 2026-12-12 · Web 外部服务与响应回归

- AutoLang c2265e8f60，AutoWeb e5275c3（基于 dab82d5，两个修改文件与 v12 的底本相同）。web-runtime-boundary-probe 编入实际 av_service、av_text_service、http_server 与 http_transport。cargo metadata --offline --locked --features boundary，PLAN890_NETWORK_TAIL_MS=250 cargo test --offline --locked --features boundary -- --test-threads=1 --nocapture，boundary04 16+3，增量后 boundary05 17+3，实跑 0.08/0.60s，无忽略。真端口、UTF-8、占用失败、释放重绑、错配置拒绝及尾线程等待。共享源码既有警告保留。Windows v12 原件未变。
- t02_session_probe 初次发现 POST /__auto/shutdown 错返 200 shutdown，按 787af95 删除前合同与 AutoMan plan983_c0_cli 恢复 202 draining 和 drain 事件。第二次真 AV 非零退出 37 后旧 Content-Length 34 与错误体 69 不符触发 Hyper panic，改写 JSON 诊断时剔除原实体与传输头，保留请求标识。第三次重用目录出错，改隔离 scratch。sess-iso01 在长临时路径未就绪，扩大 Auto 测试路径区并缩短文件名。sess-iso02 5/5，显式优先、端口 0、占端后关闭/取消、两配置交错激活独立关闭。错误体 500/69 字节，慢请求单次 canceled，回收网络与日志。取消作用于真实 RQ 之外的 HTTP 排队请求，不充当原 VM 异步语言错误覆盖。原 owner Send 负控改约束实际 AvServiceEngine，port-send01 退出 101，13 项均 E0277。四仓与其余原断言仍待核。

### 2026-12-12 · 专用 Linux 开发机及 AV 服务边界

- 192.168.29.131 的 Nix H 输出通过 dist-h.py 分别读取真实 desktop Exec，使用隔离 XDG，实际 COSMIC 标题匹配，Desktop.close 后各退出 0 且无残留。Counter independent / RQ 4.018 / 2.161s，Notes 1.667 / 2.028s。首次 PATH 无 python 后用已安装的 Nix Python。未替换该机的已安装系统。追加 Counter RQ 进程在会话锁屏下仅做关闭，419.474s，退出 0 且无残留，未将锁屏计成交互。
- AutoLang fe4e82c12d，web-port-probe 的 web-port-probe、session、isolation 使用同组 AutoWeb e5275c3 和外部源边界，cargo metadata / build --locked --offline --features external-runtime（显式三个 bin）通过。session05 编译 7.83s，源边界继承上游警告。sess-iso03 原五项通过，port02 installed/missing/plain/pre-stopped 4/4，缺适配器子进程退出 1，普通控制台实际打印 42，预停回收重绑。port-send02 cargo check --features external-runtime,compile-fail-owner-send 退出 101，13 项 E0277。blocking 等旧入口另核。

<a id="parity-receipts"></a>

### 2026-12-12 · 三路线分轮收据对账（r3）

核对既有 Windows `inventory.stdout`、`result.json` 和命令计时。三轮 suite 和 44 个作者文件 SHA256 与 `d2e7d5d66c` 一致，对应的 Case ID 和检查 ID 通过集合与预期启用集合相符。各表行只取该轮指定组。组内通过包含按预期报错的用例。

| 语言组 | 轮次 | 通过 | SKIP | NOT_RUN | inventory | run |
|---|---|---:|---:|---:|---:|---:|
| AV | t03-07 | 626 | 348 | 1,726 | 2.986 s | 110.942 s |
| AC-direct | t03-05 | 528 | 348 | 1,824 | 2.979 s | 93.407 s |
| A2R | t03-04 | 545 | 348 | 1,807 | 2.989 s | 68.309 s |

每轮报告含全套 2,700 个检查行，SKIP 跨目标重复，NOT_RUN 包括其他目标。1,699 是三个组分轮通过的检查数。t03-04、05 整体仍有失败，t03-07 只跑 AV。计时取命令墙钟，未含工具准备，也未测 A2PY 或 Gen1。先前 AC 修复及 Torch 超时和环境差异保留下文。最终签收另核编译器、运行库、特征、平台及安装件身份，按变更重验。

### 2026-12-12 · 三路线第一次冻结实跑

- c2265e8f60 加随后提交为 fe4e82c12d 的 Web 端口文件。cargo t case-av-language-parity case-ac-language-parity case-a2r-language-parity case-ac-native ace-native ace-a2x --prepare-only 后 --run-prepared。最初未分准备、参数有误、准备中源码变化均退出 2，未计数。t03-prep02 93.744s 成功，t03-04 558.415s 返回 1。三路线各 2700 行，历史 SKIP 各 348，其他目标 NOT_RUN 1726/1824/1807。AV 624 通过，py.slicing.1127.numpy-torch 与 py.float-args.1129.torch-lr-computed 分别外调和准备超过墙钟，同一 prepared 命令追加 --case 分开重放，原预算各通过 1。AC 527 通过，av.parity.1084.boxed-nil-arithmetic-script-catch 被 mn.unsupported.mn.invoke 拒绝。A2R 545 通过。case-ac-native 41 正例及 3 个指定红例符合套件预期。ace-native 529/530、19 排除、97.167s，闭包测试仍要求拒绝 PLAN-1309 AC-4 已纳入的 EnvGet。ace-a2x 674/674、18 排除、106.796s。
- 81ab677a4a 修正两个支持 ObjectGet 的原生分支中 Invoke 异常边的结果槽识别，沿用原脚本捕获具体 TypeError 并返回 42 的合同。闭包回归覆盖有无捕获，另改动单一字段索引验证缓存指纹区别，保留真实 PE 闭包执行组。Windows v12 原包未动，原生 AC 变更单列。
### 2026-12-12 · AC 修复实跑与外部 HTTP 合同

- fe4e82c12d 的 t03-prep03 376.134s，t03-05 357.378s。case-ac-language-parity 528/528，其中 1084 脚本原预期通过，348 SKIP，1824 NOT_RUN。case-ac-native 的 41 正例与 3 个原负控通过。ace-native 530/530，19 条件排除，98.732s。AV 625 通过，torch-lr-computed 仍有一次 preparation 超原墙钟，组退出 1。原 AV/A2R 预期未变。
- 007bba845d 把 lang-web-e2e 的跨域检查接生产 AV Text 和真实 HTTP transport，用 204、允许头、OPTIONS、普通请求结果、精确响应体、实际 dispatch 次数和关闭重绑验收。服务策略与上传原子发布测试保留。cargo metadata --locked --offline 及 cargo test --locked --offline --test plan349_cors_tests --test plan736_http_service_policy --test plan730_upload_fs --no-fail-fast -- --test-threads=1 退出 0，编译 11.46s，4+10+3 通过，0 忽略。只覆盖原 162 项中的 17 项，原 VM 余项仍待迁移与对账。
### 2026-12-12 · AV 整组与阻塞服务

- t03-prep04 基于 007bba845d，12.467s 准备。ACE_CASE_PARALLEL=0 的 t03-06 串行 641.135s 仍有上述两次 Torch 墙钟超时。在命令进程内设 OMP_NUM_THREADS=1、MKL_NUM_THREADS=1、OPENBLAS_NUM_THREADS=1，恢复原用例并发，cargo t --run-prepared t03-prep04/prepared.json --out t03-07，122.364s 退出 0，626 PASS，348 SKIP，1726 NOT_RUN。未调整样本、判据、外调或控制台时间预算。此处只核了 Windows 固定组，未据此关闭整个 1068 矩阵。
- 7ae6edfd60 web-port-probe 的 blocking 使用 WebHostedService::admit、serve_av、真实请求文件与 AV 解析 id / suffix，返回随机 token，缺参数和非数值拒绝 400。cargo metadata --locked --offline、cargo build --bin blocking 18.17s，bl04 八种模式均符合控制脚本。首版使用偏移量记录后缀，改为实际 Str，char.to_string 不可用后改 to(Str)。运行时主线程不换线程，实际 AV dispatch 三次，未注册路径无 dispatch，shutdown 唤醒并 join、scope 无增量且同地址重绑。旧 VM 的 404 正文 Not Found 与 AV 空体有别，语言 http.server_listen 在三种适配器条件下均先实测 source.undefined 退出 1，再走 AV 宿主。缺适配器和仅异步由外部消费者准入检查。旧 stdnet、任务、凭据及 SSE 生命周期仍需另核。

#### T-01 736、729 文件服务与生成器复验（12-12）

- df4e8d8aee，lang-web-e2e 直接编译 AutoWeb 生成器的 SERVICE_MAIN_MACHINERY / SERVICE_RUN_LOOP / FILE_RESPONSE_GLUE。原 736 真实 18610 端口，下载 65536 字节中途发送 shutdown watch，drain_timeout_ms 2000，ready 不再 200，原字节齐全，线程退出、重绑通过 1/1（2.20s）。
- PLAN-729 旧 23 项中，1318 a90231b1b1 同时删除项目转译器和 001_http_file_response 旧金样。迁移到公开 generate_api 的 Rust 服务，核原 root、相对路径、转义 options、同步/异步类型和显式 HEAD 两种顺序。外置 AUTO_GENERATED_TARGET_ROOT 必须存在，初轮指到兄弟仓 target / 未建目录被拒。真生成暴露委派路径对 POST 文件端点虽报 405 实发 500 且先提取 JSON，已统一生成拒绝处理器。原 VM 用 int 误充 FileResponse 期待运行期 500，现行强类型以描述符传参，尚需核对等价负控。原 VM 注册表用 typed descriptor 身份检查承接。
- 实连 14 项首轮缺正式 CORS 层 13 绿，补回同配置后 14/14。增加 POST 405、Allow 和普通整数检查，all729 生成 9/9、实连 14/15、736 1/1。路径替换断言左值 524136，旧读循环把 header 计入目标长度提前停读，改为 Connection: close 读到 EOF 再按原正文长度和 BLAKE3 核验，file03 实连 15/15，21.82s。实测含 12 MiB、Range/条件请求、传输客户端、慢读和饱和恢复、半关闭。尚未计为整个四仓通过。


#### T-01 730 与生成器增量（12-12）

- AutoWeb 4a6304c 文件方法修复，cargo test --locked --offline -p auto-web --lib plan729 22/22，134 未选。AutoLang f0c08b3b0b 锁定 729/736 和 11 项上传实连。首轮共享进程已初始化配额，第二笔返回 201 而非 503，保持 active=1、queue=1、timeout=600 ms 在独立子进程重放，真实 queue_full 503、20 次轻查询和占位上传完成同时通过。分块终帧写入核结果。四目标联合 nextest 36/36，55.954s。
- AutoWeb 1c78a20 对受检 merged 入口补 GET 上传、混合 body、无请求返回收据的加载诊断。AutoLang 759d70a569 对 A2R Web 同步上下文的异步上传调用前置报错；730 原 20 项转为 6 项正式类型、生成、加载负控与 14 项真实 TCP。旧 AUTO_UPLOAD_DIR 和 VM 临时表已删除，typed upload_receive/commit/reject + 正式文件下载替代。首个合法 multipart 201（旧隐式落盘为 200），中间件拒绝仍短路 200、无第二个文件；未绑定 alpha/beta 400 清空，blocker.file/uploads 无法接收 500，首轮 handler 用通用 receive failed 覆盖了真实原因，改透传接收元数据后可见 staging_root，原文件完整。编组用真实 typed descriptor/receipt 和会话计数，整数伪句柄不再是参数类型，历史适用边界待复审核销。
- post730 的 metadata --locked --offline 成功，nextest run --locked --offline 五目标 729/730 生成+实连和 736 关停，45/45 零跳过 114.599s，慢上传 37.766s。ace-a2x 直接跑缺 prepared，首轮准备后 674/674 但在执行中改夹具导致 source changed，父 exit 1 如实保留。759d70a569 冻结后重新准备及 cargo t --run-prepared，t03-a2x-upload03 gate_passed=true、exit 0、674/674，固定门 148.105s，含准备 164.558s。Linux/WSL 腿不在 Windows 计入。

#### T-01 707、734（12-12）
- AutoLang 08c2b79e5a、AutoWeb 51a60b5。独立消费者 cargo metadata --locked --offline 及 cargo nextest run --locked --offline --test plan734_api_contract_tests --test plan707_stream_e2e_tests --test-threads=2 均退出 0，准备 9.60s，执行 1.522s，14/14，零跳过。生成 api.rs 存量未用 Query、State 和 Db 两条告警留待复核。
- 734 首轮旧 console 文本 4 红，Web 缺省字面量范围报错，沿用同值显式 5000000000i64，编译正式生成的业务模块、提取器和路由表。直接调用（含原忽略 Calc）、缺实现具名错误、+1、JSON 与拼接均实断言。实连 7/8 首红为错形态 422，按 734 §6.1 修复生成的 0.7 请求提取器。复验参数类型/缺失/非 JSON 均 400，新增 413 保持，业务 error 字段、整数原值通过。cargo test --locked --offline -p auto-web --lib api_gen:: -- --test-threads=1 首轮 56 绿、742 stub 重复定义 1 红、原忽略 1，限制提取器可见性后 57 绿，regen_real_015_backend_db_delegation 原忽略 1，未选 98，18.18s。
- 707 从已删 VM 的任务 ID/分片表迁到 A2R KernelInstance、SSE 解码及 Axum 流。临时端口真 TCP，间隔 250ms 的双帧实收 ≥150ms，断连上游观测 EOF/reset，显式 close 两轮回收，3×200ms 栅栏期间实际 poll <30 次。840 已无 VM 分片碰撞条件，改测同一单线程嵌套任务一次值、一次 EOF、两层 join。原 705、776、781 尚待核销，未宣称四仓通过。

#### T-01 705 与 781（12-12）
- AutoLang 8976154ed9、AutoWeb 472db1c。原 705 外部消费者 13 项接 A2R HTTP 内核与真实 Axum（闭包、错误链与中间件改由宿主异步函数执行，旧 VM 段/注册表路径已删），1 项 150/240 值落入 734 生成服务器（~int 直接完成，实际等待由客户端/双 park 实验核对），5 项需网络层私有口移至 Web owner。原限额、两路等待时健康检查、迟到结果、队列满、Windows 8 路并发线程增量 ≤2。cargo test --locked --offline 两目标 13+12=25 通过，含 776 异步 i64/record。原 503 反例先红 200，修复后已取消 0 派发、有效 1 派发。原 drain 返回仍残留任务到 5 秒超时，收紧 1 秒红，按服务实例 JoinSet 回收。http_runtime 首轮 8/10 两例客户端与关停返回竞速，改核关停信号和双方完成、保留实收响应与端口释放。
- AutoWeb 6599818、AutoLang 5c143e7409。AV 共享每请求取消标志，终态原子单胜，按服务读取 AUTO_HTTP_STEP_BUDGET，未设沿用原 AV 预算。781 Windows Win32 文件通道保留 20,000 次心跳、4,000,000 次 CPU 循环和 10s 迟写观测。首轮 debug 6/8，正控与重启命中 ExecutionWall 10s。仅该外部工程 test profile 的 ace-av-core opt-level=2，正控 4.28s。低预算 1000 的文件协议解码本身超额，改为正式 AV 文本路由和字面回复，重拒绝→pong→重拒绝及 50000000 正控均通过。cargo nextest run --locked --offline --test plan781_budget_http_tests --test-threads=2 实跑 10/10，零跳过 27.516s；cargo test --locked --offline -p auto-web --lib -- plan705 http_transport:: --test-threads=1 10/10（151 未选）4.05s，--test http_runtime 10/10 6.64s，均退出 0。

#### T-01 776 与独立 HTTP 工程（12-12）
- AutoLang 6d3dac03c1，AutoWeb d259c71。旧 src/plan776_http_return_tests.rs 按原 59 个 test 的源文件顺序对账（可由 5c143e7409 复原）。1317 后公开消息是 owned ApiReply 和 ApiBody::{Text,Sse,File}，不再有 VM task、对象表、owner segment 或 NaN box。下列为现役义务和替代范围，不把已删 VM 机制计成实跑。
- 1–3、6、16、27–29、39 用实际 FileResponse 单调 id、类型隔离、跨容器传播、Weak 释放、双监听器和 u32 边界对账。4–5、7–10、14、19–22、24–26、31–32、34、36、38、40、59 的现役面是 HTTP 状态/头/字节及数值不误判，测 1000 次 302、双服务 30 轮独立返回、0/1/496/4194304/u32 上界、201 upstream、跨等待头保持。旧 shim、setter 和 RC 宽限窗口随 VM 退役。11–13、23、35、37、42、44、49、52、55、57 用真实生成异步 i64 和记录、AV 除零连续 11 次 500 后正常 42、120ms 等待 ≥110ms、嵌套容器和延迟终值。原 Cached-Future 错帧的 500 后重放 0 为旧引擎缺陷记录，不是现役成功语义。
- 17、18、30、41、46、47、50、51 按源提取七项与 Web plan776_generation_consumes_source_identity。15、33、43、45、48、53、54、56、58 的流行为由 707、FrameStream 真 TCP 断连、生成 bus SSE 与嵌套流等待检查承接，旧 VM 内部 iterator stake 计数无现役注册表。源序逐项仍需独立复审。729 补编译器正负控，同一生成函数合法描述符 rustc 成功，4242 实得 E0308。
- cargo test --locked --offline -p auto-web --lib -- plan705 plan776 http_transport:: --test-threads=1 16/16，150 未选，10.39s。--features auto-web/test-http-e2e --lib http_e2e_plan 三项真实生成服务器与三项 transport 6 绿，738 原忽略一项，未选 163，67.54s。Windows 改为先 build 后持有实际 exe，退出 kill + wait 收本监听器。独立 lang-web-e2e 沿用根 .config/nextest-full.toml 首红为无匹配包，改为独立串行配置，保留 900s×2 截止。cargo metadata --locked --offline 和 cargo nextest run --locked --offline --config-file nextest.toml --no-fail-fast 退出 0，14 二进制，111/111 零跳过，准备 4.18s，执行 145.969s。两条生成模板未用导入与 Db 告警已记录。未据此签收四仓。

#### T-01 · 四仓实跑与历史清单核对 · 2026-12-12

- AutoLang 6d3dac03c1 的 python -B scripts/web-four-repository.py --out …/four01 742.238s 退出 1。首阶段 integration 78、auto-generation-core 58、auto-api-gen 5、auto-media-core 62、a2r-std 116、auto-test-case 169 实际通过 488，另排除 2，语言结果 SHA256 0b72afb50523e3f4e799c03fb1ba48304bc72d6fc9fabb346d06217d8d82a082。随后 AutoUI 工具缺 try_file_sha256。逐层排除 captures_view 和 is_ace_candidate 缺失，仅引入已存在于冻结 Windows 提交 dc6dedd2b2 的直接依赖，分别见 978f732f35、a3ac3e16d5、18853f8be4。cargo build --locked --offline -p auto-ui-tools 38.73s 退出 0。保留已有警告。未更换 Windows 原包。
- UI 单仓原配置误引用语言专属 binary_id 与 package，nextest list 失败。独立无过滤串行诊断保留原 900s×2，发现 2378，执行 2373，忽略 5。ui-run02 首轮 556.310s，2369 通过。T02 1080p 同机编译时 6 秒收到 9 帧，原门 ≥12，隔离原 exe 同例 41 帧、6.18s。剪贴板写入失败，拖动 SendInput 和挖孔遮挡检测失败，主机 LogonUI 在场，待实测。此为定位跑次。
- 旧清单扣除已登记媒体迁移后剩余缺失 1133 个 ID，其中原忽略 14。逐个对照 git diff -U0 的删除函数和所属模块，细表含 101 个原文件 blob，old-ui-ids.json SHA256 1a938b7429deb6b25f6306c8833d4633c7a7a56c00e704a4496bfa3ea160475b。AutoUI 24894344 删除 1114，9d2c6e9e 删除 17，f1df03b0 删除 2。未以删除数量充当通过数，保留旧清单和 3117 原始门槛，待核定退役与替代。
- 501 T3 旧动态启动测试随 1316 删除。恢复真实 ACE 入口，用 1324 的 v12-settings-source/auto-os/apps/auto-os-config 与 v12 原工具，实窗由侧栏 SelectOverview 及 Tick 激活概览。os501-02 真实 daemon、DLL 桥、主机名非空且相符、9 模块逐项相等、ai-daemon 的 PUT 和磁盘/GET 一致、停服回收均过，1/1 13.31s。原记录的本地无材料条件保留，四仓须显式供料并绑定真实输入。

#### T-01 · UI 集成与服务退出复查 · 2026-12-12

- AutoUI ec5a70ad、语言 295e740d04。四仓配置保留 900s×2、HTTP 与 RQ 限制，不加载不可解析的语言专属包表达式。scripts/test_four_repository_fixed.py 15/15，含绑定输入变化与缺件拒绝。UI 集成首次隔离 profile 使 sccache 无配置目录，子进程取消缓存包装后以 1336 自建 auto-ui-tool 和冻结设置端材料复跑，ui-ti 13.689s，28/28 通过，含 501 T3 13.688s。另 15 个原 ignore 来自 legacy_build_semantics 2、lifecycle 4、tool_process 9。非四仓最终收据。
- AutoWeb cbef764、AutoLang f2096d4b72。web-port-probe 编译间隔两组通过，普通程序 42，另一组同名函数不同参数与路由，先激活第二个再激活第一个。AV 由 owner task 停驻，旧 VM 语言层 delay_async 未直接复用。service_state_probe.py 的正常、空闲连接与下载中关闭通过，共享 observation 负控退出 1，明确 two services share one instance identity。
- typed file 由 lang-web-e2e 的 file-drain 二进制编入正式服务模板，和两个 AV owner 同时运行。初次只读 262144/16777216 字节。计时发现串行探测两服务用时 4.858s，生成端在 drain 等待时仍占用监听口。改为先释放监听口并标记 Draining，再排空，串行诊断读 14811136 字节。对两服务在同一时刻并发核不就绪，保留 5s 排空、读取 1 字节再 shutdown、接收缓冲 65536、逐字节比较与第二实例仍 ready。两次完整读 16777216 字节，末次还强制生成端拒绝新连接。原 plan736_http_service_tests 64 KiB 样本另测 1/1 2.21s。Web 生成器有变更，四仓实测仍须重跑。

### 2026-12-12 · T-01 AutoMan 四组预检

- 同组 AutoMan a7b807a 以四仓 owner 原参数 cargo nextest run --locked --offline --no-fail-fast --no-tests fail。默认组 302/302（跳过 4，3.586s）、工具链组 267/267（跳过 4，3.326s）。Core 首轮 23/32，6 项缺少 fake-host，另 3 项用已退役脚本、会话和 Web 入口。集成首轮 39/43，含非 UI bind、旧脚本、会话与 watch。cargo build --locked -p auto-man-install --bin fake-host + AUTO_INSTALL_FAKE_HOST 指向当前 owner 后安装 6/6（0.884s）。
- AutoMan 95cfa2d 将驱动适配现役合同。Core 针对脚本与 daemon 检查退役错误，不计正向执行。完整 CLI 运行 std.process.args()，脚本和三个参数合计 4，ACE 管道创建会话、执行表达式得 14、list 精确返回该 ID，旧 req 选项具名拒绝。watch 保留 20s 总限与变更内容强断言，按当前生成器检查 src/App.vue。过渡重放曾取到打印后的返回值 0 及旧路径，已改为直接返回长度及检查真实生成位置。Web 走 AutoWeb AV 真实文件通道，配置 hash、/nonce 及正文、202 关闭、退出重绑、1 次 AV 零 legacy；非 UI 脱离 UI provider 到真实占用端口失败。最终 Core 32/32（原跳过 1，0.979s），集成 43/43（3.015s）。四组 644 项通过、9 项跳过，含跨组重复。rustfmt --check 覆盖改动文件，既有 CLI 特性、未用代码与依赖警告保留，未新增测试文件警告。
- AutoLang 7e341e16c3 四仓启动时构建固定安装宿主并绑定正确路径，加入旧环境与准备失败负控。首次测试直接替换进程环境导致后续 Windows 临时库 git init 128，改为局部替代环境对象后 python -B scripts/test_four_repository_fixed.py 16/16。以上是分组定位，四仓整批仍待 UI 身份、原生桌面交互等闭合。

### 2026-12-12 · T-01 锁文件、控制及独立发行

- 7e341e16c3 在 22 目录逐一 cargo metadata --format-version 1 --locked --offline，20/22，host-assembly-consumer 和 ui-runtime-consumer 的 AutoUI runtime 锁各缺 libc 依赖一行。09b8c73703 仅补这两条，不换版本。复查 22/22，meta22-1835.json SHA256 017f8b8b850430a952f125a79ff0104029683f8fa048dc5c2fa50e55c6d43fc7。重跑 UI runtime 5/5（0.19s），host-assembly --features ui 构建 72s，default、explicit、thread-exit 输出 ok，退出 0、0、23 符合预期。无 UI 两项未变。既有 AutoUI 警告保留。
- cargo t web-delivery-controls generated-delivery-controls --out gate-1834 退出 0，两组实际 16、15 项通过，1.695s、0.602s，整体 2.858s。门禁负控和锁文件运行分别验收。
- 831-a 绑定 lang 09b8c73703、UI ec5a70ad、Web cbef764、Down 6cdc263、Man 95cfa2d。scripts/ui-repository-switch.py drill 19/19，含中断、失败和恢复；switch-drill-receipt.json SHA256 1091427a251c9b0d6d0efc42afdaab049729388b30dc4b25f51e8247c78de206。scripts/ui-repository-distribution.py 退出 0，5/5，四仓独立 clone、新锁五包、首次 --locked 194s、移除 target 后 A→B 重建 182s、无 UI 兄弟仓 SDK 实建实测 106s，distribution-receipt.json SHA256 4f382a537a1f43a0ec814cae1e3301730e1f836136196e30514e8fd70dc80656。仍须接 792 生成消费与严格身份复核。


### T-01 仓外 UI 交付复核（进行中）

- 831-a 的 792 实际消费暴露三处 E0599（on_selection、on_arrow_navigation、with_value）。Lang 内旧 iced_widget 与 UI runtime 不配套。UI 074926f8 将 preflight 与交付补丁来源归一到 UI owner，端到端核对 text_input.rs 字节。831-b 分发 5/5，主题包搬迁冷构建 151s，消费 A/B 原锁构建分别 143s/143s。B 全源 metadata 缺离线 jiff-static 0.2.46、1.0.3 及 system-configuration 0.8.0，原脚本在空 stdout 解码中断。cargo fetch --locked 后离线 metadata --locked 退出 0。Lang ef24c4df02 固定元数据锁，先报告 Cargo 错误。中断轮未签收。
- UI 仅测 bin 未选中用例，不计。真实 cargo test -p auto-ui-tools --locked --offline --lib delivery_ -- --test-threads=1 首轮 13/15，投影测试仅含旧片段、损坏 producer 报错顺序受改动影响。UI 94d25921 将来源解析放入预检，保留旧包与诊断，测试使用真实 runtime manifest 验剥离、重写、幂等及漂移负控。复验退出 0，15/15（259 filtered，编译 33.56s，执行 103.45s），既存 lib test 警告 22 条待分类。831-c 切换演练通过，分发及消费按新提交重取收据。上述均属独立夹具验证，未替换 Windows v12。

### T-01 仓外 UI 消费与签章复验（831-e）

- 831-c 发行 5/5、切换演练 19/19。V04 旧 auto-lang-core 名称改为 auto-host-runtime（c9014be8d0）；V05a 在裁掉默认 ACE 依赖后有 544 项编译错误，360c0336 原生最小投影使 A/B 工具均可构建，但 831-d 仅 38/43，V05e 和 V06b～e 未交付 Vue/AV。单独清理 A/B/C 失败轮专属 target 约 43 GiB，保留原日志。
- UI 2b33428f 保持最小配置，启用 ace-vue 的工具交付补齐实际 ACE 依赖与 ASE、AutoDown 嵌套工作区边界。cargo test --lib 定向 delivery_ 与 plan930_tools_dep 串行 16/16（编译 34.72s，运行 111.50s，过滤 258）。Lang ed3e9bd9b8 V05e 保留原按钮并显式消费 Vue 组件，V06e 开启独立 MCP 端口并要求受检 AV 实际进程，原取消、探活与端口回收判据保留。此前缺端口的独立探针在 30/150s 均无监听，重放 3s 通过。
- 同一组 Lang ed3e9bd9b853、UI 2b33428f8812、Down 6cdc26304a4c、Web cbef764、Man 95cfa2d。generated-ui-consumer/driver.py --scratch .../831-e/scratch-consumer exit 0，43/43。A/B locked 构建 140/149s、工具 96/85s，V05e 29 文件及两份 shadcn 资源逐字节相同，V06b 六档生成，V06c Vue/Rust/VSCode 真实建成，Jet 9009 与 Ark 缺 wrapper 按原 792 r3 环境条件记未执行，未充通过。pnpm 活动中取消、保陌生文件和输入、重试 dist/index.html 成功；AV HTTP 200→cancelled→10061，宿主 describe 复验通过。收据 SHA256 768802d1ba15fe5d330840c348b11cbaefde886f1e5ab13bb1f53dac75837dcb。
- 发行 5/5（locked 240/245s、无 UI 兄弟隔离 SDK 138s），切换 drill 19/19，收据 d4bcffe1059cfca3482040e475617362c8d6417653c1e78e41bfda59592d7ee8、76bd3fae89b8b922e21badb2e90d6a8acb123b816f3398d33a203827d767b806。ui-repository-consumer/driver.py all --compile-probe --receipt-root .../831-e --output .../831-e/bound.json，exit 0；RCPT-ID 与 RCPT-ID-F 全部准入，16 条 use 路径、三 feature 与双 source 负控通过。47 pass、0 fail、0 pending，1 recorded 为 SRC-P4c 旧成员无残留。汇总 SHA256 21fc719bfc98c7aaab45bcff07b5e658a8861254f5d13f2eaa5e8fd12ae638cd。四仓正式关口仍独立核验。

### 2026-12-12 · T-01 Web 预检、桌面重放与计时

- 用户裁定仅两项计划 1324、1336 的真实产品启动、打包、跨进程重开或实际编译端到端验收单列，保留断言、计时与原超时。新增日常用例仍含子进程限 10 秒。831-d 与 bundle-check 失败轮的 6 个专属 target 核实后 cargo clean，合计约 23.5 GiB，保留执行记录。
- AutoWeb cbef764 以四仓 web owner 选项 cargo nextest run --locked --offline --no-fail-fast --no-tests fail，399.218s，189/192、2 skipped，3 项 http_generation 在 canonicalize 工作树 target 时遇到 OS error 2。外置 CARGO_TARGET_DIR 不会自动创建测试内指定的 target，补建真实目录后按 binary(http_generation) 原断言重放，3/3 退出 0，227.045、10.984、9.711s，合计 247.740s。该预检不替代正式四仓汇总。
- Windows 解锁后，同一 ui-owner02 二进制以 --exact 串行重放，剪贴板读回和窗口区域穿透通过，标题栏拖动仍失败。屏幕 3840×2560，窗口 DPI 216，SendInput 成功但前后矩形同为 (80,80,1400,900)，保留为待定位，未归入锁屏豁免。

### T-01／T-04 核对 UI 存量与 Linux 专属回归

- 对照 ui-owner02 与原 required_listed 3101 项，现役完全同名 1958、既有媒体迁移 10、已定位删除记录 1133。原 required_active 3083 中相应为 1954、10、1119。现役列出 2378（新增 420），活动 2373（新增 419），另有原条件忽略 5。未用新增数量与退役数量相抵，保留旧清单和未决门槛。
- 在指定 192.168.29.131 核对 ui-ime-eg 的 linux_ipc.rs、linux_ipc_tests.rs、rqhost.rs、rqhost_ime.rs 与 1324 AutoUI d3a4d21d 四文件 SHA256 逐一相同。sdk-target/debug/deps/auto_ui_runtime-a85ec12add0b8eec 的 SHA256 为 1d7726a5cc867cb89ab03cc0712072f224d5824ddd5daf83eaf001e3fe5b31bf。--test-threads=1 ui::desktop_protocol::linux_ipc 首次 7/8（0.10s），自选 XDG_RUNTIME_DIR 过长，stale_socket 的真实 bind 被拒。缩短到 ~/plan-artifacts/plan-1336/i2，权限 0700，二进制哈希复核不变，串行 8/8，0.11s，1038 filtered。覆盖双进程共享段与 UDS、单实例、失效套接字和存活监听、长度越界拒绝、名称与清扫。前次 wait-test 与 ui-ime-check 分别 1/1（0.02s 与 0.00s）。无 Linux 用例在 Windows 执行。

### T-01 原断言归属与 T-03 输入核查（2026-12-12）

- git grep 排除历史说明后，web-port-probe 的 isolation_probe、policy_probe、response_probe、response_observation_probe、upload_probe、legacy_probe 六份 Python 历史对照均无现役调用。t02_session_probe 仍从 t02_closeout_audit 导入 ports/get/ready/stop 四个通用辅助函数，未执行其旧 VM main。保留历史路径供断言溯源。活跃端口、配置优先级、失败后再服务、相互独立的关闭与交错启动由 t02_session_probe、metadata_gap_probe 与 service_state_probe 覆盖。
- 区分 transport 的真实业务与已移除 VM 私有计数。lang-web-e2e 的 111 项分别为 349 四项、705 十三项、707 五项、729 二十四项、730 二十三项、734 十二项、736 十一项、776 九项、781 十项。另核 AutoWeb 的计划 729 空闲看门狗与 EOF 请求许可、730 取消及超限回收、776 SSE 断开释放、独立观察一次终结、日志 drain/join。旧 stdnet 凭据、调用者 generator 键与 VM 任务表只在历史对照，不计现役成功。正式四仓门仍待完成。
- 将 t03-07/0、05/1、04/2 的 2700 行 result.json 分别按 case 汇合。1699 个通过检查涉及 646 个 ID，三路共有 504、仅 AV 77、仅 AC 20、AV 与 A2R 41、AV 与 AC 4。共同 ID 上 suite、case_file、source、contract 摘要逐一相等。549 个多路 ID 的 oracle 摘要各路不同，须按 1337 对账实际预期及语义，不能把各自通过当成三路等价。t03-input-overlap.json SHA256 8ac867ef229bad4d4d49dbe7f5d37cdb2c127a13e9d674da56efd76c44190acc。

### T-03 · 2026-12-12 逐格返回值与诊断分流

- 在以上三个真实固定组的原收据上，用 t03-compare-declared.py 回查 646 个 Case ID 和 1699 个 Probe，逐一核 case_file 的原字节 SHA-256。对 549 个跨路线 ID 解析原声明。427 项正常返回，按 AV 的 exit、unit、text 或 object 与 AC 明示结果、A2R 的 value 行和业务 stdout 分开对照，一致。这里仅比较已声明值与输出。未把原文不同的 oracle 摘要认作相同，也未据此判定全部副作用与未声明通道等价。t03-expectations.json SHA-256 71b068345cab5166758a9c2b26b54c2895e9803c75f6d2f63900da48a695ff53。
- AC 的 ac_mn.rs 只在声明 stdout 时比对。AV 有业务输出而 AC 未声明的 114 项，执行 python -B t03-pe-replay.py，退出 0。按原 check、第一源文件摘要、mn-probe-receipt 和唯一 PE 绑定，隔离目录直接运行已产出的 exe，逐字节核 stdout 与 AV 预期、退出码与 AC 预期，核前后程序 SHA。114/114 通过，子进程共 17.6162 秒，最长 0.2843 秒。t03-pe-stdout/actual.json SHA-256 8e288786c0dc8646b859100dfb0ecfb76a0695c6f451cad031c2a686a9973c23。1091 runtime-log-streams 的 AC stderr 有运行时跟踪及原 [ERROR] e 行，未判整流字节一致。
- 100 项各端均预期诊断，82 项阶段与码一致，10 项 verify/typecheck 标签不同，6 项 lang.error 对 a2x.program-exit，借用逃逸和移动后使用 2 项为 verify 对 backend/a2x.unsupported-expr。另 20 项 run 陷阱比对各端具名错误及 A2R trap 输出，含 1084 null-boxed-callee 的前置 got 行，AC 对应 collections.exe（6411a353932d738106a11bf6b944ab9a505c827a2b0bb918c200ce38fc7f736c）直接运行退出 73，stdout 为 got 加换行。其余两项 1145 move-transfer-value、repeat-move-keeps-source-live 在 AV/AC 为 verify/mir.ownership-required，A2R 返回 7 和 14。继续阻止 AC-03，等 1337 明确诊断及语义、重验受影响格。

### T-01 现役清单冻结、四仓执行与业务补测（2026-12-12）

- 用户批准按已归档的退役范围逐名核销，冻结并执行全部现役清单，补测适用业务。fe035ef31f 保留历史清单，按原文件与删除提交核对缺失的 1,133 个 ID（1316 旧宿主 24894344 共 1,114，1315 旧转译器 9d2c6e9e 共 17，1320 旧会话 f1df03b0 共 2，含原忽略 14）。退役项不计通过。AutoUI 2b33428f 现役列出 2,378，启用 2,373、原忽略 5，新增 420 其中启用 419。另核 10 项媒体迁移。四仓校验器 `python -B scripts/test_four_repository_fixed.py` 17/17，1.550s，清单 SHA-256 ca2180dd47c8816130cd35ad678d09e1f865694bbfb0f1cdfc153b47f99fb6c7。
- `python -B scripts/web-four-repository.py --out <证据根>/four02` 438.931s，语言 487/488，plan724_native_kernel_stream_direct_api 状态 0，原二进制单跑 3/3。edc5b9a93d 单请求夹具声明关闭、错误直报并加正文断言。http_client 8/8，40.557s。four03 125.617s，487/488，plan727_execute_queued_cancel_returns_permit_without_gate 5.129s，服务器回收超时。7b84c06b42 在原 3s 内等已读请求信号，避免只占许可而尚未建连时取消。队列两例 2/2，0.838s，保留 5s 回收断言。four04 语言六组 78+58+5+62+116+169=488/488，媒体原条件排除 2，整段 124.201s，results.json SHA-256 0d127c76eb0ed28c55b6d9bff336e9f286baeac2831c88633fe24bb6884a8e2b。其余仓执行见下。
- 业务补测选 11 个集成目标，首次准备并发构建内存不足，单作业重试成功。owner-business/run01.log 列 49，执行 43，18 通过、25 失败、原条件排除 6。Todo 隔离目录、Gallery Store 的 St_Query 和 __age_store_call_GalWinQuery 以及脚本点击、输入、HTTP 等逐项追查。未计签收。
- 用户授权按审批和依赖接手前置。UI-180 已批准在原 v12 上执行，1324 已归档。1337 r2 等待前置交付后再确认启动，两条 .move 分歧仍保留。

### 2026-12-13 · T-01 业务与按需处理器，T-04 Linux 开发机

- four04 总计 1167.243s，退出 1。lang-web-e2e 111/111，实跑 223.097s。Web 执行前拦截 38 个缺失的 VM HTTP ID，逐名确认由 PLAN-1317 的 787af9582e 删除。eff5de046b 保留旧清单，另冻现役 194 项，启用 192 项、原忽略 2 项，退役项不给通过数。迁移到 lang-web-e2e 的 28 项要求实跑，对 729/730 改名做映射。web-owner-coverage.json SHA256 ec358accc5d19bdd65fb30014f390fc52b2c1790e30667dca121f22b22de0c47。python -B scripts/test_four_repository_fixed.py，18/18，1.802s。
- 11 个集成目标在默认按需编译下，run02 40/43，108.792s。两个 Gallery 页面缺 outbound 队列，Todo 仅导入 back.api、实际使用 ASE，误走异步 HTTP。run03 43/43，87.240s，原忽略 6 项。禁用按需仅诊断。AutoUI 261c92a8 单列断言一次完整缓存探针后仍要求三个原始单元。AutoLang 68a7559928 发布根 store 按需入口、保留组件转发与具名 store 调用链、补队列判断及 HTTP 所有者选择。缓存保存队列和 uses_http，故在 run03 之后把组件缓存版本 v6 调到 v7。新回归与 lazy/cache 共 14/14，过滤 240，2.748s，新增单例 0.011s。与 Windows v12 原件隔离。four05 按上述提交重跑。
- 专用 .131 恢复显示后在用户确认的 visus COSMIC 会话验 Nix 源构建 H 输出。dev-518～527 独立 PID 567925、568107；dev-528～535 RQ 客户端 568161、568231，宿主 568165、568236。上下与 Home 实键均 0→1→2→1→0，最大化/还原和再次加一后重开 0，四次退出 0，无组内进程。RQ 日志 adopt counter，末窗 daemon 退出。Counter ELF SHA256 3b5b05ce79dae6a4e48122109095b30acd8d6d4ea0a849082274fddea243dfe0，宿主 a57f8b6a8a4363cacc57bafe5020d4c2a3326ce4af600004。OS-062 各形态及负控分别取证。

### 2026-12-13 · r4 平台交接与 Windows 冻结

用户明确本轮 M2 只验 Windows ACE/AGE。1324 已归档，接受它的 Windows v12 原件、哈希和有效的分项收据。UI-180 交 AV 71 项与 A2R 28 项对照，分列产品业务和首屏覆盖。T-01 与 UI-180 主要修复落主后启动 1337，随后完成 T-03 同源复验及 T-04 退役和主线批量回归。增量标明源提交和运行身份，只重验受到影响的条目。不升级或重打另一套 Windows 基线。

此前 Linux 记录保留原始结论。OS-062 实施树 6/13、发行 001 5/10 和 OS-097 适用项转后续 Linux 任务。后续以各自提交与收据为准，本轮既不计通过也不要求其交付。01:40 停止专用机尚未完成的构建，未向安装机派发新包。

### 2026-12-13 · Windows 双轨收据与 M3 分界

用户进一步明确 Linux 发行版构建是 M3 独立里程碑。M3 由新计划先做全面支持再验证。当前 OS-062 等计划移除 Linux 验证义务，完成 Windows 复核后即可合入、归档和清理。§9 旧 Linux 实测及失败留作历史，不能作为 M3 交付依据。

[UI-180](../../../../auto-ui/docs/plans/archive/180-av-71-gallery-and-dual-lane-reverification.md) 复审 0e5f8d9a，归档 508158f0，AutoUI 3b5c94b4 与 AutoOS 723913a 已落主。1324 v12 三工具哈希相同，AV 40 示例、29 产品、2 画廊首屏实窗均核图，A2R 28/28 单列。输入增量 201f9a6d37da346b4bffc5cfc924eaa68346a1123643d790415b8c5a915268d7，详见 D:/autostack/plan-artifacts/plan-180/auto-ui/input-deltas.json。Photos 的 AV 检查使用单独的 split 路径补丁。业务要求仍依 1324 实测和受影响重验逐项核销。未把首屏或 1324 的桌面派发视为另一条路线的业务证据。

### 2026-12-13 · 阶段复审、M3 交接和 T-03 判据

- [T-02 阶段复审](../../reviews/1336-autoshell-phase.md) ea7767a8ff，AutoShell main 361eaca 接收 cd0d3a2，工作树实现无差异。保留最终旧参数负控与交付身份核对。
- [OS-062 r3](../../../../auto-os/docs/plans/archive/062-linux-native-rqhost-admission.md) 028331a 已完成 Windows 范围并清理。AutoMan 4618785 补充 UI 声明根，Notes 70cc028 接收 AutoOS 已采用的 78d2b4a。独立验收机经 VMware Tools 正常软关机，未删除磁盘。发行仓 001 r3 878ad51 归档预览交接，未签发发行版里程碑。M3 按实际候选另立计划。保留备份 refs/backup/m3/os-062-<仓名>-20261213，不从实验分支替换 Windows 源。
- V-03 适用性预核发现 [MIR 所有权合同](../../specs/auto-mir/owned-access-profile.md) 的 1035 增量规定纯标量 record 为 Copy，MIR MOVE 要求 mir.ownership-required。[AC 源合同](../../specs/auto-ac/source-text-record.md) 也限制 move 形参。两例 Boxed 仅含 int，应由 1337 核查表层语义和共享拒绝路径，不能凭一次返回值成功判定为可移动资源。

### 2026-12-13 · T-01 四仓原始实跑与 Windows 输入核对

- 同组 AutoLang 68a7559928、AutoUI 261c92a8、AutoWeb cbef764、AutoMan 95cfa2d、Down 6cdc263。四仓入口 four05 在媒体通道饱和用例超时，原二进制单跑 33.74s 通过。four06 双线程 1352.996s 退出 1，lang-web-e2e 110/111，慢下载下的 health 请求 766.967ms 超出 500ms。保留原上限。
- `NEXTEST_TEST_THREADS=1 python -B scripts/web-four-repository.py --out <scope>/four07` 用时 2061.377s 退出 1，原收据 SHA256 83c00694adedb2b05198dd9c2d238ab046715d784b952a3eb3bdba17f34d37f6。6 组 488 项全部通过（78、58、5、62、116、169），162.468s。lang-web-e2e 111/111，181.205s，AutoWeb 192/192，原忽略 2。AutoUI 列 2378，实跑 2373，通过 2372，原忽略 5，463.318s，唯一失败 drag_sim_captions_drags_scratch_window。未到达后续 owner 和总校验。
- 3840×2560、DPI 216，Win32 默认窗过程在标题栏 y+16 命中 HTCAPTION。SendInput 报成功，目标 (1060,96)，实读 (1329,1637)，静置独立探针位移 30×20 也未生效。a789f692 在两次按键前都核实光标实落点及窗口归属。独立 SC_MOVE 探针收到 WM_ENTERSIZEMOVE、WM_MOVING、WM_EXITSIZEMOVE，窗口 (80,80)→(600,428)，仅作定位，未计原手势通过。
- 按 r4 划出 Linux 专属工作树。auto-os-distro 3297080、auto-notes 742d235 无未提交及忽略文件，无活动消费者，wt-guard 均 clean，已移除两树和临时分支。前后校验对应 refs/backup/m3/os-062-<仓名>-20261213 均包含原提交。M3 新立计划决定采用范围。

### 2026-12-13 · T-01 续验与 T-04 公开入口预核

- 解析四仓跟踪的 Cargo.toml，含 target、workspace、改名以及开发和构建依赖。AutoLang 157、AutoUI 22、AutoMan 21、AutoWeb 3，四个旧包 auto-ast、auto-lang-core、auto-lex、auto-parser-api 的依赖零命中。fixtures-22.json 和 meta22-1835.json 的路径集合相等，22 份现有清单 SHA256 逐一匹配，locked offline 成功 22/22。三仓 ACE-metadata、closure、consumer 都通过，未决零。gate-1834 两组实跑 16+15，controls-b 早轮为 14+15，分别保留。
- tail08 按四仓原生 owner 合同续验。man-t 302/302，man-tcore 32/32，man-tc 267/267，man-ti 43/43，按原条件跳过 4/1/4/0。ui-tu 915/915，原忽略 2。ui-ti 28/28、原跳过 15，含设置持久化；发现时工具重链，SHA256 前缀 afae4d88→6b8ba1ab，需以实际工具重验该组。AutoUI c4d54e33 按用户批准，仅在显式指定 AUTO_UI_DOCK_MOVE_RECEIPT 且两次注入位移都报告成功、实读位置均未动时，驱动当前测试窗的 Windows 原生移动。drag-r11 实测 SC_MOVE 起止事件齐备，(80,80)→(860,1117)，大小仍 1400×900，0.856s。默认 SendInput 仍为原失败。four10 独立标注 four07 与 tail08 来源，校验未改包依赖、源码及原清单，不从旧失败项借用通过数。
- ace-source 与 ace-av 两组准备 1098.276s；首次未指定外置 prepared.json，退出 2。显式 --run-prepared 后 ace-source 1364/1364、原跳过 1，50.245s。ACE AV 在途。
- 公开入口预核仅使用原安装 CLI 和独立应用副本。public-matrix.json SHA256 a58d27d31ff7a35c60317c6b1fa5d6a313531d7409cc8652373f8c1d12bd0f6d，29 个入口文件对齐 v12 与 180，照片补丁另记，AutoScape 独立，28 项对账 rs。原工具 `auto run -r rs` 计算器 r1 驱动把加号写成索引 16 得到 213；按产品原测试改回 19，r2 8.223s 点击得 5 和 2+3 =，guest_dispatches=0。r3 6.578s 显式消息 4 次实际 Rust 派发得 5，受检帧仍为 0，保留阻塞。追至非 HTTP 包缺少受检视图回写。v12-delta 仅从原 input-revisions.json 提取原五仓用于独立增量验证。
- 纸牌和扫雷各在无模块缓存目录实际生成 Rust、编译和出窗，模块哈希匹配加载收据。皮肤切换及 24 张余牌，首格翻开、游戏状态、旗数与覆盖数分别通过 21.094s、4.796s。导入 store 保持受检会话所有权，guest_dispatches=0，未计成 Rust 消息派发。系统监视器 r1、r2 复现自动计时与手动控制混排超时，保留待复核，见 1324 的 mon2v12 和 mon5v12 分项判据。

### 2026-12-13 · 四仓验证收据与实际工具

- 组合收据 admit12/receipt.json SHA256 acf042d59dcee9d741915f17dd72f791b681d912b9df737a2976116466a92f02。AutoLang 68a7559928、AutoUI c4d54e33、AutoMan 95cfa2d、AutoWeb cbef764、AutoDown 6cdc263。原 four_repository.validate 逐项按当前源码重新发现、校验实际终态、旧 ID、工具及源码约束，通过并退出 0。含跨组重叠的 4751 次执行，分别为语言 488、联合 Web 111、AutoWeb 192、AutoUI 2373、AutoMan 302/32/267/43、UI 代码生成 915、UI 集成 28。原跳过及退役条目不计通过。
- 保留 four07、tail08、four10 原始结果。复用前缀只涉及未变仓，三份 Cargo.lock 无 auto-ui-runtime 依赖。tail08 后仅改 cfg(test) 的 native_dock_events。four10 实跑 UI 全清单 2373/2373（494.385s，原忽略 5），SC_MOVE (80,80)→(900,1172)，大小不变，真实起止事件齐全，SendInput 未过另列。ui-ti 28/28（21.182s，原条件排除 15）。发现阶段重链后原先记录的工具摘要不再适用，four10 总判定保留失败。工具文件修改先于发现结束，执行前、中、后均核到 SHA256 74772d6da9cd84dcb8848a10bee66a3f12cfeb22d62e4d25d6ad83bb26074f26，设置源码、DLL 和服务未变。admit11 继承外层 CARGO_TARGET_DIR，引起多余 --target-dir，被原命令比对拒绝；admit12 按正式入口清除该环境后重新准入。仍须把工具签章时间点对齐发现完成后，避免冷启动误报。
- ACE AV 原准备档 SHA256 9e205c737db750cb7484adac9ed0f058153a52da4491a16443e7831f0d0202e9。原 1800s 父限退出 124，2492 启用、原忽略 1，1126 个已通过，未到终态 1366，失败终态零。固定测试驱动复用同档，仅补未完成 ID，开跑前对比原集合差集，原配置和单次截止保留。
- 025 在原 v12 rs 入口分两次独立编译。r3 显式送 Tick，控制序列 8 项终态 Ok，暂停前中后 sampleSeq 2→2→3，恢复采样后 CPU 曲线改变，46.181s。关闭时下一次自动 Tick 在途取消，进程回收。r4 仅设速度和性能页，自动 Tick 3 次，sampleSeq 2→3→4，渲染 500 帧，20 核 Windows、32580 MB、CPU 及内存折线可读，66.708s。每轮实际 DLL 身份与模块一致，结束码 0，无子进程遗留。

### 2026-12-13 · T-01 三仓阶段合入及 T-04 本地状态核查

- [三仓独立复审](../../reviews/1336-delivery-owners.md) f49b8cdf44。AutoWeb 9d26397、AutoMan 61a5239、AutoUI 7b307539 已接收 cbef764、95cfa2d、c4d54e33。合入前后其他待提交路径不变，未推送。语言侧待实际工具绑定修正。
- 公开 `auto run -r rs` 隔离试验。v12 计算器在点击后虽显示 5，但 Rust 处理器 0 次，直接消息调用 4 次但显示仍为 0。按原源码指纹提取五仓，仅叠加状态投影补丁、锁定离线构建 auto-ui-tool，不替换 v12 安装件。CLI、SDK 和产品 tar 仍验 freeze-v12。通过执行跟踪确认选择的工具，核 rustc、加载 DLL 摘要、帧、业务值、进程退出。收据在 plan-1336/public-rs。
- proj1 工具 dbe6cdfd16a3。点击和直接消息两独立进程分别 7.345s、5.803s，均在 Rust 处理 Digit、Operator、Digit、Equals，显示 2+3 = 5。系统日志新增两条后仅见 2/5，Rust 私有列表未经过受检 Init。画板 saved 为 1，原预期 0。保留失败。
- proj2 工具 1c5eff85b4c4。核完整模型和派发前两端单元值。系统日志 5.043s 读到 5/5 和首行时间 12:00:01。时钟 12.790s、启动器 59.258s 也通过。三项均为真实 A2R 模块、受检会话处理事件，不计 Rust 处理器调用。计算器点击 8.223s、消息 7.085s 各 4 次，图表 30.198s 五次。最终再限制仅实际走 Rust 时回写，避免状态不一致回受检会话时重复投影。AutoUI eaeb8556，对 v12 补丁 SHA256 7a543ddf0ea11aeceba71deb4b361da452b98af29c76087ccd5c41329da04162，工具 adcfd9bf77494a1c8f84317a5bf4adad1ab12d83885671ea7f39300adfb2f794。四项本地、HTTP、共享状态用例 4/4 1.292s，单项最长 0.405s。初版探针语法错误和参数借用编译错误均已修复。保留原编译告警。
- 真实冷编译单列。Tetris proj1 468.088s，得分 33，失焦暂停与提示通过。脚本误报 rustc 残留，pid-reuse.json 核 PID 39052 在 03:18:44 为编译器，应用退出前 03:21:16 已被无关 Chrome 复用。原收据 53c74b3a0b92 保持，后续校验创建时间。Todo proj1 159.489s 新增 Ship ACE Todo，POST/GET 200，SQLite 的 work_items 仅 (1, action, Ship ACE Todo, todo)。二者仍由受检 store 持有。天气 proj1 23.169s 离线切换 5 项，后续核状态分支。日历首轮缺同版 workitemsfp，补全同一归档依赖继续。

### 2026-12-13 · T-04 先核销再补测，Windows 逐应用对账第一版

本表取代初始 public-matrix.json 的 pending 占位。只列每项实际证明的范围。逐格索引 plan-1336/matrix-audit-1.json SHA256 b2369563e6d884ef550d1070769bbefa797b93378387a028e6c518e8e2f39d86，含各归档 SHA、入口源指纹、原测试名、原证据摘要、AV 命令、A2R 轮次、RS 命令脚本与 DLL 摘要。复核脚本 matrix-audit-1.py 退出 0。

- [1324 §9](1324-m2-windows-app-acceptance.md) 及 plan-1324/windows-audit.json（26fe595eb2ca7cb6fb0fd3a6159d5bdf3077c703a948030aede62915e2046534）核销 29 个注册项。原 27 应用合计 123 个具名用例，含负控。另列 A12 计时与 A15 三项。测试名按冻结 tar 对照，历史原日志已随 1324 清理的部分仅引用归档结论及哈希。正式安装、重装、交换失败和损坏恢复见 1324 第 506–508 行，V-NEG/B-A01 5/5，A01 借 A13 真看板。AutoEdit 16fed8d 独立于 A10，接受原 AV/RS × merged/split 标签、保存重开与失败对照，见第 290、324、387 行。均不再重跑。
- [UI-180 §9](../../../../auto-ui/docs/plans/archive/180-av-71-gallery-and-dual-lane-reverification.md) 复核 29 份公开 `auto run -r av` 的结果、截图、完成轨迹和正常退出，另接 40 示例和两画廊。A2R 五轮 report.json 全部复算，实际 `auto-ui-tool --internal-vm-exec-ace`、AUTO_UI_ENGINE=a2r、merged，28 个唯一应用有生成 Rust、DLL、首帧、退出 0、无错误。仅作内部启动证据。A29 仅 AV 与独立原生，不列 RS。
- 表中首列对应 1324 编号。源码为冻结产品 pin，箭头指 1324 另验增量，未把增量倒填成旧包。AV rN 与 audit 编号分别查 plan-180/auto-ui/runs/app/应用/rN/result.json 和 auditN/report.json。实际输入看 input-deltas.json，A22 的 AV 为 c152385 的 split，内部 A2R 为原 pin。工具共用 v12 auto.exe 20e3591c98aa、auto-ui-tool d207573581e5、ui-desktop 307e18dda9ff，冻结清单 498d1ee90631。
- 业务列按“工具轮次·1324 归档行号 · 原用例数 · 核心断言”标明。公表示另有公开 AV 业务，公早为 v2，8 为 v8，12 为 v12，增为归档对应的独立修复。第 483 行五项由 377830b 增量 CLI 3a8581e5002e 对接原工具。其余采用 AV 真实包业务或具名原生业务，结合公开 AV 同源首屏及第 524 行包面等价审查分别核销，未声称均为公开 CLI 端到端业务。时钟旧脚本 1/4 只计实窗；视频保留 D3D12 首次超时，按 GL 验收。设置按 DLL 实际注册和守护进程核对。
- RS 仅接收本轮实际 `auto run -r rs` 且生成编译、模块哈希、业务、退出和回收可核的结果。r 为原工具，proj1/2/3/4 对应 dbe6cdfd16a3、1c5eff85b4c4、adcfd9bf7749、3fdf4683a53c，目录 plan-1336/public-rs/产品仓/轮次，A09 属 auto-os。会话表示已载入 Rust 模块，由受检会话执行对应动作；Rust 表示另实测 Rust 处理器调用。A06 按 PID 更正记录核销。A16 首轮固定时序未保存，改等原消息和绑定后核到闰日、revision 1、落盘标题与时间。A18 目录未读回，A26 对账时在跑。
- 本次核销 14 个公开 RS 基础业务，尚差 14 项。只补表中缺项。已有改动只核对应影响，例如 A08/09 的增量属于桌面注入，RS 仅核独立窗口，A14 对账离线操作，A23 对账画笔，分别不替代联网查询或偏好恢复。若后续增量实际改变已核操作，在最终核对里单列。未清项不允许删除对应旧选项。

| 编号与应用 | 源码 | AV / 内部 A2R | 1324 业务依据 | 1336 公开 RS |
|---|---|---|---|---|
| A02 auto-musk | fc432952 | r5 / 1 | 12·461 · 4 · 计划编辑、重启、断线恢复 | 缺 · 联守护进程写记录 |
| A03 jade-garden | 84f67df7 | r5 / 1 | 12·461 · 4 · 创建收藏集、文章保存 | 缺 · 隔离文章创建与保存 |
| A04 auto-term | a6a554bb | r5 / 1 | 12·461 · 3 · PTY 中文、调整尺寸、关闭 | 缺 · 绑定终端 DLL 收发 |
| A05 037-klondike | 55ee475e | r5 / 1 | 8/12·434/525 · 4 · 发牌、移动及皮肤 | r1 · 会话 |
| A06 036-tetris | 7d6f8375 | r5 / 4 | 8/12·434/526 · 4 · 旋转、消行及暂停 | proj1 · 会话 |
| A07 038-minesweeper | d73328bc | r5 / 1 | 8·434 · 9 · 揭格、旗标、胜负 | r1 · 会话 |
| A08 028-launcher | 92ff75c3→7d20c1e | r5 / 1 | 8/增·544–546 · 4 · 搜索派发、重复选择及重开 | proj2 · 会话 |
| A09 039-syslog | 4b9448dd→b3b489d | r5 / 1 | 8/增·544–546 · 4 · 筛选、暂停、恢复真实日志 | proj2 · 会话 |
| A10 jade-edit | ec88a9b3 | r5 / 2 | 12·461 · 4 · 工作区编辑保存、只读拒绝 | gap2 · 会话，落盘 |
| A11 011-calculator | 68588862 | r5 / 1 | 8·434 · 15 · 四则运算及错误处理 | proj2-click,proj2-send · Rust |
| A12 012-clock | bb8684d0 | r5 / 1 | 公8·438 · 实窗 · 倒计时、秒表计圈及停止 | proj2 · 会话 |
| A13 013-todo | 6333ada0 | r5 / 3 | 公12·514 · 4 · 看板新增、R6 切换恢复 | proj1 · 会话 |
| A14 014-weather | 44d3f736→bdbc070 | r5 / 1 | 12+增·538 · 4 · 离线切换、查询并发 | proj4 · 会话 |
| A15 015-notes | 78d2b4a7 | r5 / 5 | 8+增·429 · 另3 · 新建、保存、重开、锁冲突 | proj3 · 会话 |
| A16 016-calendar | 51155843 | r5 / 4 | 12·450/454 · 4 · 闰日创建、跨月编辑及删除 | proj4 · 会话 |
| A17 017-chat | 3b433f53→7849a0a | r5 / 3 | 公增·483/520 · 2 · 注册校验、登录和重开 | 缺 · 用登录增量提交注册 |
| A18 018-book-reader | 1a43f349→970d04e | r5 / 3 | 公增·483/502 · 2 · 书库、目录、正文及阅读进度 | 缺 · 已启动，目录错误；验证相对路径增量 |
| A19 023-realworld | de362710 | r5 / 3 | 公早·397 · 3 · 中文草稿保存、重开读回 | 缺 · 切作者页并核草稿接口 |
| A20 030-video-player | d42318bb | r5 / 1 | 8·442 · 9 · GL 真 mpv 播放、拖动及回收 | 缺 · GL 播放、暂停及回收 |
| A21 020-music-player | 34a1666c | r5 / 1 | 公增·483/550 · 4 · 真 mpv、切曲及重开 | 缺 · 播放、暂停及回收 |
| A22 029-photo-gallery | d9b0b96b→c152385 | r13 / 3 | 公增·483/557 · 4 · 扫描、筛选、收藏重开 | 缺 · 同版相册增量扫描并筛选 |
| A23 031-paint | bea698c9→f1dc351 | r5 / 1 | 8/增·551 · 4 · 画笔、撤销、保存重开 | proj4 · 会话 |
| A24 025-sys-monitor | 8472ea24 | r5 / 1 | 8/12·552 · 4 · 计时采样与暂停恢复 | r3,r4 · 会话 |
| A25 026-database | 45e33c04 | r5 / 3 | 8/12·531 · 4 · 只读 SQL、表结构与拒写 | 缺 · 打开只读样本并查询 |
| A26 027-file-manager | 47d26b49 | r5 / 1 | 12·450 · 4 · 目录导航和文件操作 | gap2 · 会话，导航和展开 |
| A27 024-charts | 008d8d5f | r5 / 1 | 公增·483/553 · 4 · CSV 导入、错误恢复及导出 | proj2 · Rust |
| A28 os-config | 1afc7198 | r8 / 2 | 12·459–460 · 4 · 设置、服务及持久化 | 缺 · 隔离设置和服务读回 |
| A29 auto-scape | c53af8dc | r5 / — | 独立·468–469 · 4 · 原生页面与下载交接 | 独立入口 |
| A30 auto-get | d601ef96 | r6 / 1 | 12·466–467 · 4 · 下载服务、交接及错误诊断 | 缺 · 隔离下载中心请求 |

### T-01 和 T-04 增量对账 · 2026-12-13 第二批

四仓前段分别落在本地 AutoWeb 9d26397、AutoMan 61a5239、AutoUI 7b307539 和 AutoLang d89ca1ba64，另有 AutoUI 02722d41 的投影修复。复审批次见 docs/reviews/1336-delivery-owners.md 和 1336-windows-front.md。原 ace-av 2492 启用，1 忽略。第一轮 1126 绿，补集首轮 949 绿，SQLite 3 个因缺少 DLL 失败。离线构建同源 ace-sqlite-provider 后，补集第二轮含 SQLite 3 个均绿，共新增 137。三次均触及 1800 秒父截止，累计 2212/2492，未完成的 280 个仍需核对。四仓的工具绑定修复须等冻结归档使用完后再提交。

公开 RS 基础业务累计 16/28。下列两项使用 v12 原 auto.exe 和 UI 增量 3fdf4683，rs-gap2.py 逐项核编译进程、模块哈希、实窗、分派和退出。两项 guest_dispatches 均为 0，状态由受检会话持有。未重复注册、画廊、安装、恢复或已过的独立业务。

- A10 第一轮 Edit 早于 OpenFile，测试数据含转义换行。沿用原始字节和 500 ms 节拍，OpenFile → Edit → ActSave，保留标题，落盘新正文且旧正文不再存在。239.817 秒，退出 0，零残留。public-rs/jade-edit/gap2/receipt.json SHA-256 157d3c1b72808dddd6008874f5f956dddbde74e9de37d88d748b6dd936350fe0。
- A26 第一轮在第三次 Tick 后发 NavTo，第四次 Tick 初始化时回到根。恢复原 100 ms 节拍，在初始化后导航到 alpha_dir/sub1/sub2/leaf，核绝对路径与 CrumbsExpand、crumb_gap=false。134.970 秒，退出 0，零残留。public-rs/auto-explorer/gap2/receipt.json SHA-256 717477839358e1a8390c676992698c757772ae3189eed8c146c0e169b1fcd0f9。
- A04 首次后端 HTTP 500 / ExecutionWall，仍缺终端实交互。另缺 A02、03、17～22、25、28、30。

### T-01 / AC-01 复核结案 · 2026-12-13

22 份失效清单的逐文件归属、原业务、负控、四仓各腿和身份详见本节前述记录及 admit12。核验组合收据 SHA-256 acf042d59dcee9d741915f17dd72f791b681d912b9df737a2976116466a92f02，outcome=pass，lang_web_e2e.run_exit=0。签章时机修正 c9bd710d93 通过 [绑定复审](../../reviews/1336-discovery-binding.md)，合入 1233183448，SD-01 落在 aced761904 的 [四仓合同](../../specs/repository-boundaries/web-four-repository-delivery.md)。cargo t web-delivery-controls generated-delivery-controls 退出 0，执行 19/19、15/15，路径、内容漂移和失败传播负控保留。四仓业务没有重复执行。窗口移动采用用户批准的 Windows 原生移动路径，SendInput 未通过的事实不变。

ACE 补集第三轮使用 ace-prep01 的同一 nextest 归档 9e205c737db750cb7484adac9ed0f058153a52da4491a16443e7831f0d0202e9。av-remaining.py 在运行前核源码和已准备工具，重新发现集合必须精确等于原清单减去已通过项。第三轮 280/280、零遗漏、退出 0，av-remaining/batch-3/result.json SHA-256 6cac573a7d71b5504f448ebf0eb887c181fd918592243d7ca742a4c9625b001d。去重为 1126 + 949 + 137 + 280 = 2492/2492，原忽略 1。首轮及前两次补集的父超时保持 FAIL，未改原门限，未把合计当作单轮全绿。SQLite 需先在同树准备 ace-sqlite-provider，主线验收前需核供应文件。

### 2026-12-13 · T-04 补测第三批与 T-03 AV 组

沿用首表与第二批 16 项。以下均为 public-rs/<仓>/<轮>/receipt.json 的 SHA-256 前 12 位，实际 auto run -r rs、生成模块、进程退出 0、回收和 evidence.json 逐项核实。合计 25/28。以下 9 项的 guest_dispatches 都是 0，业务仍由 checked 状态层执行。Reader 是启动时加载真实书库及偏好，不计人工点击。原 v12 未替换，gap3 CLI 相对路径修复单列（AutoMan 92a1acb + 377830b，eb7c12be4287898b14834c21b612b7a1fe917e60b6486bbdd068ad1abd777f72）。媒体保留 v12 UI 工具，其他投影增量及应用覆盖按各自 identity 对账。

|行 / 仓|轮 / 哈希|秒 / 帧|原业务|
|---|---|---|---|
|A04 auto-term|gap2 bec1784c48d7|18.972 / 79|100×30、切配色。gap1 HTTP 500 ExecutionWall 留红|
|A17 auto-chat|gap3 58b45929f866|63.539 / 10|7849a0a，TestChat 注册后核对身份|
|A18 auto-reader|gap3 057c3f6a862e|191.800 / 3|970d04e，偏好已载入、真实样书与作者读回|
|A19 auto-blog|gap1 d01683f95261|90.935 / 12|GoDemo、GoAuthor、三个接口|
|A20 auto-video|gap3 7364a8397bcd|16.052 / 146|实际 mpv，原验收方法验播放、跳转等|
|A21 auto-music|gap3 f69a2cea2616|20.988 / 176|实际 mpv，原验收方法验跳转、音量、收藏等|
|A22 auto-photos|gap3 2ad7faaa97a1|96.369 / 19|c152385，split 实扫、升序、检索 sunset|
|A25 auto-database|gap2 0e516a6464fb|92.429 / 711|gap1 打开事件晚于查询，保留失败。重放先打开再查，核两行|
|A30 auto-get|gap1 de78f669b0bb|37.823 / 183|独立 downloads-service + 本机源，任务可见、选中|

A02/A03/A28 待独立后端和公开调用核验。不重放 1324、180 等价格。固定 ace-source 1364 通过、原忽略 1。ace-av 使用 ace-prep01 同一归档 9e205c73，按原 ID 扣除已通过项分轮续跑，三次父限时 1800 秒退出 124。首批续跑 3 个 SQLite 缺 DLL，原树 cargo build --locked --offline -p ace-sqlite-provider 1.07 秒生成 17d1fa1e 后复验绿。av-remaining3.log 末批 280/280、1460 秒，去重 2492/2492，原忽略 1。分轮通过与最终主线回归分别计。

### 2026-12-13 · T-04 旧参数删除前检查点

首表 14、第二批 2、第三批 9、本批 3，公开 RS 业务合计 28/28。末三项均有独立 daemon、rustc 进程、evidence 引用的实际模块 SHA、A2R 帧、退出 0、无遗留子进程和 daemon 关闭证明。guest_dispatches 均为 0，沿用 checked 状态层口径。未重复桌面注册、AV 首屏、A2R 内部出窗或安装回退。公开 AV 及原版本等效业务按首表说明核销。下步仅在 Windows 的 run 渲染器参数层分别拒绝 vm 与 rust，保留后端选项和冻结原件。

- A02 auto-musk/gap3 0078da0c7676，20.978 秒，953 帧。OpenPlan、创建、修改标题及正文、保存和查文件。Musk 服务从隔离源离线构建。
- A03 auto-down/gap4 41c42be5b201，33.348 秒，979 帧。创建集合、文章、保存及检索。原验收脚本默认 release 服务 D:/autostack/auto-down/jade-garden/back/server/target/release/jade-garden-back.exe（8192ff314a96a7af56f67e7e184b580bba78d4ab1d9162b49d720e0813adad9f）逐字节复制，未声称可由冻结源重建。gap3 未进入产品即缺 Python import。另行尝试全源码构建返回 101，旧 JADE_GARDEN_SERVER=vm 分支仍引用已退役的 auto_lang::vm 和 run_file。保留源码构建失败，归 AutoDown，产品默认 axum 已实跑。
- A28 auto-os-config/gap3 e22f3064e61e，450.645 秒，421 帧。真实外部后端冷链，位置、透明度、主题、策略，读取服务接口和变更后文件。服务构建明细见 rs-daemons/builds.log。

### 2026-12-13 · T-04 Windows run 渲染参数增量

AutoMan aaf6db1 只改 cli_spec.rs（源码 603c904bcf69b712945373be61d451613b5eca050f6f8738500c911b489d406a，实施树和隔离编译输入逐字节相同）。v12-delta 保留原 CLI 增量 auto-relative.exe，另以冻结依赖及相对路径修复编译 CLI 38729a76ff27f6e2a27d11fe09a1aaaa94e32e47e672c81420159e9cc057ed5e。Windows 的 run 及 r 别名在 clap 层拒绝两种旧渲染参数。未改 build、trans、api、server 或包后端。实际 run -r vm、r --render=Rust 均退出 2，分别 ace.ui/vm-retired、ace.ui/rust-retired，均无入口 trace。cli-post-rs/checks.json 正控 run -r rs 退出 0，核真实 a2r 模块、Ask 后 value=42。

- cargo test --locked --offline -p auto --bin auto --test plan005_av_ui_cli --features mpv-widget 按名过滤。新解析测试 1/1，原帮助、RS split 分派 2/2。旧 VM 控制首次未配工具前置失败，显式 AUTO_UI_TOOL_BIN 后重放 1/1（0.10 秒），空 bin 0 不计。AV 原组后端准入、冲突参数、merged 真实读回 42→73 三项 3/3（6.77 秒）。保留 --server rust 解析与 api: "rust" 两类工程判据。rustfmt --check 仅旧 install 帮助行 854，变更范围与 diff --check 干净。此为退役增量，主线批量及复审尚待。

### 2026-12-13 · T-03 语言差量与 T-04 CLI 落主

- 1337 cd9cadaf54 以同一工作树、同一批准备输入启动 par2-run。原 44 文件 716 Case 中仅 6 个 Case 有变更，原 2 个权限正文和 stdout 均保留。AV 首次 627/628，py.float-args.1129.torch-lr-computed 的准备阶段超出原墙钟预算（原诊断 av.resource.execution-wall）。以原 auto-case ad90b8194a50、av-worker 98b632a1b620、同一输入及预算，仅加 --case 过滤该项，10.530 秒 PASS，execution_key、identity、check 逐项相等，binding SHA-256 efed1bfd5946339333b8f3fa4de525359912e583a9962c5ad1163da892b50c35。原组失败保留。AC 530/530，A2R 545/545。三端 1703 个已执行检查，648 个唯一源 ID，506 个三端均启用。核所有适用行的 suite、文件 SHA、source 与执行结果。
- 549 个多路线 ID，427 个值/输出全匹配，20 个运行陷阱匹配，102 个诊断含 82 个阶段码相同、10 个阶段不同、10 个诊断码不同。新增两个 .move 例均在首个非法转移拒绝，A2R 不再返回 7/14。three-backend-expectations.json SHA-256 f4626abf312b9abd32436b8b1e661b4a2da6fe50feaa9e4147ea925b34802c29。AC 114 个 stdout 检查逐一对照旧 PE，25 个除 PE/COFF 时间戳四字节外整件相等且原输出及退出断言相同。其余 89 个隔离执行 89/89，9.2134 秒，SHA-256 a0ba86b9d6bde81f13617ad13c074cdf92d91ae3e57c2279203312d2bf3e798d。1084 null-boxed-callee 单测另核新 PE 5eb66e405aed，退出 73，先输出 got 换行。1091 原生 stderr 保留 PLAN-1067 运行时观测行与业务 [ERROR] e，未声称原始字节相同。
- [Windows 旧渲染参数独立复核](../../reviews/1336-run-renderers.md) de7388d0ba。AutoMan bf2d976 合入 aaf6db1，caf1e82 沉淀 docs/specs/cli/windows-run-renderers.md。保留 v12，与退役增量分开记账。剩余独立组及最终主线回归另录。

### 2026-12-13 · T-03 接收 1337 / AC-03

接收 [1337 归档](1337-m2-test-discovery-and-regression-closure.md) ae2886e28c，[独立复审](../../reviews/1337-windows-test-closure.md) 61b5a9e44c。AutoLang 3dc01b425c 与 AutoUI 20ade868 实际落主并逐文件核对。直接 AC 原生 41 正例及 3 项原负控、ace-native 530、ace-a2x 680、语义 301、源码 1364、适配 129、AV 2505 个有效终态，原始超时及更正见 1337 §9。汇入三路线 1703 项、实际 PE、FFI、调度和 1324 AGE 三路线业务，支持范围内未决语义差异归零。具体入口与原判据见以上逐格记录，原条件排除维持。原候选四组 4+5750+12+32 共 5798 个文件复核完整清单及逐文件哈希，freeze-v12.json 498d1ee9063100a48408adf8309700660831163e9899489d3aae901dc8242c54。未换包。

T-04 尚须在主检出合并执行 PLAN-1010 等待的 Windows 批量回归。D 盘曾低至约 10 MB，自动审批拒绝删除 rs-daemons 缓存（blocked by policy）。只对非链接、单硬链接的本计划编译文件作可逆 NTFS 压缩，rs-daemons/target 4437628296、fixture-target 27364373845 字节逐文件对比压缩前后 SHA 相同，v12 无改动。

### 2026-12-13 · T-04 首轮主线批次与分段复审

- 07:51 主检出单实例 cargo t all --prepare-only，首轮 417.098 秒。1341 归档使 HEAD 改变，原清单未投入运行。核六份文档变化后重新准备，2e55a572ee9a60b320da3f928225b64f9b9f099d 的 win-all2-prep 36.678 秒，SHA-256 27ec02b3663c60a21064c5a5cc2015e1f132fa0a2e25cbbbe798e7be96469c34。cargo t all --run-prepared 149.136 秒，退出 1，win-all2-run/results.json SHA-256 65306458949f6afd6f74a25ec834b466c24a60dcda171452bd55803e76395016。36 组中 33 通过，3 失败。已核 1255 旧红涉及的 auto-test-cases 和 auto-tool-execution 均通过。暂不推进批量 covered_commit，1010 等待同一批签收。
- auto-generation-core 57/58，失败为 workspace_explicit_roots_fail_before_overwriting_manifest。执行人指定 AUTO_GENERATED_TARGET_ROOT 前遗漏建目录。预建隔离目录后用原 archive-33.tar.zst 仅重放该项，0.170 秒通过。保留无效路径拒绝与原清单保护断言。gen842-check.log SHA-256 db78eb88c5c8db235b2802be242b9c650a3a0e3776778c888439043da5cec2f8。
- infra-fixed 有两类原因。测试子进程继承的 Git 临时配置缺空值，后续仅在离线测试进程设置 GIT_CONFIG_COUNT=0。另有控制用例仍指定已删除分组。实施树 c678bf5c13 只改 scripts/tests/test_fixed_groups.py，绑定现役命名空间、分包、同配置合并及 HTTP 限流。第一次定向仍错误预期 auto-lang 工具为空，按当前约束显式断言仅 case-parent，cargo t infra-fixed 115/115，墙钟 15.762 秒，infra-fix2/results.json SHA-256 c7a0e1a20da74419133bb060843e025fc7efda9d13b3dc8670465f5612d7448d。
- 分段复审。对照 c9bd710d93、c678bf5c13 及主线的三个脚本，选择与调度代码未动。检查真实自动发现列表、全量域边界、去重、包隔离、命名空间子树、ignore、安全过滤、资源约束与目标目录。保留所有原测试 ID，增加退役名缺席检查。无新增忽略、超时调整、编译警告或调试出口，git diff --check 通过。仅批准该控制用例变更，整体复审仍待 T-04。
- case-pilot 的 21 个源 ID、24 个检查全部返回 1317 的具名退役诊断，13 个 avm 和 11 个旧 a2r。原始 29/result.json SHA-256 90ff003604d635f9ecd1744888b7376195f4ea40e7b28e70f7d14cb4686a2c34，全部保留为首败。未改变原分母或把拒绝当作业务通过。

### 2026-12-13 · T-04 case-pilot 的 24 项独立对照，待定迁移口径

旧入口清单仍指向 crates/auto-lang/test/cases/pilot/pilot.suite.ad，SHA-256 9835ba7242dea88b7cf5bd5504a9d67f033d27a8f2f9e21e3975262139f7b8d7。保留 6 份原文档、旧 Rust 金样、源和检查 ID。以下是隔离调查，不计主线通过。pilot-review/mapping.json SHA-256 a6f5b6dee29fc40f4863339e2610827a3c1794c738646c1126f1cda2e815efa7 包含原 execution 身份与错误、探针输入、输出和工具摘要。

| 原 ID | 原检查 | 原主文件 SHA 前缀 | 现役探针及差异 |
|---|---|---|---|
| lang.basic.hello | vm / rust | 05264bcb8e | AV 和 A2R 均输出 hello |
| lang.basic.str-upper | vm / rust | bb7e9b3649 | AV 和 A2R 均输出 HELLO |
| lang.basic.eq-false | vm / rust | 885bb242c8 | 布尔结果用分支显式返回 0，双端符合 false |
| lang.basic.arithmetic | vm | cb898749d7 | 原表达式返回 3 |
| lang.basic.uint | vm | ab713e0e98 | 1u + 2u 后显式转 int 取 3，原 VM 后缀 3u 保留在原件 |
| lang.basic.byte | vm | 76950bc1ad | 原 byte 值显式转 int 取 255，原 0xFF 文本保留 |
| lang.basic.unary | vm | c85ac4c786 | 原表达式返回 -6 |
| lang.basic.group | vm | 5a7e0aea55 | 原表达式返回 9 |
| lang.basic.comp | vm | eb78545180 | 比较结果按分支返回 1 |
| lang.shortcircuit.and-or | vm | b6fcfae109 | 布尔显示显式转字符串，核 A～I 各分支及 SIDE 次数和顺序 |
| lang.shortcircuit.negative-index | vm | fe101d236d | 同样适配显示，核 30、20、尾项、空集合守卫与 O 行 |
| lang.error.out-of-bounds | vm | a5be4f00e5 | 同源越界写触发 run 阶段 av.trap.list-index |
| lang.script.json-is-null | vm | 76938dd2ed | 现役 parse_strict("null").is_null() 为真，保留旧 Json 入口失败 |
| trans.basics.func | emit | 31457f2720 | 多参数 print 改单字符串插值，输出 The result is: 8 |
| trans.basics.doc-comments | emit | a1c643eb7f | 保留注释输入，调用结果 6，未声称发射旧注释格式 |
| trans.basics.struct | emit | f9cd4417d2 | 核字段更新、嵌套坐标和半径 |
| trans.basics.for-range | emit | 4e7f76e6a3 | 逐行 0 到 9 再 1、2、3 |
| trans.basics.arithmetic | emit | f9b5dc0e05 | 同样适配 print，核 900、610、600、11 及四行标签 |
| trans.cabi.static | emit | 438119528d | 原 12 符号静态金样 b2481e447e 通过元数据编译，现役从源生成失败 |
| trans.cabi.dynamic | emit | dee2cf8b10 | 原 12 符号动态金样 62d78ef17f 通过元数据编译，现役从源生成失败 |
| trans.project.multi-file | emit | 8434a96fbf | 原嵌套模块重导出改显式公开类型和函数，main/db/api 三模块，核连接传递与退出值 0 |

- AV 以实施树 auto-case adfa0a1db0a5、av-worker 0144f042cf76 运行 ac-av/language-source-run-v1。原探针对 unit、非 i32 返回、布尔插值及 JSON 表记不适用。改为 channel unit 加原 stdout 字节、在源中明确转换或分支后，av-probe3/report.json 00e7f4ce25576be7d9083bb3110674bbe33f9c7191e9a9f5887f1c5c56b5a57a，13/13。该轮工具与 1337 最终三端签章分列。
- v12 auto.exe 20e3591c98aa trans --path main.at rust，单文件以额外独立模块进入工程发射入口，rustc --edition=2021 main.rs 后实跑，9 个进程退出 0，逐字节检查输出。两项旧 use.c JSON 在正式入口报 Bind/source.inference。rustc --emit=metadata 仅验证原快照可类型检查，未完成链接、加载或重新生成。普通 all 禁止隐式构建 ACE，待明确退役与现役验收边界后再改正式门。

### 2026-12-13 · T-04 两项 C ABI 的真实链接、运行与回收

- [1062 G51](1062-remaining-code-cases-to-autodown.md) 给出 case-pilot 21 例 24 检查。legacy-map.tsv 的 21 行按分号展开为 24 对，6 份文档的 check-id 分别为 5/2/1/12/1/3，无 ignore，与主线实际枚举吻合。pilot/README.md 的旧 26 说法与这三处不符。1317 将历史语料定为只读参照，未恢复已删除引擎。
- 对照 freeze-v12.json，全量核验 product-sources-v12/archives/auto-term.tar SHA-256 72d4e9bdcfe6cfc94365d3a4561b3b4d8ca8a91936b61e489f107412bf9f30f0，仅读取其 Cargo 根、配置与 crates、spikes 普通文件，隔离到 plan-1336/pilot-review/term。锁 bc2d7d2eea9a6e9f609f314df69e70816066111667e0177aa6446528582c594f。cargo build --offline --locked -p autoterm-core 独立输出，退出 0，14.90 秒。候选存量 SCHEME_COUNT 未用导入、exe_w 未用变量仍在。cargo rustc --offline --locked -p autoterm-core --lib --crate-type=staticlib -- --print=native-static-libs 退出 0，0.61 秒。
- 两个原始 Rust 块分别逐字节核对，原清单各 12 个导出名均有对应 wrapper。静态金样 b2481e447e4554f90514f1183f41ca5b39213ae35b30037d10c20e65b3da9a0a，默认 MSVC 按导入库解释链接名，首试 LNK2019。用 rustc --edition=2021 -l static=autoterm_core 与原生依赖显式链接静态库 c53fd2d7f3044c4df8847d87f1acc961af51d57aae537fcf0b5c8d074a32d76c，PE 1ba46c3d0730c8c99ed18911647bfbd76c241248600d3720e907f4b80fa973fe。动态金样 62d78ef17f28c54bbca198d5b7cade8b89d6fe4925077488bb924b6781e04fd7 用 --extern libloading 编译，PE dacc7301fe5d4797fe2a5def8d687569562caba166d7960cbb665df81b05fcfa，AUTOTERM_CORE_DLL 指向隔离 DLL 91c3f1d850c93a65e52d7346597ffb7a999e378f25786ae3b34f290488806d7b。
- 以独立 Windows Job 检查两个 PE（0.1899/0.1118 秒），AUTO_FFI_TRACE=1。二者均 stdout 逐字节为 false 加 LF（句柄非空），依次进入及离开 spawn、进入及离开 free，释放时非空。各自退出 0、进程总计 4、存活 0。trans.cabi.static/abi.json 7d008f5b400b78c4f06dc8509139e4dafc2bc86582e562a70903f8985279a6f0，trans.cabi.dynamic/abi.json d30287b002029b8df34001e8489ebdc7852ce529c853fa519bb8e69a3dc6c6c4。实跑覆盖原金样里的 spawn、判空和 free，不代表运行全部导出。原 JSON 到 Rust 的现役生成仍报错。未改写旧断言，未解除 D-1336-03。

### 2026-12-13 · T-02 工作树清理与 T-04 待决边界

AutoShell main 361eaca 已包含 cd0d3a27c43c3cd207f1bc7d5cff531f07e938b3，源树无差异。查无活动消费者，实施树无未提交文件，忽略项仅 .am/state.at（23 字节）。wt-guard clean 后通过 Git 移除 lang-1336/auto-shell 与已合分支 codex/plan-1336-dev，回读两者均不存在，未触及 AutoShell 主检出的 7 项原有改动。

保留 lang-1336 下 auto-lang、auto-man、auto-web、auto-ui、auto-down。同组清单仍直接引用相邻仓。逐一核实 c678bf5c13、aaf6db13cd、cbef76435f、b911179bf8、6cdc26304a 均已落主、工作树未提交项为零。待确认 24 项旧判据处置并完成正式回归、复审后一起收尾。原 1197 个链接清单与测试副本保持不动，待单独授权。

### 2026-12-13 · T-04 r5 业务迁移与独立分段复审

用户批准以现役能力承接 24 项，保留原始 ID、输入、金样、退役负控和首败，单列旧格式重新生成已退役。批准按 m2-link-audit-1.json 清理。原 1197 个联接逐个检查路径、类型、目标和卷上目录身份，仅非递归摘除联接，513 个不同目标前后身份一致。复查 wt-guard clean。m2-unlink-verified.json 96824e5fc9840a3fb3f2f2219d0c09abab4089e61c953fb75ded963d63e11662。自动审批仍拒绝一次批量递归清理六个依赖缓存目录（blocked by policy），该命令未执行。

- 审查 c678bf5c13..91dd49c85db458c1811f8d0a3271f77c200b5ac4 的 7 个文件。case-pilot 改用 auto-test-cases 内真实运行原 suite 的退役负控。原 runner 和判定器、6 份历史文档、legacy-map 和 24 项原身份未改。负控要求恰好 24 个原 ERROR、退出 2、逐项匹配诊断，无载入错误和覆盖缺失，原执行键、文件、源、预期及合同散列合并锁定。第二个测试检查每个旧 ID 的目标、recipe 与启用状态。合并调度与整包共用参数，保留不同组名。普通 all 不触发 ACE 构建。
- checked.suite.ad 使用两个显式目标。AV/Rust 对照 13/9 互补，另一目标的 NOT_RUN 不计通过。多文件例收紧到校验实传 localhost。cargo t case-pilot infra-fixed case-pilot-av case-pilot-a2r 先准备 96.414 秒，后执行 32.444 秒，四组通过，调度 115 项。pivot1-run/results.json 75d78d702c9c14581dd78085568dbbf4ce7a0150e167712221cf7a1cd5267646。
- 91dd49c85d 加漏项控制后 cargo t case-pilot auto-test-cases case-pilot-av case-pilot-a2r 准备 11.110 秒，执行 13.913 秒。新负控 2/2（0.484、0.584 秒），AV 13/13，A2R 9/9，两个独立目标均退出 0。扩大到整包后旧实施树 29/40，进程退出 1。pivot2-run/results.json 2eada79ecd6e1dbd2be75ddb47c25b17e9f12cf0500d0d5c4b830dfc8cd6761c。失败 11 项为 6 个 AAC 和 5 个 985 台账测试。实施树早于 1337 的 bc5b9d67af，已核语法和两个表的实际差异，11 个同名项在 2e55a572ee9a 的主线实跑均通过。合入预演 7 份 Git blob 逐一与已验提交相同，实际合入须再验合并态。
- scripts/verify-pilot-cabi.py 在 Windows MSVC 接 v12 原终端源码、libloading rlib、全新输出目录。18.070 秒退出 0，端到端单列。核原金样、清单、两种链接、非空句柄、释放事件，两个 Job 各 4 进程，存活 0。pilot-abi1/receipt.json 2749ddfdebc9ef46ab630af360486fe60b74896f94ee143eeb3c5005f5d70ffa。独立核对 13+9+2 与 win-all2-run/29 的旧键一一对应，保留旧 JSON 无法生成的记录。格式检查干净，无新增忽略或调试输出，只批准本阶段合入。

### Windows 主线批量回归

[批量台账](../../plans/.last-batch-regression.json) 9eb099a814 覆盖 AutoLang cae97b7a8f1d86cdab21446c894b642d15ef9828。Windows 默认主检出单实例 cargo t all --prepare-only，61.916 秒。win-all3-prep/prepared.json SHA-256 32b5b8081450f12b523469eb86279a7fbb1f86042b2f95d0b1aec0bbd885f657。配置 01a804bd1479c1eb0917ef4e3623f32d06ddb83532c7ec8f6df33b0ad24a8e7f。准备和执行来源均为 e1a12bc1e78a52bb245dc894f12e08aa8ff13742c7df59ac646caf2ac514c1be。

- cargo t all --run-prepared 首跑 247.399 秒，退出 1。34/35 次通过，auto-tool-execution 的 deadline_covers_blocked_stdin_with_unowned_holder 未在两秒内观察到孙进程心跳。win-all3-run/results.json SHA-256 35910901a9463b6ba83ca35a2ddc42a5aa90191d75cb59e2682c7e99cfe94ac5。没有证据将其归为确定的代码或环境缺陷。
- 其他重编结束后，只调整外层 NEXTEST_TEST_THREADS=1，复用同一 prepared.json。未改断言、超时或编译输入。win-all3-replay/results.json SHA-256 814ef2a4c2a474435cc16ff0690df05fa67fee24674d5aef85c2b05c7efb4745，218.562 秒，退出 0。单列计量的发现合计 12.055 秒，测试执行 203.057 秒，整轮另含校验与清理。心跳用例 5.149 秒通过。逐一比对两轮 ID、执行事件、子项、进程退出码及报告，36 个固定组共 35 次调度，1606 项通过。auto-media-core 2、auto-text-core 3、auto-macros 9 原排除未计。无缺项。
- 复核原有 35 个非 pilot 组全部 ID，完整保留。auto-test-cases 与 case-pilot 计 40 项，infra-fixed 115、auto-generation-core 58、auto-tool-execution 50。独立子报告保留 24 条退役 ERROR，未计行为通过。1010 准备记录和 1255 旧批结果均保留。Linux/WSL 不计执行。

T-04 工作结论为通过。AC-01～04 进入联合复审，AC-05 待独立复核、归档与标签回读。

### 2026-12-13 · T-05 复审记录

阶段 review，revision 5，结论通过。[联合复审](../../reviews/1336-windows-joint.md) becc8aecae 独立核查 AC-01～05、子项终态、旧判据、增量来源、落主身份和计数。冻结主线 cae97b7a8f1d86cdab21446c894b642d15ef9828，主线批量台账 9eb099a814。AutoMan 1349 后续帮助变化未改 Run 解析，未换包。D-1336-03 已关闭，D-1336-01/02 保留具名边界。旧 D3D12 超时、SendInput 未移动、Jade Garden 非默认 VM 分支源码重建及 159 原图缺失均未伪作通过。确认 SD-01 由四仓规范承接、SD-02 在 AutoShell README、Windows run 解析在 AutoMan 规范。r5 补充固定回归归属。AC-05 归档和本地标签留 T-06 执行。

### 2026-12-13 · T-06 本地交付、归档与留存

复审 becc8aecae，审核状态 41f046f376。原四仓规范 aced761904，退役负控与行为归属 8adef7093d，路线 cc3fe08617 / e00c647293 / 4e412f89a5，归档互链 84f146f18b / 7356ac4d27。交付代码已落对应主线。联合标签 v0.6-M2 仅签 Windows，目标 cae97b7a8f1d86cdab21446c894b642d15ef9828，由归档后动作建立并校验，不移动原 v0.6-ACE-M2。工作树、收据和版本交接以[联合复审](../../reviews/1336-windows-joint.md)和[主线批次](../.last-batch-regression.json)为准。

- 专组 C:/Users/zhaop/.codex/worktrees/lang-1336 在途盘点 955614 文件、86316376850 字节，另有后续编译变化。AutoShell、AutoUI、AutoLang、AutoWeb、AutoMan、AutoDown 已逐项核祖先、未提交文件、活动进程与 wt-guard clean。经 git worktree remove 移除 6 树，5 条已合分支用 -d 删除，Down 为 detached。AutoWeb 首次 Git 已注销但空目录尚在，核实空且无链接后单独移除。六仓再次核对 1336 工作树、临时分支均为 0。非递归清理空组 lang-1336、lang-1337、lang-1324、lang-1324-runtime。
- 暂存根 D:/autostack/plan-artifacts/plan-1336。按许可经 Cargo 原生清理 fixture-target、target、rs-daemons/target、v12-delta/target、两处终端探针及七处嵌套 target，逐次检查目录签名、路径、进程、链接和清单。13 处清理前计 153484 个文件、97903366989 逻辑字节。未将压缩、硬链接或保留副本计作物理释放量。fixture-exe-hold 的 8 份可执行件核哈希，其他 14 份 .exe/.dll 按原路径回填，逐一复核。原安装与产品源 5798 文件再次核对，未换包。画廊 index.html SHA-256 92d8bcedc669d7bb0407453ddd4c58ff20786452ecffe4aed5b64c8560cc37f2，页面内 254 个不同引用已核查。
- 留存例外。执行人未删除链接目标。清理后复核 513 个目标身份均保持。自动审批以 blocked by policy 拒绝递归删除 831-a/scratch-ui-repo-fixture，常规临时副本及未回收目录暂由 AutoLang 1336 维护者持有，待可执行的清理路径获准并通过路径与进程复核后回收，不计已清除。1324 的非祖先引用、review1324、用户状态备份、两份具名 stash 与 v12 按原登记保留。UI-180 保留画廊与输入。1337 暂存目录在 11:22 复查时已不存在，未确认移除者或物理回收量，归档与摘要仍可读。Linux 伴随材料、固定源和测试机磁盘交 M3，解除条件为 M3 接收后由其维护者核定。未在本轮操作 Linux 或虚拟机。

## 10. 原澄清事项（已按 §9 处置）

- T-01 owner 核定各夹具的实际消费者与等价覆盖。发现仍受支持但缺替代入口时保留原断言，待迁移后通过。
- T-02 owner 以产品发布清单确认 GUI 入口和部署形态，按既有支持范围关闭。
- 1327、1328、AutoOS 096 的交付依 Windows 候选实际消费身份接收。后续 Linux 组合单独接收 1325、1329 与 AutoUI 的 [181 前端](../../../../auto-ui/docs/plans/archive/181-notes-native-frontend-codegen.md)、[182 上传](../../../../auto-ui/docs/plans/archive/182-ace-av-merged-upload.md)、[183 文件响应](../../../../auto-ui/docs/plans/archive/183-ace-av-merged-file-response.md)、[184 Linux 编译边界](../../../../auto-ui/docs/plans/archive/184-linux-av-runtime-platform-boundary.md)、[185 合并 Rust 后端](../../../../auto-ui/docs/plans/archive/185-checked-merged-rust-backend.md) 的适用交付。其他在途计划只有确认为当前承诺入口的直接前置才进入相应矩阵行。
