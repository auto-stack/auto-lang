---
plan_id: PLAN-986
status: archived
feature_name: 独立发行安装升级与默认切换
author: [Codex]
created_at: 2026-11-06
updated_at: 2026-12-07
plan_revision: 18
current_step: 9
total_steps: 9
depends_on: [PLAN-985, PLAN-982]
supersedes_spec_components: [docs/specs/ace-migration/replacement-scope-and-evidence.md, docs/specs/stdlib/design/assembly-manifest.md]
new_spec_components: [docs/specs/ace-migration/m2-release.md]
touched_goals: [GOAL-002]
---

# [PLAN-986] 独立发行安装升级与默认切换

## 0. 变更摘要

### 2026-12-06 r18 · 将 D-984-09 纳入已落主候选的 FINAL 验收

按用户裁定，985/B 先完成独立复审与候选落主。986 在 T-01 接到该候选的正式落主收据后开启 FINAL，由 T-03 用同一候选执行 OS-064 桌面 `shell/*.at` 五模块的 AC 验证，T-04 按模块汇总并判定 `D-984-09`。r17 的接收记录和 PREP 收据继续保留，债务保持 OPEN。本轮只修订计划，进度仍为 `executing 0/9`。

### 2026-12-06 r17 · 接收 D-984-09（桌面 `shell/*.at` 的 AC 波次）

用户裁定（2026-12-05，PLAN-984 §10）：OS-064 正式桌面五个模块的 AC 车道随候选装配验证，移出 984 闭合范围，由本包在 `V-RELEASE-WAVES` 收口。现状是**未执行**而非失败：`AUTO_UI_ENGINE=ac` 下五模块启动即退出（`ACE_TEXT_RUNTIME_LIB is not set`），缺与候选同源的 `ac_text_runtime.lib`。本条把该债务落到 T-01（冻结同源运行时库）、T-03（正式桌面入口实跑五模块 AC 车道）、T-04（汇总收据）；AC 缺证继续 OPEN，由本包关闭。不新增任务、不改变原 9 任务与 `executing 0/9`，不是 FINAL 前置。

### 2026-12-04 r15 · PREP准备与FINAL最终接管

用户确认现在修订986/987，使发行闭包盘点、工具开发、隔离安装预演和可独立验证的前置修复可提前开展。本包在M2-B内分为**PREP（现在可按实际正式输入推进）**和**FINAL（985/B已审落主候选齐后完成全产品接管）**，合同见§5–8。frontmatter依赖表示整包最终输入，不成为PREP的整包等待门；原9任务、`executing 0/9`及Windows `ash`先行切片保持。本轮仅修订合同，不实施、建树、安装、切换默认或签发新收据。

PREP可独立复审并phase fold交工具/已验产品切片，不能冒FINAL安装认证或整包归档。987审计与隔离试删不等待本包FINAL；987正式退役仍消费本包相应安装结果。旧“接985/B候选后执行”约束FINAL职责，不取消本次明确的PREP入口；原最终范围、反例、用户数据与回滚要求全部保持。

2026-11-19。图形 W2 及实际 AC 域结果由 [1097](archive/1097-ace-ac-autoui-w2-and-age-host.md) 交付。W1 完整范围取 1071 已交子面及其后继完整 AV 收据，W3 取 1074，1068 交三端最终验收。

### 2026-11-19 · AutoMan 安装范围接收

以 985/B 候选与 [982](982-ace-m2-man-gen.md) 的现行合同为准。AutoMan UI 安装与默认验证覆盖 Vue Web 和 A2R/Iced 的实际 Gen/Build/Run；C 产物按 CMake/Ninja 验收。A2Ark/A2Jet 与 IAR/GHS 属用户延期，旧适配只按明确的历史版本行为记录。1073 的 Tauri 按独立产品范围接收。

### 2026-11-19 · 980/981 后继接口

原三波正式证据分别取 [1071](archive/1071-autoui-w1-av.md)及后继 AV 来源/[1097](archive/1097-ace-ac-autoui-w2-and-age-host.md)/[1074](1074-autoui-w3-a2r.md)，Vue/Tauri 和 AGE 产品证据由 [985](985-ace-m2-certification.md) 按新 owner 汇入候选。原安装、数据、升级与发布门继续执行。

2026-11-16 r10：最终M2按AV/AC/A2R完整公共能力一致验收，A2C完整对齐增强；A期AC后延必须在B关闭，收1068正式来源及AAC阶段实证，不要求AAC完整代际签章。原任务/进度保持，只规划。

