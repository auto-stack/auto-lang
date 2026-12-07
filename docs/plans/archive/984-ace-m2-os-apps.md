---
plan_id: PLAN-984
status: archived              # drafting → executing → execution_done → reviewed → archived
feature_name: AutoOS全部应用与系统宿主迁移
author: [Codex]
created_at: 2026-11-06
updated_at: 2026-12-06
plan_revision: 21
current_step: 25
total_steps: 25
depends_on: [PLAN-959, PLAN-969, PLAN-970, PLAN-971, PLAN-972, PLAN-973, PLAN-974, PLAN-975, PLAN-977, PLAN-978, PLAN-980, PLAN-981, PLAN-982, PLAN-983, PLAN-1188, PLAN-1194, PLAN-1195, PLAN-1249, auto-os/PLAN-064]
supersedes_spec_components: [docs/specs/ace-migration/replacement-scope-and-evidence.md]
new_spec_components: [docs/specs/ace-migration/m2-os-apps.md]
touched_goals: [GOAL-002]
---

# [PLAN-984] AutoOS全部应用与系统宿主迁移

## 0. 变更摘要

2026-12-06 r21。**归档（25/25，终态）**：用户裁定"984 归档"。T-06：Spec `m2-os-apps.md` 按现状沉淀；T-07：路径对账后删除 scope（56,435 文件 / 21.8 GiB）与 `lang-984` 工作树组（9 个仓、75G），具名保留 3 个交接件给 986。**带着归档的未决**（不阻本包，各有去处）：桌面五模块的 AC 车道在 1249 之后候选上未验证（`D-984-09` → 986）；`D-984-10`/UK-06 在 987 的接收记录未补；984 新增行在 4 个文件里的排版漂移未修；985 的面板与配置消费者登记接收未同步；`shell.at` 约 1/10 的启动期静默退出（`D-984-11`）；PLAN-1249 的 `ace-workspace` 整组未完整验证。

2026-12-06 r20。T-05 最终复审通过（23/25）：0 Blocker；959 分母下归 984 的每一行都有已核实落主的证据，无空承诺、无变通补丁、无 unknown。`AC-CFG-HANDOFF` 据此勾选。归档前（T-06）须处理：Spec `m2-os-apps.md` 过期与缺节、`D-984-10`/UK-06 在 987 的接收记录、配置消费者登记交 985/B、4 个文件的排版漂移。余 T-06、T-07。

2026-12-06 r19。B-CLOSURE-R 独立复审通过（22/25）：0 Blocker；复审者独立复现对账门、桌面探针与配置消费者登记，另指出 `D-984-09` 台账表述与 OS-064 已提交证据不符、部分交接行在 owner 计划缺接收记录，均已处置或登记。补充事实：带 AC 运行时库再探一次，1249 之后的候选 AC 车道仍 0/5——模块要先经 OS-064 流程的构建步骤，由 986 用完整流程执行。未决：`D-984-10`/UK-06 在 987 的接收记录尚未补。下一步 T-05 最终复审。

2026-12-06 r18。B-CLOSURE-V 闭合（21/25）：PLAN-1249 已落主归档（auto-lang `a01d7ae5fe` + 归档 `b12cf3770e`，auto-ui `deb0d921`），用其候选重探桌面五模块——AV 5/5、A2R 5/5 存活，`D-984-08` 关闭；AC 波次按 §10 裁定交 PLAN-986（986 r17 已接收 T-01/T-03/T-04），`D-984-09` 保持 OPEN；对账门独立重跑 `CLOSURE_GATE: PASS`、负控 7/7；CFG-HANDOFF 腿按"逐产品登记"闭合（本包无 ACE 配置文档消费者）。`ace-workspace` 整组仍记未完整验证（见 1249 归档 r7）。下一步 B-CLOSURE-R 独立复审。

2026-12-05 r17。用户裁定 §10 闭合范围：AC 波次交 PLAN-986；桌面 `shell/*.at` 的 A2R 车道留在本包闭合范围，由新立的 [PLAN-1249](1249-ace-a2r-desktop-module-lane.md) 修复（已列入 depends_on）；App 按各自声明模式验收。本包等 1249 落主后收口 B-CLOSURE-V。

2026-12-05 r16。前置 1068 与 auto-os/PLAN-064 均已归档（1068 r21；OS-064 r32 `103/103`，归档提交 `b6f303a`，`auto-os main@110e834` 为其祖先链）。B-CLOSURE-I 完成（20/25）：对账台账换成 OS-064 正式收据并新增逐车道桌面探针，7 负控全过。B-CLOSURE-V **未闭**：OS-064 四道正式门在保留候选上独立复放全绿，但本包 AC-B-CLOSURE 点名的"桌面 `.at` … AV/A2R"里，5 个 `shell/*.at` 的 A2R 车道只有 `shell.at` 存活（D-984-08），AC 波次本机无可执行的同源运行时库（D-984-09，已裁定交 986）。B-CLOSURE-V/R 与 T-05..07 等 PLAN-1249 落主。

2026-12-03 r15。1188 共用 A2R 前门已阶段合入。新增 [1194](1194-ace-a2r-package-stdlib-data-compat.md) 和 [1195](1195-ace-a2r-controlled-host-streaming-network.md) 的分阶段接收关系。两产品源集与兼容接入可先行；Auto Code Rust 业务验收只消费共用前置及 1188 T-07 收据，`http.listen` 仅归 Auto Coder。

2026-12-02 r14。B-SHELL、B-AI 已正式阶段交付，按 §8 同步进度为 10/25。B-CODER/B-CODERS 共用的分层工程发现、包绑定与 A2R 语言前置归 [PLAN-1188](1188-ace-a2r-coder-project-frontdoor.md)。产品业务验收继续由本计划承担。B-EDIT 使用独立仓正式 AGE 入口，与 1188 并行；B-CLOSURE 可先对账，最终核各批和 OS064 正式结果。

2026-11-19。图形 W2 由 [1097](1097-ace-ac-autoui-w2-and-age-host.md) 交付。W1 完整范围取 1071 已交子面及其后继完整 AV 收据，W3 取 1074，1068 交三端最终验收。

### 2026-11-19 · AutoMan UI 与导出接收范围

AutoMan UI 交接查 [982 的 Vue/Iced 双端](982-ace-m2-man-gen.md)：Web 取 1072 的 A2Vue/TS，桌面取 1074 的 A2R/Iced，并按适用条款消费 UI 三波。实际 Tauri 格仍由 1073 产品收据负责。A2Ark/A2Jet 旧 Demo 仅作历史，产品化待 v0.7 或 v0.8 再排。C 工程如有实际依赖，接新版 A2C 的 CMake/Ninja 产物。

### 2026-11-19 · 980/981 后继接口

