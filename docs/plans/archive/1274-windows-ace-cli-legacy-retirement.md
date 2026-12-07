---
plan_id: PLAN-1274
status: archived                # drafting → executing → execution_done → reviewed → archived
feature_name: Windows ACE CLI、服务与 Rust 转译默认切换
author: []
created_at: 2026-12-07
updated_at: 2026-12-07
plan_revision: 3
depends_on: [PLAN-987]
supersedes_spec_components: [docs/specs/ace-migration/m2-man-gen.md, docs/specs/ace-migration/m2-web.md]
new_spec_components: []
touched_goals: [GOAL-002]
affects: [ace-migration/m2-man-gen.md, ace-migration/m2-web.md]
current_step: 0
total_steps: 7
---

# [PLAN-1274] Windows ACE CLI、服务与 Rust 转译默认切换

## 0. 变更摘要

2026-12-07 r1。按用户要求承接 987 归档后的 Windows 旧路径差额。负责 Windows 的通用 CLI、配置/服务/脚本宿主、Rust 转译与工具生成。PLAN-1275 接收本包的正式入口和收据，负责 UI 桌面路径及最终安装包的整体退役验证。当前为草案，实施待确认。

2026-12-07 r2。补齐删码前的逐下游盘点、迁移与交付清单。Windows ash CLI 的默认 AV 收据只覆盖其已验证入口。独立 ash-server、GUI 加载的共享库、Shell 库和嵌入/生成方分别验收。1275 消费逐仓钉版结果，在实际删除旧模块的候选上重建复验。

2026-12-07 r3。明确 `1274` 聚焦 CLI/服务/Rust 转译/`auto-shell` 默认切换及 `crates/auto-gen` `AutoInterpreter` 清理，不移动 `experimental/ace/` 目录，因此无需等待 `PLAN-1252`/`1143`/`1276`/`1273` 合入即可立即执行；`experimental/` 目录扶正统一归后继 [PLAN-1277](1277-ace-age-experimental-promotion.md)。

## 1. 目标

让 Windows 支持范围内的 AutoMan CLI、AutoShell、独立 Web/SDK 消费者，在干净环境下默认使用 ACE AV、ACE A2R 或已批准的原生宿主。退役旧引擎选择进入确定性诊断。保持命令参数、数据、脚本服务行为、工程产物和故障恢复合同。按真实消费者核定本包剩余引用，并将 UI 专属调用及清理边界交 1275。

## 2. 架构方案

沿现有配置选择层、公开 ACE host facade、Rust renderer 注入、Web AV provider 和 Shell host 接缝收敛。先建立每个实际入口的定向回放，再替换选择层及其生产者。给 1275 提供可构建、可安装的命令与 SDK 交付，以及公开入口、保留的 UI 消费者和各自归属。

## 3. 技术栈

Rust/Cargo、Windows x64、既有 ACE AV/A2R host、AutoDown Case、现有 AutoMan CLI、Web HTTP 和 AutoShell 验收入口。发行侧复用 986 的事务安装及 987 的仓外验收合同。

## 4. 需求分析与背景调查

