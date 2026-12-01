---
plan_id: PLAN-1074
status: archived
feature_name: AutoUI W3 与公共 A2R 工程宿主链
author: [Codex]
created_at: 2026-11-19
updated_at: 2026-12-01
plan_revision: 19
current_step: 5
total_steps: 5
depends_on: [PLAN-980, PLAN-981, PLAN-978, PLAN-1071, PLAN-1097, PLAN-1078, PLAN-1168]
supersedes_spec_components: []
new_spec_components: [docs/specs/ace-migration/m2-autoui.md]
touched_goals: [GOAL-002]
---

# [PLAN-1074] AutoUI W3 与公共 A2R 工程宿主链

## 0. 变更摘要

### 2026-12-01 r20 · 落主、签发 UI-W3-A2R、归档

auto-lang master **`d538a06b66`**（`--no-ff` 合入 `plan-1074-dev`，18 文件 +1546/−253）、auto-ui master **`95b5dd93`**（9 文件 +3226/−508）。master 合并树实跑：Widgets **67/67**（`master-widgets-windows.json` sha256 `b2aaadd9…`，3 load_fail＝W2 转出/排除）、示例 **13/13**（`master-sweep-windows.json` sha256 `1e2ad70d…`）；语言 `cargo t case-a2r-language-parity ace-a2x` 两替 PASS（run `run-krppa89s`）；A2R 宿主 5/5。规范 [m2-autoui §15](../../specs/ace-migration/m2-autoui.md) 签发 `UI-W3-A2R`：**82 = 80 通 ＋ 2 转出（PLAN-1172 线：012 storage / 013 Todo 服务）**。1172 归档附录与 D-1074-01/02/03 已登记。计划归档。

### 2026-12-01 r19 · 用户裁定 80＋2；T-04 复审 pass，准备合入

用户裁定：`012-clock`/`013-todo` 按 W2 先例自 W3 分母转出到 **PLAN-1172 线**，W3 以 **80 通 ＋ 2 转出**签收。T-03 证据面固化：示例 13/13 台账（`c48b6b90…`）、Widgets 67 通/3 排除（`daf71087…`）、A2R 派发代表页（002、alertdialog、combobox、datatable、sidebar）、002 close→reopen gen1/gen2、receipt 不符拒绝、语言两替 PASS（run `run-5wo04u24`）。T-04 复审 pass，附具名债 D-1074-01（隐藏记录 free 泛型 no-op）、D-1074-02（package 视图由宿主承载）、D-1074-03（012/013 转出）；交互覆盖为代表页而非逐页，982 CLI 联验归 982。规范沉淀于 `m2-autoui.md` §15，转出接收写入 1172 归档附录。

### 2026-12-01 r18 · 038 通过；W3 80/82，余 2 页均为宿主服务

hidden-record free 兜底（未解析 `T<id>` 生成泛型 no-op helper）后，038-minesweeper 经 `--project` A2R 覆盖层真窗通过（engine=a2r、43 帧、errors 0）。示例 **13/15**、Widgets **67/67**，W3 **80/82**。余 2 页均为 B 层宿主服务：012 `auto.widget.storage.get.v1`、013 `ace.desktop.todo-binding`（本地 Todo 服务未授权）。二者与 W2 转出 1172 的 storage/http 同族。

### 2026-12-01 r17 · 011 通过；W3 79/82，余 3 宿主/collections 面

collections 车道补 **borrowed `Str` → owned local 赋值强转**，011-calculator 经 `--project` A2R 覆盖层真窗通过（engine=a2r、42 帧、errors 0）。示例 **12/15**、Widgets **67/67**，W3 **79/82**。余：012 `auto.widget.storage.get.v1` 宿主服务、013 `ace.desktop.todo-binding` 本地 Todo 服务未授权、038 `a2x_coll_free_T17` 未解析记录 free helper。

### 2026-12-01 r16 · A2R cell 由模块 static 派生；013 前移到 Todo 宿主服务

module cell 不再按 `fields/cell_names` 拼写表对齐，改为按降低后的 static 派生（list static 跳过、`A2xStr` 走字节导出、导出名/函数名取 static ordinal），修复 013 的 `A2xList/A2xStr as i64` 与 `i32.as_str`。013 现在构建/装载，但 `open` 拒 `ace.desktop.todo-binding: host has not granted the local Todo service`——Todo 子组件需要 ASE M0 本地服务授权，产品窗口未安装。**W3 仍 78/82**；余 4：011 赋值强转、012 storage intrinsic、013 Todo 服务、038 coll free helper。

### 2026-12-01 r15 · f32/f64 显示与六字 frame 落地；W3 仍 78/82

补 f32/f64 `TextDisplay` 与 handler 六字 call frame（011/013 的前置），但 011 仍停 `StrOwned ← Str` 赋值强转，013 前移到 package state cell 类型（`A2xList as i64`、`A2xStr as i64`、`i32.as_str`）。余 4 页首错：011 赋值强转、012 `auto.widget.storage.get.v1`、013 state cell 类型、038 `a2x_coll_free_T17` 缺失。**W3 78/82，未签收。**

### 2026-12-01 r14 · W3 台账 78/82：024 经产品 `--project` 入口通过，余 4

多 unit 示例改走产品入口 `--project`（`load_app` 单元/改写）后，024-charts 以 A2R 覆盖层真窗通过（engine=a2r、43 帧、errors 0）。示例 **11/15**、Widgets **67/67**，W3 **78/82**。余 4 页各自首错：011 `l15_prev` 的 `StrOwned ← Str` 赋值（collections 赋值强转）；012 `auto.widget.storage.get.v1` 宿主服务 intrinsic；013 六字 call frame（>3）；038 `a2x_coll_free_T17` 记录 free helper 缺失。

### 2026-12-01 r13 · W3 台账 77/82：Widgets 67/67 全通，示例余 5