980/981 作为已验基础来源。B 的 UI 接收 [1071](1071-autoui-w1-av.md) 的 UI-W1-AV、[1097](1097-ace-ac-autoui-w2-and-age-host.md) 的 UI-W2-AC 和 [1074](1074-autoui-w3-a2r.md) 的 UI-W3-A2R。实际 Vue/Tauri 模式取 [1072](1072-autoui-vue-web.md)/[1073](1073-autoui-tauri.md)，所用 AGE 产品域按[AGE 交付表](../../design/strategy/age-m2-three-route-strategy.md#后继交付与消费)取实际来源/[1076](1076-age-a2r-game-2d.md)/[1077](1077-age-a2r-game-3d.md)。全量 OS 桌面仍由 OS064 独立交付。跨仓接收点是 auto-os/PLAN-064 的 §5 HOST/B-OS 和 A05..07 原 980/RUST 引用，分别按上述三波和 1074 工程接口核对；本计划保留正式收据消费与交接责任。

2026-11-16 r9（Godot/TS 范围历史）：依用户本轮裁定及[Design55 §5.1](../../design/55-ace-m2-complete-language-and-product-replacement.md#51-m2目标范围裁定godot后置ts按生产消费闭包2026-11-16当前优先)，本包与OS064仍覆盖本版实际桌面/App/服务及required A/B职责；目标维度按本轮范围，不把Godot/TSCN或独立无消费的a2ts目标作为全App迁移的额外阻塞。现用 Vue Web、Iced、独立现役产品模式及 AGE 自有 2D/3D 仍完整保留，25任务不变。 本次只修订规划，未实施/测试/合入或恢复目标；新增验收尚未执行。

2026-11-12 r8：按用户要求以963同等标准补本包具体输入/独立预期、类型与代码职责、旧AutoVM/A2R及真实消费者到ACE验证映射；原任务/AC/V/依赖/预算/阶段与进度保留。本轮只修订规划，不实施/建树/生成fixture/运行产品；旧历史记录不作当前完成证明。

历史修订：2026-11-11 r7当前：明确B-CLOSURE-V可在OS064正式来源齐后交AGE/AG031所需OS覆盖切片，不等本包其它非桌面consumer全迁；整项CLOSURE及本Plan仍须全部原范围。25任务、0完成，A/B原门不变，仅规划。

历史修订：2026-11-10 r6执行版：跨M2-A/B。本轮把阶段安排落实到本Plan的开工前置、执行顺序和A/B交接；原任务/AC/范围保留，所有任务仍未执行。以§5的最小接口和§8的分阶段清单为准，不按后文历史轮次的旧总顺序施工。

历史修订：2026-11-09 r5当前：用户正式拆M2为A语言/新库完善、B全产品替换；本包归属**跨M2-A/B**，以§5阶段合同为当前启动/验收边界。旧日期范围/义务不删，所有任务仍未执行；仅规划，不授权施工。

历史修订：2026-11-07 r3：桌面/28应用实施正文拆至[auto-os/PLAN-064](../../../../auto-os/docs/plans/archive/064-ace-desktop-and-app-migration-batches.md)，本包保7个语言接口/非桌面消费者/总闭合批次。全部仅规划，原范围未删除。
历史修订：2026-11-09 r4：用户确认M2需实际承接AGE游戏、传统AutoUI App和AutoOS桌面本身。OS064 r2强化原桌面/Node根AV+A2R验收，本包CLOSURE接其真实收据，不能只核框架/28 App数量。25任务保留、drafting、0/25，仅规划，不另立OS迁移计划。

逐产品迁移桌面shell/launcher/窗口/终端、Editor/Reader/Charts及全部实际App，含musk/down/服务/书稿工具、子模块固定版本、sdk副本和安装消费者；按能力分批收据，不修改业务删功能凑覆盖。

设计与路线：[Design55](../../design/55-ace-m2-complete-language-and-product-replacement.md)、[M2执行路线](../../design/strategy/ace-m2-delivery-roadmap.md)。本包是拟议执行合同，非已实现声明。

## 1. 目标

交付上节完整职责面并保留原源、原已支持行为与真实消费者；禁止用窄profile、typed fixture、emit-only或旧实现fallback冒充产品支持。
非目标：本包之外的新语言设想、AACE自举、任意新平台、无边界全生态桥接。其他包的责任不作为本包完成声明。

## 2. 架构方案

正式依赖以frontmatter并集为准；各批最小接口前置见§5，稳定接口只允许受控准备，最终须正式交付来源。
数据流：原源码/工程输入→统一Schema/CST→共享绑定/query/Checked HIR→AV/AC共享MIR或新A2X provider→中立runtime/领域consumer→实际可观察输出。领域IR不旁路行为verify；缓存不储存信任和宿主授权。

## 3. 技术栈

现有Rust ACE workspace、Auto公共源、共享语法/查询/工件系统及真实目标工具链。跨仓引擎使用各Plan唯一tree/显式SDK；App按OS064当地独立clone规约，不创建junction/symlink。

## 4. 需求分析与背景调查

2026-11-11当前授权：用户要求修正过时规划状态/981计数，并将国风首切片、正式光影与联合验收细化为可执行合同，复用已交研究、不重复立项；本轮只修改规划/导航，不启动实施、建树、制作素材、构建、运行或发布。既有其他会话WIP与归档/当前Spec保留。

本次授权只含设计、路线与相关Plan修订，未含源码/测试实现、生成fixture/SDK、构建、产品运行或merge。阶段依据为用户本轮正式决定；取材当前959冻结分母、TestCase/固定组/ACE源码重放规范及现存owner入口，旧overview的物理路径/别名不覆盖当前Cargo。

本轮已读OS AGENTS、apps.manifest与独立仓/启动Specs；OS要求领域正文在其仓。984不再重复桌面任务，OS064正式交付是本包最终前置。另核auto-shell/auto-ai/auto-coder/auto-code-rs/auto-edit真实Cargo/README/源文件，区分Auto产品、Rust消费桥及历史snapshot；只有实际可达旧引擎义务需迁移。书稿等剩余项由959逐行映射，未分配阻闭合。
2026-11-09追加产品口径只修订规划：OS域正文留OS064 r2，桌面已有`shell/{shell,desktop,switcher,notification_center,dashboard}.at`应明确迁入ACE；普通Node桌面根/原source兼容及AV/A2R实证由OS验，本包核正式来源/结果。无实现/桌面启动/构建/测试授权。

用户2026-11-06授权详细调研并重制M2设计/计划，范围包括完整Auto、AutoUI/AGE、标准库、AutoOS及各应用替换；本轮仅规划，不推定实现/部署授权，未指定工期或模型预算。
读取语言HEAD `de2b606aed298df0f0b342c72d209af990d6d4e2`；共享检出存在其他会话文档WIP。现状证据/哈希见Design55，语义来源按Specs优先，代码差额具名，不改canonical Specs伪造现状。引用会话已通过read_thread读取，其936/944旧状态已由当前归档纠正。

实际入口/文件：
- `D:/autostack/auto-os/host`（本轮确认存在；开工重核符号/版本）。
- `D:/autostack/auto-os/apps`（本轮确认存在；开工重核符号/版本）。
- `D:/autostack/auto-ui/crates/auto-ui-runtime`（本轮确认存在；开工重核符号/版本）。
- `docs/specs/ace-migration/replacement-scope-and-evidence.md`（本轮确认存在；开工重核符号/版本）。

外仓路径仅只读调研；跨仓实施前T-01须读取当地AGENTS并由owner确认同组实施路径与实际门禁。工具真实实现归属须按当前模块Spec与源码核定；LSP已由971确认在auto-ui，不能从语言仓残留固定组名推断package归属。

### 2026-11-12 本轮规划取材与授权

用户要求细化其余ACE M2计划，复用已有研究/合同，仍只规划；本轮不创建实施树/集成分支、不执行T-01探针或产品/正式性能测试、不提交/合入/tag/发布、不改canonical Specs或legacy索引。945–948原M1-TAG及各A/B正式来源门均不因本次文档静态取材放行；既有实施证据/暂停/等待由原owner维护。

取材语言主线读取基面 `f9fb3854beb3886338156cfa61d16f7f84893cc9`（不是所有外仓同SHA；各源hash如下，开工重核正式来源）；本包焦点：桌面与完整应用生态迁移覆盖/收据汇合。已读当前规范入口：[docs/specs/ace-migration/replacement-scope-and-evidence.md](../../specs/ace-migration/replacement-scope-and-evidence.md)。下列是已核路径/结构的规划取材，不宣称逐符号全审或运行通过；旧函数同名/目录存在/历史组绿都不等于新ACE支持。

- [auto-os/host/desktop/src](../../../../auto-os/host/desktop/src)：OS064独占真实桌面实施，本包不复制；目录职责已核，确切符号/闭包开工再核

- [auto-ui/crates/auto-ui-runtime/src](../../../../auto-ui/crates/auto-ui-runtime/src)：公共宿主/嵌入接口；目录职责已核，确切符号/闭包开工再核

- [docs/specs/ace-migration/m2-denominator.md](../../specs/ace-migration/m2-denominator.md)：959冻结分母/新增delta，不以manifest快照封顶；读取SHA256前16 `c3dd5491ec1395aa`

### 2026-11-16 用户目标范围修订与取材

用户明确要求从ACE M2去掉Godot转译，并核实a2vue对TS的真实依赖；本轮仅规划，不删除实现/原源/旧用例，不运行测试/安装Godot或创建/恢复实施树/目标，不改canonical Specs或归档959。读取基面`8a686e8d2399f01c3aa91112aa683f141c0a0922`及并行文档WIP。auto-ui代码核实：`ui_gen/ts_adapter.rs` SHA256前16 `84efe1eb8306dc25`（Stmt回退约858行、Expr委托约2458行）、`ui_gen/vue/script.rs`=`8120f939878ed68d`（handler约288/1732行及computed/body约2596行）、`ui_gen/ark_adapter.rs`=`038454e31c87e786`（同类TS委托）；现行`docs/specs/ui/vue-store-generation.md`=`f422fe6df24cc398`。这是静态读取，不是新ACE TS运行证据。

Godot排除粒度是目标/consumer腿；同一旧源的普通Auto语义、AV/A2R/其他required后端义务不能随Godot一起撤掉。规范中旧“全部在用A2X目标”的历史范围由本次用户裁定覆盖，未来实际交付时落对应SD；当前Spec已验事实不伪造。受修改的旧revision范围/矩阵证明仅保历史，未来独立review须绑定当前revision与真正实现提交。

本轮用户授权：仅修订现有980、981、1068、OS064、985–987及相关路线，不新立项、不启动实施。采用A最小真实交付→985/A M2A-08→B完整UI/Widgets的AV→AC→A2R三波→AutoOS全量迁移→候选/安装/退役。读取语言主线aa257fa1425c31fab48bd544cbd116b2fdce7dcd及现有Specs/已交HELLO、AXR0、SOURCE；UI示例真实源在auto-ui/examples/ui，Widgets源在auto-os/widgets-gallery/src/front/{pages,components}，ui-gallery副本需和规范源去重。新增接面/用例/收据仅是合同，不代表已运行。语言/标准库/非图形FFI的既定基础与测试守恒仍保留，不能借UI延期把普通语言必需能力全部后移。

## 5. 详细设计

### CONFIG-ACE-B交接（2026-11-17）

[982/B-CONFIG](982-ace-m2-man-gen.md)端到端承接GAP-982-CONFIG-ACE；本包不新建配置引擎。原25任务/已交EMBED A面保持，B-SHELL/AI/CODER/CODERS/EDIT按原CLI/构建最小表消费，其中实际配置读取使用IF-982-CONFIG-ACE的受检owned结果，重开/args/env/坏配置不改state与数据、修复后实际再读和业务结果均按原独立oracle核。

CLOSURE逐产品登记真实配置入口/新SDK来源/平台与零旧求值事实，交985/B；OS064仍在三UI波后接产品，不反置为CONFIG或非UI CLI生产前置。不能用新CLI执行腿＋旧eval_config_with_vm的route C状态冒完整B迁移；旧A收据仍有效。见[设计](../../design/ace-config-document-evaluation.md)。

### 三波/OS接收边界（本轮当前）

本包A仍只EMBED的真实最小仓外consumer，原语言/库/文件/后台/配置/资源oracle保持；不等待980/981完整图形、UI三波或OS全量。B的UI消费者按实际模式消费 1071及其后续AV/1097/1074 三波及 1072/1073 接口；OS实际产品只由OS064在UI-W1-AV→UI-W2-AC→UI-W3-A2R后迁，B-CLOSURE最终核其完整桌面Node根公共三端及每App声明模式/数据/双Host和登记增量，不能将旧“AV/A2R”当遗漏AC的豁免。

OS不依本包CLOSURE/985 B最终；本包CLOSURE单向收OS和原其他生态来源。AGE AG031消费OS相关正式切片不反成为UI波或A出口前置。原25任务/0完成不变；旧OS/App规则和非桌面SHELL/AI/CODER/CODERS/EDIT义务不删，不复制OS实施表。V-B-CLOSURE在原行补错波次/错后端/漏App控制，原R与T-05核，本轮未执行。

### M2-TARGET-SCOPE-20261116：本包当前边界

本包与OS064仍覆盖本版实际桌面/App/服务及required A/B职责；目标维度按本轮范围，不把Godot/TSCN或独立无消费的a2ts目标作为全App迁移的额外阻塞。现用 Vue Web、Iced、独立现役产品模式及 AGE 自有 2D/3D 仍完整保留，25任务不变。 当前目标分类/旧义务去向/发行与退役以Design55 §5.1及本节为准；后文旧“全部目标/不缩分母”仅约束修订后仍required的义务，不重新加入用户明确后置的Godot。归档基线不重写，Godot不记PASS或无理由NA，生产TS不得错误排除。

### M2阶段执行合同（当前优先）

依据[Design55两阶段合同](../../design/55-ace-m2-complete-language-and-product-replacement.md#16-m2两阶段正式合同与验证方法2026-11-09当前)；本包=跨M2-A/B。A仅EMBED，按959/969/970/971-A/973/978消费通用接口；不等OS064整包、SHELL/AI/EDIT或产品全验。其余批次全部B，CLOSURE保OS/全生态终验。

| 阶段 | 当前任务归属（保原ID/义务） |
|---|---|
| M2-A准备 | T-01 |
| M2-A | B-EMBED-I, B-EMBED-V, B-EMBED-R |
| M2-B | B-SHELL-I, B-SHELL-V, B-SHELL-R, B-AI-I, B-AI-V, B-AI-R, B-CODER-I, B-CODER-V, B-CODER-R, B-CODERS-I, B-CODERS-V, B-CODERS-R, B-EDIT-I, B-EDIT-V, B-EDIT-R, B-CLOSURE-I, B-CLOSURE-V, B-CLOSURE-R, T-05, T-06, T-07 |

本表中的A是完整能力或具名RG-A验证，不是所有产品迁完；B实现须在M2A-08真实通过后开始，T-01仅准备不越过B门。frontmatter仍是整Plan最终依赖并集，局部A按本节/各批最小接口前置启动，不把985全Plan或B消费者整包置为A前置。原每个AC保完整范围，A只关闭其A切片，不能因B未完提前勾整包review/归档。

跨阶段同Plan按已有phase fold规约先独立复核并正式合入A切片，记录repo/SHA/接口与实际测试来源后供985/A消费；同一唯一tree保留/resync至B完成，不能用分支reviewed/WIP当D。公共文件单写；最终归档/清树仍按全包原门执行。本轮未做fold/merge或建树。

语言/库相关case继承旧公开行为义务并补规范/组合/边界/负控，每条按当前规范与独立expected验证，M1有限豁免不自动继承；产品专有全量用例归B，未执行/缺环境不PASS。详见Design55 §16.5，TestCase/固定原生组沿用，不另建tm/全仓调度。AC自举独立后续、非本包或M2硬门。


LNNN=auto-lang/PLAN-NNN，OS064=auto-os/PLAN-064。frontmatter是正式完成并集，各批按最小前置；各批可独立实施/验证/复核，不是独立Plan归档。本包唯一实施树D:/autostack/.wt/lang-984/auto-lang保留到全包完成；其他owner已有计划则用其唯一树，否则按当地规约建立一次权威改面，App遵OS064独立clone规则。接口准备可用冻结SHA，正式交付必须已落地。

OS064直接依969/970/978/980等上游，不依984整包；984/CLOSURE单向等待OS064。OS主机、28App、gitlink与双Host验收正文只在OS064，不复制第二任务表。
AGE M2的M2-OS-REAL联合门消费OS064实际桌面/各App证据和本包覆盖核对，不要求本包其它非桌面消费者反向成为979/980/981前置。语言支持、AGE渲染支持、真实产品装配分别验收；不能把979/980/981完成直接称桌面已迁，也不等待AGE/ACE完整M2标签才执行OS批次。

| 批次 | 交付 | 最小前置 | owner |
|---|---|---|---|
| 984/EMBED | 通用嵌入与候选SDK交接 | L959/L969/L970/L971/L973/L978 | auto-lang |
| 984/SHELL | AutoShell脚本与结构化管道 | 984/EMBED; L972/L973/L974/L975; 982/EXEC | auto-shell |
| 984/AI | AI服务与工具执行桥 | 984/SHELL; L974/L975; 982/EXEC | auto-ai |
| 984/CODER | Auto Coder原Auto工程 | 工程接入取 984/EMBED、L974/L975、982/RUST 和 1188 P1＋P2；业务验收取 1194/COMMON＋CODER-DATA、1195/COMMON＋CODER-LISTEN、1188 T-06 正式收据 | auto-coder |
| 984/CODERS | Auto Code Rust与Auto对照工程 | 工程接入取 984/EMBED、L974/L975、982/RUST 和 1188 P1＋P2；业务验收取 1194/COMMON、1195/COMMON、1188 T-07 正式收据 | auto-code-rs |
| 984/EDIT | 独立Auto Edit编辑器 | L980/L971/L978; 982/EXEC | auto-edit |
| 984/CLOSURE | 全生态与OS正式收据闭合 | 984/EMBED; 984/SHELL; 984/AI; 984/CODER; 984/CODERS; 984/EDIT; OS064; L980/L981/L982/L983/L977 | auto-lang协调 + 各产品owner |

### 984/EMBED：通用嵌入与候选SDK交接
改面（核存在）：`crates/auto-lang-core/src/execution_engine.rs`；`docs/specs/ace-migration/replacement-scope-and-evidence.md`。
I实现：补齐经959确认的非UI嵌入缺口，验证独立宿主消费公开ACE session/host/工具接口；形成source、候选SDK与兼容错误合同，不在本包重新实现OS host。
V验收：仓外独立consumer运行原多模块脚本，跨session隔离；错SDK、权限拒绝、坏更新与关闭资源有独立结果；969/978现有收据可复用但需实际外部consumer。
R独立复核：绑定本批revision/source/工具/SDK/consumer身份核正反例，未执行/缺环境不PASS。

### 984/SHELL：AutoShell脚本与结构化管道
改面（核存在）：`D:/autostack/auto-shell/ash/Cargo.toml`；`D:/autostack/auto-shell/ash/auto-shell`。
I实现：替Shell脚本运行和Auto值桥旧入口，保结构化管道/CLI与沙箱策略；ash-gui若含可达旧执行链映射980，不能只验命令Rust部分。
V验收：原脚本闭包/try/catch、结构化管道结果与独立expected相符；read-only拒绝不触写，真实错误不系统shell回退；取消子进程回收。
R独立复核：绑定本批revision/source/工具/SDK/consumer身份核正反例，未执行/缺环境不PASS。
084/SHELL交付收据（2026-11-29；auto-shell的PLAN-084已归档。这是证据交接，不是B-SHELL完成声明）：
- 可定位证据：`D:/autostack/auto-shell`的`docs/plans/archive/084-ace-av-script-pilot.md`（main `c5fd9c6`，`status: archived`、`completion_kind: delivered`）——§8.9是逐项覆盖表，§8.10～§8.27是各轮实测与返修，§9是第十四轮独立复审`pass`（`plan_revision: 1`、`reviewed_commit: e022e9b`、规范`313aa7f`）；规范`docs/specs/script-runtime.md`（`eac0b81699d4c3e4…`）。
- 覆盖：结构化管道结果与独立expected相符（V-01，stdin与脚本文件两入口同为`a.txt:b.txt
marker
`）；read-only拒绝不触写（V-02，退出1、标记文件不存在、其后语句不执行）；失败的脚本不换引擎重跑（派发追踪断言+受控变异）；取消子进程回收（V-04，真实控制台Ctrl+C，子进程退出并被回收，取消点之后无副作用）。
- 部分覆盖：原脚本闭包（带类型的闭包可用；无类型`fn(x)`是`text/source.syntax`）；try/catch（可运行、`try/finally`可用；除零这类语言陷阱接不住，以`run/av.trap/DivByZero`结束）。
- 未覆盖：仓内35个示例脚本在`av`上的逐个可用性；其他平台（只有Windows x64，`auto-lang-ace-host`只在该平台编译）；`av`仍是非默认候选——默认引擎仍是AutoVM，发布默认切换未验收；AI/CODER/CODERS/EDIT/CLOSURE不在本收据内。

085/SHELL 交付收据（2026-12-02，Windows 显式 AV）：

- AutoShell `main` 已合入 `cf0c6b6b3c8e`，归档提交 `fcce9d3ffd02`。归档位于 [AutoShell PLAN-085](../../../../auto-shell/docs/plans/archive/085-ace-av-windows-entrypoints.md)，当前规范位于 [AutoShell 脚本运行时](../../../../auto-shell/docs/specs/script-runtime.md)。复验锁定 auto-lang `718fd3ec58fc` 与 auto-ai `2f60fb88bb6e`。
- Windows CLI 27/27、真实控制台 6/6、AI 工具线程专项 1/1。同一二进制实跑 AutoVM 的初始化、注册、派发各 1 次，显式 AV 的 startup、插件、`source`、自动加载、提示符、编辑器、脚本、命令、嵌入和工具验证均无旧生命周期事件。
- 隔离的 36 个示例含两份插件脚本，35 项存在差额，1 项在两个引擎上均因前置条件退出。逐项结果见归档 §8。语言首次诊断 34 项，覆盖返回标注、推断、入口重名、`while`、`Dyn` 迭代。余下一项为 `--no-exec` 的宿主策略呈现差异。依照 PLAN-1182 的脚本 profile 和入口并存合同复跑适用样例，再由 B-SHELL 验收剩余兼容要求。跨平台默认切换、GUI/外部嵌入消费者和彻底删除 AutoVM 见 [AutoShell 设计 041](../../../../auto-shell/designs/041-ace-script-runtime.md)。

### 984/AI：AI服务与工具执行桥
改面（核存在）：`D:/autostack/auto-ai/Cargo.toml`；`D:/autostack/auto-ai/docs/specs/auto-ai-cli/shell-execution.md`。
I实现：核实际ACE可达桥与ash发现/脚本工具，迁有旧依赖处；纯Rust daemon不因在生态内而强制改写，保服务协议、路由、取消与策略。
V验收：隔离真实daemon+可控本地协议服务验证流/取消/并发和工具错误；显式ash身份、拒绝不fallback、使用记录正确；既有真实上游腿若属原义务仍单列，缺凭据未执行。
R独立复核：绑定本批revision/source/工具/SDK/consumer身份核正反例，未执行/缺环境不PASS。

### 984/CODER：Auto Coder原Auto工程
改面（核存在）：`D:/autostack/auto-coder/coder/main.at`；`D:/autostack/auto-coder/coder/sse.at`；`D:/autostack/auto-coder/coder/runtime/session.at`。
I实现：用新A2R/ACE构建原多文件工程，保SSE/工具/权限/REPL/会话；不把main_merged或旧生成Rust当唯一入口。
V验收：两provider协议、分段SSE、取消/重试、隔离会话恢复与工具失败逐项；原Auto源无业务删减，生成物不手修。
R独立复核：绑定本批revision/source/工具/SDK/consumer身份核正反例，未执行/缺环境不PASS。

### 984/CODERS：Auto Code Rust与Auto对照工程
改面（核存在）：`D:/autostack/auto-code-rs/Cargo.toml`；`D:/autostack/auto-code-rs/auto/main.at`。
I实现：核Rust工程及Auto源生成入口的真实旧依赖，切新构建链并保原API/tool/runtime/CLI流程；snapshot只作历史，不假称当前生产入口。
V验收：原Auto入口生成后真实API/工具/会话执行，对独立expected；Rust参考结果另列不掩盖共同错误，坏源不破坏当前产物。
R独立复核：绑定本批revision/source/工具/SDK/consumer身份核正反例，未执行/缺环境不PASS。

两批以 [1188](1188-ace-a2r-coder-project-frontdoor.md) 已落主的 P1＋P2 声明各自生产源集、处理可见性和接收者并冻结独立业务预期，给 T-07/T-06 提供可复跑的产品源。共同输入取 [1194](1194-ace-a2r-package-stdlib-data-compat.md) 和 [1195](1195-ace-a2r-controlled-host-streaming-network.md) 的 COMMON 阶段正式收据。Auto Code Rust 的 T-07 工程收据齐后即跑原 V-B-CODERS；Auto Coder 另消费 CODER-DATA、CODER-LISTEN 和 T-06 工程收据后执行原 V-B-CODER。每批保留独立复审。整案依赖列表是最终验收汇总，各批启动和接收按 §5，B-CODERS 不等待监听切片或生产计划归档。

### 984/EDIT：独立Auto Edit编辑器
改面（核存在）：`D:/autostack/auto-edit/specs/auto-edit/pac.at`；`D:/autostack/auto-edit/specs/auto-edit/src/front/editor_store.at`；`D:/autostack/auto-edit/tools/compare`。
I实现：迁独立AutoUI编辑器多文件store/actions/编辑器桥/工具入口；与OS064中的jade-edit分别记分，不按同类名字去重。
V验收：多tab输入/菜单/快捷键、dirty关闭/保存/撤销重做与Console实际运行；save路径读正文，原大文档性能门保留。
R独立复核：绑定本批revision/source/工具/SDK/consumer身份核正反例，未执行/缺环境不PASS。

### 984/CLOSURE：全生态与OS正式收据闭合

AGE交接切片：OS064正式收据齐后，B-CLOSURE-V先按959/实际可达OS分母核桌面.at/普通Node根、28 App快照及新增OS consumer/原模式数据，绑定repo/SHA/SDK/ABI/平台与原oracle，独立复核该切片并按owner流程落主后交ag-examples/PLAN-031。该切片不关闭B-CLOSURE-V整项/AC，不等SHELL/AI/CODER/CODERS/EDIT等非桌面产品全部结果；全生态CLOSURE仍核原并集。AG031不复制App迁移，也不反向成为本包前置；切片实施仍遵M2A-08。
改面（核存在）：`D:/autostack/auto-os/apps.manifest`；`D:/autostack/auto-os/docs/plans/064-ace-desktop-and-app-migration-batches.md`；`docs/specs/ace-migration/replacement-scope-and-evidence.md`。
I实现：对959每个可达产品/API/副本逐行核OS064和各批正式来源，包含书稿/插件/后台及当前漏登consumer；新增项须先追加具名批次或当地计划，不能T-01空承诺。
V验收：OS064当前正式HOST/桌面`.at`及Node根AV+A2R、28 App全部原AC与MIX-05/06、非manifest各入口齐；删桌面源/候选/模式结果或任一App行、错来源/旧dispatch控制红。未知/不可读阻984与985，不写NA；OS正文只在OS064，本包不重复实现。
R独立复核：绑定本批revision/source/工具/SDK/consumer身份核正反例，未执行/缺环境不PASS。

#### B-CLOSURE 对账刷新（2026-12-05，OS-064 归档后；仅对账，未闭合）

- **前置核实**：`auto-os/PLAN-064` `status: archived`、r32、`103/103`；归档 `b6f303a`、`V-SHELL-AGE` 落地 `f258fc7` 均为 `auto-os main@110e834` 的祖先。正式报告 `auto-os/docs/reports/plan-064-ace-migration-closeout.md`；`SD-01` `docs/specs/shell/ace-desktop-and-app-compatibility.md`（SHA256 前 16 `89664d20f05e3dcb`）；`apps.manifest`（`9c4e0f8eb7805bc6`）`active=29`（`ace=28` + `native=1` `auto-scape`），`auto-kanban` 退役，合计仍是 A01–A30 的 30 个身份。1068 同日归档（r21），与本包无新增待接收面。
- **OS-064 正式收据的实际覆盖面**（按其归档正文与 `SD-01`，不外推）：普通 AGE Node 根在 AV 与 A2R 两车道通过；5 个 `shell/*.at` 只在 AV 车道通过；29 个活跃 App 按各自声明模式通过独立 `ace_acceptance` 与独立复审；`B-HOST`/`B-PROOF`/`V-MIX` 经 `test_host_proof_mix.py` 4/4；`auto-scape` 保持 `launch: "native"`（ACE crate 接入的 Rust 二进制，`ace_acceptance.py` 2/2）。
- **984 侧独立复放**（`auto-os main@110e834`，工作区含他会话 31 项未提交改动；候选＝`plan-artifacts/plan-064/auto-os/build/debug/` 的 4 文件保留包，`ace-candidate.json` 由测试自校验）：`check-app-submodules.ps1` `healthy`（`manifest_repo_entries=28 missing_pac_at=0`）；`test_v_shell_age.py --strict-shell` **8/8**；`test_v_neg_and_ba01.py` **5/5**（含 `vm` 引擎拒绝与 `B-A01` 退役核销）；`test_host_proof_mix.py -v` **4/4 OK**（70.1s）。日志 `plan-artifacts/plan-984/b-closure/v-984-2059-a.log` 及同名 JSON。
- **新增逐车道桌面探针**（`probe_desktop_lanes.py` → `desktop-lane-probe.json`，同 `test_v_shell_age.py` 的隔离方式，每例 4s 存活判据）：

| 车道 | `shell` | `desktop` | `switcher` | `notification_center` | `dashboard` |
|---|---|---|---|---|---|
| AV（`AUTO_UI_ENGINE=ace`） | 存活 | 存活 | 存活 | 存活 | 存活 |
| A2R（`a2r`） | 存活 | `a2x.unsupported-stmt`（`sf___age_ev_on_MenuRemove` 的 `Eval`） | 暂存写入 `app::app.a2rmod.rs` os error 123 | `a2r.module.mismatch`（他源构建） | `a2r.module.mismatch`（他源构建） |
| AC（`ac`） | 未执行 | 未执行 | 未执行 | 未执行 | 未执行 |

  AC 车道 5 例均 exit 1 于 `ACE_TEXT_RUNTIME_LIB is not set`：缺同源 `ac_text_runtime.lib`，本机只有 `plan-031` 的旧版，身份不符未用，记未执行而非失败。A2R 的三类失败登记 `D-984-08`，AC 缺证登记 `D-984-09`。
- **对账脚本变更**（`audit_closure.py`）：OS 收据从 12 条补到 35 条（A01–A30 逐批 + HOST/PROOF+MIX/ASSEMBLY，逐条祖先核验）；桌面根拆成 Node 根与 `shell/*.at` 的 AV/A2R/AC 四格，逐格状态必须与其探针明细行一致（把汇总改成"已闭"而明细有失败＝结构性错误）；新增"已交付产品内的旧引擎可达"表（`auto-musk` 的 `MUSK_BACKEND=vm` opt-in 车道、`auto-term` 的 `a2r-std`/`auto-lang` 路径钉，均交 987，记 `D-984-10`）；UK-03/04/07 依 OS-064 收据判闭，UK-06/11/12 与 `ash-gui`（`D-984-03`）改记为有具名 owner 的交接，与阻塞项分列。负控由 5 条增到 7 条（新增：篡改 A2R 汇总、删除旧引擎行的 owner）。实测 `STRUCTURAL_INTEGRITY: PASS`、`NEGATIVE_CONTROLS: 7/7 PASS`、`CLOSURE_GATE: BLOCKED (2 open blockers)`。
- **判闭口径说明（需复审核对）**：UK-07 的关闭依据是"生成物 producer 身份＝a2r 产物"已查明，不是旧车道已退役；UK-11 所指的 `launch-vm.cmd`/`regen.sh` 已不在任何仓的跟踪文件中，安装图整体交 986 复核，未判闭。

#### B-CLOSURE 实仓对账：30 App（A01–A30）与 959 全生态分母核正（2026-12-03，仅对账不闭合）

- **OS 覆盖分母核正（30 App）**：对照 `D:/autostack/auto-os/apps.manifest`（`auto-os main@90e950f`，`PLAN-064` r10 `8cef867`、`10/103`），959 冻结的 28 App（A01–A28）+ `A29 / auto-scape` + `A30 / auto-get` 共 **30 个活跃 App** 与 `apps.manifest` 逐 ID 一致，30 项 `repo` 路径全部存在。
- **OS-064 当前正式收据快照**：
  - **HOST**：第二批宿主能力已落主（`auto-ui bead68c4` / `auto-os 452022f`）；桌面 `.at` 与 Node 根 AV+A2R 整框收据仍未闭（`open`）。
  - **已交付 `launch: "ace"`（3/30）**：`A11 / 011-calculator`（`apps/auto-calc`）、`A07 / 038-minesweeper`（`6a5fd4f`）、`A20 / 030-video-player`（`0d2f33b`）；另 `AutoUI PLAN-146`（`auto-ui@5306915b`）已交付 A04/A22/A23/A26/A27 共用桌面包入口修复，待 OS-064 回填产品收据。
  - **其余 27/30 分布**：`apps.manifest` 当前 `launch` 分布为 `ace`=3、`native`=7、`vm`=6、`<unset>`=14。
  - **AGE 交接切片**：须待 OS-064 正式桌面 `.at`/Node 根三端与 30 App 正式收据齐备后再独立复核交付 `ag-examples/PLAN-031`。
- **959 非桌面生态分母逐批对账（5/6 已落主，1 批待上游 `1188 T-06`）**：
  - `984/EMBED`：**已交付**（`auto-lang@f77d87722` 祖先核实 PASS）。
  - `F-13 auto-shell`（`984/SHELL`）：**已阶段交付**（`auto-shell@c302f3c` 祖先核实 PASS，82/82 PASS；D-984-01..04 在案；默认切换归 986）。
  - `F-09 auto-ai`（`984/AI`）：**已阶段交付**（`auto-ai@e7a00bd` 祖先核实 PASS，180/180 + 12/12 + 3×3/3 PASS）。
  - `F-05 auto-edit`（`984/EDIT`）：**已阶段交付**（`auto-lang@9a144e2b81` + `auto-ui@253e117e` + `auto-edit@dcf2fad` 祖先核实 PASS；D-984-05..06 在案）。
  - `F-09 auto-code-rs`（`984/CODERS`）：**已阶段交付**（`auto-lang@aef8fb7e5c` + `auto-code-rs@f537fdc` 祖先核实 PASS；17 生产模块 A2R 零 legacy 生成 + `rustc` 冷构建 + `verify_t07.py` 5/5 腿 PASS + 独立复审 PASS；Rust 参考 155/155 PASS）。
  - `F-09 auto-coder`（`984/CODER`）：**已阶段交付**（`auto-coder/master` `32dca46..367db8b`；38 生产模块经 `std.*` 适配后主线 A2R 双入口零 legacy 生成、冷构建、26 项业务验收、V-06 与两轮独立复审 PASS；产品既有缺口与适配遗留差异见 `D-984-07`）。
- **具名漏登/未闭可达消费者子批次**：
  - **`B-CLOSURE-BOOK`（`F-10 book`，`D:/autostack/book master@fe30cc9`，已按选项 A 阶段交付）**：已彻底解耦 `Cargo.toml`/`Cargo.lock` 对旧 `auto-lang` 的直接依赖，按 `SD-02` 冻结全部 581 个 `main.at` 与既有 `.expected.*` 文本金样（零改动），按 Design 55 §5.1 将 189 项 `a2ts` 划为 `out_of_scope_m2` 且 `harness::run_a2ts` fail-closed（`ace.book/out-of-scope`）；`tests/harness.rs` 全量迁至 `auto-lang-core` + `auto-lang-ace-host` 公开接口；`ace-disposition.json` 覆盖 581 `main.at` / 1,028 组校验对（`active=78` 含 `rust` 38 + `tapl` 40、`legacy_pre_ace=761`、`out_of_scope_m2=189`、ch18 孤立 `.expected.rs` 6 处），`build.rs` 未列名项默认激活；`cargo test --offline` 全通（`ace_oracle` **6/6 PASS** + 1 ignored、`listings` **78/78 PASS** + 950 ignored），独立只读复审 `b2dd1d94-ba64-419f-897a-096cbccffbbb` **PASS**。
  - **`B-CLOSURE-ASHGUI`（`F-13 ash-gui/ash-server`，`D:/autostack/auto-shell/ash-gui/ash-server`，已阶段交付）**：`auto-shell main@bcbada0` + `auto-lang master@ff89f833ab` 已落地显式引擎选择（`AUTO_SHELL_SCRIPT_ENGINE` 未知 exit 2、`/api/run_command` `script_engine` 未知 HTTP 400 不派发、单请求覆写完即恢复）、`BootSnapshot`+全部 `CommandResult` 可观测 `script_engine` 字段、`OutputHook` AV 控制台路由、`execute_script_content_checked` 失败传播，并移除 `Cargo.toml` 退役旧 features（保留 `auto_lang::vm::backend_abi` cdylib 入口待 `987` 退役；默认引擎仍为 `AutoVm` 至 `986`）。`ash-server` **22/22 PASS**、`auto-lang-ace-host p1157_state_carry_bridge` **16/16 PASS**、`ace-core adapter` **15/15 PASS**、`auto-shell` `av_tool_thread_*` + `script_session` 19/19 PASS；独立只读复审 `719d4186-8186-4393-a06e-38efdee92ede` **PASS**。`D-984-03` 已更新为仅余 `PLAN-986` 安装产物 GUI smoke 腿。
  - **`UK-01..UK-13` 实时处置**：`UK-01/02/05/08/09/13` 已随对应归档/交付关闭（6/13）；`UK-03/04/07` 归 `OS-064`、`UK-06` 归 `981→987`、`UK-11/12` 归 `OS-064/986`、`UK-10`（`F-06 auto-gen`，`master@f5c0cdc`）待用户复活/归档裁定（7/13 仍 open）。
- **可执行对账脚本与 5 负控**：`D:/autostack/plan-artifacts/plan-984/b-closure/audit_closure.py --check --controls` 实测 `STRUCTURAL_INTEGRITY: PASS`、`NEGATIVE_CONTROLS: 5/5 PASS`（缺 App / 缺桌面根 / 篡改 SHA / 注入 `legacy_dispatches=1` / 漏记非 manifest 消费者）、`CLOSURE_GATE: BLOCKED（11 open blockers；F-10/book 已关闭）`。

#### T-01 A期冻结记录（2026-11-17，goal 授权链开工）

授权：用户以 `/goal 完成计划984/A` 授权本链（auto-plan-goal 范式）——A切片= T-01 +
B-EMBED-I/V/R + A交接 phase fold；B期任务（SHELL/AI/CODER/CODERS/EDIT/CLOSURE/
T-05..07）不动，仍等 M2A-08。不授权改目标/验收阈值/兼容承诺/仓与动作范围/预算。

A最小前置核实：959/969/970/973/978 已归档；971-A 切片已 phase fold 落主（lang
`2f1eed27f`，spec `docs/specs/ace-migration/m2-tools.md` sha16 `c69d0afd1aa1fdf3`
在 master）→ §5 A批（984/EMBED）前置满足；M2A-08 未闭（985 A批在途）→ 按§5阶段表
**只启动 M2-A 批**。唯一实施树 `D:/autostack/.wt/lang-984/auto-lang`（分支
`plan-984-dev`，基面 master@`e85096628`）；材料 scope
`D:/autostack/plan-artifacts/plan-984/`（owner=本链，登记于本记录）。

A切片嵌入合同冻结（B-EMBED 实现/V 遵此，不另立）：

- **仓外独立consumer**：crate `p984-embed-consumer`（scope `embed-consumer/`），
  path deps 仅 `auto-lang-core`+`auto-lang-ace-host` 两公开 crate（指向本树），
  scope 内 `cargo build`（dev）冷构建，target 不入任何仓。腿=boot/run-project/
  sessions/deny/closed。
- **公开接口消费集**：969 facade（`run_ace`/`AceRequest`/引擎选择/args-input拒）、
  967 F0 provider 生命周期（`build_f0_text_provider`/`revoke_provider`/
  `readmit_provider`/`teardown_provider`）、970 会话（`ace_session_create/op/Close`）、
  971-A 工程面（`install_ace_project_executor(project_host())`/`run_ace_project`）、
  978 SDK 入口（`ac-build build|sdk|run|verify|restore`，本树 dev 构建）。
- **原多模块脚本**：原 `stdlib/ace/std/math.at`+`text.at`（文件原样，冻结 SHA256 前16
  math=`0fe2cfc94f75785d`、text=`9b86f97c9c639abb`）为 `std` 包模块 + 最小 entry
  （app::main，跨包 use）；独立 oracle：square(7)×100+byte_len("Auto")=**4904**。
  产品级多模块工程（coder 等 str/env/fs 域）归 B 批，不冒 A 切片。
- **错误合同（逐码）**：错SDK=`m2build.recipe.missing/integrity/extra-file`；权限=
  `m2build.selection.authorization`（错 grant）、`ace.grant/no-provider`、
  `ace.capability/unsupported`（foreign 车道未冻结 cap）、`ace.provider/revoked`；
  坏更新=`m2build.selection.pin`（工件更新+声明哈希更新而 pin 未重钉，不自动升级）；
  关闭资源=teardown 后 `ace.provider/unknown` HostFailure、会话 Close 后具名拒；兼容门=
  `ace.args|input/unsupported`；每次拒后合法近邻复跑。
- **SDK腿**：`run-sdk-legs.sh`（scope）驱动 9 腿；SDK 工程=单公共源（978 冻结单源模型，
  多源具名拒归 978 owner 域不扩）；隔离异根重定位运行，oracle=49（原 math 合同）。
- **命令冻结**：仓内 `cargo t integration ace-av ace-host`（本树，nextest）；仓外
  `cargo build` + 各腿二进制（scope）+ `bash run-sdk-legs.sh`；平台 Windows x64。
- **资源**：scope target/、sdk-legs/{root,out,负控目录} 为可删缓存；每例 ≤10s
  （2026-11-14 测试裁定）；仓内新增 4 例永久用例在 `ace-host` 组
  （`p984_embed.rs`，nextest 每例独立进程——同进程单例冲突由组约定隔离）。
- **规范落点**：`docs/specs/ace-migration/m2-os-apps.md`（SD-01 A切片段，树内准备，
  fold 时落主）。

B期登记（只登记不实施）：SHELL/AI/CODER/CODERS/EDIT/CLOSURE 各批输入/oracle/命令见
§5/§6 原文；开工门=M2A-08 正式收据；OS 产品正文在 OS064。

#### B期开工与 SHELL 诊断记录（2026-12-02，用户指令"982已归档，继续完成984"）

**开工门核实**：M2A-08 成立（985 A批 phase fold 落主 `95c7fbad8`，985 自身登记
`982-984-B` 解锁）；982/972/974/975/980/981/983/977 全部归档。语言树 resync 至
master@`90a1e6b75`（零本计划代码改动）。**A 收据漂移复核**：fold 后 A 接口大改
（`session_bridge`→`shell_bridge`、`ace_entry` +956、m2-build 新增 `rust_project.rs`），
resync 后 `p984_embed` 4/4 仍绿（0.11–0.87s）——A 切片 fixture 无感，A 收据有效。
ace-facade 组 133/134：红例 `p969_t02_console_lane_grants_and_capture` 在**主检出
（纯 master）复放同红**＝969 控制台车道既有基线红，非本计划触面。

**实施树**：auto-shell 权威树 `D:/autostack/.wt/lang-984/auto-shell`
（分支 `plan-984-dev`，基面 main@`d84635e`；该仓无 AGENTS.md，沿 auto-lang 规约）；
依赖兄弟 `auto-ai@2f60fb8` detached（仅解析 workspace）。auto-shell 以相对路径
`../../../auto-lang`、`../../../auto-ai` 解析——组目录下即指向组内语言树，无链接。
auto-shell 主检出带他会话 WIP（`editor_overlay/mod.rs`、`README.md`），不触碰。

**084 交接证据在当前 master 重验**（V-B-SHELL 消费点）：`ace_script` 22/22 PASS
（13.9s）；`ace_repl` 首放 4/5——红例 v03 为**脆弱断言**（真实控制台按列宽折行，
auto-lang 侧诊断加长"in the session's declarations or saves around it"后折点落在
`` (`u8`): `` 之前，子串匹配确定性失败，隔离复放同红＝主线既有红）；修为匹配前
还原折行（判据内容不变）后 5/5 PASS（19.7s；v04 取消回收子进程本就通过）。
`ash/Cargo.lock` 落后于语言主线（缺 `ace-session-host`/`auto-ace-session` 等），
随构建刷新。auto-shell 提交 `bdea49d`。

**36 个原示例脚本的 `av` 矩阵**（scope `av-matrix-probe.py`/`av-matrix.json`；两引擎
各在隔离空目录运行，比对 exit/stdout/落盘文件）：**输出一致 1/36**，不一致 35/36
（唯一一致者 `plugins/deploy-pack/smart/deploy/deploy.ash` 为插件片段）。即 084
§8.4 的 **ACE-DIALECT-1**（"仓内示例脚本因此都跑不了；完整旧脚本兼容另行验收"）
＝本批 V-B-SHELL"原脚本闭包/try/catch"的真实剩余工作，owner=auto-lang ACE 前端。

最小复现核出的缺口（language profile，均为规范已定语言项或其推导边）：

| # | 缺口 | 最小复现 | 现状 | 分母/规范身份 |
|---|---|---|---|---|
| G1 | 无类型函数里的裸 `return` | `fn f() { return }` | `source.unsupported`：要求返回类型标注（矩阵 21 例首因） | L-47 返回推导（963 T-08） |
| G2 | `while` | `while i < 3 {}` | `source.unsupported`：不在本 profile（`for <条件>` 可用） | L-26 规范已定 |
| G3 | 顶层调用脚本自带的 `main()` | `fn main(){…}\nmain()` | `source.duplicate`（不调用则正常）；顶层语句后再声明函数另有一条 `source.list-value-context` 失败路径，与 084 规范"函数声明可出现在顶层语句之后"不符 | 待定位 |
| G4 | 返回/参数推不出 | 混合返回（`Int vs Void`）、无调用点约束的参数（Dyn 实参） | `source.inference` | 动态方言 vs 静态推导 |
| G5 | Dyn 流入静态面 | `for d in system(…).lines()`、`for d in > ls …` | `source.iterate-scrutinee`（found `Dyn`/`list`） | 宿主回调返回车道 |

**已确证的规范差异（非缺陷，须具名裁定后登记）**：`try/catch` 不接语言陷阱
（除零）＝ACE 规范 `m2-control-effects`（语言 catch 只绑本帧词法错误，**不得**吞
`Trap`/Resource/Cancelled/宿主拒绝）；旧引擎接得住＝已知旧差异。`--read-only` 下
被拒命令：`av` exit 1 且后续不执行，默认引擎 exit 0 继续（084 §8.9 已记）。
**漏登消费者**：`auto-shell/ash-gui/ash-server`（经 `auto_lang::vm::backend_abi`
被 `auto run` merged 模式装载的 cdylib，执行链在宿主 UI 侧）在 980/OS064/
`apps.manifest` 中**零登记**——B-CLOSURE-I 须追加具名批次，B-SHELL 只做映射。

**G1/G2 修复（2026-12-02，语言树 `.wt/lang-984/auto-lang`，检查点提交 `0660ba2037`
@plan-984-dev；固定组门待跑，未合入）**

- **G1 无值 `return`**：真因在语法层——共享语法 `auto-source.at` 的 `return-stmt`
  要求 `return` 后必有表达式，裸 `return` 先产生解析错误节点，错误诊断游走器从
  `fn` 关键字重新起步、撞上"无返回标注"分支，报出误导性的"函数需要返回类型标注"。
  修法（沿既有先例、不改既有 profile）：①语法新增 `return-bare-stmt { return }`，
  仅 `[auto, auto-packages]` 开放，`stmt` 分派的门控备选置于通用规则之后承接其
  不匹配之形；**规则定义放在规则区段末尾**（见下"语法身份"）；②两套投影器
  （`cst/project.rs`、`syntax-core/projection_engine.rs`）把裸 `return` 投影为空元组
  值位的 `Stmt::Return`（聚合面生成器的空返回同形标记），规则种类以 `rk_opt` 登记；
  ③`infer.rs`：空元组返回贡献 `Void` 且不计入"有返回值"；④`resolve.rs` 的
  aggregates 分支（Auto 面实际走的分支）：裸 `return` 经 `emit_return_to_out(None)`
  返回 Unit。语义：返回全为裸 `return` 的函数＝无结果函数；裸与带值混用保持既有
  具名拒绝 `source.inference`（冲突）；声明了结果类型的函数里裸 `return`＝具名
  `source.type-mismatch`；脚本顶层裸 `return` 仍 `source.entry-top-return`。
  永久用例 `crates/auto-lang-ace-host/tests/p984_shell_dialect.rs`（经公开车道
  `run_shell_script`）。
- **G2 `while`**（L-26 规范已定）：语法门 `while-stmt` 与语句分派补 `auto,
  auto-packages`（条件位同 for-cond 的 `condition-expr`）；`cst/project.rs` 两处
  拒绝门各加"非 Auto 面"条件，其余 scalar-or-wider 面的具名拒绝原样保留。
  `for <条件>` 本就降为同一 `Stmt::While`，降级器复用。对照用例在
  `core/tests/cases/scalar_source.rs`（scalar 面仍拒 `while`、`for <条件>` 不变）。
- **语法身份（逐 profile 实测，scope `p984-grammar-ids{,-base}.txt`）**：新规则定义
  若插在既有规则之间，会挪动全部规则的位置，14 个冻结 profile 的语法 ID 全部漂移
  （违反"门控新增不改动邻居"的约定）；定义移到规则区段末尾后，**除 Auto 外全部与
  master 逐字节一致**。附带发现：`p981_grammar_ids_match_the_recorded_frozen_values`
  与 `p981_age_package_grammar_id_is_frozen` 在 master 上本就红（Closures/
  Aggregates/Scheduler/AgeComponent 及 AgePackage 的记录值未随近期改动重基线）。
- **auto-shell 侧同步**：`docs/specs/script-runtime.md` §7 方言表（`while` 与无值
  `return` 移入可用）与 084 两条以 `while` 为"profile 外构造"范例的用例已改写
  （`.wt/lang-984/auto-shell` 工作区，未提交；实测结果见§9）。
- **矩阵（G1 后实测，`av-matrix-g1.json`）**：输出一致仍 1/36，但失败分布前移——
  原 21 例"返回标注"中 10 例越过该墙撞到 `main()` 重复声明（3→11 例）；余下 14 例
  报错行指向含 `while` 的 `main` 体（同属误标的解析错误，G2 预期清除其中大部分；
  G2 后矩阵待 `ash` 重建后重跑）。

**1182 交付后在 master 复跑（2026-12-02；语言 `a62de8bba7`，auto-shell `9b9a141`）**

PLAN-1182（已归档）把 B-SHELL 的全部语言侧阻塞一次落地，本包据此复跑矩阵：

| 项 | 前 | 后 |
|---|---|---|
| 36 例输出+退出码一致 | 1/36 | **12/36** |
| `.to_uint()` 具名拒绝 | 9 例阻塞 | **9 例全部有 `<name>.migrated.ash` 迁移版**，其中 8 个与原引擎完全一致 |
| G1 裸 `return` | `source.unsupported`（21 例首因） | 已消除 |
| G2 `while` | `source.unsupported` | 已消除 |
| G3 `fn main()` + 顶层 `main()` | `source.duplicate` | 已消除（入口按角色选取） |
| G4 混合返回 / Dyn 实参无类型参数 | `source.inference` | 大部分消除；仍余 3 例（见下） |
| G5 Dyn 流入迭代 | `source.iterate-scrutinee` | 已消除（Dyn 列表按标签检查迭代） |

新达成一致的 11 例：batch-rename、batch-replace、buildtest、csv2json、deploy-ai、
deploy、disk-clean、du-top、jq-like、user-activity、validate。

**剩余 24 例逐条分类**（与 1182 §9 的具名差异表同源，此处只记 984 侧处置）：

| 类别 | 例数 | 984 侧处置 |
|---|---|---|
| `legacy-to-uint` | 9 | **已由 1182 的迁移版覆盖**（8 例与默认引擎逐例对账全绿）；本批不再作为缺陷计 |
| `source.inference`（无注解形参 / 从未被调用的函数） | 3 | 脚本自身问题（如 `biglog` 的 `classify` 从未被调用）；**非语言缺陷**，须在逐例清单具名 |
| `move-required` | 2 | 既有所有权规则（临时值 push 须先绑局部再 `.move`）；**规范已定**，须改写脚本 |
| `?int` 当 int 用 | 2 | 裁定 3 要求显式两臂；**规范已定**，须改写脚本 |
| Dyn 成员读 | 2 | **`.len()` 已放开**（`6bf74fae`，动态值经受检跨越取成 `List<Dyn>` 后回答长度）；**字段读仍具名拒绝**（无行 schema 时字段名无意义）。`query-block` 两引擎已算出同一总数，只剩语句位 `> {}` 的前导空行差异 |
| 空表无 push | 1 | 具名拒绝的正确行为；脚本须给元素类型 |
| view-escape | 1 | D-962 规范（整个 owned 元素当值用）；须投影字段或 `remove` |
| 行为差异 | 3 | 已各附独立预期（管道失败后是否继续、`print` 与宿主管道输出的交错顺序） |

**结论**：B-SHELL 的语言侧剩余只有一条真正的实现项（Dyn 行元素的成员读），其余都是
"脚本要按规范改写"或"已具名并各附独立预期"的类别。逐例清单与独立预期见归档的
`docs/plans/archive/1182-ace-shell-script-dynamic-and-entry.md` §9。

**B-SHELL-I 核验（2026-12-02，实施树已同步 master `6ad967d494`）**

核实际执行链，逐项如下：

| 项 | 事实 |
|---|---|
| 脚本入口 | `ash` 的 `execute_script_content_as` 按 `self.script_engine` 分派：`AutoVm` → `execute_script_content_autovm`（旧），`Av` → `run_av_submission`（ACE） |
| **默认引擎** | `ScriptEngine::default()` = **`AutoVm`**（`ash/auto-shell/src/script_engine.rs` 的 `#[default]`） |
| `ash-gui/ash-server` 可达链 | cdylib 经 `auto_lang::vm::backend_abi` **注册回调**，但脚本执行走 `crate::worker` → `shell.execute_script_content` → 同上按 `script_engine` 分派。**它不直接跑 AutoVM 执行脚本**，但默认经旧引擎 |
| 结构化管道/CLI/沙箱策略 | 方言能力 `shell.script-dialect/1` 与入口按角色选取均在 ACE 侧就位（PLAN-1182 已合入） |

**默认引擎切换的门槛问题（须用户裁定）**：把 `ScriptEngine::default()` 从 `AutoVm` 改成
`Av`，会让 36 例中 **24 例退化**（当前 av 与 autovm 输出一致的是 12 例）。24 例的构成
（与 1182 §9 同源）：

- 9 例是 `.to_uint()` 退役——**已有迁移版**（8 例与默认引擎完全一致），但原脚本仍用旧拼写；
- 2 例 `move-required`、2 例 `?int` 当 int、1 例空表无 push、1 例 view-escape——**规范已定**，脚本须改写；
- 3 例无注解形参（含从未被调用的函数）——脚本自身问题；
- 1 例 Dyn 字段读（`.len()` 已放开，字段名仍具名拒绝）；
- 3 例行为差异（已各附独立预期）。

也就是说：**切换默认不是语言能力不足，而是仓内 24 份示例脚本尚未按新规范改写**。这是一个
取舍（先切默认再改脚本，还是先改完再切），不是可以自行决定的技术细节。

**其余 B-SHELL 语言侧已清零**：G1/G2/G3/G4/G5 全部由 PLAN-1182 合入并复验；矩阵 1/36 → 12/36，
新增的 Dyn `.len()` 支持见 `6bf74fae`。

**B-SHELL 脚本改写完成，默认切换就绪（2026-12-02；auto-shell `c1fea9a`）**

36 例逐例按 PLAN-1182 的方言规范改写。原脚本移入 `examples/legacy/` 作对照。

| 阶段 | 一致例数 |
|---|---|
| 1182 交付时 | 12/36 |
| 转正已验证的迁移版 | 20/36 |
| `move-required` / `?int` / view-escape / 空表 / 硬关键字逐例改写 | 22/36 |
| 提示词可调用函数加形参注解、`parse_int` 助手、`is_empty` 等 | 29/36 |

**剩余 7 例逐条**：

| 例 | 差异 | 性质 |
|---|---|---|
| cleanup / filestats / fmt-check / git-batch / query-block | `print` 的空行与子进程输出的**相对位置**不同 | 执行模型固有差异：`av` 把整脚本收成一个程序一次跑，AutoVM 逐块执行。**内容与退出码完全一致**（去掉空行归一化后逐字相同） |
| finish-worktree | `av` 退出 0，默认引擎退出 1 | 084 合同要求的行为：命令已启动并返回非零则继续、状态可读 |
| svc-status | 三行探活结果的**顺序**不同 | 外部进程（curl）并发完成时序，非语言语义 |

**语言侧剩余为零**：所有具名诊断清零。

**默认引擎切换**：`ScriptEngine::default()` 仍是 `AutoVm`。切换是外向的产品行为改变
（影响所有用户的现有脚本，27 处引用 + 历史路径语义），且上面 6 例的空行差异会让
"输出逐字节相同"不成立。**这一项未做，等用户明确授权**；技术前置已齐。

**用户裁定（2026-12-02）**：
- **1182**：功能交付接收，保留归档；AC-07 记**部分达成**，`Pack → Take` 优化、循环标签检查、分配次数测量留在 D-1182-01/02 独立推进（未设速度比门）。
- **默认引擎**：维持 `ScriptEngine::default()` = `AutoVm`；984 继续验收**显式 AV 候选**；正式默认切换归 **PLAN-986**（在实际安装产物上验证默认选路、升级与回滚后切）。
- **984 的 7 个差异要先变成可验收的合同**。更正上文口径：逐项表是 **5 个空行差异**（cleanup、filestats、fmt-check、git-batch、query-block）**+ 1 个退出行为差异**（finish-worktree）**+ 1 个输出顺序差异**（svc-status），不是"6 + 1"。
- 缺陷：`assert_stops_on` 只断言"两边有差异"，忽略传入的差异类别与预期——脚本换成另一种错误也会通过。按下列三条补强：
  1. 5 个空行差异可接受：逐例断言退出码、非空行内容与顺序、stderr、适用的落盘结果，只容许登记的空行位置变化；对照显式指定 `autovm` 与 `av`，将来切默认后测试仍有效。
  2. `svc-status` 可接受完成顺序变化：用可控响应验证每项服务恰好出现一次、状态正确，允许行顺序变化。
  3. `finish-worktree` 先修脚本：保留 084 引擎语义，脚本显式检查 `git add`/`git commit`/`git push` 的结果；分别验证每步失败都返回非零、后续步骤不执行，全成功才打印 `done.`；用隔离仓或命令替身取证。
- 执行顺序：984 补强测试 → 同版候选复验 `ash`/`ash-gui`/Rust 嵌入入口 → B-SHELL 独立复审 → 启动 AI/CODER/CODERS/EDIT。986 负责默认切换的发行证据。

**待用户裁定（阻塞 B-SHELL 后续，见§10）**：G3 `fn main(){…}`+顶层 `main()` 惯用法
与 PLAN-862 入口矩阵的具名拒绝 `source.entry-ambiguous` 冲突；G4/G5 动态方言
（裸/带值混合返回、Dyn 实参的无类型参数、Dyn 迭代）是静态类型 profile 的语义边界。

各批I的有界决定门：用该批最小真实正例、同类型非法近邻、一次失败后恢复跑最长producer→consumer链；仅对未决策略比较适用实现再冻结接口，不拿日历/语法深度缩范围。资源由session持候选、generation持已发布产物、在途pin持旧代，last-owner释放；错误/取消/late不得覆盖CURRENT。继承原预算/平台条件，新增资源单位/上限/超限分类在本批I冻结并有边界反例，改变承诺先修合同。

### 具体输入、类型/代码设计与旧用例映射（2026-11-12，r8当前）

**具体输入与期望。** 原件[auto-os/shell/desktop.at](../../../../auto-os/shell/desktop.at)（下列节选L28–L75；完整源/模块/资源闭包仍是验收输入，不把截断程序当可运行fixture）：

```auto
widget DesktopSurface {
    msg {
        Init,
        ActivateApp(str),
        IconMenu(str),
        // PLAN-012 W5：拖拽态机（press-press 两段式——onclick 即 iced
        // press；按下拾起 → 按到目标卡落下交换；按回原卡 = 取消）。
        IconPress(str),
        BlankPress, BlankDrop,
        MenuOpen,
        MenuRemove,
        MenuWallpaper,
        // PLAN-526 T10：空白处右键（mouse-area oncontextmenu——布局件
        // 右键臂缺位的替代挂点；菜单态本地门控，IconMenu 同型）。
        BlankMenu,
        // PLAN-019 v1.7：壁纸 picker（栅格点选即应用 / 预览二级态 /
        // 浏览换目录 / 关闭——语义全宿主收口，本面零分支）。
        PickerApply(str),
        // PLAN-035 T-11：桌面右键菜单「桌面小组件」开关（dashboard_toggle
        // v1.8 词面；可见性判据 = 宿主投影 __wm_dashboard）。
        ToggleDashboardBlank,
        PickerPreview(str),
        PickerBack,
        PickerNav(str),
        PickerBrowse,
        PickerDismiss,
        // PLAN-014 W-05'：空白菜单「恢复默认图标」（清 hidden 单源 +
        // refresh_desktop_icons 即时重注入）。
        ResetIconsBlank,
        // PLAN-014 W-02：总线写单点（同 shell.at SendCmd——追加语义，
        // 同排空周期多命令不互相覆盖）。
        SendCmd(str)
    }

    model {
        var __desktop_cmd str = ""
        var __desktop_bg str = ""
        var __desktop_icons = []
        var __desktop_hidden str = ""
        // PLAN-012 W5：格子化图标表（宿主注入——拖拽换位渲染面 + 平行
        // 字符串列表供 handler 下标读，B12 规避）。
        var __desktop_cells = []
        var __desktop_cell_ids = []
        var __desktop_cell_cs = []
        var __desktop_cell_rs = []
        var menu_id str = ""
        // PLAN-012 W5：拖拽态（按下拾起的图标 id；"" = 无拖拽）。
        var drag_id str = ""
```

本包所需独立结果：原桌面图标/窗口/通知/配置协议逐操作保持；Notes真实编辑保存重开、Clock倒计时/关闭和两host格有独立数据/事件预期，不用空桌面或进程存在充全生态。 本轮未运行；这些断言是实施目标，不是已观察PASS。

**类型/代码设计。** 原生态入口/现数据→OS064或真实产品owner执行→ACE候选/AV/A2R/SDK→原业务与独立oracle→覆盖/正式来源收据。沿已有owner扩展，不因下面的名字另建平行模型/执行器。字段草图为拟设计，不是现存API或可编译声明；等价复用当前类型允许在原有界决定任务冻结，不能改变字段所表达的不变量：

```rust
// Proposed semantic fields; not existing/compiled API.
struct ConsumerCoverage { entry: EntryIdentity, source: SourceId, engine_path: ProducerPath, modes: ModeSet, oracle: OracleRef, owner_plan: PlanRef }
```

| 实际代码owner | 本包具体职责与改面 |
|---|---|
| [auto-os/host/desktop/src](../../../../auto-os/host/desktop/src) | OS064独占真实桌面实施，本包不复制 |
| [auto-ui/crates/auto-ui-runtime/src](../../../../auto-ui/crates/auto-ui-runtime/src) | 公共宿主/嵌入接口 |
| [docs/specs/ace-migration/m2-denominator.md](../../specs/ace-migration/m2-denominator.md) | 959冻结分母/新增delta，不以manifest快照封顶 |

**状态、错误与资源。** 缺未登记consumer、旧engine可达、错pin/host/source或数据损坏须阻相应行；未知项不能因不在28快照而NA。 EMBED-A真实host proof，SHELL/AI/CODER/CODERS/EDIT/CLOSURE各原义务保；OS切片不等非桌面生态全包，源变只失效相关收据。 沿原数值宽度/长度字符串/平台适用性/受管预算，不从Rust/C默认行为猜Auto语义，不以timeout/缺工具冒语言反例。

**旧输入到新检查的映射。**

| 原源码/测试/研究来源 | 保留的公开义务与新ACE验证 | 原期望/证据形态与读取身份 | 新ACE检查映射与原owner任务 |
|---|---|---|---|
| [auto-os/shell/desktop.at](../../../../auto-os/shell/desktop.at) | 桌面真实协议源 | 无邻接expected；沿原loader/合同核，不补假绿；SHA256前16 `376b156d4f458699` | 拟ace.m2.p984.source01：consume-product-receipt（不重复实施）；负控/资源见V-DETAIL-02/03；原任务 B-EMBED-I/B-EMBED-V/B-CLOSURE-I/B-CLOSURE-V |
| [auto-notes/src/front/app.at](../../../../auto-notes/src/front/app.at) | Notes原业务/持久数据 | 无邻接expected；沿原loader/合同核，不补假绿；SHA256前16 `19f2c7af0e39a66a` | 拟ace.m2.p984.source02：consume-product-receipt（不重复实施）；负控/资源见V-DETAIL-02/03；原任务 B-EMBED-I/B-EMBED-V/B-CLOSURE-I/B-CLOSURE-V |
| [auto-clock/src/front/app.at](../../../../auto-clock/src/front/app.at) | Clock所有时钟模式 | 无邻接expected；沿原loader/合同核，不补假绿；SHA256前16 `84388e5a481552ca` | 拟ace.m2.p984.source03：consume-product-receipt（不重复实施）；负控/资源见V-DETAIL-02/03；原任务 B-EMBED-I/B-EMBED-V/B-CLOSURE-I/B-CLOSURE-V |
| [auto-os/docs/plans/064-ace-desktop-and-app-migration-batches.md](../../../../auto-os/docs/plans/archive/064-ace-desktop-and-app-migration-batches.md) | 复用OS独占合同与各App独立clone，不重复实施 | 旧合同/研究/协议来源；不当实际运行PASS；SHA256前16 `a26910dd641815aa` | 原具名test/check或合同规则→V-DETAIL-01..04对应断言；T-01冻结完整ID，不当独立可运行源；原任务 B-EMBED-I/B-EMBED-V/B-CLOSURE-I/B-CLOSURE-V |

上表拟ID为可追踪规划键，尚未注册/执行；已有同义case/check优先复用并绑定，不重复累计；原支持域外的新语义先具名裁定。直接复用旧源码/公开行为断言与有效独立expected；旧VM opcode/对象布局、旧A2R生成全文金样保留给旧实现，不照搬为新后端唯一语义oracle。错误期望、空expected、仅parse/emit、句柄/内部显示编码分别登记；已知旧bug与规范冲突具名裁定，不能静默改expected或将全旧行为当新规范。表中hash为本轮读取快照（同轮修订的Plan按最终revision再核），不是永久固定接口；表为已核代表/已有研究入口，不是覆盖上限；沿原完整分母逐条映射，不以几份例子关闭本包全部原义务。

本包主要交生态覆盖/接口与收据，不复制OS064/各产品的业务实现；OS来源切片不等非桌面全生态整包。实际产品fixture和独立oracle仍由具名产品owner交付。

**原任务内的决定和交接。** 按959双向追真实入口/调用/运行路径，分OS064和其他产品owner/原输入/oracle；App不能从examples几份计数替原产品全范围。 必须补齐旧case/test/check ID＋source/hash＋原断言/期望种类→新case/后端/独立oracle→原任务/AC/组合owner；已定部分按本节执行，只有具名未决交原有界决定任务，不再把全部设计留空。不存在等价旧用例的目标/安装/可信来源/性能不变量明确标“无旧同形”，复用现机制并补区分性正反控，不伪造旧覆盖。

本节由原`T-01`冻结来源/未决，`B-EMBED-I`、`B-EMBED-V`、`B-CLOSURE-I`、`B-CLOSURE-V`按各自原owner_stage接实现/验证（纯分析包只审计），对应AC-01/AC-02/AC-03/AC-06/AC-PHASE；原review/merge任务分别核结论与正式落地，不能用规划检查提前勾选。范围外能力回原owner，真实新增依赖须改DAG，不补假的整包反向等待。

### 规范增量

| delta_id | add/modify/retire | docs/specs target | before/after rule | rationale | acceptance IDs |
|---|---|---|---|---|---|
| SD-CFG-HANDOFF | modify（拟，原owner） | `docs/specs/ace-migration/m2-os-apps.md` | 原候选接收→实际配置新AV来源/宿主与guest边界、错误恢复/原平台，真实交付后才写已支持 | 982生产一次，本包只核实际消费者/安装退役阶段；A收据保留 | AC-CFG-HANDOFF、原AC与最终review |
| SD-01 | add | docs/specs/ace-migration/m2-os-apps.md | 总口径→通用嵌入/非桌面consumer与OS正式收据指针，不复制OS产品规范 | 各owner唯一知识 | AC-01..06、全部AC-B-* |
| SD-02 | modify | docs/specs/ace-migration/replacement-scope-and-evidence.md | 959分母→每consumer已验证新producer/差额 | 替换闭合 | AC-03/05/06 |
| SD-PHASE | add | `docs/specs/ace-migration/m2-os-apps.md`（沿原owner；仅实际交付后沉淀） | 单一M2口径→已验A/B能力/consumer及来源与旧新义务映射；未交B保持pending | 阶段不减原范围 | AC-PHASE |
| SD-TARGET-SCOPE | modify | `docs/specs/ace-migration/m2-os-apps.md`及`replacement-scope-and-evidence.md`（真实交付后归原owner） | 原全目标并集→按Design55 §5.1的用户范围：Godot后置，生产TS/JS required，范围/证据/发行宣称一致；旧实现与用例保留 | 本轮用户明确裁定，防止旧Godot门残留或误删Vue能力 | AC-01/02/04/05、AC-PHASE；原work/review与范围核对 |
| SD-DETAIL | add | `docs/specs/ace-migration/m2-os-apps.md`（沿原owner，交付后沉淀） | 仅范围→实际已验输入/类型/状态/旧新check映射与限制 | 不以旧emit/规划代能力 | AC-01/AC-02/AC-03/AC-06/AC-PHASE |
| delta_id | add/modify/retire | target | before/after rule | rationale | acceptance IDs |
|---|---|---|---|---|---|
| SD-OS-WAVES | modify | docs/specs/ace-migration/m2-os-apps.md（真实交付） | EMBED A不反等全UI；CLOSURE B单向收三波后的OS正式产品，公共三端与App模式分账 | 用户本轮三波与A最小出口裁定 | AC-B-CLOSURE、AC-PHASE |

## 6. 测试设计

### V-CFG-HANDOFF（本轮新增接收控制，未执行）

沿[配置设计九行Case](../../design/ace-config-document-evaluation.md#6-验证合同与旧用例映射)，在本包所用真实consumer/原测试入口验合法动态值及坏源/错SDK-context/零旧求值/失败保旧/修复下一次read；把route C legacy config冒ACE、只核same_sdk、缺source或仅用静态投影则拒绝。原V全部保留，不新造runner。实际未用配置的域不增加虚假依赖；原平台/ignore/输入规模保持。

### 阶段适用验证（新增合同、未执行）

| Case | AC | 入口 | 独立判据 |
|---|---|---|---|
| V-PHASE | AC-PHASE | 各批V/I与原最终work验证及本包原固定组/真实owner入口，按§5阶段表选取 | 该阶段原required义务与新check逐行可追溯；普通源/独立expected、适用后端/平台/错误/资源真实执行；A仅RG指定产品，B全范围。删行/错producer/零选择/缺工具不能过；B-pending不改NA。 |


所有命令未执行。各批I先读实际runner/help/配置固定参数、隔离数据、现有与新增永久fixture；缺业务驱动须实现再V，不能只测旧库。材料统一D:/autostack/plan-artifacts/plan-984/，按repo/批区分，owner登记；生成/安装/外置target均纳scope，正常target留唯一树。共享IR/执行修改跑受影响完整固定组及真实下游，App-only不跑无关语言测试。

| Case | AC | 入口 | 独立观察 |
|---|---|---|---|
| V-B-EMBED | AC-B-EMBED | lang: cargo t integration ace-av ace-host；独立consumer按978正式SDK入口在scope冷构建运行 | 仓外独立consumer运行原多模块脚本，跨session隔离；错SDK、权限拒绝、坏更新与关闭资源有独立结果；969/978现有收据可复用但需实际外部consumer。 |
| V-B-SHELL | AC-B-SHELL | shell: cargo test --manifest-path ash/Cargo.toml -p auto-shell；原ash CLI隔离临时文件输入，现有命令由I读README固定 | 原脚本闭包/try/catch、结构化管道结果与独立expected相符；read-only拒绝不触写，真实错误不系统shell回退；取消子进程回收。 |
| V-B-AI | AC-B-AI | ai: cargo test -p auto-ai-client -p auto-ai-cli；其余实际受影响包由I依Cargo/原测试固定；不读取生产key vault | 隔离真实daemon+可控本地协议服务验证流/取消/并发和工具错误；显式ash身份、拒绝不fallback、使用记录正确；既有真实上游腿若属原义务仍单列，缺凭据未执行。 |
| V-B-CODER | AC-B-CODER | 新CLI按982/RUST已冻结入口生成/构建coder/pac.at工程；本地真实TCP协议fixture+现有根test_*.at回归，I补产品永久驱动 | 两provider协议、分段SSE、取消/重试、隔离会话恢复与工具失败逐项；原Auto源无业务删减，生成物不手修。 |
| V-B-CODERS | AC-B-CODERS | code-rs: cargo test -p ac-api -p ac-tools -p ac-runtime -p ac-cli；Auto工程用982/RUST真实命令，新增端到端驱动由I固定 | 原Auto入口生成后真实API/工具/会话执行，对独立expected；Rust参考结果另列不掩盖共同错误，坏源不破坏当前产物。 |
| V-B-EDIT | AC-B-EDIT | 复用specs/auto-edit/README.md的Tests与tools/compare/bench/perf现有runner；I冻结逐模式命令，980入口构建原工程 | 多tab输入/菜单/快捷键、dirty关闭/保存/撤销重做与Console实际运行；save路径读正文，原大文档性能门保留。 |
| V-B-CLOSURE | AC-B-CLOSURE | 只读分母/收据/来源完整性审计及受影响真实consumer重验；OS实际命令与App正文仅在OS064，发行安装终门交986/987；桌面 `shell/*.at` A2R 车道由 `probe_desktop_lanes.py` 探测（2026-12-05 起入本 Case） | OS28条全部原AC与MIX-05/06、非manifest各真实入口齐；桌面 `shell/*.at` A2R 车道 5/5；删一行或错来源/旧dispatch控制红；未知或不可读产品阻984与985，不写NA。 |

源/安装SDK/动态配置/任务/坏更新收据保原MIX-06；OS064已验且身份不变可复用，变化只重验受影响腿。准备/运行/清理、选择/执行/排除/子终态分别记录；旧引擎仅带版本调查对照，不是唯一oracle。

### 本轮细化的可区分验证（拟实施；纯分析包只核推理/来源）

| Case ID | AC/原任务 | 输入→入口→独立关闭oracle | 边界/错误近邻 |
|---|---|---|---|
| V-DETAIL-01 | AC-01/AC-02/AC-03/AC-06/AC-PHASE；B-EMBED-I/B-EMBED-V/B-CLOSURE-I/B-CLOSURE-V | 原桌面图标/窗口/通知/配置协议逐操作保持；Notes真实编辑保存重开、Clock倒计时/关闭和两host格有独立数据/事件预期，不用空桌面或进程存在充全生态。 | 按上述原完整输入/真实consumer验证；原旧检查继续保留，未运行不PASS |
| V-DETAIL-02 | AC-01/AC-02/AC-03/AC-06/AC-PHASE；B-EMBED-I/B-EMBED-V/B-CLOSURE-I/B-CLOSURE-V | 缺未登记consumer、旧engine可达、错pin/host/source或数据损坏须阻相应行；未知项不能因不在28快照而NA。 | 配合法相邻输入；infra/timeout/缺工具不充语言负例 |
| V-DETAIL-03 | AC-01/AC-02/AC-03/AC-06/AC-PHASE；B-EMBED-I/B-EMBED-V/B-CLOSURE-I/B-CLOSURE-V | EMBED-A真实host proof，SHELL/AI/CODER/CODERS/EDIT/CLOSURE各原义务保；OS切片不等非桌面生态全包，源变只失效相关收据。 | 源/ABI/target/配置变化按实际读取失效；失败与修复/关闭各观察，不自报布尔 |
| V-DETAIL-04 | AC-01/AC-02/AC-03/AC-06/AC-PHASE；B-EMBED-I/B-EMBED-V/B-CLOSURE-I/B-CLOSURE-V | 按本节旧新表逐原case/check与完整分母对账；新后端/新不变量有独立oracle及原件/来源 | 删必需检查、错candidate/source或仅emit时必须被发现；该包非运行职责不得冒产品PASS |

真实入口沿本Plan原§6/当地owner命令，原固定组/平台/ignore/正式性能/AG定向规则不变；新增fixture只由原实施任务建立。发现/执行/原条件排除、准备/运行/清理、首次红/重放与缺证分列。新表不代原case/check、不新增任务号、不让原review/merge阶段提前通过。

## 7. 验收标准

- [x] **AC-CFG-HANDOFF / work**：§5本包实际配置consumer/阶段的正式来源和V-CFG-HANDOFF闭合，区分宿主AV与目标业务、原A与完整B；不以未交接口/上游状态或peer-equal代真实consumer与独立oracle。原工作任务负责，原final独立复审核验。
  [✅ 2026-12-06，T-05 复核建议勾选] 本包各产品均不消费 ACE 配置文档：五个产品仓与 auto-os（含子模块）已跟踪文件对 982 真实 API 名（`eval_request`/`AceConfigRequest`/`ConfigDocument`/`ConfigEngineChoice`/`AutoConfigReader` 等）及旧 `eval_config_with_vm` 均 0 命中，正控在 auto-lang 自身命中 56 文件（两名复审者分别独立复现）；唯一真实配置入口是 auto-ai 的 `ai-daemon.at`，由其自带文本解析器读取；配置引擎的产品消费者是 auto-man（982 的 B-CONFIG），不在本包批次内。按 V-CFG-HANDOFF"实际未用配置的域不增加虚假依赖"，登记事实即闭合；登记内容已写入 Spec `m2-os-apps.md`「B-CLOSURE 收口」一节（2026-12-06），985 的计划文件尚未记录接收。

| ID | owner_stage | 可观察标准 | 验证 |
|---|---|---|---|
| AC-01 | work | 全分母/来源/owner/命令/资源/平台冻结 | T-01及各I |
| AC-02 | work | 原产品能力经真实原源/工程执行，无删功能 | 各V及OS064正式收据 |
| AC-03 | work | 所有consumer新接线、旧数据/失败恢复/隔离/无fallback | 各V与CLOSURE |
| AC-04 | review | 独立逐批及全包核AC/差额/Spec/健康，绑定revision/SHA | 各R/T-05 |
| AC-05 | merge | 正式来源/Spec沉淀/归档/清理齐 | T-06/07 |
| AC-06 | work | 原全产品批次/状态兼容义务全部闭合，无unknown | CLOSURE及OS064 |
| AC-B-EMBED | work | 仓外独立consumer运行原多模块脚本，跨session隔离；错SDK、权限拒绝、坏更新与关闭资源有独立结果；969/978现有收据可复用但需实际外部consumer。 | B-EMBED-V/R |
| AC-B-SHELL | work | 原脚本闭包/try/catch、结构化管道结果与独立expected相符；read-only拒绝不触写，真实错误不系统shell回退；取消子进程回收。 | B-SHELL-V/R |
| AC-B-AI | work | 隔离真实daemon+可控本地协议服务验证流/取消/并发和工具错误；显式ash身份、拒绝不fallback、使用记录正确；既有真实上游腿若属原义务仍单列，缺凭据未执行。 | B-AI-V/R |
| AC-B-CODER | work | 两provider协议、分段SSE、取消/重试、隔离会话恢复与工具失败逐项；原Auto源无业务删减，生成物不手修。 | B-CODER-V/R |
| AC-B-CODERS | work | 原Auto入口生成后真实API/工具/会话执行，对独立expected；Rust参考结果另列不掩盖共同错误，坏源不破坏当前产物。 | B-CODERS-V/R |
| AC-B-EDIT | work | 多tab输入/菜单/快捷键、dirty关闭/保存/撤销重做与Console实际运行；save路径读正文，原大文档性能门保留。 | B-EDIT-V/R |
| AC-B-CLOSURE | work | OS064正式桌面`.at`及Node根AV/A2R、30 App（A01–A30）原AC/双Host/MIX-05/06与非manifest各入口（含F-10 `book`）齐；删桌面或App/模式结果、错来源/旧dispatch控制红；unknown阻984/985，不写NA。2026-12-05 用户裁定修订：桌面 `shell/*.at` 的 AC 波次交 PLAN-986（候选装配同源 `ac_text_runtime.lib` 后验证），不再阻本包；A2R 车道留在本包，由 PLAN-1249 修复后闭合；App 按各自声明模式验收，不要求逐个三端。 | B-CLOSURE-V/R；复用OS064 V-SHELL-AGE等正式收据，不复制OS实现 |
| AC-PHASE | work | §5任务阶段/实际前置及原义务→新检查/独立oracle映射齐；对应阶段required闭合，B开工已核A正式收据，无scope缩减 | V-PHASE、各批V/I与原最终work验证；原独立review复核 |

## 8. 执行步骤

当前共25任务，25完成（2026-12-06 归档）。下面是唯一当前执行清单；原ID/AC保留。任务按A/B分组，组内按§5实际前置选择就绪任务，不把行号当依赖。完整Plan只有原终态归档，A部分完成不清唯一树。

### M2-A：能力与必要真实验证

- [x] **T-01｜M2-A准备｜owner_stage: work｜AC-01/AC-PHASE**：先核§5的A最小前置、真实owner/源/接口/命令及本包实施授权，冻结A能力或具名PROOF；B部分只登记原输入/oracle与缺口，正式实现须M2A-08及其批次前置，不把整包最终depends_on当A开工前置。
  [✅ 2026-11-17] A期冻结记录见§5"T-01 A期冻结记录"（前置核实：959/969/970/973/978归档+971-A已fold@2f1eed27f，M2A-08未闭→只启A批；嵌入合同/命令/平台/资源逐项冻结；B期只登记）。goal授权链=`/goal 完成计划984/A`；树 `.wt/lang-984/auto-lang`@plan-984-dev（基面 e85096628）已建。

- [x] **B-EMBED-I｜M2-A｜owner_stage: work｜AC-B-EMBED/AC-02/AC-03/AC-06**：补齐经959确认的非UI嵌入缺口，验证独立宿主消费公开ACE session/host/工具接口；形成source、候选SDK与兼容错误合同，不在本包重新实现OS host。 按§5路径补永久fixture，固定§6命令。
  [✅ 2026-11-17] 仓外consumer `p984-embed-consumer`（scope，5腿）+ 仓内永久fixture `crates/auto-lang-ace-host/tests/p984_embed.rs`（4例，nextest 各≤0.2s 绿）+ SDK腿脚本 `run-sdk-legs.sh`（9腿）+ 错误合同逐码冻结（§5记录）；spec delta `docs/specs/ace-migration/m2-os-apps.md`（A切片段，树内待fold）。多源SDK工程=978冻结具名拒，不扩其owner域。

- [x] **B-EMBED-V｜M2-A｜owner_stage: work｜AC-B-EMBED**：执行V-B-EMBED完整职责与consumer，独立expected/旧数据/资源/身份/终态齐。
  [✅ 2026-11-17] 冻结命令全执行（scope 收据 v-groups{,-2,-3,-4}.log/consumer-*.log/sdk-legs-v.log）：lang 组并集= integration 3352/3355（2红=master基线既有：cb_web_mime 主检出复放红 30.1s、plan814 declared_path_deps 主检出复放红；plan707_spike_cancel_gap 轮间浮现/隔离复放3/3绿=负载环境归因；首轮 plan702 红=组内缺 auto-ui 兄弟检出所致跨仓扫描路径空——补 `.wt/lang-984/auto-ui` 兄弟后复跑绿）+ **ace-av PASS** + ace-host(=ace-conformance 固定组) 155/11/16——11红全为已登记基线债（D-1001-R2×4/D-932-2/1060-R4/R5族，零本切片触面）+ **ace-facade（真实受影响组，含 p984_embed 4新例）PASS 43.1s**。仓外 consumer 5/5 腿 PASS（boot/run-project 4904/sessions 隔离+关闭/deny 具名拒/closed 资源）；SDK 腿 9/9 PASS（3s）。新用例 4 例实测 0.032–0.201s（≤10s 门）。机器占用如实：门期他会话 auto-web 定向测试并行（3–19 进程波动），ace-host 组内红与之无关（基线债身份独立成立）。

- [x] **B-EMBED-R｜M2-A｜owner_stage: review｜AC-04**：停写后独立核本批AC/反例/差额/来源，无scope遗漏；缺陷回本I，不冒全包交付。
  [✅ 2026-11-17] phase 复审 pass（局限=实施会话内复审，从提交工件重建）：reviewed f35c318b1；复审者独立重跑 p984_embed 4/4、自造异 payload 复现 m2build.selection.pin 拒绝+完体SDK 49 控制、新文件零警告、fmt clean、恰2新文件；AC-B-EMBED/AC-01/AC-PHASE A切片逐项 pass；2条具名澄清（组名ace-host实为conformance组/supersedes 乃整Plan终态声明）非缺陷；收据见§9 phase review 行。

A交接：本组work/原正反例齐→独立复核相应A切片→按owner流程正式合入并绑定source/SDK/接口/实际结果→985/A消费。若本包还有B，不提前勾全包review/归档；同树保留/resync。

### M2-B：全产品接管与完整收口

所有本组实现任务先核M2A-08已合入收据，再核本批§5前置；只读准备不充B执行结果。A接口变化须回能力owner修复并定向更新A收据，不静默沿用旧证据。

- [x] **B-SHELL-I｜M2-B｜owner_stage: work｜AC-B-SHELL/AC-02/AC-03/AC-06**：替Shell脚本运行和Auto值桥旧入口，保结构化管道/CLI与沙箱策略；ash-gui若含可达旧执行链映射980，不能只验命令Rust部分。 按§5路径补永久fixture，固定§6命令。 CFG-HANDOFF：落实§5配置接收与V-CFG-HANDOFF/AC-CFG-HANDOFF，按真实所用接口分阶段接，不等待不相干整包。
  [✅ 2026-12-02] 语言前提 PLAN-1182 归档落地 + 2026-12-02 用户裁定（维持 `ScriptEngine::default()` = `AutoVm`，984 验收显式 AV 候选，默认切换归 986）。auto-shell `main@c302f3c`（`f62c518..c302f3c`）：36 示例按 1182 方言改写（旧版留 `examples/legacy/`）、`finish-worktree` 每步查 `system_status()` 且加引号支持多词消息、`svc-status` 修 Windows 假阳性并支持 `$1` 覆盖/拒畸形参数、`csvsum`/`diagnose`/`filestats`/`loccount`/`topn` HashMap 读加 `contains` 守卫、`script_engine_av::line_terminated` 修语句位 `> { … }` 缺尾换行（`#[cfg(windows)]`）、`examples_av.rs` 重写为 50 例显式 `autovm` vs `av` 合同断言（零 `assert_stops_on`）、`examples_smoke.rs` 跳过 `legacy/`。`ash-gui/ash-server` 两处固定 `Shell::new()` 无选引擎口，登记 D-984-03 交 986 切默认前补齐；`parse_u64` 缺失/find 发现/外部捕获与 PowerShell 回退登记 D-984-01/02/04。

- [x] **B-SHELL-V｜M2-B｜owner_stage: work｜AC-B-SHELL**：执行V-B-SHELL完整职责与consumer，独立expected/旧数据/资源/身份/终态齐。
  [✅ 2026-12-02] 同版候选（auto-lang `master@ea2444287f`，零 diff；auto-shell `main@c302f3c`）：① `ash` CLI：`examples_av`（50）+ `ace_script`（27）+ `examples_parity`（4）+ `examples_smoke`（1）= **82/82 PASS**（连跑 3 轮 0 抖动，5.8–16.6s）；② `auto-shell --lib`：**760/761 PASS**（唯一红为 084 既有 `test_auto_expression_execution`）；③ Rust 嵌入：`p984_embed`（4）+ `p1182_shell_language`（41）= **45/45 PASS**（1.2s），仓外消费者 `p984-embed-consumer` **5/5 腿 PASS**（`boot`/`run-project`/`sessions`/`deny`/`closed` 均 exit 0），`ace-facade` 183/184（唯一红为 master 既有 `p969_t02_console_lane_grants_and_capture`；`cargo t ace` 另三个子组在未改语言的 master 上有 59 红，主检出基线对照在途）；④ `ash-gui` 无选引擎口按 D-984-03 走默认 AutoVM，未改其行为。

- [x] **B-SHELL-R｜M2-B｜owner_stage: review｜AC-04**：停写后独立核本批AC/反例/差额/来源，无scope遗漏；缺陷回本I，不冒全包交付。
  [✅ 2026-12-02] 独立子代理两轮复审（首轮 `0d531cf` 裁定 1 在有内容夹具判 WEAK，发现 10 项具体弱点/陈旧 README/台账偏差；修为 `6c9a502`+`a8cca5d` 后增量复审四条裁定全部 PASS、零 blocker，抓出 4 条小修项并验证 `line_terminated` 1 字节预算边界；四条小修落 `29e4a25`→rebase 合主 `c302f3c`，复跑 82/82 PASS、零新增警告、rustfmt clean）。详见 §9 B-SHELL 复审与 phase-fold 收据。

- [x] **B-AI-I｜M2-B｜owner_stage: work｜AC-B-AI/AC-02/AC-03/AC-06**：核实际ACE可达桥与ash发现/脚本工具，迁有旧依赖处；纯Rust daemon不因在生态内而强制改写，保服务协议、路由、取消与策略。 按§5路径补永久fixture，固定§6命令。 CFG-HANDOFF：落实§5配置接收与V-CFG-HANDOFF/AC-CFG-HANDOFF，按真实所用接口分阶段接，不等待不相干整包。
  [✅ 2026-12-02] 全仓审计：6 个 workspace 成员（`ai-config`/`auto-ai-client`/`auto-ai-daemon`/`auto-ai-agent`/`auto-ai-cli`/`aictl`）及 `Cargo.lock` **零** `auto-lang`/`auto-vm` 依赖（仅 `auto-atom`/`auto-val` 解析 `.at` + `auto-ai-cli` 子进程调 `ash`）；纯 Rust daemon 保持未改写；非 workspace 的 `crates/*/src/*.at` 与 `rust/`（`*-a2r`）为旧转译实验，亦零 `auto-lang`/`auto-vm` 依赖。auto-ai `main@e7a00bd`（`2f60fb8..e7a00bd`）：`shell_exec.rs` 新增 `is_av_denial_line`（一整行以 `Error: script engine 'av':` 开头且含 `shell.denied:` 才判 `Denied`，避免命令输出打印该词误杀）及可选 `AUTO_AI_ASH_SCRIPT_ENGINE` 透传 `--script-engine`（未设保持 ash 默认）；`tools.rs` 补显式 `av` 桥接与经由 `RunAshScript::execute` 的子进程拒绝测试；`crates/auto-ai-daemon/tests/p984_isolated_daemon.rs` 补真实隔离 `aaid` 集成测试（临时 `.at` 配置 + 本地 mock OpenAI 上游，清密钥/代理/`RUST_LOG`，不读生产 key vault）；同步更新 `docs/specs/auto-ai-cli/shell-execution.md`。

- [x] **B-AI-V｜M2-B｜owner_stage: work｜AC-B-AI**：执行V-B-AI完整职责与consumer，独立expected/旧数据/资源/身份/终态齐。
  [✅ 2026-12-02] auto-ai `main@e7a00bd` + 显式钉住 `ash.exe@c302f3c`：
  - `cargo nextest run -p auto-ai-client -p auto-ai-cli -p auto-ai-daemon -p ai-config -p aictl --no-fail-fast`：**180/180 PASS**（9.5–12.1s；`aictl` 0 单测、`cargo check` 过）；
  - 显式 `AUTO_AI_ASH_BIN=.../.wt/lang-984/auto-shell/ash/target/debug/ash.exe` 跑 live 桥接 + 不可用回退：**12/12 PASS**（9.4s，含 `av` 沙箱拒绝/禁网拒绝/非零退出与工具层端到端）；
  - `p984_isolated_daemon` 连跑 3 轮：**3/3 × 3 PASS**（流式切片、`max_concurrency=1` 取消释放许可与上游连接拆解、并发串行仲裁 `peak_in_flight==1`、上游 HTTP 500 传递、`/v1/usage` 精确记账；0 残留 `aaid.exe` / 0 残留临时文件）；
  - `auto-ai-agent`：**144/145 PASS**，唯一红 `roles::tests::registry_loads_builtins` 为本机 `~/.config/autoos/roles/coder.at` 覆盖内建 `coder` 所致（非代码缺陷）；工作区零 `#[ignore]` 真实上游用例。

- [x] **B-AI-R｜M2-B｜owner_stage: review｜AC-04**：停写后独立核本批AC/反例/差额/来源，无scope遗漏；缺陷回本I，不冒全包交付。
  [✅ 2026-12-02] 独立子代理两轮复审（首轮 `ae646eb` 四项 AC-B-AI PASS、抓出 3 条 should-fix：裸 `"shell.denied:"` 子串误判风险、未排空 stderr 管道与未清 `RUST_LOG`、新增行 rustfmt 漂移；全部修复落 `e7a00bd` 后增量复审 PASS、零 blocker、零 should-fix，9 种真实 `av` 宿主拒绝逐一实测均判 `Denied`，`rustfmt --check` 全净，语义 diff 确认零意外改动，0 新增警告）。详见 §9 B-AI 复审与 phase-fold 收据。

- [x] **B-CODER-I｜M2-B｜owner_stage: work｜AC-B-CODER/AC-02/AC-03/AC-06**：用新A2R/ACE构建原多文件工程，保SSE/工具/权限/REPL/会话；不把main_merged或旧生成Rust当唯一入口。 按§5路径补永久fixture，固定§6命令。 CFG-HANDOFF：落实§5配置接收与V-CFG-HANDOFF/AC-CFG-HANDOFF，按真实所用接口分阶段接，不等待不相干整包。
  - [阶段进度 2026-12-03] **正式生产源集已冻结**（`D:/autostack/.wt/lang-984/auto-coder` `plan-984-dev@d6a8fc1`，基面 `master@32dca46`，`wt-guard.ps1` clean；详细清单、SHA-256 与 38 模块首错分类见 `plan-artifacts/plan-984/b-coder/freeze-report.md`）：
    - 38 个生产模块（9,833 行，`CLOSURE_SHA256=466b5f93e34cb83f`）+ `coder/pac.at`（`8558b9776bed304b`）保留原 `coder/` 布局且零业务删减；8 个参考/不可达/旧合并文件（`api/*`/`sse.at`/`cli/*`/`forge/errand.at`/`main_merged.at`）经 `git mv` 迁入 `coder-reference/`，19 个测试文件（18 `test_*.at` + `tools/spec_test.at`）迁入 `coder-tests/`。
    - 按 `m2-modules.md` 完成共享核心对齐（+29/-27 行）：移除 5 处显式 `(self)` 接收者、补 2 处跨模块 `pub fn`（`ensure_template`/`is_retryable`）、`tools/mod.at` 改 `pub use super.registry.*`（核实 `forge/mod.at` 与 `relay/mod.at` 全部 `pub use` 目标均已为 `pub`）、对齐 11 个共享/入口文件的显式成员与相对导入。
    - 主线 A2R CLI（`auto-man@fa216c2` `--features ace-candidate` + `auto-lang@ce5fff90d5`）双入口实测：`auto rust coder/main.at` 与 `auto build`（消费 `coder/pac.at`）均选中 A2R（`engine=a2r`, `a2r_dispatches=1`, `legacy_dispatches=0`）、V-06 失败保旧 `coder/rust/src` SHA-256（`006c6fb516bc4656...`）两次逐字节一致；双入口首错一致为 **`app::forge: source.unsupported locals must be initialized at declaration`**（`List<(str,str,str)>` 泛型内元组类型语法回退误标）。
    - 38 模块首错分类：3/38 已通生成（`errors`/`runtime`/`runtime.permission`）；其余 35 模块首错明确分归上游——`List<(T1,T2,...)>`/`?(T1,T2)` 泛型元组与多行 `return [`（`forge/mod`/`server`/`relay/api`）、231 处 `mod.Type` 限定类型 + `(uint,float)` 元组返回 + `?List<T>`（9 模块：`forge/wiki` 与 `relay/{agent,budget,checkpoint,config,pipeline,registry,store,turn}`）、`enum` 内联方法（`forge/specs.at:33`）、`Result(str,ToolError)` 圆括号泛型（`forge/tools.at`）、`source.array-lit-empty`（`forge/project`/`relay/handoff`）、`types` 借用 `str→Str` 枚举载荷、53 处 `Map<K,V>`（`1194/COMMON`+`CODER-DATA`）、50 项旧 `a2r-std`（`1194/ASSEMBLY+COMMON`+`1195/COMMON`）及 `http.listen`/`shell.capture`（`1195/CODER-LISTEN`）。独立业务预期已冻结，待上游收据与 `1188 T-06` 齐后收口。

- [x] **B-CODER-V｜M2-B｜owner_stage: work｜AC-B-CODER**：执行V-B-CODER完整职责与consumer，独立expected/旧数据/资源/身份/终态齐。
  [✅ 2026-12-04] 冻结提交 `auto-coder@367db8b` 经 `auto-man@574c3bf --features ace-candidate` + `auto-lang@462729b627`（含 1188 `8c3f3a0ca7`、1194/1195）实测：`auto rust coder/main.at`（16.95s）与 `auto build`（`pac.at`，55.71s）均 `engine=a2r`/`a2r_dispatches=1`/`legacy_dispatches=0` 且产物逐字节一致（`rust/src` 三件套 SHA-256 `0e76f754e91ec289`）；仓外 `rustc --edition 2021 main.rs` 冷构建零错误（11,404 条生成代码 `non_snake_case` 警告）；业务验收 **26/26 PASS**（隔离 HOME + 可编排本地 mock：Anthropic 分段 SSE、`tool_use Write` 真实落盘与 `tool_result` 回填、OpenAI `Bearer` 工具闭环、503 退避重试/400 不重试、工具失败后续跑、`--read-only` 拒写、`rm -rf /` 拒绝、REPL + JSONL 会话落盘、未知 provider 拒收、嵌套路径 `Write`、forge 聊天回合两轮 SSE、Server CORS/项目状态/会话创建与按 id 查询/relay 列表）；V-06 双入口坏源保旧与恢复 3/3。

- [x] **B-CODER-R｜M2-B｜owner_stage: review｜AC-04**：停写后独立核本批AC/反例/差额/来源，无scope遗漏；缺陷回本I，不冒全包交付。
  [✅ 2026-12-04] 独立只读子代理两轮：R1（`f0c740f`）逐行审 `d6a8fc1..f0c740f` 全部 34 文件，判 **NEEDS_FIX**（范围卫生与删除审计 PASS；2 阻塞：forge 聊天回合被降级为无工具/无重试/非流式桩；`fs.mkdir_all` 被映射成单层 `std.file.create_dir`，另列 14 条 should-fix）；修复落 `2d33b3c`（11 文件改回 `std.fs.mkdir_all`、原 `api/anthropic.at` 回合逻辑原样迁回含 5 次重试/退避/SSE 解析、连接测试补回认证头、base64 改真实现、walk 上限 16/2000→64/262144、二进制判定改用 `std.fs.is_binary`）+ `367db8b`（清理无用导入）；R2 增量复审 `f0c740f..2d33b3c` 判 **PASS**（0 阻塞，214 行改动逐项对账，无夹带）。遗留差异登记 `D-984-07`。

- [x] **B-CODERS-I｜M2-B｜owner_stage: work｜AC-B-CODERS/AC-02/AC-03/AC-06**：核Rust工程及Auto源生成入口的真实旧依赖，切新构建链并保原API/tool/runtime/CLI流程；snapshot只作历史，不假称当前生产入口。 按§5路径补永久fixture，固定§6命令。 CFG-HANDOFF：落实§5配置接收与V-CFG-HANDOFF/AC-CFG-HANDOFF，按真实所用接口分阶段接，不等待不相干整包。
  - [阶段进度 2026-12-03] **正式生产源集已冻结**（`D:/autostack/.wt/lang-984/auto-code-rs` `plan-984-dev@2ba30ef`，基面 `master@e9c5af6`，`wt-guard.ps1` clean；详细清单与逐模块首错见 `plan-artifacts/plan-984/b-coders/freeze-report.md`）：
    - 17 个生产模块（2,150 行，`CLOSURE_SHA256=01d6768f2a57895b`）保留原 `auto/` 布局且零业务删减；5 个标注 *NOT transpiled to Rust* 的参考/空占位文件经 `git mv` 迁入 `auto-reference/`，孤立 `spec_test.at` 迁入 `auto-tests/`；移除 5 处显式 `(self)` 接收者（`settings.at:42`、`runtime/agent.at:361/372/396/403`），补 2 处跨模块 `pub fn`（`ensure_template`/`is_retryable`）及 `tools/mod.at` `pub use super.registry.*` 重导出，10 文件对齐 `m2-modules.md` 显式成员/相对导入。
    - 主线 A2R CLI（`auto-man@fa216c2` `--features ace-candidate` + `auto-lang@ce5fff90d5`，`AUTO_ACE_RUST=ace auto.exe rust auto/main.at`）复跑：17/17 全部越过发现、词法/FStr、投影与跨模块可见性/重导出绑定（`engine=a2r`, `a2r_dispatches=1`, `legacy_dispatches=0`，V-06 失败保旧 `rust/src` SHA-256 `d82dc5df...` 逐字节一致）；全量入口首错为 **`app::runtime.agent: source.module-symbol unknown function 'write'`**（对照未改基线 `@e9c5af6` 阻断于不可达 `app::api.anthropic`）。
    - 逐模块闭合实测：3/17 已生成 PASS（`errors`、`runtime`、`runtime.permission`）；其余 14 模块首错全归上游——`runtime.agent`（`write` + `http.*`/`time.*`/`json.*` → 1195/1194）、`runtime.session`（`simple_hash` + `time_now`/`fs.*`/`env.*`/`json.*` → 1194/1195）、`settings` & `tools.registry`/`tools`（`unknown type Map` → 1194/COMMON）、`runtime.context` & 5 个工具模块（`no local named json` + `fs.*`/`shell.exec`/`regex.match` → 1194/1195）、`json_helpers`（`stdlib text method is not linked` `s.replace` → 1194/ASSEMBLY）、`types`（`expected Str, found str` 最小复现 `pub enum E { Text str }; pub fn f(t str) E { return E.Text(t) }`，借用 `str` 形参传入枚举 `Str` 载荷未自动提升 → 1194/auto-lang resolver）。
    - Rust 参考基线：`cargo test -p ac-api -p ac-tools -p ac-runtime -p ac-cli` **155/155 PASS**（77+50+21+7）；独立业务预期已冻结。本项待 1194/COMMON、1195/COMMON 与 1188 T-07 就绪后切换构建链收口。
  - [阶段交付 2026-12-03] **use std.* 适配与 1188 T-07 冷构建真跑闭环已合入**（`auto-lang@aef8fb7e5c` + `auto-code-rs@f537fdc`；`AUTO_ACE_RUST=ace auto.exe rust main.at` 17 模块零 legacy 生成 → `rustc --edition 2021` `autocode_a2r.exe` 零错冷构建 → `verify_t07.py` 5/5 腿 PASS；详见 §9 `B-CODERS` phase-fold 收据）。

- [x] **B-CODERS-V｜M2-B｜owner_stage: work｜AC-B-CODERS**：执行V-B-CODERS完整职责与consumer，独立expected/旧数据/资源/身份/终态齐。

- [x] **B-CODERS-R｜M2-B｜owner_stage: review｜AC-04**：停写后独立核本批AC/反例/差额/来源，无scope遗漏；缺陷回本I，不冒全包交付。

- [x] **B-EDIT-I｜M2-B｜owner_stage: work｜AC-B-EDIT/AC-02/AC-03/AC-06**：迁独立AutoUI编辑器多文件store/actions/编辑器桥/工具入口；与OS064中的jade-edit分别记分，不按同类名字去重。 按§5路径补永久fixture，固定§6命令。 CFG-HANDOFF：落实§5配置接收与V-CFG-HANDOFF/AC-CFG-HANDOFF，按真实所用接口分阶段接，不等待不相干整包。

- [x] **B-EDIT-V｜M2-B｜owner_stage: work｜AC-B-EDIT**：执行V-B-EDIT完整职责与consumer，独立expected/旧数据/资源/身份/终态齐。

- [x] **B-EDIT-R｜M2-B｜owner_stage: review｜AC-04**：停写后独立核本批AC/反例/差额/来源，无scope遗漏；缺陷回本I，不冒全包交付。

- [x] **B-CLOSURE-I｜M2-B｜owner_stage: work｜AC-B-CLOSURE/AC-02/AC-03/AC-06**：对959每个可达产品/API/副本逐行核OS064和各批正式来源，包含书稿/插件/后台及当前漏登consumer；新增项须先追加具名批次或当地计划，不能T-01空承诺。 按§5路径补永久fixture，固定§6命令。
  [✅ 2026-12-05] OS-064 归档后对账台账换用其正式收据（§5"B-CLOSURE 对账刷新"）：`audit_closure.py --check --controls` → `STRUCTURAL_INTEGRITY: PASS`、`NEGATIVE_CONTROLS: 7/7 PASS`；30 个 App 身份（29 活跃 + 1 退役）全部有具名收据，OS-064 35 条交付提交逐条祖先核验通过；959 分母的非 OS 部分 6 批全落主，非 manifest 消费者 3 行齐（`book`/`auto-gen` 闭、`ash-gui` 交 986）；UK 13 行无一 `open`（UK-10 已由 1240 关闭）；本轮新发现的 2 行旧引擎可达与 2 项桌面差额均已具名登记（`D-984-08..10`），无 T-01 空承诺。门仍 `BLOCKED (2)` 属 V 的范围，如实保留。
  - [阶段进度 2026-12-03] **实仓对账台账与 5 负控已落地（不提前勾选）**：`D:/autostack/plan-artifacts/plan-984/b-closure/audit_closure.py --check --controls`（产物 `closure-ledger.json` / `closure-report.md`）实测 `STRUCTURAL_INTEGRITY: PASS`、`NEGATIVE_CONTROLS: 5/5 PASS`、`CLOSURE_GATE: BLOCKED（12 open blockers）`；已建册具名子批次 `B-CLOSURE-BOOK`（`F-10 book` 581 `main.at` / 5 旧 API）与 `B-CLOSURE-ASHGUI`（`ash-gui/ash-server` `backend_abi` + `D-984-03`），并核验 5/6 非 OS 984 批次落主祖先与 `OS-064@8cef867`（3/30 `ace`，`10/103`）；待 `OS-064`、`984/CODER`、`B-CLOSURE-BOOK`、`B-CLOSURE-ASHGUI` 及 open `UK-*` 闭环后转 V/R。

- [x] **B-CLOSURE-V｜M2-B｜owner_stage: work｜AC-B-CLOSURE**：执行V-B-CLOSURE完整职责与consumer，独立expected/旧数据/资源/身份/终态齐。 按本轮UI三波/OS来源表核公共桌面三端和App实际模式，不以旧AV/A2R用语豁免AC，缺波次/App/producer须红。 CFG-HANDOFF：落实§5配置接收与V-CFG-HANDOFF/AC-CFG-HANDOFF，按真实所用接口分阶段接，不等待不相干整包。
  - [进行中 2026-12-05，不勾选] **已执行**：OS-064 四道正式门在 `auto-os main@110e834` + 保留候选上独立复放全绿（子模块 healthy / `V-SHELL-AGE` 8/8 / `V-NEG`+`B-A01` 5/5 / `V-HOST`+`V-PROOF`+`V-MIX` 4/4）；30 App 身份、35 条 OS 交付提交、6 个 984 批次与 3 个非 manifest 消费者的来源逐条核过；负控 7/7。**未闭**：(1) 桌面 `shell/*.at` 的 A2R 车道 1/5 存活（`D-984-08`，三项具名失败）；(2) 桌面 `shell/*.at` 的 AC 波次未执行（`D-984-09`，缺同源 `ac_text_runtime.lib`）。App 侧 28 个 `launch: "ace"` 的多车道（AC/A2R）未逐个探测——OS-064 的收据是"按各 App 声明模式"，本包尚未就"每 App 是否须三端"取得口径，随 §10 一并裁定。CFG-HANDOFF 腿未执行。
  [✅ 2026-12-06] PLAN-1249 落主后闭合（21/25）。(1) **A2R 车道**：候选 `candidate-post1249`（auto-lang `a01d7ae5fe` + auto-ui `deb0d921`，`auto-ui-tool.exe` sha256 `3effb9fb…944eb`）上 `probe_desktop_lanes.py` 三轮（并行会话一轮 + 本会话独立两轮）均 **`ace` 5/5 alive、`a2r` 5/5 alive**；`D-984-08` 关闭。(2) **AC 波次**：同探针 `ac` 0/5，五模块启动即退出，五行首错均含 `ACE_TEXT_RUNTIME_LIB is not set`（`shell`/`desktop` 两行以 `AUTO_UI_ACMOD_DIR is not set and the module cannot be built` 起头）——按 §10 裁定交 PLAN-986（r17 已在 `V-RELEASE-WAVES` T-01/T-03/T-04 接收），`D-984-09` 保持 OPEN，不充 PASS。(3) **对账门**：本会话独立重跑 `audit_closure.py --check --controls`（rc=0）→ `STRUCTURAL_INTEGRITY: PASS`、`CLOSURE_GATE: PASS (0 open blockers)`、`NEGATIVE_CONTROLS: 7/7 PASS`；UK 13 行无 `open`，交接行均有具名 owner（986/987）。(4) **App**：按声明模式验收，口径见 §10。(5) **CFG-HANDOFF 腿**：按 §5"CLOSURE 逐产品登记真实配置入口/零旧求值事实"执行——对各交付仓已跟踪文件 `git grep`（`eval_config_with_vm|eval_request|AceConfigRequest|config_document::`，正控在 auto-lang 自身命中 56 文件）：`auto-shell@1517dc1`、`auto-ai@e7a00bd`、`auto-coder@367db8b`、`auto-code-rs@f537fdc`、`auto-edit@8029703`、`auto-os@313d336`（含全部子模块）**均 0 命中**；唯一真实配置入口是 auto-ai 的 `aaid --config` / `~/.config/autoos/ai-daemon.at`，由其自带的文本解析器 `ai_config::parse_daemon_config` 读取，不经 Auto 求值。故本包无 ACE 配置文档消费者、无旧配置求值，V-CFG-HANDOFF 九行 Case 对本包无可适用的 consumer（不增加虚假依赖）；事实交 985/B。证据 `plan-artifacts/plan-984/b-closure/{audit-rerun-0119.out, desktop-lane-probe-rerun{1,2}.json, cfg-handoff-tracked-search.txt}`。边界如实记：探针时 `auto-os` 检出有 31 个未提交改动；`shell.at` 另有约 1/10 的既有启动期静默退出（`D-984-11`），本轮三轮未出现。

- [x] **B-CLOSURE-R｜M2-B｜owner_stage: review｜AC-04**：停写后独立核本批AC/反例/差额/来源，无scope遗漏；缺陷回本I，不冒全包交付。
  [✅ 2026-12-06] 独立只读子代理复审（不采信实施记录，禁改/禁构建）：**PASS，0 Blocker**。复现项——1249 两仓提交均为 master 祖先且修复代码在位；候选工具 sha256 与清单一致；复审者自跑 `audit_closure.py --check --controls` 得 `CLOSURE_GATE: PASS`、负控 7/7、rc=0，并读码确认 AC 车道记为交接 986 而非通过；自跑桌面探针得 `ace` 5/5、`a2r` 5/5、`ac` 0/5；用更宽的符号集（982 真实 API 名 `eval_request`/`ConfigDocument`/`ConfigEngineChoice`/`AutoConfigReader` 等）复核"无 ACE 配置文档消费者"成立（仅 auto-musk 一处注释提及）；28 个 `launch:"ace"` App 靠 OS-064 的逐 App `ace_acceptance.py` 执行收据；§8 勾选计数正确；auto-os 的 31 个未提交改动不含 `shell/*.at`。**Should-fix 处置**：① `D-984-09` 的"OS-064 无 AC 车道收据/本机仅有旧版库"两处表述与 auto-os 已提交证据不符——OS-064 在 1249 之前的候选上已有三车道 `V-SHELL-AGE` 21/21（`66661fd`/`313d336`），且 AC 运行时库就在该测试的默认路径；已在台账更正，交接决定不变（1249 之后的候选无同源库）。② 交接落账：`D-984-09` 已在 986 r17 接收；其余交接行（`D-984-03`/UK-11/UK-12 → 986，`D-984-10`/UK-06 → 987）此前在 owner 计划里没有接收记录——986 侧本轮补记，**987 侧未补**（不在本次裁定范围，987 工作区另有他人未提交改动，留作待办）。③ Node 根 AV+A2R 在 1249 之后没有端到端重跑（闭合靠归档收据的祖先核验），已写入 986 的 T-01/T-03 接收行。④ §8 头部计数过期，已改。台账 `D-984-08` 关闭行把两处修复的提交写混（`170171fa` 是缓存名去 `::`，包图摘要入缓存名是 auto-ui `deb0d921`），已更正。

- [x] **T-05｜M2-B｜owner_stage: review｜AC-04**：核全部批次及OS正式交付与959分母，审遗漏/延期/workaround、warning/fmt/debug/Spec，unknown阻通过。
  [✅ 2026-12-06] 独立只读子代理最终复审（审 `master@43d20ba828`，禁改/禁构建）：**PASS，0 Blocker**。① **959 分母**：分母表 `m2-denominator.md` §6–§9 里归 984 的每一行都有已落主证据——6 个批次提交与 OS-064 的 35 条交付提交逐条重验为各仓默认分支的祖先；账外 4 行（F-05/09/10/13）与 F-15 零引用账齐；反向核对无静默出 scope（Godot 排除、按声明模式验收均为 §10 的显式裁定）。② **延期分类**：有裁定覆盖的 6 项；有 owner 且已接收的 `D-984-09`/`D-984-03`/UK-11/UK-12（986 r17）；**有 owner 未接收**——`D-984-10` 与 UK-06 交 987，987 文件无接收记录；无静默丢弃。③ **workaround/调试输出**：各批次新增行里 TODO/FIXME/HACK/`allow(dead_code)`/产品代码绝对路径/关掉新路径的特性开关均为 0；唯一新增的 `#[ignore]` 是 auto-ui 重型桌面测试的既定分层写法且实跑过。④ **卫生**：复审者不能编译，"零新增警告"只能依据各批复审记录，未独立核实；按提交时状态看，984 新增行在 4 个文件有纯排版性的 rustfmt 漂移（`av-core/src/widget_host.rs`、`av.rs`、`core/src/source/age_package/widget_runtime.rs`、`auto-lang-core/.../value_json.rs`），所在文件本就有大量既有漂移。⑤ **验收项**：AC-01..04、AC-06、AC-PHASE 与各批次 AC 按记录成立；AC-05 待 T-06/T-07。⑥ unknown：无（UK 13 行无 open）。**归档前须处理（T-06）**：Spec `m2-os-apps.md` 相对 r18/r19 过期——第 38/87/88 行仍写 B-CLOSURE-V/R 未闭、`D-984-08` 为在途边界，缺 B-CLOSURE 结果、配置消费者登记与 987 交接整节，OS-064 指针与 SD-01 哈希停在 `66661fd` 时期（`main` 已到 `313d336`），同一测试的 18/18、8/8、21/21 三个数字未标时期；`D-984-10`/UK-06 在 987 的接收记录；配置消费者登记交 985/B；4 个文件的排版漂移修掉或具名接受。**备注**：auto-coder 主检出有 1245 个未提交的生成文件，§10 裁定 3 要求属主处置，至今无处置记录；B-CODERS-V/R、B-EDIT-I/V/R 的勾选行下没有内联证据（收据在 §9 r15 折叠记录里）；r10 的"B 期固定组并集门待跑"未显式关闭，归并阶段的受影响并集是它唯一还欠的地方；985 的面板仍显示 984 为 r17、20/25。

- [x] **T-06｜M2-B｜owner_stage: merge｜AC-05**：先核各owner已合入来源，落通用Spec与产品指针、归档，交985候选预认证。
  [✅ 2026-12-06，用户裁定"984 归档"] **来源**：各 owner 的合入提交由 T-05 复审逐条核为默认分支祖先（6 个非 OS 批次 + OS-064 35 条交付提交 + `auto-gen`/`book`）。**Spec**：[m2-os-apps.md](../../specs/ace-migration/m2-os-apps.md) 已按现状重写——状态行、B 批次引言、新增「B-CLOSURE 收口」一节（对账范围与结论、桌面三车道表、App 口径、配置消费者登记、交接表、保留的验证边界）；OS-064 小节补标题时期的说明（`110e834` 归档时 / `313d336` 当前）、`SD-01` 哈希三个时期的值、`V-SHELL-AGE` 18/8/21 各自的出处、OS-064 自身三车道覆盖范围（`desktop.at` 当时只在 `ace` 验过）。产品指针沿 Spec 既有链接不变。**归档时带着的三项未决**（用户只裁定归档，未就下列各项表态，故不扩大范围）：① 984 当年新增的行在 4 个文件里有纯排版性 rustfmt 漂移（`av-core/src/widget_host.rs`、`av.rs`、`core/src/source/age_package/widget_runtime.rs`、`auto-lang-core/.../value_json.rs`；所在文件本就有大量既有漂移）——**未修**，不宣称这些文件 fmt 干净；② `D-984-10`/UK-06 在 987 的接收记录未补（987 工作区有他人未提交改动）；③ 985 的面板与配置消费者登记的接收未同步（985 文件有他人未提交改动，只改了它指向本计划的链接）。

- [x] **T-07｜M2-B｜owner_stage: merge｜AC-05**：摘要折Plan、全输出路径对账，清scope/刷新retention，wt-guard clean后清本树，不删除外仓独立clone。
  [✅ 2026-12-06] **路径对账**：逐一列出本计划记载过的全部绝对路径，984 实际用过的输出位置只有两处——`D:/autostack/plan-artifacts/plan-984/` 与工作树组 `D:/autostack/.wt/lang-984/`；无其他盘符或散落目录。计划里提到的 `.wt/lang-984/{auto-coder,auto-code-rs}` 早已移除；`D:/ace-node-desktop/a2rmod` 是既有的 A2R 模块缓存，不是 984 建的，未动；`plan-artifacts/plan-064` 属 auto-os/PLAN-064 的具名持有，未动。系统临时目录里 984 的草稿（`p984-*`、`p984_*`，12 月 2–3 日与本次复审所留）已删。**工作树组**（移除前 `du` 75G）：9 个工作树的提交逐一核为其主分支祖先；`wt-guard` 9/9 clean；`git worktree remove` ×9（auto-man 有构建带出的 `Cargo.lock` 一行，用 `--force`，其余干净）；删 6 个 `plan-984-dev` 分支（auto-lang `462729b627`、auto-ai `e7a00bd`、auto-edit `dcf2fad`、auto-shell `bcbada0`、book `fe30cc9`、auto-ui `253e117e`）；组目录已删。**scope**：删除 56,435 个文件、23,422,529,553 字节（21.8 GiB）。**具名保留**（`plan-artifacts/plan-984/b-closure/`，共 3 文件 13,917 字节；owner `PLAN-986` T-03；理由：986 r17 的接收行写明复用该探针脚本的 AC 腿；关闭条件：`D-984-09` 关闭）：`probe_desktop_lanes.py`（sha256 前 16 `66a5bbc99a026b6e`）、`desktop-lane-probe-rerun2.json`（`30ba87790c77f8c4`）、`closure-report.md`（`08b130bf8fda1674`），删除前后哈希一致。**retention** 已刷新（见 `.retention/policy.json`）。**证据折叠**：关键数字（命令、退出码、提交、哈希）均在 §8/§9；原始日志、候选工具与构建中间产物随 scope 删除，不回收。

B收口：所有B work、原全产品/组合及A证据适用性齐→原全包独立review→正式合入/Spec/归档→输出对账/清理；各批R与全包final分别执行，不能只数批次替原AC。

### 工作位置与材料



沿§3/§5既定唯一树与原owner规约实施；材料仅归本Plan的plan-artifacts按仓/批次scope，未知归属不删除，清树前必须wt-guard clean。本轮未创建树或材料scope。


本轮细化交接：原任务ID/阶段/进度保持；T-01须在依赖实现前把本轮具体输入/类型/旧新check与未决来源冻结；B-EMBED-I/B-EMBED-V/B-CLOSURE-I/B-CLOSURE-V分别落实对应V-DETAIL-01..04与原所有验证。分析/格式/性能/发行包沿各自职责，不把例子复制成另一执行器或新框架。未决改变既有公共语义/预算/来源门则具名修订，不静默缩分母。


## 9. 复审记录

stage: merge→archived | PLAN-984 | r21 | 2026-12-06 | from: user（"984 归档"）| outcome: **归档，25/25** | 验证依据：B-CLOSURE-R 与 T-05 两次独立只读复审均 PASS、0 Blocker；对账门与桌面探针由三名执行者各自重跑一致。**未独立核实的部分如实保留**：各批次"零新增编译警告"只有当时的复审记录；各批次测试只核了提交存在与内容相符，未重跑；`ace-workspace` 整组无一次完整结果。**带着归档的未决**：见 §0 r21 与 §8 T-06 行——其中排版漂移、987 接收、985 同步三项在归档前向用户列出但未获裁定，按"不扩大范围"处理，未擅自改代码或其他计划。**清理**：scope 与工作树组的逐项数字见 §8 T-07 行；具名保留 3 件给 986。**链接**：本文件移入 `archive/` 后出站链接已按新位置重算并逐条验证可解析；auto-lang 内 8 个文档与 auto-os / auto-ui / auto-shell 各 1 个文档指向本计划的链接已改为归档路径。

stage: review | PLAN-984 | r20 | 2026-12-06 | reviewed: 全部批次与 OS 正式交付对 959 分母（`master@43d20ba828`）| reviewer: 独立只读子代理（禁改/禁构建）| outcome: **T-05 PASS，0 Blocker / 4 Should-fix（均归 T-06，不阻 T-05）**。处置见 §8 T-05 行。**未独立核实的部分**：复审者不能编译，各批次"零新增警告"只有记录、没有复验；各批次测试收据只核了提交存在且内容与声称相符，未重跑。Should-fix：① 987 接收 `D-984-10`/UK-06；② Spec 按现状重写；③ 配置消费者登记写入 Spec 并交 985/B；④ 4 个文件的 984 新增行排版漂移。备注三条待属主处置：auto-coder 主检出 1245 个未提交生成文件；B 期固定组并集门在归并阶段补跑；985 面板的 984 行过期。

stage: review | PLAN-984 | r19 | 2026-12-06 | reviewed: B-CLOSURE 批次（I/V 全部勾选项与 r16–r18 记录）| reviewer: 独立只读子代理（禁改/禁构建；只允许重跑对账脚本与桌面探针）| outcome: **PASS，0 Blocker / 4 Should-fix（3 项已处理，987 接收记录待办）**。复现数字与 r18 一致；复审者补充核实：auto-ui 主检出当前在 `fix/av-desktop-run` 分支（早于 `deb0d921`），从它构建的工具不含 1249 修复；对账门的桌面行只读 00:56 那份探针文件，候选身份靠清单与哈希绑定。带 AC 运行时库（`experimental/ace/target{,-runtime-ip}/runtime-release/`，2026-12-05 21:20 构建，与 1249 之后候选不同源）并设 `AUTO_UI_ACMOD_DIR` 再探：`ac` 仍 0/5——`shell`/`desktop` 报读不到预构建的 `*.acmod.json`，其余三模块 `LIT len=1` 后退出；即单靠环境变量补不上，须走 OS-064 `test_v_shell_age.py` 的模块构建流程。该结果只作信息，不是闭合证据，也不改变"AC 交 986"的裁定。产物 `plan-artifacts/plan-984/b-closure/desktop-lane-probe-acenv.json`。

stage: work | PLAN-984 | r18 | 2026-12-06 | from: user（2026-12-06 三条裁定：1249 不再等合入确认、986 接收 D-984-09、提交簿记不推送） | outcome: **B-CLOSURE-V 闭合（21/25）；D-984-08 关闭；986 接收 D-984-09** | verification: 本会话独立重跑，不采信并行会话的探针文件——`audit_closure.py --check --controls` rc=0（`STRUCTURAL_INTEGRITY: PASS` / `CLOSURE_GATE: PASS (0 open blockers)` / `NEGATIVE_CONTROLS: 7/7 PASS`）；`probe_desktop_lanes.py` 对 `candidate-post1249` 两轮均 `ace` 5/5、`a2r` 5/5、`ac` 0/5（`ACE_TEXT_RUNTIME_LIB is not set`）；候选工具 sha256 与 986/并行记录一致。CFG-HANDOFF 腿：各交付仓已跟踪文件 `git grep` 0 命中（正控 56 文件），auto-ai 的 `ai-daemon.at` 由自带文本解析器读取，登记事实交 985/B。边界：探针时 `auto-os` 有 31 个未提交改动；1249 的 `ace-workspace` 整组无一次完整结果（固定门 30 分钟截止 3129/51/2422 未执行；本会话的无截止补跑因工作树被移除未留下任何结果），按未完整验证记账。未做：B-CLOSURE-R、T-05..07、`AC-CFG-HANDOFF` 的勾选（留最终复审核）。

stage: work | PLAN-984 | r17 | 2026-12-06 | outcome: **B-CLOSURE-V OS slice PASS (post-1249)** | landed_dependency: `PLAN-1249` 已落主并归档（`auto-lang master @ a01d7ae5fe` / 归档 `b12cf3770e`、`auto-ui master @ deb0d921`）| verification: 以 post-1249 候选 `candidate-post1249`（`auto-ui-tool.exe` sha256 `3effb9fba1fecf123b47adfe1a38c69956af60c7511222120f251dd7420944eb`）重跑 `probe_desktop_lanes.py` 得 **`ace` 5/5 alive + `a2r` 5/5 alive**；修复 `audit_closure.py` `NC-06` 后重跑 `audit_closure.py --check --controls` 得 **`STRUCTURAL_INTEGRITY: PASS`**、**`CLOSURE_GATE: PASS (0 open blockers)`**、**`NEGATIVE_CONTROLS: 7/7 PASS`**（`rc=0`），`D-984-08` 关闭，正式向 `ag-examples/PLAN-031` 交付 `B-CLOSURE-V` OS 覆盖切片收据。

stage: work | PLAN-984 | r17 | 2026-12-05 | from: user(§10 闭合范围裁定答复) | status: executing | outcome: **waiting (PLAN-1249)** | ruling: 取 (c)——AC 波次交 986、A2R 车道留本包由 PLAN-1249 修、App 按声明模式 | changes: `depends_on` 增 `PLAN-1249`；AC-B-CLOSURE / V-B-CLOSURE 文字按裁定修订；`D-984-09` owner 改 986；对账脚本 AC 车道改记交接项 | new_plan: [PLAN-1249](1249-ace-a2r-desktop-module-lane.md) `drafting`（7 任务，两仓 auto-lang + auto-ui；三项失败的代码位置已静态定位）| update_2026-12-05 晚: PLAN-1249 已在 `.wt/lang-1249` 隔离树内执行（三轮开工确认提问未获答复，依裁定所含"另立计划修复"开工；**未提交、未合入、未写 986**）。新候选实测 A2R 车道 **1/5 → 4/5**，AV 5/5 无回退；`desktop.at` 仍不可用——记录/文本 A2R 车道缺文本查找一族（PLAN-1115 只给了集合车道），T-04 范围被低估。auto-ui `package_stem` 2/2 PASS + 负控成立；auto-lang 准入/降级臂原 7 例无回归但**无有判别力的永久用例**。对账门仍 BLOCKED (1)。update_2026-12-05 深夜: PLAN-1249 work 完成（未提交/未合入）——`desktop.at` 两处缺口（`storage.set` 单位效果语句的准入与降级、文本查找一族）已修，真实对象逐块对照证明四处改动缺一不可；重建工具后桌面 5 模块 A2R 车道 3 轮均 5/5、AV 5/5；永久用例 4 条负控成立；A2X 回归 51/51 + 50/50。对账门仍 BLOCKED (1)——须 1249 落主并换用正式候选后重探才能收口。新登记 `D-984-11`（`shell.at` 既有启动抖动）。next: user——1249 是否合入（进而 984 收口）；提交范围；D-984-09 是否写入 986 | next: PLAN-1249 确认后执行；落主后本包重探 A2R 车道 → B-CLOSURE-V → R → T-05/06/07

stage: work | B-CLOSURE-I 完成、B-CLOSURE-V 部分执行（OS-064 归档后对账；plan 保持 executing，20/25） | PLAN-984 | r16 | 2026-12-05 | from: user("继续完成计划984：依赖1068和OS-064都已交付并合并") | outcome: **blocked-on-ruling (2 open blockers)** | prerequisites: `auto-os/PLAN-064` archived r32 103/103（`b6f303a`）、`PLAN-1068` archived r21，均为各仓 HEAD 祖先 | worktree: `.wt/lang-984/auto-lang@plan-984-dev`（`462729b627`，已是 master 祖先，零独有代码改动；本轮无仓内代码改动）| scope: `D:/autostack/plan-artifacts/plan-984/b-closure/{audit_closure.py,probe_desktop_lanes.py,closure-ledger.json,closure-report.md,desktop-lane-probe.json,v-984-2059-a.log,v-984-2059-{shell-age,neg}.json}`（owner=本链，在途）| verification: 见 §5"B-CLOSURE 对账刷新"——OS 四道门独立复放全绿（70.1s 最长），`audit_closure.py` 结构 PASS / 负控 7/7 / 门 BLOCKED (2) | debts_recorded: `D-984-08`（桌面 `shell/*.at` A2R 车道 4/5 不可用）、`D-984-09`（AC 波次未执行）、`D-984-10`（musk opt-in VM 车道与 auto-term 路径钉，交 987）| environment: `auto-os` 主检出含他会话 31 项未提交改动（未触碰）；`D:/ace-node-desktop/a2rmod` 是 A2R 模块缓存（36M，归属未登记，未清理）；`plan-064` 保留候选包由 OS-064 具名持有、指向本包 | next: user——§10"闭合范围裁定"；裁定后 B-CLOSURE-V 收口 → B-CLOSURE-R → T-05/06/07

stage: review+merge | phase fold（B-CODER 切片；plan 保持 executing，19/25） | PLAN-984 | r15 | 2026-12-04 | outcome: **pass (B-CODER phase; R1 NEEDS_FIX → R2 PASS)** | landed: `auto-coder` `master` `--ff-only` `32dca46..367db8b`（`d6a8fc1` 冻结 38 模块生产源集 + `f0c740f` `std.*` 适配（1188 T-06 留存于 `plan-984-dev` 的工作区改动，34 文件 +1829/-1135）+ `2d33b3c` 复审修复 + `367db8b` 清理；主检出既有未提交文件零触碰；`wt-guard.ps1` clean 后移除 `.wt/lang-984/{auto-coder,auto-code-rs}` 与两支 `plan-984-dev`） | independent_review: 独立只读子代理两轮——R1 `f0c740f` **NEEDS_FIX**（0 范围问题；B1 forge `anthropic_chat_turn` 降级：请求不带 `tools`、`ToolUse`/`ToolResult` 序列化为空、单次请求无重试、按非流式解析；B2 12 处建目录由递归变单层，首次运行会话静默不落盘、嵌套路径写入失败；should-fix：连接测试丢认证头、base64 空操作、`simple_hash`→SHA-256 目录名、relay 响应形状、walk 上限、`is_binary` 启发式、`write`→`print` 等）；R2 `f0c740f..2d33b3c` **PASS**（B1/B2 逐行对照 `32dca46` 原实现确认忠实，抖动分布等价，base64 存储格式与原产品兼容） | verification: 双入口生成逐字节一致 + 冷构建零错误 + 业务 26/26 + V-06 3/3（数值见 §8 `B-CODER-V`） | debts_recorded: `D-984-07`（产品既有协议缺口 5 项 + 适配遗留差异 8 项） | evidence: 折叠于本记录与 §8 后，`plan-artifacts/plan-984/{b-coder-v,b-coder,b-coders,replay-after-1194-1195}/` 已删除 | next: 仅余 B-CLOSURE（I/V/R）与 T-05/T-06/T-07，等 OS-064 正式交付与 UK-10 裁定

stage: work | B-CLOSURE-I 全生态分母对账、5 负控验真与漏登消费者建册（不勾 B-CLOSURE-I/V/R，fail-closed 阻塞项如实入账） | PLAN-984 | r15 | 2026-12-03 | outcome: **audited-blocked (12 open blockers)** | scope: `D:/autostack/plan-artifacts/plan-984/b-closure/{audit_closure.py,closure-ledger.json,closure-report.md}` | verification: `python D:/autostack/plan-artifacts/plan-984/b-closure/audit_closure.py --check --controls` -> `STRUCTURAL_INTEGRITY: PASS`、`NEGATIVE_CONTROLS: 5/5 PASS`（`NC-01` 删 App、`NC-02` 删桌面根、`NC-03` 篡改 `auto-code-rs` SHA、`NC-04` 注入 `legacy_dispatches=1`、`NC-05` 删 `F-10/book` 均报具名错误）、`CLOSURE_GATE: BLOCKED`（open：`OS-064` 桌面 `.at`/Node 根 + 27/30 非 `ace` App、`984/CODER`、`B-CLOSURE-BOOK`、`B-CLOSURE-ASHGUI`、`UK-03/04/06/07/10/11/12`）；5/6 非 OS 984 批次（`EMBED`/`SHELL`/`AI`/`EDIT`/`CODERS`）及 `OS-064`（`6a5fd4f`/`0d2f33b`/`8cef867`/`AutoUI 5306915b`）全部通过 `git merge-base --is-ancestor` 祖先核验 | next: 推进 `B-CLOSURE-BOOK`、`B-CLOSURE-ASHGUI`（`D-984-03`），并等待 `OS-064` 与并行 `1188`（`984/CODER`）收口

stage: work | B-CODERS-V 补充独立实测（OpenAI 轨工具调用闭环；只读，`plan-artifacts/plan-984/replay-after-1194-1195/`，未触碰 `.wt/lang-984/*` 在途改动） | PLAN-984 | r15 | 2026-12-04 | source: `auto-code-rs@f537fdc`（主线 master）经 `auto-man@574c3bf --features ace-candidate` + `auto-lang@cbe1b93800` 的 `AUTO_ACE_RUST=ace auto.exe rust main.at` 17 模块生成 → 仓外 `cargo build` 零错（17.21s；生成代码 6,219 条 `non_snake_case` 警告，非阻塞） | result: Anthropic 轨 `tool_use`→`Read`→第二轮→`Final`（`iterations=2 tokens=14+7`）、REPL 一轮 `Messages: 2` + `.jsonl` 落盘、未知 provider 拒收、隔离 `USERPROFILE` 模板创建均 PASS；**OpenAI 轨工具调用闭环 PASS**（`iterations=2 tokens=22+8`，mock 实收 2 次请求且第二次携带 `tool_call_id`）——补上 `verify_t07.py` Leg 2 仅验单轮纯文本的空档 | note: 首放 OpenAI 轨 1 轮即止属 mock 不合协议（未发 `finish_reason:"tool_calls"` 收尾分片）；产品源"仅在非空 `finish_reason` 或下一工具开始时关闭当前工具调用"为迁移前后一致的既有行为，非 A2R 回归 | next: `984/CODER` 由并行会话在 `auto-coder` 树推进，本链不介入

stage: review+merge | phase fold（B-CLOSURE-BOOK 选项 A 交付；plan 保持 executing，16/25，同树 `.wt/lang-984/book` 随组保留至终态收口） | PLAN-984 | r15 | 2026-12-03 | outcome: **pass (B-CLOSURE-BOOK Option A)** | landed: `book master` `--ff-only` `50153be..fe30cc9`（7 文件：`Cargo.toml`, `Cargo.lock`, `build.rs`, `tests/harness.rs`, `tests/ace_oracle.rs`, `ace-disposition.json`, `docs/ace-disposition.md`；`main.at` 与 `.expected.*` 零改动，主检出 2 处既有脏 `.expected.rs` 零触碰） | independent_review: 独立只读子代理 `b2dd1d94-ba64-419f-897a-096cbccffbbb` 审定 **PASS**（0 Blocker / 0 Should-Fix；确认零旧 `auto-lang` 依赖、SD-02 零金样改动、Design 55 §5.1 `a2ts` fail-closed、`build.rs` 未列名项默认激活、`C_TRANSPILE_LOCK` 与 `vm_thread_stack_size()` 线程安全、行为+负控+1:1 清单完整） | verification: (1) `cargo test --manifest-path D:/autostack/.wt/lang-984/book/Cargo.toml --offline`: `ace_oracle` **6/6 PASS**（`rust`+`tapl` `a2r` `rustc --edition 2021` 冷编译真跑确定性、`a2p` Python 探针、`a2c` 确定性、`run_ace(AceAV)` 正/负 stdout 与 error 控制、畸形源与 `a2ts` fail-closed、1:1 解耦与清单校验）+ 1 ignored（生成器）；`listings` **78/78 active PASS** + 950 ignored（`761 legacy_pre_ace + 189 out_of_scope_m2`，共 1,028 组）；`rustfmt --edition 2021 --check` 零差异；(2) `audit_closure.py --check --controls`：`STRUCTURAL_INTEGRITY: PASS`、`NEGATIVE_CONTROLS: 5/5 PASS`、`CLOSURE_GATE: BLOCKED (11 open blockers; F-10/book closed)` | next: 继续推进 `984/CODER`（待 `1188` 收口）、`OS-064` 与 `UK-10` 裁定

stage: review+merge | phase fold（B-CLOSURE-ASHGUI 交付 + B-CLOSURE-BOOK 只读实测完成；plan 保持 executing，16/25） | PLAN-984 | r15 | 2026-12-03 | outcome: **pass (B-CLOSURE-ASHGUI phase); awaiting user ruling (B-CLOSURE-BOOK)** | landed: 双仓 `--ff-only` 落主且主检出无关未提交文件与 `.wt/lang-1188/*` 零触碰——`auto-lang/master` `a8ad80bdf6..ff89f833ab`（`experimental/ace/crates/core/src/source/adapter.rs:973` `AV_TEXT_HELPERS::__av_text_replace` `next.push(joined.move)`，修复 `627985dab2` 引入的 shell AV 轨 `source.move-required` 回归）；`auto-shell/main` `c302f3c..bcbada0`（10 文件：`ash-gui/ash-server/{Cargo.toml,Cargo.lock,src/{lib.rs,types.rs,worker.rs,http.rs,bin/ash-server.rs},tests/script_engine_selection.rs}` + `ash/auto-shell/src/{shell.rs,script_engine_av.rs}`；新增 `AUTO_SHELL_SCRIPT_ENGINE` 环境变量、`/api/run_command` `script_engine` 字段、`BootSnapshot`/`CommandResult` 可观测标识、`OutputHook` 路由、`execute_script_content_checked`，默认保持 `AutoVm` 至 `986`） | independent_review: 独立只读子代理 `719d4186-8186-4393-a06e-38efdee92ede` 审定 **PASS**（0 Blocker / 0 Should-Fix） | verification: (1) `auto-lang`: `p1157_state_carry_bridge` **16/16 PASS**、`ace-core --lib adapter` **15/15 PASS**；(2) `auto-shell`: `av_tool_thread_carries_values_and_applies_the_selected_policy` PASS、`script_session` **19/19 PASS**、`ash-server` **22/22 PASS**（`lib` 10 + `guard_http` 5 + `script_engine_selection` 7）；(3) `B-CLOSURE-BOOK` 只读实测报告 `D:/autostack/plan-artifacts/plan-984/b-closure/book-probe-report.md`（581 `main.at` / 8 书 / 40 样本 A2R） | debts_updated: `D-984-03` 记为 `PARTIAL-CLOSED / PENDING-986-SMOKE` | next: 等待用户就 `B-CLOSURE-BOOK` 处置方案拍板，并继续等待 `OS-064` 与 `1188` 收口

stage: review+merge | phase fold（B-CODERS 切片 + PLAN-1188 T-07 冷构建真跑闭环；plan 保持 executing，同树保留至 B 后续批次——不归档/不清理/plan-artifacts 在途保留） | PLAN-984 | r15 | 2026-12-03 | outcome: **pass (B-CODERS phase + T-07)** | landed: 双仓 `--ff-only` 落主且主检出无关未提交文档及 `.wt/lang-1188/*` 零触碰——`auto-lang/master` `ecbc878765..aef8fb7e5c`（5 文件：`packages.rs` `synthesize_package_maps` 移至 `has_instance_templates()` 前修复 `std.json`+`Map` 共存、`collections_facts.rs` `collect_kills_flow` 跟踪循环内 `Assign` 重置与 `Break`/`Continue` 路径修复 `parse_win32_cmdline` 64 字符截断、`lower_coll.rs` `back_edge_poll` 仅释 `loop_survivors` 及 `exit_frees` 先于 `saved_moves` 恢复、`print.rs` `clone_helper` `p.coll` 委派 `a2x_coll_clone_*`、`p1194_package_stdlib_a2r.rs` 新增 3 项冷构建回归）；`auto-code-rs/master` `e9c5af6..f537fdc`（`2ba30ef` + `f537fdc`，17 生产模块完成 ACE `std.*` 适配、null-tolerant `std.json` 封装、`Agent.new`/`json_messages`/条件移动 `.clone()` 与 `session.at` `% 10000007` 防溢出） | independent_review: 独立只读子代理 `ee78025a-d9a2-49f1-82ec-9d8b683285a4` 审定 **PASS**（0 Blocker / 0 代码 Should-Fix；仅提示合并前清理 `auto-code-rs` `Cargo.lock` 脏改，已 `git checkout -- Cargo.lock` 清理；附注 `simple_hash` 仅按 `s.len()` 迭代属非阻塞） | verification: (1) 编译器与宿主测试：`ace-core collections_facts`、`ace-a2x-rust`、`p1194_package_stdlib_a2r` **9/9 PASS**、`p1188_nested_project_a2r` **3/3 + 2/2 `--ignored` PASS**；(2) `verify_t07.py` 5 腿实测（`auto-man@574c3bf --features ace-candidate` + `auto-lang@aef8fb7e5c`，`AUTO_ACE_RUST=ace auto.exe rust main.at` 输出 17 模块 → `rustc --edition 2021` 冷构建 `autocode_a2r.exe` exit 0，2,498,048B）：Leg 1 Anthropic 3 轮 SSE + 真实 `Write`/`Read` 工具执行（`A2R_ANTHROPIC_OK`，`[iterations=3 tokens=60+35]`，exit 0）；Leg 2 OpenAI 单轮 SSE（`A2R_OPENAI_OK`，exit 0）；Leg 3 REPL + 隔离 `USERPROFILE` `settings.json` + 真实对话轮次（`REPL_SESSION_OK`，`Messages: 2`，`Turns: 1`）+ `.jsonl` 会话文件落盘核实；Leg 4 `V-06` 坏源报错 exit 1 且 `rust/src/*` SHA-256 不变，恢复后重新生成 exit 0；Leg 5（独立对照）Rust 参考基线 `cargo test -p ac-api -p ac-tools -p ac-runtime -p ac-cli --offline` **155/155 PASS**（73+4+5+2+17+4+48+2）；(3) `wt-guard.ps1` 双树 clean | next: 推进 `B-CODER`（`984/CODER` + `1188 T-06`）、`B-CLOSURE` 与 `OS-064`；`1188` 计划收口由并行 1188 会话接续（本链未触 `docs/plans/1188-*`）

stage: work | B-CODER-I 阶段冻结（仅冻结生产源集与双入口主线 CLI 首错，不勾 B-CODER-I、不合主） | PLAN-984 | r15 | 2026-12-03 | outcome: **frozen-for-1194-1195-1188-T06** | source_freeze: `D:/autostack/.wt/lang-984/auto-coder` `plan-984-dev@d6a8fc1`（基面 `master@32dca46`，38 生产模块 / 9,833L / `CLOSURE_SHA256=466b5f93e34cb83f` + `coder/pac.at` `8558b9776bed304b`，8 参考/旧合并文件迁 `coder-reference/`，19 测试文件迁 `coder-tests/`，+29/-27 行仅改隐式 `self`/严格 `pub`/显式导入，零业务删减，`wt-guard.ps1` clean） | cli_replay: `auto-man@fa216c2` (`--features ace-candidate`) + `auto-lang@ce5fff90d5`，`auto rust coder/main.at` 与 `auto build`（`pac.at`）双入口均 `engine=a2r`/`a2r_dispatches=1`/`legacy_dispatches=0`，两次 V-06 失败保旧 `coder/rust/src` SHA-256 `006c6fb516bc4656...` 不变；双入口首错一致为 **`app::forge: source.unsupported locals must be initialized at declaration`**（`List<(str,str,str)>` 泛型元组回退误标）；38 模块实测 3/38 PASS（`errors`/`runtime`/`runtime.permission`），35/38 首错按语法/类型（泛型元组、231 处 `mod.Type`、`(uint,float)`/`?List<T>`、`enum` 方法、`Result(...)`、空数组、`str→Str` 枚举载荷）与 1194/1195（Map/stdlib/HTTP+SSE/listen）逐类定责 | report: `D:/autostack/plan-artifacts/plan-984/b-coder/freeze-report.md` | next: 两产品正式源集均已冻结，交 1194/1195/auto-lang/1188 T-07&T-06 并行消费

stage: work | B-CODERS-I 阶段冻结（仅冻结生产源集与主线 CLI 首错，不勾 B-CODERS-I、不合主） | PLAN-984 | r15 | 2026-12-03 | outcome: **frozen-for-1194-1195-1188-T07** | source_freeze: `D:/autostack/.wt/lang-984/auto-code-rs` `plan-984-dev@2ba30ef`（基面 `master@e9c5af6`，17 生产模块 / 2,150L / `CLOSURE_SHA256=01d6768f2a57895b`，参考实现 5 文件迁 `auto-reference/`，spec 测试迁 `auto-tests/`，+29/-28 行仅改隐式 `self`/严格 `pub`/显式导入，零业务删减，`wt-guard.ps1` clean） | cli_replay: `auto-man@fa216c2` (`--features ace-candidate`) + `auto-lang@ce5fff90d5`，`AUTO_ACE_RUST=ace auto.exe rust auto/main.at` 实测 `engine=a2r`/`a2r_dispatches=1`/`legacy_dispatches=0`，V-06 失败保旧 `rust/src` SHA-256 `d82dc5df4e6697e6...` 不变；全量首错 **`app::runtime.agent: source.module-symbol unknown function 'write'`**；逐模块实测 3/17 PASS（`errors`/`runtime`/`runtime.permission`），14/17 首错归 1194/1195（含新定点 2 行复现：`types` 借用 `str` 形参→`Str` 枚举载荷未提升、`json_helpers` `s.replace` 缺 `std.text` 链接、`runtime.agent` `write`、`runtime.session` `simple_hash`、`settings`/`tools.registry` `Map`、6 模块缺 `json`）；Rust 参考 `ac-api`/`ac-tools`/`ac-runtime`/`ac-cli` **155/155 PASS** | report: `D:/autostack/plan-artifacts/plan-984/b-coders/freeze-report.md` | next: 交 1194/COMMON、1195/COMMON 与 1188 T-07 消费；并行可按同口径启动 B-CODER-I 生产源集冻结

stage: review+merge | phase fold（B-EDIT 切片；plan 保持 executing，同树保留至 B 后续批次——不归档/不清理/plan-artifacts 在途保留） | PLAN-984 | r15 | 2026-12-03 | outcome: **pass (B-EDIT phase)** | landed: 三仓 `--ff-only` 落主且主检出无关未提交文档零触碰——`auto-lang/master` `b42d03503c..9a144e2b81`（`627985dab2`+`9a144e2b81`，13 文件）、`auto-ui/master` `24f9ff39..253e117e`（`3673193e`+`253e117e`，8 文件，range-diff 与审面 `4de3b225`+`05ae95bb` 逐项 `=` 等价）、`auto-edit/main` `4797f0f..dcf2fad`（6 文件，零业务删减，`src/back/{api,fsys}.at` 与 `tools/compare/` 原样保持） | independent_review: 独立子代理两轮（R1 `627985dab2`/`4de3b225`/`dcf2fad` 判 NEEDS_FIX、0 Blocker、4 Should-Fix：`widget_scope.js` `diff_snapshots` 符号错拼、`Stmt::Try.catch` 漏展开 store call marker、`abc.rs` `auto.console.*`/`TY_UNIT` 线族收窄至 `WireFamily::Dynamic` 及 decode 对称校验 `host_imports`、`ace_source_prep.rs` `refilled_dynamic_field` 补环路守卫并分离字段/局部轨迹；外加 3 项卫生改进：全单元扫描 `interval`、`i32::try_from`、`rustfmt`；R2 增量复审 `9a144e2b81`/`05ae95bb`/`dcf2fad` 判 **PASS**，0 Blocker / 0 Should-Fix，全部 AC-B-EDIT 核实覆盖，`wt-guard.ps1` 三树 clean） | verification: (1) `auto-lang@9a144e2b81` **229/229 PASS**（`auto-lang-core::value_json` 2/2、`ace-av-core --lib` 115/115、`ace-av --lib` 48/48 含新增 `plan984_large_store_aliases_try_i64_console_and_large_replace` 覆盖 >24-handler Store/多跳别名/`try`+`catch`/`i64`/widget `print`/64KB 1024-换行 O(N log K) `replace`、`ace-a2x-ts --lib --tests` 49/49、`ace-core::adapter` 15/15）；(2) `auto-ui@05ae95bb`（等价落主 `253e117e`）`base_defaults` **7/7 PASS**（0.00s）、`plan984_auto_edit` 日常 **3/3 PASS**（0.31s，含独立仓 `src/back/{api,fsys}.at` 全部 **16/16 后端端点** merged+split 回环 HTTP 实测）、`p984_standalone_auto_edit_full_desktop_and_a2vue` **1/1 PASS**（138.41s，完整 10 项：真实 `APPDATA`+`/api/exists` bool 端点 `LoadWorkspace`、15 快捷键与 5 Menubar 弹层、多标签打开/分块加载/新建/关闭/切换、真实键入+`SrcChanged(i)`+`Ctrl+z`/`Ctrl+y` 撤销重做、脏页 `Alt+F4` 确认弹窗+取消/保存退出、`Ctrl+s` 写盘与关标签重读、Console 日志+`Ctrl+j` 开关渲染、52MB 分页 rope 大文档模式 `lang=plain`/`54,525,952B`、多窗口 `instances=2` 隔离、Split 回环 HTTP 全链路 + Vue ACE `generate_linked_front_sfc` 确定性 SFC 生成）；(3) `auto-edit@dcf2fad` `tools/compare/anchors.py --verify`（13 行）+ `render_table.py --check` PASS | debts_recorded: `docs/plans/KNOWN-DEBT-AND-RISKS.md` 新增 `D-984-05`（ACE 桌面轨 `dialog_save` 改写为 `""`）与 `D-984-06`（`editor_store.at:1095` `.bom_prefix = w.substr(0, 3)` 标量/字节切片边界） | next: B-CODER/B-CODERS 按 §5 消费 1188 P1+P2 / 1194 / 1195 推进，随后与 OS-064、F-10 `book` 一并收口 B-CLOSURE

2026-12-03 stage: new/revision | PLAN-984 r15 | outcome: pass（分阶段依赖静态核对） | 新增 1194/1195 正式前置及 B-CODERS/B-CODER 各自收据，T-07 与 B-CODERS 不受 CODER-LISTEN 阻塞。原任务、进度、产品验收与其他批次保留。next: 按 §5 进行产品源集接入及阶段接收，本轮未实施。

2026-12-02 stage: new/revision | PLAN-984 r14 | outcome: pass（排程登记） | B-SHELL/B-AI 双仓阶段收据已在册，§8 为 10 项完成；新增共用 producer 1188 到 B-CODER/B-CODERS 的实际前置，原 25 任务及验收范围维持；本轮不执行。

stage: review+merge | phase fold（B-AI 切片；plan 保持 executing，同树保留至 B 后续批次） | PLAN-984 | r10 | 2026-12-02 | outcome: **pass (B-AI phase)** | landed: auto-ai `main` fast-forward `2f60fb8..e7a00bd`（2 commits，`ae646eb`+`e7a00bd`；主检出无关 untracked 日志零触碰）；auto-lang 零新代码改动；同步更新 `auto-ai/docs/specs/auto-ai-cli/shell-execution.md` | audit: 6 workspace 成员及 `Cargo.lock` 零 `auto-lang`/`auto-vm` 依赖；纯 Rust daemon 保留；非 workspace `crates/*/src/*.at`+`rust/` 为历史 `*-a2r` 轨且亦零 `auto-lang`/`auto-vm` 依赖 | independent_review: 独立子代理两轮（首轮 `ae646eb` 四项 AC-B-AI PASS、3 条 should-fix：裸 `shell.denied:` 子串误判、未排空 `aaid` stderr 管道/`RUST_LOG`、rustfmt；修正 `e7a00bd` 增量复审 PASS、零 blocker/零 should-fix，9 种真实 `av` 宿主拒绝行实测全判 `Denied`，语义 diff 零意外改动，0 新增警告，`rustfmt --check` 干净；记录非阻塞 note：`av` 引擎自身 `denied \`host.reentry\`` / `resource denied` 落 `RanFailed` 同样 fail-closed 不回退） | verification: `auto-ai-client`+`cli`+`daemon`+`ai-config`+`aictl` **180/180 PASS**；显式钉 `ash.exe@c302f3c` live 桥接 **12/12 PASS**；`p984_isolated_daemon` 3×3/3 PASS（0 进程/临时文件泄漏）；`auto-ai-agent` 144/145（1 红为本机 `~/.config/autoos/roles/coder.at` 覆盖内建 `coder`）；无 `#[ignore]` 真实上游用例；B-SHELL 补记：`cargo t ace` 主检出基线对照完成（master `ea2444287f` 同 4 子组 FAIL，worktree 零独有回归） | next: 启动 B-CODER（984/CODER）→ B-CODERS → B-EDIT → B-CLOSURE

stage: review+merge | phase fold（B-SHELL 切片；plan 保持 executing，同树保留至 B 后续批次——不归档/不清理/plan-artifacts 在途保留） | PLAN-984 | r10 | 2026-12-02 | outcome: **pass (B-SHELL phase)** | landed: auto-shell `main` fast-forward `f62c518..c302f3c`（5 commits，与冻结树 `29e4a25` 零差异；主检出无关 WIP 零触碰）；auto-lang 零新代码改动（`.wt/lang-984/auto-lang` 已快进至 `master@ea2444287f`）；默认引擎 `ScriptEngine::default()` 维持 `AutoVm`（986 接手默认切换） | independent_review: 独立子代理两轮（首轮 `0d531cf` 裁定 1 判 WEAK、裁定 2/3 与默认引擎 PASS，提出 10 项问题与 2 处台账纠偏；修复 `6c9a502`+`a8cca5d` 含 `script_engine_av::line_terminated` 修语句位命令块缺换行；二轮增量复审四项裁定全部 PASS、零 blocker，确认 `line_terminated` 仅对精确填满 1MiB 无换行输出缩 1 字节预算，提 4 条 should-fix；四项全部落地 `29e4a25`→`c302f3c` 后 82/82 PASS、零新增警告、rustfmt clean） | candidate_reverify: `ash` CLI 82/82 PASS（`examples_av` 50 + `ace_script` 27 + `examples_parity` 4 + `examples_smoke` 1，3 轮 0 抖动）；`auto-shell --lib` 760/761（唯一红=既有 `test_auto_expression_execution`）；Rust 嵌入 `p984_embed` 4 + `p1182_shell_language` 41 = 45/45 PASS、`p984-embed-consumer` 5/5 腿 PASS、`ace-facade` 183/184（唯一红=master 既有 `p969_t02_console_lane_grants_and_capture`）；`ash-gui` 无选引擎口（D-984-03） | debts_recorded: `docs/plans/KNOWN-DEBT-AND-RISKS.md` 新增 D-984-01（AutoVM 缺 `parse_u64`）、D-984-02（`fmt-check` 管道/`git-batch` `-name ".git"` 发现为空）、D-984-03（`ash-server` 无选引擎口）、D-984-04（单外部命令不捕获/失败重试/PowerShell 回退语义） | next: 启动 B-AI（984/AI），再依次 B-CODER / B-CODERS / B-EDIT / B-CLOSURE

stage: work | PLAN-984 | r10 | 2026-12-02 | outcome: **waiting**（B-SHELL 进行中，未完成：G1/G2 已闭并提交检查点；G3–G5 待用户裁定） | worktree: auto-lang `D:/autostack/.wt/lang-984/auto-lang`@plan-984-dev（基面 resync 至 master@90a1e6b75；检查点 **0660ba2037**，树 clean）+ auto-shell `D:/autostack/.wt/lang-984/auto-shell`@plan-984-dev（基面 main@d84635e；`bdea49d`+**01d67e4**，树 clean）+ 依赖兄弟 auto-ai@2f60fb8 detached | task_ids: B-SHELL-I/V（进行中，不勾选） | scope: `D:/autostack/plan-artifacts/plan-984/`（owner=本链；consumer/embed-consumer 源+assets、run-sdk-legs.sh、av-matrix-probe.py 与矩阵 JSON、g12-* 与 shell-* 收据日志、`bin/ash-g12.exe`＝语言树 0660ba2037 构建的 ash 可删缓存 81MB；各 target 树已清） | evidence: §5"B期开工与 SHELL 诊断记录"及其 G1/G2 段；矩阵 `av-matrix.json`（修前）/`-g1`/`-g12` | dependency_revisions: M2A-08@95c7fbad8 成立；982/972/974/975/977/980/981/983 归档 | blockers: 见§10 三项裁定 | next: user（裁定后继续 B-SHELL-I/V：闭合剩余缺口→固定组并集门→B-SHELL-R）

stage: goal | plan_id: PLAN-984 | plan_revision: r10 | round: 1 | from: user("982已归档，继续完成984") | to: user | status: executing | outcome: waiting | worktree: 同上 | commit: auto-lang 0660ba2037 / auto-shell 01d67e4 | next: user——§10 裁定（入口矩阵 / 动态方言 / 后四批的推进方式）

本轮会话测试模块表（test-discipline 2026-11-14）：

| 测试模块/实际范围 | 结果与执行数 | 准备/构建 | 运行 | 备注 |
|---|---|---|---|---|
| 语言树 `cargo nextest -p auto-lang-ace-host --test p984_shell_dialect`（新） | 9/9 PASS（0.05–0.14s/例） | 冷 ~2m（根 debug 树被清后重建 1m50s） | 0.16s | 结构调整后复跑同绿 |
| 语言树 ACE workspace `cargo nextest run -p ace-core -E …`（新 scalar 对照 + 正向语料） | 3/3 PASS（0.06–0.08s） | 增量 | 0.09s | |
| 语言树 ACE workspace 直接 nextest（ace-core/syntax-core/syntax-runtime/syntax-grammar/source-query/av/av-core/lowering，`--lib --tests`） | 3675 例：3640 过 / 35 红 / 2 跳 | 含于 13m17s | 626.0s | **非正式固定组门**（未带组过滤、工具未准备）；35 红归因见下 |
| 语言树 `cargo t` 固定组并集（ace-source/ace-syntax/case-…927/929/ace-av/ace-facade） | **未执行**（PREPARE 一次成功 23m55s 后因我在其运行期间删除根 debug 树致清单失效；重备报"prepared tool artifact missing"且未重建；随后磁盘 7–13G 可用） | — | — | **待跑** |
| auto-shell `cargo test -p ash --test ace_script` | 首放 22/22（13.9s）；语言改动后 20/22，2 红为我改写用例的旧预期，修正后的三处预期用同一 `ash.exe` 直接实测核对 | 冷 ~25m（首次）/5m17s（重建） | 13.1s | 整套完整重跑待下次构建 |
| auto-shell `cargo test -p ash --test ace_repl` | 首放 4/5→修折行断言后 5/5（19.7s） | 同上 | 19.7s | v03/v04 |
| auto-shell `cargo test -p auto-shell`（V-B-SHELL 点名命令） | 759 过 / 1 红（`test_auto_expression_execution`，084 归档收据登记的同一既有红）+ 集成目标全绿 | 同上 | 4.8s+ | |
| 36 示例 av 矩阵（两引擎各一遍，隔离空目录） | 一致 1/36（修前、G1 后、G1+G2 后三次） | — | ~1–2m/次 | 分布变化见§5 |
| 主检出基线复放 `p969_t02_console_lane_grants_and_capture` | 红 | 暖 | 0.05s | 969 既有基线红 |

直接 nextest 的 35 红归因：`::performance::*` 5（裁定不在常规集合）；需准备车道的工具/提供者 20（py_lane 7、c_provider 8、import_fixture 5："prepared provider closure missing"）；基线红 8（以 master 语法文件复放同红：语法 ID 守卫 2、p1072、packages_reject_private_access、age_package_legacy_list、p1100/p1101、p107_chart）；负载抖动 2（v02_d06、bstr_1064 隔离重放 PASS）。局限：基线复放只回退了语法文件，我的 infer/resolve/投影改动仍在位——这 8 例的断言内容（语法 ID、AGE widget 类型、多段路径拒绝码）与返回/循环逻辑无交集，据内容判定。

新增永久用例：`p984_shell_dialect.rs` 9 例（裸 return 提前退出/独占一行/与带值混用具名冲突/声明结果类型时具名不符/带值 return 不变/脚本顶层拒绝/while 与 for <条件> 等价/逐轮重判/循环内裸 return 离环）；`scalar_source.rs` 2 例（scalar 面仍拒 while、for <条件> 不变）。全部 ≤0.15s。

### 2026-11-17 CONFIG-ACE-B规划交接（r11；非实施验收）

stage: new/revision | outcome: pass（规划合同预检） | 本轮用户仅授权补承接/设计/接口/验收及排程；未work/建树/运行测试/探针/构建/合入/归档/派agent。GAP-982-CONFIG-ACE由982原B-CONFIG两仓端到端承接，能力本身保持未实现；本包按§5–8现任务生产或接收，不新增Plan/任务，不改已验A收据。下一步须未来实施指令，982先B-CONFIG-I全链前探/接口与原输入冻结，再V→独立R→正式phase交接；其他owner按所用正式来源接。

取材和静态核验：7计划123原任务ID/顺序/勾选与状态/进度保留，语义revision各增1；仅982补已交967/979直接基础依赖。9个配置判别Case/4个能力AC、typed接口/值语义/预算/生命周期/原用例映射与Spec候选已列；24节点30边阶段图无环，新增本地链接可达，18份源码/Spec/归档/计数器身份不变，目标文档git diff --check通过。旧无owner快照/route C/执行回执作历史保留，不把规划PASS当真实能力或独立产品review。M2A-08 r29/95c7fbad8冻结不变。

stage: goal | plan_id: PLAN-984 | plan_revision: r10 | round: 2 | from: user(缓存清理指令) | to: waiting(M2A-08) | status: executing | outcome: pass(中间产物清理) | 记录: 应用户指令清理 B 期等待期间的构建中间产物（2026-10-31 裁定：target 树不回收暂存、可再生）——删除 `.wt/lang-984/auto-lang/target`(13G) + `experimental/ace/target`(7.9G) + `plan-artifacts/plan-984/embed-consumer/target`(3.7G)，共释放约 24.6G；删除前核无进程占用 984 目录。**保留**：worktree 源树/分支（B期同树续行，开工需冷重建）、scope 内 consumer 源+assets+冻结脚本+全部收据日志（durable 证据）、sdk-legs 样例(198K)。B 期仍阻塞于 M2A-08（985 A批）；resync 后 B 开工首步=重建（consumer `cargo build` + `ac-build` dev 构建）。

stage: merge | phase fold（A切片；plan 保持 executing，同树保留至B——不归档/不清理/plan-artifacts 在途保留） | PLAN-984 | r10 | outcome: pass (phase) | prepared: 审查基线=phase pass f35c318b1（range-diff 全等重写映射 f35c318b1→f77d87722）+ canonical spec=m2-os-apps.md（A切片段，40行，随交付提交入库） | landed: rebase 到 master tip 30a42bee8（他会话 docs 前移，零代码触面）后主检出 `--ff-only`，**delivery=f77d87722**；rebase 后冒烟 p984_embed 4/4 PASS 0.129s；master tip=delivery ✓ | canonical_verified: `docs/specs/ace-migration/m2-os-apps.md` @f77d87722，sha256前16 `6347d528dd72e3c3`；无 legacy ledger 写；specs.json 未触碰 | archived: N/A（phase——B期未完不归档） | cleaned: N/A（phase——worktree/分支保留：`.wt/lang-984/{auto-lang@plan-984-dev, auto-ui@detached}` 至B；scope `plan-artifacts/plan-984/` 在途保留；登记表刷新顺延至全包 closeout——registry 存在 PLAN-1036 已登记的既有损坏（line 314 截断），fail-closed 不盲修，在途登记以本计划 §5 冻结记录为准） | 批量回归: 不 due（984%5=4≠0；.last-batch-regression last_covered=1064@2026-11-16<48h，其后再无 %5 落地） | next: M2-B 全部任务阻塞于 M2A-08（985 A批未闭）——同目标恢复 B 期即续（resync 后核 A 接口无变化）；985/A 消费本收据时按其自身门核

stage: goal | plan_id: PLAN-984 | plan_revision: r10 | round: 1 | from: work(T-01) | to: merge(phase fold) | status: executing | outcome: pass(A批三任务 work + B-EMBED-R phase pass + A切片落主 f77d87722) | worktree: D:/autostack/.wt/lang-984/auto-lang @ plan-984-dev（保留至B） | commit: f77d87722 (delivery) | next: done（目标"完成计划984/A"达成——A切片已正式合入可消费；B期属 M2-B，不在本目标内，等 M2A-08）

stage: review | review_scope: phase（B-EMBED-R，A切片；整体Plan保持executing） | reviewer: 实施会话内复审（本环境无独立复审上下文——从已提交工件重建结论，不采信执行摘要；该局限随收据记录） | PLAN-984 | r10 | outcome: pass (phase) | worktree: D:/autostack/.wt/lang-984/auto-lang @ plan-984-dev（clean；同组只读兄弟 auto-ui@2f42d661 detached） | reviewed_commit: f35c318b1 | base: master@e85096628 | dependency_revisions: 959/969/970/973/978归档；971-A fold@2f1eed27f；M2A-08未闭（B期阻塞保持，正确未越界）
spec_inputs: m2-facade.md/m2-sessions.md/m2-host.md/m2-build.md/m2-tools.md（969/970/967/978/971-A 已验接口）；SD-01 A切片段=m2-os-apps.md@f35c318b1（40行）
acceptance_results: AC-B-EMBED=pass（仓外consumer原多模块4904=49×100+4、原模块sha16与仓树逐字节同、跨session隔离+Close具名拒、错SDK三负控/权限/坏更新pin/关闭资源逐码独立结果——复审者以**自造异payload**独立复现 m2build.selection.pin 拒绝+完体SDK 49控制）；AC-01=pass（§5冻结记录）；AC-PHASE A切片=pass（B任务零触、M2A-08门遵守、无范围缩减）
reviewer独立执行: p984_embed 4/4 PASS 0.029-0.137s@f35c318b1；新文件零警告（全部为依赖既有警告）；fmt clean；git show stat=恰2新文件355行
findings: 无阻断缺陷。具名澄清2条（非缺陷）：(1) §6 组名"ace-host"实为ace-conformance固定组（971已记录的同名陷阱）——A切片真实受影响组=ace-facade已补跑PASS，冻结记录已如实登记；(2) frontmatter supersedes(replacement-scope-and-evidence.md)=整Plan终态声明，A切片仅落m2-os-apps.md新文件，SD-02分母行更新保持B/CLOSURE期pending（与971 phase fold同形，非遗漏）。fixture对"零dispatch"不重复断言callee_count——该纪律由969 e0_facade既有收据持有（复用边界，如实记录）
pending_closeout_gates: 全包终审=T-05（B期后）；984%5=4≠0、无>48h合并到期 → 本切片phase fold不触发 cargo t all 批量回归
evidence: §5冻结记录+§8三[✅]行+§9 work收据（组并集数字/基线红分诊/计时表）；scope收据 v-groups{,-2,-3,-4}.log+consumer-*.log+sdk-legs-v.log
next: phase fold 合入A切片（rebase master tip→ff-only；plan保持executing；同树保留至B；985/A消费时按其自身门核本收据）

stage: goal | plan_id: PLAN-984 | plan_revision: r10 | round: 2 | from: user(裁定答复) | to: waiting(独立计划交付) | status: executing | outcome: waiting | 记录: 用户裁定（2026-12-02）——①`fn main` 与顶层语句**两者均支持**（修订入口合同）；②shell 脚本**应改 profile 支持动态类型**；若属语言级大任务则**独立立项，984 继续等待**；③其余四批**等 SHELL 裁定落地**。处置：动态类型＝语言级（964 动态域为各自显式前门，language profile 整体为推导式静态类型）→ 独立立项；入口并存与动态类型改同一 Auto 源码车道，并入同一新计划（见§10）。984 保持 executing、同树保留，等待该计划正式落主后续 B-SHELL。 | next: 起草独立计划（auto-plan-new，仅规划）

stage: work | PLAN-984 | r10 | 2026-11-17 | outcome: pass（A批：T-01 + B-EMBED-I + B-EMBED-V；B期不动） | worktree: D:/autostack/.wt/lang-984/auto-lang @ plan-984-dev（基面 master@e85096628；同组只读依赖兄弟 auto-ui@2f42d661 detached） | code_commit: f35c318b1（crates/auto-lang-ace-host/tests/p984_embed.rs + docs/specs/ace-migration/m2-os-apps.md 两新文件，零改动既有源） | scope: D:/autostack/plan-artifacts/plan-984/（embed-consumer + sdk-legs + run-sdk-legs.sh + v-groups*.log/consumer-*.log 收据） | task_ids: T-01, B-EMBED-I, B-EMBED-V | evidence: §5 T-01冻结记录 + §8 三任务[✅]行；组并集/基线红分诊/新用例计时见 B-EMBED-V 行；spec delta m2-os-apps.md（A切片段）树内待fold | dependency_revisions: 959/969/970/973/978 归档；971-A fold@2f1eed27f；M2A-08 未闭→B期阻塞保持 | blockers: M2-B 全部任务前置 M2A-08（985 A批）——按§5阶段合同不启动；本批无未闭缺陷 | next_responsible_role: B-EMBED-R（A切片独立复审，同树停写后进行；pass后 phase fold 合入A切片，同树保留至B）

本轮会话测试模块表（test-discipline 2026-11-14）：

| 测试模块/实际范围 | 结果与执行数 | 准备/构建 | 运行 | 总墙钟 |
|---|---|---|---|---|
| worktree `cargo t integration`（两轮） | 3352/3355×2；2红=master基线既有（cb_web_mime/plan814，主检出复放红证据）；plan707=轮间负载抖动（隔离3/3绿）；首轮plan702=缺组内auto-ui兄弟（补后绿） | 首轮冷编译~10m | 153.9s/121.1s | 含编译~18m |
| worktree `cargo t ace-av` | PASS（组内无FAIL行） | 共享首轮 | — | 15m38s 三组一次调度 |
| worktree `cargo t ace-host`（=ace-conformance 固定组，非本批受影响组） | 155 pass/11 fail/16 skip——11红全为已登记基线债（D-1001-R2×4/D-932-2/1060-R4/R5族） | 共享 | 117.1s | 同上 |
| worktree `cargo t ace-facade`（真实受影响组，含p984_embed） | PASS | 增量~40s | 43.1s | 43.1s |
| 主检出基线复放（cb_web_mime/plan814/plan702×2） | 红/红/绿/绿（判基线归属与兄弟修复） | 暖 | 30.1s最长 | ~6m |
| 仓外 consumer 5 腿（scope 冷构建） | 5/5 PASS（boot 126ms/run-project 277ms/sessions 218ms/deny 791ms/closed 626ms） | scope冷编译~4m（dev） | <2s | ~4m |
| SDK 腿 run-sdk-legs.sh（9腿） | 9/9 PASS（异根重定位49/错SDK三负控/错grant/pin未重钉/完体复跑） | ac-build dev 44.8s | 3s | ~1m |

新增永久用例（ace-host 真实落位=ace-facade 组，nextest 每例独立进程）：p984_embed_host_boots_all_public_faces=0.074s（三公开面单进程组合安装+幂等+真工程跑通）、p984_embed_original_stdlib_modules_run_cross_package=0.201s（原stdlib math/text跨包4904+std::math原身份诊断+恢复）、p984_embed_session_isolation_and_close=0.074s（双会话隔离/关闭具名拒/幸存者不受影响）、p984_embed_permission_refusals_are_named=0.032s（grant/caps/args/input具名拒+合法近邻）。全部≤10s门。

2026-11-16 stage: new/revision | PLAN-984 r9 | 用户明确修订M2目标范围：Godot脚本/场景/工程支持后置，TS/JS保生产消费闭包。新增验证未执行；既有已交证据按其旧范围/身份复用，不能证明新范围检查。原状态与实际已完成任务保留；本记录非产品/独立实现review PASS，不授权实施/清理或恢复目标。

2026-11-12 stage:new / PLAN-984 r8：按963标准补本包具体输入/独立预期、类型与模块职责、旧源/check映射及V-DETAIL-01..04。保原25任务/全部AC与V/依赖/阶段/预算和drafting 0/25；只做文档与源码静态核对，不实施/建树/生成fixture/运行/派agent/合入或发布。已有研究/已归档成果复用，新增草图不冒已有API或产品支持。

2026-11-12 本轮规划静态核验：32份合同原505任务ID/顺序/进度、全部旧AC/V/Spec-delta及原依赖/阶段/预算保留；新增128条V-DETAIL待实施验证，未生成任何测试源码。505处本地引用/围栏/0–10章节/原任务映射核对通过，跨四仓可达222份Plan的显式依赖无缺失/环。只证明规划结构与取材来源，不是旧VM/新ACE运行或独立产品review PASS；959–962归档和963r5未改。

2026-11-11 / stage:new / PLAN-984:r7 / outcome:pass（OS覆盖交接边界可审阅）；blocked（未授权实施、OS064及A接口未交） / next:保持drafting0/25，B-CLOSURE-V按§5先交OS相关正式切片给AG031，其余生态义务不减；原任务/AC/Spec目标保留，无新实现或证书。

2026-11-10 stage=new / r6：直接整理§2与§8当前执行合同，A/B清单分组、最小前置与阶段交接明示，消除旧单阶段总顺序/旧批次数量的冲突。保全部25个原任务ID/原AC、drafting与0进度；未新增实现任务/用例/编号。仅文档核对，未施工/运行产品/独立实现review/阶段fold或归档。

2026-11-09 stage=new / r5：正式按跨M2-A/B拆任务归属、补AC-PHASE/V-PHASE/SD-PHASE，当前0/25；原AC/T及历史记录保留。只做文档静态预检，未施工/跑测试/独立实现review/合入或签阶段。

2026-11-09 r4 / stage:new：复用OS064 r2桌面/Node根AV+A2R及各App真实验收，CLOSURE强化产品证据而不重复OS正文；25任务及全部原AC/V保留，drafting、0/25。OS只依上游实际接口，AGE联合门消费结果、不反向当981开工条件；仅规划、无运行证据，实施handoff仍blocked（未授权/前置未齐）。

规划静态核验：25任务/13AC/7验证行，原ID全保留、无重复、0完成；本包与OS064可达205份跨仓Plan，无缺失引用/依赖环，新链接可解析。OS产品正文/资源仍归OS owner，未运行桌面/构建/产品测试。

2026-11-07 r3：0/25，7批。旧T-02/03/04/08及AC-02/03/06的OS域正文迁OS064 HOST/A01–28/ASSEMBLY；其余分配本批I/V，原T-01/05/06/07保留。仅文档静态检查，未实施；历史0/8不再是当前计数。

2026-11-06第二轮计划复核：r2，新增T-08/AC-06/V-08并修依赖/阶段边界；0/8，未实施。此前0/7记录为历史。stage=new；方案修订已写入，implementation仍待正式前置/有界决定与实施指令；非独立产品复审PASS。


2026-11-06：stage=new，revision=1，outcome=blocked（实施前须依赖正式交付、T-01接口与跨仓执行门冻结，并取得实施指令），next=按路线依赖进入work。文档静态检查另记路线；非产品或独立final review PASS。0/7。


2026-11-11 / planning_validation: pass（仅文档静态预检）。本轮8份新建/修订合同§0–10唯一、119任务/frontmatter/当前AC到任务覆盖一致、全部drafting/0完成；原任务/AC/V保留（UI058仅新增AC-11/V-S08），4份新合同各10任务/9AC/6验证。当前四仓可达221个Plan节点，无缺失引用/依赖环；UI039原活动影子/归档双文件按既有同号身份处理，不新计交付。十九份触达规划/导航的393个本地文件链接可解析，16处旧归档链接已纠正，定向diff空白检查通过；研究Spec、r187的621原表和pipeline研究输入hash保持不变。批次级检查确认979/980/981不反等新增增强/AG031，985/A不反等G2/G3或AG031，984只交OS覆盖切片而不要求AGE等全生态。未构建/运行用例、制作素材、创建实施树/新证书/新canonical、提交/push或打tag；此记录不代实现独立final。

本轮规划静态预检：当前任务ID/总数、原已完成项与状态保持一致；仅977撤出GD/SCENE六项、982撤出GODOT三项，原条目及AC/V留§9历史；0–10章节、代码围栏和本轮新增本地链接已核。归档959、`.next-id`及两份取材canonical Spec的SHA256与读前一致。本记录不代实施/运行或独立产品复审，新增V行仍未执行。

2026-11-16 stage:new/revision | PLAN-984 r10 | outcome:pass（规划可执行合同，非实现/认证PASS） | 25原任务/0完成保留；仅同步A EMBED与B CLOSURE来源边界，OS主责仍OS064 | next:由原owner依新阶段/真实来源接续；本轮只规划，不实施/建树/测试/合入/清理/恢复目标。

本轮规划静态预检：14份计划/设计/路线文档，8份Plan共230个当前任务；仅980新增B-AV-I/V/R三项并按完整W3范围重开原RUST三项，旧AXR0收据保留；981仅核正原SOURCE三项已交的滞后计数。全部原任务ID/其余勾选、各Plan状态与整包依赖列表保留；新增本地链接/锚点15处、章节/表格/元数据计数/验收任务映射及行尾检查通过，A最小→A出口→W1→W2独立交接→W3→OS→候选/安装/退役阶段图16节点18边无环。原GUI/Widgets/Notes-Clock/语言/库/产品义务有具名阶段与原owner，不以延期冒PASS。仅文档预检，未实施/建树/运行测试或窗口/签阶段/合入/清理/恢复目标，未写源码、测试资产、canonical Specs或取号计数器；他会话并发修改不由本轮回退。

## 10. 待澄清事项

### 闭合范围裁定（2026-12-05，OS-064 归档后；未裁定不勾 B-CLOSURE-V/R）

**已核实无争议的部分**：OS-064 的正式交付成立——29 个活跃 App 按声明模式、Node 根 AV+A2R、5 个桌面 `shell/*.at` 的 AV 车道、宿主/证明/异构组合，四道门在保留候选上独立复放全绿；959 非 OS 生态 6 批与 3 个非 manifest 消费者全部有落主收据。

**需要裁定的只有一件事：公共桌面的 A2R 车道与 AC 波次算不算 984 的闭合范围。** 本包 AC-B-CLOSURE 写的是"OS064正式桌面`.at`及Node根AV/A2R……不以旧AV/A2R用语豁免AC"，而 OS-064 实际交付并对独立终审负责的范围是"桌面模块仅 AV、Node 根 AV+A2R"。两者的差额就是 `D-984-08`（A2R 车道 4/5 不可用，其中至少两项是真实缺陷：事件处理器 `Eval` 不在 A2X 计算面；暂存文件名含 `::` 在 Windows 非法；另有模块缓存按 `app::app` 单元名撞车）与 `D-984-09`（AC 波次缺同源运行时库，未执行）。

- (a) **保持原文，差额立项修复**：新开一个 auto-ui 主导的计划修 A2R 桌面车道三项并给候选包配上 `ac_text_runtime.lib`，984 等它落主后收口。范围不缩，但 984 归档要等一个尚未排期的计划。
- (b) **桌面模块多车道移出 984**：984 按 OS-064 的实际验收面闭合（桌面模块 AV + Node 根 AV+A2R），A2R/AC 桌面模块车道连同 `D-984-08/09` 交 986（发行前候选验证）或新计划。984 可以现在走完 V/R/T-05..07，但这是缩减本包验收面，需要明示，并同步改 AC-B-CLOSURE 与 V-B-CLOSURE 的文字。
- (c) **只把 AC 波次移出、A2R 车道留下**：A2R 属 UI-W3 已交付波次，桌面模块跑不通是真实缺口，应先修；AC 的运行时库是发行装配问题，随 986。折中，但两处文字都要改。

**裁定结果（2026-12-05，用户）：取 (c)。** AC 波次交 PLAN-986（`D-984-09` owner 改为 986）；A2R 车道留在本包，由 [PLAN-1249](1249-ace-a2r-desktop-module-lane.md) 修复，落主后本包以新候选复跑 `probe_desktop_lanes.py` 收口 B-CLOSURE-V。28 个 `launch: "ace"` App 取“按声明模式即可”，不逐个探测 AC/A2R。以下为裁定前的选项原文，留作记录。

我的建议是 (c)：`D-984-08` 的三项是可复现的缺陷而不是口径问题，放在"已闭合"的台账里不诚实；AC 运行时库确实属于候选装配。无论选哪项，`D-984-10` 两行交 987、`D-984-03` 交 986 不变。

**附带一个较小的问题**：28 个 `launch: "ace"` App 是否也须逐个探测 AC/A2R 车道。OS-064 只按"各 App 声明模式"验收，本包原文是"每App声明模式/数据/双Host"，字面上不要求三端，我按字面执行、未逐个探测；如要求三端请一并说明。

Godot是否属于本次M2、是否等Godot环境已由用户明确：不属于、不等待。生产TS闭包由原T-01/实际consumer冻结，规范允许的合法构造不得因没Demo而省略；独立TS额外产品面不自动纳入。本轮不要求再次裁定相同目标范围。

未决接口/工具与源码/Spec差额由具体批次I有界决定；当前批次已具名，不再把拆分推迟给总T-01。959新增consumer须追加有owner/原模式/命令/oracle的批次或当地Plan，逐AC迁移后再实施；不可读项保持阻签。后续实施须用户指令，本轮仅规划。

### B期待裁定（2026-12-02，B-SHELL 诊断后；未裁定不继续实现）

**背景**：36 个 ash 原示例脚本在 `av` 车道上当前输出一致 1/36。已闭两项语言缺口（无值
`return`、`while`），余下 35 例全部落在下列需要裁定的边界上。auto-lang 的改动是检查点
提交（未合入），auto-shell 侧同步了规范与用例。

**裁定 1（G3，影响 12 例）——`fn main(){…}` + 顶层 `main()` 惯用法与入口矩阵**。
ACE 的入口矩阵（[source-entry-unit.md](../../specs/auto-ac/source-entry-unit.md)，PLAN-862
冻结合同）规定"声明 main + 顶层语句并存"是具名拒绝 `source.entry-ambiguous`（Auto 面上
实际先报通用 `source.duplicate`）。原示例脚本普遍写 `fn main() { … }

main()`（为了能
用 `return` 提前退出）。可选：
- (a) 修订入口合同：Auto 语言面上两者并存时，顶层语句序列是入口、声明的 `fn main` 是
  普通函数（语义无歧义；需为入口与同名函数定 def id 规则，属 862 合同的规范增量）；
- (b) 合同不动，由 ash 在交给 ACE 前改写脚本（重命名用户的 `main` 及其调用点）——
  宿主侧兼容垫，诊断里会出现改名后的函数名；
- (c) 合同不动、不改写：这些脚本判为 ACE 不接受（缩减 B-SHELL 的原脚本验收面，须明示）。

**裁定 2（G4/G5，影响 12+3 例）——动态方言与静态类型 profile**。失败形态：同一函数里
裸 `return` 与 `return n` 混用（`Int vs Void` 冲突）；无类型参数只接到 Dyn 实参
（"no call site constrains it"）；对 Dyn 值迭代（`for d in system(…).lines()`、
`for d in > ls …`）；`system(i32)` 无重载。这是 shell 脚本的动态类型本性与 language
profile 的推导式静态类型之差，属语言能力设计（964 的动态域是各自显式前门，不在本
车道）。可选：(a) 为 shell 车道设计并实现一个动态类型层（新语言切片，量级远大于本批
三个任务行）；(b) 保持静态类型，把这些形态登记为具名不支持并调整验收口径；(c) 先只做
其中可局部闭合的部分（例如 Dyn 迭代），其余具名挂起。

**裁定 3——其余四批（AI/CODER/CODERS/EDIT）如何推进**。其前置已满足，可开工；但同类
问题预计更大（coder 用 str/env/fs/HTTP/模板，edit 是 AutoUI 多文件 store）。另有两项
登记：`auto-shell/ash-gui/ash-server` 是漏登消费者（980/OS064/`apps.manifest` 零登记，
经 `backend_abi` 被旧宿主 UI 装载），需指定归属批次；auto-coder 主检出带 1246 项生成物
WIP，开工前需其属主处置。

**环境事实（供安排）**：D 盘本轮多次逼近写满（最低 7G），本计划各构建树已清；`cargo t`
的准备清单在根 debug 树被删后失效且重备不自动重建——固定组并集门需在磁盘充裕时重跑。

**裁定结果（2026-12-02，用户）**：裁定 1 取"两者均支持"（修订入口合同，两者并存）；
裁定 2 取"改 profile 支持动态类型"，且"若需语言级大任务则独立立项，984 继续等待"
——判定成立，独立立项 [PLAN-1182](1182-ace-shell-script-dynamic-and-entry.md)（裁定 1 的入口并存并入同一计划：二者改同一 Auto 源码车道；1182 的前置含本计划语言检查点 `0660ba2037` 落主）；
裁定 3 取"等 SHELL 裁定落地"。本计划据此**等待**：不实施、不启动后四批；新计划正式
落主后，以同一目标恢复 B-SHELL-I/V（resync、核语言接口、重跑矩阵与固定组门）。
