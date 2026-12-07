---
plan_id: PLAN-1275
status: archived               # drafting → executing → execution_done → reviewed → archived
feature_name: Windows AutoUI、Vue 桌面切换与旧链发行终验
author: []
created_at: 2026-12-07
updated_at: 2026-12-07
plan_revision: 4
depends_on: [PLAN-1274]
supersedes_spec_components: [docs/specs/ace-migration/m2-autoui.md, docs/specs/ace-migration/m2-release.md, docs/specs/ace-migration/m2-retirement.md]
new_spec_components: []
touched_goals: [GOAL-002, GOAL-008]
affects: [ace-migration/m2-autoui.md, ace-migration/m2-release.md, ace-migration/m2-retirement.md]
current_step: 8
total_steps: 8
---

# [PLAN-1275] Windows AutoUI、Vue 桌面切换与旧链发行终验

## 0. 变更摘要

2026-12-07 r1。按用户要求接管 987 后 Windows UI 的旧 VM、默认 Vue 生成、桌面后端和最终发行退役余项。1274 交已验 CLI/服务/转译及剩余调用边。本包可先做基线取证，消费 1274 已交同源入口后实施默认切换，最终审核两个计划的生产闭包。当前为草案，实施待确认。

2026-12-07 r2。把确认删除的旧源码与当前版本逐下游复建列为独立必验。复建输入采用已删旧源码和公开导出的同一冻结提交，逐仓对账 1274 交付与本包 UI/App 收据。

2026-12-07 r3。明确 `1275` 承接 Windows 默认 UI/Vue/Tool 切换与旧执行臂退役，明确保留 `crates/auto-lang-core/src/test_cases/` 以免与在途 `1252`/`1143` 冲突；`experimental/` 目录扶正统一归后继 [PLAN-1277](1277-ace-age-experimental-promotion.md)。

2026-12-07 r4（用户裁定）。`test_cases/` 与 `auto-ui-runtime` 强依赖 `auto-lang-core/src/{vm,trans}`，而用户明确要求：①所有依赖旧 VM/Trans 的测试用例迁移至 ACE 并删除旧用例（仅最小纯类型可迁入 ACE crate）；②旧库 `auto-ui-runtime` / `auto-lang-core` 整库退役替换与 `vm`/`trans`/`interpreter` 物理删码统一在在途计划合并后由 [PLAN-1277](1277-ace-age-experimental-promotion.md) 执行。因此 `PLAN-1275` r4 聚焦 `UI-01`–`UI-05`（Windows 默认 Vue/Iced/Watch/Tool 切换与全部旧 UI/VM/HTTP-VM 入口退役），不提前删 `auto-lang-core/src/{vm,trans,interpreter}`。

## 1. 目标

在 Windows 正式构建和干净安装中，由 ACE/AGE 驱动受支持的 Vue、Iced、动态 UI 和受管后端路径。普通 desktop.ps1 与公开 AutoMan UI 操作自然进入新链。用同版真实 Windows 构建、发行物和消费者收据复验 V06-ACE-04，关闭旧执行器和旧 emitter 在默认、all-features 与支持发行配置中的可达性。

## 2. 架构方案

以实际产品入口选路为首。Vue 统一使用已交的 ACE A2TS 产品生成与官方运行时，保原 Vue SFC、组件、Store、主题、路由及 HTTP 接入合同。Iced 复用已验的 AV/AC/ACE A2R 入口和真实渲染宿主。复用 1274 的服务/provider 和既有宿主通道挂起、响应与恢复机制，迁移旧 VM 后端。最后在无项目树与开发缓存的隔离安装根核查实际构建单元和运行路径。

## 3. 技术栈

Rust/Cargo、Windows x64、ACE AV/AC/A2R/A2TS、AGE、现有 AutoUI Iced 与 Vue/Vite 流程、AutoOS 产品矩阵、986 安装事务与 987 退役守卫。

## 4. 需求分析与背景调查