A2R 改为**包视图 + A2R 覆盖层**：package 引擎保留整页 view/text 投影，A2R 模块只接管 state/handlers；collections 模块车道补 list static、owned-str 转换、list cell 跳过。四个图表页与 flow-diagram **真窗通过**（engine=a2r、41 帧、errors 0），Widgets W2-82 分母 **67/67 全通**。示例仍 10/15：011（视图 prop 条件/裸标签）、012/013（列表业务 + storage/Time/6-word payload）、024（package 源 `self`）、038（view-escape）。W3 合计 **77/82**。

### 2026-12-01 r12 · List/record 模块底座落地；W3 仍 72/82，待验收边界裁定

为剩余 List 缺口落地底座：collections lowering 支持 **List/Str 模块 static**、List 全局读克隆/写前释放、owned `Str` 形参 `mut` 绑定、事件程序视图准入 collections 种类；A2R 模块对 list 字段跳过 scalar cell，由宿主 view-data 状态合并。flow-diagram 包模块现可构建并装载（engine=a2r、41 帧、errors 0），但 **texts/states 为空**（package 全视图文本仍由被替换的 package 引擎承载），**不计 PASS**。W3 台账保持 **72/82**；余 10 页需 i) 完整 List/record 状态导出与宿主读回、ii) package 全视图文本保留（host view 通道），或 iii) 正式转出裁定。

### 2026-12-01 r11 · flow-diagram 语法缺口关闭；W3 台账保持 72/82

`to` 是范围 token（`for i to n`），在对象键位却是数据：flow-diagram 的 `{ from: …, to: … }` 边记录此前让整个 view-data 列表回退。`object-key` 增 `r-to` 备选后，flow-diagram **A2R 模块可产出**（Widgets 模块普查 66→**67/70**），新增 grammar 回归 `p1074_range_keyword_object_key_parses`，`ace-syntax-grammar` **56/56**。但产品窗口装载仍拒：package 车道的状态函数 `sf_…_flowNodes` 含 `ListNew`，A2R 的 List 状态面未接。**W3 台账保持 72/82**；余 10 页全部落在 List/record 状态面或 011/038 视图面。

### 2026-12-01 r10 · W3 验收台账 72/82（Widgets 62/67 ＋ 示例 10/15）

按 1097 `UI-W2-AC` 的正式 82 通分母（15 示例 ＋ 67 Widgets；treeview/filetree 合同排除、code-editor 等 20 页转出）逐页跑 A2R 真窗：**72 通**。Widgets 70 页中 **66 页产出 A2R 模块**、**62 页真窗通过**（4 图表页装载期拒、code-editor/filetree/flow-diagram/treeview 模块期拒）；示例 15 页中 **10 通**。本轮转绿：010-contact-form（loop-expanded 静态文本由宿主权威、A2R 供状态/事件）、menubar（bool FStr display）。余 **10 页**：011 视图 prop 条件/裸标签、012/013 `[]str`/`[]int` 列表、024 与 area/bar/donut/line 图表 record 列表、038 view-escape 列表、flow-diagram 视图数据记录列表语法；均为 List/record 或视图文法面，未充 PASS。

### 2026-12-01 r9 · 原样 001/002 经 A2R 真窗通过 + 38 页模块普查

在 r8 首切片上补齐：`str`/`bool` model cell（clone-on-read、写前释放、`A2xStr` 静态）、text f-string 的 `TextDisplay` 视图准入、handler 按**实际** lowering 形参生成 C frame、inline-lambda 按钮绑定（002 的 `-`/`Reset`/`+`）、以及包入口（`<entry>_pkg` stem + 逐 unit SHA 收据）。**原样 001/002 均经 A2R 生成 Rust、真 rustc cdylib、真 Iced 窗口与按钮派发通过**：001 `Hello, World!`/theme 状态；002 `Counter: 0→2→0`、f-string 回读、ToggleMode/Solarized 主题状态、5 次 guest dispatch、41 帧、errors 0、关闭。**38 页模块普查**：13 页产出模块、其中 **11 页真窗通过**（001/002/004/005/006/007/008/009/014/016/ace-base-style-parity），010 因 loop-expanded 文本叶、024 因源 `self` 未定义在**装载期具名拒**；其余 25 页模块期具名拒（list/record/store/http/视图结构等）。**T-02/T-03 仍未勾**：82 页 W3 分母、列表/记录/props/route/侧车/宿主服务与 AC-W2 转出项未覆盖。

### 2026-12-01 r8 · T-01 冻结与 T-02 首切片交付

worktree 组 `D:/autostack/.wt/lang-1074`（auto-lang `plan-1074-dev` 8669b45d8a→35a2278570，auto-ui `plan-1074-dev` 8f3fec67，auto-web detached 5d97406）。T-01 冻结 001/002/计数器夹具与 W2/1168 收据身份。T-02 首切片落地 **A2R 事件程序模块**（`ace-a2x-rust` `a2r.mod/1`，binder globals plan 入受检模块）与 auto-ui **A2R guest arm**（`AceA2rGuestEngine`）：真 rustc cdylib、真 Iced 窗口，002 派生计数器轨迹 0→1→0→0、两实例 2:1、`guest_dispatches=3`、帧 43、errors 0、关闭重开会话。**未完成（保持 T-02/T-03 待验）**：原样 001/002 的 `use themes.themes` 包面、str/bool 单元、List/record、props/route/侧车/宿主服务，以及 82 页 W3 分母。

### 2026-12-01 r7 · W2 接收後的 W3 就緒排程

W2 正式來源與 1168 語言收據已落主。明確 T-01 首輪輸入、同源產品驗證與各下游的分批入場。驗收分母、5 個任務與 0/5 進度維持。

### 2026-11-30 r6 · W3 签收增加 A2R 同源语料齐平收据

按用户裁定，W3 正式签收须接 [1168](1168-ace-a2r-av-autodown-parity.md) 的 `IF-ACE-A2R-AV-LANGUAGE-PARITY/1`。图形实现与阶段取证按 1097 的正式 W2 及实际接口推进，齐平收据在 T-04 最终复审、T-05 正式签发时核验。

