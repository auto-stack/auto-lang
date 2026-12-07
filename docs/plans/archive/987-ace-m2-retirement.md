---
plan_id: PLAN-987
status: archived
feature_name: 旧AutoVM A2X退役及M2终验
author: [Codex]
created_at: 2026-11-06
updated_at: 2026-12-07
plan_revision: 15
current_step: 9
total_steps: 9
depends_on: [PLAN-986, PLAN-985]
supersedes_spec_components: [docs/specs/ace-migration/replacement-scope-and-evidence.md, docs/specs/stdlib/design/backend-assembly.md, docs/specs/auto-bindgen/project.md]
new_spec_components: [docs/specs/ace-migration/m2-retirement.md]
touched_goals: [GOAL-002]
---

# [PLAN-987] 旧AutoVM A2X退役及M2终验

## 0. 变更摘要

### 2026-12-04 r15 · PREP审计/预演与FINAL正式退役

用户确认现在修订986/987，提前盘清旧引擎依赖、删除范围与实际改动。本包在M2-B内分为**PREP（依赖审计、前置解耦及专属树隔离试删）**和**FINAL（985/B候选与986安装结果齐后正式退役、重建和终验）**，具体见§5–8。frontmatter依赖仍是最终输入，不反加为PREP开工门。原9任务、`drafting 0/9`、全部最终验收及历史收据保持。本轮只修订合同，不实施、建树、删除源码、改默认入口或签阶段。

PREP工具/不改变当前支持行为的解耦可独立复审并phase fold；**隔离试删仅在原唯一树的未交付试验改动中进行，必须还原，不随PREP合入主线**。正式删除旧执行链、移除生产入口/兼容承诺和全范围无legacy声明保留FINAL。旧“接985/986后执行”只约束最终职责，不禁止本次明确的PREP。

2026-11-19。图形 W2 及实际 AC 域结果由 [1097](archive/1097-ace-ac-autoui-w2-and-age-host.md) 交付。W1 完整范围取 1071 已交子面及其后继完整 AV 收据，W3 取 1074，1068 交三端最终验收。

### 2026-11-19 · AutoMan 退役范围接收

按 [982](982-ace-m2-man-gen.md)、985/B 和 986 正式收据覆盖 Vue Web 与 A2R/Iced 的候选产品路径，并按 CMake/Ninja 验新 C 链。A2Ark/A2Jet 与 IAR/GHS 为本版用户延期；保历史适配证据，不纳当前新链正式验收。

### 2026-11-19 · 980/981 后继接口

沿 [985](985-ace-m2-certification.md) 和安装链消费实际后继交付。[1071](archive/1071-autoui-w1-av.md)及后继 AV 来源/[1097](archive/1097-ace-ac-autoui-w2-and-age-host.md)/[1074](1074-autoui-w3-a2r.md) 分别签 UI 三波，985/B 同时核实际 Vue/Tauri、AGE、CLI 和 OS064 的模式覆盖，再按实际职责验旧路径退役。

2026-11-16 r10：最终M2按AV/AC/A2R完整公共能力一致验收，A2C完整对齐增强；A期AC后延必须在B关闭，收1068正式来源及AAC阶段实证，不要求AAC完整代际签章。原任务/进度保持，只规划。