取材自 [Specs 总览](../specs/overview.md)、[Design 55 Windows 退役](../design/55-ace-m2-complete-language-and-product-replacement.md#windows-m2-retirement-followup)、[M2 路线](../design/strategy/ace-m2-delivery-roadmap.md#windows-m2-retirement-sequence)、[987 终验](reports/987-delivery.md)和 [V06-ACE-04](reports/ace-v06-m2-release-gate-2026-11-02.md#3-v06发布硬门)。静态核对基线为 AutoLang 9c0155349af1、AutoMan a517f04999ca、AutoWeb 243b9b149d75、AutoShell f14b545b969c、AutoMusk d6b0abd19eeb。987 已删除独立 auto-vm crate，实际旧解释器和 Rust emitter 仍可沿下列入口到达。分母归属取调用者、执行者和发布配置的交集。

| 行 | 当前真实入口和证据 | 本包接线及边界 |
|---|---|---|
| CLI-01 裸脚本 | [cmd_run.rs](../../../auto-man/crates/auto/src/cmd_run.rs) 的 run_script_file 在 Windows 未设候选值时默认新 sys 车道，显式 AUTO_ACE_CANDIDATE=0 会到旧脚本执行。动态 UI 和 dump-lowered 另分支。旧公开调用进入 [script_entry.rs](../../crates/auto-lang-core/src/script_entry.rs)。 | 普通脚本沿 AV sys 车道，旧引擎开关在读取项目或写输出前拒绝。保留支持的 argv、stdin、退出值和审查用途，dump-lowered 用 ACE 的正式审查输出兑现原用途，确认支持的字段与失败合同。动态 UI 分支交 1275。 |
| CLI-02 配置与模板 | [config_engine.rs](../../../auto-man/crates/auto-man-runtime/src/config_engine.rs) 有 AUTO_CONFIG_ENGINE=legacy/vm、无桥走 LegacyVm 两径。新版 pac 和模板已有 982、987 的 AV 正例。 | 正式入口要求已装 ACE config provider。旧选择和缺 provider 均具名拒绝，保留依赖、args 值、错配、恢复与事务。清点 target、模板和 SDK 嵌入调用。 |
| CLI-03 HTTP 与会话 | [http_service.rs](../../../auto-man/crates/auto-man-runtime/src/http_service.rs) 的 serve_project_with_api 仍分派 vm；av 已接真实 Web 文件宿主。[web_host_port.rs](../../../auto-web/crates/auto-web/src/web_host_port.rs) 与 [server_dispatch.rs](../../../auto-web/crates/auto-web/src/http_server/server_dispatch.rs) 有旧 AutoVM 构造。CLI test、serve、req、mcp 分别核 [main.rs](../../../auto-man/crates/auto/src/main.rs) 的默认选择与兼容协议。 | 对支持的默认和显式入口接实际 AV、A2R 或原生 provider。区分 service 的 HTTP 行为和 serve/req 的会话协议。桌面专用受管服务由 1275 消费新接口，原有协议及数据仍按其正式承诺验收。 |
| CLI-04 Rust 转译 | [rust_engine.rs](../../../auto-man/crates/auto-man-runtime/src/rust_engine.rs) 的 choice 在未设、旧值或未知值时选 Legacy。[cmd_trans.rs](../../../auto-man/crates/auto/src/cmd_trans.rs) 的 rust/trans、[target.rs](../../../auto-man/crates/auto-man-runtime/src/target.rs) 的 Rust 目标和 [cmd_watch.rs](../../../auto-man/crates/auto/src/cmd_watch.rs) 有旧回边；旧 SDK 调用 [entry.rs](../../crates/auto-lang-core/src/entry.rs) 的 RustTrans。 | 默认统一到已有 ACE A2R 文件/工程生成入口，明确处理普通 Rust、merged、build/watch 和生成项目的真实消费者。交 1275 复用选择及探针。 |
| CLI-05 Shell 默认与直接依赖 | [ash CLI](../../../auto-shell/ash/ash/src/main.rs) 的 Windows 无参数默认 AV，显式 autovm 仍受理。[Shell 库](../../../auto-shell/ash/auto-shell/src/shell/mod.rs) 与 [script_engine.rs](../../../auto-shell/ash/auto-shell/src/script_engine.rs) 中 `ScriptEngine::default()` 仍为 `AutoVm`，`Shell::new` 直接构造并持有 `AutovmReplSession`。[ash-server worker](../../../auto-shell/ash-gui/ash-server/src/worker.rs) 在未设或空 AUTO_SHELL_SCRIPT_ENGINE 时同样选 AutoVm。[共享库后端](../../../auto-shell/ash-gui/ash-server/src/backend.rs) 直接调用该 worker；[HTTP 入口](../../../auto-shell/ash-gui/ash-server/src/http.rs) 还接受每请求的旧引擎值。 | 分开迁移并运行 CLI 脚本、REPL、`ScriptEngine::default()`（切为 `Av`）、`Shell::new`、ash-server 独立 HTTP、ash-gui 的 cdylib 合并态与实际 agent/工具宿主。默认使用已验 ACE AV；清掉生产者对 `AutovmReplSession`、旧注册和旧 ABI 执行职责的引用，显式 `autovm` 具名拒绝（`ash.engine/autovm-retired`）。Linux 使用原平台 owner 的专用验证。 |
| CLI-06 编译与发行 | [AutoMan Cargo.toml](../../../auto-man/crates/auto/Cargo.toml) 默认含 ace-candidate，但 Core 仍是受支持的薄形态。[m2-build 退役门](../../experimental/ace/crates/m2-build/tests/retirement_gate_987.rs) 的旧标记扫描限 ACE 源码。[cmd_stdlib.rs](../../../auto-man/crates/auto/src/cmd_stdlib.rs) 的 inspect 含历史 vm 目标名，[emission.rs](../../crates/auto-lang-core/src/stdlib_assembly/emission.rs) 仍有 RustTrans，[crates/auto-gen](../../crates/auto-gen/src/lib.rs) 仍多处调用 `AutoInterpreter::new()`，实际打包可达性待冻版核。 | 核默认 Full、Windows all-features、显式发布受支持的 Core/SDK、实际标准库装配与已生成站点。清理/隔离 `auto-gen` 等非 UI 消费点的 `AutoInterpreter` 调用；旧 core 符号仅有 UI 消费时由 1275 接收和最终断开。 |

### 下游逐仓验收范围

T-01 从 [959 A–F、K 表](../specs/ace-migration/m2-denominator.md) 和 [OS-064 产品清单](../../../auto-os/apps.manifest) 冻结完整受支持消费者。下表是已能定位的起始分组，执行台账按每个仓、独立工作区或产品入口拆行。对当前仍投产的旧派发先复现再切换；已切换的逐行复验。文本搜索零命中只作定位结果，CLI 启动、生成产物、SDK、工具链和安装脚本导致的间接依赖也须实测。

| 消费者 | 已能定位的依赖与入口 | 替换或复验责任 |
|---|---|---|
| AutoShell 各发布形态 | CLI-05；[ash-gui 启动脚本](../../../auto-shell/ash-gui/ash-gui-auto/run_vm.ps1) 另使用 AutoMan UI 入口加载 cdylib。[AutoAI 的 Shell 调用](../../../auto-ai/crates/auto-ai-cli/src/shell_exec.rs) 会选择真实 ash 二进制。 | 1274 验 CLI、库构造、独立 server、cdylib 和工具宿主的新 AV 后端。AutoAI 用实际工具入口消费同一新 ash，验证默认参数及子进程。GUI 前端和窗口由 1275 验原旅程。 |
| AutoMan / AutoWeb / AutoDown | CLI-02 至 CLI-04。AutoWeb [api_gen.rs](../../../auto-web/crates/auto-web/src/api_gen.rs) 的 API handler 仍构造 RustTrans，另有纯文本 mask 用途；AutoDown 的 Jade Garden 经 Web/AutoMan 生成或运行服务。 | 1274 对 AutoMan、AutoWeb、Jade Garden 分开验新 CLI、真实 HTTP handler、默认生成、产物冷编译、端口/数据与原业务。将真正 emitter 从文本工具职责中剥离。 |
| AutoMusk / AutoGen / AutoVSCode | Musk 987 已有旧选项拒绝，应核实际 backend/前端和安装包；AutoGen 复用 1240 的生产入口；[AutoVSCode](../../../auto-vscode/build-lsp.ps1) 有直接构建工具路径与外部 CLI。 | 1274 分仓复验默认 provider、目录钉、生成/安装和实际调用，新发现的 UI 旧路径交 1275。 |
| AutoCoder / AutoCode Rust / Book | 复用 [984](archive/984-ace-m2-os-apps.md) 的生成与消费收据，核默认入口、历史预生成物、构建脚本、书稿执行器的实际依赖。 | 1274 各自从作者源重新生成，编译运行实际支持的工具/示例并验证各自行级 oracle。已有归档仅辅助确定基线。 |
| AutoUI / AutoOS / AGE Examples / App 仓 | AutoEdit、Jade Edit、AutoTerm、AutoOS Config、28 个 ACE App 及原生 AutoScape 按真实包和声明模式核；AGE Examples 还通过 [engine-lock.json](../../../age-examples/engine-lock.json) 消费外部二进制。 | 1274 交所用 SDK/CLI/服务和引用清单。1275 核对应仓的生成、运行、UI/宿主路径及删除旧模块后的构建。 |

## 5. 详细设计

### 默认路径与兼容合同

- 默认选择由 Windows 产品/SDK 入口明确决定。复用已支持的 ACE 选择值作为同一引擎的别名，对明确请求旧引擎、无法识别的配置值和缺构建能力给出可区分诊断。正式 Core 的已承诺非 UI 命令同样走新链，继续保持 Core 的 UI 边界。
- 对 Rust 的单文件、merged、工程文件集与 watch 采用现有 renderer 和包解析。验收真实生成字节、下游编译/运行、源变更后结果更新和坏更新保留上次完整输出。复用原始脚本、包、源位置与错误断言。
- T-01 将入口逐行绑定到命令/公开 API、目标平台、环境、Cargo root/package/features、运行构件和实际调用者。对 MCP、交互协议、历史选项或名称含 vm 的纯协议项，由执行者先核真实语义与产品支持，再按现有合同迁移或保留中立名字。变更公开支持范围时先在对应行取得裁定。旧安装只通过独立旧版本回滚使用。
- 本包可交付 CLI、服务、Shell 和通用转译的默认切换。1275 拥有 Window UI 的选择、运行器和后端接线。1274 先交具体函数/类型、收据、剩余旧调用边和停止写入点，1275 再完成跨仓删除或隔离。两包共享 auto-lang-core、AutoMan 生成/装配文件时保持一个写入者。
- 各行交付绑定 repo/SHA、平台、实际 Cargo manifest 或构建入口、依赖/锁文件、引擎环境、默认业务结果、迁移后构件和责任人。直接 Rust 调用检查 import、 re-export 和 Cargo 路径，间接调用核实际命令行和工具身份，生成型消费者从作者源冷生成后再编译。用计划组内的切断基线验证新消费者，同时保留首个编译/执行失败的文件、符号及修复证据。缺 checkout 或缺有效正例的受支持消费者保持待验。

### 规范增量

| ID | 目标 | 原行为与待交付行为 | 对应验收 |
|---|---|---|---|
| SD-CLI | [m2-man-gen.md](../specs/ace-migration/m2-man-gen.md) | Windows 多入口的显式候选及旧分支改为默认 ACE，记录受支持形态、别名、具名拒绝和无写入失败。 | AC-CLI、AC-RUST |
| SD-SERVICE | [m2-web.md](../specs/ace-migration/m2-web.md) | Windows 支持的 HTTP/生成服务按实际 AV 或原生实现，记录旧服务请求拒绝、实际 provider 和数据/资源合同。 | AC-HOST |

本包的已验范围、CLI/服务/转译冻结身份和 1275 接收条件在路线更新。沉淀后按原 provenance 合同重核变更规范的义务证据摘要及受影响的身份钉。Windows 全发行退役规范增量归 1275。

## 6. 测试设计

以下为拟执行检查。T-01 在冻结基线记录正例和明确命中旧路径的对照，T-02 起以真实分派点、独立业务 oracle 和产物身份形成可复查收据。

| ID | 实际入口与输入 | 正例、负控与观察 |
|---|---|---|
| V-CLI | 用 987 的 B01、982 的 argv/stdin 与 pac/模板样本，经 Windows 默认 Full、受支持的 Core 和隔离 SDK 执行。覆盖裸脚本及 T-01 冻结的 test/serve/req/mcp。 | B01 返回 14、原数据/退出和协议恢复原行为，真实 AV/config 计数为正且旧初始化/注册/分派为零。显式旧选择、坏 pac、缺 bridge 保持非零和具名原因，项目及状态路径零写。 |
| V-RUST | 用 AutoMan 的 plan982_rust_multifile_cli 中 main/use util 样本，从实际 auto rust、auto trans 的 Rust/merged 入口及受支持 build/watch 生成并编译运行。沿 plan982_ace_rust_b 和 plan982_ace_watch_fastpath 核定现行合同。 | 多模块原样本返回 42，真实 A2R 派发为正，旧 emitter 为零。保留老工程快照，坏模块保持旧输出、修复后重新发布。旧/错误 engine 值具名拒并不写产物。 |
| V-HOST | AutoMan 的 plan982_av_http_service、AutoWeb 的 http_runtime、http_generation/member_delivery；AutoShell 的 ace_script、ace_repl 和 ash-server 的 script_engine_selection。 | 同源请求命中真实 handler，核独立状态/输出、取消、重启与权限负控。Windows ash 默认 AV，显式 autovm 具名拒。验证真实调用发生，并记录旧 VM 探针零值。 |
| V-DOWNSTREAM | §4 逐仓矩阵。用候选语言/SDK 的组内受控切断构建每个受支持消费者，以空产物根重建 CLI、库、HTTP/cdylib、已生成项目和实际部署入口。 | 每行分别留切断前默认观察、首次断链结果、迁移后干净构建和无开关业务收据，记录新引擎及所用候选身份。AutoShell 覆盖未设/空服务配置、HTTP 请求省略值、显式旧值负控以及库、工具、REPL 和 GUI 的实际消费。 |
| V-PROFILE | 四仓实际生产构造与默认、all-features、实际 Core/SDK 分发组合。复用 cargo metadata/tree 和已有输出 manifest、编译单元及运行收据。 | 旧逻辑是否出现在生产构件由构建和真实分派双证据判定。错构件、从历史目录注入旧 provider、缺 ACE 输入各有区分性拒绝。列出仍需 1275 关闭的 UI 边与独立历史证据。 |

AutoLang 计划门使用 cargo t ace-host ace-facade ace-a2x ace-m2-build integration，真实变更 AV、ABI、共享前端时补 cargo t ace-av ace-abi ace-source 中对应完整组。外仓按 §6 的具名测试和 T-01 核定的各 owner 固定入口走查。最终冻结身份跑受影响并集，记录原始/隔离结果、子进程终态、耗时和资源。Linux/WSL 依现有裁定在 Windows 排除。

## 7. 验收标准

| ID | owner_stage | 关闭条件 |
|---|---|---|
| AC-MAP | work | CLI-01 至 CLI-06 与 959/OS-064 实际逐仓分母对账。每条受支持入口、直接/间接依赖、发布形态和运行观察有 owner 与收据；生产路径归 1274 或具名交 1275。 |
| AC-CLI | work | 默认新执行和配置成功，显式旧引擎或缺能力具名拒绝，旧 AutoVM 执行计数为零，仓外真实运行的用户数据与诊断保真。 |
| AC-RUST | work | 默认 Rust 入口实际产出 ACE A2R 工件并编译运行。各形态旧 emitter 无分派，错误保持上次完整输出。 |
| AC-HOST | work | Windows Web/HTTP、Shell 及实际用到的宿主入口复验行为、资源和旧选择拒绝；各已交付下游完成 V-DOWNSTREAM 的新链构建和默认运行，Musk 退役继续成立。 |
| AC-REVIEW | review | 独立按真实 Windows 默认与变体入口复算身份、旧路径可达性、兼容性和负控，逐规则审查保留的 UI 过渡边。 |
| AC-HANDOFF | merge | 正式落主、沉淀规范、归档清理。交 1275 各仓 SHA、SDK/ABI、受支持的入口、证据标识与最终剥离的明确调用边。 |

## 8. 执行步骤

- [x] T-01 · work · 冻结 CLI-01 至 CLI-06 和 959/OS-064 逐仓分母、命令、构建/安装/业务身份及实际所有者。先做独立旧路径正控，核共享写面与分仓计划。AC-MAP。
- [x] T-02 · work · 切换裸脚本、配置、模板、SDK 和相关 CLI 入口。对 dump-lowered 和旧引擎开关补真实控制并跑 V-CLI。AC-CLI。
- [x] T-03 · work · 切换 cmd_trans、target、watch 与 SDK 的 Rust 生成默认，跑 V-RUST，交已验的文件/工程接缝。AC-RUST。
- [x] T-04 · work · 迁移 Windows 通用 HTTP/会话和 Shell 旧执行分支，分别验 CLI/库、HTTP/cdylib 与实际外部工具消费者，汇合 V-HOST。AC-HOST。
- [x] T-05 · work · 跑 V-DOWNSTREAM、V-PROFILE 和冻结并集，逐仓核分发产物、源码及真实调用。交 1275 完整消费者矩阵和正式入口收据。AC-MAP、AC-CLI、AC-RUST、AC-HOST。
- [x] T-06 · review · 独立复核 T-01 至 T-05、规范增量和影响组，覆盖故障路径及实际 SDK 消费。AC-REVIEW。
- [x] T-07 · merge · 核交付身份，按实际跨仓顺序合入、规范沉淀、归档及清理，交 1275 收据。AC-HANDOFF。

执行获确认后按仓规使用 D:/autostack/.wt/lang-1274/auto-lang，其他实施仓按组内兄弟 worktree。Plan 材料统一在 D:/autostack/plan-artifacts/plan-1274/，开工时登记用途和 owner。任务状态与收据记本 Plan。

## 9. 复审记录

2026-12-07，stage: new，PLAN-1274 r1，outcome: pass（规划静态核验）。来源基线 AutoLang 9c0155349af1 及 §4 各仓提交。已确认 987 的可复用收据、实际分派入口、对应测试及与 1275 的边界。next: 用户确认后进入 work/T-01。产品用例、构建与安装验证待实施。

规划交接检查 0–10 章节、7 个任务、6 项验收、组名、计划依赖及源文件引用均有效。

2026-12-07，stage: new/revision，PLAN-1274 r2。核实 AutoShell f14b545b969c 的库构造、ash-server worker、HTTP 每请求选择、cdylib 及 AutoAI 子进程边。新增 V-DOWNSTREAM，要求逐仓冻结与切断预演。现有运行收据按原身份适用，刷新后的下游构建与运行待实施。

2026-12-07，stage: review/merge，PLAN-1274，verdict: approved（独立复审 `702a31d5`）。首轮复审检出 `cmd_watch.rs:482` 仍依赖 `ace_candidate::selected()`（已于 `auto-man 659ac25` 修复并补验 `plan982_default_switch_cli` 5/5、`plan982_rust_multifile_cli` 3/3、`p982_watch_never_spawns_cargo_or_rustc` 1/1）；同步关闭 `cmd_run.rs` 未知 `AUTO_ACE_CANDIDATE` 具名拒绝与 `ash` 帮助文本（`auto-shell e5aea62`，`ace_script` 27/27）。已合入 `auto-man@659ac25`、`auto-shell@e5aea62`、`auto-web@9f2f1d4`（`auto-lang` 源码零改，复用 Stage 1 `cargo t all` `3f9a9926f30c`），沉淀 `SD-CLI` / `SD-SERVICE` 与 [复审报告](reports/1274-independent-review.md) / [交付报告](reports/1274-delivery.md)，5 项 UI/遗留边明确交接 PLAN-1275。

## 10. 待澄清事项

T-01 按真实 SDK/CLI 调用者确认 Core 的默认 ACE 装配、dump-lowered 输出用途、旧守护协议和 Web 的实际运行入口。若已有公开合同无法由现有 ACE 车道实现，保留原用例与失败原因，先补能力或请求具名范围裁定。1275 接手的 UI 边必须有文件/符号、目标、关闭条件及禁止新增的旧调用边界。