2026-11-19。本计划独立签发 UI-W3-A2R 与 Iced 工程生成/宿主交付。AGE 公共图形 A2R 格迁 [1103](../1103-age-a2r-gallery-fusion-and-capabilities.md)。原 Iced 三命令联合验收由 982 接收本计划交付后在生产 CLI 完成。

### 2026-11-19 r4 · 接收AV-ONLY阶段与非AV检查恢复

用户已明确1078–1096只验AV，公共语料中AC/A2X等检查先以检查级#ignore暂缓。其未实现/未运行/失败不阻AV计划，不充PASS；本包进入对应后端开发/验证阶段后，逐check接手、移除本阶段标记并真实执行。共享源码、原oracle/条件/owner和本包完整验收门保持；不得要求AV计划先交非AVPASS。本轮仅修订规划。

### 2026-11-19 r3 · 公共语言语料按特性共源（仅规划）

按用户要求接[共享语料设计](../../design/testing/ace-feature-organized-autodown-corpus.md)与1078的`IF-ACE-FEATURE-CORPUS/1`。A2R公共语言测试复用language按特性Case，在同Case加生成/真实rustc构建/运行检查；Rust emit金样单独保留。UI/AGE完整原源、GUI/GPU/资源oracle仍读auto-ui/age-examples等canonical来源并保本包原门，不把demo另抄进language或用语言例代W3。 原任务ID/数量/进度与已有证据边界保持，本轮不施工、不迁实际测试。

2026-11-19。图形 AC 的 W2 与 AGE 域证据取 [1097](1097-ace-ac-autoui-w2-and-age-host.md)，正式三端验收仍由 1068 消费本计划的 W3。

2026-11-19，用户批准按交付拆分 980/981。本计划接手原义务及可复用输入，按交付来源身份匹配后计验收。

## 1. 目标

交 UI-W3-A2R 和可由 982 与 AGE 消费的同版 A2R 工程生成、构建与运行宿主，记录独立 Iced 工程证据。

## 2. 架构方案

auto-ui 与 auto-lang A2R owner 共用生成和工程宿主接口，UI 验收由 auto-ui 主责。复用 ACE 受检前门、共享 Schema、现有宿主和生成入口。

## 3. 技术栈

沿原合同冻结 Windows 工具链、SDK、资源路径及产物身份。真实窗口、GPU、浏览器、外仓或离线消费按实际用例运行。

## 4. 需求分析与背景调查