2026-11-16 r9（当前范围权威）：依用户本轮裁定及[Design55 §5.1](../design/55-ace-m2-complete-language-and-product-replacement.md#51-m2目标范围裁定godot后置ts按生产消费闭包2026-11-16当前优先)，不可达/退役核本版生产目标闭包，Godot源码/历史fixtures存在不单独判红；但Godot后置绝不豁免旧VM/A2R以及Vue生产旧TS emitter的不可达门。任何保留legacy工具必须在默认/生产/发行闭包外具名隔离，不承诺新能力，9任务不变。 本次只修订规划，未实施/测试/合入或恢复目标；新增验收尚未执行。

2026-11-15 r8当前：执行用户Linux先代码后测试及普通math/io/net自有实现裁定，§5/6/7新增当前验收与1063移交规则，优先于旧Linux当期实跑表述；原任务ID/勾选/进度保留，Windows必需验证和全部Linux原分母保留。此次仅修订合同，不实施或运行测试。

2026-11-12 r7：按用户要求以963同等标准补本包具体输入/独立预期、类型与代码职责、旧AutoVM/A2R及真实消费者到ACE验证映射；原任务/AC/V/依赖/预算/阶段与进度保留。本轮只修订规划，不实施/建树/生成fixture/运行产品；旧历史记录不作当前完成证明。

历史修订：2026-11-12 r6当前：纳入默认自有Auto基础标准库/非libc默认provider及长度字符串ABI边界，见§5新增合同。保原任务/阶段/范围，新增AC-NATIVE/V-NATIVE/SD-NATIVE，仍只规划。

历史修订：2026-11-10 r5当前执行版：M2-B。本轮把阶段安排落实到本Plan的开工前置、执行顺序和A/B交接；原任务/AC/范围保留，所有任务仍未执行。以§5的最小接口和§8的分阶段清单为准，不按后文历史轮次的旧总顺序施工。

历史修订：2026-11-09 r4当前：用户正式拆M2为A语言/新库完善、B全产品替换；本包归属**M2-B**，以§5阶段合同为当前启动/验收边界。旧日期范围/义务不删，所有任务仍未执行；仅规划，不授权施工。

历史修订：2026-11-09 r3：按用户要求纳入[Design56：完整FFI与新版标准库](../design/56-ace-m2-ffi-and-native-stdlib.md)的本包义务；当前仍为drafting、0/9，只规划不施工。原任务/AC/历史记录保留，新增任务均在最终work验证与独立review之前。

移除旧执行循环/AST emitter与注册/feature/fallback/发行二进制/日常测试反依赖；中立值/渲染器/runtime按真实owner保留。扫描冻结SDK和所有实际输出根；最终REP-01..11及V06-ACE-01..05同时闭合才签M2。

设计与路线：[Design55](../design/55-ace-m2-complete-language-and-product-replacement.md)、[M2执行路线](../design/strategy/ace-m2-delivery-roadmap.md)。本包是拟议执行合同，非已实现声明。

2026-11-16 r11当前：A最小真实基础后，B先完整UI/Widgets AV→AC→A2R三波，再OS全量；本包消费985/B同版候选及原正式依赖完成986结果后的旧链退役、无旧链重建/重装与终验。9原任务/0完成保持，本轮只规划。

## 1. 目标

交付上节完整职责面并保留原源、原已支持行为与真实消费者；禁止用窄profile、typed fixture、emit-only或旧实现fallback冒充产品支持。
非目标：本包之外的新语言设想、AACE自举、任意新平台、无边界全生态桥接。其他包的责任不作为本包完成声明。

## 2. 架构方案

整包最终依赖以frontmatter为准；当前按§5 r15 PREP/FINAL选择任务级输入。PREP核M2A-08及实际已审落主源码/接口，不等待1068、OS064、985/B或986整包；FINAL须接985/B正式候选和986相应完整安装/默认结果。WIP或分支reviewed不替正式来源。
数据流：原源码/工程输入→统一Schema/CST→共享绑定/query/Checked HIR→AV/AC共享MIR或新A2X provider→中立runtime/领域consumer→实际可观察输出。领域IR不旁路行为verify；缓存不储存信任和宿主授权。

## 3. 技术栈

现有Rust ACE workspace、Auto公共源、共享语法/查询/工件系统及真实目标工具链。跨仓使用同组兄弟worktree与显式SDK身份，不创建junction/symlink。

## 4. 需求分析与背景调查

### r15提前审计的取材和owner

本轮仅授权修订计划，不新增计划号或启动实现；后续work可按本合同选择PREP，无需重裁是否允许提前准备。读取主线`46b1a8a53a869d70a7c8fe515b35f0bcc0d6d122`，核`Cargo.toml`仍登记`crates/auto-vm`，`crates/auto-lang-core/src/execution_engine.rs`、`vm/`、`trans/`和`scripts/test-groups.toml`实际存在。`experimental/ace/crates/core/tests/cases/retirement_gate_929.rs`仅覆盖重复parser的既有结构门，不代本包全执行链/发行退役。985维护required与候选；986维护封包/安装；本包沿现有SDK、Cargo、运行分派和安装清单核实际可达性，不另造全仓框架。

1068/OS064等在途owner继续推进其原树；PREP不代其修能力、不删除其在用旧入口。库/类型/渲染器若中立而仍被ACE消费，先明确保留或归位，不能按目录名整片删除。AutoShell的显式历史对照、旧版本独立回滚、延期目标与新版default/all-features/发行/日常测试分列；每条引用由真实生产调用或构建单元证明分类，不把历史文件命中自动判生产阻断。

本次授权只含设计、路线与相关Plan修订，未含源码/测试实现、生成fixture/SDK、构建、产品运行或merge。阶段依据为用户本轮正式决定；取材当前959冻结分母、TestCase/固定组/ACE源码重放规范及现存owner入口，旧overview的物理路径/别名不覆盖当前Cargo。

用户2026-11-06授权详细调研并重制M2设计/计划，范围包括完整Auto、AutoUI/AGE、标准库、AutoOS及各应用替换；本轮仅规划，不推定实现/部署授权，未指定工期或模型预算。
读取语言HEAD `de2b606aed298df0f0b342c72d209af990d6d4e2`；共享检出存在其他会话文档WIP。现状证据/哈希见Design55，语义来源按Specs优先，代码差额具名，不改canonical Specs伪造现状。引用会话已通过read_thread读取，其936/944旧状态已由当前归档纠正。

实际入口/文件：
- `crates/auto-lang-core/src/vm`（本轮确认存在；开工重核符号/版本）。
- `crates/auto-lang-core/src/trans`（本轮确认存在；开工重核符号/版本）。
- `crates/auto-lang-core/src/execution_engine.rs`（本轮确认存在；开工重核符号/版本）。
- `Cargo.toml`（本轮确认存在；开工重核符号/版本）。
- `scripts/test-groups.toml`（本轮确认存在；开工重核符号/版本）。

外仓路径仅只读调研；跨仓实施前T-01须读取当地AGENTS并由owner确认同组实施路径与实际门禁。工具真实实现归属须按当前模块Spec与源码核定；LSP已由971确认在auto-ui，不能从语言仓残留固定组名推断package归属。

### 2026-11-09 增补调研锚点

依据用户本轮M2范围追加与已读取的标准库引用讨论，读取基线HEAD `b4f1af0be67b91b601345a4284ecd4036cb1a91e`；本轮只读核源码，不宣称现有实现已满足新义务。Design56区分现状与目标；原§4历史快照不覆盖本次范围。

- `crates/auto-bindgen/src/manifest.rs`（现存入口/规范；开工核真实符号与SHA）。
- `crates/auto-lang-core/src/stdlib_assembly/loader.rs`（现存入口/规范；开工核真实符号与SHA）。
- `docs/specs/language-sdk`（现存入口/规范；开工核真实符号与SHA）。

### 2026-11-12 本轮规划取材与授权

用户要求细化其余ACE M2计划，复用已有研究/合同，仍只规划；本轮不创建实施树/集成分支、不执行T-01探针或产品/正式性能测试、不提交/合入/tag/发布、不改canonical Specs或legacy索引。945–948原M1-TAG及各A/B正式来源门均不因本次文档静态取材放行；既有实施证据/暂停/等待由原owner维护。

取材语言主线读取基面 `f9fb3854beb3886338156cfa61d16f7f84893cc9`（不是所有外仓同SHA；各源hash如下，开工重核正式来源）；本包焦点：默认接管/旧引擎禁用与移除后重建。已读当前规范入口：[docs/specs/ace-migration/replacement-scope-and-evidence.md](../specs/ace-migration/replacement-scope-and-evidence.md)。下列是已核路径/结构的规划取材，不宣称逐符号全审或运行通过；旧函数同名/目录存在/历史组绿都不等于新ACE支持。

- [crates/auto-lang-core/src/execution_engine.rs](../../crates/auto-lang-core/src/execution_engine.rs)：默认/显式引擎选择与无fallback；读取SHA256前16 `58b059a91253eeee`

- [crates/auto-lang-core/src/vm](../../crates/auto-lang-core/src/vm)：旧执行循环/符号移除边，不按目录名盲删中立库；目录职责已核，确切符号/闭包开工再核

- [crates/auto-lang-core/src/trans](../../crates/auto-lang-core/src/trans)：旧AST emitter边与新provider区别；目录职责已核，确切符号/闭包开工再核

- [scripts/test-groups.toml](../../scripts/test-groups.toml)：日常测试不为对拍重建已退役旧实现；读取SHA256前16 `9169834afc9a7a02`

### 2026-11-16 用户目标范围修订与取材

用户明确要求从ACE M2去掉Godot转译，并核实a2vue对TS的真实依赖；本轮仅规划，不删除实现/原源/旧用例，不运行测试/安装Godot或创建/恢复实施树/目标，不改canonical Specs或归档959。读取基面`8a686e8d2399f01c3aa91112aa683f141c0a0922`及并行文档WIP。auto-ui代码核实：`ui_gen/ts_adapter.rs` SHA256前16 `84efe1eb8306dc25`（Stmt回退约858行、Expr委托约2458行）、`ui_gen/vue/script.rs`=`8120f939878ed68d`（handler约288/1732行及computed/body约2596行）、`ui_gen/ark_adapter.rs`=`038454e31c87e786`（同类TS委托）；现行`docs/specs/ui/vue-store-generation.md`=`f422fe6df24cc398`。这是静态读取，不是新ACE TS运行证据。

Godot排除粒度是目标/consumer腿；同一旧源的普通Auto语义、AV/A2R/其他required后端义务不能随Godot一起撤掉。规范中旧“全部在用A2X目标”的历史范围由本次用户裁定覆盖，未来实际交付时落对应SD；当前Spec已验事实不伪造。受修改的旧revision范围/矩阵证明仅保历史，未来独立review须绑定当前revision与真正实现提交。

本轮用户授权：仅修订现有980、981、1068、OS064、985–987及相关路线，不新立项、不启动实施。采用A最小真实交付→985/A M2A-08→B完整UI/Widgets的AV→AC→A2R三波→AutoOS全量迁移→候选/安装/退役。读取语言主线aa257fa1425c31fab48bd544cbd116b2fdce7dcd及现有Specs/已交HELLO、AXR0、SOURCE；UI示例真实源在auto-ui/examples/ui，Widgets源在auto-os/widgets-gallery/src/front/{pages,components}，ui-gallery副本需和规范源去重。新增接面/用例/收据仅是合同，不代表已运行。语言/标准库/非图形FFI的既定基础与测试守恒仍保留，不能借UI延期把普通语言必需能力全部后移。

## 5. 详细设计

### r15当前执行合同：PREP与FINAL

| 阶段 | 进入条件 | 原任务及独立交付 | 完成边界 |
|---|---|---|---|
| PREP依赖/删除审计 | 正式M2A-08及当前已落主源码/构建入口；986 PREP清单若已交即可复用，不反等其整包 | T-01从公开CLI/API、配置、UI/服务、SDK/安装与日常测试，沿producer→consumer查旧VM/AST emitter/feature/注册/fallback/包内二进制 | 逐项列repo/SHA、文件/符号、反向调用、Cargo/feature/产物及运行证据、替代入口、保留/解耦/删除/未知分类、owner、验证与FINAL前置；盘点不充无legacy PASS |
| PREP前置解耦/检查工具 | T-01对应边的当前消费者和支持承诺已确认 | T-02/03复用现有Cargo、SDK、分派观测和局部门，补必要检查；抽离中立代码或解除已确认旧耦合，保持现有必需入口及诊断/数据合同 | 可独立验证的改动经受影响组/消费者、负控及独立切片复审后由T-06 phase fold；不能借解耦先退役现用生产入口 |
| PREP隔离试删 | 对应清单及当前可用工具已冻结；只读输入来自正式来源 | T-02/03在本包唯一worktree做受控、未交付的feature/注册/依赖切断与源码试删，定向编译/运行定位隐藏消费者；T-08/09仅作预演观察 | 每个失败有首个根因、输入/命令/期望/实际、owner和关闭条件；还原试删改动后核文件/构建配置身份一致，再审交允许合入的前置改动。试删结果不冒最终退役 |
| PREP交接 | 审计/允许合入改动的work与具名验证齐 | T-05/06按phase独立复审、必要修复、正式合入清单摘要/工具/前置改动，交拟收据`IF-987-PREP` | 不包含试删/提前禁用生产路径；记录实际来源、修改清单、预演缺口和FINAL余量，原任务未全齐不勾，唯一树/scope保留 |
| FINAL正式退役 | 985/B已审落主候选＋986相应完整安装/默认结果，实际消费者替代来源齐 | T-01重绑最终依赖/删除清单；T-02/03正式移除旧循环/AST emitter/注册/fallback等；T-08/09无旧链冻结重建/重装/产品复验→T-04→T-05/06/07 | 原required/REP/V06、配置、FFI/库/用户数据和适用平台证据全齐；独立final后合入、归档清理，才可宣称正式退役 |

**试删边界与恢复。** 不新建第二个987实施树或临时复制仓；在唯一树中先提交允许保留的准备改动并记录基线，试删仅限本包拥有、已确认的文件/配置。试验前确认无他人WIP与链接，命令输出及必要恢复副本只在本包scope；还原只覆盖本次试验自有差额，核改前/恢复后tracked内容身份及额外文件差额，禁止全树盲清、主检出试删或修改其他计划树。恢复未核清不能交PREP合入。试验代码不归档为第二份产品源码。

**真实零可达性。** PREP分类同时看源码引用、Cargo default/all-features/实际受支持feature组合、构建单元、封包文件、安装后的dispatch与测试选择。grep零命中不充退役；应保留的中立runtime/值/渲染/FFI不因名字含vm/trans而删除。历史旧版oracle与独立回滚不进入新版默认/生产/发行闭包；旧源码兼容承诺仍须由新前门实际满足。

**无环与最终差额。** 987 PREP与986 PREP可独立起步、按所用接口互通清单，不要求彼此整包。最终单向985/B→986安装结果→987退役重建不变；987不成为1068/OS064/985候选的新上游。PREP结果按实际source/ABI/SDK/工具/产物/读集记录，FINAL重冻候选后只复用未失效证据，所有试删预演与真实正式删除/重建结果分账，不能由预演签FINAL。

### 退役后的冻结重建与验收差集

T-01 冻结 [985/B 最终测试审计](985-ace-m2-certification.md#m2-b-合并前全量测试审计与候选验收)及 [986](986-ace-m2-release.md)的安装收据。T-08/09 用删去旧实现后的实际冻结提交重建发行物，按原 V-08/V-09 核对移除的旧执行路径、默认入口、包/依赖/工具身份和已安装产物的真实来源。覆盖安装、升级、失败回滚、标准库/FFI 与关键产品的实际运行。按旧实现回流、旧构件或阶段代签的区分性测试验证，错误身份或命中退役链必须拒收。

T-04 把退役前后差集逐行绑定 REP/V06，重跑受影响的 required 测试与消费者。保留同身份且实际消费链不变的收据及复用理由。记录真实子终态、阶段时长、工作 CPU 与峰值内存，变化的资源/性能义务按原阈值和原样本复验。最终签章需要退役后发行闭包、必要平台及产品的有效证据，原平台延期和适用性单列。此项并入原 AC-01…03/06/07 和独立复审。

### 配置旧链退役闭合（2026-11-17）

沿[982配置设计](../design/ace-config-document-evaluation.md)消费IF-982-CONFIG-ACE、985/B候选和986安装/默认结果，原退役核验须包含生产配置链对eval_config_with_vm、旧Parser/ConfigCodegen/AutoVM的实际不可达，而非仅脚本执行器已换。候选CLI/模板/watch/服务/产品实际读配置与错误恢复应通过；禁新AV配置桥必须具名失败，不能偷切旧VM/静态默认。

隔离历史对照/显式旧版本回滚按原合同保留，不把符号仍在旧测试中误报生产可达，也不因兼容入口存在豁免默认闭包。新配置只为宿主数据求值，原AC/A2R机器业务/安装/用户数据义务不减。本包是最终consumer，不反卡982/985候选；本轮只规划，原9任务/0进度保持。

### 三波与OS之后的发行接收（当前优先）

本包不是A出口或UI任何前波的前置。A只收真实基础和MIN-A，三波/OS完整产品在B；旧完整语言/库/三端最终与用户数据/兼容承诺仍保留。沿原任务逐项接`M2A-08→UI-W1-AV→UI-W2-AC→UI-W3-A2R→OS064/984完整产品→985/B候选`的正式source/Schema/ABI/SDK/平台/应用/独立oracle/实际结果。缺一波、缺App/桌面或错来源只说明候选未齐，不能靠最小A/AXR0/Hello补证。

AV包（源/字节码与runtime）、AC机器码包、A2R生成/编译包明确标backend与构建/运行工具依赖；Rust宿主不代表guest是A2R，A2R exe不能冒AC。安装运行已生成AC/A2R包不隐式拉开发树/rustc；AV运行是否允许源码/运行时按manifest明确，不能以“无编译器”误删AV合法依赖。UI三波日常只当前后端，发行最终在已冻结完整候选/数据样本上验证各自安装/回滚/错误/资源/独立预期。

985/B负责候选能力/产品认证，不能等待本包或后续退役最终结果才交候选。本包消费的是具名已审落主候选结果，而非要求985整个archive/清树先发生；stage身份必须清楚，不能把只reviewed分支当来源。986的安装/默认结果→987退役重建/重装终验，987仍核全部原REP/V06与三端/OS/数据。最终v0.6/M2签章在这些门齐后，任何前波或A均不签正式发行。

### M2-TARGET-SCOPE-20261116：本包当前边界

不可达/退役核本版生产目标闭包，Godot源码/历史fixtures存在不单独判红；但Godot后置绝不豁免旧VM/A2R以及Vue生产旧TS emitter的不可达门。任何保留legacy工具必须在默认/生产/发行闭包外具名隔离，不承诺新能力，9任务不变。 当前目标分类/旧义务去向/发行与退役以Design55 §5.1及本节为准；后文旧“全部目标/不缩分母”仅约束修订后仍required的义务，不重新加入用户明确后置的Godot。归档基线不重写，Godot不记PASS或无理由NA，生产TS不得错误排除。

### M2阶段执行合同（当前优先）

依据[Design55两阶段合同](../design/55-ace-m2-complete-language-and-product-replacement.md#16-m2两阶段正式合同与验证方法2026-11-09当前)；本包=M2-B。当前B内部按r15 PREP/FINAL核任务级输入。A只允许只读准备；M2A-08已交后的PREP审计、工具/前置改动及隔离试验按本次合同推进，正式退役仍等FINAL。

| 阶段 | 当前任务归属（保原ID/义务） |
|---|---|
| M2-B | T-01, T-02, T-03, T-04, T-05, T-06, T-07, T-08, T-09 |

本表中的A是完整能力或具名RG-A验证，不是所有产品迁完；B实现须在M2A-08真实通过后开始，T-01仅准备不越过B门。frontmatter仍是整Plan最终依赖并集，局部A按本节/各批最小接口前置启动，不把985全Plan或B消费者整包置为A前置。原每个AC保完整范围，A只关闭其A切片，不能因B未完提前勾整包review/归档。

跨阶段同Plan按已有phase fold规约先独立复核并正式合入A切片，记录repo/SHA/接口与实际测试来源后供985/A消费；同一唯一tree保留/resync至B完成，不能用分支reviewed/WIP当D。公共文件单写；最终归档/清树仍按全包原门执行。本轮未做fold/merge或建树。

语言/库相关case继承旧公开行为义务并补规范/组合/边界/负控，每条按当前规范与独立expected验证，M1有限豁免不自动继承；产品专有全量用例归B，未执行/缺环境不PASS。详见Design55 §16.5，TestCase/固定原生组沿用，不另建tm/全仓调度。AC自举独立后续、非本包或M2硬门。


移除旧执行循环/AST emitter与注册/feature/fallback/发行二进制/日常测试反依赖；中立值/渲染器/runtime按真实owner保留。扫描冻结SDK和所有实际输出根；最终REP-01..11及V06-ACE-01..05同时闭合才签M2。

支持集继承959分母与Design55的完整语言定义；最终分母未闭不执行FINAL，PREP按r15实际输入可先审计、开发前置工具/解耦及隔离试验。T-01冻结到符号/语法/consumer，不能把不支持项从范围删掉。新IR节点、provider、领域接面与测试fixture由已核owner和真实需要落实，不声称拟议入口当前已存在。

T-01有界前探：用一个最小真实正例、同类型非法近邻和一次失败后恢复串起本包最长producer→consumer路径；先比较最相关的可行实现策略，形成决定与资源/平台适用表后进入实现。不以任意日历或固定语法深度削范围；探针不能闭合则列具体阻塞/修订，不能只交设计宣布完成。
资源所有者：编译session持候选，发布后当前generation持产物；运行/宿主pin保在途，最后owner释放。取消/错误/late结果不得覆盖当前已发布版本。现行预算保持，新增域的计量单位/上限/超限分类在T-01冻结并有边界反例；改变承诺须显式修订。


### 本次复核补充：退役后重建发行与最终准入（r2）

退役改动使受影响985/986构建/安装身份失效；在无旧实现冻结提交重建全部发行闭包，重验必要产品/安装收据，再汇总REP/V06正式发布门。薄兼容名允许，仅中立库可保。

本节由T-08实施并以AC-06/V-08验收，属本包完成条件。既有任务/验收不被替代；需要的新接口由T-01先冻结，T-08依赖T-01及相关T-02/03结果，必须先于最终work验证与独立review完成。

### 2026-11-09 正式M2范围增补（r3，当前合同）

新增FFI/LIB退役终验：移除旧引擎后重新构建并安装候选闭包，核公共use.c/use.rs、标准库装配、callback/future及旧provider兼容映射均不再可达旧VM/AST emitter。中立bindgen/ABI/runtime可保留，但须按真实依赖和合同证明不是隐藏执行回退。

在无legacy冻结身份重跑受退役影响的967/966/972/973/978和985/986义务及实际消费者，不机械重复未失效证据；最终REP/V06与FFI/LIB并集全部关闭才签M2。缺平台、缺工具或安装不闭不是退役完成理由，不能仅删除模块后用源码测试宣布替换完成。

本包新增T-09/AC-07/V-09同时核Design55 MIX-07：同一公共Auto工程经目标选择、File、Rust解析与C数据库闭合；985交候选组合证据，986/987按各自安装/退役阶段重核，不能用分开的演示程序抵掉组合义务。

本次新增验收/任务如下表映射，详见§6–8；原任务不删除、原非目标中的“本包之外”按本节明确新增范围解释。所有V均为待执行设计，当前不写canonical Specs。

| 任务 | 验收 | 用例 | 本包交付/义务 |
|---|---|---|---|
| T-09 | AC-07 | V-09 | 在无旧VM/AST emitter的冻结提交重建发行物，重新安装并运行FFI/标准库真实组合，扫描实际依赖/dispatch与所有输出根；补受影响认证收据并核原分母并集。 |

### 默认自有标准库与FFI边界（2026-11-12当前）

依据[Design56 §0.2](../design/56-ace-m2-ffi-and-native-stdlib.md#02-默认auto系统库可选ffi与字符串边界2026-11-12当前)。无旧引擎冻结提交重建后，再核默认基础库自有实现/OS适配及可选FFI分账，验证长度/编码/资源和运行闭包；退役不能把libc委托或Rust std隐藏调用作为替代后门。

本包验收：最终仓外默认库和外库两腿同版重验；旧VM/AST emitter/fallback与隐式libc默认选择均不可达，原功能/字符串/资源oracle及最终安装收据齐。 原任务T-09承接；不新增实现任务，不以新义务扩大M1/F0或解除945–948的M1-TAG。

### 具体输入、类型/代码设计与旧用例映射（2026-11-12，r7当前）

**具体输入与期望。** 原件[crates/auto-lang/test/cases/ace-m1/src/B01.at](../../crates/auto-lang/test/cases/ace-m1/src/B01.at)（下列节选L1–L1；完整源/模块/资源闭包仍是验收输入，不把截断程序当可运行fixture）：

```auto
fn main() int { return 2 + 3 * 4 }
```

本包所需独立结果：默认与all-features编译/安装中，同B01值14且旧VM/AST emitter不可达；原UI/Man/Web/OS/SDK真实功能继续，无旧执行fallback。 本轮未运行；这些断言是实施目标，不是已观察PASS。

**类型/代码设计。** 完整已验ACE/发行候选→feature/default/依赖与入口切换→禁旧实现后冻结重建→真实产品/外库消费→实际不可达与数据兼容。沿已有owner扩展，不因下面的名字另建平行模型/执行器。字段草图为拟设计，不是现存API或可编译声明；等价复用当前类型允许在原有界决定任务冻结，不能改变字段所表达的不变量：

```rust
// Proposed semantic fields; not existing/compiled API.
struct RetirementEvidence { build_units: BuildGraph, dispatch_edges: CallGraph, package_files: FileSet, required_consumers: ConsumerSet, results: ObservationSet }
```

| 实际代码owner | 本包具体职责与改面 |
|---|---|
| [crates/auto-lang-core/src/execution_engine.rs](../../crates/auto-lang-core/src/execution_engine.rs) | 默认/显式引擎选择与无fallback |
| [crates/auto-lang-core/src/vm](../../crates/auto-lang-core/src/vm) | 旧执行循环/符号移除边，不按目录名盲删中立库 |
| [crates/auto-lang-core/src/trans](../../crates/auto-lang-core/src/trans) | 旧AST emitter边与新provider区别 |
| [scripts/test-groups.toml](../../scripts/test-groups.toml) | 日常测试不为对拍重建已退役旧实现 |

**状态、错误与资源。** grep零命中但旧执行仍被包入/dispatch、all-features重开、hidden flag回退、旧expected删改均不能过；错ABI显式拒不fallback。 共用文本/值/runtime/渲染/外库按真实中立闭包保留；退役后默认自有库与显式C/Rust冻结重建，运行授权仍每次核。 沿原数值宽度/长度字符串/平台适用性/受管预算，不从Rust/C默认行为猜Auto语义，不以timeout/缺工具冒语言反例。

**旧输入到新检查的映射。**

| 原源码/测试/研究来源 | 保留的公开义务与新ACE验证 | 原期望/证据形态与读取身份 | 新ACE检查映射与原owner任务 |
|---|---|---|---|
| [crates/auto-lang/test/cases/ace-m1/src/B01.at](../../crates/auto-lang/test/cases/ace-m1/src/B01.at) | 保旧公开语义，不要求相同内部实现 | 无邻接expected；沿原loader/合同核，不补假绿；SHA256前16 `b7e5f25e46902be2` | 拟ace.m2.p987.source01：disabled-legacy/default-all-features；负控/资源见V-DETAIL-02/03；原任务 T-02/T-03/T-08/T-09/T-04 |
| [auto-ui/examples/ui/002-counter/src/front/app.at](../../../auto-ui/examples/ui/002-counter/src/front/app.at) | 真实UI/状态/模式兼容 | 无邻接expected；沿原loader/合同核，不补假绿；SHA256前16 `04937c35325faa74` | 拟ace.m2.p987.source02：disabled-legacy/default-all-features；负控/资源见V-DETAIL-02/03；原任务 T-02/T-03/T-08/T-09/T-04 |
| [auto-web/crates/auto-web/tests/http_runtime.rs](../../../auto-web/crates/auto-web/tests/http_runtime.rs) | 禁旧后的真实服务 | Rust断言来源，具体test/check由原测试模块核；SHA256前16 `ff449536a73274af` | 原具名test/check或合同规则→V-DETAIL-01..04对应断言；T-01冻结完整ID，不当独立可运行源；原任务 T-02/T-03/T-08/T-09/T-04 |
| [crates/auto-lang/test/cases/ace-m1/b-scalar.case.ad](../../crates/auto-lang/test/cases/ace-m1/b-scalar.case.ad) | 旧义务历史与独立旧版oracle保持 | 旧合同/研究/协议来源；不当实际运行PASS；SHA256前16 `758863818ad3c5b5` | 原具名test/check或合同规则→V-DETAIL-01..04对应断言；T-01冻结完整ID，不当独立可运行源；原任务 T-02/T-03/T-08/T-09/T-04 |

上表拟ID为可追踪规划键，尚未注册/执行；已有同义case/check优先复用并绑定，不重复累计；原支持域外的新语义先具名裁定。直接复用旧源码/公开行为断言与有效独立expected；旧VM opcode/对象布局、旧A2R生成全文金样保留给旧实现，不照搬为新后端唯一语义oracle。错误期望、空expected、仅parse/emit、句柄/内部显示编码分别登记；已知旧bug与规范冲突具名裁定，不能静默改expected或将全旧行为当新规范。表中hash为本轮读取快照（同轮修订的Plan按最终revision再核），不是永久固定接口；表为已核代表/已有研究入口，不是覆盖上限；沿原完整分母逐条映射，不以几份例子关闭本包全部原义务。

未来永久用例沿现TestCase/ACE worker或当地既有测试owner补充；语言侧可在`crates/auto-lang/test/cases/ace-m2/`以本Plan具名子目录承载，UI/Man/Web/OS真实消费者仍在对应仓既有tests/fixture，不能语言fixture代产品。准确新文件/命令由下列有界决定任务登记，当前不生成源码/测试资产、不另建runner/checker。

**原任务内的决定和交接。** 真实default/all-features构建单元/依赖/dispatch/安装物/消费者清单与旧源码兼容义务冻结；不把未来替换当旧在途bug已修复。 必须补齐旧case/test/check ID＋source/hash＋原断言/期望种类→新case/后端/独立oracle→原任务/AC/组合owner；已定部分按本节执行，只有具名未决交原有界决定任务，不再把全部设计留空。不存在等价旧用例的目标/安装/可信来源/性能不变量明确标“无旧同形”，复用现机制并补区分性正反控，不伪造旧覆盖。

本节由原`T-01`冻结来源/未决，`T-02`、`T-03`、`T-08`、`T-09`、`T-04`按各自原owner_stage接实现/验证（纯分析包只审计），对应AC-01/AC-02/AC-03/AC-06/AC-PHASE；原review/merge任务分别核结论与正式落地，不能用规划检查提前勾选。范围外能力回原owner，真实新增依赖须改DAG，不补假的整包反向等待。

### 规范增量

本轮r15只修执行分期，不提前改写current-state支持或退役结论。PREP实际工具/中立解耦沿原SD-01/02按真实交付沉淀，对应AC-PREP-REACH/DECOUPLE/HANDOFF；隔离试删只在计划留观察与欠账，不写成生产不可达。完整无legacy规范仍待原FINAL证据。

| delta_id | add/modify/retire | docs/specs target | before/after rule | rationale | acceptance IDs |
|---|---|---|---|---|---|
| SD-CFG-HANDOFF | modify（拟，原owner） | `docs/specs/ace-migration/m2-retirement.md` | 原候选接收→实际配置新AV来源/宿主与guest边界、错误恢复/原平台，真实交付后才写已支持 | 982生产一次，本包只核实际消费者/安装退役阶段；A收据保留 | AC-CFG-HANDOFF、原AC与最终review |
| SD-01 | add | `docs/specs/ace-migration/m2-retirement.md`（拟新增；可在review归并真实模块Spec，必须保持可追溯） | 未交付/有限切片→本包实际已验证支持、接口、拒绝及资源边界 | 防计划代现状 | AC-01..03/AC-06 |
| SD-02 | modify | `docs/specs/ace-migration/replacement-scope-and-evidence.md` | 仅口径→关联本包已验证新producer及未闭缺口；不改旧义务 | 替换追踪 | AC-03/05 |
| SD-03 | modify | `docs/specs/stdlib/design/backend-assembly.md` | 当前有限能力→仅在本包实际验收后沉淀本次新增合同/来源/拒绝与资源边界；不改未交付为已实现 | Design56/本轮用户M2追加 | AC-07 |
| SD-04 | modify | `docs/specs/auto-bindgen/project.md` | 当前有限能力→仅在本包实际验收后沉淀本次新增合同/来源/拒绝与资源边界；不改未交付为已实现 | Design56/本轮用户M2追加 | AC-07 |
| SD-PHASE | add | `docs/specs/ace-migration/m2-retirement.md`（沿原owner；仅实际交付后沉淀） | 单一M2口径→已验A/B能力/consumer及来源与旧新义务映射；未交B保持pending | 阶段不减原范围 | AC-PHASE |
| SD-NATIVE | add | `docs/specs/ace-migration/m2-retirement.md`（沿原owner，仅真实交付后沉淀） | 默认实现选择未明→自有Auto/OS默认与显式FFI分账、长度字符串/目标ABI及来源验证 | LIB-M2-07/08 | AC-NATIVE |
| SD-TARGET-SCOPE | modify | `docs/specs/ace-migration/m2-retirement.md`及`replacement-scope-and-evidence.md`（真实交付后归原owner） | 原全目标并集→按Design55 §5.1的用户范围：Godot后置，生产TS/JS required，范围/证据/发行宣称一致；旧实现与用例保留 | 本轮用户明确裁定，防止旧Godot门残留或误删Vue能力 | AC-01/02/04/05、AC-PHASE；原work/review与范围核对 |
| SD-DETAIL | add | `docs/specs/ace-migration/m2-retirement.md`（沿原owner，交付后沉淀） | 仅范围→实际已验输入/类型/状态/旧新check映射与限制 | 不以旧emit/规划代能力 | AC-01/AC-02/AC-03/AC-06/AC-PHASE |
### Linux延期与默认自有实现（2026-11-15当前优先）

本包适用范围：**退役重建中标准库的Linux测试与支持标记**。[覆盖设计](../design/stdlib/backend-provider-coverage.md)和[平台设计](../design/stdlib/native-platform-io.md)为共同合同。当前Linux分支继续写代码、保完整fixture/expected，但不执行Linux测试、不从Windows启动WSL/VM或隐式准备Linux runner；按1061隔离入口，环境完善后由[1063](1063-ace-stdlib-linux-deferred-validation.md)专项验证。

本包当前完成门调整为Windows原required门＋Linux实现/完整移交审查；Linux每个原操作/case/check及增量保留backend/provider/target/ABI、源/依赖/输入/oracle/未跑原因，标`deferred-required / NOT_RUN`，明确owner=1063。不能改PASS/NA、删分母或用Windows/emit-only/交叉编译代实际Linux运行；实现与验证状态分开。1063不是本包反向依赖；本包可完成当前排程，不冒Linux已验证。旧1040/1041等归档实际证据保留，变化后的实现不自动继承旧绿。

Windows退役重建继续原门；Linux标准库延期具名交1063，不把旧WSL收据外推新候选。非标准库产品/安装/退役原义务保留，未验证Linux支持不得被最终报告抹平。

AV仍一个执行器，native/C/Rust为显式来源；Windows AV三来源、AC、A2R、A2PY及原A2C等本包原适用门不减。公共Auto算法尽量共享，C/Rust可选实现和目标runtime adapter保留；高级外库显式依赖不代默认Auto库。已完成任务证据保留，剩余work及最终验证/review按本修订核Linux移交；不得把合同修订计作实现进度。非标准库Linux专属项目不由本条自动豁免。

### 当前延期规范增量（待实际交付）

| delta_id | add/modify/retire | docs/specs/... target | before/after rule | rationale | acceptance IDs |
|---|---|---|---|---|---|
| SD-LINUX-PHASE | modify | docs/specs/ace-migration/m2-retirement.md | Linux当期必跑→代码/完整义务移交1063，verified保持pending；Windows原门不减 | 用户明确排程 | AC-LINUX-PHASE |

### 发行目标与退役闭包的执行边界

T-01冻结本版支持目标manifest及976生产TS/JS闭包；T-03/T-08/T-09核真实安装、默认命令、feature、动态dispatch及转依赖，与985当前范围版本一致。Godot脚本/TSCN/工程目标未交不成为M2必验，也不得出现在“已支持”宣称；新ACE入口请求未支持目标须具名拒绝，不能偷转旧emitter/AutoVM/A2R。

旧Godot源码/fixtures本身可保历史；不能仅搜索到旧文件就判生产可达，也不能只改manifest掩盖实际依赖。若确有保留的独立legacy工具，须逐项登记owner/入口/隔离位置，证实不在M2生产、默认安装或正式发行依赖闭包，不新增本版可用承诺。Godot后置不豁免旧VM/A2R、生产 Vue Web/TS 路径旧 TypeScriptTrans 不可达及全部其他原required退役门。最终范围知识随原SD落Spec，本轮只规划。

### 当前最终三端门

本包在原A/B/安装退役门之外，必须消费985/B与[1068](1068-ace-m2b-three-backend-parity-and-aac-proof.md)的同版三端完整能力证明；A允许的AC差额在最终产物中必须=0。不能以原profile外、native具名拒绝或只有AV/A2R成功签AC通过，也不能由AAC只编过自身子集代全语言/标准库/领域能力。A2C完整对齐增强、缺完整面不阻M2；已有支持/用例/缺口和发布范围如实保留，A2PY标准库等其他required不变。

AAC在M2-B期间逐模块实证、修复回原能力/库owner；本包不等待1054整个Gen2/Gen3签章。Linux仍按1063延期，仅按实际已验平台发布支持声明；原数据、权限/资源、升级/回滚/去legacy与最终重建义务保留。

| delta_id | add/modify/retire | target | before/after rule | rationale | acceptance IDs |
|---|---|---|---|---|---|
| SD-B-PARITY | modify | docs/specs/ace-migration/m2-retirement.md（原组件） | 原安装/退役门→同版AV/AC/A2R能力差额=0，A2C增强，完整AAC签章独立 | 用户最终目标 | AC-B-PARITY |

| delta_id | add/modify/retire | target | before/after rule | rationale | acceptance IDs |
|---|---|---|---|---|---|
| SD-RELEASE-WAVES | modify | docs/specs/ace-migration/m2-retirement.md及replacement-scope-and-evidence.md（实际交付） | 发行/退役来源明确A最小、三波、OS候选与各后端包/工具依赖；无环接收，不降最终门 | 用户本轮三波与A最小出口裁定 | AC-RELEASE-WAVES |

## 6. 测试设计

### r15准备阶段验证（拟实施）

| ID / 原owner任务 | 实际输入与入口 | 独立预期与负控 | 边界 |
|---|---|---|---|
| V-PREP-REACH / T-01/02 | 真实公开入口、Cargo feature/构建单元、SDK/安装清单与运行分派；复用现有工具和观察面 | 至少一条已知旧生产调用/注册的正对照必须被识别，已迁ACE和中立库不误归删除；隐藏开关或all-features重启旧链仍被发现，不能以改名复制/grep零命中通过 | 未知消费者保unknown/owner，不伪造整仓扫描已闭 |
| V-PREP-DECOUPLE / T-02/03，T-05/06切片 | 每个允许提前合入的抽离/接口改动，对照同一公开调用、现有数据和相邻错误输入 | 当前必需行为/诊断与实际结果保持，新链无隐式fallback，仍合法的中立库/历史隔离消费者可用；故意让新版调用旧dispatch必须红 | 原消费者与受影响完整组，不能只用新测试自证 |
| V-PREP-RESTORE / T-02/03、T-08/09预演 | 唯一树记录基线→受控切断/试删→定向构建/运行→精确还原 | 明确源码/构建/运行首错及修复owner；还原后tracked内容身份与应有额外文件一致、无试删混入PREP提交；恢复失败阻PREP合入，不删除scope内唯一恢复件 | 不操作主检出/他人树；预演不计最终无legacy |
| V-PREP-FINAL / T-01/04，T-05/06两阶段各自职责 | PREP收据与985/B、986正式来源对账，核最终退役提交及真实重建/重装结果 | 缺正式候选/安装结果或只提供PREP试删证据必须拒FINAL；SDK/ABI/入口/工具身份变化只使真实影响格失效并重验，未变证据可具名复用 | 原T-08/09、REP/V06及全部最终V/AC保持 |

T-01在`scripts/test-groups.toml`冻结每条实际影响组/必要消费者；源码选择、SDK与执行接缝候选为`ace-source`/`ace-facade`/`ace-m2-build`，真实共享语义改动另补实际职责组。外仓用原owner测试入口，不对每轮PREP运行全仓/正式压力或全GUI。已有929 parser结构门只能作为对应子证据；新增检查的路径/命令由原T-02落实后登记。

### V-CFG-HANDOFF（本轮新增接收控制，未执行）

沿[配置设计九行Case](../design/ace-config-document-evaluation.md#6-验证合同与旧用例映射)，在本包所用真实consumer/原测试入口验合法动态值及坏源/错SDK-context/零旧求值/失败保旧/修复下一次read；把route C legacy config冒ACE、只核same_sdk、缺source或仅用静态投影则拒绝。原V全部保留，不新造runner。实际未用配置的域不增加虚假依赖；原平台/ignore/输入规模保持。

### 阶段适用验证（新增合同、未执行）

| Case | AC | 入口 | 独立判据 |
|---|---|---|---|
| V-PHASE | AC-PHASE | T-04及本包原固定组/真实owner入口，按§5阶段表选取 | 该阶段原required义务与新check逐行可追溯；普通源/独立expected、适用后端/平台/错误/资源真实执行；A仅RG指定产品，B全范围。删行/错producer/零选择/缺工具不能过；B-pending不改NA。 |


以下全部未执行；T-01落实具体源码与调用符号，T-02/03创建永久fixture，T-04闭合。原源与独立expected/现行语义裁定为oracle；旧引擎仅作为有版本的调查对照，不能以四端相等掩盖共同bug。

| Case ID | AC/invariant | 输入/区分性断言 | 真实入口与证据 | owner/边界 |
|---|---|---|---|---|
| V-01 | AC-02/03 | default和all-features构建/链接/进程实际legacy单元及dispatch=0 | T-01将本行落实为真实源码/操作序列；T-04运行真实producer/consumer，记录值、trace、资源和诊断，错误路径配合法近邻 | work；本包支持矩阵 |
| V-02 | AC-02/03 | 故意塞旧binary/hidden开关/间接wrapper时门红 | T-01将本行落实为真实源码/操作序列；T-04运行真实producer/consumer，记录值、trace、资源和诊断，错误路径配合法近邻 | work；本包支持矩阵 |
| V-03 | AC-02/03 | 产品安装再验 | T-01将本行落实为真实源码/操作序列；T-04运行真实producer/consumer，记录值、trace、资源和诊断，错误路径配合法近邻 | work；本包支持矩阵 |
| V-04 | AC-02/03 | 最终缺口零，独立旧版回滚不在新包内带legacy | T-01将本行落实为真实源码/操作序列；T-04运行真实producer/consumer，记录值、trace、资源和诊断，错误路径配合法近邻 | work；本包支持矩阵 |

完整职责组拟定：`cargo t infra-fixed auto-test-case integration`（组名已静态核test-groups.toml，未运行）。新包/用例必须由T-04注册进完整职责组；共享IR/语义修改加真实下游四端组，不能只跑前端。外仓产品在T-01记录当地已存在命令与必需环境，未冻结命令前T-02不得开始；不能以语言仓cargo替代UI/Man/OS真实产品验证。AGE按受影响文件/命名case与原单进程条件，全量AG留里程碑。
发现/执行/条件排除、准备/运行/清理/总时分列；零选择/缺工具/timeout/编译失败不是PASS。正式性能与窗口操作错峰，周期全量不变成每计划门。最终提交职责并集沿有效证据核验，不重复全仓。
独立review在同一worktree、实施停写后进行；本轮未派agent、未执行独立产品复审。

### 补充验证

| Case | AC | 区分性输入与预期 | 入口/证据 | owner/边界 |
|---|---|---|---|---|
| V-08 | AC-06 | 新包default/all-features及动态装载均legacy=0；退役前包或旧hash收据不能签新包；最终全required零unknown/未执行且回滚独立，实际最终安装与代码来源一致。 | 实际公开入口/独立oracle；T-08创建永久fixture并记真实命令，适用四端/产品分别观测 | work/T-08；不扩未批准平台 |

### 2026-11-09 新增验证（待执行）

| Case | AC | 输入与区分性断言 | 入口/证据 | owner/阶段 |
|---|---|---|---|---|
| V-09 | AC-07 | 阻断旧执行器仍能四端使用新库与C/Rust外库；最终安装包执行File/callback/资源退出/目标选择，缺shim或旧provider依赖必须阻签；父exit0不能掩子未执行。 | 本包§4真实owner下新增永久fixture，公共source/worker/实际产品或仓外安装入口；独立expected、资源trace、命令/子终态、身份分别记录 | work/T-09；最终验证汇总 |

新增触面职责组：`cargo t generated-delivery-controls integration auto-bindgen stdlib ace-foreign-contract ace-av ace-native ace-a2x`，与原§6组按实际修改取必要并集；T-01核真实参数，新增用例接固定组，不减原平台/ignore/压力条件。948若仅文档审计则只做目标静态检查，真实探针沿原指定组；安装/外库工具和外仓产品必须另核真实命令，语言组不替代它们。零选择/未执行/缺环境不充PASS；本轮没有运行这些测试。

### 默认库/外库与字符串验证（新增、未执行）

| Case | AC | 实际入口/输入 | 独立结果 |
|---|---|---|---|
| V-NATIVE | AC-NATIVE | T-09，沿本包既定四端/固定职责组与真实owner入口补永久case；默认provider与显式外库各一腿；源码/符号/链接/运行依赖与NUL边界对照 | 最终仓外默认库和外库两腿同版重验；旧VM/AST emitter/fallback与隐式libc默认选择均不可达，原功能/字符串/资源oracle及最终安装收据齐。 |

### 本轮细化的可区分验证（拟实施；纯分析包只核推理/来源）

| Case ID | AC/原任务 | 输入→入口→独立关闭oracle | 边界/错误近邻 |
|---|---|---|---|
| V-DETAIL-01 | AC-01/AC-02/AC-03/AC-06/AC-PHASE；T-02/T-03/T-08/T-09/T-04 | 默认与all-features编译/安装中，同B01值14且旧VM/AST emitter不可达；原UI/Man/Web/OS/SDK真实功能继续，无旧执行fallback。 | 按上述原完整输入/真实consumer验证；原旧检查继续保留，未运行不PASS |
| V-DETAIL-02 | AC-01/AC-02/AC-03/AC-06/AC-PHASE；T-02/T-03/T-08/T-09/T-04 | grep零命中但旧执行仍被包入/dispatch、all-features重开、hidden flag回退、旧expected删改均不能过；错ABI显式拒不fallback。 | 配合法相邻输入；infra/timeout/缺工具不充语言负例 |
| V-DETAIL-03 | AC-01/AC-02/AC-03/AC-06/AC-PHASE；T-02/T-03/T-08/T-09/T-04 | 共用文本/值/runtime/渲染/外库按真实中立闭包保留；退役后默认自有库与显式C/Rust冻结重建，运行授权仍每次核。 | 源/ABI/target/配置变化按实际读取失效；失败与修复/关闭各观察，不自报布尔 |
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
| V-RELEASE-RESTORE / T-08/09、T-04 | 原升级失败/回滚/旧数据与无旧链重建规则不变；所选包缺依赖/错ABI拒并保持可恢复状态，修复后再真实消费。只用dev树/旧binary/父exit0不通过。 |

上述由原T-01/03/08/09/04在既有安装/产品/固定组入口补负控，精确命令/版本在T-01核真实工具冻结，不新增虚构runner；独立final仍先于归档。Linux、正式性能与原平台适用性保持，不以Windows证据充Linux认证。

## 7. 验收标准

### r15阶段验收（原最终AC全部保留）

| ID | owner_stage | 完成谓词 | 原任务/验证 |
|---|---|---|---|
| AC-PREP-REACH | work | 删除/保留/解耦/未知清单有真实构建、调用与安装路径，替代接口、owner及FINAL前置齐；已知旧链正对照与中立库区分有效 | T-01/02 / V-PREP-REACH |
| AC-PREP-DECOUPLE | work | 允许合入的准备改动保持原消费者行为，隔离试删仅产缺口且已精确还原，无提前移除生产路径 | T-02/03、T-08/09预演 / V-PREP-DECOUPLE、V-PREP-RESTORE |
| AC-PREP-HANDOFF | review / merge（各自职责） | PREP经独立切片审交且明确FINAL余量；最终严格核985/B、986与正式删除后实证，不把准备收据当终验 | T-05/06切片及FINAL原任务 / V-PREP-FINAL |

- [x] **AC-CFG-HANDOFF / work**：§5本包实际配置consumer/阶段的正式来源和V-CFG-HANDOFF闭合，区分宿主AV与目标业务、原A与完整B；不以未交接口/上游状态或peer-equal代真实consumer与独立oracle。原工作任务负责，原final独立复审核验。

| ID | owner_stage | 标准 | 核验 |
|---|---|---|---|
| AC-01 | work | 本包完整支持集、符号/入口/平台/依赖及资源合同冻结，所有unknown有owner且不能漏计 | T-01逐行映射Design55/分母与实际源码 |
| AC-02 | work | §5能力经真实源码/工程入口执行，§6所有正反例满足独立值/效果/资源oracle | T-02..04；每个V行记录真实命令/输入/结果 |
| AC-03 | work | 生产consumer实际接线，无legacy fallback；变化/失败/恢复/权限与旧支持格保持 | T-03/04；源与producer身份及真实dispatch证据 |
| AC-04 | review | 独立核全部AC/V/规范增量、遗漏/延后/workaround、fmt/warning/debug，结论绑定revision/SHA | T-05复审；未闭项不得pass |
| AC-05 | merge | 已验证知识落模块Spec，来源/依赖一致，归档与所有输出路径清理完成 | T-06/07真实收据，不把正确性留到merge |
| AC-06 | work | 退役后重建发行与最终准入的全部义务完成，V-08有真实结果，无缺项或循环交付 | T-08及最终work验证；原review任务同时审核 |
| AC-07 | work | FFI/LIB与原M2最终门共同关闭，无隐藏旧桥/手填binding/开发树依赖，最终包身份与真实结果一致才签章。 | T-09/V-09；原最终work验证和独立review同时核本项 |
| AC-PHASE | work | §5任务阶段/实际前置及原义务→新检查/独立oracle映射齐；对应阶段required闭合，B开工已核A正式收据，无scope缩减 | V-PHASE、T-04；原独立review复核 |
| AC-NATIVE | work | 最终仓外默认库和外库两腿同版重验；旧VM/AST emitter/fallback与隐式libc默认选择均不可达，原功能/字符串/资源oracle及最终安装收据齐。 | T-09 / V-NATIVE；原独立review核新增义务 |

- [x] **AC-LINUX-PHASE / work**：V-LINUX-PHASE移交审查通过，Linux代码及原完整用例/oracle/增量有1063 owner，状态未冒verified；Windows本包原required验证齐全。当前Linux真实运行不再阻本包完成，未来Linux认证仍由1063承担；原独立review逐项核验。

### 当前目标范围验收

| ID | owner_stage | 标准 | 核验 |
|---|---|---|---|
| AC-TARGET-SCOPE | work | 发行目标宣称、安装/默认/feature/真实dispatch依赖与985当前范围一致；Godot后置未冒支持、未充旧链后门；生产TS及旧VM/A2R退役门保持 | T-01/T-03/T-08/T-09/T-04、V-TARGET-SCOPE；原独立review逐项复核 |

- [x] **AC-B-PARITY / work**：V-B-PARITY关闭；同版三端完整能力正式来源及原安装/退役独立oracle齐，A后延不能留下；AAC实际阶段实证与完整自举签章分开。原work负责、原review核，不新增任务。

| ID | owner_stage | 标准 | 核验 |
|---|---|---|---|
| AC-RELEASE-WAVES | work | 完整三UI波/OS/候选来源与各后端包/构建运行依赖可核，新增V-RELEASE-WAVES/RESTORE与全部原安装/数据/退役门齐；不能以最小A或单一后端产品签最终 | T-01/03/08/09/04，原T-05独立final、T-06/07交付 |

## 8. 执行步骤

当前共9任务，0完成，`status: drafting`保持；本轮修订未开工。原清单按§5 r15 PREP/FINAL执行，部分交付不勾整项，不新增第二套任务计数；PREP不归档或清唯一树。

### r15下一可执行切片

T-01/PREP依赖与删除范围审计现在就绪，不等待1068/OS064/985/B或986整包。对应行冻结后，T-02/03可开发工具、前置解耦并作隔离试删，恢复后T-05/06按phase独立审交；T-08/09此时只记预演观察。正式移除/禁用旧生产链、最终无旧链冻结重建/重装及整包T-04/final等待FINAL。原T-ID全部原义务及适用条件齐才勾；PREP/FINAL分别记§9，执行时才推进executing。

### M2-B：全产品接管与完整收口

所有实现先核M2A-08及§5 r15相应PREP/FINAL前置；PREP不要求985/B或986整包已交。盘点不充实际退役，试删不充FINAL；A接口变化回真实owner并更新受影响证据。

- [x] **T-01｜M2-B｜work｜AC-01**：核依赖与§4路径，完成§5有界全链前探、语义/支持/owner/命令冻结；输出决定摘要入本Plan，不扩大或缩减范围。 按本轮三波/OS来源合同冻结实际候选输入与后端包身份；不将本包反置为A/UI波/OS或985候选前提。

- [x] **T-02｜M2-B｜work｜AC-02**：在§4对应producer实现§5主能力与永久正反例；先共享事实/类型/资源合同，再接实际后端，不创建平行语义分析。 CFG-HANDOFF：落实§5配置接收与V-CFG-HANDOFF/AC-CFG-HANDOFF，按真实所用接口分阶段接，不等待不相干整包。

- [x] **T-03｜M2-B｜work｜AC-02/03**：完成真实consumer、目标/装配/权限/增量/失败恢复接线，保原API行为；每个适用端对独立oracle，不以模型替运行。 核V-RELEASE-WAVES与真实OS/App入口，AV/AC/A2R实际后端不可互冒。 CFG-HANDOFF：落实§5配置接收与V-CFG-HANDOFF/AC-CFG-HANDOFF，按真实所用接口分阶段接，不等待不相干整包。

- [x] **T-08｜M2-B｜owner_stage: work｜AC-06**：退役改动使受影响985/986构建/安装身份失效；在无旧实现冻结提交重建全部发行闭包，重验必要产品/安装收据，再汇总REP/V06正式发布门。薄兼容名允许，仅中立库可保。 验证V-08；已有T-04（945–948为T-05）汇总此证据后才交独立review。

- [x] **T-09｜M2-B｜owner_stage: work｜AC-07/AC-NATIVE**：在无旧VM/AST emitter的冻结提交重建发行物，重新安装并运行FFI/标准库真实组合，扫描实际依赖/dispatch与所有输出根；补受影响认证收据并核原分母并集。 验证V-09，证据汇入原最终work验证。 新增V-NATIVE：无旧引擎冻结提交重建后，再核默认基础库自有实现/OS适配及可选FFI分账，验证长度/编码/资源和运行闭包；退役不能把libc委托或Rust std隐藏调用作为替代后门。

- [x] **T-04｜M2-B｜work｜AC-01..03**：运行§6全部V行与完整职责组，记录真实命令、子终态、覆盖及身份；阻塞项具名，不把环境红或未执行改NA。 汇总V-RELEASE-WAVES/RESTORE及全部原门，不用最小A/Hello代最终产品/数据/三端。 CFG-HANDOFF：落实§5配置接收与V-CFG-HANDOFF/AC-CFG-HANDOFF，按真实所用接口分阶段接，不等待不相干整包。

- [x] **T-05｜M2-B｜review｜AC-04**：独立复审，逐项核验和遗漏扫描；债务候选写KNOWN-DEBT，in-scope缺陷回同树修复，停止实现并发写入。

- [x] **T-06｜M2-B｜merge｜AC-05**：review pass后核冻结并集与来源，落规范增量、合回、归档，保M1/M2证据分账。

- [x] **T-07｜M2-B｜merge｜AC-05**：命令实际输出逐目录对账；摘要折入Plan，删除统一scope（具名未解决持有除外），刷新retention，wt-guard clean后清树/分支并核最终状态。

B收口：所有B work、原全产品/组合及A证据适用性齐→原全包独立review→正式合入/Spec/归档→输出对账/清理；各批R与全包final分别执行，不能只数批次替原AC。

### 工作位置与材料

唯一实施树路径`D:/autostack/.wt/lang-987/auto-lang`、分支`plan-987-dev`；本轮未创建。后续开工先核注册/owner/分支与WIP，存在原树则复用、缺失才按流程创建；跨仓同组每Plan每仓唯一树，隔离试删也用原树，不另建复制仓或链接。簿记留主检出，实现和构建测试在专属树。

PREP沿T-01对应边→T-02/03工具/解耦/隔离试验→恢复核对→T-05/06切片独立审交。FINAL重绑985/B与986来源后T-01/02/03正式退役、T-08/09重建重装→T-04→T-05/06/07完成；原最终义务及清理门保持。每阶段复用原唯一树，不为试删另造树或复制仓。
材料唯一目录 `D:/autostack/plan-artifacts/plan-987/`，开工登记owner/用途/在途；本轮未创建。不可另建attachments/证据仓目录，不留第二套target/SDK副本。


本轮细化交接：原任务ID/阶段/进度保持；T-01须在依赖实现前把本轮具体输入/类型/旧新check与未决来源冻结；T-02/T-03/T-08/T-09/T-04分别落实对应V-DETAIL-01..04与原所有验证。分析/格式/性能/发行包沿各自职责，不把例子复制成另一执行器或新框架。未决改变既有公共语义/预算/来源门则具名修订，不静默缩分母。


## 9. 复审记录

2026-12-04 `stage: new/revision | PLAN-987 r15 | outcome: pass（规划静态核对，非实现复审或产品PASS） | next: work/T-01（PREP切片）`。本轮依据用户确认修订；新增§5 PREP/FINAL输入、允许合入边界/隔离试删恢复/防循环，§6四项V-PREP与§7三项AC-PREP挂原任务。原9任务ID/顺序/勾选、drafting/0进度/最终depends_on和历史收据保持。未执行任何新增检查、未建树、改源码/测试/已验Spec、禁用/删除旧链、构建、安装、切默认、合入、归档或签阶段。后续work按本revision核正式输入及唯一树，既定提前准备方向无需重复裁定。

文档静态校验与986 r15同步：18个原任务、章节/历史记录保留，7项准备验证和6项准备验收有原owner映射，引用/表格/固定组及6节点7边阶段图检查通过，目标文件行尾检查通过。仅验证执行合同；隔离试删、恢复、真实可达性与FINAL终验均未执行。

2026-12-02 `stage: new/revision`，`outcome: pass`（规划自检）。依据用户授权对接 PLAN-985 r45 最终测试审计，原状态、任务、进度和历史收据保留。新增收据和区分性验证在原任务实施时执行。

### 2026-11-17 CONFIG-ACE-B规划交接（r12；非实施验收）

stage: new/revision | outcome: pass（规划合同预检） | 本轮用户仅授权补承接/设计/接口/验收及排程；未work/建树/运行测试/探针/构建/合入/归档/派agent。GAP-982-CONFIG-ACE由982原B-CONFIG两仓端到端承接，能力本身保持未实现；本包按§5–8现任务生产或接收，不新增Plan/任务，不改已验A收据。下一步须未来实施指令，982先B-CONFIG-I全链前探/接口与原输入冻结，再V→独立R→正式phase交接；其他owner按所用正式来源接。

取材和静态核验：7计划123原任务ID/顺序/勾选与状态/进度保留，语义revision各增1；仅982补已交967/979直接基础依赖。9个配置判别Case/4个能力AC、typed接口/值语义/预算/生命周期/原用例映射与Spec候选已列；24节点30边阶段图无环，新增本地链接可达，18份源码/Spec/归档/计数器身份不变，目标文档git diff --check通过。旧无owner快照/route C/执行回执作历史保留，不把规划PASS当真实能力或独立产品review。M2A-08 r29/95c7fbad8冻结不变。

2026-11-16 M2-PARITY-STAGED 规划静态核验：31份设计/计划779处本地链接有效；20份原计划232项任务的ID/总数保留，新增1067/1068共20项待实施任务。980并行work将12/29推进15/29（B-NATIVE-I/V/R），本轮保留其真实进展，未回退勾选。可达158份Plan无缺失/依赖环；985新增1068仅为B最终依赖，A→AAC/补齐→B收口的任务阶段图无反向整包等待。章节/表格/围栏、git diff --check通过。仅规划检查，不是产品或独立实现review PASS；未改已验Spec/归档历史、未构建或运行Windows/Linux测试、未启动AAC。

2026-11-16 stage:new / r10：追加SD/V/AC-B-PARITY，保原任务与0进度。最终三端门消费1068，A2C完整对齐增强、完整AAC代际签章不强加本包；本轮只规划，无实施或安装/退役验证。

2026-11-16 stage: new/revision | PLAN-987 r9 | 用户明确修订M2目标范围：Godot脚本/场景/工程支持后置，TS/JS保生产消费闭包。新增验证未执行；既有已交证据按其旧范围/身份复用，不能证明新范围检查。原状态与实际已完成任务保留；本记录非产品/独立实现review PASS，不授权实施/清理或恢复目标。

2026-11-15 STD-LINUX-POLICY 静态核验：18份设计/计划717处本地链接有效；11份原计划115项任务的ID/勾选/状态/进度与原依赖保持，974仅T-08正文收紧默认transport来源，另增1063为drafting 0/8。新1063可达139份计划无缺失/环，不为能力建设增加反向依赖；章节、围栏与表格列宽检查通过，git diff --check退出0。仅规划静态结果，非独立实现review或产品PASS；本轮未改产品代码/测试配置、未构建/执行Windows或Linux测试，canonical Specs与归档历史未改。

2026-11-15 stage:new / r8：按用户最新裁定修订Linux验证时序、移交1063与自有普通库边界；不变原任务ID/状态/进度/Windows门，保Linux原分母及独立oracle。原已完成证据不因本条重记通过；未实施或运行测试，规划静态结果另记。

2026-11-12 stage:new / PLAN-987 r7：按963标准补本包具体输入/独立预期、类型与模块职责、旧源/check映射及V-DETAIL-01..04。保原9任务/全部AC与V/依赖/阶段/预算和drafting 0/9；只做文档与源码静态核对，不实施/建树/生成fixture/运行/派agent/合入或发布。已有研究/已归档成果复用，新增草图不冒已有API或产品支持。

2026-11-12 本轮规划静态核验：32份合同原505任务ID/顺序/进度、全部旧AC/V/Spec-delta及原依赖/阶段/预算保留；新增128条V-DETAIL待实施验证，未生成任何测试源码。505处本地引用/围栏/0–10章节/原任务映射核对通过，跨四仓可达222份Plan的显式依赖无缺失/环。只证明规划结构与取材来源，不是旧VM/新ACE运行或独立产品review PASS；959–962归档和963r5未改。

2026-11-12 stage=new / r6：按用户标准库/FFI方向补LIB-M2-07/08本包义务，绑定原任务与新增AC/V/SD；任务ID/总数、原AC与阶段门保留，drafting零进度。只修改规划，未实现/运行/签章或改变M1。

2026-11-10 stage=new / r5：直接整理§2与§8当前执行合同，A/B清单分组、最小前置与阶段交接明示，消除旧单阶段总顺序/旧批次数量的冲突。保全部9个原任务ID/原AC、drafting与0进度；未新增实现任务/用例/编号。仅文档核对，未施工/运行产品/独立实现review/阶段fold或归档。

2026-11-09 stage=new / r4：正式按M2-B拆任务归属、补AC-PHASE/V-PHASE/SD-PHASE，当前0/9；原AC/T及历史记录保留。只做文档静态预检，未施工/跑测试/独立实现review/合入或签阶段。

2026-11-09 r3范围修订：新增T-09..09、AC-07及V-09..09，按Design56正式接M2 FFI/新版标准库责任，0/9。stage=new；仅文档合同与静态预检，非实施授权、产品验证或独立实现复审PASS。旧r1/r2/r3记录为历史。

2026-11-06第二轮计划复核：r2，新增T-08/AC-06/V-08并修依赖/阶段边界；0/8，未实施。此前0/7记录为历史。stage=new；方案修订已写入，implementation仍待正式前置/有界决定与实施指令；非独立产品复审PASS。


2026-11-06：stage=new，revision=1，outcome=blocked（实施前须依赖正式交付、T-01接口与跨仓执行门冻结，并取得实施指令），next=按路线依赖进入work。文档静态检查另记路线；非产品或独立final review PASS。0/7。

本轮规划静态预检：当前任务ID/总数、原已完成项与状态保持一致；仅977撤出GD/SCENE六项、982撤出GODOT三项，原条目及AC/V留§9历史；0–10章节、代码围栏和本轮新增本地链接已核。归档959、`.next-id`及两份取材canonical Spec的SHA256与读前一致。本记录不代实施/运行或独立产品复审，新增V行仍未执行。

2026-11-16 stage:new/revision | PLAN-987 r11 | outcome:pass（规划可执行合同，非实现/认证PASS） | 9原任务/0完成与最终原门保持；明确三波→OS→候选→安装→退役来源与阶段，不新增Plan/安装产物 | next:由原owner依新阶段/真实来源接续；本轮只规划，不实施/建树/测试/合入/清理/恢复目标。

本轮规划静态预检：14份计划/设计/路线文档，8份Plan共230个当前任务；仅980新增B-AV-I/V/R三项并按完整W3范围重开原RUST三项，旧AXR0收据保留；981仅核正原SOURCE三项已交的滞后计数。全部原任务ID/其余勾选、各Plan状态与整包依赖列表保留；新增本地链接/锚点15处、章节/表格/元数据计数/验收任务映射及行尾检查通过，A最小→A出口→W1→W2独立交接→W3→OS→候选/安装/退役阶段图16节点18边无环。原GUI/Widgets/Notes-Clock/语言/库/产品义务有具名阶段与原owner，不以延期冒PASS。仅文档预检，未实施/建树/运行测试或窗口/签阶段/合入/清理/恢复目标，未写源码、测试资产、canonical Specs或取号计数器；他会话并发修改不由本轮回退。

## 10. 待澄清事项

### r15执行就绪与后续决定

PREP审计已经本轮用户确认，不等待985/B、986或再次确认准备方向；本次仅修订，后续work从T-01实际引用/构建/安装链开始。可保留的中立模块、生产/历史边界、实际删除顺序和影响组由T-01在现承诺内有界决定；无法证明的引用保unknown并挂owner，不盲删。预演发现能力缺口回原实现owner，不扩大本包为另一1068。变更支持范围/兼容承诺需具名决定；FINAL硬前置仍为985/B与986相应正式结果。拆包若确有需要，沿原§10逐AC移交具名后继并保本包终验，不以准备盘点替退役。

Godot是否属于本次M2、是否等Godot环境已由用户明确：不属于、不等待。生产TS闭包由原T-01/实际consumer冻结，规范允许的合法构造不得因没Demo而省略；独立TS额外产品面不自动纳入。本轮不要求再次裁定相同目标范围。

T-01负责未决实现策略/平台provider/真实入口和资源门，缺决定不得进入依赖实现；无需为等价内部实现重复审批。若领域现行Spec与原行为冲突，记录最小输入、双方结果与建议，不私改expected。
本包涉及批量产品/目标时，T-01按独立可验证consumer拆执行批次；若需要多个中等Plan承载，必须在本Plan修订中逐AC迁移到正式后继，保持本包终验责任和分母，不能以一份盘点替全部交付。

### AutoShell PLAN-086 退役消费约束（2026-12-04）

- AutoShell 显式 `--script-engine av` 已在 Windows x64（`ace_script` 27/27、`ace_repl` 6/6）与 Linux x64（`ace_script` 25/25、`ace_repl_linux` 3/3）均验证 AutoVM `initialize`/`register`/`dispatch` 零计数，且同版二进制 `--script-engine autovm` 正对照可触发全部三个观察点。
- `crates/auto-lang-ace-host` 已移除 crate 级 `#![cfg(windows)]`（`bf9512fb7e`），`shell_bridge` 在 Linux/Windows 可移植；`ace-abi` F0 provider 车道仍为 `#[cfg(windows)]`。macOS 仍待实机验证后方可纳入全平台旧执行器退役分母。

## 11. 收尾验证与复审记录（2026-12-07 FINAL）

- **独立复审结论**：`VERDICT: approved`（`docs/plans/reports/987-independent-review.md`）；交付报告：`docs/plans/reports/987-delivery.md`；规范沉淀：`docs/specs/ace-migration/m2-retirement.md`（SHA-256 `9023a03ca21b4534`）、`replacement-scope-and-evidence.md`、`backend-assembly.md`、`auto-bindgen/project.md`。
- **四仓落主（`--ff-only`）**：`auto-lang@e963353073`、`auto-man@a517f04`、`auto-musk@d6b0abd`、`auto-ui@a0d743d7`（`master`）。
- **关键实证摘要**：
  - `auto-lang` 移除 `crates/auto-vm` 与 `auto-vm` 组；`retirement_gate_987.rs` 5/5 PASS（`3.40s`，单测 `<= 10.000s`）；`ac_text_runtime.lib` `F1A0AC9A...`、`ace_collections_runtime.lib` `C49B0455...`。
  - `auto-man` 将 `ace-candidate` 纳入 `default`，移除 `AutoInterpreter`（`A-11`），无额外特性构建 `auto.exe`（`D27C3D29...`）与 `--all-features` check 全绿。
  - `auto-musk` 退役 `vm_backend.rs` 与 `MUSK_BACKEND=vm`（`D-984-10`）；`auto-ui` 退役 681 文件 `sdk/frozen` 与 `.sdk-source/`（`K-02`/`C-08`/`UK-06`）；移除 `C:/Users/zhaop/.auto/libs/stdlib` Junction（`K-06`）。
  - `run_p987_e2e.py` 全绿（不设 `AUTO_ACE_CANDIDATE=1`）；`ace-abi` `f0_t16_mix07` 2/2 PASS（`6.08s`）；固定组 `infra-fixed`/`ace-m2-build`/`generated-delivery-controls`/`integration` 全 PASS；`master` 上 `obligation_ledger` 8/8 PASS（`0.14s`，`159 landed / 3 pending / 0 inflight`）。
- **具名边界**：Linux 标准库验证维持 `deferred-required / NOT_RUN (owner=PLAN-1063)`；Godot/Jet/Ark（`B-04`/`B-06`/`C-05`）延期至 v0.7/M3。