取材自 [Specs 总览](../specs/overview.md)、[Design 55 Windows 退役](../design/55-ace-m2-complete-language-and-product-replacement.md#windows-m2-retirement-followup)、[M2 路线](../design/strategy/ace-m2-delivery-roadmap.md#windows-m2-retirement-sequence)、[980](archive/980-ace-m2-autoui.md)、[984](archive/984-ace-m2-os-apps.md)、[986](reports/986-delivery.md)、[987](reports/987-delivery.md)和 [OS-064](../../../auto-os/docs/reports/plan-064-ace-migration-closeout.md)。静态核对基线为 AutoLang 9c0155349af1、AutoMan a517f04999ca、AutoUI 385d2f4714b4、AutoOS 7ab9d0806720；实际开工按正式输入重冻。

| 行 | 当前真实入口和证据 | 本包要关闭的路径 |
|---|---|---|
| UI-01 默认 Vue 桌面 | [desktop.ps1](../../../auto-os/scripts/desktop.ps1) 默认 Track=vue，调用 auto run --desktop。[AutoMan main.rs](../../../auto-man/crates/auto/src/main.rs) 的 propagate_candidate_ui_lane 依赖显式候选。[vue.rs](../../../auto-ui/crates/auto-ui-tools/src/vue.rs) 的 generate_desktop_host、ace_front、ace_vue_sfcs 仍有旧 SFC 生成链。 | 让 Windows 默认桌面和正常 auto run/build 的 Vue 前端、组件、Store 与桌面聚合消费 ACE A2TS 产物。启动、生成、浏览器交互均以同一次实际发布的文件为证。 |
| UI-02 受管 VM 工具与动态 UI | [host.rs](../../../auto-ui/crates/auto-ui-tools/src/host.rs) 仍 spawn --internal-vm-exec；[auto_ui_tool.rs](../../../auto-ui/crates/auto-ui-tools/src/bin/auto_ui_tool.rs) 保持旧 UI 和 VM HTTP 子进程臂。[run_vm.rs](../../../auto-ui/crates/auto-ui-tools/src/run_vm.rs) 与 [dynamic_build.rs](../../../auto-ui/crates/auto-ui-runtime/src/dynamic_build.rs) 保持旧动态 UI，[AutoMan cmd_run.rs](../../../auto-man/crates/auto/src/cmd_run.rs) 的裸 UI 脚本仍进该臂。 | 让受支持的 tool/UI 命令、动态 UI 脚本、Iced/桌面/RQHost 路径使用现有 ACE 产品入口，按实际能力保持可观察业务、取消及重启。取消旧直接执行臂的生产可达性。保留历史 descriptor 语义时映射至新实现并实测。 |
| UI-03 后端隐含旧 VM | [run_vm.rs](../../../auto-ui/crates/auto-ui-tools/src/run_vm.rs) 的 prepare_checked_back_topology_for_plan 在 split 通道调 back_proxy::start。[back_proxy.rs](../../../auto-ui/crates/auto-ui-runtime/src/back_proxy.rs) 的 load_back_session 构造 AutoVM。桌面受管服务还可能由 [desktop_backends.rs](../../../auto-ui/crates/auto-ui-tools/src/desktop_backends.rs) 选择旧 VM HTTP 子进程。 | 核每条 merged、split、managed 及照片专用会话的实际实现和消费点。将进入旧 VM 的 Windows 生产腿换成 1274 已验 provider/新链执行，保持接口、身份、线程/取消、数据库、照片和宿主权限。 |
| UI-04 遗留 emitter 和共享渲染 | [ts_adapter.rs](../../../auto-ui/crates/auto-ui-compiler/src/ui_gen/ts_adapter.rs) 使用旧 TypeScriptTrans，[auto-lang-core](../../crates/auto-lang-core/src/lib.rs) 仍导出 vm/trans。[UI runtime Cargo](../../../auto-ui/crates/auto-ui-runtime/Cargo.toml) 默认 ui-iced，ACE bridge 由上层组合。[AutoUI tools Cargo](../../../auto-ui/crates/auto-ui-tools/Cargo.toml) 默认开启 ace-vue。 | 查 Vue 正式闭包中的旧 AST 生成及真实调用，剥离旧 emitter/VM 的执行职责。保留已经核实为中立的 Iced、主题、方言、值、能力声明和协议，按符号列证。Vue 生产消费的 TS 语义继续验收。 |
| UI-05 OS-064 产品及默认发行 | [apps.manifest](../../../auto-os/apps.manifest) 29 个活跃 App 中 28 个 launch=ace、1 个 native；[ACE 宿主](../../../auto-os/host/desktop/src/ace_host.rs) 的前端拒绝 vm/legacy，986 验证了五桌面模块的 AC。现有 [Vue 桌面测试](../../../auto-os/scripts/tests/test_vue_desktop_track.py) 把默认桌面启动与显式 ACE SFC 单测分开。 | 以同一个最终安装包沿实际入口复验支持清单和各 App 声明模式。桌面三车道维持原收据分母，AutoScape 保持 native 壳，auto-kanban 保持退役。记录默认 Vue 宿主与具体已验前端的同源关系。 |

## 5. 详细设计

### 切换与实现归属

- 普通 Windows desktop.ps1 保持 Vue 默认轨，正常工具 API、auto run/build 和桌面聚合都消费新生成链。复用 ACE A2TS 的生成产物、官方运行时及现有 Vue bundler。默认构建带所需 provider，显式 ACE 别名与默认等价，缺运行时/工具或要求旧引擎时具名拒绝并保护现有输出。仅设置环境变量或改变 help 文案不足以关闭 UI-01。
- Iced 普通生产入口使用已验 ACE 调度。旧名称 vm 若是已支持的 descriptor 而非引擎选择，按 T-01 冻结的语义映射到新链，并用真实产物验证。明确要求旧解释器的 renderer/隐藏入口/环境值具名拒绝。检查运行器与工具宿主的 spawn、取消、日志、EOF、再开和异常恢复。
- UI-03 对前端、后端及实际子进程分开取证。保留同进程及环回拓扑的授权和产品语义，使用 1274 正式服务接缝与现有 ACE host 调用。以 013/015 的真实读写和恢复、媒体/照片 host provider 作为区分性用例，前端进入 ACE 仍需逐后端观察旧 VM 零初始化、零注册、零执行。与 [1273](1273-age-source-backend-wiring.md) 的 015 --source 接缝按实际落主切片交接，避免同时编辑同一 provider。保留 [D-1015-UI-ADD](KNOWN-DEBT-AND-RISKS.md) 的 Rust 交付三段行为判据，按其原 owner 核收据，复用本包实际覆盖的结果。
- 1274 已交的 CLI、服务、转译归 1274 发起实现，1275 消费其冻结版本并负责 UI 差额与整体验收。最后去除 Windows 生产构建中的旧执行/发射实现、注册、功能开关和文件载荷。中立模块逐符号证明用途和真实依赖。仍需保存的旧对照移出新版日常测试、支持 feature 与发行闭包，旧安装仅以独立旧版本回滚。真实双平台共享边先核 Linux owner，保持当前 Linux 合同与专用环境验收顺序。

### 删码与退役分工（r4）

1. **`PLAN-1275`（本计划，零冲突立即执行）**：完成 `UI-01`–`UI-05` Windows 默认切换与入口退役（默认 Vue/Iced 传播、拒绝 `--internal-vm-exec` + `AUTO_UI_ENGINE=vm|legacy`、`--internal-vm-http-server`、`AUTO_BACKEND_IMPL=vm`、`AUTO_UI_ACE_VUE=0|legacy` 与旧动态 UI VM 回退），并实跑 `auto-man`、`auto-ui`、`auto-os` 验收。
2. **交接 [PLAN-1277](1277-ace-age-experimental-promotion.md)（等在途 `1252`/`1143`/`1273`/`1279` 合并后执行）**：①将依赖旧 VM/Trans 的旧测试用例迁移至 ACE/AutoDown 后物理删除旧测试；②仅将少量真正共享的纯类型声明迁入 ACE crate；③整库退役替换 `auto-lang-core/src/{vm,trans,interpreter,execution_engine.rs,script_entry.rs}`、`a2r-actor-tests`、`auto-playground` 旧前门及 legacy `auto-ui-runtime`（替换为 AGE/ACE 对应库）并同步扶正 `experimental/`。

1274 交每个受支持消费者的构建和默认运行收据。本包补齐实际 UI/App 声明模式，并在独立 worktree 对删除范围做切断预演。首个失败归调用方，先迁移引用和实际引擎选择，再进入最终候选。检查底层 AutoVM 会话、旧 Rust/TS emitter、旧动态 UI 执行及其 re-export、构建项、feature、公开注册入口和 vendored/SDK 副本。确定已退出的旧实现从当前修订物理移除，历史版本保留回溯与独立回滚。

最终按逐仓矩阵使用同一已删码的源码、锁和产物身份，从空产物目录重建 AutoShell、AutoMan、AutoWeb 等直接使用者，以及 AutoAI、编译生成项目、安装脚本、工具和产品 App 等实际间接使用者。代码清理只移除旧执行/生成职责，共享值、渲染和中立 ABI 逐符号核证后保留。运行证据使用受支持的日常命令、合理的默认环境和原声明模式，显式旧入口具名拒绝。检查真实读取的 SDK/二进制来源，阻止 PATH、上次构建、预生成源码、vendored 文件及另一检出带回旧实现。受支持的共享平台由各平台 owner 按本版范围确认切换和实际重建；Windows 主机执行 Windows 验收。

### 规范增量

| ID | 目标 | 原行为与待交付行为 | 对应验收 |
|---|---|---|---|
| SD-UI | [m2-autoui.md](../specs/ace-migration/m2-autoui.md) | Vue 显式候选及混合入口改为 Windows 默认 ACE/A2TS，明确 Iced、动态 UI、受管后端及兼容描述符的已验范围。 | AC-VUE、AC-UI |
| SD-RELEASE | [m2-release.md](../specs/ace-migration/m2-release.md) | 补默认 Vue/Iced、工具和后端同一已安装候选的清单、产物与运行证据。 | AC-PACK |
| SD-RETIRE | [m2-retirement.md](../specs/ace-migration/m2-retirement.md) | 在 987 已验证范围上追加 Windows default/all-features、真实 CLI/SDK/UI/后端及发行闭包的退役证据和保留符号边界。 | AC-RETIRE、AC-PACK |

路线只在独立复审及落主后登记 V06-ACE-04 的新验收通过记录。旧签章和账本保留其冻结身份。沉淀现行规范后依原 provenance 合同重核受影响的义务摘要与身份钉，补跑 auto-lang-core 中的 obligation_ledger。已发现差额、完成后的具名生产支持、历史边界和实际输出清理由本 Plan 折入收据。

## 6. 测试设计

以下为拟执行检查。T-01 固定既有用例的 source、平台、产物、结果与失败阶段。复用现有入口的同时补默认选择及后端证明，保存首错、隔离重放和已批准适用边界。

| ID | 真实入口和样本 | 正例、负控与观察 |
|---|---|---|
| V-VUE | OS 的 test_vue_desktop_track.py，使用无 ACE 环境开关的 desktop.ps1 与正式 auto.exe，复用 desktop-host、plan1072_vue_web 和 OS 支持清单。 | 用新产物身份和真实 producer 计数证明 ACE A2TS，浏览器真实交互和后端状态符合独立 oracle，含一个多组件/store 和一个真实后端应用。pin 错运行时、无 ACE tool、坏源均具名拒，旧 SFC 保留。单只 HTTP 200 不能关闭默认选路。 |
| V-UI | 受管 Tool UI、正常 Iced/ACE 桌面和原支持的动态 UI 脚本，复用 OS test_v_shell_age.py、test_galleries_ace.py、test_v_neg_and_ba01.py、test_host_proof_mix.py。 | Node 根与五桌面模块保原 AV/AC/A2R 条件，产品逐 App 按原声明模式。真窗检查、状态更新及同一事件链结果全齐。验证 --internal-vm-exec、--internal-vm-http-server 和显式旧 engine 不能执行旧程序，验证关闭/再开、旧实例隔离与 pid 回收。 |
| V-BACK | 原 Notes/AutoEdit、文件/相册等实际后端，按声明拓扑跑 merged、split 和 managed，复用 plan984_auto_edit 与对应 App 的 ace_acceptance.py。 | 真实 handler 读写、回环或零 TCP、数据持久、权限和异常下的关闭。按每个实际进程记录新执行者及旧 VM 零初始化、零注册、零分派。坏后端或缺 provider 返回具名错误，状态和已用安装保全。 |
| V-RETIRE | 构建受支持 Windows 默认 Full/Core/SDK、all-features、AutoUI tools/runtime 与 OS 实际装配。冻结 CLI/UI/SDK/依赖身份。 | 对账 Cargo 图和实际构建单元、安装 manifest、已生成文件与执行记录。重放 p987 守卫及新增的真实入口控制。让错候选、旧 engine、旧构件或老 emitter 有意进入验证输入，均触发拒绝。保留中立模块的正对照须真实通过。 |
| V-REBUILD | 接 1274 V-DOWNSTREAM 的逐仓矩阵和本包 UI/App 分母，以最终删除旧执行/发射源码、Cargo 条目和公开导出的冻结版本构建全部受支持下游。使用原各仓实际入口和空产物根。 | 当前候选树和发布 SDK 不含已退役源码/导出，逐仓构建与默认真实业务通过。故意引用退役符号、替换旧 SDK 或加入历史构件的负控被拒；有编译或业务失败的行在修复前保持待验。 |
| V-INSTALL | 复用 986 事务安装与 987 冻结重建、仓外执行，安装包走其真实默认入口而非开发源码。 | 清环境重定位、升级、坏包回滚、隔离旧版回滚及用户数据校验通过；最终已安装的 CLI、Vue、Iced、服务、FFI/库组合使用同一冻结身份。迁移后无旧执行器/编译器驱动和旧二进制进入新版包。 |

AutoLang 受影响并集以 cargo t ace-source ace-av ace-native ace-a2x ace-m2-build ace-artifacts generated-delivery-controls integration 作候选，T-01 根据真实共享改面及消费者定范围，覆盖发生改动的职责组。AutoUI/AutoMan/AutoOS 沿各 owner 命令和 §6 测试实跑。Windows 环境继续按仓规排除 Linux/WSL。到期批量回归由版本收口在主检出单实例执行，覆盖最终有效交付，同时保留首跑与修复复验结果。

## 7. 验收标准

| ID | owner_stage | 关闭条件 |
|---|---|---|
| AC-MAP | work | UI-01 至 UI-05 的默认、显式、可安装和实际运行根有唯一 owner、支持模式和可观察结果。每条旧引用完成执行职责、中立职责或历史用途判定。 |
| AC-VUE | work | 普通桌面脚本和受支持 Vue 操作无需用户开关，真实 ACE A2TS 产物与 Vue 生产交互、主题/Store、业务数据和恢复验收同源，旧生成路径无分派。 |
| AC-UI | work | 支持的 Iced、动态 UI、工具、RQHost 和实际桌面后端的新链通过。显式旧引擎入口具名拒绝，应用原声明模式和桌面适用车道守恒。 |
| AC-RETIRE | work | default、all-features 和已支持 Windows 安装形态的构建、发布与运行无旧 VM/emitter。可验证保留项均为中立依赖或独立历史材料，负控能识别真实回流。 |
| AC-REBUILD | work | 已确认退出的旧源码、导出和构建/发行项从当前版本删除。1274 及本包逐仓分母在同一删码冻结候选上全部通过 V-REBUILD，记录真实调用链、候选身份与原业务结果。 |
| AC-PACK | work | 在最终无旧链冻结提交重建、重装，并按 V-INSTALL 复验 1274 被采用的 CLI/SDK、UI、后端、FFI 和发行路径，证据绑定实际读取的同源包。 |
| AC-REVIEW | review | 独立逐行核 V06-ACE-04、两包收据、实际删除清单、逐仓复建、所有负控及范围，无未归属生产调用。 |
| AC-DELIVERY | merge | 规范、路线、跨仓落主身份、归档和清理齐全，正式向 v0.6-M2 联验交 Windows 退役收据。 |

## 8. 执行步骤

- [x] T-01 · work · 先复现 UI-01 至 UI-05 现行实际路径，冻结 App 模式、前后端、发行配置与旧路径对照。允许先行只读取证，实施等 1274 正式接缝。AC-MAP。
- [x] T-02 · work · 用正式 CLI/SDK 接缝切换默认 Vue 桌面和实际 UI 操作。改 desktop.ps1/AutoMan UI 选择与 AutoUI Vue 生成，跑 V-VUE。AC-VUE。
- [x] T-03 · work · 迁移受管 UI/HTTP 旧入口、动态 UI、实际 merged/split/managed 后端，跑 V-UI 和 V-BACK。AC-UI。
- [x] T-04 · work · 用下游切断预演清掉剩余直接和间接引用，删除已确认退役的源码、导出、构建和发行项。逐项核可保中立符号和历史版本回滚，跑 V-RETIRE。AC-RETIRE、AC-REBUILD。
- [x] T-05 · work · 用 T-04 实际删码的冻结候选逐仓重建和安装，跑 V-REBUILD、V-INSTALL 及受影响完整并集。逐行汇总消费者收据和实际候选身份。AC-REBUILD、AC-PACK。
- [x] T-06 · review · 独立检查 V06-ACE-04 的正负证据、编译单元、所有实际产物和新旧路径使用，核规范增量。AC-REVIEW。
- [x] T-07 · merge · 交正式 Windows 退役收据，落主、规范沉淀、更新跨仓冻结清单与路线。AC-DELIVERY。
- [x] T-08 · merge · 归档并逐实际输出路径对账、守卫和清理，向版本联验登记精确交付身份及可复用的验收范围。AC-DELIVERY。

执行获确认后使用 D:/autostack/.wt/lang-1275/auto-lang 及同组实际改动仓。材料统一在 D:/autostack/plan-artifacts/plan-1275/，开工登记。独立复审绑定四类结果：CLI 收据、UI/后端收据、最终构建/install manifest、重装和真实入口。任务状态与收据记本 Plan。

## 9. 复审记录

2026-12-07，stage: new，PLAN-1275 r1，outcome: pass（规划静态核验）。以 §4 的各仓提交和 987 正式交付作为差额基线，已核默认 Vue 开关差异、UI 挂载和 split 后端 VM 构造、应用矩阵及现有测试。next: 用户确认后 T-01，实际切换使用 1274 正式接口。产品、构建和安装用例待实施。

规划交接检查 0–10 章节、8 个任务、7 项验收、组名、计划依赖及源文件引用均有效。

2026-12-07，stage: new/revision，PLAN-1275 r2。把 1274 的逐仓验收作为输入，新增 V-REBUILD 与 AC-REBUILD，要求在已物理删除退出项的最终冻结候选逐仓重建、重装并跑默认业务。此记录为规划合同，真实切断、删码与跨仓验证待实施。

2026-12-07，stage: review/merge，PLAN-1275 r4，`verdict: approved`。独立复审（`research` subagent `d1e43bd5`）核证 `UI-01`–`UI-05` 全部交付与负控守卫；已合入 `auto-ui@c5f66863`、`auto-man@5ad481d6`、`auto-os@4abef0ad`；已同步 `SD-UI`、`SD-RELEASE`、`SD-RETIRE` 与交付/复审报告（[1275-delivery.md](../reports/1275-delivery.md)、[1275-independent-review.md](../reports/1275-independent-review.md)）。`auto-ui` 18/18、`auto-man` 25/25、`auto-os` `test_vue_desktop_track.py` 4/4 PASS（`plan980_ace_vue_tool_wiring` `⑨c` 为外部 `auto-notes/fp_editor.at` 漂移）。整库物理删码与 `experimental/` 扶正按 r4 裁定交 [PLAN-1277](../1277-ace-age-experimental-promotion.md)。

## 10. 待澄清事项

T-01 确认现有 Vue 应用登记、独立后端、Rust 生成 App 的支持边界，区分登记与真实可运行。发现受支持业务需新 ACE 能力时，保留原用例并在现有两计划的责任方补齐。1273、OS/Linux、旧协议及其他实际外部消费者依交集核定写入归属。若确需调整兼容承诺或版本范围，以具名用户裁定为准。