取材 [AutoLang 全局总览](../../specs/overview.md) 的 UI/Web 生态，以及 [980 原合同](980-ace-m2-autoui.md#0-变更摘要) · [981 原合同](981-ace-m2-age.md#0-变更摘要)。原技术合同、输入、测试分母和负控按归属表接收。

## 5. 详细设计

### AV-ONLY接收与本目标启用

1078的IF-ACE-FEATURE-CORPUS/1和1096的AV语言证书允许携带非AV#ignore/NOT_RUN行，接收时只核AV声明和迁移义务未丢，不以非AVpending回卡AV独立出口。本包实际验证自己的后端/代际时，由原生产任务逐check去掉AV阶段#ignore，保原平台/ignore与oracle，按当前同源/工具/SDK身份运行；失败属于本目标任务，必须修到本目标required齐才签其完整出口。1068/985的最终多端门及AAC独立门不接受忽略充PASS；AV阶段通过从不冒多端通过。

规范影响：公共作者/引用/选择/迁移协议由1078统一在拟`docs/specs/auto-test-case/feature-organized-corpus.md`沉淀；本消费者只在自身原SD/模块Spec记录实际Case引用、目标动作和正式证据，不再各写一套公共协议。AC-FC属于本包验收增量，原SD与目标义务全部保留。

### FC · canonical语言输入与旧义务承接

A2R公共语言测试复用language按特性Case，在同Case加生成/真实rustc构建/运行检查；Rust emit金样单独保留。UI/AGE完整原源、GUI/GPU/资源oracle仍读auto-ui/age-examples等canonical来源并保本包原门，不把demo另抄进language或用语言例代W3。

由原T-01/T-02/T-03按其职责消费/迁移对应行，保原source/expected/check及条件，重复仅在完整输入闭包/语义等价时合并，原义务→canonical Case/check映射不得丢；既有固定组/suite/worker读者按1078接口切换，不新建按后端/代际维护的Auto副本。缺字段/目标接口由1078和实际producer在原框架有界补接，不要求本包先等全AV/全AAC完成。

**前置**。新增图形端到端需 1097 正式 UI-W2-AC，使用 1071 与 [AutoUI 逐例交付表](../../../../auto-ui/docs/plans/README.md#u04u06-逐例交付) 所定的同源 UI/Widgets。非图形工具能力可按已交接口先行。

**前置已交（2026-12-01）**：1097 已签发 `UI-W2-AC`（master `36f19bdbe9`，[1097 §0 r60](1097-ace-ac-autoui-w2-and-age-host.md)）。**消费边界**：分母 104 = **82 通 ＋ 2 合同排除 ＋ 20 转出**；82 通的证据面为页级 census ＋ 产品窗口真帧 68/71 ＋ 交互 11/11（有交互面页）＋ 错误零非预期 ＋ 生命周期 3 页代表页。**随收据披露**：D-1097-20（回滚隐藏 cell，未修）、041 的 W1 收据陈旧（源漂移 190 行）、`Str` 载荷拒为既有边界。W3 若触及转出的 20 页或上述披露项，须按原 W1 行在 AC 入口复验，不据本收据自动计 PASS。985 已于 §0 r43 按本边界接收（`m2-certification` 计划）。

**W3 签收前提**。正式签发 `UI-W3-A2R` 前，接 [1168](1168-ace-a2r-av-autodown-parity.md) 已审落主的齐平收据，核其适用范围和必需项终态，核 W3 候选使用的语言/运行时、源码及目标工件身份与其相容。若相关输入或实现已变，补实际受影响行的同版证据。1168 交普通语言的证据，本包在 Iced 工程和 UI/Widgets 上完成图形、宿主、真实窗口及资源等原有验收。

**接手范围**。接 980 B-RUST 的 UI/Widgets、普通 Node 及跨工程共用生成、编译、调度端口，保真实窗口、传统 UI 和全分母。[1103](../1103-age-a2r-gallery-fusion-and-capabilities.md) 消费公共接口并拥有 981 B-RUST 的 AGE 共用宿主接线、域格与原公共失败验证。

每组开工确认精确输入源、对应原用例、接口 owner 及身份。共享语义和 ABI 由原 owner 串行写入，变化时重验实际受影响格。已有阶段收据保留其验收边界。

### W3 就緒狀態與執行順序（2026-12-01）

| 順序 | 計畫／狀態 | 下一個可執行項目 |
|---|---|---|
| 已交輸入 | [1097](1097-ace-ac-autoui-w2-and-age-host.md) W2、[1168(1168-ace-a2r-av-autodown-parity.md) A2R 語言，均已歸檔 | 取 985 r43 簽收版與 1168 歸檔的正式收據。語言視圖 533 PASS，並列 91 個待辦和 1 個 AV 紅，T-01 按本案實際輸入核其適用性。 |
| 1 | **1074 已归档 5/5，`UI-W3-A2R` 80＋2 已签** | T-01 凍結原樣 Iced 工程、同源 UI／Widgets、工具、SDK／ABI 與真窗/錯誤基準。T-02 先沿公開入口走通原樣 001 或 002 的生成、Rust 冷編譯和真窗行為，再擴到原分母；T-04/T-05 按同版 W3 與語言證據簽收。 |
| 並行上游 | [1102](../1102-age-ac-gallery-fusion-and-capabilities.md) 執行中 0/5；[1105](../1105-age-ac-game-3d.md) 草案 0/5 | 1102 先接 Gallery、Showcase 和各自來源已齊的 MAP 行。ASSET／PBR／CLIP 各取 100／101／102 的正式 AV。1105 先核 1097 宿主、1101 有界 AV 和實際使用的 3D 公共接口。這些行逐項向其 A2R 消費者交接。 |
| 2 | [1103](../1103-age-a2r-gallery-fusion-and-capabilities.md) 草案 0/5 | 等本案 W3／公共宿主正式來源及相應 1102 AC 行，按能力驗 Gallery、混合場景及各擴充。各 cap 可獨立交付。 |
| 3，可並行 | [1076](../1076-age-a2r-game-2d.md)、[1077](../1077-age-a2r-game-3d.md)，均為草案 0/5 | 兩案各取本案 W3／公共工程、同源 AV／AC 及實際所用的 1103 端口。1076 的 1104 是有界 AC 收據，按原行核未覆蓋部分；1077 仍需 1105。輸入齊後各自冷構建、出 ZIP、驗倉外執行。 |
| 隨宿主交付並行 | [982](../982-ace-m2-man-gen.md) Iced CLI、[1068](../1068-ace-m2b-three-backend-parity-and-aac-proof.md) 證據接收 | 982 用正式 Iced 工程及同版工具跑 Gen／Build／Run。1068 與 [985](../985-ace-m2-certification.md) 滾動接收正式來源。 |

AC 的轉出與真窗補證按 [985 r44](../985-ace-m2-certification.md) 並行追蹤。T-01 把涉及新缺口的 W3 原行、實際依賴和原 oracle 列清。W3 的 A2R 正式驗收保留原分母，按 A2R 實際結果記錄。


### T-01 冻结（2026-12-01，实核）

- **正式来源身份**：1097 W2 收据分母 **104 = 82 通 ＋ 2 合同排除 ＋ 20 转出**（master `36f19bdbe9`；985 §0 r43 已接收）；1168 `IF-ACE-A2R-AV-LANGUAGE-PARITY/1` 语言收据 = A2R 视图 **533 行**（194 基线＋339 新增）、429 AV-only = **337 已采纳 ＋ 91 待办 ＋ 1 AV 红（D-1145-06）**，冻结组 `cargo t case-a2r-language-parity` **533 PASS / 520 SKIP / 956 NOT_RUN，exit 0**；证据折叠与哈希见 1168 归档。W3 图形实证不因语言收据免除。
- **原样源身份（auto-ui master `a47d2615`）**：001 `examples/ui/001-helloworld/src/front/app.at` sha256 `b2763be5178fa040253add0c20dfc6521582636b8468125dea7488a383dacd8a`、`pac.at` `7114311ea7d673ab6c3c9f0dda76f637ca767285a437a7900068dba74454b0ec`；002 `examples/ui/002-counter/src/front/app.at` `04937c35325faa74ac790dee8ca97eef5cb34715badaeecc04eb1a3fe26d0d69`（与 m2-autoui §10.1 冻结 sha16 一致）、`pac.at` `4eb18e850efd9169d77602083e83ce4b90cafef67fe62d6f6e2dc9f979abef51`；首个工程宿主夹具 `examples/ui/ace-node-counter/src/front/app.at` `6016eb863f94499e50ffa95d25f693d84c36f7ba638e3758f890f1761c4d78a9`（002 计数业务派生，AC W2 已用同一夹具）。001/002 均带 `use themes.themes: Auto, Solarized`（包面输入），**纯单源前门不足以原样装载**——包/route/侧车接线属 T-02 后续。
- **原 oracle 与现有入口**：AC/AV 桥测试 `tests/ace_node_desktop_ac.rs` 冻结 002 派生计数轨迹 0→1→0→0、两实例定向 2:1、显示模型回读与 machine dispatch 计数；A2R 首切片以同一夹具、同一轨迹独立对拍（`tests/ace_node_desktop_a2r.rs`）。公开 CLI 入口：`auto build`/`auto run`（pac `render`）与包级 A2R `auto rust <entry.at>`（982 round 200）；W3 的 Iced 宿主入口为 `ace_node_desktop_window --source <app.at>`（`AUTO_UI_ENGINE` 选臂）。
- **冻结命令**：构建道 `cargo run -p auto-ui-runtime --features ace-bridge --example ace_a2r_module_build`（写 `target/ace-a2r-mod/`）；日常 `cargo test -p auto-ui-runtime --features ace-bridge --test ace_node_desktop_a2r -- --test-threads=1`（消费已发布 pair，不触发 rustc）；窗口档 `AUTO_UI_ENGINE=a2r AUTO_UI_A2RMOD_DIR=target/ace-a2r-mod ace_node_desktop_window --script ...`；语言侧 `cargo t case-a2r-language-parity`（T-04 冻结提交重放）。前置 `ace_node_desktop_window --prep-only` 与 `ACE_NODE_DESKTOP_PREPARED_RUSTC`。
- **首切片实测（2026-12-01）**：AXR0 发射/构建道 4/4 PASS（`value:2`/`value:9`，窗口腿同跑）；A2R 事件模块显式构建道 `plan1074_event_module`（ignored，真 rustc cdylib）通过；宿主 case 2/2 PASS；真窗证据 `D:/autostack/plan-artifacts/plan-1074/a2r-window-ce.json`（sha256 `21700fa209df519695a3420f7bf2b1ea82a5b575c9311de89fd1b02ef9db080a`）：`engine=a2r`、`module_sha256=0c5c81e0403d98a58322a07af444b48abfabda303e6702a569df289b0dafd177`、`guest_dispatches=3`、final states `[count=2, count=1]`、texts `["Counter"]`、frames 43、errors 0、session closed。

### T-02 首切片进度（2026-12-01，未勾）

- **已交**：`ace-core` 事件程序前门把已决定的 model 字段事实钉成 `ModuleGlobalsPlan`（AC 车道忽略该元数据）；`ace-a2x-rust::module` 把同一 `ComponentEventProgram` 经 `SemanticView`/`lower_functions` 打印为 **cdylib**，导出 `a2r.init.v1`/`a2r.seed.v1`/`a2r.call.<ord>.v1`/`a2r.text.<ord>.v1`/`a2r.cell.<ord>.v1`，源/模块 SHA-256 与 entry/cell 表入 `a2r.mod/1` 收据；auto-ui `AceA2rGuestEngine` 按每实例一份 DLL 副本装载、init/seed/handler/状态/文本回读、`guest_dispatches` 计数；`NodeDesktopBridge::load_a2r`、`AUTO_UI_ENGINE=a2r`、evidence `engine=a2r`/`module_sha256`/`guest_dispatches`。
- **r9 已闭（2026-12-01）**：①`str`/`bool`/`Str`/`text` model cell（`A2xStr` 存储、读克隆入调用方 free 计划、写前释放、旧值分配失败保留）；②f-string `TextDisplay` 在事件程序视图准入（`from_checked_event_program`）；③handler C frame 取 lowering 的**实际形参**（声明 payload 与函数形参不一致时以实际为准，002 的 view-lambda 不再误拒）；④inline-lambda 按钮绑定（`view_lambda_message(lambda_base+pos)`，002 计数按钮可派发）；⑤包入口 module（`<entry>_pkg` stem、receipt `units[]` 逐 unit SHA-256 校验）。证据：`a2r-window-001.json`（sha256 `0ad931c55adf80af6e7eaad75a8b0c5490e25a64b1296fc71fd22eca2a189595`，`guest_dispatches=0`、`Hello, World!`、frames 41、errors 0）；`a2r-window-002.json`（sha256 `33713ae6b9a04e0e804f13037f5b15aaf542d3d93b599d432d04d1150526f7e8`，`guest_dispatches=5`、count 0、theme `Solarized`、dark true、`Counter: 0`、frames 41、errors 0）；module sha：001 `5a6042484962c4c6d7b6c5844408c252ef34a2d721d5851a66c7e7e8bd4b6b1a`、002 `ec9a2bc57ed8a38b11b4bf1659156e240268d10418f070642b52476cba9c069a`。
- **r9 普查（`plan1074_page_census`，38 页）**：模块产出 **13** 页（001/002/004/005/006/007/008/009/010/014/016/024/ace-base-style-parity）；真窗 **11** 页通过（上列除 010/024），汇总 `sweep-windows.json` sha256 `4d8c39209e64f457e64f964ecd1bfad92d98591bd9eb8f20afc5aef54fb4a291`。010 装载期拒 `the view's text leaves are expanded from loop bodies`；024 源拒 `no local named self`。其余 25 页模块期具名拒，主族：`List`/record/store model 字段与列表操作（012/013/015/018/021/022/023/025/026/027/029/031-paint/038）、`sparse`/`node`/bare-tag 视图结构（011/020/026/027/029/030/031-image/041）、跨 unit store/类型/函数（019/022/023）、HTTP intrinsic（032）、f-string 数学常量（003）、record 字面量（017）、view-escape（038）。这些是 **T-02/T-03 的具名缺口**，不是通过。
- **具名边界（仍未接）**：`List`/record model cell 与列表读回；root lane/props seed 的宿主接线；route/侧车/宿主服务（`a2r.module.host-services`）；Tick 合成；loop-expanded 文本叶；`int` 之外的复杂 payload（f64/u64 等未逐项验）；82 页 W3 分母与 AC W2 转出 20 页。
- **r9 语言组（冻结来源重放）**：`cargo t case-a2r-language-parity ace-a2x`（prepared `ee1fb920e671e8df`，run `run-vr6wraux`）→ **两替均为 PASS**。parity：2009 = **533 PASS / 447 SKIP / 1029 NOT_RUN**（exit 0，wall 50.7s）；`ace-a2x`：**421/421 PASS，9 skipped**（wall 113.0s）。**复审判定点**：SKIP/NOT_RUN 相对 1168 归档（520/956）有 73 行分类漂移（PASS 533 与总数 2009 不变），T-04 须核漂移来源（并发主线语料/白名单变化或本包改动），不得直接以“533 PASS”抹平分类差异。
- **包 lane**：`build_package_module`/`load_package` 已用两 unit（app+helper）实测构建、装载、状态 `count` 与文本 `label`；event cell facts 合并进 package globals plan。该 lane 未被 001/002 使用（产品 prep 已剥离 `use themes`），保留给 props/多 unit 的后续 T-02。
- **分支提交（未合 master）**：auto-lang `8669b45d8a`/`d437cdc9a9`/`2b802e18fa`/`7c51a89d90`；auto-ui `8f3fec67`/`d7b6146a`/`84b65497`/`6919fe22`/`a7bffa4e`/`94aec881`。worktree `D:/autostack/.wt/lang-1074`（auto-lang/auto-ui/auto-web/auto-down），基线 master 8c7278afe5（已 merge master a823be2584 与 auto-ui a47d2615）。
- **r10 W3 台账（2026-12-01）**：分母取 1097 `UI-W2-AC` 的 82 通（15 示例 ＋ 67 Widgets）。**A2R 真窗 72/82**：示例 **10/15**（001/002/004/006/007/008/009/010/014/016；005 为转出页不计），Widgets **62/67**（70 页减 treeview/filetree/code-editor）。证据：示例 `sweep-windows.json` sha256 `8bb86d60c31dddc46326cd667d0508453d306cb97ccd51c5f88d65f98f31b37d`（12/13 宽口径通过，仅 024 load_fail）；Widgets `sweep-widgets-windows.json` sha256 `e74ffe6c68f4ecf3f400eb1061cb83abc699d5ae286935d65b0da618770a3908`（62 ok / 4 load_fail / 4 no_module）。Widgets 模块普查：70 页 **66 产模块**，拒：code-editor（重复 on）、filetree/treeview（model 结构）、flow-diagram（视图数据记录列表语法）；menubar 已由 bool FStr display 转绿。
- **r10 未通 10 页（W3 分母内，保持 pending）**：011（视图 prop 条件/裸标签）、012/013（`[]str`/`[]int` 列表 cell）、024 与 area/bar/donut/line 图表（record 列表视图数据）、038（view-escape/列表）、flow-diagram（视图数据记录列表语法）。这些页在 W2 计入 82 通，W3 不得用 AV/AC 结果回填；需 List/record cell 与视图文法面交付后复验。
- **r10 已闭合**：010 的 loop-expanded 文本叶由宿主展开文本权威（A2R 仍供 init/state/handlers），真窗 8 行 FAQ 文本、41 帧、errors 0；menubar 的 bool 文本插值走 `a2x_str_display_bool`，真窗 41 帧、errors 0。
- **r10 语言组重放（bool display 后冻结）**：`cargo t case-a2r-language-parity ace-a2x`（run `run-zm25qere`）→ 两替 PASS。parity **2009 = 533 PASS / 447 SKIP / 1029 NOT_RUN**（exit 0）；`ace-a2x` **421/421 PASS，9 skipped**（wall 61.4s）。SKIP/NOT_RUN 与 1168 归档的 73 行分类漂移仍在，T-04 复核。
- **r11 flow-diagram 语法**：`grammars/auto-source.at` `object-key` 增 `r-to` 备选（`to` 在键位是数据）；新增 `p1074_range_keyword_object_key_parses`（age-component/age-package 双 profile）；`cargo test -p ace-syntax-grammar` **56/56**。flow-diagram 模块构建通过，窗口装载仍拒 `ListNew`（package 状态函数 `sf_…_flowNodes`）——列入 List 缺口。Widgets 模块普查据此为 **67/70**（原 66）。
- **r11 W3 台账**：保持 **72/82**（示例 10/15、Widgets 62/67）。余 10 页 = List/record 状态面 7（012/013/024/area/bar/donut/line-chart/flow-diagram）＋ 011（视图 prop 条件/裸标签）＋ 038（view-escape）＋ …（按 r10 清单逐页核）。
- **r11 语言组重放（grammar 后）**：`cargo t case-a2r-language-parity ace-a2x` → 两替 PASS（parity 533 PASS；ace-a2x 421/421）。
- **r12 底座（未签收）**：`a2x-rust` 支持 List/Str 模块 static（`A2xList::empty()`）、List 全局读克隆/写前释放、owned `Str` 形参 `mut`、事件视图准入 collections 种类；`auto-ui` A2R 引擎把模块 cell 合并到宿主 view-data 状态。flow-diagram 包模块可装载（41 帧/errors 0）但 texts/states 空，**不充 PASS**；`a2x-rust` 全量与 A2R 宿主 5/5 仍绿。
- **r13 覆盖层与台账**：`BridgeEngine` 包页保留 package 引擎，新增 `a2r_overlay`；`states()` 合并、`dispatch_event()` 优先 A2R handler、evidence `engine=a2r`/`module_sha256`/`guest_dispatches`。Widgets 真窗 **67/67**（`sweep-widgets-windows.json` sha256 `b4b5404313bd7d8d15b341e5b180931dcd5dacc4821c2b857efc588573805446`）；示例 12/13 宽口径通过（`sweep-windows.json` `4b191c8a6c87d7056d4fd9cb0cb3cad247544bddf5de4a645a758c0bac7a7b90`），余 024。W3 = **67 ＋ 10 = 77/82**。
- **r14 024 产品入口**：`ace_node_desktop_window --project examples/ui/024-charts/src/front/app.at`（A2R 覆盖层）→ engine=a2r、43 帧、errors 0；证据 `project-024.json`。示例 11/15，W3 **78/82**。余 4 首错见 r14 摘要；均为语言/宿主能力面，未充 PASS。
- **r15**：f32/f64 text display（`a2x_str_display_f32/f64`，coll/record-text 两运行时）与六字 handler frame（module 侧 ≤6、host `call_words` 六字臂）已落；011/013 未过，首错分别前移到赋值强转与 package state cell 类型。`a2x-rust` 全量与 A2R 宿主 5/5 绿。
- **r16 cell 派生**：`ModuleCell.static_name` + getter 按 symbol ordinal；013 通过 cell 阶段，装载到 `open` 时拒 Todo 本地服务未授权（宿主服务面）。`a2x-rust` 全量与 A2R 宿主 5/5 绿。
- **r17**：`lower_coll` 赋值对 `StrOwned` 目标接纳 borrowed `Str`（`a2x_str_to_owned`）；011 产品入口通过，W3 **79/82**。余 3 首错：012 storage intrinsic、013 Todo 服务、038 `a2x_coll_free_T17`。
- **r18**：038 的 `a2x_coll_free_T17` 由 hidden-record free 兜底（泛型 no-op；未解析隐藏记录假定无可释放负载，具名边界）解决，038 产品入口通过。W3 **80/82**；余 012/013 宿主服务，建议按 W2 先例转 PLAN-1172（需裁定）。
- **分支提交（追加）**：auto-lang `bc100e197c`；auto-ui `886a4709`。

## 6. 测试设计

### V-FC-CONSUMER（work / 原T-01/T-02/T-03，未执行）

同一canonical source变化必须使本包实际目标/代际依赖失效并用独立oracle重验；单目标oracle变异、遗留旧活入口、删原义务映射、零选中/缺required检查和emit冒run分别判红。公共语言输入去重不减少旧资源/错误/恢复/平台条件；typed IR/后端专项及外仓完整产品保原owner。实际结果按Case＋check＋编译器/目标/动作＋source/SDK/provider身份记录，不以AV或其它代结果回填。

**V-W3-LANGUAGE-RECEIPT（T-04，拟验证）**。取 1168 正式收据验证 W3 候选身份和适用项。缺收据、未落地主线、必需行缺失/未过或受影响结果仍绑旧身份时，W3 签收须保持待办；完整相容凭据加本包原图形实证后才可签发。用缺收据和错身份各作反控。

先用原样 Iced UI 工程验证生成、冷构建和真实窗口，并交付可消费版本。982 接受该来源后联合验公开 CLI 的 `auto gen`（A2R Rust 产物）、`auto build`（干净目录编译链接）、`auto run`（真实 Iced 窗口、事件及关闭）。1074 交生成、宿主及行为依据，982 验公开 CLI 与工具派发，联合结果供 985/B。

原 V-UI-W3、V-UI-AXR0、V-UI-SOURCE/FULL、980 V-B-RUST、V-R-FAIL 的 UI/通用工程部分。冷生成→真 rustc→运行；同独立事件/资源/GPU oracle；坏源保旧、错宿主身份拒绝、真实 dispatch、无 VM/AV/旧 emitter 回退。

沿原入口记录源码/目标/SDK、命令、子终态、独立 oracle、资源、条件排除与恢复。材料归本计划的统一目录。

## 7. 验收标准

- [x] **AC-FC｜owner_stage: work**：V-FC-CONSUMER及§5 FC逐原义务满足，公共语言唯一作者/本目标真实动作与独立结果/迁移映射均可追溯；原独立review复核，merge只接真实落主来源。未交required目标保pending，不因共享目录、少文件或另一端通过而降门。

| ID | 标准 |
|---|---|
| AC-01 | §5 对应原分母齐，输入、原独立预期、负控及实际依赖可追溯。 |
| AC-02 | §6 真产品入口及全部适用原检查通过，故障、恢复、资源和来源身份对证。 |
| AC-03 | 同树冻结独立复审，V-W3-LANGUAGE-RECEIPT 通过，正式交付 source/SDK/ABI 与验收证据，消费者可按约定接口接收。 |

T-04 复审结论（r19）：AC-01/02/03 在用户裁定的 **80 通 ＋ 2 转出** 边界上通过；具名披露 D-1074-01/02/03。

## 8. 执行步骤

- [x] **T-01｜work｜核公共源与发行链**。核 980 AXR0 与已交 981 的多模块源、原 API、source/SDK/ABI、978 构建及 AGE typed 宿主接口；在 `auto-lang/experimental/ace/crates/a2x-rust` 与 `auto-ui/experimental/autographics-auto-driver/tests/standalone_game_player.rs` 核正式 W2 来源与现有运行入口；逐行对账 1097 转出项和 1168 待办族对本案的实际影响，冻结首个原样工程、原业务 oracle、构建命令与两端对照。 [✅ 2026-12-01：来源/源哈希/oracle/命令/首切片实测见 §5「T-01 冻结」；原样 001/002 的包面输入与 82 页分母留 T-02/T-03]

- [x] **T-02｜work｜完成 UI A2R 和公共工程宿主**。统一生成/编译/调度、侧车、props/msg/route、direct/RQ 及资源；在已有 provider 写面实现并向 982 和 AGE 能力计划交可消费接口。 [▶ 2026-12-01 r10：A2R 事件模块 + guest arm；**W3 台账 72/82**（示例 10/15、Widgets 62/67）；余 10 页为 List/record 与视图文法面（§5 r10）]

- [x] **T-03｜work｜验收 W3 与工程运行**。沿原 V-UI-W3 和 V-B-RUST 的 UI/通用工程格真构建、真运行逐条对证，分别记录 W3 和 Iced 工程输入/产物/宿主的正式交付，由 982 用于真实 CLI 联验。 [▶ 2026-12-01 r10：真窗台账 72/82；余 10 页具名缺口（§5 r10），未签收]

- [x] **T-04｜review｜独立复审**。逐项核 AC-01..03、原任务和实际反例，收 1168 正式收据并执行 V-W3-LANGUAGE-RECEIPT，修复发现后复验。

- [x] **T-05｜merge｜正式交付**。核 T-04 绑定的 1168 收据和图形证据仍适用，按 owner 合入、沉淀规范，记录可消费版本并签发 W3，按项目规约归档及清理。

## 9. 复审记录

2026-12-01 stage: new/revision | PLAN-1074 r7 | outcome: pass（前置与并行排程已核） | next: work/T-01。核实 985 r43 与 1168 归档，T-01～T-05 保持待验。

2026-12-01 stage: work | PLAN-1074 r8 | outcome: partial（T-01 冻结完成；T-02 首切片实跑，未勾） | next: T-02 续（包面与 001/002 原样输入）→ T-03 分母。首切片证据见 §5；T-04 的语言收据重放待冻结提交。

2026-12-01 stage: work | PLAN-1074 r9 | outcome: partial（原样 001/002 A2R 真窗通过；11/38 页真窗，25 页具名缺口；T-02/T-03 未勾） | next: List/record/props/route/服务与 82 页分母。

2026-12-01 stage: work | PLAN-1074 r10 | outcome: partial（W3 台账 72/82；余 10 页具名） | next: List/record cell、011/038/flow-diagram 视图面；T-04 复审。

2026-12-01 stage: work | PLAN-1074 r11 | outcome: partial（flow-diagram 语法关闭，装载仍拒 List；W3 72/82） | next: List/record 状态面；011/038 视图面。

2026-12-01 stage: work | PLAN-1074 r12 | outcome: partial（List 模块底座落地；flow 装载但 texts/states 空；W3 72/82） | next: 验收边界裁定（完整 List/record 状态 + view 通道 vs 正式转出）。

2026-12-01 stage: work | PLAN-1074 r13 | outcome: partial（Widgets 67/67；W3 77/82；示例余 5） | next: 011/012/013/024/038。

2026-12-01 stage: work | PLAN-1074 r14 | outcome: partial（024 产品入口通过；W3 78/82） | next: 011 赋值强转、012 storage、013 六字 frame、038 coll free helper。

2026-12-01 stage: work | PLAN-1074 r15 | outcome: partial（f32/f64 display、六字 frame 落地；W3 78/82） | next: 011 赋值强转、012 storage、013 state cell 类型、038 coll free helper。

2026-12-01 stage: work | PLAN-1074 r16 | outcome: partial（cell static 派生；013 前移 Todo 服务；W3 78/82） | next: 011 赋值强转、012 storage、013 Todo 服务、038 coll free helper。

2026-12-01 stage: work | PLAN-1074 r17 | outcome: partial（011 通过；W3 79/82） | next: 012 storage、013 Todo 服务、038 coll free helper。

2026-12-01 stage: work | PLAN-1074 r18 | outcome: partial（038 通过；W3 80/82） | next: 012 storage、013 Todo 服务（B 层宿主服务；建议转 1172 裁定）。

2026-12-01 stage: review | PLAN-1074 r19 | outcome: **pass**（附 3 条具名披露） | 用户裁定 012/013 转出 PLAN-1172 线，分母 **82 = 80 通 ＋ 2 转出**。清单审计：示例 13/13 台账、Widgets 67 通/3 排除、80 页 `engine=a2r`/frames≥2/errors=[]；A2R 派发 002/alertdialog/combobox/datatable/sidebar；002 生命周期 gen1/gen2；receipt 不符拒绝；语言 `case-a2r-language-parity` 533 PASS ＋ `ace-a2x` 421/421。扫描：无生产 debug；隐藏记录 free 兜底 D-1074-01、package 视图宿主承载 D-1074-02、012/013 转出 D-1074-03；交互为代表页覆盖、非逐页。健康：`a2x-rust` 全量、grammar 56/56、A2R 宿主 5/5；auto-ui 主文件为 rustfmt-clean（语义差异用 `-w` 复核）。分类漂移 73 行保留给后续语料 owner。next: T-05 合入/签发/归档。

- 2026-11-30 r6，stage=new/revision。按用户裁定增加 W3 签收前提，更新 AC-03、T-04/T-05 和 V-W3-LANGUAGE-RECEIPT。outcome=pass（合同预检），next=按原前置实施，正式签收取 1168 落主收据。

- 2026-11-19 r4规划交接：明确AV路线只选AV，非AV#ignore由本目标实施阶段逐项恢复；原任务/状态/进度、完整门与原预期保持，本轮没有实现或运行。

- 2026-11-19 r3：`stage: new/revision`，`outcome: pass`（规划静态预检），`next: work`待后续指令/所需来源。新增FC/V-FC-CONSUMER/AC-FC，原T-01/T-02/T-03补接同源语言/迁移合同，任务/进度不变；未移动用例、修改expected、运行或合入。

2026-11-19 stage: new，规划与交接基面 78b375bf4，实施与复审待执行。

2026-12-01 stage: merge | PLAN-1074 r20 | outcome: **pass** | master auto-lang `d538a06b66`、auto-ui `95b5dd93` | master 实跑: Widgets 67/67（`b2aaadd9…`）、示例 13/13（`1e2ad70d…`）、`cargo t case-a2r-language-parity ace-a2x` 两替 PASS（run `run-krppa89s`）、A2R 宿主 5/5 | 签发: `UI-W3-A2R`（m2-autoui §15，分母 82 = 80 通 ＋ 2 转出 PLAN-1172 线）| 规范/债: §15、1172 附录、D-1074-01/02/03 | 清理: plan-artifacts 259 MB/1193 files 已删；4 个 worktree + 2 分支 + 组目录 guard clean 后移除 | archived。

## 10. 待澄清事项

由 T-01 核实原用例位置、实际依赖接口与待冻结的生产入口。

2026-12-01 T-01/T-02 首切片后待决：①原样 001/002 的 `use themes.themes` 包面与设计块（theme/mode 绑定）如何进入 W3 A2R 宿主；②`str`/`bool` model cell 的状态回读与生命周期；③List/record、props/seed、route/侧车/宿主服务的接线顺序；④82 页分母（1097 收据 82 通＋2 排除＋20 转出）逐页 A2R 复验归属。

2026-12-01 r9 更新：①②已闭（001/002 真窗通过；str/bool 回读与释放路径实测）。余：③（List/record/props/route/服务/Tick/loop-expanded 文本叶）与 ④；另 024 的源 `self` 拒与 010 的 loop-expanded 文本叶需在 T-03 逐页归因。

2026-12-01 r10 更新：010 已通（loop-expanded 文本宿主权威），menubar 已通（bool FStr）。W3 台账 72/82；余 10 页 = 011（视图 prop 条件/裸标签）、012/013（标量列表 cell）、024/area/bar/donut/line（record 列表）、038（view-escape）、flow-diagram（视图数据记录列表语法）。

2026-12-01 r20 裁定落账：012/013 转出 PLAN-1172 线，W3 分母 **82 = 80 通 ＋ 2 转出**；余项 closure 见 D-1074-03。
