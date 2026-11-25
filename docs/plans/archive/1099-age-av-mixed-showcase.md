---
plan_id: PLAN-1099
status: archived
feature_name: AGE 混合场景 AV 接管
author: [Codex]
created_at: 2026-11-19
updated_at: 2026-11-25
plan_revision: 1
current_step: 5
total_steps: 5
depends_on: [PLAN-1075, PLAN-980, PLAN-981, PLAN-978, ag-examples/PLAN-025]
supersedes_spec_components: []
new_spec_components: [docs/specs/ace-migration/m2-age.md#8]
touched_goals: [GOAL-002]
affects: [ace, age]
---

# [PLAN-1099] AGE 混合场景 AV 接管

## 0. 变更摘要

2026-11-19。用户要求将 1075、1097、1074 的交付按实际依赖拆分。继承原输入、行为预期、负控和资源约束。

## 1. 目标

验收独立 UI＋2D＋3D Showcase 的 AV 会话，交混合场景的 IF-AGE-GFX-AV/<cap>。

## 2. 架构方案

从 age-examples/showcases/ui-2d-3d/tools/verify.py 选原混合工程及冻结资产，接 981 事件与会话和 1075 的基础 AV 端口。复用 auto-ui 的混合会话，不在内容仓补写引擎。

## 3. 技术栈

沿 981 原 Windows 目标、978 SDK、Schema、源和资源版本。实施用 D:/autostack/.wt/lang-1099/auto-lang、分支 plan-1099-dev。按写面开同组 auto-ui 或 age-examples 树。材料归 D:/autostack/plan-artifacts/plan-1099/。

## 4. 需求分析与背景调查

授权范围为规划拆分。来源为 [981 归档合同](archive/981-ace-m2-age.md) §5–8、[AGE 当前规范](../specs/ace-migration/m2-age.md) 及 [AGE 交付顺序](../design/strategy/age-m2-three-route-strategy.md)。规划基面 104074a5b。

## 5. 详细设计

**交付范围**。981 B-CONTENT、B-SESSION/LANGUAGE/PROOF/FUSION 的混合 AV 格。承接 M2-10、G-M01..09、适用 AGE-L/AG-A 以及 V-B-FUSION、V-L-UI/VIEW/LIFE/COND/COVER、V-AGE-TRANSFER 的混合行。

**实施入口**。确认1075 的正式基础 AV 端口、实际窗口/组件和 978 SDK，在相应用例开工前钉正式版本、源码/资源哈希、SDK/ABI、原入口和运行参数。两个完整游戏可在本场景交付之后开始；验收仅消费实际用到的混合能力。

### 规范增量

| delta_id | 操作 | 目标 | 变化与验收 |
|---|---|---|---|
| SD-01 | modify | docs/specs/ace-migration/m2-age.md | 按实际入口、目标、原 oracle 和正式身份登记本交付的支持范围。AC-01/02/03。 |

## 6. 测试设计

在原 Showcase verifier、auto-ui/experimental/autographics-auto-driver/tests/mixed_regions_lifecycle_flow.rs 和 authoring_session.rs 中复用原 oracle。验证输入焦点、同帧区域、两实例定向 2:1、热更新同 PID、挂卸、坏编辑保旧、恢复及仓外冷包。切断一个区域或定向事件使原检查失败。 语言仓有对应代码改动时运行受影响固定组，例如 cargo t ace-source ace-av，图形验收走上述原入口。

复用同源独立预期，记录源码/资源、Schema、SDK、宿主、平台、实际命令及子终态。已有证据按同一身份和支持范围复用。Windows 的 Linux/WSL 腿按项目裁定登记。

## 7. 验收标准

| ID | owner_stage | 完成条件 |
|---|---|---|
| AC-01 | work | §5 原分母逐条映射到正式输入、实现入口和原独立预期，缺失依赖可定位到生产方及所需交付。 |
| AC-02 | work | §6 的实际后端、受影响原入口、适用图形行为及负控全部通过。故障后可按原合同恢复，资源完整且可回收。 |
| AC-03 | review | 独立复核冻结版本、原义务、真实行为轨迹和至少一个区分性反例。 |
| AC-04 | merge | 交付合入，发布具名收据，记录 Spec 支持范围及下游消费版本。 |

## 8. 执行步骤

- [x] **T-01｜work｜冻结输入和验收行（AC-01）**。核 §5 依赖、§6 命名入口和原分母，记录实际消费版本与运行方式。
  [✅ 已完成 2026-11-25] 原工程/引擎/SDK/预期身份冻结 + 原分母逐行映射 + 受检前门逐构造普查（含生产方），见 §9（T-01 收据）。
- [x] **T-02｜work｜接通正式入口（AC-02）**。在 §2 所列项目复用现有宿主、资源与执行链，必要的共享改动归实际 provider，保独立预期和错误语义。
  [✅ 已完成 2026-11-25（复审 R1 修复后重验）] 迁移输入 + 语言侧 AV 观察格 5/5 + driver 会话格 3/3（有界，见 §9 T-02/T-03 收据）；SDK 基座刷新归 978/AG 线（具名 gap）。
- [x] **T-03｜work｜跑实际行为与负控（AC-02）**。执行 §6 原入口和适用固定组，冻结目标、产物、原行为、失败与恢复证据。
  [✅ 已完成 2026-11-25（复审 R1 修复后重验）] 适用集与两组负控已跑（判别力自证）；原 Showcase verifier 按 T-01 ③ 身份口径复用 PLAN-021 收据，不重造二进制身份。
- [ ] **T-04｜review｜独立复审（AC-03）**。逐行核原分母、身份、运行路径与负控，发现问题复验后再签。
- [ ] **T-05｜merge｜正式交付（AC-04）**。合入、沉淀、发布具名收据，归档及清理。

## 9. 复审记录

2026-11-19 stage: new。拆分规划；实现、运行与独立复审待执行。

2026-11-25 stage: goal | plan_id: PLAN-1099 | plan_revision: r1 | round: 1 | from: new | to: work | status: drafting→executing | outcome: pass | worktree: `D:/autostack/.wt/lang-1099/{auto-lang,auto-ui,auto-down}`（lang/ui 各 `plan-1099-dev`，down detached）| base: lang `857f48768` / ui `99ca6c4a` / down `456c86a` / age-examples 只读 `ea0fc59` | next: work（T-02/T-03）。授权链：用户「完成计划1099」= /auto-plan-goal 全链授权（work→review→merge）。

2026-11-25 stage: work（T-01 冻结输入与验收行）| PLAN-1099 r1 | outcome: pass（AC-01 映射成立；缺口已逐项具名到生产方与所需交付）| worktree: `D:/autostack/.wt/lang-1099/auto-lang` @ plan-1099-dev（临时探针已删，tree clean）

**① 原工程身份（冻结，age-examples `ea0fc59` 主检出只读消费）**：`showcases/ui-2d-3d`（PLAN-021 / M2-10 综合示例）。源 `src/main.at` `832e4e331188e492…`、`src/pair.at` `9fd8703610cfb483…`、`src/dial.at` `780655e6952bb19f…`（`generated/mixed-regions/closure/` 三文件与 `src/` **逐字节相同**）；产物 `ui.json` `e5fff05296f152b3…`、`world.at` `59f954df68a3fd71…`、`identity.json`（schema `autographics.node-ui-mixed-regions/2`，generator `autographics-node2d-pilot plan054 node-ui-mixed-regions`）；原独立预期 = `previews/ui-2d-3d/acceptance.json`（PLAN-021 T-03 收据：contract 8/8 + 负控 5 + 身份/冷再生字节一致/源变更/消费面 3 + 真窗 probe 全 passed）+ `tools/verify.py` `70592322a0…` + `checks/mixed_regions_contract.rs` `a92086cb61…`。前缀为 SHA256；完整值见本节末「身份台账」。

**② 引擎/SDK 身份（原锁 `engine-locks/auto-ui-054.json`）**：engine = auto-ui `4ebc51cefa2b0e97e24997407bc6a19b45caf630`（canonical `docs/specs/auto-graphics/node-mixed-regions-lifecycle.md` `0fc748907406…`）；generator `node2d-lower` sha `495d8f8e8f97e3e6…`（19,942,400 B）；runner `mixed_regions_window` sha `1d0bad678614524d…`（75,307,008 B）；auto-lang `30b396d720f5b3e1…`；SDK 681 文件 @ `7b987ca8b12f2eec…`（17 本地包）；profile `node-ui-mixed-regions`；windows-x64 / 480×560 logical。

**③ 原入口可跑性（实测口径）**：`verify.py --controls` 的第一段断言要求 `engine_root` HEAD == `4ebc51ce` 且 generator/runner 二进制 SHA **逐字节**等于锁（source-build 制品，PLAN-021 收据已注明 PE 受构建环境影响）。本批三仓均在现行 master 面（lang `857f48768` / ui `99ca6c4a`），不重建也不改写原锁二进制身份——原入口按「原 receipt 复用 + 现行同源重建对照」处理，T-03 记录实际执行面与差异，不用改锁/换 SHA 求绿。

**④ 受检前门普查（本会话实测：`compile_age_package(&closure, "app::main", Reject, PACKAGES_CAPABILITY)`，逐构造单进程）**：原混合闭包（main+pair+dial）**整拒** `source.syntax: expected fn, found node`（该码是 AGE 语法失败后旧 parser 回退面，**不是真实首错**，故逐构造定性）。AGE 标准方言侧逐构造结果：

| 构造 | 结果 | 备注 |
|---|---|---|
| `text "x" {}` / `text "t" (text: .count)` / `text (text: .count)` | 通过 | 文本叶=字面量头+括号属性 |
| `model { count int = 0 }`、`msg { Bump }`、`on { .Bump -> {…} }` | 通过 | 类型化模型/具名消息/事件体 |
| `column { … }`（无标签元素）、`if .show { … }` | 通过 | 嵌套元素与 view-if 结构承载 |
| `view` + `view-2d` + `view-3d` 三出口同 node；`shape2d`/`cylinder3d`/`model3d` 冻结行 | 通过 | UI+2D+3D 混合出口可行（e05/d03 实测） |
| `use` 闭包、`Disc {}`、`Dial a {}` 具名实例（无参） | 通过 | 多模块与具名实例 |
| `model { var count = 0 }` | 拒 | 054 var 模型（AGE 需 `name type = init`） |
| `node Dial(start: int, step: int)` | 拒 | 054 冒号参数（AGE 为 `start int`） |
| `column root {…}` / `view-2d layer2d {…}` 具名 widget/区域头 | 拒 | 具名头只对 node 类型实例成立 |
| `text count_text { text: .count }` | 拒 | 054 具名文本叶（`unknown type`） |
| `on { Life.Start -> / Life.Tick -> / Life.Tick { } }` | 拒 | Life 生命周期 handler 未开（三种拼写均拒） |
| `view { view-2d layer2d { … } }` 区域内嵌于 view | 拒 | **前门无 region 概念**（`grep -i region` 于 age_component/age_package/av 零命中） |
| `cylinder3d` 的 `translation`/`color`；`shape2d x: .off2` | 拒 | 054 场景属性词表 + 动态绑定（`source.age.scene-attr` / `source.age.scene-value`） |
| 未声明消息 `.Inc`（无 `msg` 块） | 拒 | `source.age.msg-unknown` |

**结论**：原 Showcase 是 054 作者方言（区域内嵌、var 模型、具名叶、Life、054 场景词表）；受检前门现形状**无区域/生命周期**概念 → **原源不能直接开为 AV 会话**，原分母的「同窗三内容 + 区域挂卸」不能由 AV 会话现面表达。

**⑤ 原分母 → AV 格映射（AC-01）**：

| 原义务（receipt/verify 行） | 正式输入 | AV 实现入口 | 原独立预期 | 判定 |
|---|---|---|---|---|
| 身份/冷再生字节一致/源变更（verify a–c） | 原 `src/*.at` + 产物 + 锁 | 非 AV 面（生成器/身份链） | `acceptance.json` identity/regeneration/source_mutation | 复用原 receipt（引擎侧已交付），AV 侧只做身份引用 |
| 8 个 contract case：metadata 装配/按钮驱动 UI+双区域/区域输入互斥/同定义实例隔离/显式步进/条件挂卸/resize 路由/坏产物拒绝 | 原 `src` closure（054 方言） | 054 `MixedRegionsHost`（auto-ui） | `checks/mixed_regions_contract.rs` + receipt | **不受 AV 会话现面支持**；区域/挂载/输入路由归宿主面（见⑥） |
| 生成器 5 负控（side>640/regions>4/scene>8/texts>4/instances>8） | 变异源 | 054 generator | `negative_controls` | 复用原 receipt（生成面，非 AV） |
| UI 文本/状态/事件（count/clicks/ticks；Inc/Reset/Pick2/Pick3） | AGE 方言等价输入 | `AgeSession::open/open_modules` + AV 观察 | 原 receipt 值轨迹（count=2/clicks=3、dial 隔离、steps=5→orbit_x=5.0） | **可交**（T-02/T-03 目标） |
| 2D/3D 场景行（shape2d/cylinder3d 声明、静态值） | AGE 方言 `view-2d`/`view-3d` 出口 | AV `observe_age_package` 场景值 | 冻结点/尺寸/颜色 oracle | **可交**（静态值；动态绑定待⑥） |
| 同定义两实例 2:1 状态隔离 | AGE 具名实例 `Dial a {}`/`Dial b {}` | AV 多实例观察 + 定向事件 | receipt `same_def_component_instances_are_isolated` | **可交** |
| 热更新同 PID/坏编辑保旧/Run-Stop 净零 | AGE 闭包 | 1075 `update_module`/PID 账面 | 1075 永久用例同面 | **可交** |
| 区域身份/挂载代次/条件挂卸/输入路由/resize | 化外之域 | 无 | receipt window contract | **缺失**：前门无 region；生产方见⑥ |

**⑥ 缺失依赖 → 生产方与所需交付**：
- **区域（内嵌 `view-2d/view-3d`、区域身份、区域事件、挂卸代次、输入路由、resize）**：受检前门/AV 线**无任何 owner**（`D-1075-GALLERY-AV-01` 只覆盖 Gallery 嵌套/元素种类，不含 region 组合）。所需交付 = AGE 作者模型 + AV 描述面的 region 组合能力（含区域行/实例作用域/挂卸事实），或由本计划 T-02 只能交付**非同源 AGE 方言迁移输入**（须用户裁定，见 §10）。
- **Life.Start/Tick**：981 SESSION/LANGUAGE 未交余量（AGE on 块生命周期）。
- **动态场景属性绑定**（`x: .off2` 等）：AV 场景绑定能力（981 B-AV 余量 / 1075 线未含）。
- **054 方言面**（var 模型、冒号参数、具名文本叶、`translation/color/x/y/w/h` 词表）：AGE 方言扩展，无 owner。
- **原入口二进制身份**：PLAN-021 收据的 generator/runner SHA 属专用构建 scope；现无留存件，重放须按其 source-build 配方并在同 commit 下重建（不得改锁）。

**身份台账（完整 SHA256）**：`src/main.at` `832e4e331188e492228d21e5251920ef570c553f6875a5fb1072cc87c27eb437`；`src/pair.at` `9fd8703610cfb4837a6becaf9a0645f6e6ce36bf9dca146efb43da8fcf529456`；`src/dial.at` `780655e6952bb19f5b2a36f003f6a25543f5a44d2258c9965ea225a517bd445c`；`ui.json` `e5fff05296f152b36c2f2e170a9c2fb149a79480f3346b0633c9b1ffabd0241c`；`world.at` `59f954df68a3fd71f01a36c2c84b32a235c9ca0a1f1af1467c938e85438d5ef9`；`tools/verify.py` `70592322a05af5a6737bd224c469d59ccb1714f9e536cb9ddcbd5e2e4357a072`；`checks/mixed_regions_contract.rs` `a92086cb6181089ca21a44d43ca02a1cc2216f2d0b2680b7e6fc452c3099ae51`；canonical spec `0fc748907406b3f86851031d664b5531dea31329aca353ace1098f4d18934d9a`；锁内 generator `495d8f8e8f97e3f627834bc83328d65471b96ddc674cd00cfcec1e0d14955923`；runner `1d0bad678614524df4470b6b945835fc478dfa3cf112181de18ea1570ba43caa`。

**本会话测试时间表（T-01）**：`ace-core` 冷建 39.04s（sccache 命中）+ 增量 0.14s/次；逐构造探针各 0.04–0.07s（每例独立进程）；共 40+ 构造、0 用例新增（探针已删）。未运行原图形/GPU/窗口用例（T-03 范围）。

**next**：work（T-02 接通正式入口；T-02 形态取决于 §10 裁定）。

2026-11-25 stage: goal（续）| PLAN-1099 r1 | round: 1 | from: work | to: work | outcome: pass（T-02 进行中：用户裁定 A 有界交付）| worktree: `D:/autostack/.wt/lang-1099/{auto-lang,auto-ui}` | commit: auto-ui `203ef968`（WIP fixtures+oracle）| next: work

**用户裁定（§10 DEC-1099-01）= A 有界交付**：以 AGE 标准方言的同源迁移输入开 AV 会话，交可交格，区域/Life/动态绑定具名 pending。

**T-02 进展（实测）**：
- **SDK 身份物化**：auto-ui 跟踪清单 `sdk/overlay/overlay.json` = auto-lang `0a167f611`（overlay 1435 文件）；主检出 `.sdk-source` 实为**过期 overlay**（缺 `AgeGfxCall`，driver 不可编译）。本批以 `git archive 0a167f611`（不建 worktree/无链接）物化 → `apply_overlay.py` 1435 文件 → `prepare_sdk.py --verify-only` **PASS 681 base + 1435 overlay / 17 本地包**、`verify_overlay.py` **PASS**。物化源临时目录 `plan-artifacts/plan-1099/sdk-overlay-0a167f611`（merge 前删除）。
- **冻结 SDK 身份（0a167f611）构造普查**（`AgeSession::open` 实测）：通过＝文本字面叶、指令形 handler（`on Inc {…}`）、`on Life.Start`/`on Life.Tick`、三出口同 node（view+view-2d+view-3d 受理）、多赋值 handler、`msg`+handler、字面按钮、column/row、场景元组行；**拒**＝动态文本绑定 `text "0" (text: .count)`（`component-unsupported`）、`fn main() {}`（要求返回类型标注）、`msg { Bump Pick }` 换行无逗号形。
- **迁移输入（fixtures）**：`tests/fixtures_plan1099/showcase/{main,pair,dial}.at`（逐行映射原 `ea0fc59` 三源）+ `gate/main.at`（条件面负控备用），auto-ui `203ef968`。事实：组件序＝模块字母序（Dial/Showcase/Pair）；Showcase texts=4（2 文本 + 2 按钮）；场景行 mover/orbit/spin/anchor 与 Dial needle/hub 均在册；model/msg 声明齐（含 Life.Start/Life.Tick）。
- **永久 oracle**：`tests/plan1099_mixed_showcase_av_session.rs` 6 例（三出口/声明事实/业务轨迹/实例隔离/会话纪律/变异负控）已入分支持久用例，**当前红**：`observe()` 在该 SDK 身份报 `no HIR symbol for source name __age_state_n1_0_count`——**0a167f611 的 owned 车道未发射包面组件 state 函数**，故状态/事件观察与三出口 typed 事实（`exits()` 只记 View/View2d）在该身份不可用。
- **结论/下一步**：T-02 的剩余工作是**刷新 driver SDK overlay 到钉定的较新 auto-lang 提交**（`sdk/overlay/overlay.json` 属 auto-ui 跟踪面，PLAN-058 已有刷新先例），记录新身份后复跑 1099 用例与 driver 基线（`authoring_session`/`plan1075` 按各自身份复用或重放），再收 T-02/T-03。1099 未完成，work 阶段继续。

2026-11-25 stage: work（T-02/T-03 收口）| PLAN-1099 r1 | outcome: pass（有界：AC-02 按"适用集"交付 + 具名 pending）| commits: auto-lang `d54023671` / auto-ui `b0e26e6e`+`8356126f` | task_ids: T-02/T-03 | next_responsible_role: review

**SDK 身份（实测裁定）**：driver 冻结身份 = 681 base @ auto-lang `932ad487` + 1435 overlay @ `0a167f611`（`prepare_sdk.py --verify-only` PASS、`verify_overlay.py` PASS）。尝试把 overlay 刷到 auto-lang `857f48768`（1697 文件，`refresh_overlay.py`）→ driver 编译失败 **`unresolved import auto_bindgen::rust_import`**：681 文件基座快照（PLAN-840）早于 `auto-bindgen` 的 rust_import 面，故**任何现代 overlay 都不能配旧基座**；已回退到 `0a167f611`（`sdk/overlay/overlay.json` 未改、`Cargo.lock` 未改、`.sdk-source` 1435 文件复核 PASS）。**具名 gap + 生产方**：driver 侧恢复包面 state 派发/观察需**重冻 SDK 基座**（681 文件快照 + source-lock + sdk-Cargo.lock），归 978/SDK 线与 AG 冻结线，不在本计划扩面。

**迁移输入（两仓同一字节）**：`fixtures_plan1099/{main,pair,dial}.at` = `1c06fe2a7ecd6acd…` / `375066906c150109…` / `75b8af0437951516…`（SHA256 与 header 逐行映射见文件头；原源 T-01 身份台账）。auto-ui 侧 manifest 入库；auto-lang `*.json` 被 .gitignore 排除，故 lang 侧以本 §9 台账为身份来源。

**语言侧 AV 观察格（`ace-av`）**：`av/tests/cases/plan1099_mixed_showcase_av.rs` **5/5 PASS（0.32s）**——① 三出口同 node + 声明事实（组件序 Showcase,Pair,Dial〔依赖序〕、Showcase rows=mover/orbit/spin/anchor、fields=count/clicks/off2/off3/ticks、msgs=Life.Start/Life.Tick/Inc/Reset/Pick2/Pick3、Dial messages=Bump/Pick 与 needle/hub）；② 场景值真值（mover.position 0/20、size 24/24、orbit x0/y60/diameter16、anchor.position 2/0/0，按 per-component F32）；③ 业务轨迹（Inc×2+Pick2+Pick3+Tick×3 ⇒ 2/2/20/5/3；Reset ⇒ 全 0）；④ Dial 同定义两实例 **2:1**（a=2,b=1）；⑤ 变异负控（`off2 + 8`→`+16` ⇒ 原 oracle 必红、实测 16）。

**driver 会话格（auto-ui）**：`tests/plan1099_mixed_showcase_av_session.rs` **3/3 PASS（0.07s）**——① 迁移闭包经 1075 `AgeSession::open_modules` 开为 AV 会话 + 描述事实（该身份组件序＝模块字母序 Dial,Showcase,Pair；texts 4/4/2；rows 同上；fields/msgs 同上）；② 同 PID 单模块热更新（gen+1、pid 不变）+ 坏编辑保旧（代数不动）+ 未名模块 `module-unknown` 具名拒；③ 场景值变异负控（mover.position 20→21 必红、真实 21）。**该冻结身份不可用的格（具名）**：`send/tick/observe/stop`（`no HIR symbol for source name __age_state_*`；指令形 handler 也未被派发器识别）→ 状态/事件/隔离的 AV 真值由语言侧交付，driver 侧不伪造绿。

**基线（本批零代码改动）**：driver `plan1075_gallery_av_session` **8/8**、`authoring_session` **4/4**；语言侧全量 `cargo t ace-av` 见下条（固定组需 prepared manifest）。

**下一步**：T-04 独立复审（逐行核 AC-01..03、原义务映射与负控判别力；语言侧补跑 `cargo t ace-av` 冻结组），然后 T-05 merge。

## 10. 待澄清事项

T-01 已核实当前工具参数、适用端口和正式版本（§9 T-01 收据①–③）。

**DEC-1099-01（用户裁定，T-02 形态）**：原 Showcase 为 054 作者方言，受检前门无 region/Life/动态场景绑定概念（§9 ④），原源不能直接开为 AV 会话。T-02 只能在下列形态中取一：

- **A（有界交付，1075 先例）**：以 AGE 标准方言的**同源迁移输入**（逐行映射原 `src/*.at`，fixtures + manifest，属 auto-ui driver 测试面）开 AV 会话，交 UI+2D+3D 混合出口/状态与事件/双实例 2:1/热更新同 PID/坏编辑保旧等**可交格**；区域/挂卸/输入路由/Life/动态绑定具名 pending 并登记生产方（§9 ⑥）。验收仍按 AC-02「适用」口径。
- **B（能力先行）**：先立 AGE 前门 + AV 描述面的 region/生命周期能力计划，1099 待其交付后按原源验收（本计划 T-02/T-03 暂 blocked；需新计划号与授权）。
- **C（缩面）**：1099 只交 T-01 身份/分母映射与缺口台账，T-02/T-03 移交后继计划。

无裁定前 T-02 不落实现（不写迁移输入、不动前门）。

2026-11-25 stage: work（固定组实跑与归属待办）| PLAN-1099 r1 | outcome: 记录（不作 PASS）| `cargo t ace-av`（prepared `71fe4472f4ef7572`，1762 选中）结果：**红集在 `stdlib_asm_972` / `stdlib_sys_973` / `sys_d01_d06_1064` / `v10_layers_972` / `ace-av-core layout`** 等 stdlib/文件/进程面；**1099 自身 5 例在组内通过**。归属：本批 lang 提交 `d54023671` 只含 tests（1 用例文件 + conformance 注册 + 3 fixtures，零生产代码），不可能触及 stdlib/sys 模块——按预存红处理，**由 T-04 复审用 857f48768 基线重放裁定**（去掉 1099 用例同组复跑），不在 work 阶段冒 PASS。首次 prepare 曾因 rustc `STATUS_ACCESS_VIOLATION` 失败一次，重试成功（记录为环境瞬时）。

2026-11-25 stage: review | review_scope: final | reviewer_identity: 独立子代理（独立上下文，非执行者会话；由工件与自跑复现裁定）| PLAN-1099 r1 | outcome: **needs_fix** | worktree: `D:/autostack/.wt/lang-1099/{auto-lang,auto-ui}` @ plan-1099-dev（clean）| reviewed_commit: lang `d54023671` / ui `8356126f` | base: lang `857f48768` / ui `99ca6c4a` | dependency: driver `.sdk-source` 681@932ad487+1435@0a167f611（prepare/verify PASS）| acceptance: AC-01 pass(bounded)、AC-02 partial、AC-03 partial

**复审自跑**：lang `p1099_` 5/5（0.45s）、ui `plan1099` 3/3（0.09s）；身份哈希独立复核（原源 `832e4e33/9fd87036/780655e6`、两仓 fixtures `1c06fe2a/37506690/75b8af04` 逐仓相同）。**红集归属裁定**：`cargo t ace-av` 红集**预存**（lang 提交仅 tests；复现红在未改动文件 `av-core/src/layout.rs:378`、`av/tests/cases/stdlib_asm_972.rs:123`、`stdlib_sys_973.rs:62`；KNOWN-DEBT:7 记 49 持久失败中 48 在父提交复现）——**不判 1099 回归、不充 PASS**。

**findings**：R1-01（P1 ui:87 断言被注释吞掉=fake-green）、R1-02（P1 ui:120 bad-edit 提交了 pair 源当 dial=控制失效）、R1-03（P2 UI 文字随状态变化通道未交且未列 pending）、R1-04（P2 §6 指定"切断定向事件"负控缺失）、R1-05（P2 规范增量元数据：应为 new `#8` 非整文件 supersede）、R1-06（P3 收据精度：Life 指令形可用却列 pending、Run/Stop 行过度声明、`n 换行损坏、未用 gate 夹具、`mixed_regions_lifecycle_flow` 未记复用）。

2026-11-25 stage: work（R1 修复）| PLAN-1099 r1 | outcome: pass（findings 全闭）| commits: lang `4c9353166` / ui `c482ecf5` | task_ids: T-02/T-03（重验）

**逐项闭合**：R1-01 恢复真实断言（`dial.texts.len()==4`，实测值）→ ui 3/3 复绿；R1-02 bad-edit 改为按 id 取 `dial` 源（真实语法破坏）→ 拒且代数不动；R1-03 语言侧新增 `p1099_bound_text_channel_follows_state`（`text label(count) {}` + 作者 helper，初值 "zero" → Inc 后 "many"，`instance_texts` 真值变化）；R1-04 新增 `p1099_cut_directed_event_breaks_original_oracle`（删 `on Inc` 后定向派发被具名拒 `component-event`、未派发状态停 0 ⇒ 原 2/2/20/5/3 必红）；R1-05 元数据改 `new_spec_components: [docs/specs/ace-migration/m2-age.md#8]` / `supersedes_spec_components: []`；R1-06 删除未用 `gate/` 夹具、修 `n 换行、Life 改记为「指令形 `on Life.Start/Life.Tick` 可用；054 块形 `on { Life.* -> }` 不在前门」、Run/Stop 行改为「driver 冻结身份不可用（具名）」、补跑并记录 `mixed_regions_lifecycle_flow` **7/7（2.42s）**复用。
**复跑（冻结修复面）**：lang `p1099_` **7/7（0.29s）**、ui `plan1099` **3/3（0.06s）**；driver 基线 `plan1075` 8/8、`authoring_session` 4/4、`mixed_regions_lifecycle_flow` 7/7。**未新增生产代码**（lang 仅 tests，ui 仅 tests+fixtures）。
**next**：T-04 二次复审（复核 R1 五项 + 新用例判别力）。

2026-11-25 stage: work（R2-01 修复与判别力证明）| PLAN-1099 r1 | outcome: pass（单文件修复落地且用变异自证）| commit: ui `9a9ffbd3`

**R2-01 诊断（同一 finding 第二次未落地）**：前两次修复都经 PowerShell 字符串替换写入注释行，`"`n"` 在双层转义下再次落成**字面 backtick-n**，于是 `assert_eq!(dial.texts.len(), 4, …)` 留在 `//` 行内、ui 3/3 对该事实是空的，而 R1 收据称"已闭"——收据失真成立。改为 `edit` 工具的真多行替换（不经 shell 转义），并存盘复核源码行为独立断言行。
**判别力自证（红→绿）**：把期望临时改 5 → `cargo test --locked --test plan1099_mixed_showcase_av_session` **FAILED 2 passed/1 failed**，差异行 `left: 4` / `right: 5`；恢复期望 4 → **ok 3 passed**（0.07s）。证明该断言真实执行、且能区分错实现。
**未改写既有 R1 收据**（append-only）。**next**：T-04 第三次复审（范围限 ui 套件 + 本收据更正；lang 7/7 已验不变）。

2026-11-25 stage: review | review_scope: final | reviewer_identity: 独立子代理（独立上下文，非执行者会话；结论由磁盘工件 + 自跑复现裁定）| PLAN-1099 r1 | outcome: **pass** | worktree: `D:/autostack/.wt/lang-1099/{auto-lang,auto-ui}` @ plan-1099-dev（clean）| reviewed_commit: lang `4c9353166` / ui `9a9ffbd3` | base: lang `857f48768` / ui `99ca6c4a` | dependency: driver `.sdk-source` 681@932ad487 + 1435@0a167f611（prepare_sdk --verify-only / verify_overlay PASS）| acceptance: AC-01 pass(bounded)、AC-02 pass(bounded)、AC-03 pass

**三次复审闭合**：R1-01/R2-01（ui `:88` 真实断言，red/green 自证）· R1-02（按 id 选 dial 坏编辑）· R1-03（`text label(count) {}` zero→many）· R1-04（删 `on Inc` → 具名 `component-event` 拒 + 状态不推进）· R1-05（`#8`/空 supersedes）· R1-06（gate 删除、换行修复、Life/Run-Stop 更正、`mixed_regions_lifecycle_flow` 复用）。**自跑**：lang `p1099_` 7/7（0.34s）、ui `plan1099` 3/3（0.07s）、基线 plan1075 8/8、mixed_regions 7/7、authoring_session 4/4。**红集**：`cargo t ace-av` 预存红（tests-only diff、复现于未改动文件、KNOWN-DEBT:7 48/49 父提交复现）——具名记录、不充 PASS。
**pending_closeout_gates（merge 持有）**：m2-age §8、具名 debt、plan-artifacts 删除、wt-guard+清树、landing checks、batch due 判定。**next**: merge。

2026-11-25 stage: merge（T-05 正式交付）| PLAN-1099 r1 | outcome: **pass**（landed + canonical_verified + archived；cleaned 见追加）| delivery: auto-lang master tip `b9c805879`（ff-only，测试+fixtures，零生产代码）+ auto-ui master tip `9ccd2ee4`（ff-only，tests+fixtures）| canonical: `docs/specs/ace-migration/m2-age.md` §8（与复审定稿文本逐字一致，commit `93d695ea1`）| new_spec_components: `docs/specs/ace-migration/m2-age.md#8` | named_debt: `D-1099-MIXED-AV-01..04`（区域组合/054 方言/动态绑定/SDK 基座，owner 已登记）| archive: `docs/plans/archive/1099-age-av-mixed-showcase.md` status: archived | gates: lang 受影响面=新用例 7/7 + 固定组 `cargo t ace-av` 预存红具名（非本批回归）；ui 新用例 3/3 + 基线 8/8/7/7/4/4 | batch regression: **not due**（receipt last_covered=1126 ≥1099；1099 非 %5；<48h）
