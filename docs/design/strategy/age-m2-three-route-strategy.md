# AGE M2三路线统一strategy

**联合 M4 与 AMP。** 复用 [Design 79 的事件样本](../79-amp-unified-meta-programming.md#amp-m4-m6)。在等价绑定环境中，对照普通函数与组件事件内的同一合法调用和错误实参，核对绑定、诊断类别与原文件位置。事件上下文独有的拒绝另列，交给 M5 保留结构化来源。

> **2026-12-13 · v0.6 联合路线。** [AGE 服务边界](../78-v06-aace-and-product-architecture.md#ownership)在 M4 分离普通语言与图形领域规则，M5 解开 `age-ace-session` 对 Rust 编译器私有类型的依赖，M6 验 Rust 宿主反向调用。M8 复验 AV、AC、A2R 的场景、事件、渲染与资源回收。保留 Rust GPU、物理和窗口服务，AGE 全面 Auto 化不阻塞本版。以下为 AGE 局部分期与历史进度。

2026-11-17，target-state v1；**仅规划，未实施/测试/建树/素材/真实模型调用/发布**。本页是三路线的当前统一策略，替代旧M3/M4排期，历史文件名/标签/已交范围保持。架构与任务数据流见[共同设计](../autographics/age-m2-three-route-architecture.md)，引擎详细实现边界见[引擎合同](../../../../auto-ui/docs/design/autographics/age-m2-engine-extension-contract.md)，产品见[AutoForge架构](../../../../auto-forge/docs/design/architecture.md)。980/981 收基础能力，原产品义务按下列计划继续，已交来源沿原身份复用。

## 2026-12-05 当前状态与实施顺序

M2A-08 与 UI-W1-AV、UI-W2-AC、UI-W3-A2R 均已签收。1068 与 OS-064 已正式落主并归档。当前主线是 **984 生态收尾 → 985/B 候选 → 986 最终安装接管 → 987 正式退役**。986/987 的准备切片按各自条件并行推进。

### R1 · 产品迁移、认证与发行

| 顺序 | 计划和状态 | 当前行动与收口依赖 |
|---|---|---|
| 已交基线 | [1068](../../plans/archive/1068-ace-m2b-three-backend-parity-and-aac-proof.md) · 已归档 17/17 | 交付基线 `a7a3f30374`。五后端支持矩阵、AAC CL 证据和原页收据按正式范围交付，985 r47 已接收。 |
| 已交基线 | [AutoOS 064](../../../../auto-os/docs/plans/archive/064-ace-desktop-and-app-migration-batches.md) · 已归档 103/103 | `b6f303a` 完成终验和归档，后续收尾报告随 `110e834` 落主。A01–A30 为 29 个在役 App 和 1 项退役核销。正式桌面、宿主、装配与产品收据由 984、985 和 AG031 消费。见 [OS-064 收尾报告](../../../../auto-os/docs/reports/plan-064-ace-migration-closeout.md)。 |
| 1 · 生态收尾 | [984](../../plans/archive/984-ace-m2-os-apps.md) · 执行中 19/25 | 非 OS 六批均已交。现在接收 OS-064 的 29 个在役产品、A01 退役及桌面组合收据，对齐 959 分母，优先交 AG031 所需的 `B-CLOSURE-V` OS 覆盖切片。`UK-10` 仍待裁定 auto-gen 复活或归档。完成 B-CLOSURE-I/V/R 后走 T-05/06/07。Auto Coder 的既有协议缺口仍按 `D-984-07` 开放。 |
| 2 · 联合认证 | [985](../../plans/archive/985-ace-m2-certification.md) · r48 执行中 6/14 | 正式义务账为 162 行中 137 landed、25 pending。先接 OS-064 最终报告并对账，接着等 984 和其余 B 必验结果，完成同版候选验证、独立复审与 B 交接。安装和退役行按 986/987 的实际进度回填。 |
| 并行准备，3 · 最终安装 | [986](../../plans/archive/986-ace-m2-release.md) · r15 执行中 0/9 | PREP 可按已交输入做发行闭包盘点、封包工具和隔离安装预演。Windows `ash` 已有先行切片。FINAL 接已审落主的 985/B 候选，验全产品安装、升级、回滚与默认切换，再交 987。 |
| 并行准备，4 · 正式退役 | [987](../../plans/archive/987-ace-m2-retirement.md) · r15 草案 0/9 | PREP 可核旧链依赖、推进前置解耦，并在独立树试删后还原。FINAL 接 985/B 与 986 安装/默认结果，再正式移除旧执行链、冻结重建并复验发行。 |

146 交接的五个 App 随 OS-064 已交付。 [1216](../../plans/archive/1216-ace-os064-package-store-frontdoor-and-future.md) 仍为执行中 2/5，OS-064 消费了它已落主的阶段修复。1216 按自己的任务与验证证据继续收尾。

### 多后端补证与产品后继

- [1142](../../plans/archive/1142-aac-cl-compiler-implementation-and-hir-verification.md) 已归档 12/12。[1143](../../plans/archive/1143-aac-cl-three-generation-certification.md) 草案 0/6，可按 1142 的冻结输入安排独立三代认证，具名余量继续按其合同核验。[1146](../../plans/archive/1146-age-component-notes-015-av-replay.md) 已归档：015 原样源的六类 handler 链回放收据取自包面 `--project` + 真实 Rust 后端（D-985-W1-01 已关）；墙③（回放车道展开同组件 handler 调用）按 2026-11-27 裁定不做，是具名缺口。
- [1164](../../plans/archive/1164-ace-language-corpus-expansion.md)、[1169](../../plans/archive/1169-ace-a2py-av-autodown-parity.md)、[1171](../../plans/archive/1171-ac-direct-frontend-parity.md) 及 1222–1226 均已交付，按 1068/985 接收账复用。1218–1220 标准库首批同样已归档，后续扩充按标准库路线推进。
- [AutoMan 005](../../../../auto-man/docs/plans/archived/005-cli-explicit-av-run.md) 已归档 5/5，交付同版 `auto run -r av` 与原 `-r vm` 兼容入口。[AutoUI 147](../../../../auto-ui/docs/plans/archived/147-scatter-chart-and-autocharts.md) 已归档，ScatterChart 产品扩展沿其独立收据使用。
- [AutoOS 075](../../../../auto-os/docs/plans/075-ace-age-single-window-desktop-composition.md) 草案 0/6。064 前置已交，按合同核 986 对应发行或等价正式来源后开工。[AutoOS 077](../../../../auto-os/docs/plans/077-autoscape-native-app.md) 已复审 5/6，[AutoOS 081](../../../../auto-os/docs/plans/archive/081-auto-get.md) 的本地归档稿尚未落主。两案自身状态沿各自文档，OS-064 已交实际产品组合。
- [AutoMan 安装路线](../../../../auto-man/docs/roadmaps/auto-install-roadmap.md) 接续管理 006–008 的安装工具与平台工作。986/987 按实际发布候选消费对应产物。

### R2 · AGE 图形、游戏与联合验收

- AG023、AG029、AG030 均已归档 10/10。AutoUI 103、1102/1103、1187、1191–1193、1105 和 1076/1077 的图形与游戏收据按适用范围接收。
- **[AG031](../../../../age-examples/docs/plans/archived/031-age-m2-joint-acceptance-and-signoff.md) 执行中 4/10。** 现在可接 OS-064 正式报告并准备 T-05 的同版复验。T-05 最终仍要 984 的 OS 分母覆盖切片。该切片齐后可独立完成 AGE 联合验收和签章。

### R3 · AutoForge

**2026-12-13 · R3 更新。** [AutoForge V2](../../../../auto-forge/docs/design/product-vision.md) 以运行中的产品为编辑界面。用户选择 App、2D 或 3D 游戏，输入 Prompt 得到可交互原型，点击待创作入口继续定义功能。对象可通过属性或自然语言修改。 [八份计划](../../../../auto-forge/docs/plans/README.md)均为草案，范围及依赖见[路线图](../../../../auto-forge/docs/strategy/roadmap.md)。

## 后继交付与消费

[980 基础](../../plans/archive/980-ace-m2-autoui.md)和[981 基础](../../plans/archive/981-ace-m2-age.md)收口自身的基础接口和当前联合修复。完整 UI 基线按 [1071 AV 子面](../../plans/archive/1071-autoui-w1-av.md)及 [AutoUI U02–U06 交付表](../../../../auto-ui/docs/plans/README.md#u04u06-逐例交付) 对应完整 AV 证据 → [1097 AC](../../plans/archive/1097-ace-ac-autoui-w2-and-age-host.md) → [1074 A2R](../../plans/archive/1074-autoui-w3-a2r.md) 签三个独立交付。1068 已归档五后端总体验收，985/B 接正式收据。

生产 Vue/Tauri 分别由 [1072](../../plans/archive/1072-autoui-vue-web.md)、[1073](../../plans/archive/1073-autoui-tauri.md) 交付。OS-064 已消费三波并交正式桌面与产品组合。AG031 和 985/B 按原合同接收，关联能力见下表。

Web 线的 [983](../../plans/archive/983-ace-m2-web.md) r28 已终审并于 2026-11-19 四仓落主归档。983 CONSUMERS 接收了 982/EXEC、980/WEB 的适用接口和 980×982 的 002-counter Vue U0 收据，1072 沿同一产物身份接收。[982](../../plans/archive/982-ace-m2-man-gen.md) 已于 2026-12-02 整案交付，包含 Web/Iced CLI 联验与候选 SDK。见 [Web 与 UI 交接顺序](../../../../auto-ui/docs/plans/README.md#web-与-983-交接)。

| 范围 | AV | AC | A2R 与发行 |
|---|---|---|---|
| AutoUI / Widgets | 1071 U01 ＋ AutoUI U02–U06 逐 demo/Widget 的 AV/Iced 阶段收据 | [1097](../../plans/archive/1097-ace-ac-autoui-w2-and-age-host.md) 原生 AC 宿主与 W2 正式收据（104 = 82 通 + 2 排除 + 20 转出） | [1074](../../plans/archive/1074-autoui-w3-a2r.md) 交 W3 正式收据（82 = 80 通 + 2 转出）及 Iced 工程接口。982 已接该接口验真实 CLI |
| Gallery 小 demo 与公共 AGE 场景 | [1075](../../plans/archive/1075-age-av-content-and-fusion.md) G01–G12/原 22 入口和公共会话 | [1102](../../plans/archive/1102-age-ac-gallery-fusion-and-capabilities.md) | [1103](../../plans/archive/1103-age-a2r-gallery-fusion-and-capabilities.md) |
| UI/2D/3D 混合 Showcase | [1099](../../plans/archive/1099-age-av-mixed-showcase.md) | [1102](../../plans/archive/1102-age-ac-gallery-fusion-and-capabilities.md) 对应场景 | [1103](../../plans/archive/1103-age-a2r-gallery-fusion-and-capabilities.md) 对应场景 |
| MAP/ASSET/PBR/CLIP | AutoUI 099–102 各自正式 AV | [1102](../../plans/archive/1102-age-ac-gallery-fusion-and-capabilities.md) 对应能力 | [1187](../../plans/archive/1187-ace-a2r-graphics-host-lane.md) 接 1103 已交基础与四项播放器验收 |
| 完整 Platformer 2D | [1100](../../plans/archive/1100-age-av-game-2d.md) | [1104](../../plans/archive/1104-age-ac-game-2d.md) | [1076](../../plans/archive/1076-age-a2r-game-2d.md) 交 G2 A2R 结果和独立发行包 |
| 完整 Platformer 3D | [1101](../../plans/archive/1101-age-av-game-3d.md) | [1105](../../plans/archive/1105-age-ac-game-3d.md) | [1077](../../plans/archive/1077-age-a2r-game-3d.md) 交 G3 A2R 结果和独立发行包 |

AGE 内容按小 demo、混合场景、完整游戏安排。两游戏各自等本游戏同源 AV、对应 AC 和实际公共接口。跨计划依赖以正式版本的能力或工程交付为准。1102／1103 已交范围按能力收据使用，四项 A2R 图形能力由 1187 接续。切断一项实际依赖时保留具名未交状态。两个发行计划共用打包器时，公共改动先落主，随后按各自角色独立出包。

迁移对账用 981 归档 §0 和 §5–8 的原行 ID。1075 原 T-02/T-03 与 B-CONTENT/SESSION/LANGUAGE/PROOF/FUSION 的 AV 行按上表分到四个内容交付，公共 AV 源/会话只实现一次。1097 原 T-05..T-08 及 AC-AGE 对应行迁 1102/1104/1105，每包独立复审、合入。1074 原 981 B-RUST 公共 AGE 及失败行迁 1103，980 B-RUST 的 UI 与通用工程行留 1074，原 A2R 游戏行由 1076/1077 完成。982 的 CLI 联验、1068 的证据收取、985/B 的原认证和 AG031 的联合关卡继续沿原要求接收。

原 AG029 国风、AG030 光影等按自身合同验产品，所用的公共能力按原能力键消费 1102、1103 与 1187。G2/G3 分别有独立的 AV、AC、A2R 收据和最终 ZIP。

## 1. 三路线、owner和完成谓词

| 路线 | 交付/owner | 当前执行合同与终点 |
|---|---|---|
| R1 生产UI替代 | auto-lang公共语言/后端；auto-ui组件/宿主；auto-os桌面/App | 消费980/981基础接口与1071及后继AV/1097/1074的实际交付：同Schema Node覆盖原ui-examples/Widgets，完整AV→AC→A2R；再OS064全量迁移/984/985 B候选/986安装默认/987旧链退役。不为Hello/widget另开线。 |
| R2 2D/3D引擎增强 | auto-ui公共renderer/typed服务；age-examples内容/独立oracle/联合签章 | 原UI058→AG023→AG029二维首切片；UI080已交→AG030正式光影；新增UI099/100/101/102四扩展AV包，AC 由 1102 已交，A2R 由 1187 接 1103 已落地的宿主基础。AG031 r2保原E/G2/G3/F/真实OS/JOINT并收四扩展三端来源后签AGE M2-ready。 |
| R3 新版AutoForge | 消费 R1 / R2 公共能力，负责产品内编辑、Agent、渐进创作 | 003 验收 App 与 2D 创作，004 验收对应输出，007 独立验收 3D AV，008 验收兼容更新。Forge 不反加为 985/A 或 AG031 前置。 |

三路线共享一个源语言/Schema/资源/渲染体系，**不是三套引擎**。原E/F是R1执行/融合分轴，G2/G3是R2；R3是独立消费产品，不吞并通用Agent/轻量编辑器或现有AutoUI。

## 2. 已交复用与不重复立项

- M1签章/原游戏/Gallery/编辑器完整原分母保留；UI055/059/AG022的研究、固定r187/621项目录不重做。目录是研究覆盖账，不是621个已支持项或本轮621个实施计划。
- UI080已归档10/10，正式0790cdd7；单方向光/单硬阴影/opaque与有限作者链复用，旧路线的3/10等待记录失效。新增PBR包只补多灯/明确BRDF，不重开080。
- UI006/022/034/043的精灵、有限动画、GLB/模型实例/材质和MeshStore/SpriteStore均是基础，不把它们再建一套。UI040/835/837场景编辑/保存/层级是有限原型，提供来源与oracle；不能直接充新版有业务Node/AI创作产品。
- 085/087/088/091/092/093等通用组件由各原owner交付，Forge先用已交最小原生组件子集，专业停靠/属性/资产库有实际产品需求后消费，不为Forge复制控件。
- 新仓auto-forge当前仅README；旧auto-forge-legacy只读保全，不迁移/删除旧产品，不复活旧ledger/specs.json。新产品模块/协议均在新仓后续实现。

## 3. A/B与三波的唯一调度

| 门/阶段 | 允许/交付 | 不等待/不可冒领 |
|---|---|---|
| ACE M2-A | 沿985现行冻结合同的原基础、MIN-A和正式收据；本轮新增图形扩展/Forge不进入A分母 | 不用图形新特性或Forge完成反卡M2A-08；不把本页当已签A |
| A后 W1-AV | 1071 加 AutoUI U02–U06 逐例证据验完整 UI AV；1075 Gallery 后推进 1099 混合，1100/1101 完整游戏最后；扩展按所用正式 host/Schema 字段推进；Forge001需最小文本/按钮/输入/列表/场景端口与事件payload/参数B接口正式齐 | 不等完整UI-W1才交所用早期子集；UI-W1不等全部新引擎扩展/Forge；原暂停任务不自动恢复 |
| W2-AC | 原 UI-W1 后由 1097 交 UI-W2-AC；1102/1104/1105 各接自身 AV 并交对应域 AC；各新图形包在该收据及自己AV/所用域AC接口齐后补同源AC，Forge004 AC同理 | UI-W2不等全部新扩展AC才签；全AAC自举/1068最终T-06不是前置；AV≠AC |
| W3-A2R | UI-W2后1074真实生成/编译交UI-W3-A2R；新扩展和Forge输出在该基础及自身AC/域A2R接口齐后验证 | AV批次不反复编整套A2R图形；现UI080/旧游戏A2R只复用原证据，不据此认全新功能 |
| AGE联合与产品 | AG031原门＋四扩展AV/AC/A2R独立oracle/真实混合/资源/包全齐→AGE M2-ready；Forge AV产品与三端输出分别独立review/fold | 不等ACE整个M2标签或非AGE生态全部迁完；AGE和Forge不互等最终签章 |
| OS/发行退役 | 原三UI波后OS064全桌面/App→984/985 B→986→987；新增AGE扩展只在原真实consumer实际需要时纳相应产品格 | 不把AG031最终签章倒置为W1/W2/W3或OS最小接口的前置 |

原UI058/AG023/AG029/AG030/AG031仍持完整验收责任；AV可按新增阶段条款先独立R/fold，同一唯一树留后续波，未闭整任务不提前勾。四个**新**UI扩展Plan特意只交中立实现＋AV，完成即归档清树；AC 由 1102 已交，四项 A2R 由 1187 完成交付。最终三端责任在AG031精确收据键，不能因新Plan归档丢失AC/A2R。

## 4. 新增引擎包与后续候选

| 包 | 首个正式支持范围 | 明确未包含 |
|---|---|---|
| UI099 MAP | 64×64×2层、16²分块（4空间块×2层）/可见集/同Tick查询与精灵、版本化预算/拒绝/恢复 | 无限世界/逐格VM/完整地图编辑/新物理 |
| UI100 ASSET | 增量静态GLB/.gltf scene/TRS/primitive/material/依赖闭包/共享上传和身份 | 全glTF/压缩/skin/morph/任意格式 |
| UI101 PBR | opaque metallic-roughness选定GGX数学模型、1..4方向灯、唯一shadow caster | IBL/透明/多阴影/完整three.js兼容 |
| UI102 CLIP | 复用已有通用TRS LINEAR/STEP采样；新增统一时钟/播放状态、seek/pause/loop与两clip过渡 | 骨骼/IK/morph/高级物理或动画编辑器 |

骨骼蒙皮、完整刚体/导航、粒子/后处理、更多灯/阴影和跨平台是下一滚动候选，触发条件=真实承载场景＋复用/容量证据＋独立合法/失败oracle；本轮不占号、不伪装已规划全功能。本轮明确将四新增包列AGE M2增强增量required，AG031原全部义务保留并增行接收；不改变M1，不新增985/A前置。所有容量是版本化场景/任务支持域，不把旧8状态/128行/32credits或新样本规模变成永久语言限制；更大规模须先实测/明确合同，不静默抬额。

## 5. AutoForge产品推进

`项目/SourceKey/Revision → 人工或Agent Changeset → 共同compile/verify → 隔离真实预览 → 用户接受 → journal发布/保存/undo → 同源运行/导出`。Agent只提案，产品服务持授权写入；模型自报完成、mock响应或静态截图均不能签产品。

001 交付运行画面选取及 Create / Edit / Play，002 交付上下文提案与真实模型纠错，005 交付三类首屏，006 交付待创作入口的澄清、预览、接受、绑定和项目记忆。已有功能照常运行。003 在保留 Counter 与 AG023 回归的基础上，从空工程验证笔记 App 和 2D 游戏。004 对上述工程先验 AC 再验 A2R，发布包脱离编辑器与创作 Agent 运行。

007 在 006 后独立验证 3D 首场景、实例拾取与语言修改。008 在 001 后验证兼容变更保留状态及失败回退。二者均不阻塞 App / 2D 输出。3D 原生输出另需同源后端实证。各包复用正式语言、Schema、运行和渲染服务，缺口按实际接口归属处理。

## 6. 执行顺序、写面与验收

A先由原owner收口；本次只规划。之后优先R1 AV最小编辑组件与事件接口，同时UI058/AG023 AV、AG029原产品及AG030内容；四扩展依赖为MAP←058，ASSET←043，PBR←080＋ASSET，CLIP←006/034＋ASSET。Forge 依 §5 与 §7 分支推进，使用前核实际 UI、源、预览与域端口。共享grammar/Schema/FFI/renderer按短写窗，不让产品反等其自身终验；GPU/音频/原生输入重门单实例。

每行交`source/asset hash＋Schema/profile＋SDK/host ABI＋backend＋platform/toolchain＋真实command/actual＋独立oracle＋错误/资源/恢复＋正式repo/SHA`。结构检查和“peer-equal”不能代行为。AV/AC/A2R业务语义共享、各端结果独立；AC无AV解释回退、A2R真rustc；零选择/工具缺失/未运行保持明确状态。每计划仅受影响用例，里程碑全量由AG031原安排单独执行，不每次合并40分钟GUI。

## 7. 可执行阶段顺序与并行窗口

以下为阶段DAG，不把frontmatter最终owner并集当开工AND门；每条边指**实际所用、已独立复核并正式合入**的子面，不指在途分支自报。985/A仍按自身冻结分母完成，本页不裁定它已可签。

| 波次/窗口 | 建议顺序 | 可并行/阶段结束 |
|---|---|---|
| A收口 | 原A-required→985 T-A03→独立T-A04→T-A05正式M2A-08 | 当前规划不启动任何work；中立设计/既有准备权限按原合同，不自动恢复AG029 |
| B-AV优先 | 981 EVENT-B/源/资源、980 最小组件→1071 及 AutoUI U02–U06 原例与 Widget AV 收据；AGE 依次 1075→1099→1100/1101 | UI058 AV→AG023 AV→AG029 AV；080已交→AG030 AV；UI100 AV可与058/030并行；UI099 AV等058 AV；UI101与102等100 AV后可按renderer写面短窗并行。它们不等W1全交，但均需各自实际typed接口 |
| Forge 创作 AV | 正式最小编辑接口 → 001 → 002 → 005 → 006 → 003，003 另需 UI058 / AG023 AV | 006 → 007 另需 3D 拾取及源映射。001 → 008 另需状态与资源接口。独立模块可并行，共享入口顺序接入。 |
| B-AC | 1071 U01＋AutoUI U02–U06 逐例 AV/Iced→1097→UI-W2-AC | 1102、1104、1105 在对应 AV＋W2＋最小域接口后分别交 AC；Forge004 AC只等003、W2及实际G2 AC，不等其未使用的新cap |
| B-A2R | 原UI-W2-AC→1074第三波→UI-W3-A2R | 1103 已交 Gallery/Showcase。1187 承接四项图形 A2R；1076、1077 按对应 AC、W3 和实际所用端口验证真实 rustc/运行；Forge004 A2R等自身AC阶段及实际G2 A2R。原已有A2R证据复用，不反复重编 |
| 产品/联合收口 | OS-064 已归档 → 984 生态收尾 → 985/B 候选 → 986 FINAL 安装接管 → 987 FINAL 退役。AG031 接 OS-064 与 984 的 OS 覆盖切片后完成联合验收。 | 986/987 的 PREP 可在正式输入就绪时并行。AGE 和 Forge 各自完成签章。 |

该表说明阶段依赖。当前计划状态及开工安排见页首 2026-12-05 更新。各计划进入 T-01 时核本计划实际接口与实施安排。所有新增API/fixture/包型均为拟定，实际最低负载不成立走needs_replan，保原样本与预期，不悄悄改功能/抬预算。