2026-11-16 r9（当前范围权威）：依用户本轮裁定及[Design55 §5.1](../design/55-ace-m2-complete-language-and-product-replacement.md#51-m2目标范围裁定godot后置ts按生产消费闭包2026-11-16当前优先)，候选SDK/安装/升级/回滚/default与能力清单按本版required目标冻结；Godot未实施不能宣称已支持，新ACE请求不支持目标具名拒绝且无legacy fallback。既有代码/用例不在本轮删除，9任务/进度不变。 本次只修订规划，未实施/测试/合入或恢复目标；新增验收尚未执行。

2026-11-15 r8当前：执行用户Linux先代码后测试及普通math/io/net自有实现裁定，§5/6/7新增当前验收与1063移交规则，优先于旧Linux当期实跑表述；原任务ID/勾选/进度保留，Windows必需验证和全部Linux原分母保留。此次仅修订合同，不实施或运行测试。

2026-11-12 r7：按用户要求以963同等标准补本包具体输入/独立预期、类型与代码职责、旧AutoVM/A2R及真实消费者到ACE验证映射；原任务/AC/V/依赖/预算/阶段与进度保留。本轮只修订规划，不实施/建树/生成fixture/运行产品；旧历史记录不作当前完成证明。

历史修订：2026-11-12 r6当前：纳入默认自有Auto基础标准库/非libc默认provider及长度字符串ABI边界，见§5新增合同。保原任务/阶段/范围，新增AC-NATIVE/V-NATIVE/SD-NATIVE，仍只规划。

历史修订：2026-11-10 r5当前执行版：M2-B。本轮把阶段安排落实到本Plan的开工前置、执行顺序和A/B交接；原任务/AC/范围保留，所有任务仍未执行。以§5的最小接口和§8的分阶段清单为准，不按后文历史轮次的旧总顺序施工。

历史修订：2026-11-09 r4当前：用户正式拆M2为A语言/新库完善、B全产品替换；本包归属**M2-B**，以§5阶段合同为当前启动/验收边界。旧日期范围/义务不删，所有任务仍未执行；仅规划，不授权施工。

历史修订：2026-11-09 r3：按用户要求纳入[Design56：完整FFI与新版标准库](../design/56-ace-m2-ffi-and-native-stdlib.md)的本包义务；当前仍为drafting、0/9，只规划不施工。原任务/AC/历史记录保留，新增任务均在最终work验证与独立review之前。

准备并验证候选预编译ACE/runtime/SDK及新版stdlib/领域包，按平台受支持矩阵验证clean安装、仓外、重定位、升级和独立旧版本回滚。候选安装的所有入口实际装载新版ACE，清除开发树绝对路径与本机缓存依赖。

设计与路线：[Design55](../design/55-ace-m2-complete-language-and-product-replacement.md)、[M2执行路线](../design/strategy/ace-m2-delivery-roadmap.md)。本包是拟议执行合同，非已实现声明。

2026-11-16 r11当前：A最小真实基础后，B先完整UI/Widgets AV→AC→A2R三波，再OS全量；本包消费985/B同版候选及原正式依赖完成安装/升级/回滚/默认切换验证。9原任务/0完成保持，本轮只规划。

## 1. 目标

交付上节完整职责面并保留原源、原已支持行为与真实消费者；禁止用窄profile、typed fixture、emit-only或旧实现fallback冒充产品支持。
非目标：本包之外的新语言设想、AACE自举、任意新平台、无边界全生态桥接。其他包的责任不作为本包完成声明。

## 2. 架构方案

整包最终依赖以frontmatter为准；当前按§5的PREP/FINAL任务级输入选择就绪切片。PREP核M2A-08及所用已审落主能力/产品，不等待1068、OS064、984或985/B整包；FINAL消费985/B正式候选及原required。WIP或分支reviewed不替正式来源。
数据流：原源码/工程输入→统一Schema/CST→共享绑定/query/Checked HIR→AV/AC共享MIR或新A2X provider→中立runtime/领域consumer→实际可观察输出。领域IR不旁路行为verify；缓存不储存信任和宿主授权。

## 3. 技术栈

现有Rust ACE workspace、Auto公共源、共享语法/查询/工件系统及真实目标工具链。跨仓使用同组兄弟worktree与显式SDK身份，不创建junction/symlink。

## 4. 需求分析与背景调查

### r15准备入口与本轮取材

本轮仅授权修订原计划，不新增计划号或自动进入work；后续执行者可按本合同选择PREP，无需再裁定“是否允许提前准备”。读取主线`46b1a8a53a869d70a7c8fe515b35f0bcc0d6d122`，核§9 Windows `ash`先行收据及已有SDK/装配契约。已读实际入口：`experimental/ace/crates/m2-build/tests/sdk_pack.rs`（重定位、缺件/身份拒绝与发布）、`crates/auto-lang-core/src/stdlib_assembly/loader.rs`、`auto-man/scripts/man-install.py`（staging、备份交换与install-manifest）。后者现有legacy SDK输入须列差额，不把现成脚本直接当ACE发行已就绪。

1068维护能力候选，OS064/984维护产品与组合，985维护联合认证；本包只修发行/安装接缝，能力缺口回实际owner，不抢写上游在途树。`ash`按其源码/产物/安装形态和原范围复用，不推定全产品升级/回滚已交。实现及验证在本包唯一组，材料在唯一scope；本次文档工作未创建它们。

本次授权只含设计、路线与相关Plan修订，未含源码/测试实现、生成fixture/SDK、构建、产品运行或merge。阶段依据为用户本轮正式决定；取材当前959冻结分母、TestCase/固定组/ACE源码重放规范及现存owner入口，旧overview的物理路径/别名不覆盖当前Cargo。

用户2026-11-06授权详细调研并重制M2设计/计划，范围包括完整Auto、AutoUI/AGE、标准库、AutoOS及各应用替换；本轮仅规划，不推定实现/部署授权，未指定工期或模型预算。
读取语言HEAD `de2b606aed298df0f0b342c72d209af990d6d4e2`；共享检出存在其他会话文档WIP。现状证据/哈希见Design55，语义来源按Specs优先，代码差额具名，不改canonical Specs伪造现状。引用会话已通过read_thread读取，其936/944旧状态已由当前归档纠正。

实际入口/文件：
- `docs/specs/language-sdk`（本轮确认存在；开工重核符号/版本）。
- `crates/auto-lang/src/lib.rs`（本轮确认存在；开工重核符号/版本）。
- `D:/autostack/auto-man/scripts/man-install.py`（本轮确认存在；开工重核符号/版本）。

外仓路径仅只读调研；跨仓实施前T-01须读取当地AGENTS并由owner确认同组实施路径与实际门禁。工具真实实现归属须按当前模块Spec与源码核定；LSP已由971确认在auto-ui，不能从语言仓残留固定组名推断package归属。

### 2026-11-09 增补调研锚点

依据用户本轮M2范围追加与已读取的标准库引用讨论，读取基线HEAD `b4f1af0be67b91b601345a4284ecd4036cb1a91e`；本轮只读核源码，不宣称现有实现已满足新义务。Design56区分现状与目标；原§4历史快照不覆盖本次范围。

- `docs/specs/language-sdk`（现存入口/规范；开工核真实符号与SHA）。
- `crates/auto-lang-core/src/stdlib_assembly/loader.rs`（现存入口/规范；开工核真实符号与SHA）。

### 2026-11-12 本轮规划取材与授权

用户要求细化其余ACE M2计划，复用已有研究/合同，仍只规划；本轮不创建实施树/集成分支、不执行T-01探针或产品/正式性能测试、不提交/合入/tag/发布、不改canonical Specs或legacy索引。945–948原M1-TAG及各A/B正式来源门均不因本次文档静态取材放行；既有实施证据/暂停/等待由原owner维护。

取材语言主线读取基面 `f9fb3854beb3886338156cfa61d16f7f84893cc9`（不是所有外仓同SHA；各源hash如下，开工重核正式来源）；本包焦点：安装/升级/重定位/正式发行。已读当前规范入口：[docs/specs/ace-migration/replacement-scope-and-evidence.md](../specs/ace-migration/replacement-scope-and-evidence.md)。下列是已核路径/结构的规划取材，不宣称逐符号全审或运行通过；旧函数同名/目录存在/历史组绿都不等于新ACE支持。

- [docs/specs/language-sdk](../specs/language-sdk)：已有独立SDK/冷消费与闭包知识；目录职责已核，确切符号/闭包开工再核

- [auto-man/scripts/man-install.py](../../../auto-man/scripts/man-install.py)：原安装公开入口；读取SHA256前16 `996740624cc608d8`

- [crates/auto-lang-core/src/stdlib_assembly/loader.rs](../../crates/auto-lang-core/src/stdlib_assembly/loader.rs)：安装后runtime/provider身份重验；读取SHA256前16 `0be54327bf6130a2`

### 2026-11-16 用户目标范围修订与取材

用户明确要求从ACE M2去掉Godot转译，并核实a2vue对TS的真实依赖；本轮仅规划，不删除实现/原源/旧用例，不运行测试/安装Godot或创建/恢复实施树/目标，不改canonical Specs或归档959。读取基面`8a686e8d2399f01c3aa91112aa683f141c0a0922`及并行文档WIP。auto-ui代码核实：`ui_gen/ts_adapter.rs` SHA256前16 `84efe1eb8306dc25`（Stmt回退约858行、Expr委托约2458行）、`ui_gen/vue/script.rs`=`8120f939878ed68d`（handler约288/1732行及computed/body约2596行）、`ui_gen/ark_adapter.rs`=`038454e31c87e786`（同类TS委托）；现行`docs/specs/ui/vue-store-generation.md`=`f422fe6df24cc398`。这是静态读取，不是新ACE TS运行证据。

Godot排除粒度是目标/consumer腿；同一旧源的普通Auto语义、AV/A2R/其他required后端义务不能随Godot一起撤掉。规范中旧“全部在用A2X目标”的历史范围由本次用户裁定覆盖，未来实际交付时落对应SD；当前Spec已验事实不伪造。受修改的旧revision范围/矩阵证明仅保历史，未来独立review须绑定当前revision与真正实现提交。

本轮用户授权：仅修订现有980、981、1068、OS064、985–987及相关路线，不新立项、不启动实施。采用A最小真实交付→985/A M2A-08→B完整UI/Widgets的AV→AC→A2R三波→AutoOS全量迁移→候选/安装/退役。读取语言主线aa257fa1425c31fab48bd544cbd116b2fdce7dcd及现有Specs/已交HELLO、AXR0、SOURCE；UI示例真实源在auto-ui/examples/ui，Widgets源在auto-os/widgets-gallery/src/front/{pages,components}，ui-gallery副本需和规范源去重。新增接面/用例/收据仅是合同，不代表已运行。语言/标准库/非图形FFI的既定基础与测试守恒仍保留，不能借UI延期把普通语言必需能力全部后移。

## 5. 详细设计

### r15当前执行合同：PREP与FINAL

| 阶段 | 进入条件 | 原任务及独立交付 | 完成边界 |
|---|---|---|---|
| PREP闭包盘点 | 正式M2A-08及当前已落主能力/产品；缺某产品只阻该行 | T-01列真实二进制、SDK/runtime/provider、标准库/领域包/资源、生成时与运行时工具、来源hash、target/ABI、安装相对路径、数据归属与验证owner | 每行有producer→封包→已安装consumer路径；已证/未知/未交分列，缺口有文件/符号、owner和关闭条件，不冒完整候选 |
| PREP工具与局部产品 | T-01对应行已冻结接缝 | T-02/03复用m2-build/Man链开发封包、校验、隔离安装/升级/回滚工具与永久反例；按已交`ash`及适用SDK/产品预演，T-08/09仅取对应切片 | 工具真实消费声称产物；失败保旧、数据不损及修复后重装各有独立结果。新fixture/命令由任务落实后记录，不虚构现成入口 |
| PREP交接 | 对应work及具名验证齐 | T-05/06按phase独立复审、修复、正式合入，交拟收据`IF-986-PREP`或具名产品切片 | 只声明工具版本、已验产品和FINAL余量；status保持executing，未满足全部义务的原任务不勾，唯一树/scope保留 |
| FINAL接管 | 接到 985 T-06 的同版已审落主候选收据；原产品/组合、SDK及配置required齐 | T-01重绑最终身份；T-02/03补差及 `D-984-09` 桌面 AC 五模块实跑；T-08/09全量安装/升级/回滚/默认；T-04汇总→T-05独立final→T-06/07正式交付清理 | 原V/AC、用户数据与支持范围全部闭合；候选发行交987，无legacy重建终验仍由987承担 |

**提前合入边界。** 工具、具名检查和不改变既定产品行为的发行接缝修复，可在唯一worktree实施，经切片独立复审与受影响验证后phase fold。每次记录源码/工具/产物身份和消费者；上游变更只使实际受影响证据过期。原§9 `ash`默认切换授权和收据保持，PREP不扩成全生态默认切换、不改用户现用安装、不发布正式版本。所有安装/坏包/回滚写入只在本包scope内显式标记的隔离根，不认领或删除未知目录。

**无环与证据复用。** 本包PREP、987 PREP、1068和OS064可按实际接口并行；985/B候选→本包FINAL→987 FINAL不变。本包不反等987最终结果。清单复用现有manifest和计划行，不新建全仓注册系统；`IF-986-PREP`只是拟交接标识，未执行前不存在PASS。FINAL核PREP与候选的源码/工具/产物/读集差额，未变证据具名复用，变动及原未验行必须实跑。

### 接收 985/B 候选验收与安装后复验

T-01 与 T-04 接收 [985/B 最终测试审计](985-ace-m2-certification.md#m2-b-合并前全量测试审计与候选验收)的已审候选，核仓/依赖 SHA、目标/profile、SDK/包清单、实际产物与逐义务结果。T-08/09 继续按原 V-08/V-09 和原安装组合，在仓外干净安装、升级、失败回滚与默认切换后跑真实 CLI、标准库/FFI 及既定产品入口，核实际使用的已安装路径、依赖与结果。选择代表性合法安装，再以错版本构件或缺必需包验证确能拒绝、保旧可启动，修复后首次重新安装/执行正确。原 A2C/A2PY 等目标和平台适用条件跟随已签范围逐行接收。

把候选与安装后身份差集、需补验的检查、真实子终态、冷准备/安装/运行/清理、CPU 时间、峰值内存及异常分别折入原 AC-01…03/06/07 收据。缺数据具名，普通运行依已准备工具，真实发行构建与安装阶段成本另列。能证明同输入、同工具/产物及实际行为的原收据可复用。只对安装、封包或身份变化影响的角色补验，并将未完成的退役后验证交 987。

**D-984-09 接收门。** 本项由 [985/B 候选](985-ace-m2-certification.md#m2-b-合并前全量测试审计与候选验收) 落主后启动，属于 986 FINAL。T-01 用 985 T-06 收据核候选及各仓依赖身份，冻结同源 AC 文本与 in-process 集合运行时、正式桌面源码与工具。T-03 和 T-04 按 §6 `V-RELEASE-WAVES` 的五模块行补齐真实收据。984 的 5/5 AV、5/5 A2R 及旧候选的 AC 结果作为来源记录保留，AC 的同版补证单列归本包。

### 配置求值安装闭包（2026-11-17）

候选安装必须消费[982/B-CONFIG](982-ace-m2-man-gen.md)已审正式IF-982-CONFIG-ACE和985/B配置格结果，沿[设计](../design/ace-config-document-evaluation.md)的V-CFG-RETIRE核已安装SDK/host/profile/值协议、真实pac/am/index/state与args/env/相对根/坏源恢复；无开发树/旧VM/provider仍能实际新AV配置并运行候选工具，缺新桥具名拒绝。

默认切换仍归本包原任务，不在982首次交CONFIG时提前切所有legacy导出。回滚只在明确用户操作/原回滚合同下恢复一个完整旧版本，不是配置报错后自动fallback旧引擎。原安装/数据/三端/OS全部门保留；本包完成不作为982或985交候选的前置。本轮只修订B合同，原9任务/0进度保持。

### 三波与OS之后的发行接收（当前优先）

本包不是A出口或UI任何前波的前置。A只收真实基础和MIN-A，三波/OS完整产品在B；旧完整语言/库/三端最终与用户数据/兼容承诺仍保留。沿原任务逐项接`M2A-08→UI-W1-AV→UI-W2-AC→UI-W3-A2R→OS064/984完整产品→985/B候选`的正式source/Schema/ABI/SDK/平台/应用/独立oracle/实际结果。缺一波、缺App/桌面或错来源只说明候选未齐，不能靠最小A/AXR0/Hello补证。

AV包（源/字节码与runtime）、AC机器码包、A2R生成/编译包明确标backend与构建/运行工具依赖；Rust宿主不代表guest是A2R，A2R exe不能冒AC。安装运行已生成AC/A2R包不隐式拉开发树/rustc；AV运行是否允许源码/运行时按manifest明确，不能以“无编译器”误删AV合法依赖。UI三波日常只当前后端，发行最终在已冻结完整候选/数据样本上验证各自安装/回滚/错误/资源/独立预期。

985/B负责候选能力/产品认证，不能等待本包或后续退役最终结果才交候选。本包消费的是具名已审落主候选结果，而非要求985整个archive/清树先发生；stage身份必须清楚，不能把只reviewed分支当来源。986的安装/默认结果→987退役重建/重装终验，987仍核全部原REP/V06与三端/OS/数据。最终v0.6/M2签章在这些门齐后，任何前波或A均不签正式发行。

### M2-TARGET-SCOPE-20261116：本包当前边界

候选SDK/安装/升级/回滚/default与能力清单按本版required目标冻结；Godot未实施不能宣称已支持，新ACE请求不支持目标具名拒绝且无legacy fallback。既有代码/用例不在本轮删除，9任务/进度不变。 当前目标分类/旧义务去向/发行与退役以Design55 §5.1及本节为准；后文旧“全部目标/不缩分母”仅约束修订后仍required的义务，不重新加入用户明确后置的Godot。归档基线不重写，Godot不记PASS或无理由NA，生产TS不得错误排除。

### M2阶段执行合同（当前优先）

依据[Design55两阶段合同](../design/55-ace-m2-complete-language-and-product-replacement.md#16-m2两阶段正式合同与验证方法2026-11-09当前)；本包=M2-B。当前B内部按r15 PREP/FINAL分别核任务级正式输入。A只允许只读准备；该历史A期限制不禁止M2A-08已交之后的PREP工具开发和切片交付。

| 阶段 | 当前任务归属（保原ID/义务） |
|---|---|
| M2-B | T-01, T-02, T-03, T-04, T-05, T-06, T-07, T-08, T-09 |

本表中的A是完整能力或具名RG-A验证，不是所有产品迁完；B实现须在M2A-08真实通过后开始，T-01仅准备不越过B门。frontmatter仍是整Plan最终依赖并集，局部A按本节/各批最小接口前置启动，不把985全Plan或B消费者整包置为A前置。原每个AC保完整范围，A只关闭其A切片，不能因B未完提前勾整包review/归档。

跨阶段同Plan按已有phase fold规约先独立复核并正式合入A切片，记录repo/SHA/接口与实际测试来源后供985/A消费；同一唯一tree保留/resync至B完成，不能用分支reviewed/WIP当D。公共文件单写；最终归档/清树仍按全包原门执行。本轮未做fold/merge或建树。

语言/库相关case继承旧公开行为义务并补规范/组合/边界/负控，每条按当前规范与独立expected验证，M1有限豁免不自动继承；产品专有全量用例归B，未执行/缺环境不PASS。详见Design55 §16.5，TestCase/固定原生组沿用，不另建tm/全仓调度。AC自举独立后续、非本包或M2硬门。


准备并验证候选预编译ACE/runtime/SDK及新版stdlib/领域包，按平台受支持矩阵验证clean安装、仓外、重定位、升级和独立旧版本回滚。候选安装的所有入口实际装载新版ACE，清除开发树绝对路径与本机缓存依赖。

支持集继承959分母与Design55的完整语言定义；若本包先于分母完成，仅允许静态准备。T-01冻结到符号/语法/consumer，不能把不支持项从范围删掉。新IR节点、provider、领域接面与测试fixture均为拟新增，位置由已核owner下确定，不声称当前存在。

T-01有界前探：用一个最小真实正例、同类型非法近邻和一次失败后恢复串起本包最长producer→consumer路径；先比较最相关的可行实现策略，形成决定与资源/平台适用表后进入实现。不以任意日历或固定语法深度削范围；探针不能闭合则列具体阻塞/修订，不能只交设计宣布完成。
资源所有者：编译session持候选，发布后当前generation持产物；运行/宿主pin保在途，最后owner释放。取消/错误/late结果不得覆盖当前已发布版本。现行预算保持，新增域的计量单位/上限/超限分类在T-01冻结并有边界反例；改变承诺须显式修订。


### 本次复核补充：候选安装升级与用户数据保护（r2）

本包只交隔离候选发行、真实安装/升级/回滚和默认切换验证；旧实现未退役时不得对外宣称v0.6/M2正式发布。消费975/970用户数据兼容合同；正式无legacy发行由987重建签章。

本节由T-08实施并以AC-06/V-08验收，属本包完成条件。既有任务/验收不被替代；需要的新接口由T-01先冻结，T-08依赖T-01及相关T-02/03结果，必须先于最终work验证与独立review完成。

### 2026-11-09 正式M2范围增补（r3，当前合同）

新增FFI/LIB安装闭包专项：消费985候选结果和978包，在支持平台干净仓外环境验证源码导入生成与已生成程序运行两种用户路径，分别给所需toolchain/系统库/动态依赖清单。已生成native不隐式依赖开发树、旧VM或rustc/clang/Python才能运行；生成阶段明确的工具依赖不可伪称不存在。

新库/provider/binding/shim/runtime/ABI版本原子升级并保用户数据，失败可恢复到独立旧版本；退回旧发行物不代表候选内允许legacy fallback。错目标/ABI/provider提前拒绝、缓存重建不恢复旧授权。本包仍只做隔离候选安装与默认切换验证，正式发布在987无legacy重建后。

本包新增T-09/AC-07/V-09同时核Design55 MIX-07：同一公共Auto工程经目标选择、File、Rust解析与C数据库闭合；985交候选组合证据，986/987按各自安装/退役阶段重核，不能用分开的演示程序抵掉组合义务。

本次新增验收/任务如下表映射，详见§6–8；原任务不删除、原非目标中的“本包之外”按本节明确新增范围解释。所有V均为待执行设计，当前不写canonical Specs。

| 任务 | 验收 | 用例 | 本包交付/义务 |
|---|---|---|---|
| T-09 | AC-07 | V-09 | 在干净仓外安装入口验证新库与C/Rust自动导入SDK、预生成native运行、重定位、升级/失败回滚和默认入口；核全ABI/provider/runtime闭包及构建/运行工具清单。 |

### 默认自有标准库与FFI边界（2026-11-12当前）

依据[Design56 §0.2](../design/56-ace-m2-ffi-and-native-stdlib.md#02-默认auto系统库可选ffi与字符串边界2026-11-12当前)。B期干净安装/升级按默认自有库与显式C/Rust外库配置分别运行，核目标provider和实际运行依赖，不从系统旧libc兼容层/开发仓暗补缺失实现；原用户数据与回滚语义保留。

本包验收：缺自有默认provider受控失败且旧业务/数据保留；默认库与显式外库两腿值/长度/错误/释放正确，安装选择与SDK manifest/实际加载身份一致。 原任务T-09承接；不新增实现任务，不以新义务扩大M1/F0或解除945–948的M1-TAG。

### 具体输入、类型/代码设计与旧用例映射（2026-11-12，r7当前）

**具体输入与期望。** 原件[crates/auto-lang/test/cases/ace-m1/src/B01.at](../../crates/auto-lang/test/cases/ace-m1/src/B01.at)（下列节选L1–L1；完整源/模块/资源闭包仍是验收输入，不把截断程序当可运行fixture）：

```auto
fn main() int { return 2 + 3 * 4 }
```

本包所需独立结果：隔离安装后无开发仓/编译工具的适用运行包执行B01=14；跨路径A→B、升级失败保已装旧版，显式旧版回滚后同业务原数据仍可用。 本轮未运行；这些断言是实施目标，不是已观察PASS。

**类型/代码设计。** 985已审候选→978闭包/Man安装recipe→隔离用户根安装/升级→真实CLI/UI/服务/SDK消费→版本/回滚证据。沿已有owner扩展，不因下面的名字另建平行模型/执行器。字段草图为拟设计，不是现存API或可编译声明；等价复用当前类型允许在原有界决定任务冻结，不能改变字段所表达的不变量：

```rust
// Proposed semantic fields; not existing/compiled API.
struct ReleaseManifest { version: VersionId, targets: TargetSet, artifacts: ContentHashSet, runtime_closure: DependencySet, signatures: AbiSet }
struct InstallTransaction { previous: InstallationId, candidate: ReleaseId, state: InstallState }
```

| 实际代码owner | 本包具体职责与改面 |
|---|---|
| [docs/specs/language-sdk](../specs/language-sdk) | 已有独立SDK/冷消费与闭包知识 |
| [auto-man/scripts/man-install.py](../../../auto-man/scripts/man-install.py) | 原安装公开入口 |
| [crates/auto-lang-core/src/stdlib_assembly/loader.rs](../../crates/auto-lang-core/src/stdlib_assembly/loader.rs) | 安装后runtime/provider身份重验 |

**状态、错误与资源。** 坏包/缺库/错target/版本/ABI/旧缓存权限拒且安装原子保旧；无源码/工具环境不偷偷寻开发checkout。 默认自有库与显式FFI包分账，用户数据/路径/配置保，真实升级/独立已发布旧版回滚，不用工作树包冒正式安装。 沿原数值宽度/长度字符串/平台适用性/受管预算，不从Rust/C默认行为猜Auto语义，不以timeout/缺工具冒语言反例。

**旧输入到新检查的映射。**

| 原源码/测试/研究来源 | 保留的公开义务与新ACE验证 | 原期望/证据形态与读取身份 | 新ACE检查映射与原owner任务 |
|---|---|---|---|
| [crates/auto-lang/test/cases/ace-m1/src/B01.at](../../crates/auto-lang/test/cases/ace-m1/src/B01.at) | 隔离用户运行的确定值 | 无邻接expected；沿原loader/合同核，不补假绿；SHA256前16 `b7e5f25e46902be2` | 拟ace.m2.p986.source01：installed-run/upgrade-rollback；负控/资源见V-DETAIL-02/03；原任务 T-02/T-03/T-08/T-09/T-04 |
| [auto-ui/examples/ui/001-helloworld/src/front/app.at](../../../auto-ui/examples/ui/001-helloworld/src/front/app.at) | 实际UI安装consumer，原001不精简 | 无邻接expected；沿原loader/合同核，不补假绿；SHA256前16 `b2763be5178fa040` | 拟ace.m2.p986.source02：installed-run/upgrade-rollback；负控/资源见V-DETAIL-02/03；原任务 T-02/T-03/T-08/T-09/T-04 |
| [crates/auto-lang/test/vm/17_cffi/001_strlen/strlen.at](../../crates/auto-lang/test/vm/17_cffi/001_strlen/strlen.at) | 显式外库声明的动态运行依赖 | 无邻接expected；沿原loader/合同核，不补假绿；SHA256前16 `4af83cfa91c6ba9c` | 拟ace.m2.p986.source03：installed-run/upgrade-rollback；负控/资源见V-DETAIL-02/03；原任务 T-02/T-03/T-08/T-09/T-04 |
| [auto-web/crates/auto-web/tests/member_delivery.rs](../../../auto-web/crates/auto-web/tests/member_delivery.rs) | 真实仓外消费/重定位机制 | Rust断言来源，具体test/check由原测试模块核；SHA256前16 `216007ae9cce55ad` | 原具名test/check或合同规则→V-DETAIL-01..04对应断言；T-01冻结完整ID，不当独立可运行源；原任务 T-02/T-03/T-08/T-09/T-04 |

上表拟ID为可追踪规划键，尚未注册/执行；已有同义case/check优先复用并绑定，不重复累计；原支持域外的新语义先具名裁定。直接复用旧源码/公开行为断言与有效独立expected；旧VM opcode/对象布局、旧A2R生成全文金样保留给旧实现，不照搬为新后端唯一语义oracle。错误期望、空expected、仅parse/emit、句柄/内部显示编码分别登记；已知旧bug与规范冲突具名裁定，不能静默改expected或将全旧行为当新规范。表中hash为本轮读取快照（同轮修订的Plan按最终revision再核），不是永久固定接口；表为已核代表/已有研究入口，不是覆盖上限；沿原完整分母逐条映射，不以几份例子关闭本包全部原义务。

未来永久用例沿现TestCase/ACE worker或当地既有测试owner补充；语言侧可在`crates/auto-lang/test/cases/ace-m2/`以本Plan具名子目录承载，UI/Man/Web/OS真实消费者仍在对应仓既有tests/fixture，不能语言fixture代产品。准确新文件/命令由下列有界决定任务登记，当前不生成源码/测试资产、不另建runner/checker。

**原任务内的决定和交接。** 精确平台/架构/包hash/依赖/安装命令/授权与回滚条件冻结；不在本轮创建发行或移动tag，候选SDK不等正式发布。 必须补齐旧case/test/check ID＋source/hash＋原断言/期望种类→新case/后端/独立oracle→原任务/AC/组合owner；已定部分按本节执行，只有具名未决交原有界决定任务，不再把全部设计留空。不存在等价旧用例的目标/安装/可信来源/性能不变量明确标“无旧同形”，复用现机制并补区分性正反控，不伪造旧覆盖。

本节由原`T-01`冻结来源/未决，`T-02`、`T-03`、`T-08`、`T-09`、`T-04`按各自原owner_stage接实现/验证（纯分析包只审计），对应AC-01/AC-02/AC-03/AC-06/AC-PHASE；原review/merge任务分别核结论与正式落地，不能用规划检查提前勾选。范围外能力回原owner，真实新增依赖须改DAG，不补假的整包反向等待。

### 规范增量

本轮r15只调整执行分期，不改变已交产品能力或提前改写current-state Spec。PREP实际工具/已验切片沿原SD-01如实沉淀，标明适用范围和FINAL欠账；对应AC-PREP-CLOSURE/TOOLS/HANDOFF。完整发行支持仍待原FINAL验证，不以准备收据回填已安装/已支持。

r18 明确 `D-984-09` 的 FINAL 验收。桌面 AC 的实际同版结果交付后沿 `SD-01` 沉淀，关联 `AC-RELEASE-WAVES`。

| delta_id | add/modify/retire | docs/specs target | before/after rule | rationale | acceptance IDs |
|---|---|---|---|---|---|
| SD-CFG-HANDOFF | modify（拟，原owner） | `docs/specs/ace-migration/m2-release.md` | 原候选接收→实际配置新AV来源/宿主与guest边界、错误恢复/原平台，真实交付后才写已支持 | 982生产一次，本包只核实际消费者/安装退役阶段；A收据保留 | AC-CFG-HANDOFF、原AC与最终review |
| SD-01 | add | `docs/specs/ace-migration/m2-release.md`（拟新增；可在review归并真实模块Spec，必须保持可追溯） | 未交付/有限切片→本包实际已验证支持、接口、拒绝及资源边界 | 防计划代现状 | AC-01..03/AC-06 |
| SD-02 | modify | `docs/specs/ace-migration/replacement-scope-and-evidence.md` | 仅口径→关联本包已验证新producer及未闭缺口；不改旧义务 | 替换追踪 | AC-03/05 |
| SD-03 | modify | `docs/specs/stdlib/design/assembly-manifest.md` | 当前有限能力→仅在本包实际验收后沉淀本次新增合同/来源/拒绝与资源边界；不改未交付为已实现 | Design56/本轮用户M2追加 | AC-07 |
| SD-PHASE | add | `docs/specs/ace-migration/m2-release.md`（沿原owner；仅实际交付后沉淀） | 单一M2口径→已验A/B能力/consumer及来源与旧新义务映射；未交B保持pending | 阶段不减原范围 | AC-PHASE |
| SD-NATIVE | add | `docs/specs/ace-migration/m2-release.md`（沿原owner，仅真实交付后沉淀） | 默认实现选择未明→自有Auto/OS默认与显式FFI分账、长度字符串/目标ABI及来源验证 | LIB-M2-07/08 | AC-NATIVE |
| SD-TARGET-SCOPE | modify | `docs/specs/ace-migration/m2-release.md`及`replacement-scope-and-evidence.md`（真实交付后归原owner） | 原全目标并集→按Design55 §5.1的用户范围：Godot后置，生产TS/JS required，范围/证据/发行宣称一致；旧实现与用例保留 | 本轮用户明确裁定，防止旧Godot门残留或误删Vue能力 | AC-01/02/04/05、AC-PHASE；原work/review与范围核对 |
| SD-DETAIL | add | `docs/specs/ace-migration/m2-release.md`（沿原owner，交付后沉淀） | 仅范围→实际已验输入/类型/状态/旧新check映射与限制 | 不以旧emit/规划代能力 | AC-01/AC-02/AC-03/AC-06/AC-PHASE |
### Linux延期与默认自有实现（2026-11-15当前优先）

本包适用范围：**发行候选中标准库的Linux测试与支持标记**。[覆盖设计](../design/stdlib/backend-provider-coverage.md)和[平台设计](../design/stdlib/native-platform-io.md)为共同合同。当前Linux分支继续写代码、保完整fixture/expected，但不执行Linux测试、不从Windows启动WSL/VM或隐式准备Linux runner；按1061隔离入口，环境完善后由[1063](1063-ace-stdlib-linux-deferred-validation.md)专项验证。

本包当前完成门调整为Windows原required门＋Linux实现/完整移交审查；Linux每个原操作/case/check及增量保留backend/provider/target/ABI、源/依赖/输入/oracle/未跑原因，标`deferred-required / NOT_RUN`，明确owner=1063。不能改PASS/NA、删分母或用Windows/emit-only/交叉编译代实际Linux运行；实现与验证状态分开。1063不是本包反向依赖；本包可完成当前排程，不冒Linux已验证。旧1040/1041等归档实际证据保留，变化后的实现不自动继承旧绿。

Windows安装/升级继续原门；Linux标准库实现随候选保留但标未验证，不宣称Linux版已通过认证。不以本条取消非标准库产品/安装原义务；Linux发行支持声明须待1063真实闭合。

AV仍一个执行器，native/C/Rust为显式来源；Windows AV三来源、AC、A2R、A2PY及原A2C等本包原适用门不减。公共Auto算法尽量共享，C/Rust可选实现和目标runtime adapter保留；高级外库显式依赖不代默认Auto库。已完成任务证据保留，剩余work及最终验证/review按本修订核Linux移交；不得把合同修订计作实现进度。非标准库Linux专属项目不由本条自动豁免。

### 当前延期规范增量（待实际交付）

| delta_id | add/modify/retire | docs/specs/... target | before/after rule | rationale | acceptance IDs |
|---|---|---|---|---|---|
| SD-LINUX-PHASE | modify | docs/specs/ace-migration/m2-release.md | Linux当期必跑→代码/完整义务移交1063，verified保持pending；Windows原门不减 | 用户明确排程 | AC-LINUX-PHASE |

### 发行目标与退役闭包的执行边界

T-01冻结本版支持目标manifest及976生产TS/JS闭包；T-03/T-08/T-09核真实安装、默认命令、feature、动态dispatch及转依赖，与985当前范围版本一致。Godot脚本/TSCN/工程目标未交不成为M2必验，也不得出现在“已支持”宣称；新ACE入口请求未支持目标须具名拒绝，不能偷转旧emitter/AutoVM/A2R。

旧Godot源码/fixtures本身可保历史；不能仅搜索到旧文件就判生产可达，也不能只改manifest掩盖实际依赖。若确有保留的独立legacy工具，须逐项登记owner/入口/隔离位置，证实不在M2生产、默认安装或正式发行依赖闭包，不新增本版可用承诺。Godot后置不豁免旧VM/A2R、生产 Vue Web/TS 路径旧 TypeScriptTrans 不可达及全部其他原required退役门。最终范围知识随原SD落Spec，本轮只规划。

### 当前最终三端门

本包在原A/B/安装退役门之外，必须消费985/B与[1068](1068-ace-m2b-three-backend-parity-and-aac-proof.md)的同版三端完整能力证明；A允许的AC差额在最终产物中必须=0。不能以原profile外、native具名拒绝或只有AV/A2R成功签AC通过，也不能由AAC只编过自身子集代全语言/标准库/领域能力。A2C完整对齐增强、缺完整面不阻M2；已有支持/用例/缺口和发布范围如实保留，A2PY标准库等其他required不变。

AAC在M2-B期间逐模块实证、修复回原能力/库owner；本包不等待1054整个Gen2/Gen3签章。Linux仍按1063延期，仅按实际已验平台发布支持声明；原数据、权限/资源、升级/回滚/去legacy与最终重建义务保留。

| delta_id | add/modify/retire | target | before/after rule | rationale | acceptance IDs |
|---|---|---|---|---|---|
| SD-B-PARITY | modify | docs/specs/ace-migration/m2-release.md（原组件） | 原安装/退役门→同版AV/AC/A2R能力差额=0，A2C增强，完整AAC签章独立 | 用户最终目标 | AC-B-PARITY |

| delta_id | add/modify/retire | target | before/after rule | rationale | acceptance IDs |
|---|---|---|---|---|---|
| SD-RELEASE-WAVES | modify | docs/specs/ace-migration/m2-release.md及replacement-scope-and-evidence.md（实际交付） | 发行/退役来源明确A最小、三波、OS候选与各后端包/工具依赖；无环接收，不降最终门 | 用户本轮三波与A最小出口裁定 | AC-RELEASE-WAVES |

## 6. 测试设计

### r15准备切片验证（拟实施）

| ID / 原owner任务 | 实际输入与入口 | 独立预期与负控 | 边界 |
|---|---|---|---|
| V-PREP-CLOSURE / T-01/02 | 已交SDK或`ash`真实来源/产物；沿现有manifest和SDK入口 | 实际加载的runtime/provider/资源与清单一致；缺必需包、错ABI/版本/hash在消费前拒；系统库/构建工具不误算随包文件 | 源扫描不代真实装配闭包 |
| V-PREP-INSTALL / T-02/03、T-08/09切片 | scope内带原数据的隔离旧安装，合法包换根、坏更新/缺件、随后修复重装 | 安装产物身份正确，B01沿原输入返回14或所选产品满足原业务oracle；失败保旧物/用户数据hash且旧入口仍可启动；修复后第一次重装执行正确；开发仓PATH/缓存不可暗补 | 不动现用安装；已有证据按真实形态复用 |
| V-PREP-HANDOFF / T-05/06切片；FINAL T-01/04 | 准备收据的工具/源/产物/适用格与正式候选对账 | 准备收据不得冒985/B或完整安装PASS；变更实际SDK/ABI/provider/源必须使受影响格失效补验，未变证据具名复用 | 全产品原V/AC保留FINAL，不以样例缩分母 |

开工按`scripts/test-groups.toml`核实际职责组，候选`ace-m2-build`及实际触面的`ace-artifacts`/`ace-abi`/`ace-stdlib`；Man/Shell用各仓现有安装和产品入口。只跑受影响完整组及必要消费者，不附每轮全仓、正式性能或GUI全量。新验证先在原owner落实，再记录实际命令。

### V-CFG-HANDOFF（本轮新增接收控制，未执行）

沿[配置设计九行Case](../design/ace-config-document-evaluation.md#6-验证合同与旧用例映射)，在本包所用真实consumer/原测试入口验合法动态值及坏源/错SDK-context/零旧求值/失败保旧/修复下一次read；把route C legacy config冒ACE、只核same_sdk、缺source或仅用静态投影则拒绝。原V全部保留，不新造runner。实际未用配置的域不增加虚假依赖；原平台/ignore/输入规模保持。

### 阶段适用验证（新增合同、未执行）

| Case | AC | 入口 | 独立判据 |
|---|---|---|---|
| V-PHASE | AC-PHASE | T-04及本包原固定组/真实owner入口，按§5阶段表选取 | 该阶段原required义务与新check逐行可追溯；普通源/独立expected、适用后端/平台/错误/资源真实执行；A仅RG指定产品，B全范围。删行/错producer/零选择/缺工具不能过；B-pending不改NA。 |


以下全部未执行；T-01落实具体源码与调用符号，T-02/03创建永久fixture，T-04闭合。原源与独立expected/现行语义裁定为oracle；旧引擎仅作为有版本的调查对照，不能以四端相等掩盖共同bug。

| Case ID | AC/invariant | 输入/区分性断言 | 真实入口与证据 | owner/边界 |
|---|---|---|---|---|
| V-01 | AC-02/03 | 清环境新目录运行脚本/UI/OS/服务 | T-01将本行落实为真实源码/操作序列；T-04运行真实producer/consumer，记录值、trace、资源和诊断，错误路径配合法近邻 | work；本包支持矩阵 |
| V-02 | AC-02/03 | 安装清单hash与装载身份一致 | T-01将本行落实为真实源码/操作序列；T-04运行真实producer/consumer，记录值、trace、资源和诊断，错误路径配合法近邻 | work；本包支持矩阵 |
| V-03 | AC-02/03 | 断电/失败升级不损旧安装 | T-01将本行落实为真实源码/操作序列；T-04运行真实producer/consumer，记录值、trace、资源和诊断，错误路径配合法近邻 | work；本包支持矩阵 |
| V-04 | AC-02/03 | 回滚走独立旧包 | T-01将本行落实为真实源码/操作序列；T-04运行真实producer/consumer，记录值、trace、资源和诊断，错误路径配合法近邻 | work；本包支持矩阵 |
| V-05 | AC-02/03 | 所有入口切换收据齐，不能以源码build成功代安装 | T-01将本行落实为真实源码/操作序列；T-04运行真实producer/consumer，记录值、trace、资源和诊断，错误路径配合法近邻 | work；本包支持矩阵 |

完整职责组拟定：`cargo t integration generated-delivery-controls`（组名已静态核test-groups.toml，未运行）。新包/用例必须由T-04注册进完整职责组；共享IR/语义修改加真实下游四端组，不能只跑前端。外仓产品在T-01记录当地已存在命令与必需环境，未冻结命令前T-02不得开始；不能以语言仓cargo替代UI/Man/OS真实产品验证。AGE按受影响文件/命名case与原单进程条件，全量AG留里程碑。
发现/执行/条件排除、准备/运行/清理/总时分列；零选择/缺工具/timeout/编译失败不是PASS。正式性能与窗口操作错峰，周期全量不变成每计划门。最终提交职责并集沿有效证据核验，不重复全仓。
独立review在同一worktree、实施停写后进行；本轮未派agent、未执行独立产品复审。

### 补充验证

| Case | AC | 区分性输入与预期 | 入口/证据 | owner/边界 |
|---|---|---|---|---|
| V-08 | AC-06 | 升级中断前后旧安装可恢复，用户配置/文档/DB不删不重置；独立旧版回滚可读合法数据或按批准备份恢复；manifest/包hash绑定实际装载。 | 实际公开入口/独立oracle；T-08创建永久fixture并记真实命令，适用四端/产品分别观测 | work/T-08；不扩未批准平台 |

### 2026-11-09 新增验证（待执行）

| Case | AC | 输入与区分性断言 | 入口/证据 | owner/阶段 |
|---|---|---|---|---|
| V-09 | AC-07 | 无开发cache环境运行core/File/外库；首次导入有明确生成工具，预生成native无工具链仍启动。混入旧shim或错ABI在调用前拒，升级中断保旧、回滚数据不丢，恢复无历史授权。 | 本包§4真实owner下新增永久fixture，公共source/worker/实际产品或仓外安装入口；独立expected、资源trace、命令/子终态、身份分别记录 | work/T-09；最终验证汇总 |

新增触面职责组：`cargo t generated-delivery-controls integration stdlib ace-artifacts`，与原§6组按实际修改取必要并集；T-01核真实参数，新增用例接固定组，不减原平台/ignore/压力条件。948若仅文档审计则只做目标静态检查，真实探针沿原指定组；安装/外库工具和外仓产品必须另核真实命令，语言组不替代它们。零选择/未执行/缺环境不充PASS；本轮没有运行这些测试。

### 默认库/外库与字符串验证（新增、未执行）

| Case | AC | 实际入口/输入 | 独立结果 |
|---|---|---|---|
| V-NATIVE | AC-NATIVE | T-09，沿本包既定四端/固定职责组与真实owner入口补永久case；默认provider与显式外库各一腿；源码/符号/链接/运行依赖与NUL边界对照 | 缺自有默认provider受控失败且旧业务/数据保留；默认库与显式外库两腿值/长度/错误/释放正确，安装选择与SDK manifest/实际加载身份一致。 |

### 本轮细化的可区分验证（拟实施；纯分析包只核推理/来源）

| Case ID | AC/原任务 | 输入→入口→独立关闭oracle | 边界/错误近邻 |
|---|---|---|---|
| V-DETAIL-01 | AC-01/AC-02/AC-03/AC-06/AC-PHASE；T-02/T-03/T-08/T-09/T-04 | 隔离安装后无开发仓/编译工具的适用运行包执行B01=14；跨路径A→B、升级失败保已装旧版，显式旧版回滚后同业务原数据仍可用。 | 按上述原完整输入/真实consumer验证；原旧检查继续保留，未运行不PASS |
| V-DETAIL-02 | AC-01/AC-02/AC-03/AC-06/AC-PHASE；T-02/T-03/T-08/T-09/T-04 | 坏包/缺库/错target/版本/ABI/旧缓存权限拒且安装原子保旧；无源码/工具环境不偷偷寻开发checkout。 | 配合法相邻输入；infra/timeout/缺工具不充语言负例 |
| V-DETAIL-03 | AC-01/AC-02/AC-03/AC-06/AC-PHASE；T-02/T-03/T-08/T-09/T-04 | 默认自有库与显式FFI包分账，用户数据/路径/配置保，真实升级/独立已发布旧版回滚，不用工作树包冒正式安装。 | 源/ABI/target/配置变化按实际读取失效；失败与修复/关闭各观察，不自报布尔 |
| V-DETAIL-04 | AC-01/AC-02/AC-03/AC-06/AC-PHASE；T-02/T-03/T-08/T-09/T-04 | 按本节旧新表逐原case/check与完整分母对账；新后端/新不变量有独立oracle及原件/来源 | 删必需检查、错candidate/source或仅emit时必须被发现；该包非运行职责不得冒产品PASS |

真实入口沿本Plan原§6/当地owner命令，原固定组/平台/ignore/正式性能/AG定向规则不变；新增fixture只由原实施任务建立。发现/执行/原条件排除、准备/运行/清理、首次红/重放与缺证分列。新表不代原case/check、不新增任务号、不让原review/merge阶段提前通过。

### 当前Linux移交验证（未执行产品测试）

| V / AC | 原任务owner与检查 | 预期与边界 |
|---|---|---|
| V-LINUX-PHASE / AC-LINUX-PHASE | 原能力work任务及最终work验证：逐原Linux操作/case/check/增量核源码分支、完整输入/expected、工具/来源与1063去向；原独立review复核 | 每项有实现与NOT_RUN/1063 owner；删除行、冒PASS/NA、用Windows或仅emit充Linux绿均不能通过移交审查。Windows原完整required组真实执行；当前不启动Linux测试。 |

本节修改旧V-COVERAGE/V-PLATFORM-IO及其他表中Linux“当期实跑”的时序，不改变原独立oracle/规模/错误/资源义务；Linux真实运行在1063关闭。其他环境缺口不套本次延期。

### 当前目标范围验证（拟实施，未运行）

| Case | AC/任务 | 输入→producer→consumer→独立oracle与负控 |
|---|---|---|
| V-TARGET-SCOPE | AC-TARGET-SCOPE；T-01/03/08/09/04 | 当前manifest→冻结构建→干净安装/默认与feature入口→真实consumer；核生产TS/JS成功与旧emitter不可达，未支持GD/TSCN请求具名拒绝。遗留源码存在且隔离不单独判红；伪造支持宣称、manifest排除但默认dispatch仍进旧链、借Godot后置保留旧VM/A2R或Vue旧TS emitter均须失败；全部其他required安装/回滚/退役验证仍运行。 |

| V / AC | 原owner/输入 | 独立预期与边界 |
|---|---|---|
| V-B-PARITY / AC-B-PARITY | 原能力work/最终work验证及独立review：同版安装/退役候选，AC留一项A后延而AAC或AV/A2R已绿；再补齐三端；A2C未全齐 | 前者拒签最终M2，三端及其他required齐才可收；A2C缺完整面不单独阻门，来源/布局/资源/恢复必须真实。 |

### 三波/OS最终来源控制（拟议，未执行）

| V / 原owner | 判别输入与独立关闭 |
|---|---|
| V-RELEASE-WAVES / T-01/03/04、T-09 | 完整同版三波/OS/985候选及AV/AC/A2R包，核真实安装/运行/身份与独立业务/数据；删一波/一App、旧来源、A2R冒AC或最小Hello冒全UI须拒。前两波不被迫测试本包。 |
| V-RELEASE-WAVES / FINAL T-01/03/04 · D-984-09 | 985/B 候选已审落主后，用同版 SDK/桌面工具及 `ac_text_runtime.lib`、`ace_collections_runtime.lib` 的 in-process 构建走 OS-064 隔离桌面入口。`shell.at`、`desktop.at`、`switcher.at`、`notification_center.at`、`dashboard.at` 各自留下真实 AC 证据。五行逐项通过才关闭；失败、缺构建或证据身份不符继续记未闭，附首错及修复 owner。 |
| V-RELEASE-RESTORE / T-08/09、T-04 | 原升级失败/回滚/旧数据与无旧链重建规则不变；所选包缺依赖/错ABI拒并保持可恢复状态，修复后再真实消费。只用dev树/旧binary/父exit0不通过。 |

**D-984-09 执行入口与判据（待执行）。** 以 `auto-os/scripts/tests/test_v_shell_age.py` 的隔离模块构建和 `auto-ui-tool.exe --internal-vm-exec-ace <桌面模块>` 为准。使用 `AUTO_UI_ENGINE=ac`，显式绑定同版 `ACE_TEXT_RUNTIME_LIB`、`ACE_COLLECTIONS_RUNTIME_INPROCESS_LIB` 并隔离旧模块缓存。现有脚本覆盖 `shell.at` 与三个 package 模块的 AC，`desktop.at` 现有行仅跑 AV，T-03 用同一入口、同一脚本交互和预期补它的 AC 格。每行记录命令、候选/源码/运行时身份、实际终态及真窗证据；要求退出码 0、证据 `engine=ac`、预期节点、`errors=[]` 和已渲染帧。`shell.at`/`desktop.at` 同时核原脚本触发的派发与状态读回。缺/错同源运行时、旧缓存或替换成 AV/A2R 的结果须使验收不通过。T-04 核五行结果后回填 `D-984-09` 与 `F-01` AC 分项。984 探针的 4 秒存活只用于诊断。既有 Node 根 AV+A2R 端到端复验继续随 T-01/T-03 接收。

984 B-CLOSURE 对账的其余交接行一并在此落账（984 r19 补记；只登记接收，未开工）：`D-984-03`（`ash-gui`/`ash-server` 装后 GUI 冒烟）、UK-11（OS064/HOST 安装图）、UK-12（983 打包）→ 归 T-03/T-04 汇总；关闭条件以债务台账各条为准。

上述由原T-01/03/08/09/04在既有安装/产品/固定组入口补负控，精确命令/版本在T-01核真实工具冻结，不新增虚构runner；独立final仍先于归档。Linux、正式性能与原平台适用性保持，不以Windows证据充Linux认证。

## 7. 验收标准

### r15阶段验收（原最终AC全部保留）

| ID | owner_stage | 完成谓词 | 原任务/验证 |
|---|---|---|---|
| AC-PREP-CLOSURE | work | 真实安装闭包、缺口、修改位置与owner已冻结，已交/未知/未交分列，退役项交987 | T-01 / V-PREP-CLOSURE |
| AC-PREP-TOOLS | work | 正式产品的工具/隔离安装、失败保旧和修复后重装有永久验证，未暗用开发树或切换其他产品默认 | T-02/03、T-08/09切片 / V-PREP-INSTALL |
| AC-PREP-HANDOFF | review / merge（各自职责） | 独立切片复审后正式交来源/适用格及FINAL欠账；最终身份改变精确补验，准备结果不冒全量PASS | T-05/06切片；FINAL T-01/04与原final / V-PREP-HANDOFF |

- [x] **AC-CFG-HANDOFF / work**：§5本包实际配置consumer/阶段的正式来源和V-CFG-HANDOFF闭合，区分宿主AV与目标业务、原A与完整B；不以未交接口/上游状态或peer-equal代真实consumer与独立oracle。原工作任务负责，原final独立复审核验。

| ID | owner_stage | 标准 | 核验 |
|---|---|---|---|
| AC-01 | work | 本包完整支持集、符号/入口/平台/依赖及资源合同冻结，所有unknown有owner且不能漏计 | T-01逐行映射Design55/分母与实际源码 |
| AC-02 | work | §5能力经真实源码/工程入口执行，§6所有正反例满足独立值/效果/资源oracle | T-02..04；每个V行记录真实命令/输入/结果 |
| AC-03 | work | 生产consumer实际接线，无legacy fallback；变化/失败/恢复/权限与旧支持格保持 | T-03/04；源与producer身份及真实dispatch证据 |
| AC-04 | review | 独立核全部AC/V/规范增量、遗漏/延后/workaround、fmt/warning/debug，结论绑定revision/SHA | T-05复审；未闭项不得pass |
| AC-05 | merge | 已验证知识落模块Spec，来源/依赖一致，归档与所有输出路径清理完成 | T-06/07真实收据，不把正确性留到merge |
| AC-06 | work | 候选安装升级与用户数据保护的全部义务完成，V-08有真实结果，无缺项或循环交付 | T-08及最终work验证；原review任务同时审核 |
| AC-07 | work | FFI/LIB安装腿真实可重放，缺文件/错版本明确拒绝，用户数据/旧版本可恢复；不提前签正式M2。 | T-09/V-09；原最终work验证和独立review同时核本项 |
| AC-PHASE | work | §5任务阶段/实际前置及原义务→新检查/独立oracle映射齐；对应阶段required闭合，B开工已核A正式收据，无scope缩减 | V-PHASE、T-04；原独立review复核 |
| AC-NATIVE | work | 缺自有默认provider受控失败且旧业务/数据保留；默认库与显式外库两腿值/长度/错误/释放正确，安装选择与SDK manifest/实际加载身份一致。 | T-09 / V-NATIVE；原独立review核新增义务 |

- [x] **AC-LINUX-PHASE / work**：V-LINUX-PHASE移交审查通过，Linux代码及原完整用例/oracle/增量有1063 owner，状态未冒verified；Windows本包原required验证齐全。当前Linux真实运行不再阻本包完成，未来Linux认证仍由1063承担；原独立review逐项核验。

### 当前目标范围验收

| ID | owner_stage | 标准 | 核验 |
|---|---|---|---|
| AC-TARGET-SCOPE | work | 发行目标宣称、安装/默认/feature/真实dispatch依赖与985当前范围一致；Godot后置未冒支持、未充旧链后门；生产TS及旧VM/A2R退役门保持 | T-01/T-03/T-08/T-09/T-04、V-TARGET-SCOPE；原独立review逐项复核 |

- [x] **AC-B-PARITY / work**：V-B-PARITY关闭；同版三端完整能力正式来源及原安装/退役独立oracle齐，A后延不能留下；AAC实际阶段实证与完整自举签章分开。原work负责、原review核，不新增任务。

| ID | owner_stage | 标准 | 核验 |
|---|---|---|---|
| AC-RELEASE-WAVES | work | 完整三UI波/OS/候选来源与各后端包/构建运行依赖可核，V-RELEASE-WAVES/RESTORE 与全部原安装/数据/退役门齐。最终签收使用完整产品证据。D-984-09 在已审落主候选上五个桌面 AC 模块逐项有通过收据。 | T-01/03/08/09/04，原T-05独立final、T-06/07交付 |

## 8. 执行步骤

当前共9任务，0整项完成；§9已交Windows `ash`切片保留。原任务清单按§5 r15 PREP/FINAL执行，部分交付不勾整项，不新增第二套任务计数；PREP不归档或清唯一树。

### r15下一可执行切片

T-01/PREP现在就绪，不等待1068或OS064整包。某产品行冻结后，T-02/03接工具/安装切片；T-05/06按phase独立审交。T-01最终候选冻结、T-08/09全量安装/默认、T-04和整包final仍等FINAL入口。原任务全部原义务及新增适用条件齐才勾整项，PREP和FINAL收据分列§9。

### M2-B：全产品接管与完整收口

所有实现先核M2A-08及§5 r15相应PREP/FINAL前置；PREP不要求985/B整包已交。只读盘点不充工具/产品执行结果，阶段交付不充最终任务PASS；A接口变化回真实owner并更新受影响证据。

- [x] **T-01｜M2-B｜work｜AC-01**：核依赖与§4路径，完成§5有界全链前探、语义/支持/owner/命令冻结；输出决定摘要入本Plan，不扩大或缩减范围。 按本轮三波/OS来源合同冻结实际候选输入与后端包身份；不将本包反置为A/UI波/OS或985候选前提。D-984-09（FINAL）：从 985 T-06 落主收据重绑候选，同时冻结同源 AC 文本与 in-process 集合运行时和五模块源码身份。

- [x] **T-02｜M2-B｜work｜AC-02**：在§4对应producer实现§5主能力与永久正反例；先共享事实/类型/资源合同，再接实际后端，不创建平行语义分析。 CFG-HANDOFF：落实§5配置接收与V-CFG-HANDOFF/AC-CFG-HANDOFF，按真实所用接口分阶段接，不等待不相干整包。

- [x] **T-03｜M2-B｜work｜AC-02/03**：完成真实consumer、目标/装配/权限/增量/失败恢复接线，保原API行为；每个适用端对独立oracle，不以模型替运行。 核V-RELEASE-WAVES与真实OS/App入口，AV/AC/A2R实际后端不可互冒。D-984-09（FINAL）：T-01 重绑完成后走正式桌面入口，实跑 OS-064 五模块 AC 车道，含 `desktop.at` 补验，按 §6 留逐模块证据。 CFG-HANDOFF：落实§5配置接收与V-CFG-HANDOFF/AC-CFG-HANDOFF，按真实所用接口分阶段接，不等待不相干整包。

- [x] **T-08｜M2-B｜owner_stage: work｜AC-06**：本包只交隔离候选发行、真实安装/升级/回滚和默认切换验证；旧实现未退役时不得对外宣称v0.6/M2正式发布。消费975/970用户数据兼容合同；正式无legacy发行由987重建签章。 验证V-08；已有T-04（945–948为T-05）汇总此证据后才交独立review。

- [x] **T-09｜M2-B｜owner_stage: work｜AC-07/AC-NATIVE**：在干净仓外安装入口验证新库与C/Rust自动导入SDK、预生成native运行、重定位、升级/失败回滚和默认入口；核全ABI/provider/runtime闭包及构建/运行工具清单。 验证V-09，证据汇入原最终work验证。 新增V-NATIVE：B期干净安装/升级按默认自有库与显式C/Rust外库配置分别运行，核目标provider和实际运行依赖，不从系统旧libc兼容层/开发仓暗补缺失实现；原用户数据与回滚语义保留。

- [x] **T-04｜M2-B｜work｜AC-01..03**：运行§6全部V行与完整职责组，记录真实命令、子终态、覆盖及身份；阻塞项具名，不把环境红或未执行改NA。 汇总V-RELEASE-WAVES/RESTORE及全部原门，不用最小A/Hello代最终产品/数据/三端。D-984-09（FINAL）：五模块同版 AC 收据全部通过后关闭 `D-984-09` 并回填 `F-01` AC 分项；未通过的模块保持待证、具名归属。 CFG-HANDOFF：落实§5配置接收与V-CFG-HANDOFF/AC-CFG-HANDOFF，按真实所用接口分阶段接，不等待不相干整包。

- [x] **T-05｜M2-B｜review｜AC-04**：独立复审，逐项核验和遗漏扫描；债务候选写KNOWN-DEBT，in-scope缺陷回同树修复，停止实现并发写入。

- [x] **T-06｜M2-B｜merge｜AC-05**：review pass后核冻结并集与来源，落规范增量、合回、归档，保M1/M2证据分账。

- [x] **T-07｜M2-B｜merge｜AC-05**：命令实际输出逐目录对账；摘要折入Plan，删除统一scope（具名未解决持有除外），刷新retention，wt-guard clean后清树/分支并核最终状态。

B收口：所有B work、原全产品/组合及A证据适用性齐→原全包独立review→正式合入/Spec/归档→输出对账/清理；各批R与全包final分别执行，不能只数批次替原AC。

### 工作位置与材料

唯一实施组`D:/autostack/.wt/lang-986/`，语言树路径`auto-lang`、计划开发分支按`plan-986-dev`；§9已有`auto-shell`先行切片及冻结依赖树，不能沿旧“尚未创建”描述重复建树。开工先核现有注册、owner、分支/冻结身份与WIP，协调后复用；仍供在途消费者使用的冻结树不可擅自变基/转分支，仅阻对应写面，不阻只读盘点。缺失的仓树才按当地流程补到同组，每Plan每仓一树，无链接。本轮未新增或改动这些树；簿记留主检出，实现/构建测试在专属树。

PREP按T-01对应行→T-02工具→T-03产品→T-05/06切片独立审交。FINAL重绑候选后沿T-01/02/03及T-08/09→T-04→T-05/06/07完成。T-07仅整包结束清理；不重复建树或把整包依赖反加为盘点前提。
材料唯一目录 `D:/autostack/plan-artifacts/plan-986/`，开工登记owner/用途/在途；本轮未创建。不可另建attachments/证据仓目录，不留第二套target/SDK副本。


本轮细化交接：原任务ID/阶段/进度保持；T-01须在依赖实现前把本轮具体输入/类型/旧新check与未决来源冻结；T-02/T-03/T-08/T-09/T-04分别落实对应V-DETAIL-01..04与原所有验证。分析/格式/性能/发行包沿各自职责，不把例子复制成另一执行器或新框架。未决改变既有公共语义/预算/来源门则具名修订，不静默缩分母。


## 9. 复审记录

### 2026-12-06 · 桌面锁文件和发行输入 PREP

**根锁落主复验。** AutoMan `master@59f8edd357` 与 AutoOS `main@e201e5a4a0` 已正式快进。原锁的字节备份、工作区对账和 `--locked --offline` 依赖解析结果见 `D:/autostack/plan-artifacts/plan-986/prep/lock-handoff/root-lock-landing.md`。正式来源为 AutoLang `df226395df`、AutoUI `master@deb0d92164`，AutoMan `mpv-widget` 与 `ace-candidate`、AutoOS `ace-min` 三项均通过。AutoUI 工作分支 `fix/av-desktop-run` 启用默认 `ace-vue` 需要配套 AutoMan 锁提交 `a3c901d9d2`，两条依赖图已独立验证，随该 UI 功能进入正式分支时接收。实际桌面重建留给同版候选。

首轮 PREP 在 `lang-986` 的隔离分支提交两份桌面根锁，`desktop.ps1 -Track iced -AceMin -DryRun` 回显三条 `--locked` 构建，三仓对应特性与 AutoMan `ace-candidate` 的锁定离线依赖解析均通过。两仓主检出当时各有 `Cargo.lock` 改动，Git 拒绝首次快进。独立 Core 安装 profile 的锁修复 `3455c7bca2` 单列。首轮收据 `D:/autostack/plan-artifacts/plan-986/prep/lock-handoff/receipt.md`。

1068 七份归档规范哈希和 OS-064 归档来源已核对。`D-984-09` 的桌面五模块 AC 探针需要同一候选源绑定文本与进程内集合静态库，并使用对应的 OS 源。Windows `ash` 隔离安装包哈希匹配历史收据，隔离提交 `47222a44` 未进入 AutoShell `main`，其默认引擎补丁也无等价补丁。复核 `d86b27a9` 和现行 `main` 的 `script_engine_flag` 均显示无参数时使用 `ScriptEngine::AutoVm`。主线默认切换仍待原 owner 交付。发行输入收据 `D:/autostack/plan-artifacts/plan-986/prep/lock-handoff/release-inputs.md`。`IF-986-PREP` 整体交接仍待验，FINAL 等候 985 T-06 签发。

### 2026-12-06 · 明确 D-984-09 的 FINAL 开工与验收（r18）

`stage: new/revision | PLAN-986 r18 | outcome: pass（计划静态核对） | next: 等 985/B 候选已审落主后，从 T-01 重绑候选`。按用户裁定沿 r17 与 984 §10 已确认的归属修订，参照 OS-064 `test_v_shell_age.py` 的实际入口，补明 `desktop.at` 的 AC 验收。未执行运行验证，`D-984-09` 仍 OPEN，原 9 个任务与勾选保持。

### 2026-12-06 · 接收 D-984-09（r17，簿记；未执行）

`stage: work | PLAN-986 r17 | from: user（2026-12-06 裁定：986 接收 D-984-09） | outcome: 接收已登记，任务未开工`。依据 984 §10 的闭合范围裁定，把 OS-064 桌面 `shell/*.at` 的 AC 波次落到 `V-RELEASE-WAVES` 的 T-01/T-03/T-04（见 §6 表行）。现状收据：984 在 PLAN-1249 合入后的候选（auto-lang `a01d7ae5fe` + auto-ui `deb0d921`）上两轮重探，AV 5/5、A2R 5/5 存活，AC 0/5——五模块启动即退出，五行首错均含 `ACE_TEXT_RUNTIME_LIB is not set`。本条只登记，不构成任何 AC 证据；`D-984-09` 保持 OPEN，owner 由"986"具体为上述三条任务。2026-12-06 补记（984 B-CLOSURE-R Should-fix）：① 执行入口须是 OS-064 `test_v_shell_age.py` 的模块构建流程——984 带运行时库再探，1249 之后候选的 AC 车道仍 0/5；② 同批接收 `D-984-03`、UK-11、UK-12 三行交接；③ T-01/T-03 补 Node 根 AV+A2R 在 1249 之后候选上的端到端重跑。

### 2026-12-06 · PREP T-01 闭包盘点与有界前探（work；T-01 整项未勾）

`stage: work | PLAN-986 r16 | outcome: pass（PREP 探针切片；非 FINAL、非整包 PASS） | tree: D:/autostack/.wt/lang-986/auto-lang @ plan-986-dev | base: master 9fe2cf811f | fix: f3da73facc | task_ids: T-01（PREP 盘点）、T-02/03（接缝修复切片） | status 保持 executing 0/9`。

**树与身份**。语言树原为 detached `ea2444287f`（master 祖先、树干净、无其他计划登记引用），切为 `plan-986-dev`@`9fe2cf811f`。组内 `auto-shell`（分支 `codex/shell-986-av-default`@`47222a44`，已随 AutoShell PLAN-086 合入 main `d86b27a9`；该仓现 main `1517dc1`）与 `auto-ai`@`2f60fb88bb6e` 未动。读取面身份：`m2-build/src/driver.rs`=`84270cff924c2899`、`recipe.rs`=`c4fab78de9ee4a6c`、auto-man `scripts/man-install.py`@auto-man master `2077b81`=`2bc3f3ed944f0593`、`stdlib_assembly/loader.rs`=`d850bd6e67560eeb`、`B01.at`=`b7e5f25e46902be2`（与 §5 表一致）。材料唯一 scope `D:/autostack/plan-artifacts/plan-986/prep/`。

**闭包盘点（Windows x64；PREP 输入＝M2A-08 与已落主产品）**

| 行 | producer → 封包 → 已安装 consumer | 分列 | 余量 / owner |
|---|---|---|---|
| AutoShell `ash` | AutoShell 仓（main `1517dc1` 含 086）→ 单文件 `ash-windows-x86_64.exe`（`cargo install --root <隔离根>`）→ `<根>/bin/ash.exe` + 隔离 ASH home | **已证**（本节 2026-12-02 收据、§10 084/086 交接） | 升级/失败回滚/全产品默认未验：T-08/09 FINAL |
| 候选 SDK（Auto 源，AV） | `ac-build sdk`（m2-build）→ `ace-m2-build/sdk-recipe/1` 单根目录（`install-manifest.json`+`sources/`+`targets/`+`providers/`+可选 `stdlib/auto/`）→ `ac-build run --sdk`（进程内 ace-av-core 执行**包内源**） | **已证**（下表探针） | 无安装事务（G-986-02）；宿主身份未绑定（G-986-05）：T-02 |
| 候选 SDK（native / A2R 预编译） | 构建期 `rustc`/`rust-lld` → `targets/<target>/<name>.exe` → 直接起进程，运行期仅 msvc 动态 CRT | **已证**（native 探针；A2R 由 `a2r_project_1116` 永久例覆盖，本次组内通过） | 构建工具身份带本机绝对路径（G-986-04）：T-02 |
| A2C / A2PY | A2C 仅 fileset emit，**无运行 lane**；A2PY 经声明 python 解释器跑 `targets/a2py/a2x_main.py` | A2C **已证为拒绝**（本次修复后具名拒绝）；A2PY 由 `py_project_1107` 永久例覆盖，本次未实跑 | 解释器身份/版本随 manifest 明示：T-02 |
| Man 安装链 | 开发树源码 + debug 构建 → `man-install/1`（profiles core/full/ace-candidate；staging/备份/交换事务、全树 hash 对账、未知非空目录不认领）→ `<install-root>/{auto,auto-ui-tool,sdk/}` | **事务已证**（auto-man 既有 `test_install_transaction`）；**输入未交**：仍是 legacy 源 SDK，`ace-candidate` 为 debug 构建+整棵 ace 源树，不是 985/B 候选产物（G-986-06） | T-02/03 + 985/B；FINAL |
| stdlib 装配 loader | 定位序 `AUTO_STDLIB_ROOT` → `AUTO_DELIVERY_SOURCE_ROOT`/`AUTO_LANG_ROOT`/`AUTO_LANG_CRATE` → exe 旁 `sdk/`（`install-manifest.json` 存在才认） | **已读事实** | 与 recipe 根的相邻探测语义未定义；两 schema 同名 `install-manifest.json`（G-986-07）：T-02 |
| UI 三波 / OS064 / 984 产品 | 1071、1097（已归档）、1074、1068、984 → 985/B 联合候选 | **未在本包盘点**（未知/未交分列由各 owner 维护） | 985/B 候选齐后 FINAL T-01 重绑 |
| 配置求值 | 982 B-CONFIG `IF-982-CONFIG-ACE` | **未交**（owner 982） | AC-CFG-HANDOFF |
| Linux 标准库 | 1063 | deferred-required / NOT_RUN | 1063 |
| Godot 脚本/TSCN | — | 用户后置，不计已支持 | — |

**有界前探**（隔离根，运行 PATH 仅 `C:\Windows\System32;C:\Windows`，`AUTO_*`/`CARGO_TARGET_DIR` 已 unset；`ac-build` debug 构建 1m40s，SHA-256 `5877b2bd6b69…` 为修复前二进制）。正例：B01 原件经 `ac-build sdk --target av` 封包 → 复制到远端兄弟目录 → 删构建根与原包 → `verify` 退出 0 → `run --target av` 退出码 14；av+native 包同样重定位后 `run --target native`=14（`sdk-exe` 派发 1 次，包内无 `autostack` 绝对路径串），构建根删除不影响运行。每次命令 0.04–0.25 s，native 封包 3.9 s。

| 反例 / 恢复 | 结果 |
|---|---|
| 包内多出未声明 `smuggled.dll` | `verify` 与 `run` 均 `m2build.recipe.extra-file`（派发前拒） |
| 声明工件内容被改 / 被删 / 根不存在 | `m2build.recipe.integrity` / `m2build.recipe.missing` |
| 包内源改为返回 99 | `m2build.recipe.integrity`（源 hash 漂移） |
| manifest 改 `threading`、随后重装后旧 manifest 回放 | `m2build.recipe.integrity`（收据 hash 漂移先于兼容检查暴露） |
| 修复：同源重新封包进同根 → 首次 `verify`/`run` | 0 / 14 |
| 干净 PATH 下 `--target av,native` 封包 | `m2build.lane-native`：`spawn rustc --print sysroot: program not found`（构建期工具边界成立；改为构建带工具链、运行干净 PATH 后通过） |
| 修复前 `run --target a2c` 于 av+native 包 | **退出 0 并执行了 native exe**（跨后端派发缺口） |
| 无 provider 包传 `--grant other` | 14（无 selection 时 grant 不参与，属预期） |

**缺口（文件/符号 → owner → 关闭条件）**

| ID | 事实 | owner / 关闭 |
|---|---|---|
| G-986-01（已修） | `M2Build::run_sdk` 预编译臂对 `native|a2r|a2c` 取包内第一个 `targets/*.exe`，native exe 可冒 a2r/a2c。修复 `f3da73facc`：只认 `targets/<请求目标>/`，未封包后端保持 `m2build.run.requires-build-lane`。永久例 `sdk_pack::p986_run_dispatches_only_the_requested_targets_exe`（av+native 包上 a2r/a2c 具名拒、native 仍 14 且恰派发 1 次） | 本切片 |
| G-986-02 | `SdkRecipe::write_to_dir`（recipe.rs）直接写目标根，仅保证 manifest 最后写；无 staging/备份/交换。坏更新中断可留半写根。Man 的 `install_payload` 有事务但只认 `man-install/1` | T-02：隔离根上"坏更新保旧、修复后重装"永久验证（V-PREP-INSTALL） |
| G-986-03 | `build-receipt.json` 含 `wall_ms`，同源两次封包字节不同（收据 `95bdfb12…` → `2f566cad…`），发行身份不可复现 | T-01/T-02 与 978 owner 确认：同输入同工具封包字节一致，或具名裁定 |
| G-986-04 | `build_inputs` 的 linker/rustc identity 把本机绝对路径（`C:\Users\…\.rustup\…\rust-lld.exe`）写进随包 manifest；是来源记录不是依赖，但与"清除绝对路径"要求待裁定 | T-02：脱敏为工具链身份+hash 或具名裁定 |
| G-986-05 | AV 包不含运行时，`run_dependencies` 只记名 `ace-av-core`（`in-process AV executor abc/2`），无宿主二进制 hash 绑定；实际装载身份无法与清单对账（V-02） | T-02 |
| G-986-06 | Man 安装链输入仍是 legacy 源 SDK | T-02/03 + 985/B；FINAL |
| G-986-07 | `man-install/1` 与 `ace-m2-build/sdk-recipe/1` 同名 `install-manifest.json`；loader 的 exe 旁 `sdk/` 探测对 recipe 根的语义未定义 | T-02，与 stdlib_assembly owner |

**验证**。`cargo t ace-m2-build`（本树，首次需 `--prepare-only`）：准备 5m37s，运行 1m41s（墙钟 95.5 s），列 51 / 执行 51 / 通过 51 / 条件排除 0（Linux 腿按裁定由组表达式排除）；Job 峰值约 2.8 GB。格式化后单例复跑 `cargo test -p ace-m2-build --test sdk_pack p986`：冷跑 26.17 s（他会话 nextest 占机时含 native 构建），热跑 1.79 s。rustfmt：本 crate 另有 14 处既有漂移（driver.rs:661/735、receipt.rs、a2r_*/identity_cache），ace-native/core 亦有既有 unused 警告（如 `native/src/lower.rs:1479`），均不在本切片触面，未改。本次未跑：Man/Shell/OS 产品入口、A2PY 实跑、升级/回滚、默认切换——均属 T-08/09 与 FINAL。

**切片独立复审与 phase fold**。独立复审代理（只读）对 `f3da73facc` 结论 PASS、无阻塞项：唯一调用方为 `ac-build` CLI 与本 crate 测试；exe 产出仅 `targets/native/`（`lane_native`）与 `targets/a2r/`（A2R 语言腿）且与 `TargetKind::name()` 一致，a2c 从不产 exe；`rust_project.rs::run_sdk` 与 `receipt.rs::find_a2r_exe` 均按精确键取件，无同类遗漏；新例在修复前必红（`expect_err` 处 panic）。两条提示性备注已在 `58fceb5bba` 落实：被拒后端断言零派发、`docs/specs/ace-migration/m2-build.md` 预编译消费 lane 措辞收紧为"只走该目标自己的 `targets/<target>/`"。合入：master 合并提交 `dbbf1b818e`（merge `plan-986-dev`，仅 3 文件，未 push）。实施树保留并已与 master 同步，供后续 PREP 切片；T-01 整项未勾（FINAL 候选重绑未做），`IF-986-PREP` 整体交接仍未签发。

### 2026-12-06 · PREP T-02 安装事务（work；关闭 G-986-02）

`stage: work | PLAN-986 r16 | outcome: pass（PREP 切片；非 FINAL） | tree: lang-986/auto-lang @ plan-986-dev | fix: 2ae9af2e98 + e97879ead4 | fold: master e9448df467 | task_ids: T-02（切片）、T-03（CLI 接线切片）、T-08/09（V-PREP-INSTALL 切片） | status 保持 executing 0/9`。

**实现**。新增 `experimental/ace/crates/m2-build/src/install.rs`：`install`（新包写到根旁 staging 兄弟目录并 `load_verify` 自检 → 旧根移到 `.<name>.ace-prev` → staging 换入 → 对已安装根复验；任一步失败旧安装回到根位，失败的新包不留驻）、`rollback`（显式换回上一代；无上一代 `m2build.rollback.no-previous`、上一代不复验 `m2build.rollback.previous-invalid`，均不改现状）。非空且非 `ace-m2-build/sdk-recipe/1` 的根、以及根路径是文件，一律 `m2build.install.unmanaged-root` 不认领；根缺失而上一代在位（两次 rename 之间中断）时下一次安装先恢复。`M2Build::install_sdk` 与 CLI `ac-build install --root <安装根> [--build-root]` / `ac-build rollback --sdk <根>` 接线；`build_sdk` 的打包体原样提成内存态 `pack_sdk`（复审逐字节比对一致），就地写语义不变。AV Rust-provider 包走其自身闭包发布，不适用本事务（`m2build.install.rust-lane`）。规范增量已落 `docs/specs/ace-migration/m2-build.md` §1"受管安装事务"。

**验证**。永久例 `crates/m2-build/tests/sdk_install.rs`（`ace.m2.p986.sdk-install`，8 条）：新装可运行；升级保留上一代、回滚换回旧版（14↔17，再回滚再换）；坏包（声明工件缺、未声明文件）拒且旧安装字节不变、修复后首次重装=17；三个中断点（staging 后/旧根移走后/换入后）均旧安装可用、无 staging 残留、修复重装=17；未托管根与外来 schema 根不认领；根路径为文件不认领；崩溃窗口内**失败**的安装先恢复旧根；回滚无上一代/上一代损坏时拒绝且现状不变。`cargo t ace-m2-build`：列 59 / 执行 59 / 通过 59 / 条件排除 0，运行墙钟 72.5 s，Job 峰值约 3.4 GB，8 条新例各 0.73–4.47 s。首次完整组两红后重跑绿：一条是本切片收据路径断言写错（已修），一条是既有 `coverage_lanes` 的 native 腿 11041 ms 撞 10 s 门（他会话占机时序，与本改动无关，重跑通过）。实机走查（隔离根 `prep/probe/tx`，运行 PATH 仅系统目录）：`install`→14，升级→17 且收据指向 `.install.ace-prev`，`rollback`→14，未托管根拒认且原文件未动。

**切片独立复审**（只读代理）结论 PASS-with-notes，已落实：崩溃窗口用例对 `recover()` 原不具区分力（改为在窗口内驱动失败安装并观察恢复）、根路径为文件时原被静默认领、失败包"换出又失败"时原跳过恢复（改为换出不成则删除）、用法文本/多余空格/重复 `read_dir`。未改、记为后续：`failed-*`/`rollback-*` 旁置目录无自动回收；非 Windows 下 Rust-provider 包 `build_sdk` 不再就地写（该 lane 本就 `cfg(windows)`，仓按 2026-11-14 裁定 Windows-only）；`ac-build install` 默认构建根 `%TEMP%\ac-build-install` 跨调用共享，并发安装需各自给 `--build-root`。

**余量**：G-986-03（收据含 `wall_ms`，封包不可复现）、G-986-04（工具链身份带本机绝对路径）、G-986-05（AV 包无宿主二进制身份绑定）、G-986-07（两 schema 同名 manifest 与 loader 探测语义）仍开，归 T-02 后续切片；G-986-06 与全产品升级/回滚/默认切换归 FINAL。

### 2026-12-06 · PREP T-02 包身份切片（work；关闭 G-986-03/04/05）

`stage: work | PLAN-986 r16 | outcome: pass（PREP 切片；非 FINAL） | tree: lang-986/auto-lang @ plan-986-dev | fix: 2a290bf020 + 3c6f5dd2de | fold: master 987de234d3 | task_ids: T-02（切片）、T-04（V-02 对账切片） | status 保持 executing 0/9`。

**实现**。(03) AV 构建收据不再记 `wall_ms`，只记 schema/target/observed/channel。(04) native 的 linker 身份由安装路径改为二进制内容标识 `rust-lld@sha256:<hex>`（每进程读一次），清单各 lane 的自由字符串均无本机路径。(05) 含 AV 目标的包在清单 `host` 字段声明打包进程链接的进程内执行器身份（`ace-av-core` + `av.core-i32/1 abc/<n>`）；`run_sdk` 与 `verify_sdk` 在任何派发前与本进程链接的执行器比对，不同即 `m2build.run.host-mismatch`。该字段为增量字段（`serde(default)`），无该键的旧包照常装载运行；新包在旧 `ac-build` 上也可读。规范增量已落 `docs/specs/ace-migration/m2-build.md` §1"包身份与宿主绑定"。

**验证**。永久例 `crates/m2-build/tests/sdk_identity.rs`（`ace.m2.p986.sdk-identity`，4 条）：两个构建根对同源各封一次，包内每个文件含清单逐字节相同；av+native 包清单所有字符串无盘符路径（`\` 与 `/` 两种形式）、无用户目录，linker 为 64 位 hex 的内容标识；清单声明宿主执行器且 `verify` 报告之，改成另一执行器后 AV 与 native 请求都被 `host-mismatch` 拒、`verify` 同拒，改回后运行=14；去掉 `host` 键的包仍装载并运行。`cargo t ace-m2-build`：列 63 / 执行 63 / 通过 63 / 条件排除 0，运行墙钟 43.2 s，Job 峰值约 3.7 GB；4 条新例 0.32–8.25 s（含 native 冷构建的那条在占机时到过 10.16 s）。

**切片独立复审**（只读代理）结论 PASS-with-notes。确认：`wall_ms` 无任何读者；`rustc_identity` 只取 `rustc --version` 输出、不含 sysroot；`check_host` 在 `load_verify` 之后、Rust-provider 分支之前；crate 内无其他调用方受 `verify` 新拒绝影响；四条用例对各自修复均可区分。已落实的备注：linker hash 每进程只算一次、路径扫描补 `C:/` 形式、上一提交引入的 3 处格式漂移。**如实边界**：宿主比对是"代际级"身份（ABC 版本常量），能挡住包跑在另一 AV 字节码代际的执行器上，不是执行器代码的 hash，也不是防篡改（清单本身不受完整性保护）；native/A2R 包因含已编译 exe，跨进程/跨机的逐字节可复现**未验证**（本次只证 AV 包），留待 FINAL 发行身份冻结时处理。

**仍开**：G-986-07（两 schema 同名 `install-manifest.json`、loader 的 exe 旁 `sdk/` 探测对候选 SDK 根的语义）——改清单文件名或改 loader 探测都动到 stdlib_assembly 既有公开行为，需该 owner 裁定后再做，不在本包单方面改。G-986-06 与全产品升级/回滚/默认切换归 FINAL。

### 2026-12-06 · G-986-07 裁定：清单同名按设计（work；关闭 G-986-07）

`stage: work | PLAN-986 r16 | outcome: pass（PREP 切片） | tree: lang-986/auto-lang @ plan-986-dev | commits: a9043107cf + 131f10cfdc + ed3fcaa2e5 | fold: master 4aa8ce09c4 | task_ids: T-02（切片） | status 保持 executing 0/9`。

**用户裁定（2026-12-06）**：候选 SDK 清单继续叫 `install-manifest.json`，认定按设计，不换名、不改 loader；另裁定本计划文件连同 r15 修订整文件提交。

**核实的事实**（`crates/auto-lang-core/src/stdlib_assembly/loader.rs` `repo_stdlib_root`）：未设 `AUTO_STDLIB_ROOT`/`AUTO_DELIVERY_SOURCE_ROOT`/`AUTO_LANG_ROOT`/`AUTO_LANG_CRATE` 时，可执行文件目录下有 `sdk/` **或** `install-manifest.json` 即认定相邻受管安装（只看存在性，不读内容与 schema），随后固定读 `<exe 目录>/sdk/stdlib/auto`；缺则具名报 `selected SDK stdlib missing`，不回退开发检出或用户目录。978 的 `recipe.rs` 头注释本就写明与该探测合同对齐。两条约束随之写明：候选 SDK 应作为该 `sdk/` 目录安装，而不是把可执行文件放进包根；包内 stdlib 须声明在 `stdlib/auto/` 下——这是约定，m2-build 不强制该前缀。

**实现**。仅一条永久例 `sdk_identity.rs::p986_packed_stdlib_matches_the_loader_probe_layout`：带 stdlib 封包的包在 `stdlib/auto/` 下有该文件、provenance 声明同路径、整包搬移后仍复验并运行=14；不带 stdlib 的包没有 `stdlib/` 目录。规范条目落 `docs/specs/ace-migration/m2-build.md` §1。该对照是**单向**的：ACE 工作区不能依赖 auto-lang-core，loader 侧 `PORTABLE_ROOT` 变更不会使此例变红。`cargo t ace-m2-build`：列 64 / 执行 64 / 通过 64 / 条件排除 0，运行墙钟 55.7 s（首次运行既有 `coverage_lanes` 的 native 段超 10 s 门判红，重跑通过，属占机时序）。

**切片独立复审**（只读代理）PASS-with-notes，已落实：规范措辞改为 loader 的真实几何（触发条件含 `sdk/`、被选路径恒为 `<exe 目录>/sdk`、前缀不强制）；用例改为先收集目录项再改名。

**本切片事故（已纠正）**：替换规范条目时截到了文件末尾，`131f10cfdc` 把 `m2-build.md` 第 2 节起的 111 行一并删除并随 `32628eb8c0` 合入 master。发现于合并统计，随即以 `987de234d3` 版本重建文件、只保留新增条目（`ed3fcaa2e5`，合入 `4aa8ce09c4`）；核对 master 相对 `987de234d3` 该文件仅 +11 行、章节数 11/11 一致。master 历史中 `32628eb8c0` 这一个合并点上的该文件是残缺的，未 push，历史不改写。

**PREP 现状**：G-986-01..05、07 关闭；G-986-06（Man 安装链输入仍是 legacy 源 SDK）与 T-08/09 全量安装、升级、回滚、默认切换、用户数据、T-04–T-07 均属 FINAL，等 985/B 候选；native/A2R 包的跨进程可复现未验证。`IF-986-PREP` 整体交接仍未签发，T-01/T-02 整项未勾。

2026-12-04 `stage: new/revision | PLAN-986 r15 | outcome: pass（规划静态核对，非实现复审或产品PASS） | next: work/T-01（PREP切片）`。用户本轮授权修订提前准备合同；§5新增PREP/FINAL输入、phase交付与合入边界，§6/7各三项V-PREP/AC-PREP挂原任务。原9任务ID/顺序/勾选、状态/0进度/最终depends_on和`ash`历史收据保持；新增检查待实施。本轮未建树、改源码/测试/已验Spec、构建、安装、切默认、合入、归档或签阶段。后续work按本revision核实际输入和唯一组，不重复裁定是否允许准备。

本轮文档校验：两计划共18个原任务ID/顺序/勾选保持，0–10章节及已提交历史收据保留；7项V-PREP、6项AC-PREP及6张新增表逐项对照，变更行5处本地引用可达，6个候选固定组均存在；显式PREP/FINAL图6节点7边无环，目标文件`git diff --check`通过。仅静态合同核对，未执行产品门禁，不签准备切片或FINAL结果。

### 2026-12-02 · Windows `ash` 默认切换先行（T-01、T-03、T-08/09 的产品切片）

用户授权先执行设计 041 的 Windows 安装验收。开工接收 M2A-08（`95c7fbad8`）与 PLAN-984 B-SHELL 已复审合入版本（AutoShell `c302f3c070d5`、AutoLang `ea2444287f32`、AutoAI `2f60fb88bb6e`）。实施树 `D:/autostack/.wt/lang-986/auto-shell`，分支 `codex/shell-986-av-default`。同组 AutoLang、AutoAI 使用上述冻结提交的只读检出。

Windows 发布工作流的资产为单文件 `ash-windows-x86_64.exe`。本切片以 `cargo install --locked --path ash/ash --root <隔离根> --target x86_64-pc-windows-msvc --profile release --bin ash` 安装 CLI，运行时以安装目录的可执行文件和隔离 ASH home 为准。默认脚本入口核 stdin、直接文件和 `-c source`。真实控制台不传任何参数，核启动脚本、导入、提示符、F2、Ctrl+O、跨入口状态和正常退出。两类进程均核 AV 派发及 AutoVM 初始化、注册、派发各为零，同一安装二进制的显式 AutoVM 提供正对照。安装证据归 `D:/autostack/plan-artifacts/plan-986/auto-shell`；985/B 联合候选、其他产品与全部原任务按各自入口验收。

`stage: work | outcome: pass (ash Windows x64 installation slice) | revision: 14 | shell_commit: 47222a44586ec988a673450bffec3ebecd5448e0 | base: c302f3c070d5 | task_ids: T-01, T-03, T-08, T-09 (slice) | spec_candidate: auto-shell/docs/specs/script-runtime.md@ab235eb7d91326c85058156cd22c2e039638bc04`。Windows build 26200、Rust/Cargo 1.98，`--locked --offline`，release 构建、单文件发布形态和隔离目录安装二进制的 SHA-256 一致，均为 `CDEC4C2E7435B3AD8E4363467156E7F1046A04EA48EAE119BD597C03490EAFAE`。安装路径为上述证据目录下的 `windows-install-av/bin/ash.exe`，单文件候选为 `windows-package/ash-windows-x86_64.exe`。按 Cargo 安装清单核来源，运行 PATH 只含安装目录与 Windows 系统目录。Bash 对拍另加 Git 命令目录。

| Windows 安装证据 | 结果 | 执行墙钟 |
|---|---|---:|
| 调用安装二进制的进程探针 | stdin、直接文件、`-c source` 分别输出预期并退出 0，每例 1 次 AV 派发，AutoVM `0 / 0 / 0`。同二进制显式 AutoVM 正对照 `1 / 1 / 1`，切换前源对应基线三条默认入口也各为 `1 / 1 / 1` | 每进程 0.02–0.04 s |
| `ace_script` | 27/27；结构化脚本上同版 AutoVM 正对照 `1 / 1 / 1`，默认 AV `0 / 0 / 0` | 9.42 s，默认脚本用例 0.139 s |
| `ace_repl` | 7/7；无参数从首次生成 `.ashrc` 到正常退出，验证脚本导入、提示符、F2、Ctrl+O 与跨入口变量；8 条 AV 派发，全程 AutoVM `0 / 0 / 0`；显式 AV 与 AutoVM 对照也通过 | 22.22 s，无参数新用例 1.410 s |
| `examples_smoke` 与 `examples_parity` | 1/1 与 4/4 | 2.04 s 与 0.31 s |

两套测试都通过 `ASH_TEST_BIN` 调用同一个已安装 release 文件，复跑前后校验 SHA-256。初轮测试驱动编译 126.39 s，最终复用测试产物准备 0.89 s。初次 release 构建和安装 554.85 s。实际安装包首启定位到 `.ashrc` 注释前缀导致函数存在、提示符却识别失败。修复用会话扫描器识别声明标记，保留回放源码；同一真实首启输入复验通过。修复版增量编译 31.36 s，之前的临时安装文件仍由测试进程占用，随后切到新的隔离安装根，安装 0.83 s。Windows 证据定位见 `windows-package-receipt.json`（SHA-256 `8AB32874BA0F16A7D78F53D653C8FBA95DBE30A6D239FE1BF77A05BBE9567AAD`）、`windows-installed-probe.json`（`6F1C26F15E6115DCCE29D2A0E0031995C8E39D9681986F4DAA8FA86765714409`）和 `windows-final-ace_repl-stderr.log`（`EAE5CCA9C9063A22E78F605DC73C9ED9B183DB4248AA39C3779FE89AC666BA25`）。

本次收据对应 Windows `ash` CLI 安装与默认选路。985/B 联合候选身份、升级/回滚、GUI、其他平台及整包审查继续沿原任务执行。总进度保留 0/9。

2026-12-02 `stage: new/revision`，`outcome: pass`（规划自检）。依据用户授权对接 PLAN-985 r45 最终测试审计，原状态、任务、进度和历史收据保留。新增收据和区分性验证在原任务实施时执行。

### 2026-11-17 CONFIG-ACE-B规划交接（r12；非实施验收）

stage: new/revision | outcome: pass（规划合同预检） | 本轮用户仅授权补承接/设计/接口/验收及排程；未work/建树/运行测试/探针/构建/合入/归档/派agent。GAP-982-CONFIG-ACE由982原B-CONFIG两仓端到端承接，能力本身保持未实现；本包按§5–8现任务生产或接收，不新增Plan/任务，不改已验A收据。下一步须未来实施指令，982先B-CONFIG-I全链前探/接口与原输入冻结，再V→独立R→正式phase交接；其他owner按所用正式来源接。

取材和静态核验：7计划123原任务ID/顺序/勾选与状态/进度保留，语义revision各增1；仅982补已交967/979直接基础依赖。9个配置判别Case/4个能力AC、typed接口/值语义/预算/生命周期/原用例映射与Spec候选已列；24节点30边阶段图无环，新增本地链接可达，18份源码/Spec/归档/计数器身份不变，目标文档git diff --check通过。旧无owner快照/route C/执行回执作历史保留，不把规划PASS当真实能力或独立产品review。M2A-08 r29/95c7fbad8冻结不变。

2026-11-16 M2-PARITY-STAGED 规划静态核验：31份设计/计划779处本地链接有效；20份原计划232项任务的ID/总数保留，新增1067/1068共20项待实施任务。980并行work将12/29推进15/29（B-NATIVE-I/V/R），本轮保留其真实进展，未回退勾选。可达158份Plan无缺失/依赖环；985新增1068仅为B最终依赖，A→AAC/补齐→B收口的任务阶段图无反向整包等待。章节/表格/围栏、git diff --check通过。仅规划检查，不是产品或独立实现review PASS；未改已验Spec/归档历史、未构建或运行Windows/Linux测试、未启动AAC。

2026-11-16 stage:new / r10：追加SD/V/AC-B-PARITY，保原任务与0进度。最终三端门消费1068，A2C完整对齐增强、完整AAC代际签章不强加本包；本轮只规划，无实施或安装/退役验证。

2026-11-16 stage: new/revision | PLAN-986 r9 | 用户明确修订M2目标范围：Godot脚本/场景/工程支持后置，TS/JS保生产消费闭包。新增验证未执行；既有已交证据按其旧范围/身份复用，不能证明新范围检查。原状态与实际已完成任务保留；本记录非产品/独立实现review PASS，不授权实施/清理或恢复目标。

2026-11-15 STD-LINUX-POLICY 静态核验：18份设计/计划717处本地链接有效；11份原计划115项任务的ID/勾选/状态/进度与原依赖保持，974仅T-08正文收紧默认transport来源，另增1063为drafting 0/8。新1063可达139份计划无缺失/环，不为能力建设增加反向依赖；章节、围栏与表格列宽检查通过，git diff --check退出0。仅规划静态结果，非独立实现review或产品PASS；本轮未改产品代码/测试配置、未构建/执行Windows或Linux测试，canonical Specs与归档历史未改。

2026-11-15 stage:new / r8：按用户最新裁定修订Linux验证时序、移交1063与自有普通库边界；不变原任务ID/状态/进度/Windows门，保Linux原分母及独立oracle。原已完成证据不因本条重记通过；未实施或运行测试，规划静态结果另记。

2026-11-12 stage:new / PLAN-986 r7：按963标准补本包具体输入/独立预期、类型与模块职责、旧源/check映射及V-DETAIL-01..04。保原9任务/全部AC与V/依赖/阶段/预算和drafting 0/9；只做文档与源码静态核对，不实施/建树/生成fixture/运行/派agent/合入或发布。已有研究/已归档成果复用，新增草图不冒已有API或产品支持。

2026-11-12 本轮规划静态核验：32份合同原505任务ID/顺序/进度、全部旧AC/V/Spec-delta及原依赖/阶段/预算保留；新增128条V-DETAIL待实施验证，未生成任何测试源码。505处本地引用/围栏/0–10章节/原任务映射核对通过，跨四仓可达222份Plan的显式依赖无缺失/环。只证明规划结构与取材来源，不是旧VM/新ACE运行或独立产品review PASS；959–962归档和963r5未改。

2026-11-12 stage=new / r6：按用户标准库/FFI方向补LIB-M2-07/08本包义务，绑定原任务与新增AC/V/SD；任务ID/总数、原AC与阶段门保留，drafting零进度。只修改规划，未实现/运行/签章或改变M1。

2026-11-10 stage=new / r5：直接整理§2与§8当前执行合同，A/B清单分组、最小前置与阶段交接明示，消除旧单阶段总顺序/旧批次数量的冲突。保全部9个原任务ID/原AC、drafting与0进度；未新增实现任务/用例/编号。仅文档核对，未施工/运行产品/独立实现review/阶段fold或归档。

2026-11-09 stage=new / r4：正式按M2-B拆任务归属、补AC-PHASE/V-PHASE/SD-PHASE，当前0/9；原AC/T及历史记录保留。只做文档静态预检，未施工/跑测试/独立实现review/合入或签阶段。

2026-11-09 r3范围修订：新增T-09..09、AC-07及V-09..09，按Design56正式接M2 FFI/新版标准库责任，0/9。stage=new；仅文档合同与静态预检，非实施授权、产品验证或独立实现复审PASS。旧r1/r2/r3记录为历史。

2026-11-06第二轮计划复核：r2，新增T-08/AC-06/V-08并修依赖/阶段边界；0/8，未实施。此前0/7记录为历史。stage=new；方案修订已写入，implementation仍待正式前置/有界决定与实施指令；非独立产品复审PASS。


2026-11-06：stage=new，revision=1，outcome=blocked（实施前须依赖正式交付、T-01接口与跨仓执行门冻结，并取得实施指令），next=按路线依赖进入work。文档静态检查另记路线；非产品或独立final review PASS。0/7。

本轮规划静态预检：当前任务ID/总数、原已完成项与状态保持一致；仅977撤出GD/SCENE六项、982撤出GODOT三项，原条目及AC/V留§9历史；0–10章节、代码围栏和本轮新增本地链接已核。归档959、`.next-id`及两份取材canonical Spec的SHA256与读前一致。本记录不代实施/运行或独立产品复审，新增V行仍未执行。

2026-11-16 stage:new/revision | PLAN-986 r11 | outcome:pass（规划可执行合同，非实现/认证PASS） | 9原任务/0完成与最终原门保持；明确三波→OS→候选→安装→退役来源与阶段，不新增Plan/安装产物 | next:由原owner依新阶段/真实来源接续；本轮只规划，不实施/建树/测试/合入/清理/恢复目标。

本轮规划静态预检：14份计划/设计/路线文档，8份Plan共230个当前任务；仅980新增B-AV-I/V/R三项并按完整W3范围重开原RUST三项，旧AXR0收据保留；981仅核正原SOURCE三项已交的滞后计数。全部原任务ID/其余勾选、各Plan状态与整包依赖列表保留；新增本地链接/锚点15处、章节/表格/元数据计数/验收任务映射及行尾检查通过，A最小→A出口→W1→W2独立交接→W3→OS→候选/安装/退役阶段图16节点18边无环。原GUI/Widgets/Notes-Clock/语言/库/产品义务有具名阶段与原owner，不以延期冒PASS。仅文档预检，未实施/建树/运行测试或窗口/签阶段/合入/清理/恢复目标，未写源码、测试资产、canonical Specs或取号计数器；他会话并发修改不由本轮回退。

## 10. 待澄清事项

**当前 FINAL 待项。** 985/B T-06 首次交付已审落主候选时，从 T-01 重绑，T-02/03 补差及桌面 AC 补证，T-08/09 执行全量安装、升级、回滚和默认切换，随后走 T-04、独立复审与交付。`D-984-09` 归 986，接候选前只保留待验证记录。

### r15执行就绪与后续决定

PREP入口已经本轮用户确认，不等待985/B或再次确认准备方向；本次仅修订，未来work按T-01核工具/产品实际来源。封包格式复用、安装事务入口和测试落点由T-01/02有界调查决定，等价内部实现无需重复审批。只有真实范围、兼容承诺或预算变更才提出具名决定；未知产品行回原owner并保留FINAL欠账，不阻其他就绪准备切片。FINAL仍须985/B完整候选；不把1068/OS064自报完成替该收据。

Godot是否属于本次M2、是否等Godot环境已由用户明确：不属于、不等待。生产TS闭包由原T-01/实际consumer冻结，规范允许的合法构造不得因没Demo而省略；独立TS额外产品面不自动纳入。本轮不要求再次裁定相同目标范围。

T-01负责未决实现策略/平台provider/真实入口和资源门，缺决定不得进入依赖实现；无需为等价内部实现重复审批。若领域现行Spec与原行为冲突，记录最小输入、双方结果与建议，不私改expected。
本包涉及批量产品/目标时，T-01按独立可验证consumer拆执行批次；若需要多个中等Plan承载，必须在本Plan修订中逐AC迁移到正式后继，保持本包终验责任和分母，不能以一份盘点替全部交付。

### AutoShell PLAN-086 交接（2026-12-04）

- **冻结提交**：AutoShell `d86b27a91b080ce2c7d67ae8e67f7fec3245c8e8`（合入 `main`），AutoLang `bf9512fb7ef894b16426600a160a5788b22aec7d`（合入 `master` `c3c2c9f3e7f80013e6a2f5d9b77ba38b6e32f9ed`）。
- **Linux x64 候选与实装验证**：WSL2 Ubuntu 22.04（`x86_64-unknown-linux-gnu`），独立安装路径 `/home/visus/ash-install-086/bin/ash`（SHA-256 `e1896530f41731e3efad9c4947a04623872ded568cf322d5be0668bfeb743473`）。`ace_repl_linux` 3/3（V-01 文件/stdin 输出 `42`、PTY `source`/提示符/F2/Ctrl+O 共享会话且 `ASH_AUTOVM_TRACE` 为空；V-02 Ctrl+C 回收子进程 PID、`--read-only` 零副作用拒绝；V-03 `--script-engine autovm` 正对照观察到 `initialize`/`register`/`dispatch`）与 `ace_script` 25/25 通过；AutoLang `auto-lang-ace-host --lib` 1/1、`ace-av-core --lib shell_host` 18/18 通过。
- **Windows x64 回归**：`ace_script` 27/27、`ace_repl` 6/6、`auto-lang-ace-host --lib` 1/1、`ace-av-core --lib shell_host` 18/18 通过；`auto-shell --lib` 760/761（唯一失败 `shell::tests::test_auto_expression_execution` 为既有 AutoVM `<obj#4000000>` 基线差异）。
- **适用入口与待验**：Linux/Windows CLI `-s`、`<script>`、REPL 提示符、F2、Ctrl+O 显式 `--script-engine av` 就绪；macOS 缺实机设备，保留为待实机验证。

## 11. 收尾验证与复审记录（2026-12-07 FINAL）

- **独立复审结论**：`VERDICT: approved`（`docs/plans/reports/986-independent-review.md`）；交付报告：`docs/plans/reports/986-delivery.md`；规范沉淀：`docs/specs/ace-migration/m2-release.md`（SHA-256 `25e1fd2d2b645401`）、`replacement-scope-and-evidence.md`、`assembly-manifest.md`。
- **六仓落主（`--ff-only`）**：`auto-lang@8f87f9fd6c`、`auto-man@72f2f0d`、`auto-web@243b9b1`、`auto-musk@aeaabe6`、`auto-shell@7893b93`、`auto-os@7ab9d08`。
- **关键实证摘要**：
  - 986 `auto.exe`（`--features ace-candidate`）SHA-256 `a336a9b0244df849bf0a910b8e504b9c10c75a85af77425f93e89b99d66c70a9`；同源 `ac_text_runtime.lib` `A2E92558...`（1.45s）、`ace_collections_runtime.lib` `41105CDF...`（2.94s）。
  - `test_install_transaction.py` 12/12（0.36s）、`run_t08_e2e.py` 11/11、`run_ac_build_e2e.py` 7/7（System32-only PATH + 无开发树）、`run_step43.py`（`AC-CFG-HANDOFF` 0.212s + `AC-TARGET-SCOPE` 26 Vue 文件 + `godot` `ace.target/deferred`）。
  - `test_v_shell_age.py --strict-shell` 22/22（`D-984-09` 5/5 桌面模块 `ac` 车道）；`auto-shell` `ace_repl` 7/7、`ace_script` 27/27、`examples_parity` 4/4、`examples_smoke` 1/1、`script_engine_selection` 7/7（`D-984-03`）。
  - `ace-abi` `f0_t16_mix07` 2/2（5.42s）；`ace-m2-build` `sdk_identity` 5/5、`sdk_install` 8/8、`sdk_pack` 10/10；固定组 `ace-m2-build`/`ace-artifacts`/`generated-delivery-controls`/`integration` 全 PASS；`master` 上 `obligation_ledger` 8/8 PASS（0.12s，152 landed / 10 pending / 0 inflight）。
- **具名移交**：Linux 标准库验证记为 `deferred-required / NOT_RUN (owner=PLAN-1063)`；`S-25`/`A-11`/`B-10`/`C-08`/`F-15`/`K-02`/`K-03` 与 `C:/Users/zhaop/.auto` 清理、旧链退役及 M2 最终签章移交 `PLAN-987`。
