---
plan_id: PLAN-1102
status: archived
completion_kind: delivered
feature_name: AGE Gallery、混合场景与扩展能力 AC
author: [Codex]
created_at: 2026-11-19
updated_at: 2026-12-02
plan_revision: 3
current_step: 5
total_steps: 5
depends_on: [PLAN-1097, PLAN-1075, PLAN-1099, PLAN-981, PLAN-978, PLAN-1078]
supersedes_spec_components: [docs/specs/ace-migration/m2-age.md]
new_spec_components: []
touched_goals: [GOAL-002]
affects: [ace, age]
---

# [PLAN-1102] AGE Gallery、混合场景与扩展能力 AC

## 0. 变更摘要

2026-11-19。用户要求将 1075、1097、1074 的交付按实际依赖拆分。继承原输入、行为预期、负控和资源约束。

2026-12-01 r2。1097 正式 W2 与 AutoUI 099 的 MAP AV 已交。同步 T-01 来源与 §10 分能力入口，保留原 AV 有界缺口、所用 typed 端口和原验收范围。進度 0/5。

2026-12-02 r3。四项 AV 齐备，原作者源已通过 AC 包前门。机器模块探针证实资源构造的现有 AV 调用须接入 native 状态根的 typed 宿主，补 T-02 的实测接缝与关闭条件。保留五任务、全部原验收、原平台和仓集合。T-01 完成。

## 1. 目标

以真实 AC guest 接同一 typed 宿主，交 Gallery、混合场景、MAP/ASSET/PBR/CLIP 对应的 IF-AGE-GFX-AC/<cap>。

## 2. 架构方案

消费已交 UI-W2-AC、各组同源 AV 及 typed 服务/资源。取 MAP ← auto-ui/PLAN-099、ASSET ← PLAN-100、PBR ← PLAN-101、CLIP ← PLAN-102 的各自 AV 正式来源，独立按 cap 落结果。适用公共语言用 1078 同源 Case 加 AC 实际动作和独立检查。

## 3. 技术栈

沿 981 原 Windows 目标、978 SDK、Schema、源和资源版本。实施用 D:/autostack/.wt/lang-1102/auto-lang、分支 plan-1102-dev。按写面开同组 auto-ui 或 age-examples 树。材料归 D:/autostack/plan-artifacts/plan-1102/。

## 4. 需求分析与背景调查

授权范围为规划拆分。来源为 [981 归档合同](981-ace-m2-age.md) §5–8、[AGE 当前规范](../../specs/ace-migration/m2-age.md) 及 [AGE 交付顺序](../../design/strategy/age-m2-three-route-strategy.md)。规划基面 104074a5b。

2026-11-30，用户以 `/goal 完成計劃1102` 授权 r1 范围内实施、独立复审、合同内修复及合入归档。工作树 `D:/autostack/.wt/lang-1102/auto-lang`，分支 `plan-1102-dev`，基面 `5829341b2b16ea4e46dc0787f70578b549eaa102`。保留原验收分母与分阶段来源门。

## 5. 详细设计

**交付范围**。接 1097 原 T-05/T-06 的公共 AGE 分母、981 LANGUAGE/FUSION/PROOF/AUDIT 的公共 AC 格及 V-AC-DESKTOP-PRODUCT/V-AGE-CAP 的适用行。两个完整游戏的 AC 归 1104、1105。

与 AG029 国风和 AG030 光影等原产品共享的宿主能力，按其真实用例和原支持格交对应能力结果。产品侧行为和最终验收仍由各产品及 AG031 按原合同负责。共享语料只接本计划实际用到的 Case，按后端逐 check 恢复原验收。

**实施入口**。确认1097 的 W2、1075/1099 的同源 AV、各扩展实际 AV 交付与 1078 所用协议，在相应用例开工前钉正式版本、源码/资源哈希、SDK/ABI、原入口和运行参数。逐 cap 可独立复审、合入、交 1103 或直接消费者。W2 归 1097，G2/G3 独立出件。

### T-02 原生接线

- **构造与目录准入**。以 `acmod::build_root_package` 的 Windows x64 状态根为生产入口。先做 MAP 与 ASSET 的原资源声明各一例，复用 [AC 宿主服务设计](../../design/67-ac-host-service-face.md) 的回执绑定和受控回调。共享前门继续判两个名义端口，AC lowering 向既有图形宿主请求 `age.map2d.load.v1` / `age.scene3d.load.v1`，保真返回内容哈希和字节长。用一个小探针确认 record 的现有 carrier、宿主绑定与包初始化的调用先后，成功后再扩大。原 ABI 的帧布局、其余服务编号和行为保持。任一无授权、错签名、路径或资源错误须具名拒绝，保留原位置与上一接受代。3D 静态和动画的入口按各自原 profile 选用；身份来自本次真实准入的闭包。
- **事件与观察**。MAP 的相机投影读本实例 AC 状态根。ASSET、PBR、CLIP 复用共享前门的图形行、源位置与求值规则。PBR/CLIP 表达式从 AC guest 的当前状态求值，绑定正确的 row/attr/axis。沿用状态根的受检读出和文本所有权，独立验证 Float、Bool、Int 和文本全部回到同一实例。原 MAP 可选图形回调保持触发次数、预算、同 tick/callback/query epoch；机器代码调用原图形宿主算法。
- **提交与回收**。沿 `TileMapScene`、`SceneAssetSession` 和现有中立宿主在当前设备生成候选渲染结果。先核 AC 状态根事务是否可包住宿主校验；打通 `Reject`→旧机器状态、旧 GPU 与资源身份保持→合法事件恢复，再接热更新和包冷启动。关闭失败、最后 pin、卸载及迟到不污染新代按原 oracle；在机器提交早于渲染准入时，须给出可验证的取消或回退路径。
- **公共内容**。Gallery 与 Showcase 仍按 §8 原冻结来源逐行接。以原入口见证真实窗、输入与组合 ROI；共享 Case 只选各正式输入实际触达的原检查。旧有待补能力逐行带上 owner、原因和独立预期。

### 规范增量

| delta_id | 操作 | 目标 | 变化与验收 |
|---|---|---|---|
| SD-01 | modify | docs/specs/ace-migration/m2-age.md | 按实际入口、目标、原 oracle 和正式身份登记本交付的支持范围。AC-01/02/03。 |

## 6. 测试设计

运行 Gallery 与原 Showcase 图形入口，四项扩展取各自原 AV/GPU oracle 的 AC 对应格。核机器 handler、实际窗口和 GPU、资源卸载、错 ABI 拒绝、恢复及仓外冷包。切断机器 dispatch 或换成 AV fallback 必须失败。 语言仓有对应代码改动时运行受影响固定组，例如 cargo t ace-native ace-abi，图形验收走上述原入口。

复用同源独立预期，记录源码/资源、Schema、SDK、宿主、平台、实际命令及子终态。已有证据按同一身份和支持范围复用。Windows 的 Linux/WSL 腿按项目裁定登记。

T-02/T-03 的区分性检查沿用 AC-02。原 MAP/ASSET 构造由已绑定机器模块发出，拒绝缺表、错服务形状、错模块或坏资源；有效近邻须可重新装载。MAP 的两实例相机与原 UV/查询读数，PBR 的机器事件对灯或材质的变化，CLIP 的暂停、seek 和状态切换同时对机器读值和原 GPU oracle。关闭派发或让投影读取 AV/初始值时，原动态输出须失败。PBR/CLIP 的失败候选后读取旧状态，下一次真实调用恢复，证明关闭的是完整事务。

## 7. 验收标准

| ID | owner_stage | 完成条件 |
|---|---|---|
| AC-01 | work | §5 原分母逐条映射到正式输入、实现入口和原独立预期，缺失依赖可定位到生产方及所需交付。 |
| AC-02 | work | §6 的实际后端、受影响原入口、适用图形行为及负控全部通过。故障后可按原合同恢复，资源完整且可回收。 |
| AC-03 | review | 独立复核冻结版本、原义务、真实行为轨迹和至少一个区分性反例。 |
| AC-04 | merge | 交付合入，发布具名收据，记录 Spec 支持范围及下游消费版本。 |

## 8. 执行步骤

- [x] **T-01｜work｜冻结输入和验收行（AC-01）**。核 §5 依赖、§6 命名入口和原分母，记录实际消费版本与运行方式。正式来源、原 oracle 与本机探针见本节及 §9。
- [x] **T-02｜work｜接通正式入口（AC-02）**。在 §2 所列项目复用现有宿主、资源与执行链，必要的共享改动归实际 provider，保独立预期和错误语义。
- [x] **T-03｜work｜跑实际行为与负控（AC-02）**。原入口、差异负控及同源 Case 通过，受影响组已定向复验。完整固定组以同一冻结版本留作合入门。
- [x] **T-04｜review｜独立复审（AC-03）**。原产品证据保持，AV 编译过程修复的定向复审通过。
- [x] **T-05｜merge｜正式交付（AC-04）**。三仓落地、规范 §16、六具名收据、归档和守卫清理均已验证。

### T-01 来源与验收对账（2026-11-30，部分完成）

| 范围 | 已核对的正式输入及原独立预期 | AC 开工条件及状态 |
|---|---|---|
| 共同宿主与 SDK | 1097 T-02 已签 `IF-1068-AC-DESKTOP`，落地 auto-lang `d8f2eec80` / auto-ui `9546befe`，均为当前主分支祖先。Windows x64 的 `ac-native build-module` → DLL + `ac.mod/1` 回执 → `NodeDesktopBridge::load_ac` / `AUTO_UI_ENGINE=ac` → 同一 Iced 窗口，基础机器派发计数与读回见 [宿主规范](../../specs/ace-migration/m2-ac-guest-host.md) §6。978 的构建合同落点 `b8f80afcf`；当前 driver 原 AV SDK 身份为 681 文件基座 `932ad487` + 1435 文件 overlay `0a167f611`，AC 产品实跑须另钉实际产物和 ABI。 | **W2 已交**。[985 r43](../985-ace-m2-certification.md) 接收 1097 正式 `UI-W2-AC`，配对提交 auto-lang `36f19bdbe9`／AutoUI `3db70f9d`。回 T-01 核同行实际 typed AGE 端口、SDK/ABI 及原入口。 |
| Gallery G01–G12 | 1075 r2 落点 auto-ui `95401c108` / auto-lang `a01c5020e`。age-examples `ea0fc594b2c85620c75b570cda370c31e18b10f0` 的 `catalog/index.json` 钉 22 入口；1075 §9 钉 47 变体、`tools/gallery.py launch <id> --engine <exe>`、各 `verify_*.py` 和 G04 编辑教程入口。逐目录核 `previews/<slug>/acceptance-node*.json` 的原始 oracle 和消费哈希，见 §9。现有 `AgeSession::open_modules` / `update_module` 的 AV 会话证据为 8 用例及 6/56 闭包开会话。 | W2 已交；完整 Gallery 还有 `D-1075-GALLERY-AV-01` 的 50 个闭包（45 嵌套语法、5 场景元素），以及原 AV 未签的真实窗口/GPU/输入/音频格。分行追踪同源正式输入和 AGE 端口。 |
| 混合 Showcase | 1099 r1 落点 auto-lang `b9c805879` / auto-ui `9ccd2ee4`，原工程 `showcases/ui-2d-3d` @ age-examples `ea0fc59`，Schema `autographics.node-ui-mixed-regions/2`。原 `tools/verify.py --controls --engine-root <auto-ui@9c13cca4> --generator <node2d-lower.exe> --engine <mixed_regions_window.exe>`、`tools/run.py`、`tools/package.py` A→B 和 `previews/ui-2d-3d/acceptance.json`；已验 AV 迁移输入见两仓 `fixtures_plan1099`。独立 CPU 轨迹 `Inc×2/Pick2/Pick3/Tick×3 → 2/2/20/5/3`、Reset 全零、Dial 两实例 2:1，原窗、ROI 与资源验收沿原工程。 | W2 已交；保留 `D-1099-MIXED-AV-01..04`（区域组合、054 作者方言、动态属性和 SDK 状态派发）为相应行的待核输入。原引擎入口和 CPU 轨迹用于对照，AC 仍须证明机器派发进入真实场景。 |
| MAP | auto-ui/099 §6 的 `V-MAP-{CPU,DRAW,QUERY,FAIL,LIFE,SOURCE}`。原负坐标/跨块、255/256/257 完整元素、两层独立 ROI/查询、坏块恢复、最后 pin 与原 source/binding 负控。 | **MAP AV 已交**。[099 歸檔](../../../../auto-ui/docs/plans/archived/099-age-m2-tilemap-chunks-and-layers.md) 的正式 `IF-AGE-GFX-AV/MAP`，配对 auto-lang `cf81a50014`／AutoUI `983848e48c`。T-01 按其原样 `main.at`／`resources.at`、资产和 oracle 核 AC 所用端口。 |
| ASSET | auto-ui/100 §6 的 `V-ASSET-{GRAPH,GPU,ADMIT,CLOSURE,RESTORE,LIFE}`。原 GLB/glTF 闭包、共享 mesh 的两实例 ROI/上传、非法依赖与准入、真实下一次 read、最后 pin 释放。 | **ASSET AV 已交**。正式配对、入口、原始资产与验收见下表。 |
| PBR | auto-ui/101 §6 的 `V-PBR-{BRDF,LIGHT,SOURCE,REJECT,COMPAT,LIFE}`。原 CPU BRDF 与 GPU ROI、1/2/4 灯与唯一 shadow caster、删绑定/禁 shadow 负控、拒绝后恢复、旧 profile 和资源收支。 | **PBR AV 已交**。正式配对、入口、原始资产与验收见下表。 |
| CLIP | auto-ui/102 §6 的 `V-CLIP-{SAMPLE,CLOCK,SOURCE,IMPORT,RECOVER,COMPAT}`。原独立采样 2.5/7.5 和 GPU 姿态、单 world Tick、Idle/Move 源变异、坏轨道与更新恢复、原动画兼容。 | **CLIP AV 已交**。正式配对、入口、原始资产与验收见下表。 |
| LANGUAGE 与共享 Case | 981 §6 的 `V-B-LANGUAGE`、`V-L-{UI,VIEW,LIFE,COND,COVER}` 及产品适用 `V-EVT-B-*`；沿用选择表、原 span、Start/Tick/Frame=1/5/3、真实定向载荷与迟到处理。1078 r3 的 `language.suite.ad`、`language/migration/legacy-map.tsv` 和 check 级 `#ignore` 合同，沿原 Case/原独立期望逐条恢复本产品用到的 AC 检查。 | 按具体 Gallery、Showcase 或 cap 输入确定实际 Case ID、AC Check 和正式 Schema/ABI。1078 的 AV 结果保留为来源证据。 |
| PROOF / FUSION / AUDIT | 981 的 `V-A-PROOF`、`V-B-FUSION`、`V-DESKTOP-AC`、`V-DESKTOP-AUDIT`、`V-AGE-WAVE`、`V-AGE-TRANSFER` 和 `V-AGE-CAP-HANDOFF`。原 1097 T-05/T-06 的公共 `V-AC-DESKTOP-PRODUCT`、`V-AGE-CAP` 对账用同一窗口的输入/焦点/IME、2:1、单 Tick、GPU/资源轨迹及仓外冷包；删除机器派发、错误 ABI/代际、AV 冒 AC、删除 required 行必须可区分。 | T-02 钉各原入口的实际 AC 接线和参数，T-03 实跑正例、反例与修复重开；逐能力绑定源、资产、宿主、实测结果与消费者。 |

### 2026-12-02 正式 CAP 输入及 AC 接缝

| 行 | 配对落点 auto-lang / AutoUI | 正式作者输入、Oracle 与产品入口 |
|---|---|---|
| MAP | `cf81a5001482` / `983848e48cd1` | `tests/plan099_map.rs` 中的原样模块、`autographics-prototype/tests/support/plan099.rs` 的图块/图集；`age-map-player <project-dir> [--gfx-tick <function>]`。`TileMapScene::tick` 以 checked camera 和历史同 Tick typed 调用提交。 |
| ASSET | `0160b381bbf2` / `5a55c9abd858` | `tests/fixtures_plan100/` 的双实例作者源、GLB/glTF 与外部 bin/PNG；`tests/plan100_asset.rs`；`age-scene-player <project-dir> <output.png>`。`SceneAssetSession` 负责资源准入与提交。 |
| PBR | `06d8bf8222` / `99dabd2216` | `tests/fixtures_plan101/main.at` + 同源 100 资产闭包，`tests/plan101_pbr.rs`；播放器 `--pbr --send Boost` / `Glow` / `Reject`。核颜色、灯能量、拒绝并保留上一好帧。 |
| CLIP | `7281ffbf8075` / `14d1038f034b` | `tests/fixtures_plan102/` 的原源与 `actor.gltf`/`actor.bin`，`tests/plan102_clip.rs`；播放器 `--clips --tick 0.025 --send Pause --step 0.01`，并按原用例核 `Move` / `Resume` / `Seek` / `Reject`。 |

四个配对提交及 1097 W2 交付均为本计划两工作树祖先。以 Windows x64 `ac.mod/1` state-root 为开发基线。各 AV 来源的 SDK overlay SHA256、资源、原 oracle 源见 `t01-cap-deliveries.json`，SHA256 `8c27960a0caba05ace4f61f458ecf158706ee1acdd13dce285f91b432df90856`。`python D:/autostack/plan-artifacts/plan-1102/t01-cap-deliveries.py` 退出 0，wall 1.72 秒。读自交付 commit 的 Git blobs，fixture 在当前 AutoUI 工作树 HEAD 与交付字节一致。

T-02 复用 `acmod::build_root_package` / `acmod_load` 与原 `TileMapScene`、`SceneAssetSession` 的资源和 GPU 提交。静态检查发现 AC 包编译当前丢弃 AV 的隐藏属性函数，四项生产入口仍以 `AgeSession` 调用 AV 观察。原场景描述、资源身份与 GPU 对照可复用。运动后状态、灯表、动画控制与可选 MAP 回调的证据必须来自 AC 机器执行，再由同一宿主发布。失败的候选代要保留旧资源和旧状态。具体可复用机器入口先对正式作者源做实测。

## 9. 复审记录

2026-12-01 stage: new/revision | PLAN-1102 r2 | outcome: pass（依赖账刷新） | next: work/T-01，从已具来源的 Gallery／Showcase 行及 MAP 核实际 AC 端口和原输入。其余扩展按 §10 各自等待。

2026-11-19 stage: new。拆分规划；实现、运行与独立复审待执行。

2026-11-30 stage: work | plan_id: PLAN-1102 | plan_revision: r1 | outcome: blocked | worktree_path: `D:/autostack/.wt/lang-1102/auto-lang` | branch: `plan-1102-dev` | base_commit: `5829341b2b` | code_commit: 无实现提交 | dependency_revisions: auto-ui `bbc730bd9`（只读核查），age-examples `ea0fc59`（冻结 Git 对象），auto-down `456c86ac8`（本轮未构建） | task_ids: T-01（部分） | blockers: B-01/B-02 | next_responsible_role: 1097 / auto-ui 099–102 按各自行交接。

- **静态身份核对**。在 PLAN-1102 工作树运行 `python D:/autostack/plan-artifacts/plan-1102/t01-source-audit.py`（用 `git ls-tree`、`git cat-file --batch` 读取冻结 Git 对象），退出 0，核到 12 项、22 个入口、335 条历史 oracle 记录与 562 个不同消费文件。21/22 入口的逐文件哈希一致；唯一历史差异为 G05/2D 收据中的 `examples/g05-queries/example.json`，已见 1075 §9。G01/main 和 G02/main 的原收据 SHA256 前 12 位为 `b9f2bd9b918a`、`94e91772ef03`；完整逐入口来源、oracle 名、收据及哈希见审计件。Showcase 原三源 SHA256 前 12 位为 `832e4e331188`、`9fd8703610cf`、`780655e6952b`，原独立验收收据为 `82e3d413eff2`。
- **可复现材料**。`D:/autostack/plan-artifacts/plan-1102/t01-source-audit.json` SHA256 `f673a9d28fbfc39718a0f10a4c698c57e27e812b80a44b703062779cfc57849f`；`t01-source-audit.py` SHA256 `0d59973cec1c85fb5ae62e43bcde814915cd6d29bebf6b2e02e15e22670909fe`。材料范围已登记为 in-flight，尚无子仓工作树。
- **本轮实跑范围**。静态来源/收据核对 0.623 秒，含读取、发现与哈希；整个工具调用 1.175 秒。产品构建、窗口/GPU、固定组、负控和新增用例均未执行。T-01 仍须补上游正式版本和 AC 实跑参数，0/5 保持。

2026-11-30 stage: goal | plan_id: PLAN-1102 | plan_revision: r1 | round: 1 | from: work | to: work | status: executing | outcome: blocked | worktree: `D:/autostack/.wt/lang-1102/auto-lang` | commit: `5829341b2b` | grant: `/goal 完成計劃1102` | next: user（恢复条件见 §10）

2026-11-30 T-01 补充接线核查（静态，auto-lang `5829341b2b` / auto-ui `bbc730bd9`）。PLAN-1166 的包入口已落地。auto-ui `4118410b` 的 `NodeDesktopBridge::load_app` 包路径在 AC 选择时经 `adopt_ac_guest_package` 调宿主构建，接 auto-lang `1b1ff9c2a9`/`94a0c8b40c` 的 `acmod::build_root_package`，由 `compile_age_package_event_program` 生成 entry 组件的机器事件、状态及文本入口并绑定包清单。T-02 应复用此包加载与身份链。Gallery/Showcase 的图形侧仍由 `AgeSession::open_modules` 走 `compile_age_package_with_scenario`，现有 `NeutralGfxHost::dispatch_with_ctx` 的调用上下文为 `ace_av::age_gfx::AgeGfxCall`；在这两个图形消费项目的冻结版本内查无 `AcGuestEngine` / `BridgeEngine::Ac` 接线。待正式产品输入齐后，验证 AC 机器 handler 通过所用 typed 端口驱动同一宿主，独立检查 context（tick/callback/query epoch）、资源所有权及 GPU 轨迹。本轮未运行产品用例。

2026-11-30 stage: goal | plan_id: PLAN-1102 | plan_revision: r1 | round: 2 | from: work | to: work | status: executing | outcome: waiting | worktree: `D:/autostack/.wt/lang-1102/auto-lang` | commit: `5829341b2b` | next: user（B-01/B-02 正式收据，见 §10）

2026-11-30 stage: goal | plan_id: PLAN-1102 | plan_revision: r1 | round: 3 | from: work | to: work | status: executing | outcome: blocked | worktree: `D:/autostack/.wt/lang-1102/auto-lang` | commit: `5829341b2b` | next: user（上游正式收据到位后恢复）

第三轮复核：auto-lang master `5829341b2b` 的 1097 仍待 T-03/T-04/T-09，auto-ui master `bbc730bd9` 的 099–102 均为 drafting 0/10。B-01/B-02 连续三轮成立。T-01 已留来源审计和包加载接线依据，后续验收等待 §10 所列生产方收据。实现工作树干净，本轮未运行产品测试。

2026-12-02 stage: work | plan_id: PLAN-1102 | plan_revision: r2 | outcome: needs_replan（仅 T-02 接缝） | worktree_path: `D:/autostack/.wt/lang-1102/{auto-lang,auto-ui,auto-down}` | branch: 双仓 `plan-1102-dev`，down detached | base_commit: lang `c451c098b2` / ui `2e7eecba` / down `456c86ac8` | code_commit: lang `24e91f0090` | task_ids: T-01 完成，T-02 部分 | next_responsible_role: new（以实测收窄实现接缝，保持目标和验收）。

- 用户恢复 PLAN-1102。四项正式 AV 及 W2 的上游前置已齐。AutoUI 主检出预存 `Cargo.lock` 及文档改动，测试在已提交基线的独立工作树执行。当前两实现树 clean。
- 对照探针在 Windows x64 直接将四项正式作者模块送入 `compile_age_package_event_program` 和 `acmod::build_root_package`。初次 MAP 在 Atom 编译处因生成名字带 `Life.Tick` 的句点失败，另三项已过前门但建 DLL 拒绝 `age.scene3d.load.v1`。修复生成名后四项均过前门，MAP 首错前移到 `age.map2d.load.v1`，ASSET/PBR/CLIP 仍为上述场景资源导入。MIR 核到资源模块初始化确实调用 ctor 并写入全局，不能当作未用 import 跳过。最终探针退出 4（四项原生 build 未通过）。`ac-package-probe-postfix.log` SHA256 `3a90887f63f257ee905b26b1fa0705ae2bc47fc2652efa56bd9c618409f5400c`。
- `24e91f0090` 将机器入口符号与带点的生命周期消息身份分离，原 `Life.Tick` 与用户消息 `Life_Tick` 在回执仍可区分。MAP 共用投影接受当前实例的相机读取，AV 入口继续用原读取机制。
- 定向命令 `cargo test --offline --locked --manifest-path experimental/ace/Cargo.toml -p ace-core -p ace-av --test conformance --target-dir target/plan1102-ac-probe plan099_tilemap -- --test-threads=1`，core 4/4、av 2/2；回放准备 0.24 秒，测试体 0.05/0.10 秒，总 0.664 秒，清理未单独计时。首次冷编 86 秒，stable 拒绝 `--report-time` 因而未执行测试体，移除参数复跑。新增生命周期标识区分用例 0.131 秒（独立进程），扩展的原 AV 相机判据 0.052 秒。原基线的无关编译 warnings 保留。无产品测试或 GPU 实跑。

2026-12-02 stage: goal | plan_id: PLAN-1102 | plan_revision: r2 | round: 4 | from: work | to: new | status: executing | outcome: needs_replan | worktree: `D:/autostack/.wt/lang-1102` | commit: `24e91f0090` | next: new（原任务内补足 AC 图形宿主接缝）。

2026-12-02 stage: new/revision | PLAN-1102 r3 | outcome: pass | 按 T-02 原样探针修订 §5–6 的宿主接线与验证。沿用已授权范围与原 AC 条款。T-01 保持完成，T-02 从 MAP/ASSET 的双服务最小机码闭环开始。next: work。

2026-12-02 stage: goal | plan_id: PLAN-1102 | plan_revision: r3 | round: 5 | from: new | to: work | status: executing | outcome: pass | worktree: `D:/autostack/.wt/lang-1102` | commit: `24e91f0090` | next: work

2026-12-02 stage: work | plan_id: PLAN-1102 | plan_revision: r3 | outcome: progress（T-02，原生资源桥） | worktree_path: `D:/autostack/.wt/lang-1102/{auto-lang,auto-ui,auto-down}` | branch: 双仓 `plan-1102-dev`，down detached | code_commit: auto-lang `b6ea033b00` / AutoUI `59f96377` | task_ids: T-02 继续，T-03..05 未开始。

- 两个已受检的 AGE 名义导入经 native state-root 的版本化宿主表派发。按共同前门依赖顺序执行包资源初始化，并把返回的 SHA-256 与字节长度写入 owned record。图形模块按 `open → bind → init`，原 v1 仍保 27 个服务和初始化后绑定。设计 67 §5.1 记录新表与旧表的契约。此前合成的组件入口没有调用包的资源初始化，单凭 DLL 能装载无法验此义务。
- 原样四输入 Windows x64 探针，实际构建 DLL、校验回执、装载并调用根入口。四项分别观察到正确的资源符号和原相对路径，拒绝未绑定、v1 表、错回执签名及错结果类型，修正回调结果形状后同根重试通过并释放。MAP `Life.Tick` 相机 15→16，PBR `Boost` 能量 0.4→0.8，CLIP `Pause` 布尔 true→false，均由机器字段入口读取。ASSET 原样输入没有事件，验证其实际资源调用、初始化及释放。探针宿主使用固定 64 字节 digest，正式驱动入口、真实资产准入、GPU、两实例与作者图形回调仍待验。
- 探针命令为在语言工作树 `cargo build --offline --locked --manifest-path <plan-1102>/ac-package-probe/Cargo.toml --target-dir target/plan1102-ac-probe`，再运行该 debug exe，参数为同组 AutoUI 根和 `<plan-1102>/native-module-probe`；编译与产物进程分开。四项合计 wall 0.680 秒，退出 0，未单列用例计时。材料 `ac-host-identity-machine.log` SHA256 `421d38ebf4098900e4c42c16d3d0a2a008e62688ed117a59acd8766b288fb91a`，探针 SHA256 `f20636cfb6e2d0ac66772d40854c6424820a0864b361b6d4bfe920792808e1b4`。
- 兼容验证 `cargo test --offline --locked --manifest-path experimental/ace/Cargo.toml -p ace-native --test acmod_host_lane --target-dir target/plan1102-ac-probe -- --test-threads=1`，同树 `runtime-dev` 准备文本与 in-process 集合库，准备 1.742 秒，冷命令 44.564 秒。冻结编译后复跑 12/12、0 忽略/过滤，测试体 1.05 秒，wall 8.701 秒。只保留旧有 warnings。本轮无新增固定组用例，未跑统一组。
- AutoUI 驱动 SDK 绑定 `b6ea033b00` 的 Git blobs，`prepare_sdk --verify-only` 通过 675 base、1893 overlay、17 local packages。overlay SHA256 `c000ad52179c35beaf99b0544bb75a915afd2cb7dd94a15cad3cf23e24c2b131`。AutoUI desktop v1 适配沿固定的旧表长度，AutoUI 产品构建尚未执行。

2026-12-02 stage: goal | plan_id: PLAN-1102 | plan_revision: r3 | round: 6 | from: work | to: work | status: executing | outcome: pass（T-02 原生资源桥有进展） | worktree: `D:/autostack/.wt/lang-1102` | commit: `b6ea033b00` / `59f96377` | next: work（把表绑定、原生投影与提交接入现有图形运行入口）。

2026-12-02 stage: work | plan_id: PLAN-1102 | plan_revision: r3 | outcome: progress（T-02，MAP 实资产、机器状态初帧与生命周期） | worktree_path: `D:/autostack/.wt/lang-1102/{auto-lang,auto-ui,auto-down}` | branch: 双仓 `plan-1102-dev`，down detached | code_commit: auto-lang `b6ea033b00` / AutoUI `d8f67335ac` | task_ids: T-02 继续，T-03..05 未开始。

- 原 `age-map-player` 新增显式 `--ac-modules <dir>`。入口准备一次源绑定 DLL，每次挂载独立打开、绑定、初始化与释放根。机器 `age.map2d.load.v1` 回调消费原 `TileMapFiles::load` 的路径限制、地图元数据和 PNG 验证；该次验证过的资产直接交给原 `TileMapGpu`。初帧及 viewport 改变时从机器字段读相机，沿原两层投影提交。
- 原 `tests/plan099_map.rs` 的源码、双层 32 块和三个原 atlas 像素在计划暂存区复现。单实例执行 `cargo build --offline --locked --bin age-map-player`，预先指定文本 runtime，依次运行 `age-map-player <fixture> --ac-modules <out> --verify-lifecycle` 与原 AV 命令。AC 和 AV 各 20 次挂载、清空与释放，各 40 次 Windows wgpu 呈现。AC 重放 0.771 秒，AV 0.784 秒。AC 产物 SHA256 为 DLL `42996a91ba8e6a2f8721a20dcc5d7db616912ddd35d3684cb2ff5cd4fc1b1b89`、回执 `3bd99f986831fbe5eef1be066d02c1b0fc86fabd45c1d6f7345dcc2b5e87f144`。
- 首次坏 PNG 在验收会话结束时，原 AV 和新 AC 都在空 GPU runtime 的析构路径以 2173 退出。修正为先完成 CPU/机器资源准入再创建窗口和 GPU。复跑坏 PNG 的 AC/AV 都以 1 回报 `tilemap.atlas-format`。保持 PNG 完整、只更改地图中 atlas 摘要的 AC 负控以 1 回报 `tilemap.atlas-identity: atlas.png`，其后好样本重放以 0 退出。
- `cargo test --offline --locked --test plan099_map -- --test-threads=1` 4/4、0 忽略/过滤，编译 9.76 秒，执行 5.51 秒，清理未独立计时。仍需机器 Tick、两实例、作者图形回调及拒绝/热更恢复的 AC 同源证据；完整固定组与其他原产品入口未执行。

2026-12-02 stage: goal | plan_id: PLAN-1102 | plan_revision: r3 | round: 7 | from: work | to: work | status: executing | outcome: pass（原 MAP 入口的 AC 挂载阶段有进展） | worktree: `D:/autostack/.wt/lang-1102` | commit: `b6ea033b00` / `d8f67335ac` | next: work（机器 Tick 与 GPU 候选提交共事务）。

2026-12-02 stage: work | plan_id: PLAN-1102 | plan_revision: r3 | outcome: progress（T-02，MAP Tick/拒绝恢复/源码更替） | code_commit: auto-lang `8e639e43d2` / AutoUI `526e0776d0` | task_ids: T-02 继续，T-03..05 未开始。

- 只用两个资源端口的图形模块可声明 `candidate_entry`。机器 handler 跑完后在原状态根 epoch 内回调宿主。回调可读候选字段并准备 GPU 资源。任一拒绝复用原 rollback，成功才用已准备的 GPU 帧替换。原机器 handler 与两版绑定表帧继续可用。设计 67 §5.1 记录 frame、非重入和提交顺序。
- 四份原源码的独立 native 探针构建并加载 Windows x64 DLL。MAP 的 Int、PBR 的 Float、CLIP 的 Bool 均由真实机器入口先写候选、拒绝后恢复、重试后提交。伪造候选符号及空回调拒绝。原宿主 lane 在显式文本与集合库环境下重放 12/12，测试体 1.43 秒，0 忽略/过滤。第一次未提供实际集合库路径的 0 秒空跑未纳入结果。native 产物探针日志 SHA256 `79fa90282036cea6ab3f2509bac037dbce16d05715c920a5b73f1494da0c8a29`。
- AutoUI 从 Git blob 刷新 1893 文件 overlay。原 MAP 资源与原 GPU ROI 在两个实例上复验。共享同 DLL，两实例独立 Tick 2:1 后相机 x=17/16，绿色碰撞格在原坐标读回。居民块上限拒绝时，保留旧帧 Arc 与原 GPU 像素，缩小 viewport 读回机器 x=0，重试提交 x=1 / tick=1。原作者的缺失 asset 属性、越界路径均拒绝并保留上一帧。成功更改 handler 后按新源码重放已接受的 Tick，保持 tick 序号。原资源改绑 `alt.json` 后回读蓝色像素，旧代与候选 DLL 释放后临时版本目录为空。重放 2.108 秒，日志 SHA256 `a82342ef25f712129f85068db227acaf1601bb5be467cb7d4e20857b06d01ba0`。首次源码负控未命中 CRLF 对照夹具，修复为确实删除属性后复跑。
- `cargo test --offline --locked --test plan099_map -- --test-threads=1` 4/4，0 忽略/过滤，编译 21.41 秒，执行 6.41 秒。另单实例跑 `age-map-player <fixture> --ac-modules <output> --verify-lifecycle`，20 个真 Windows wgpu 挂载均执行并提交首个 AC Tick，初帧、Tick 帧和清空帧合计 60 次呈现，0.867 秒，日志 SHA256 `fbb0d8f9cb45d3792595e702189d206ea3783aac27b5572f49caec83ffb7281f`。AC `--gfx-tick` 作者回调与完整 MAP 边界 oracle 尚未验收。ASSET/PBR/CLIP 当前仍待共享资源接线与实际 3D GPU 行为。

2026-12-02 stage: goal | plan_id: PLAN-1102 | plan_revision: r3 | round: 8 | from: work | to: work | status: executing | outcome: pass（MAP 机器事件与 GPU 事务） | worktree: `D:/autostack/.wt/lang-1102` | commit: `8e639e43d2` / `526e0776d0` | next: work（复用资源与候选入口接 3D 场景，以及补 MAP 图形回调）。

2026-12-02 stage: work | plan_id: PLAN-1102 | plan_revision: r3 | outcome: progress（T-02，ASSET 的实资源、实际 GPU 与恢复） | code_commit: auto-lang `6742ee563e` / AutoUI `df06d491a0` | task_ids: T-02 继续，T-03..05 未开始。

- 原 `age-scene-player` 接 `--ac-modules <dir>`，机器根调用 `age.scene3d.load.v1`，复用 `NeutralGfxHost` 的静态资源闭包准入。根持有实际准入的 mesh、材质和贴图，原 `SceneAssetSession` 使用同一份资产和共享前门给出的 literal 选择器及位置。源更替、重新准入、拒绝、过期候选及关闭沿原设备和视图入口处理。
- 真实 100 glTF、同工程 GLB 变体的 AC/AV GPU 擷取均为 480×320，PNG 字节和 SHA256 `52db740600757e45b5a7d0f2c2f696e4e0cd756627a40741861c938388aaaba7` 一致。删改纹理路径的 AC 负控退出 1，具名 `app::resources @24..42` 与 `missing.png`，未生成画面。有效工程重放退出 0。原 100 ROI 和最后持有者的两个断言体改用 AC prepare 入口独立运行，通过源位移、四个实例共享两个 mesh、GPU 上传复用、删纹理回滚、过期候选拒绝、合法恢复、最后 pin、拒绝关闭仍被观察的面和 20 次挂载释放，wall 7.599 秒。探针日志 SHA256 `0e3316888e1fc176a78d0ea6fce073c51422f4b94130c6a2ace2203b394a0a21`。
- 语言侧 `cargo test --offline --locked --manifest-path experimental/ace/Cargo.toml -p ace-av --test conformance --target-dir target/plan1102-ac-probe plan100_scene -- --test-threads=1` 2/2，1877 过滤，0.07 秒。AutoUI `cargo test --offline --locked --test plan099_map --test plan100_asset --test plan101_pbr --test plan102_clip -- --test-threads=1` 4/6/3/4，均 0 忽略/过滤，编译 18.22 秒，各测试体 6.55/3.31/5.05/3.22 秒。共享 host 后复跑原 MAP 60 次呈现，0.915 秒。尚无 ASSET 仓外冷包 AC 证据。

2026-12-02 stage: goal | plan_id: PLAN-1102 | plan_revision: r3 | round: 9 | from: work | to: work | status: executing | outcome: pass（ASSET 实际资源及 GPU 主要判据） | worktree: `D:/autostack/.wt/lang-1102` | commit: `6742ee563e` / `df06d491a0` | next: work（从同一 AC 根读取原 PBR/CLIP 的类型化属性）。

2026-12-02 stage: work | plan_id: PLAN-1102 | plan_revision: r3 | outcome: progress（T-02，PBR/CLIP 原机器表达式、实际渲染与恢复） | code_commit: auto-lang `44f02bda9f` + `8da59fbf31` / AutoUI `4138922fbe` | task_ids: T-02 继续，T-03..05 未开始。

- 共享前门为原 PBR/CLIP 表达式生成读取同一根的机器入口。回执钉行、属性、元组轴和 Int/Float/Bool/Str 结果。在机器候选回调内完成资产、动画和 GPU 候选准备，入口成功才发布；资源身份未变时保留原状态根。真实资源必须按原事件时点重新准入，闭包改变时新根重放已接受消息后再纳入候选；世界时钟继续使用已准入字节。作为负控，浮点除零现在以具名 `DivByZero` 返回，标量缓冲保持，且后续原事件仍可执行。
- 原四项机码探针读取 PBR `redKey.energy` 0.4→0.8、`greenFill.energy` 0.6、`painted.base_color_linear[1]` 0.2，CLIP 分别读两行 Move/Idle、playing=false、seek_serial=1、seek=0.5。日志 SHA256 `c04ce2667b64afe424a4d5b3e5f594553f46a4240f278eb222ac36160dcf5667`。原 `age-scene-player` 走 `--pbr/--clips --ac-modules <dir>` 及其正式事件和时钟参数，480×320 的 PBR `Boost→Glow` 输出和 CLIP `Move→0.25→Pause→Step(0.125)→Seek` 输出分别与 AV 同像素字节。
- 保留原 101 三组与 102 四组独立断言并使用 AC 正式准备入口重放。PBR 3/3，wall 6.340 秒，涵盖 BRDF、真实 sRGB ROI、灯数量、坏候选、两实例材质、上传与收支；日志 SHA256 `ec17e1aa0da84191b8d014a839b44f1163bf90cbe10519a0e2973ada34fd85b0`。CLIP 4/4，wall 2.713 秒，涵盖两实例姿态和 ROI、原世界时钟、PBR 阴影、Pause/Seek/恢复、坏轨道/缺依赖、过期候选与关闭；日志 SHA256 `99bd479648c10fac4346d67dbcfd47b9f4f6f87174c5edd0cf87582d4cbf0eb2`。初次 PBR 负控发现通用数值失败混淆除零，CLIP 负控发现缓存资源掩盖外部缺依赖。修复后用同断言重跑。
- 语言侧原 PBR/CLIP conformance 定向运行 4/4、1875 过滤、0.23 秒。AutoUI 原 099/100/101/102 套件复跑 4/6/3/4，均 0 忽略/过滤，编译 21.82 秒，各测试体 5.53/2.82/5.00/3.40 秒。仍待正式 AC 冷包、MAP 作者回调、Gallery/Showcase 实跑及最终冻结门禁。

2026-12-02 stage: goal | plan_id: PLAN-1102 | plan_revision: r3 | round: 10 | from: work | to: work | status: executing | outcome: pass（PBR/CLIP 原机器与 GPU 主要判据） | worktree: `D:/autostack/.wt/lang-1102` | commit: `8da59fbf31` / `4138922fbe` | next: work（接四项仓外预编译冷启动并推进剩余正式入口）。

2026-12-02 stage: work | plan_id: PLAN-1102 | plan_revision: r3 | outcome: progress（四项 AC 仓外冷启动） | code_commit: auto-lang `27a67caa7c` / AutoUI `049333561d` | task_ids: T-02 继续，T-03..05 未开始。

- 原两个播放器的 `--ac-modules <dir>` 首次准入时封存 `main.ac-assets.json`。部署时将 `main.acmod.dll`、`main.acmod.json`、`main.ac-assets.json` 与实际源/资源一同复制，再以 `--ac-load <dir>` 启动。装载前验完整模块源清单和 DLL/回执身份，图形初始化后验各真实资源的 SHA256 与闭包字节长度，错误不发布窗口或擷取。
- 实跑 `python <plan-1102>/verify-cold-assets.py <auto-ui-target>/debug`，把两个播放器和四组输入从 A 复制至仓外 B。子进程 PATH 仅 Windows 目录，清除编译器/SDK/runtime 环境覆盖，确认 cargo、rustc、rust-lld 和 link 不可解析。B 的 MAP 仍有 20 次机码 Tick 与 60 次 wgpu 呈现。ASSET、PBR、CLIP 各自 GPU PNG 与 A 逐位元相同。DLL 内容、回执 ABI、作者源码、有效但漂移的 glTF、缺贴图五个负控分别退出 1，未输出图像；原样旁路重放退出 0。总 wall 14.138 秒，`ac-cold-assets.log` SHA256 `21229e498796d99f2d7335254454ba665eeaf5910bdb1a6dbe2715c6c50be931`，四组部署身份摘要 SHA256 `1519fed83fbf5bda005d5741e5238d39965985e113d8c0f9c1bccd1ef31b3525`。
- native 原 `acmod_host_lane` / `acmod_loadable_module` 定向复验 12/13，均 0 忽略/过滤，编译 24.80 秒，各测试体 1.18/1.42 秒。四组的既有分母外仍需完成 MAP 作者图形回调与 Gallery/Showcase。

2026-12-02 stage: goal | plan_id: PLAN-1102 | plan_revision: r3 | round: 11 | from: work | to: work | status: executing | outcome: pass（四项仓外预编译冷启动） | worktree: `D:/autostack/.wt/lang-1102` | commit: `27a67caa7c` / `049333561d` | next: work（复核并推进 MAP 原图形回调、Gallery 与 Showcase 的未接入口）。

2026-12-02 stage: work | plan_id: PLAN-1102 | plan_revision: r3 | outcome: progress（Gallery/Showcase 原闭包实探与 Showcase 迁移源机码轨迹） | code_commit: auto-lang `27a67caa7c` / AutoUI `049333561d` | task_ids: T-02 继续，T-03..05 未开始。

- age-examples `ea0fc59` 的 22 条目、47 个声明产物变体逐一读取原生成 closure 源码。47 个中，6 个进入 native lowering，其中 G01 五个 DLL 编译并装载成功，G02/main 具名拒于 `lower.intrinsic`，41 个原闭包由共享前门在语法、场景元素或属性形状处具名拒绝。实际原入口的窗口、输入与画面未验收。名单及选定入口 SHA256 `75db7067f8e3678df593a8038f5c60c28ca5a857a8188a76e1d786c444022d30`。
- Showcase 原作者源及原冻结 closure 均在 `app::dial @403..407` 以 `expected fn, found node` 拒绝。1099 原迁移闭包编译、校验并加载 Windows x64 AC 根，实际读得 `Inc×2/Pick2/Pick3/Tick×3 = [2,2,20,5,3]`、Reset 全零，去掉 Pick3 的反例为 `[2,1,20,4,3]`。Dial 用同一机器 DLL 的两个根按原 start/step 种子与 2:1 次数派发，观测 (0,10)→(2,12)。仍需原 054 区域、事件和组合 GPU。上述 50 项的探针命令 split build/run，实跑 4.139 秒，日志 SHA256 `65b7af2c80e5ce43fd7b09a9e4142a82574f8c3636b79587b97e020bfe3504e6`。
- 原 099 的 `graphics_tick` 作者源包含 List<int> 助手、sweep/segment、行移动和精灵帧。带准备好的文本库及 in-process 集合库，前门通过，首次 native 拒绝是 `age.query2d.sweep.v1` 不在当前绑定表，0.144 秒。日志 SHA256 `52b6b61e5bd06f46aec7ae1403f1cbd8012865e4a19990a5bdd727339d98d7d0`。该负控保持原 MAP 附加 hook 的全部源码。

2026-12-02 stage: goal | plan_id: PLAN-1102 | plan_revision: r3 | round: 12 | from: work | to: work | status: executing | outcome: pass（原闭包首阻断及迁移机码轨迹已复核） | worktree: `D:/autostack/.wt/lang-1102` | commit: `27a67caa7c` / `049333561d` | next: work（达到本次自动链默认轮数上限，保留全部已验检查点）。

2026-12-02 stage: work | plan_id: PLAN-1102 | plan_revision: r3 | outcome: progress（MAP 原作者图形回调与事务） | code_commit: auto-lang `e6975a7f69` / AutoUI `e85a26a75a` | task_ids: T-02 继续，T-03..05 未开始。

- 原 099 `graphics_tick` 在 Windows x64 AC 根中调用原有 2D 宿主。版本 3 的服务表保留 v1/v2 的 27/29 项边界，只有新图形 ID 使用扩展帧。原机器回调同一 Tick 触发 6 次调用，预算 28，回调号 1，query epoch 顺序为 `[1,1,1,1,1,2]`，观测墙 2144、相机 x=15、扫掠 x=15.8/t=0.3 及蓝绿 GPU ROI。原 `age-map-player --gfx-tick graphics_tick --ac-modules … --verify-lifecycle` 完成同一原生 wgpu 窗口的 20 轮、60 次呈现，0.905 秒。运行日志 SHA256 `78b62bcb359715bacfd81596717935be2ca6a8fd65e54e0d1438da03bc2df68e`，播放器日志 `35c52815b40d88405177f3af4e5e292ffebe67a0d7cbabe51e137c7102e5d766`。
- 负控把原回调最后的精灵帧改为 `-1`。随后的拒绝保留原相机、行和查询状态、原 GPU 帧及像素；有效重绑后相机 x=16、Tick=2。另证没有 `Life.Tick` 的模块也从同一机码候选入口打开事务。冷装载在候选发布前核定封存资源闭包；五条仓外运行、八个负控及一次有效重放在 19.324 秒退出 0，新增负控含回退到 v2 服务表、255/257 格的 chunk。原钩子名由已验回执绑定，冷端不需重复传 `--gfx-tick`。最终冷启动日志 SHA256 `92eca662a738cbc244021652a621a868ad3c8700dcb777f203b3827af8a6b08a`。
- AutoUI 原 099/100/101/102 为 4/6/3/4 通过、0 忽略或过滤，编译 16.76 秒，测试分别 7.30/2.43/3.91/2.29 秒。native 原 12/13，编译 23.06 秒，测试分别 2.78/2.61 秒。AV 图形账本 3/3，43 过滤，编译 22.34 秒，测试体不足 0.01 秒。原套件日志 SHA256 `d7aa37f2eb012a214aff9d14eba5231d8d02aa60085c06310a8987e2382a548c`。
- 补查 Showcase 原 054 生成的 `world.at`。在探针副本末尾追加一个空根以满足包入口后，仍首拒于原 `var @263..266`，说明原生成行为也需要执行接线；本检查未替换冻结产品。日志 SHA256 `105c34a1273113e849c6473a8fe741ff5c099dafbfca2cc2e811e6713bbdfb36`。

2026-12-02 stage: goal | plan_id: PLAN-1102 | plan_revision: r3 | round: 13（续跑） | from: work | to: work | status: executing | outcome: pass（MAP 原作者钩子检查点） | worktree: `D:/autostack/.wt/lang-1102` | commit: `e6975a7f69` / `e85a26a75a` | next: work（Gallery 与 Showcase 原产品入口）。

2026-12-02 stage: work | plan_id: PLAN-1102 | plan_revision: r3 | outcome: progress（Gallery G02/main 原 GLB 接线） | code_commit: auto-lang `a29a2d5ee1` / AutoUI `5e8b5c3815` | task_ids: T-02 继续，T-03..05 未开始。

- 冻结 age-examples `ea0fc594b2` 的 G02 源闭包、生成场景及 GLB。`ac.host.table/4` 追加 `(str) → Model3D`，前三版编号与帧保持。`autographics-authoring --open <原 scene.agscene> --ac-modules <目录> --frames 90 --report <报告>` 中，机器初始化向宿主准入 `badge` 的原 1528 字节 GLB，回执为 `42c9da673fc67ccb0c65d4b337608834efd28a499f7e460866dcfc5ff2a0c671`。原 `Storage::load_project` 逐位核对产品和机器准入的同一几何对象并使用原 wgpu 画布。路径从生成源码闭包解析且限制在同一产品目录。
- 原 O01–O05 对应检查全部通过。原窗口 90 帧退出 0，以原独立采样得到红、绿各 55，3D 擷取 `77846987113b57353e4b49fade263dc3a5d93ba51c75c162bbf87cbb8244717a` 与冻结结果相同，原 `--inspect` 的文档与 AC 窗口一致。复制到仓外 B，以 `--ac-load` 冷启，清除 SDK/runtime 环境且无工具链，绑定和擷取相同。篡改原 GLB 后退出 1 且无擷取，原字节恢复后重放通过；将表 4 换成表 3 在画面前拒绝。整项 29.579 秒，日志 SHA256 `32bc7bf890a6a3fbbcbbc4e892330583e82ed2a66a865bc30280542c814d0277`。
- 用原 `verify_node3d_basics.lifecycle` 的独立断言在冷端执行 20 轮原窗口/停止，每轮 30 帧并核文档和擷取，20 轮通过，113.823 秒，日志 SHA256 `02a4a2a1346336a548ce3e9b91d559a930b9ab414f1a2827f8ebc1f34582dd98`。定向 native 兼容原套件 12/13，编译 30.05 秒，测试分别 2.91/1.96 秒，0 忽略/过滤。AutoUI 增加了原作者工具 AC 启动参数；Gallery 外层目录启动器仍沿用旧引擎锁，完整 Gallery 交付继续。

2026-12-02 stage: goal | plan_id: PLAN-1102 | plan_revision: r3 | round: 14（续跑） | from: work | to: work | status: executing | outcome: pass（G02 原窗口、独立 GPU 判据与生命週期检查点） | worktree: `D:/autostack/.wt/lang-1102` | commit: `a29a2d5ee1` / `5e8b5c3815` | next: work（G01 材质与其余原 Gallery/Showcase 入口）。

2026-12-02 stage: work | plan_id: PLAN-1102 | plan_revision: r3 | outcome: progress（Gallery G01/main 原静态场景） | code_commit: auto-lang `7868766be1` / AutoUI `b371109174` | task_ids: T-02 继续，T-03..05 未开始。

- 原 main、v-color、v-position、v-order、v-visible 五套源码按原闭包编译和装载。每个机器根以原初始化顺序求五个 Material2D 的 20 个 Float 通道。原 `--open` 增加 `--ac-modules` 和 `--ac-entry` 选精确闭包；原渲染对象直接使用机器返回的 RGBA。`Disc` 参数按共享前门绑定到源材料，五套模块本地观测 0.709 秒。日志 SHA256 `c6298e7485a37d597e9c32c3d0d3775ede0738ce19f0bd43daea722b7b5e6170`。
- 五个原变体逐个在原生窗口呈现 90 帧，GPU SHA256 逐一等于原冻结结果。原独立公开窗口采样得到底图蓝 187、红 144、绿 112、黄 0，红蓝叠色 `(155,133,188)`，换序后 `(188,133,157)`，换色蓝降到 0、绿到 334，位移消除重叠，显示样例黄 36。底图和换色在仓外 B 以预编译模块冷启，捕获不变。篡改生成文档的颜色与将读轴置 4 分别在窗口前拒绝，恢复重放成功。首轮 D 槽报满，定向清理本计划的可重建编译缓存 4.9 GiB 后重放。成功轮 194.938 秒，日志 SHA256 `46c93a3f1ad4c8fbb1e37ca598600fc46f01a4cb346827c71e1321957bd3de55`。
- 原 `checks/node2d_basics/gallery_runtime.rs` 的 `B01-01..12` 在原 wgpu 无窗 Play 入口全部通过。探针仅替换 G01 资源准入为预编译 AC，保留原 ROI、绘制顺序和阈值，使用原运行器 32 MiB 测试线程栈。测试体 15.11 秒，收据 SHA256 `900c8e9baea4be2c5107a5742fe707d999ef8e5518b451a3d6e641c5c51a8cd7`。native 原 12/13（编译 20.93 秒、测试 1.05/2.46 秒）；ace-core `plan981_resource_identity` 8/8（1078 过滤、编译 36.26 秒、测试 0.06 秒）。

2026-12-02 stage: goal | plan_id: PLAN-1102 | plan_revision: r3 | round: 15（续跑） | from: work | to: work | status: executing | outcome: pass（G01 五个原变体与 12 条独立 ROI 判据检查点） | worktree: `D:/autostack/.wt/lang-1102` | commit: `7868766be1` / `b371109174` | next: work（G03 原层级与其余 Gallery/Showcase）。

2026-12-02 stage: work | plan_id: PLAN-1102 | plan_revision: r3 | outcome: progress（Gallery G03/2d、G03/3d 原层级） | code_commit: auto-lang `5ff3917961` / AutoUI `a22486b9f9` | task_ids: T-02 继续，T-03..05 未开始。

- 共享前门保留原 group2d/group3d 的场景父行索引、同域与声明顺序，采纳原 player3d/mob3d 叶。六个原闭包均编译、装载并由机器读回全部本地坐标及显式可见性。作者工具 `--open` 和 `--inspect` 均支持同一 AC 产品，把机器值交给原层级与渲染宿主。六变体的世界轨迹为 2D `(35,5)`→`(55,5)`，3D `(1.8,1)`→`(3.8,1)`，隐藏祖先保留子物件本地身份并遮蔽后代。日志 SHA256 `d76fb2b880cd2fe70f466cd963532a1af157570f361d25c02c03bd1d488042c6`。
- 仓外预编译 B 保持原两尺寸的可见/隐藏 GPU SHA-256，原 `O06–O11`、`B03-01..06` 全数通过。独立验收继续执行原 wgpu Run/Stop、坐标及 ROI；两份合法 JSON 的父关系/平移漂移分别在发布前拒绝，恢复后有效。窗口/冷端 123.377 秒，日志 SHA256 `0ff89ed9abdce9115fb43807d62283e102b9023c588d2cc1bac803f850880d6e`。2D 原独立测试体 3.43 秒，收据 `75eadd2376ebb98d22fea7d2bc97c0002db5add876cea112c54ac371f36399e1`。原 3D 窗口与检查 20 轮通过，103.283 秒，日志 `d1cb5996cfea95b28c45d554e020262af64fb7c1e3e562d32f1f73ca49d65f74`。
- native 原套件 12/13，编译 26.41 秒、测试 1.35/1.55 秒。`ace-core plan981_` 首轮 251 PASS、2 FAIL，受影响 AGE package 裁剪重签后 252 PASS、1 FAIL、833 过滤。原 `p981_grammar_ids_match_the_recorded_frozen_values` 首遇 Closures 基线签漂移。前后分别编译十七个裁剪，只有 `age-package` `14cc1b30…→885e50ac…`，其余十六字节一致。Closures 前后均 `8907cd3a…`、旧冻结值 `3ca6a928…`，保留基线红及未改的邻居冻结值，不充 PASS。对照日志 SHA256 `4ffa754885669f75e0aab9255084510482117b81dc2b239484c0cc9e10766263`。
- 同版重跑 Gallery 47 个冻结输入，12 个已原样编译装载，35 个前门拒绝；原 Showcase 两份输入仍具名拒绝，迁移版机码仍通过。完整 50 条公开输入探针 2.153 秒，日志 SHA256 `6cc1834ecc9412e3b6423d6eb5d3d7cd2952636698c8f640d3bcde8b051ec6bf`。

2026-12-02 stage: goal | plan_id: PLAN-1102 | plan_revision: r3 | round: 16（续跑） | from: work | to: work | status: executing | outcome: pass（G03 两尺寸、六变体、原独立判据） | worktree: `D:/autostack/.wt/lang-1102` | commit: `5ff3917961` / `a22486b9f9` | next: work（G04 原编辑器产品和动态图形入口）。

2026-12-02 stage: work | plan_id: PLAN-1102 | plan_revision: r3 | outcome: progress（Gallery G04/2d、G04/3d 原编辑器场景） | code_commit: auto-lang `b6a62a69d5` / AutoUI `b30f6e641b` | task_ids: T-02 继续，T-03..05 未开始。

- 两个原双出口闭包编译装载，分别读到 46/32 个机器坐标、比例和 RGBA 通道。原 `--inspect` 两尺寸产物的文档、世界与 GPU 擷取和普通原入口一致，读回真实 6/5 个原对象。仓外 B 无 SDK/compiler，`--open --ac-load` 各 30 帧，两个 viewport 的擷取继续一致。移除 helper、移动 player、换 Mob kind、截断产品四反例各退出 1，原字节恢复过。窗口/冷端 27.007 秒，日志 `ce8ea669c42537bc23e5faf17119d71eb2a7394dcc6346a0b000c37df26ba4fd`。
- 以仓外冷模块作为原 `node_editor_projects` 的唯一初次准入，保留原 20/34 阶段映射、选取、拖动、捕获、撤销、保存/重开及 20 轮资源收支逻辑，7/7 全部通过，编译 25.31 秒、测试 10.10 秒，日志 SHA256 `1b101e0bfa6ef43c23fc3922349f96975e6659c0860b45f2ae8fc771b72c0a7e`。原 D-02 真实 OS 输入层保留原具名 pending；原生成器及 E11 已冻结输入未被本验证替换。

2026-12-02 stage: goal | plan_id: PLAN-1102 | plan_revision: r3 | round: 17（续跑） | from: work | to: work | status: executing | outcome: pass（G04 双出口原编辑器窗口及原 Host/GPU 电池检查点） | worktree: `D:/autostack/.wt/lang-1102` | commit: `b6a62a69d5` / `b30f6e641b` | next: work（旧作者 `Life.Tick(dt)` 及动态图形宿主）。

2026-12-02 stage: work | plan_id: PLAN-1102 | plan_revision: r3 | outcome: progress（原生命周期语法与图库动态输入复测） | code_commit: auto-lang `ee7291b717` / AutoUI `b30f6e641b` | task_ids: T-02 继续，T-03..05 未开始。

- 原 `on { Life.Start -> …; Life.Tick(dt) -> … }` 经共享前门绑定为受检生命周期。`dt` 在调用内从原 `age.tick.dt.v1` 宿主读取一次，原 scene 的无注解标量 `var` 保留为机器状态。探针从 0 更新到 0.125，故障拒绝保留原状态，重试到 0.375，Start 归零；退出 0，0.306 秒，日志 `7fdb9ecda7091f7f38efc183d9b03cc1067b508a96b1c823dd104239a2d756a4`。事件原 14/14，语法包面身份原 3/3。`age-package` 裁剪 `885e50ac…→d0d8d8d8…`，前后十六邻居实测相同。
- 再探 50 条输入，17 条编译装载、3.018 秒。其中原 Gallery 16/47，另 1 条为 Showcase 迁移试件。新装载的 G05/3d segment 和 segment-changed 回执仅有 Life.Start 和 GLB 身份服务，真实 Life.Tick 及图形/查询尚未接入，不充 G05 交付。原 G06、G08/2d 前门现达 solid2d，G09 atlas 达 character2d，G05/2d 达 camera2d 或 character2d。日志 SHA256 `02cb9511cfa39db4689ac57a667541b949511218353ce3bed8879f2e71bec448`。
- 原 054 生成 `world.at` 的普通 Auto 包车道能够读入未改的 21 个全局和 49 个函数。首次语义阻断是旧生成回调省略的返回型，一些无返回值的 click 回调在 Auto 包侧不能推断；另加空入口的对照仍同处拒绝。未执行原 Showcase 行为。探针 SHA256 `6684da4cf76afbe705bc43b883c039de61a0281d2315d01b8ab5b1dd84f7b302`。

2026-12-02 stage: goal | plan_id: PLAN-1102 | plan_revision: r3 | round: 18（续跑） | from: work | to: work | status: executing | outcome: pass（旧生命周期受检机码检查点） | worktree: `D:/autostack/.wt/lang-1102` | commit: `ee7291b717` / `b30f6e641b` | next: work（原生成行为的 AC 接缝，动态 Gallery 宿主）。

2026-12-02 stage: work | plan_id: PLAN-1102 | plan_revision: r3 | outcome: progress（原 054 生成行为流水线） | code_commit: auto-lang `0fa71d08e3` / AutoUI `b30f6e641b` | task_ids: T-02 继续，T-03..05 未开始。

- 原生成 `world.at` SHA256 `59f954df68a3fd71f01a36c2c84b32a235c9ca0a1f1af1467c938e85438d5ef9`。独立 CPU 探针保留源字节，经 AST 适配 25 个省略 Void 的函数与 259 个有界模块表索引写入，镜像附 18 个调用/观测探针。AST 适配后 21 个全局、67 个函数通过 Checked、MIR 和状态根准入。首次机器发射以 Unit 返回类型具名拒绝。修复后 Unit 在 stateful 私有 ABI 保留状态根与错误传递。
- 实际加载 COFF DLL 后，原 Start、Inc×2、两种 Pick、Tick×3 得 `[2,2,20,5,3]`，原 Reset 得 `[0,2,0,0,0]`，原 Dial `[0,10]→[2,12]`，Pair 可见性 `1→0→1`，原文本表首字节 `E6`。命令退出 0，DLL SHA256 `7217bcdb26ea6039ed65575ef39298326c0c85b92354e86d4331791cd72942ea`，日志 SHA256 `13ed0fa220f5bc60b93ec0a2ff9ebd845d306c44d7c1f8b0492eeb82dc64a856`。原 `acmod_host_lane` 12/12 和 `acmod_loadable_module` 13/13（运行 1.10/1.87 秒，退出 0；日志 `e1e26bd170c999ec0051760c91ccff21aa031ce906dbe59a15c3b23ea982002a`）。原作者格式、生产绑定、区域/动态属性和窗口证据继续。

2026-12-02 stage: goal | plan_id: PLAN-1102 | plan_revision: r3 | round: 19（续跑） | from: work | to: work | status: executing | outcome: pass（原生成函数 CPU 机码检查点） | worktree: `D:/autostack/.wt/lang-1102` | commit: `0fa71d08e3` / `b30f6e641b` | next: work（生成程序的受检生产编译与区域宿主）。

2026-12-02 stage: work | plan_id: PLAN-1102 | plan_revision: r3 | outcome: progress（054 生成行为的生产编译与冷模块） | code_commit: auto-lang `f74f178c8b` + `1e7d2b8ae9` / AutoUI `b30f6e641b` | task_ids: T-02 继续，T-03..05 未开始。

- 生成格式的显式包能力让同一绑定器解析省略 Void、旧式常量真假和模块 List 索引写入。无此能力的包面保持原路径。同名局部 List 不受改写，定向新增用例通过。包绑定组共 12 条，11 绿、1 红。红项为既有无生成能力的 `use lib.x.f.g` 路径诊断差异，实际 `source.module-missing` / 期望 `source.module-path`，最终冻结须核基线（日志 `d2803274abb0642817d37497ab15c747a4e0654dd4339fb9f28758fac9c9c818`）。
- 去掉独立探针包装函数，生产构建直接导出原 Start/Update、点击、纯读文本/属性和真正的模块初始化。普通 AC 根事务覆盖标量和 List，DLL/回执原子发布；读帧校验签名和写/宿主效果。真实旧格式行通过机码验证，2/3 参数读帧拷出完整 UTF-8 `旋钮`，两个根隔离，原状态轨迹与 round 19 相同。坏源码摘要、float 参数换 int、越界回调均具名拒绝，合法值保留。生产探针退出 0，日志 `f5cfb7eb9d22a65be8ceeb967c48a5de95e26b206b41d4f7aec168f9ded3d79c`；`acmod_host_lane` 12/12、`acmod_loadable_module` 13/13（0.99/1.42 秒），日志 `94610c653b6be91323c4fb04f75dc919ca477063130b2efa7cea5c2b28ead2a1`。

2026-12-02 stage: goal | plan_id: PLAN-1102 | plan_revision: r3 | round: 20（续跑） | from: work | to: work | status: executing | outcome: pass（054 生成行为生产模块检查点） | worktree: `D:/autostack/.wt/lang-1102` | commit: `1e7d2b8ae9` / `b30f6e641b` | next: work（原混合区域宿主与窗口探针）。

2026-12-02 stage: work | plan_id: PLAN-1102 | plan_revision: r3 | outcome: progress（原 Showcase 054 生成行为、组合 GPU 与实窗） | code_commit: auto-lang `1e7d2b8ae9` / AutoUI `1b19b47fcd` | task_ids: T-02 继续，T-03..05 未开始。

- 真实 `mixed_regions_window --ui <ui.json> --world <world.at> --ac-build <dir> --collections-lib <lib>` 与 `--ac-load <dir>` 共用生成/加载核验。回执绑定原 `world.at`、`ui.json`、`identity.json` 和三份作者闭包，原区域宿主通过已声明帧调用同一根。图形树、布局/代次、组合输入与像素路径沿原宿主。错闭包在窗口前拒绝，修改 `dial.at` 后实际入口退出 101，原文件恢复并重放（日志 `bff6209371ea02d98d6604e612261d885f44adacb7d6da9517a454b90148c21c`）。源仍为 age-examples `ea0fc594b2`。SDK 是 `1e7d2b8ae9`，675 基座＋1894 overlay。DLL/回执 SHA256 分别 `ef4fabc8fd5d4e01d3c45f18cdb0f20fe093bebba133af4609ad22b7b8020572` / `3557a62f5af7fe9307bb16582aecfdfa2a2ad5c35172e10925f296d10b929db`。
- 用 AG021 原 `checks/mixed_regions_contract.rs` 与 `checks/mixed_regions_window.rs` 的实际源、判据和事件次序，只把构造换成本次预编译 AC 模块（探针生成脚本 SHA256 `ecd2619c9c4a42ac935b562110d37cd97bcd921114da44c91a41e5c0d258333e`）。原离屏 GPU/ROI、交互、实例隔离、5 Tick、区域卸载、resize、坏产物和恢复 8/8，4.28 秒，日志 `d9728e914fb60462ddbc13081aa8740ad0084b0ae9c825ffb242bb9903f0c60d`。继续冷拷贝原闭包、模块和原窗口探针，PATH 中无编译器、SDK 和 runtime 覆盖；初回省略 Windows PowerShell，原 posted 帮助器未送达，退出 1。补系统帮助器后最终重放 12.387 秒、518 帧、12 次 posted 点击、计数 2/3，4→3→4 活区域、挂载代次 4→6、空闲零 Tick、5 次显式步、resize 后路由、新 Run 拒一条旧事件，全过。日志 `24107dfec5066114cc9be324b2ac727c4231240ce7da229ca091acd232a9b71a`，报告 `6402656d7b00adff0d4e904373a88aec95b933ba615d413d03d6417c9deb5255`。原具名 SendInput/焦点/DPI 手工格、原 generator 当次重放、公开引擎锁与发包入口仍待对账。

2026-12-02 stage: goal | plan_id: PLAN-1102 | plan_revision: r3 | round: 21（续跑） | from: work | to: work | status: executing | outcome: pass（原 Showcase 窗口与 GPU 检查点） | worktree: `D:/autostack/.wt/lang-1102` | commit: `1e7d2b8ae9` / `1b19b47fcd` | next: work（原 G05 动态查询与发布入口）。

2026-12-02 stage: work | plan_id: PLAN-1102 | plan_revision: r3 | outcome: progress（G05 原 SDK 组装与区间循环） | code_commit: auto-lang `95e37d3ffc` / AutoUI `1b19b47fcd` | task_ids: T-02 继续，T-03..05 未开始。

- G05/3d 原 segment、segment-changed、sweep 用原 V3/V4 `SourceSnapshot` 组装旧查询算法、场景绑定和作者程序。Auto 包原先将 `for i in 0..count` 走错语法分支。修复后同一函数中的 List 迭代和名称区间实测通过（1/1，0.04 秒）；19 裁剪对比只动 `auto-packages` `19200a0e…→2ccab1be…`，日志 `ff0e77aef541e139dfe0f180248d33eac3430b6b10ece7eada2ea945c2c386be`。重新读原三份组装字节，前门越过空间派生循环，下一处诊断在 `ag_set_local` 内的无值提前返回；仅探针中加等价 Unit 调用可到后续，真实候选还要保留有类型的空列表/全局变更、查询快照及窗口。原/形状探针日志 `76c233e7c71fd0112fb6d10af4fb65de91488a1376afef5e25cf9d01e233a276`。这三条尚无真实查询机码和 GPU。
- Showcase 原作者闭包用当前本机 `node2d-lower --profile node-ui-mixed-regions --entry <原 main.at> --out <仓外>` 重放，原 `tools/verify.py::products_identity` 通过。UI/行为/作者闭包逐字节同结果，identity 仅目录产品名合规差异。此生成器 SHA256 `16f68330ef3dcec94902905b9cf177c5dc9885690dbfcf6ddad9e4376b6cba27`，原 AV 锁的生成器 SHA 不同。该结果是现用生成器重放，原公开工具链的锁仍待对账。
- 对 round 20 的旧包路径诊断，两份实际 SDK `ace_core` 库分别运行原测试的同一输入。G04 旧 overlay（含 `b6a62a69d5`）与新 overlay（`1e7d2b8ae9`）均返回同一 `source.module-missing unknown module lib.x.f`，证实前置，SHA256 `58534507a979db278530d6219bc23d3d082cc5c6516f46dfe5b26e91456a3da9`。

2026-12-02 stage: goal | plan_id: PLAN-1102 | plan_revision: r3 | round: 22（续跑） | from: work | to: work | status: executing | outcome: pass（G05 原组装区间循环检查点） | worktree: `D:/autostack/.wt/lang-1102` | commit: `95e37d3ffc` / `1b19b47fcd` | next: work（G05 原 Unit 早退与动态有型列表）。

2026-12-02 stage: work | plan_id: PLAN-1102 | plan_revision: r3 | outcome: progress（G05 原 Unit 早退、054 原窗口入口） | code_commit: auto-lang `d96ddecfe4` / AutoUI `1b19b47fcd` | task_ids: T-02 继续，T-03..05 未开始。

- Auto 包受检的无值提前返回按 Unit 执行，并拒绝要求 Int 的同形返回；固定区间与 Unit 两个定向用例 2/2，0.04 秒，日志 `3342715881e6890dd14458b5f54eb9adadf20d4c70f26610481dcdf690bd6aab`。G05/3d 原始段查两变体从语法拒绝进入已绑定 76 函数/42 全局的类型阶段，剩余空模块表未定型。为探清接缝，仅探针副本显式化类型，下一处是不受支持的全局 List 写入；sweep 还在其原函数体遇到回退语法诊断。日志 `c97bc46fc41f3f611e077c06c28404d4304811469777794ccdf04785daa043dd`。
- 原 054 `ui-dash-regions` 冻结 fixture 生成为 AC 后，执行真实窗口 CLI `--ac-load … --probe`，报告明确 `behavior_backend=ac`。329 帧、6 个 posted 点击和 5 个 posted 键，原判据计数 `202`，退出 0。报告 SHA256 `eb4639970ba60f2c817c02ce8f5bcee2f19b757e414dd9f2ebd58533b0c3b1ff`。原 Showcase AG021 与本 054 fixture 的窗口结果分别对账。

2026-12-02 stage: goal | plan_id: PLAN-1102 | plan_revision: r3 | round: 23（续跑） | from: work | to: work | status: executing | outcome: pass（G05 原段查语法和 054 窗口复验检查点） | worktree: `D:/autostack/.wt/lang-1102` | commit: `d96ddecfe4` / `1b19b47fcd` | next: work（G05 有类型的共享状态表）。

2026-12-02 stage: work | plan_id: PLAN-1102 | plan_revision: r3 | outcome: progress（G05 有类型模块表及原段查 COFF 探针） | code_commit: auto-lang `9d63be64d2` / AutoUI `1b19b47fcd` | task_ids: T-02 继续，T-03..05 未开始。

- 生成程序能力保留有类型的模块 List 的 `push` 和索引写入，局部遮蔽继续由绑定作用域判明。12 个原/生成前门用例加 2 个新形状合计 14/14（已独立重放的旧导入诊断另具名排除）。首次测试编译遇 rustc metadata ICE，去掉编译缓存包装重放通过，0.17 秒，日志 `aee5eb8df3e0d6e5d6719a08f1a52c0b0801ceab6070ab5bcc14da3028a45d52`。19 裁剪核对仍仅 `auto-packages` 改变，最终身份 `26cacb26ad892dc727727385b6453e0aacae9148cc882cfa1ce6c36c465d2066`。
- 压测一个有声明类型且由原机码 `push` 填值的模块表。写入标量及列表后下一次越界拒绝 `-1013`，两字段回滚至 `[0,0]`，同实例合法重试得 `[77,91]`，真实 DLL 探针退出 0（`e1c1887de82203237949aaef448fbbbda2a1c7acc18dd40cd471a6ebefed257f`）。对原 Showcase 生成源的另一个失败控制同样复验两字段回滚（`e58d5b0f90dc10ec5b086635af9fa445df1c31abb44e91ca8f3bf038bc86e35e`）。
- 对原 G05/3d `segment` / `segment-changed` 作有限编译探针：仅在探针里补表元素类型、以显式 List 构造表示空值、用 `.as(float)` 表达原数值提升。两变体各 76 个原函数 / 42 全局均经类型、Checked、MIR、根准入与 COFF 发射，各 76 个机器单元、125755 字节，退出 0（`da41a58c72dfe57b41085a39b3eb2d0173e923462f6053604f142b8889b64ff4`）。生产前门仍缺旧字节到有类型世界的通用接缝，探针未链接、派发或提交 GPU。sweep、G05/2d 和后续 G06–G12 待接；本次语言改动未刷新 Showcase SDK 的已验冻结输入。

2026-12-02 stage: goal | plan_id: PLAN-1102 | plan_revision: r3 | round: 24（本次续跑第 12 轮，达到轮次上限） | from: work | to: work | status: executing | outcome: pass（G05 模块表和两段查机器编译检查点） | worktree: `D:/autostack/.wt/lang-1102` | commit: `9d63be64d2` / `1b19b47fcd` | next: work（G05 原有型表接线，原查询与窗口，余动态入口）。

2026-12-02 stage: work | plan_id: PLAN-1102 | plan_revision: r3 | outcome: progress（G05/3d 原段查生成字节直达可加载 COFF） | code_commit: auto-lang `76e6c44011` / AutoUI `1b19b47fcd` | task_ids: T-02 继续，T-03..05 未开始。

- 用版本化生成程序前门为受管表提供元素型；原 CST 的空表及其 reset 按声明生成有类型的空 List，保有原 span 和原包摘要。原数值提升在该生成能力内走既有 int→float 规则。入站、出站标量帧逐形验签，兼容原 Showcase 帧，补四参数、混合参数及 Float copy-out。回执绑定表型别。
- 未改组装字节的原 G05/3d `segment` / `segment-changed` 直接编译、链接并装载。真实 DLL 根读出原 reach 4/2、状态 0，拒绝错误表元素类型和把 Tick 的 Float 参数换为 Int。日志 `40b0d9d9a6c518cb9702c58362c6927b4206ccb3cff4bc2cdff3bc605ce8d8fc`。原生两电池 12/12＋13/13，生成表定向 3/3（日志 `3c047555ee69bda6a5cdd3635f0ff70241301f0aa41d5a765433e1c09de895ba`、`969328d4c53118901d65bc65589857f9326c7e8584d0b0bb439c87281bc3d895`）。

2026-12-02 stage: goal | plan_id: PLAN-1102 | plan_revision: r3 | round: 25（续跑） | from: work | to: work | status: executing | outcome: pass（G05 原段查的实际构建、装载检查点） | worktree: `D:/autostack/.wt/lang-1102` | commit: `76e6c44011` / `1b19b47fcd` | next: work（原播放器、查询轨迹和窗口）。

2026-12-02 stage: work | plan_id: PLAN-1102 | plan_revision: r3 | outcome: progress（G05 原段查播放器、离屏 GPU、冷窗口） | code_commit: auto-lang `76e6c44011` / AutoUI `bc671ea756` | task_ids: T-02 继续，T-03..05 未开始。

- `autographics-authoring --open <scene.agscene> --ac-play-build <dir> --collections-lib <lib>` 和 `--ac-play-load <dir>` 复用原 `Play` 队列与 Host 接受/发布、层级、实空间 descriptor/GLB。原生成 SDK 查询算法实在 Windows 机码运行。回执绑原组装字节、原行为字节与接受后的 scene digest。两变体编译成功，DLL SHA256 `96198f819963769b14840a9b3e9ca8316e5944a20044d53a2b0433e8396c37ed` / `c3ab069b13014d451fcbc04eac14bdfd0e440f9be9cb6e7f86f47b851584ad27`。changed 入参的 scripts/ 依原 Q04 布局在仓外证据目录按原 SHA 物化，原仓内容不改。overlay 675 base＋1894 overlay。
- 用 g05/3d 原 `gallery_runtime.rs` 的段查 GPU、重启、匯出/重开三个实际子段作比对，只把开局改为上述预编译模块。原判据共 11/11，含一次 Step 从 1 到 1.05、20 次 Stop/fresh、同位姿 reach 4 开门与 reach 2 保闭、2D/3D 像素类与标记位置，15.31 秒，日志 `981d3567b76d80a25aa4163a125732631ad44b56dbbd077f36be018d13d1a7c9`。原 CPU 直接查询帧、原 sweep 判据仍待复验。
- 冷目录清除 SDK/runtime/compiler 路径后，两变体各通过 90 帧真实 winit `WindowTarget`，同一原 Host 路径接受一个输入步，group x=1.050，门分别 true/false。使用 Play 输入 API，归窗口/GPU 腿。交换两相邻合法模块在建立图形窗前具名拒绝。日志 `2fc46688d4d5542d5586f32c313d32d59f652cb7ad4b005566a84b32692cb815`。旧 `--segment-check` 需要真实焦点，AC 和 SDK 同机同为 phase 0 timeout（`23397c088705f7d4d183f117d25b8eee79e4c82f29f2329ccb4b08a2c7ab6874`），OS 控制格不充 PASS。

2026-12-02 stage: goal | plan_id: PLAN-1102 | plan_revision: r3 | round: 26（续跑） | from: work | to: work | status: executing | outcome: pass（G05 两个原段查 GPU 与冷窗口检查点） | worktree: `D:/autostack/.wt/lang-1102` | commit: `76e6c44011` / `bc671ea756` | next: work（G05 sweep 原方言和实际停止距离，原 CPU 查询帧）。

2026-12-02 stage: work | plan_id: PLAN-1102 | plan_revision: r3 | outcome: progress（G05 三维 Sweep 原输入、GPU、冷窗口） | code_commit: auto-lang `99c5212453` / AutoUI `da4ff3bafb` | task_ids: T-02 继续，T-03..05 未开始。

- V4 原生成源码含作用域内旧拼写 `var move`，以及夹在两个声明之间的模块字面量覆盖。受检生成入口保留原字节和跨度，在词法标记内限定局部作用域，且只在其余初始化不依赖该覆盖时恢复模块声明。普通入口拒绝旧保留字拼写，受检入口拒绝读过原值的初始化。五项生成世界定向测试全部通过，运行 0.05 秒（`b95e8685ecf3fb5ce1a1c2e70a060eeaa2fde97f5aaf79880acc93c69f22cc55`）。三份原组装输入均链接和加载为机器模块，分别读回 `reach=4`、`reach=2`、`speed=10`，错误表和错误调用帧均拒绝（`e4b55f66acc09f16f68143d8a9c2e4b457c67dc27f7b1e81a2b83f216d89c375`）。
- `autographics-authoring --ac-play-build` 对原三个 3D 扁平产物预编译。Sweep 作者 SHA256 `036a8e3eef72377ed7a5d3f1807c83222b7ed39398b7745fa01816f4ba2547b1`，回执 `ad9207983e37c20533dae8aa9c7cbc753bcec9fee9fa11ec00cc9f2b16b97ab2`，DLL `a2b618af7c7af0ad5560ef2e7de84171c62309fb62f3bbe21b4283f19686e78a`。沿原 §9 独立 `stage_q04_reopen`、`stage_lifecycle`、完整 `stage_gpu` 12/12，15.32 秒，三步后演员 x `-1.34539`，独立 Minkowski 预期 `-1.3454`，目标原位，段查差异及旧断言仍通过（`fb5f5eaf52925fcbe41aeb73bd0397e1a8e9d3b1a9e04ca149739a2ce0573f9c`）。
- 另移仓外，System32-only PATH 下真实 winit `WindowTarget` 90 帧、原 Play 动作 3 tick，停止坐标同为 `-1.34539`（`599b069c0bc2a3ed2638beef98a7cd7d51c771596acbd3a4763bbf20c505b3d1`）。载入实际段查回执和 DLL 被拒 `module.mismatch`，子退出 1（`7a6e2cbd145f0f5e298a76ab4760aa505a607837d6f746793efd0d0266af154d`）。原 CPU 专项及 OS 输入仍开放。

2026-12-02 stage: goal | plan_id: PLAN-1102 | plan_revision: r3 | round: 27（续跑） | from: work | to: work | status: executing | outcome: pass（G05 原三维 Sweep GPU 和仓外冷窗口检查点） | worktree: `D:/autostack/.wt/lang-1102` | commit: `99c5212453` / `da4ff3bafb` | next: work（3D CPU 查询与 G05/2d、其余动态入口）。

2026-12-02 stage: work | plan_id: PLAN-1102 | plan_revision: r3 | outcome: progress（G05 原 3D CPU 专项、2D GPU 与动态闭包普查） | code_commit: auto-lang `fdb8adc7d7` / AutoUI `6928ba76c0` | task_ids: T-02 继续，T-03..05 未开始。

- 执行原 G05/3d `stage_identity/routing/segment/changed/sweep/negatives`，仅将 CPU Session 替换为有型机器根；在原组装字节之后加只读采样和两项测试专用读出适配，损坏包恢复仍走正式 AC Play。26/26，9.97 秒；120 tick 每次 23 credit，机器 Tick 冷 76us、稳态平均 55us、最大 68us（原门限 8000us），VM step/slice 仅适用 SDK。过期/错类令牌均 13，超额第 33 次 10 且粘住，坏哈希后恢复同一机器链。日志 `258fa8f44ba008d087efda11cab090ddc5ea1bd747a097a5de98258c053a79fa`。
- G05/2d 使用原 `objects2d/1` 三个变体的精确项目闭包和 `--ac-play-build`。原身份/模式、重新载入、GPU 与生命周期 15/15，24.91 秒；20 次 Stop/fresh，marker 原位置 `(310,130)` 与改源 `(294,130)`，Sweep 停在 `-25.02`（`f2b1801bd2f0344c83f5595244e04b946870f33e11fa9a4c1fe7343129d6ac4f`）。首次全部 CPU+GPU 回放时，三个作者世界均已编出，随后含丢弃旧 `ag_char_bind/solid` 标量返回的负控在 Checked 拒绝。G06/G08 的原角色启动亦触发同一拒绝。生成方言现保留此类调用及其副作用，经 6/6 定向测试，其中两次源码调用都产生显式临时值。2D 完整回放和冷窗仍需用新 SDK 核验。
- 原 `SourceSnapshot` 对 G05–G12 中目录内已有 `scene.agscene + world.at` 的 42 个精确输入重放组装，核场景绑定的作者 SHA。普查不是 r3 完整 Gallery 分母；以显式原型表探入类型阶段，19 个通过，13 个在 `_ag_char3_eff` 局部表、4 个在 `codes` 局部表，另 6 个类型差异。日志 `c79c0cefc93fc6afbc0d9ff92859817d03483f5cbc8a58aee8bdc9f1bb7a978b`／`4f69274a4d64fd89484ddc17b1adab023a25a010e240ebabae46910b9b33e8ed`。未将普查结果记作运行交付。
- 新 SDK 对三项 G05/2d、三项 G06 和两项 G08/2d 原产物的实际 CLI 预编译共 8/8。原 `node2d_basics` 用公共 Host 输入重放，G06 layout-a/fast 和 layout-b 的原轨迹、阶段顺序、布局差异及篡改拒绝 11/11，G08/2d 主场景和 alt 的同 Tick 发布、投影、letterbox、GPU 预览和暂停 8/8，共 5.60 秒（原判据回执 `11f8e9fec38888f62a96cba96911e5591671ef69e2cfe6978f25c6cadb73810e`）。G06 专项预算/生命周期尚未重放。G05/2d 完整 CPU 对账仍卡在旧 `stale.at` 负控丢弃 `service(...)*1.0` 的表达式，已核清是另一种语法形状，继续验证标量副作用和原反例。

2026-12-02 stage: goal | plan_id: PLAN-1102 | plan_revision: r3 | round: 28（续跑） | from: work | to: work | status: executing | outcome: pass（原三维 CPU 与二维产品接线检查点） | worktree: `D:/autostack/.wt/lang-1102` | commit: `fdb8adc7d7` / `6928ba76c0` | next: work（原 2D 负控和冷窗、G06 专项、G07 局部表）。

2026-12-02 stage: work | plan_id: PLAN-1102 | plan_revision: r3 | outcome: progress（原二维查询全套、角色预算与三维接缝） | code_commit: auto-lang `bd1924b6c9` + `f999b4035a` / AutoUI `6928ba76c0` | task_ids: T-02 继续，T-03..05 未开始。

- 原 G05/2d 的 `service(...)*1.0` 负控在生成方言按原求值顺序保留服务副作用；普通入口与非标量结果仍用现有规则。新 SDK 三原变体重编，原 CPU/GPU/反例 39/39，46.98 秒，120 tick 每次 13 credit，冷 237us、稳态平均 217us、最大 240us（原上限 8000us）；过期/错类 13、超额 10 sticky，坏源恢复、20 次 Stop/fresh 等通过（`cd6e778400d0568eb6fa88fbab63e79f66b0cc964012baa67c2a7e2953aee385`）。仓外 System32-only `WindowTarget` 90 帧、8 个原 Play 动作 Tick，Sweep 停于 -25.02，错合法变体 `module.mismatch` 子退出 1（`a299a5255b928b88059ae236fce14d7d3aa732347a52bb32d32c227781cbcc92`／`7a6e2cbd145f0f5e298a76ab4760aa505a607837d6f746793efd0d0266af154d`）。仍保归档所列 OS 输入具名格。
- G06/两布局与 G08/2d 原判据完整扩至 22/22，24.83 秒；新补正例原 30 credit、33rd→10 及 21 次新 Run。CPU 探针专属读出包住原服务调用，窗口/图形回放仍使用正式 AC 模块（回执 `dd0a38a8e4db8b0dbee902a2f394a0f3883c9b34434c801b4f97b0ffc6982420`）。柜外发布窗口及原具名手工格仍开放。
- 生成表支持按原函数名指定顶层局部列表，仅作用于目标 `var []`。7/7 语言定向检查含同名遮蔽、错 owner 和错表拒绝（`6100723960a6de5a77c459fc29645589b3d7e92ed509ceefd9c753d7b81b01e5`）。以原字节通过 G07/G08 三维 `_ag_char3_eff` 后，下一处是输入位掩码差值 `mx/mz` 原为整数、后按对角归一化重新赋浮点。原 AST 对照 `2e1bd57f146ee0aea3fcb28938ae4854598c110bd508144f7b256a5e1012b036`，待有型接线与原窗口行为。

2026-12-02 stage: goal | plan_id: PLAN-1102 | plan_revision: r3 | round: 29（续跑） | from: work | to: work | status: executing | outcome: pass（原二维查询和角色预算检查点） | worktree: `D:/autostack/.wt/lang-1102` | commit: `f999b4035a` / `6928ba76c0` | next: work（三维角色输入归一化、G07/G08 三维和后续原动态入口）。

2026-12-02 stage: work | plan_id: PLAN-1102 | plan_revision: r3 | outcome: progress（G07 两布局和 G08 三维原行为） | code_commit: auto-lang `e6862f43a0` / AutoUI `db45fc7bd3` | task_ids: T-02 继续，T-03..05 未开始。

- 原 G07/G08 三维生成函数的方向差值/浮点比例按已准入源 AST 绑定外层可变 Float，受检包保留原输入字节、局部范围和算术。回执绑定实际 owner/local 名与表元素类型。8/8 定向，含三维对角形式、错 owner、重复选择（`4d43b73cc1e9f9bf1e0d815c005ebd1321ee6c035cf8ef1ebf335fdf4c1a9677`）。四个 G07 主/快变体、两个 G08 主/alt 和原世界轴负控用 CLI 成功构建。G08 运行初次因实际相机基底发送 `_ag_cam3_basis` 未入帧表而失败，补齐 basis/orbit 原宿主调用后复跑。
- 原 `node3d_motion` 26/26，12.36 秒，G07 layout-a 10、layout-b 3、G08/3d 13。包含原碰撞、地面支撑、快慢差、归一化、跳跃、相机同 Tick VP、真实离屏 GPU 与 90 度轨迹。原负控相同四处源替换在独立场景副本重绑 SHA 和预编译，机器模块按预期固定在世界轴。回执 `e24d96868ad48fe3e5f9f106a4fcfddfacd1f048e4db76ed3652d76890c1d77d`。仓外冷实窗及原具名 OS 输入仍待。
- 磁盘低水位仅清已完成探针的七个可重建链接 PDB，713240576 字节，原路径/哈希清单 `ea8ff1c31b0cb438bc6dbdacd2d5f9da6443bd05c38f8f0d6e90ad8f93825665`；探针源码、日志、回执、exe、原闭包和 DLL 保留。另经 `wt-guard` 检查后以 `cargo clean -p ace-core` 清本计划专属编译缓存 270.5MiB。

2026-12-02 stage: goal | plan_id: PLAN-1102 | plan_revision: r3 | round: 30（续跑） | from: work | to: work | status: executing | outcome: pass（G07/G08 三维原行为检查点） | worktree: `D:/autostack/.wt/lang-1102` | commit: `e6862f43a0` / `db45fc7bd3` | next: work（G09 精灵、触发与余闭包，补公共冷窗）。

2026-12-02 stage: work | plan_id: PLAN-1102 | plan_revision: r3 | outcome: progress（原精灵窗口数据、触发与有副作用标量帧） | code_commit: auto-lang `ddac85f553` + `c6ebb24d51` / AutoUI `5b4c3e85ff` | task_ids: T-02 继续，T-03..05 未开始。

- 现有 sprite slot refresh 会写表并返回 Int，加入明确事务帧，先验证 copy-out 形状，保持普通只读帧拒绝传递写入，在原生标量与列表事务成功后才写主机输出。机器测试以两次写之后索引故障回读 `[0,0]`，重试验证负 Float flag 为假返回 91、正 flag 返回 168；以原 SDK `>0` 语义接 G11/2d 使能量。相同列表根的借用 place 写回保留原所有权，原生宿主/加载回归 12/12＋14/14（`6b97ca296f08549bc48663370f23d34be62edbb37eea2056dc387ecc79123eb9`）。
- G09 原四产物与七具名控制用原 `verify_node2d_sprites` recipe 备齐；当前生成器 `16f68330ef3dcec94902905b9cf177c5dc9885690dbfcf6ddad9e4376b6cba27`，见 `a39270259de1596ce460c4ca71f53733e5e1c784171788d5d30bcf3d433f48cc`。在同批 11 个 sprite＋13 个 G11 触发产品全部从原字节预编译。G11 的独立行为还未跑。
- G09 原 18 正式 ROI/行为全通过，另 42 命名故障、20 次 Stop/fresh、世界与 PNG 一字节损坏恢复通过，共 21 条，通过的三测试外仍有原 `pair-isolated` 启动红，54.83 秒（`aa29bc3adb2c738cc0fe9cfc8f56bc596c3a97f7a70266cacf4968fb5e82a222`）。Root snapshot 定位到 `_ag_trg_e_pair`（原布局/MIR `384f314231b1b1228d8357b96a65d9e1fe74ba1639bdc24208c65b8cb3379f37`）。该闭包在更换诊断运行时后可于 `_ag_spr_map` 或启动阶段报告相同失效节点，局部追踪证实句柄地址已释放并被临时快照反复使用（`08e48fa7fe78470c2517a24c9330d24e7c379aeb26c5cc2da5c2d82593500377`）。具名正负控与冷包待最终冻结，诊断代码已移除。

2026-12-02 stage: goal | plan_id: PLAN-1102 | plan_revision: r3 | round: 31（续跑） | from: work | to: work | status: executing | outcome: pass（原精灵 18 正项及触发机器编译检查点；pair 开放） | worktree: `D:/autostack/.wt/lang-1102` | commit: `c6ebb24d51` / `5b4c3e85ff` | next: work（精灵 pair 根所有权、原 G10/G11/G12 与冷启动合同）。

2026-12-02 stage: work | plan_id: PLAN-1102 | plan_revision: r3 | outcome: progress（G09 对偶关闭、G10 贴图及动画原入口） | code_commit: auto-lang `70d7fac90f` / AutoUI `2caaa39e9f` | task_ids: T-02 继续，T-03..05 未开始。

- 原 pair 列表节点先在本机写回操作中释放、之后被临时分配复用（`25e2ce2203fe3e10a5708b6cb4aa675c492cda036b56123b4bebf17454d82a2a`）。原因是集合 copy-out 把未初始化原生栈 scratch 当作旧拥有值；现统一先置空，文本 copy-out 拷贝后释放临时节点。原生宿主 12/12、列表根 11/11、加载 14/14（`ba69cce46266949fa142c68f9adfea7924c8722c1df548f8a6f04b38b0c8c429`）。pair 独立三次原样通过，原 4 个 G09 测试整体 22/22（49.94 秒，`01c42b9b58986c2d969980b274935415896a4e995dc12a774cd779b9649df272`）；含两实例不同 frame/generation、42 负控、20 次 fresh、世界和图片接回原字节。原离屏轨迹关闭，实窗/发包以后续冻结为准。
- G10 接 `behavior/1` 原非空间模块和 `node_animation3d/1` 原真实资源构造、夹带写的 slot refresh 与 Int/Float 回读。原四产物＋六 specialist 编译，原生成三步和六源身份负控 `3f540cea211ac627a42b13b169aa22163ee7294532379be6b7f698af3a1b7455`。原合并电池 10/10，42.88 秒，含四段动画独立 f64、七朝向、240 tick、资源上限与复原。AC 没有 SDK 解释器 step/slice；以显式 SDK 对照复跑原资源阈值及共享贴图，两测试通过，6.12 秒。`flag/platform/coin` 三个原 shared-store 可见像素格在 AC、SDK 都产生相同离屏光栅 HOLD，未计通过（AC `65dbae355108d6ad563c0cc7070497626e56916310f8680c1006c2bd1d25f778`；SDK `5eb1c38739ca80b1b05d2ae30bccbd01029bc4db3d3c883df7cc94d5ab37876a`）。
- AC 专用项目加载验原作者/资产身份和语法准入，冷加载不构造 SDK 行为解释会话，真正 Run 再验机器签名、模块及布局；普通编辑器 SDK 行为沿旧入口。CLI 构建走同一 AC 读路径，原 14 个 G11 正负控已在该路径重编，尚待独立实际并发/代际/像素轨迹。按精确绝对路径回收六个已用完的可重建链接 PDB，543563776 字节，保 exe/证据（清单 `91b526166163affd40e4279660100164e521534d247aa9e51ee933d664ed5948`）。

2026-12-02 stage: goal | plan_id: PLAN-1102 | plan_revision: r3 | round: 32（续跑） | from: work | to: work | status: executing | outcome: pass（G09 全部原判据及 G10 原电池检查点） | worktree: `D:/autostack/.wt/lang-1102` | commit: `70d7fac90f` / `2caaa39e9f` | next: work（G11 原行为、G12 服务、正式 Gallery 发包和待验轨迹）。

- G11 用 AC 专用冷装载路径在每个原正负控前按原始闭包编译 13 个原产品和 stale 控制。沿用原 2D/3D 独立检查代码，执行边界换为 AC Host 或原生 World，原断言、期望数字和像素观测不改。2D 59/59 判据通过（`ac-g11-2d-original-r33-receipt.json`，SHA256 `ab1452590cc9e4da7d758118e197b31de08fb642b398cb4c9538d97fd153636c`）；3D 首轮夹具根传成仓根，改为原检查所需的 `age-examples/examples` 后重放 6/6 测试、28/28 判据，22.39 秒（`ac-g11-3d-original-r33-replay-receipt.json`，SHA256 `e3b1d6bb50550ea2c06d9ef2709e787b849bd90489412556ed8aa901aa3d7e02`）。原 3D 主线 tick 121/178/235 捡齐三个独立 handle，世界坐标 [15.10009, 0.5, -3.0]；旧代拒绝 code 33；同 tick 三事件各计一次；窗口外 GPU 800×400 有效帧，镜头旋转改变像素，反方向输入可进原 VoidZone。留正式外层冷包、控制矩阵的 OS 轨迹及冻结收据待验。

2026-12-02 stage: goal | plan_id: PLAN-1102 | plan_revision: r3 | round: 33（续跑） | from: work | to: work | status: executing | outcome: pass（G11 原独立 CPU/GPU 电池检查点） | worktree: `D:/autostack/.wt/lang-1102` | commit: `70d7fac90f` / `2caaa39e9f` | next: work（G12 原服务条目及正式发包）。

- G12 四个冻结生成闭包均为 `autographics.hud2d/1`，带 Audio 与 HUD 两组帧。绑定器为具名整数表补内部 `List<List<int>>`，空行重置、单次所有权转移和字符串下标继续走检查；原源无修改。内部整数行不进入根字段读回 ABI，AC 已按整棵集合事务快照。定向机器测试真实加载 win64 DLL，原生拒绝修改半途的越界并恢复旧行，合法重放得到 ASCII 66/7，释放运行一后运行二保持 41。原四个产品已经实际 `--ac-play-build` 编译，音讯 main/alt、HUD main/alt 的回执哈希分别为 `88059b40d61b01d40b6abab8d77a95e14a75ffa2964715032be2a74f90afca72`、`ac8956676e7660702e493fbb13a128ce6314fc8f8ebf3548a78de27f2b450285`、`e299fe8d772af4a4e67778bb06b6552cf6936583d3b6009f7c93bb00c4590bac`、`1f43d5e9d02d147a8793926cfb892f66e6e95656a065743123c98d993e3df980`。
- 仓外 Windows 运行器先完成四次各 90 帧编辑器加载。其 `play_runtime=null`，只计图形装载，不能计 AC Run。下一轮明确验证启动 Run 且错模块在入口失败。语言原生定向一项 1/1，执行 0.23 秒；最初直接 rustc 缺 Windows SDK 导入库路径，补官方本地 Cargo 缓存路径后通过。两次仅按受检专属 scratch target 的 ace-core 清理可重建缓存 775.8/388.2 MiB，保留所有产品与运行证据。

2026-12-02 stage: goal | plan_id: PLAN-1102 | plan_revision: r3 | round: 34（续跑） | from: work | to: work | status: executing | outcome: pass（G12 原四闭包原生编译与整数行事务检查点） | worktree: `D:/autostack/.wt/lang-1102` | commit: `2baee6e76c` / `2caaa39e9f`（AutoUI 帧接线在途） | next: work（G12 真实 Run 与原独立 PCM／GPU 电池）。

- G12 原四个场景仓外原生 Win64 `--ac-play-load <dir> --ac-play-start --frames 90` 真进入 Run。启动安排在初次渲染后，避开首次 resize/DPI 原自动暂停，原焦点/设备/积压策略保持。四个真实报告均接受启动加 3–4 tick，打开原生 44.1/48 kHz 双声道输出、170–174 回调、0 deadline miss；无用户输入的冷窗音频仍是静默，不能计非零 PCM。调试 runtime 四行随后均按原 `tick backlog >4` 暂停。HUD 主线用优化 runtime 重放，启动帧接受，但第一 `_ag_action` 返回 -23，CLI 非零退出（完整报告 SHA256 `ff70e7c46266c3a711d66aa1dcd8a0cef9b8de8e203fe71040ee9d6268f6c2dd`）；定向整数行回滚测试在两种 runtime 均通过。该实际 release 红与调试吞吐仍待定位，独立 PCM/GPU、电池及包路径待验。
- G12 HUD 主场景用 alt 的真模块在启动入口拒绝 `package source differs for world::generated`，退出 1，原日志 SHA256 `7a6e2cbd145f0f5e298a76ab4760aa505a607837d6f746793efd0d0266af154d`。初版汇总脚本的期待文案未含 `source differs`，保留实际输出并以此具名判据复验。额外负控真实 RF frame 拒绝通过借用行写入的伪纯 getter，定向执行 1/1、0.26 秒（`f397660c76f83b19b94e5c4317782e44403f1b9c24e25d27d2f87f91d9a6a1f2`）。`cargo build --offline --locked --bin autographics-authoring` 成功且 overlay 钉 `dc3f075d78`；回收受检 scratch 的可重编 ace-core 缓存 388.2 MiB。

2026-12-02 stage: goal | plan_id: PLAN-1102 | plan_revision: r3 | round: 35（续跑） | from: work | to: work | status: executing | outcome: pass（G12 实窗 Run 及错闭包检查点，吞吐和 release 拒绝继续跟踪） | worktree: `D:/autostack/.wt/lang-1102` | commit: `dc3f075d78` / `31ed023867` | next: work（定位 G12 release 事务、原 PCM/GPU 电池和正式发包）。

- 实际 release 失败定位到 `coin_vis` 原生根集合（列表快照第 91 行，根偏移 2344）。它一直持有同一已注册节点，随后由带未初始化拥有位的普通函数栈位误释放，下一次快照具名拒绝 -23。独立诊断材料只在统一 scope，日志 SHA256 `af8a144dd9d409297c5ee5887eb33c228ca7bdc1ff516dd8a3b6d63e5320c32d`。修正将所有本地集合 Cell 按其机器表示在函数入口置空，运行库保持正式构建。独立机器行回滚／隔离及伪纯 Getter 负控 1/1，0.24 秒（`94884b6c1ef21b52dc9a6c0a6bca79a334729db6a09f0bab1248b01dbd867d5c`）。
- 四个 G12 冻结产品，使用 `cargo build -p ace-collections-runtime --features in-process --profile runtime-release`，在外置 runner 上分别 120 个真实 Windows DX12 窗口帧、接受 tick 1 至 113，终态都是 Running。末 Tick 1302–1568 微秒，实体 Windows 音频装置 217–221 次回调、0 deadline miss。冷启无动作的静默音频只作装载证据。完整报告及 DLL、机器回执的独立 SHA256 汇总 `ac-g12-r36-cold-summary.json` 为 `ea2a448c276f134cfc3c57e10ce70fd75b1c137bdd4ef9ff16e4d50495532043`。错闭包重放实际退出 1，明确 `package source differs for world::generated`。
- 原 G12b 默认 smoke 独立检查由同一冻结原代码驱动 AC 装载及 Host，8/8，3.89 秒。原资产 90060 字节 PCM bank 和 26828 字节字体身份均保持。`g12b-original-r36-smoke-receipt.json` SHA256 `2733c0fe7050af8f69975660d468280d959599178aaee1658662a24b8245e2d0`。完整适配器 `compile-g12b-original-ac-oracles.ps1` / `g12b-cpu-native-adapter.rs` 已编成，原断言保持。下一轮用相同 exe 及 release runtime 和新 ARTIFACTS/RECEIPT 子目录执行 `G12B_SUITES=audio_pcm,audio_cpu,hud_cpu,engine_lifecycle,hud_gpu`。包模式使用两个原始离线提取根。受检专属 scratch target 可重建缓存再次清理 388.2 MiB，保留正式 runtime、全部 exe、收据与数据。

2026-12-02 stage: goal | plan_id: PLAN-1102 | plan_revision: r3 | round: 36（续跑） | from: work | to: work | status: executing | outcome: pass（G12 优化版四产品实窗与原 smoke 检查点） | worktree: `D:/autostack/.wt/lang-1102` | commit: `55cb4e9581` / `9b2dc2fdc4` | next: work（G12 非零 PCM/GPU 全电池、原 Gallery/Showcase 公开发包、冻结验收）。

- 用冻结原 G12b 独立检查和 `runtime-release` 重放全部五组，退出 0，30/30 判据，131.33 秒。保持每个场景输入、期望、阈值与负控，原 Host 通过签入 DLL，CPU 观察显式绑定受检机器帧。H12 的 V1 错 runner 文案沿原 SDK 比对，AC 错闭包由 r36 独立实际启动器同一输入证实。领到三种音频 cue 的原生样本逐个比对，alt 增益、32/33 收费边界、真实非静默装置、Pause/Step/Stop/Fresh Run、旧 Run 和设备故障均通过。HUD 胜利线走 310 个输入步，呈现 5 个机器动作（ordinal 1–5，gain 0.5），四个携带 Tick 均 Played，实测左右 HUD 锚定在 18 世界单位镜头移动下不漂出阈值，并在失败线观察新的 Failed 字形。独立收据 `g12b-original-r37-full-receipt.json` SHA256 `efe2d7f3785f5503fa3720b2598a45da429068d433c3d8c855861b540b68167c`。源闭包 A→B 与原外层用户入口另验。

2026-12-02 stage: goal | plan_id: PLAN-1102 | plan_revision: r3 | round: 37（续跑） | from: work | to: work | status: executing | outcome: pass（G12 原非静默 PCM、GPU、故障负控和生命周期） | worktree: `D:/autostack/.wt/lang-1102` | commit: `55cb4e9581` / `9b2dc2fdc4` | next: work（公开 Gallery/Showcase 入口、包 A→B 与其余冷窗）。

- 按 §3 建第三工作树 `D:/autostack/.wt/lang-1102/age-examples`，基面 `ea0fc594b2`，不给主检出添加改动。原 `tools/gallery.py launch/package` 和原 Showcase `tools/run.py`、`tools/package.py` 接 Windows AC 发布锁，逐原变体验签运行器、场景、行为原字节、DLL 与机器回执。Gallery bounded report 核实实际 Play 后端/帧数，Showcase 正式窗口以原区域键记录帧数和生命周期。首版报告误用测试夹具 `Dash/p1`，原正式源码正常运行但收尾 panic。改为普通窗口记录实际活动区域，原 `--probe` 保持独立原 oracle。
- A、B 两份仓外解包，从原公开入口，PATH 只见系统目录。G12 的四变体每份各 90 帧及 83 个可见 Native Tick，两个入口各保原 scene/8 及资产身份。Showcase 每份 120 帧，活动区域确切为 `Showcase#layer2d`、`Showcase#layer3d`、`Showcase/pair/a#dial`、`Showcase/pair/b#dial`，同一报告哈希。错误 runner 拒绝 2，损坏 Showcase DLL 拒绝 1，恢复原字节后再次通过。包 SHA256 G12 `fc4ece679b75ddf9140e782a74e43179db57cca7c96e891e6679c67155eb50a9`，Showcase `720ee8e38b52f6efd48e1cbd820677a4796cb451f16653c0cdafee287a3077ae`，验签和真窗收据 `0c01d6036752536019b26bf85e8350a35ff23214396ade824dcbdc5267113423`。
- 原 G12b 独立 `package_ab` 在两份提取根各 18/18，4.15、3.35 秒，报告字节相同 `f9bd4232a3b41a783ae12b32b0ecb4ef8814d51bb2c054b0c940547da0fa0c68`。包含四变体原 PCM、保存重开/新根与五类损坏精确恢复。Gallery 全目录校验 12 ID/22 入口 PASS。旧 Python `test_gallery.py` 88 项与原 Git archive 同样 72 pass、1 skip、12 error、3 fail，相同具名失败集合，当前/基线日志哈希 `2b5da012828e81d461253e5a5a4cdbcf3a3499df0f53b448a104808f69c00484` / `4b42615acdfeaf8b587f38742c000937a7b095a4edcf10e1ddde773bb1c5c429`。未将基线红计为通过。

2026-12-02 stage: goal | plan_id: PLAN-1102 | plan_revision: r3 | round: 38（续跑） | from: work | to: work | status: executing | outcome: pass（原公开 AC 启动及 G12/Showcase A→B） | worktree: `D:/autostack/.wt/lang-1102` | commit: `55cb4e9581` / `31bc7ea748` / `c945347413` | next: work（Gallery 47 变体正式全分母重建、包启动及冻结验收）。

- 从冻结目录和每个原 declared variant 定位原 scene/world、closure 与资产，全目录为 12 个逻辑 ID、22 入口、47 变体。第一轮 41/47，六个早期静态变体是实际入口 `v-color` 等，不能从目录统一猜 `main`。按原闭包入口重放六格均编译通过。发布锁为静态产品同时绑定原 entry、DLL、机器回执和 `.ac-assets.json`。曾仅随包发布前两件，仓外 G01 实际拒绝缺资产回执，补第三件并绑定模块哈希后，原公开 `g01/main --variant v-color` 实窗 60 帧成功，实际模块 SHA256 `a3193845aedfdb1229d1649a2f2add4a7cf34143152df9ba35f037b6827428ed`。
- 最终原始 47/47 原生编译全部通过。公开 ABI 的 `ac-release.json` SHA256 `d0cc8ed07df6856c021dccb64d7cb45106a6f27ce5a64d688bc4ce066dd8ffb1`，编译收据 `d2d0c1c3e3d59c655d0d6aed6f79c87deb2c4784a8f283afb218737d6607f0d5`，G01 真实冷窗 `1983aca2fcccec6915217ee9ba5be5f882d08bcff233ec51f4bc8084174bd9e7`。数据和代码验收后，为冻结测试腾盘，受检专属 AutoUI target 中仅定向清理可重建 ace-core/driver 缓存 1.4/5.6 GiB。外置冻结 runner、模块与所有报告保留。
- 对账已交付 AG015 的归档计划 §9 和正式 `previews/g10-textured-models/acceptance-node3d.json`，证明 shared-store 的 0/3 是原独立离屏 rasterization 具名 HOLD，所属 AutoUI/034，关闭条件为可出像素环境独立重放。AC/旧 SDK 本机均重现，原挂起像素不充 AC PASS。原 D-02 真实 OS 格同理依其上游责任保留。

2026-12-02 stage: goal | plan_id: PLAN-1102 | plan_revision: r3 | round: 39（续跑） | from: work | to: work | status: executing | outcome: pass（47 个正式变体编译，静态发布入口与资产回执已接） | worktree: `D:/autostack/.wt/lang-1102` | commit: `55cb4e9581` / `31bc7ea748` / `ae5a3682cb` | next: work（全目录公开冷包运行、正式原入口与冻结组验证）。

- 按最终公开发布锁从原 `tools/gallery.py package` 出 12 项 ZIP，各独立提取并原 `validate --all` 后，用提取件自身 `tools/gallery.py launch` 和锁定外置 runner 冷开。47/47，均真实 Windows x64 DX12 窗口 60 帧并回读两捕获身份。14 静态变体报告中的实际 DLL SHA 对中锁，33 动态变体报告后端 ac，末 Tick 22–54。破坏 G02 机器回执后，启动器具名拒绝 1。精确恢复后原入口加载到原 DLL 再呈现 60 帧。全 12 ZIP 与 47 逐项收据 SHA256 `b3190e547fe02354bad307785c056f6b79ce3c100239c52a5fc57a697dcb40c9`，终态日志 `13b8150ff8a757e9c3600ee26ef4f7eb9f8a59a9333d5b0f787e6e64f9fd187e`。T-02 正式入口接线完成。
- 合入预演仅发现 auto-lang `acmod_state.rs` 的 PLAN-1174 Option Cell 字段与本计划私有整型行布局一处相邻冲突，AutoUI/age-examples 无内容冲突。下一轮在专属工作树解决并复验两种 root，保留已冻结公开 runner 所用的 SDK overlay 身份。T-03 继续核同源公共 Case、适用固定门及上游具名边界。

2026-12-02 stage: goal | plan_id: PLAN-1102 | plan_revision: r3 | round: 40（续跑） | from: work | to: work | status: executing | outcome: pass（T-02，公开 12 包 / 47 原变体全分母） | worktree: `D:/autostack/.wt/lang-1102` | commit: `55cb4e9581` / `31bc7ea748` / `ae5a3682cb` | next: work（主线接缝及 T-03 同源 Case/冻结复验）。

- 主线取 `1761a1efcb` 并在专属 worktree 合入 `cbf6b9d953`。唯一内容冲突在 `CellSlot` 集合分支，保 PLAN-1174 的 `option_some_disc` 及 1102 私有行可选读回 metadata。以该集成快照构建 release collections runtime，Windows 跑 `acmod_list_cell_lane` 11/11、`acmod_loadable_module` 15/15，两组执行 0.68/1.42 秒，日志 `92b9efaa666b67c5ee32c206f4d2c537712ddaa85f6953821c0f15a6e1cfb0f6`。独立原 PLAN-1174 Optional Record/bare list 混合实例 1/1，0.22 秒（`47b73302971cd9edcf7d571511d0104d3a0d753afc9f78975f584e516514205f`）。原外置公开发行用可复核的 AutoUI overlay `55cb4e9581`，其源仍为整合树祖先。
- 拟 SD-01 增量分别登记六份 IF-AGE-GFX-AC 行、实际签入路径及上游原 HOLD，暂存 `spec-delta-sd01-draft.md`。T-03 的 1078 同源 Case 选择已有有效 `ac-direct` check，保原正文与期望，以类型调用、循环条件、数值、字形、集合下标、根所有权各自对应原产品所用范围。整组归 `ace-source ace-native ace-abi` 并复用既有 Windows debug-tools 准备入口，当前只准备。Windows twin PE 测试与 Linux 目标独立。Linux/WSL 适用腿按裁定排除。

2026-12-02 stage: goal | plan_id: PLAN-1102 | plan_revision: r3 | round: 41（续跑） | from: work | to: work | status: executing | outcome: pass（主线布局接缝与真 native 27 项检查点） | worktree: `D:/autostack/.wt/lang-1102` | commit: `cbf6b9d953` / `31bc7ea748` / `ae5a3682cb` | next: work（同源 Case、固定复验与冻结边界）。

2026-12-02 stage: goal | plan_id: PLAN-1102 | plan_revision: r3 | round: 42（续跑） | from: work | to: work | status: executing | outcome: progress（T-03，删格拒绝、HUD 重放、恢复冻结准备） | commit: `cbf6b9d953` / `31bc7ea748` / `ae5a3682cb` | next: work（同源 Case）与复审预核。

- 公开 Gallery 发包锁删去 G12/HUD 的 `alt` 行后，以原命令 `gallery.py package g12 --ac-release …` 得退出 1，`AC release has no matching product g12/hud/alt`，无 ZIP。日志 SHA256 `fb11b3af63a7169433bc462b673edbbb7c148d03ff97c19277957d34c4140125`。r40 因积压进入暂停的同锁 `g12/hud/alt` 冷重放达 Running，120 实窗帧、113 接受 Tick，SHA256 `f1f1865400deeebe7eb066aa0bbb8c8b072a1230694d06e41e1743ba319963d8`。
- `cargo t ace-source ace-native ace-abi --prepare-only --debug-tools --out …` 首次在工具准备因 D 盘低于 2 GiB 退出 2。核对 AutoUI 专属 worktree 已无对应编译进程及重解析点后，仅 `cargo clean --profile dev --target-dir …/auto-ui/target` 清理已结束的可重建缓存，日志 SHA256 `ea7d8338e6a05f788a0db53da79ec4242ccdc58b9b285397efc462588a8d3a57`。释放 12.3 GiB 逻辑大小，盘空闲从 1,156,890,624 到 12,957,519,872 字节。冻结发行运行器位于独立 scope，未动。以同一源码重新准备，验证未开始。`plan-artifacts/.retention/policy.json` 已登记该 scope 及关闭条件。

2026-12-02 stage: goal | plan_id: PLAN-1102 | plan_revision: r3 | round: 43（续跑） | from: work | to: work | status: executing | outcome: progress（T-04 预核发行身份，T-03 仍开） | commit: `cbf6b9d953` / `31bc7ea748` / `ae5a3682cb` | next: work（同源 Case）→ final review。

- 从 Git 原 Gallery 源 `ea0fc594b2c85620c75b570cda370c31e18b10f0` 对照案卷，核 12 个 ZIP、47 个逐项运行报告及包内模块字节，14 静态 DLL 身份、33 动态已接受 AC Tick，60 帧/行齐备。复审另解 G01 ZIP，以相邻 `v-order` 的有效资产清单替换 `v-color` 清单，并在发行锁同步该清单 SHA256。公开入口仍因机器模块绑定错拒绝，退出 1（0.217 秒），没有运行报告。原字节恢复后同一 `v-color` 真实 DX12 窗 60 帧、DLL 身份匹配，退出 0（4.145 秒）。独立复核收据 SHA256 `cb2f4f6c680582d9e10da01727bbf108b3361f5eabc2e7e99026818710940fc7`。本审从原 ZIP、报告和新反例重建结果，同会话、无单独角色；尚未签发 final pass。

2026-12-02 stage: goal | plan_id: PLAN-1102 | plan_revision: r3 | round: 44（续跑） | from: work | to: work | status: executing | outcome: progress（固定三组冻结准备完成，Case 程序环境排查）。

- `ace-source ace-native ace-abi` debug-tools 共 3 个归档 invocation 准备退出 0，388.267 秒，清单 SHA256 `188a2ed54bf31ea81dc18eb696e396be36657f37bd34a73f058d3df7476589b5`。准备使用 debug/test 与 runtime-dev。因磁盘关闭可重建的增量缓存及调试符号，不改正式发行运行器或测试断言。
- `auto-case run --suite crates/auto-lang/test/cases/language.suite.ad --case <原ID> --check ac-direct --target ac --out <scope>` 首轮 10 PASS、7 准备拒绝，17 个进程合计 123.870 秒。仅重放拒绝的 7 个，第一回合 49.972 秒仍拒绝。运行 `runtime-warm` 的 `run-debug` 证实显式还原 Cargo shim 的 `RUSTUP_TOOLCHAIN=stable-x86_64-pc-windows-msvc` 及原 profile 覆盖后三个 runtime `builds=0`。首轮、首次重放及身份检查 SHA256 分别 `70d35bb993dad5bcbcd3542a97b9f70b840a1314b5c4706e6ed887f30a9057ac`、`642e9f72f5b5d9b8e0542e2c8d15560cca458b7d9ddf658bdeaa1211b189c688`、`8b043269eeaf88986bef964ec542182afc3b8cf39843135cab815c8eac8d309c`。

2026-12-02 stage: goal | plan_id: PLAN-1102 | plan_revision: r3 | round: 45（续跑） | from: work | to: review | status: execution_done | outcome: pass（T-03 实际入口、同源 Case 和产品负控；最终全组待合入）。

- 同一 `language.suite.ad` 的 17 个 `ac-direct` 子结果均 PASS，原 Case、源及 Oracle 未改，无加载错误或覆盖缺项，未选行不计。对齐冻结环境后七项重放 7/7（进程合计 53.008 秒），其余复用首轮的 10 个有效 PASS。子范围为 `1078.{baseline-value,short-circuit}`、`1079.text-literal-escapes`、`1080.{fn-multiple,fn-nested,call-source-order}`、`1082.{bracket-read-write,nested-place,nested-index-place,bounds-endpoints,list-ops-family}`、`1086.{owned-transfer,collections-str}` 与原 range / if-else-if / mutable assignment / int-to-float 四条 legacy。恢复收据 SHA256 `2936442e2009164e71c06f25a09e8b25681e9abd443f79e1f8025341225d6847`。Case 命令墙钟含源发现与退出，未分离准备、搜索、执行和清理。

2026-12-02 stage: review | review_scope: final | reviewer_identity: Codex，本会话分阶段，暂停实现并从 Git、实际产物和原始结果重建判定 | plan_id: PLAN-1102 | plan_revision: r3 | outcome: pass | worktree_path: `D:/autostack/.wt/lang-1102/{auto-lang,auto-ui,age-examples}` | branch: `plan-1102-dev` | reviewed_commit: `cbf6b9d953590b9c8417e41f1e01b07591d43c67`／`31bc7ea74808a89a8a31eee3beacaf1229af1627`／`ae5a3682cb74d288fbd3809476eeb977adcf1059` | base_commit: auto-lang `1761a1efcb02cdca09a703e437eb714eddc4f7e2`，原内容 `ea0fc594b2c85620c75b570cda370c31e18b10f0` | dependency_revisions: AutoDown `456c86ac886f9781e56f6153ce9aa41cd59e5c8e`，产品 SDK 仍精确绑定 AutoLang `55cb4e9581` overlay | spec_inputs: `m2-age.md` SHA256 `a8df5d721ff41d4e62e258c8657f75a5c659a92e3c4a1806f077a612a403eaf9`，SD-01 SHA256 `44ed0c2a8096c677efe27bd8500ce88bde1529c903291ae9321380cabe9bb00f` | next: merge。主检出其它工作未纳入候选。三工作树已提交并且 `git diff --check` 无错误。

| 验收 | 判定与实际证据 |
|---|---|
| AC-01 / T-01 | PASS。1097 W2 及 099–102 的正式配对与原 作者源、资产/SDK/Oracle 身份见 §8。Gallery 从原 Git 版本对账 12 ZIP、22 入口及 47 变体，Showcase 使用原 054 生成闭包。 |
| AC-02 / T-02、T-03 | PASS。检查 §9 的原 GPU、事件和资源关闭轨迹。四扩展从 typed 原生机器入口运行并经独立冷包对照。Showcase 原 8 条实测、518 实窗帧、2:1 实例输入、5 显式 Tick 和错代恢复。G12 原 30 及冷包每根 18 项均 PASS，区分原生非零音频、GPU、错误恢复和仓外公有入口。17 条原语言检查均有真实终态。 |
| AC-03 / T-04 | PASS。除静态逐 SHA、动态已接受 Tick 的 47 条报告复核，以另一个可用变体的资产回执构造带正确外层哈希的独立反例，具名拒绝并恢复。r42 的 required 变体删格同样先拒绝。`acmod` root 与原 Host 的失败支路在 §9 保留坏服务、坏 ABI、坏资源与下一次有效调用。 |
| AC-04 / T-05 | 待合入。固定组 `ace-source ace-native ace-abi ace-syntax ace-av ace-lowering`，覆盖共享绑定器、状态/帧 ABI、实际 parser、原 AV 图形投影及 HIR lowering。使用原固定驱动，Windows 下具名排除 Linux 目标和 WSL。随后合入、沉淀 SD-01、签发六个能力结果、归档并按路径对账清理。 |

| 本次定向组 | 已执行 / 过滤 | 准备 | 发现 | 测试 | 清理 | 整命令 |
|---|---:|---:|---|---:|---|---:|
| ace-source 新用例 | 2/2 / 1232 | 复用同源归档，提取 0.120 秒 | 未拆分 | 0.103 秒 | 未拆分 | 0.771 秒 |
| ace-native 新用例 | 2/2 / 481 | 复用同源归档，提取 1.010 秒 | 未拆分 | 0.540 秒 | 未拆分 | 4.028 秒 |

四个新增用例均从冻结 debug/test 归档执行。`plan099_tilemap::tilemap_event_program_keeps_lifecycle_and_author_message_distinct` 保生命周期与作者消息独立（0.048 秒），`plan981_event_a::p981_event_a_qualified_lifecycle_binds_the_host_duration` 保原 duration 绑定（0.044 秒）。`a_generated_scalar_transaction_copies_out_only_a_committed_result` 核受检复制与拒绝后旧标量（0.275 秒），`a_generated_integer_row_survives_callback_rollback_and_isolated_release` 核私有整数行、回滚、实例隔离及释放（0.259 秒）。native 著录生产模块的原生发射/装载为被测操作，测试直接消费已准备的库，准备失败按具名拒绝。定向运行日志 SHA256 `4f6c7632248ba7ff77f8398fce92ed7f3d1dd3455ac6e0e9afbfc4c7fcb0abc6`。

边界与意见闭合。AG018 D-02、AG021 D-02 及 AutoUI/034 HOLD① 均跟原 owner。posted 窗口结果不代原 OS 焦点项，同机贴图差异维持三项上游像素 HOLD。旧 Python 失败及语言诊断基线照原终态登记。共享前门改动保旧语法签漂移原始反例，无计划写入旧 Specs ledger。SD-01 经核对只登记已观测的六个能力、原入口及边界。

2026-12-02 stage: goal | plan_id: PLAN-1102 | plan_revision: r3 | round: 46（续跑） | from: review | to: merge | status: reviewed | outcome: pass | next: merge（冻结完整固定组与正式接收）。

2026-12-02 stage: goal | plan_id: PLAN-1102 | plan_revision: r3 | round: 47（续跑） | from: merge | to: merge | status: reviewed | outcome: progress（合入前六组执行中）。

- `cargo t ace-syntax ace-av ace-lowering --prepare-only --debug-tools --out …` exit 0，101.991 秒，准备 SHA256 `a398be66cc51b33178d101b9ff0a323e5ac0e3346e618360c3ce4cfcb868f853`。加 r44 三组同源码准备，共 490.258 秒。起跑前检查全机未见 Cargo、rustc、nextest、链接器或 auto-case 运行，使用固定驱动同树租约。Windows 清单 SHA256 `5c34320f9878a089b606410d14a5a415b9b3c44b1e04bcba2320362757ba6c27`，按具名目标追加 AV Linux 腿排除，并从同一准备的 `ace-abi` 传 `av-providers` 身份/路径给 `ace-av`。`cargo t --run-prepared … --out …` 已执行，不靠 select 汇总验收。
- 固定组整命令 302.484 秒、退出 1，六组子终态齐备，SHA256 `e6f770c5dd178681f3f2f5996532b0a884e4ccd3d156d2f08488015f9dba289c`。59 条红不计 PASS。关联的既有失败按身份对账，另有 AV 的进程树观测。

| 组 | 实跑 / PASS / FAIL | 发现墙钟 | 执行墙钟含退出 | 基线及说明 |
|---|---:|---:|---:|---|
| `ace-source` | 1233 / 1229 / 4 | 0.501 s | 7.630 s | 1 跳过。包路径及空列表既有 D-1156-03，未定型标量及 Closures 语法签见 [1172](1172-ac-host-stateful-services.md)；目标 AGE package 语法签已通过。 |
| `ace-native` | 464 / 441 / 23 | 3.860 s | 49.015 s | 19 原条件不跑。22 调度器 PIO 未定义链接符号（D-1129-06），1 项 PE 审计（D-1142-05），原输入与错误保持。 |
| `ace-abi` | 380 / 351 / 29 | 1.291 s | 66.702 s | 8 原条件不跑。28 `source_foreign`（含 `0a4f68e3…` 与 `bd260a8b…` 的 D-1068-C-RUNTIME-PIN）及 1 `py_binop_1137`，同既有 1172/1180 失败族。 |
| `ace-syntax` | 170 / 170 / 0 | 0.840 s | 2.865 s | PASS。 |
| `ace-av` | 2089 / 2086 / 3 | 1.998 s | 166.719 s | nextest 162.602 秒；38 条跳过（含 Windows 裁定排除的目标腿）。三个 `p1100_original_dialect_is_named_rejected`、`p1101_original_dialect_is_named_rejected`、`p107_chart_empty_model_list_uses_the_handler_record_shape` 全在 [1180 的基线收据](1180-m2-ac-network-and-transfer-completion.md)。此前疑属 1102 诊断回归，回读主线已明确同名旧红。进程计量同时因 `vctip.exe` 残留报错，Job 已回收、remaining 0，保持严格门，单组重放。 |
| `ace-lowering` | 9 / 9 / 0 | 0.329 s | 0.386 s | PASS。 |

准备合计 490.258 秒。清理未单列。Windows 排除 Linux/WSL，固定组排除 `::performance::`。单测、组的排除仍据各自原配置记账。

2026-12-02 stage: merge | plan_id: PLAN-1102 | plan_revision: r3 | outcome: pending | checkpoint: final-fixed-gate | pending: strict `ace-av` process tree | tested_commit: `cbf6b9d953590b9c8417e41f1e01b07591d43c67` | merge/archives not landed。

- 只保留原 frozen manifest 的 `ace-av` invocation，源码指纹 `df3eaccb85002e7149f94e03576e58eb30f924c9b6080984474aad1cd8dea83c`、归档、选择、provider 及原资源约束均不变。`cargo t --run-prepared <scope>/frozen-av-retry-r48.json --out <scope>/frozen-av-retry-r48` exit 1。2089 实跑、2086 PASS、同三个基线 FAIL、38 跳过，nextest 162.475 秒、外层墙钟 168.670 秒。严格计量仍报告 `descendants live after workload exit`，唯一残留为 MSVC 14.44 的 `vctip.exe`（复跑 PID 29268，初跑 3420），两个 Job 均已回收并 `remaining_active=0`。结果 SHA256 `423021b994898cac0d94cd7ec3c8477c48a06b96257fbc882b0cf04ec9c2c6d3`。模型行为红按已交 1180 的原身份闭合归因，进程门保留失败，未放宽 D-1108-01 的运行段政策。
- SD-01 已在专属 AutoLang worktree 原样落候选，整文 SHA256 `abc88fba3a1b59a3c4acfa45581984a155b37ffd196ed91117ae74dff3d32c74`，只增 17 行，暂未提交，以保同 HEAD 可重用固定准备。AutoUI 在专属树变基至 `a77bf1375835fd06ed3f5e4984c7a276ae38022b`，22 补丁 `range-diff` 全等、完整二进制 diff 相同，review `31bc7ea748` → delivery 候选 `920cc555efb54e314ada33a5f450a701a233d6c3`，范围证明 SHA256 `ed452ceb5ebf4d8c08efb3c4ce4cc295771061c4a7c059f9279cb097816dff30`。age-examples 候选仍 `ae5a3682cb`，`python -B tools/gallery.py validate --all` 12/22、6 个原引擎锁及许可通过。六条交接表已备于 `handoff-draft-r47.md`，待合入身份确认后折入本计划。

2026-12-02 stage: goal | plan_id: PLAN-1102 | plan_revision: r3 | round: 48（续跑） | from: merge | to: merge | status: reviewed | outcome: blocked（本轮上限，严格进程门待归因） | worktree: `D:/autostack/.wt/lang-1102` | commit: AutoLang `cbf6b9d953`／AutoUI 等价 `920cc555ef`／age-examples `ae5a3682cb` | next: merge（定位能复现的 MSVC 辅助进程生产者及基线，验证进程关停，再核 T-05）。

2026-12-02 stage: goal | plan_id: PLAN-1102 | plan_revision: r3 | round: 49（续跑） | from: merge | to: work | status: executing | outcome: needs_fix（定位 `ace-av` 残留进程的实际拥有者） | next: scoped repair and review。

- 沿同冻结清单重放并采集 Windows 父进程与命令。外层再现 `descendants live after workload exit`，唯一残留 PID 34160；观察链为 `b1_slice_975::json975_char_to_str_b1_slice_oracles`（25864）→ rustup rustc（17984）→ rustc（36180）→ MSVC link（46564）→ `vctip.exe`（34160）。所属命令 `rustc --edition 2021 main.rs -o …/p975-b1-rs-25864/build/pkg.exe` 由本用例直接 `Command::output` 启动。该辅助进程在调用用例结束后仍存活至外层 Job 回收。AV 运行收据 SHA256 `97cc8905aa2df56b73c4b396b631c067f890edc79396a5aabf4e6e33af71eaf9`，父进程观测 SHA256 `9bf9e7540cd1f72f652bf1fc766339ec0ec10f73d97c757a6515d9b3f2f72815`。有其它短暂辅助进程，只有此 PID 残留。拟复用 `auto_tool_execution::run_command_output` 让原编译拥有并回收进程树。保编译器、参数、已有行为断言和外层严格策略。

2026-12-02 stage: goal | plan_id: PLAN-1102 | plan_revision: r3 | round: 50（续跑） | from: work | to: merge | status: reviewed | outcome: pass（修复与定向复审） | code_commit: `4d221df326beb4c1b0781d6224ce033ae7f57436` | next: merge（完整 `ace-av` 严格重跑）。

- 修复仅将 AV 原 PLAN-975 B1 用例的一处无管控 `Command::output` 改成现有 `auto_tool_execution::run_command_output`。执行器自进程启动持有 Job，根退出时回收进程树并保原退出码、字节输出、参数、cwd 和环境。原测试跨 AV、A2R、A2C、AC 路径及 `A2X_RT_FAULT_ALLOC=1` 独立期望未改。新增测试数为 0。
- 定向工作/复审用 `cargo test --locked --offline -p ace-av --features ace-av/test-case-batch --test conformance --no-run` 准备 21.081 s，既有严格进程计量直跑 `--exact b1_slice_975::json975_char_to_str_b1_slice_oracles --nocapture`，1/1、1898 未选，测试体 2.38 s、执行与回收 2.655 s，独立发现未计，退出 0、meter `error=null`。定向收据 SHA256 `32733a0fec7f56c353145f0f33ab73982494c20fbcc3e584823f21be1e6e1ac5`。
- 复审重新沿失败链和提交 diff 核唯一执行变更，原选择矩阵、测试退出门、原断言不变。原 product / Spec delta 的复审仍有效。原 `ace-source`、`ace-native`、`ace-abi`、`ace-syntax`、`ace-lowering` 用例、生产代码、输入、工具和配置均未受此测试文件改动影响，复用 r47。只重跑完整 `ace-av` 原 Windows 选择。复审为同会话分阶段核验，host/gate 收据均由实进程产生。原其他候选仍为 AutoUI `920cc555efb54e314ada33a5f450a701a233d6c3`／age-examples `ae5a3682cb74d288fbd3809476eeb977adcf1059`。

2026-12-02 stage: goal | plan_id: PLAN-1102 | plan_revision: r3 | round: 51（续跑） | from: merge | to: work | status: executing | outcome: needs_fix（同类残留由晚出的其它编译腿触发）。

- 新准备 14.456 秒，清单 SHA256 `256462768737460858d8fb261b91c4c3e05cb1395374ea1450fbc33d1d9646e9`。严格完整重放 `2089 / 2086 / 3`，38 跳过，157.685 秒 nextest，163.647 秒外层。唯一残留这次为 PID 49540，创建于 Rust 列表夹具 `pkg946-rs-*` 与故障夹具 `pkg946-fault-*` 同时编译时段，比 r49 的 B1 早段不同。该 PID 父已退出，未将时间相关性说成唯一父链。原 B1 用例保持通过。完整原始收据 SHA256 `5f99ce6dbd190c74c2cf5b607f92b5eb2e8ef15b0df95d359776b01d3c2d8563`。核活跃 AV suite 中的直接 Rust 编译路径，除已修 B1 外，`stdlib_list_946.rs` 的共享 `rust_end` 与故障腿、`json_975.rs` 的四端用例各存原 `Command::output`，其它 Rust 编译已有 `ProcessTree`。以现成适配器覆盖这三条相同调用形，避免轮流留下独立遗留路径。

2026-12-02 stage: goal | plan_id: PLAN-1102 | plan_revision: r3 | round: 52（续跑） | from: work | to: merge | status: reviewed | outcome: pass（列表夹具进程树修复、定向复审） | reviewed_commit: `273795399678740e32b93886d1cb4d6c482d1ff1` | next: full frozen `ace-av`。

- 实际编译归档表明 `json_975::json975_char_to_str_a2x_ends` 是此配置未列入的条件分支，单例探针显示 0 条实跑，不计通过，撤回该文件调整。重新核源仅保 B1 外的列表正向共用与故障两处，均复用相同 owned `Command` 适配器。该提交只有 `stdlib_list_946.rs` 两行，r46 复审覆盖的产品、代码、Spec delta、其它五个组及候选身份不动。
- 使用既有 debug 二进制准备 20.238 秒，实跑 B1 以及 `stdlib_list_946_rust_end_{sum_find,pop,owned_str,fault_env_traps_typed}`，严格结果有效 5/5（含壳墙钟分别 2.620 / 0.604 / 0.595 / 0.581 / 0.587 秒）。未列入的 JSON 1 条，单独计条件排除，发现及清理未分计。5 项 meter `error=null`，原字节及 fault Oracle 不变，无新增测试。收据 SHA256 `17d05d730f728ce14ec50b549c35e84446ea813fd1dc3acd968777be5d1e231a`。专属 worktree 的此轮两处交付编译目的、参数及退出仍同原输入，第二次定向复审核对了完整 diff 与所有已观察用例身份。

2026-12-02 stage: goal | plan_id: PLAN-1102 | plan_revision: r3 | round: 53（续跑） | from: merge | to: merge | status: reviewed | outcome: pass（完整固定组冻结门：无新增失败，严格进程门无残留） | commit: `273795399678740e32b93886d1cb4d6c482d1ff1` | next: merge（交付、规范、归档、清理）。

- 在无竞争 Cargo/链接器/Case 进程时准备 `cargo t ace-av ace-python --prepare-only --debug-tools`，墙钟 33.737 秒。共享 `ace-python` 仅提供绑定在同一冻结源码的 `av-providers`，未执行其测试。实际 `cargo t --run-prepared` 仍是 `ace-av` 原完整 Windows 配置与 r48 的排除式。清单 SHA256 `eba9229d56bd21134c87b5fa97481318a76bcd5d448853cf91253a213a5da1e4`，源码指纹 `fd33e0308e625c4de6a09c54e3a58326f769bc39cc9b262b3b8dfd0d1cf09575`。
- 修复后 `ace-av` 2089 实跑、2086 PASS、3 FAIL、38 跳过，发现 1.893 秒，测试 166.561 秒，执行及清理合计 168.477 秒，外层 170.448 秒。逐名比较 r48，2089 个原子身份和各自终态全部一致。子门有效，无未运行的已选项。外层仍按原规则对三个历史断言失败退出 1，原始严格 meter **`error=null`**，没有存活的后代，修复关闭实际 T-05 进程门。结果 SHA256 `80a42baf1d8088c1ee1148743db4369a84dbda099b6bfb1b6625545b60bcac2d`，同次进程采样 SHA256 `cb90b414ee67865afd3436441d6de368508a18c46239fb8d7c531bbcfd32f7ab`。其余五组从 r47 按测试/代码实际不变复用。六组实跑 4345，4286 通过、59 已归因基线失败、0 新增失败。

2026-12-02 stage: merge | plan_id: PLAN-1102 | plan_revision: r3 | checkpoint: prepared, landed, canonical_verified | outcome: pass at landing | review: `273795399678740e32b93886d1cb4d6c482d1ff1` | delivery: AutoLang `1ee0408220db654d96c7c1b13e8674dbd4702a35`、AutoUI `920cc555efb54e314ada33a5f450a701a233d6c3`、age-examples `ae5a3682cb74d288fbd3809476eeb977adcf1059` | next: archive and clean。

- 三个专属树守卫均 clean。三个原 master 都以 `git merge --ff-only plan-1102-dev` 推进到获验候选。AutoLang 交付只在受验代码后新增 reviewed SD-01 文档提交。保留较早已受测的主线接缝合并 `cbf6b9d953`，以便保有实际发行 SDK 来源 `55cb4e9581` 的可达性。此次三次 fast-forward 未产生新的 merge commit。AutoUI 的 22 个补丁均以 r48 逐项等价变基证明绑定。总计三仓 19 个其它工作文件命名集合与内容 SHA256 在落盘前后相同。
- 落地规范 `docs/specs/ace-migration/m2-age.md` §16 源 SHA256 `abc88fba3a1b59a3c4acfa45581984a155b37ffd196ed91117ae74dff3d32c74`，与复审专属树文件一致，未写旧 ledger。主检出公开 `gallery.py validate --all` 验 12 ID、22 入口、6 引擎锁及许可，`package g01 --ac-release` 111 文件。从这份 ZIP 新解包在纯系统 PATH 下实窗 `g01/main --variant v-color` 60 帧，实际 DLL SHA 同原锁 `a3193845aedfdb1229d1649a2f2add4a7cf34143152df9ba35f037b6827428ed`，退出 0。ZIP SHA256 `467563347c8d66488cebed6ec2b9e25bb4edc37ad63b223d0474a313b83a5f15`，报告 SHA256 `7f056d9ff89a2c394d183c80eeb9981724c407cd411c2974f21802bcb6e618fd`。这些发布步骤未分离计时。三仓为本地落盘，无远端推送或服务重启。1102 非十倍号，G2/G3 与 AGE 整体签收仍分属其他计划，当前批量回归无需重触发。

### PLAN-1102 r3 · `IF-AGE-GFX-AC` 交接收据

Windows native x64。共同来源是 1097 W2、978 SDK 和 §8 四个已交的 AutoUI AV 能力。权威支持范围为 [AGE Spec §16](../../specs/ace-migration/m2-age.md#16-原生-ac-gallery混合-showcase-与图形扩展plan-1102)。交 1103、1068 与 985 按表逐项消费。原作者、原 Oracle 和各图形工具的真实版本由下列收据与 §8–9 约束。

| 收据 | 正式来源与 AC 入口 | 主要运行结果与产物身份（SHA256） |
|---|---|---|
| `IF-AGE-GFX-AC/Gallery` | 原 1075 / age-examples `ea0fc594b2`，`tools/gallery.py package/launch --ac-release`，`autographics-authoring` | 12 ZIP / 22 入口 / 47 变体：14 静态 root，33 动态 `ac.generated-world/1`。每变体 60 DX12 帧，GPU、Tick、原音频与故障详见 §9。发布锁 `d0cc8ed07df6856c021dccb64d7cb45106a6f27ce5a64d688bc4ce066dd8ffb1`，逐项运行 `b3190e547fe02354bad307785c056f6b79ce3c100239c52a5fc57a697dcb40c9`，runner `f1718e396b4be3bfa25e9543aae2cef4b1e251fad11abbb1379960a0fa6f3cc5`。 |
| `IF-AGE-GFX-AC/Showcase` | 原 1099、AG021 / AutoUI 054，同一 `showcases/ui-2d-3d` 原脚本 `package.py` / `run.py --ac-release` 到 `mixed_regions_window` | 原 8 条 GPU/事件行为与 518 帧互动，公开 A/B 各 120 帧。保四区域、2:1 实例、4→3→4 挂卸、5 步、旧代拒绝。ZIP `720ee8e38b52f6efd48e1cbd820677a4796cb451f16653c0cdafee287a3077ae`，A/B `0c01d6036752536019b26bf85e8350a35ff23214396ade824dcbdc5267113423`，runner `747d1e670c17803ae9fafb2490c20fa1ac31f62cd26e076d3255434868797006`。 |
| `IF-AGE-GFX-AC/MAP` | AutoUI 099 `age-map-player <project> --ac-load <dir>`，原 `graphics_tick` 保 `age.map2d.load.v1` 与 v3 typed graphics 服务 | 机器调用 6 / 信用 28，query epoch `[1,1,1,1,1,2]`，20 轮 60 GPU 呈现、255/257 和坏候选恢复。原回调 DLL `8f023d2dccdbb3f8cd1a9ec9b9ce81bf0ed8217bb77a7713a53e0ead6358d91d`，asset manifest `0e41f8cab456dc4c82c60af9fbd4003c5c2a63697ed94ebdb12815ef5049d4c6`，冷包收据 `92eca662a738cbc244021652a621a868ad3c8700dcb777f203b3827af8a6b08a`。 |
| `IF-AGE-GFX-AC/ASSET` | AutoUI 100 `age-scene-player <project> <png> --ac-load <dir>`，`age.scene3d.load.v1` | 原 GLB/glTF、两资产和共享 mesh、多实例 ROI、最后 pin、坏贴图恢复。DLL `50f9fd3d69a867a9ef8f3e8d4c082911f4b1a7ef484d2a2e8503722ef1993609`，封闭回执 `0a3fccf48cddbab75fb9bae4aae1612ac7d4b73304cef3703e265175aac8fcf3`，A/B PNG `52db740600757e45b5a7d0f2c2f696e4e0cd756627a40741861c938388aaaba7`。 |
| `IF-AGE-GFX-AC/PBR` | AutoUI 101 `age-scene-player <project> <png> --pbr --ac-load <dir>` | 原灯/材质、Boost/Glow、Reject 保原状态与像素后继续。DLL `b4a971b4508b93e3bd209d1a06dc0479b9461d55f2389c4cca78cf4c234b311b`，封闭回执 `98a5d393888ecba70c8c743788e3c562fca7768f89f1d25f920a6e2e9b297e7d`，A/B PNG `64e71fa689a62b1247175432740f58e1d7522e1618957c46fc6daa16a68ebca3`。 |
| `IF-AGE-GFX-AC/CLIP` | AutoUI 102 `age-scene-player <project> <png> --clips --ac-load <dir>` | 原 Idle/Move、停播/重开、单 Tick/step/seek、GPU 姿态与拒绝后恢复。DLL `b4d0aeb471825665a38c2e72fa5071e550162e920e4c70b494304749b9484787`，封闭回执 `7242e727356593c5ba32fcd1395f9b4f92216ece5fd3fa5a0c21f92f41f2e6af`，A/B PNG `6f2b58f7338440cb5880a5f8ad6ecd39d7396d5dbece619f642b0f6c6fb1b31c`。 |

复现发行由 A 构建和 B 冷运行两段组成。静态 Gallery 用各场景原 closed entry `autographics-authoring --inspect <scene> --ac-modules <out> --ac-entry <name>`。动态用 `--open <scene> --behavior <原 world> --behavior-api <api> --ac-play-build <out> --collections-lib <runtime-release 库>`，含带原 digest 的资源及行为 sidecar。Showcase 以原 054 的 `tools/run.py` 生成原 UI / World / closure，再由同一 native generator 生成 `world.acmod.{dll,json}`。`ag-examples.ac-release/1` 以原 entry/variant 为键，绑定三仓修订、运行器、场景/行为（Showcase 为生成产物）及上述实际模块和静态资产回执。通过原 `package --ac-release` 在 A 生成 ZIP，B 只解包、指给锁定 runner 后执行公开入口。四扩展用原播放器 `--ac-modules` 准备，B 用 `--ac-load`，`ac.mod/1` root、模块回执与 `.ac-assets.json` 同源。冷环境只含 Windows 命令路径。

原 HOLD 交给其既有 owner。AG018 D-02 与 AG021 D-02 的真实 OS 输入仍以各原协议验收，AutoUI/034 HOLD① 的三项像素以可出像素设备重放。四扩展冷包正反结果 `21229e498796d99f2d7335254454ba665eeaf5910bdb1a6dbe2715c6c50be931`。本收据包含各能力窗口、GPU、素材与机器状态的已验证边界。

2026-12-02 stage: merge | plan_id: PLAN-1102 | plan_revision: r3 | checkpoint: archived | completion_kind: delivered | archive_path: `docs/plans/archive/1102-age-ac-gallery-fusion-and-capabilities.md` | next: guarded cleanup。已在实际归档位置对账规范回链、计划相对链接和六个正式交接接口。T-05 的清理与最终计数仍待登记。

收尾路径对账。专属组 `D:/autostack/.wt/lang-1102` 的 `auto-lang`、`auto-ui`、`age-examples`、`auto-down` 四树分别在 `wt-guard` clean 且 HEAD 已落地后移除。删除 286647 文件、25886399228 逻辑字节，含所有专属 target、SDK 副本及本地中间物，未搬往其它缓存。三条已合入分支及空组目录已移除。原路径和数量收据 SHA256 `cd5e06462be9be09d35bb020e6741a4e214eb5e44d1d33f9b510fe3b546f98ae`。实际执行的仓外 A/B、联编、探针、发布 ZIP、副本和报告目录都在独占 `D:/autostack/plan-artifacts/plan-1102` 下。根与已知系统临时路径对账未发现本计划另存的目录。该暂存树经守卫 clean，待删 32815 文件、4830106377 逻辑字节。所需收据已经折叠进本计划，无本计划的具名持有。

2026-12-02 stage: merge | plan_id: PLAN-1102 | plan_revision: r3 | checkpoint: cleaned | completion_kind: delivered | outcome: pass | archive_commit_before_cleanup: `7b1d37b35660b5350fe7cde6793cd1d45274b1d9` | next: done。于 07:46:42+08:00 用已核绝对路径清理 `D:/autostack/plan-artifacts/plan-1102`，守卫 clean、退出 0、随后 `Test-Path` 为 false。实际整树 32815 文件、4830106377 逻辑字节。官方 `plan-artifacts/.retention/policy.json` 记录 `deleted-at-merge`，无持有。四个专属工作树、三个分支、组目录及暂存目录已不存在。交接支持范围见 §16，固定组仍保留 59 个已归因基线失败及 Windows 排除；此次严格 AV 门无残留、无新增失败。

2026-12-02 stage: goal | plan_id: PLAN-1102 | plan_revision: r3 | round: 54（续跑） | from: merge | to: done | status: archived | outcome: pass | delivery: `1ee0408220`／`920cc555ef`／`ae5a3682cb` | next: done。

## 10. 待澄清事项

- **B-01 的 W2 前置已解除**。T-01 綁 1097／985 正式来源、实际宿主 SDK/ABI、该行的 typed AGE 端口及原入口。Gallery／Showcase 保留各自已登记的有界 AV 缺口，按具备的原行推进。
- **B-02 已解除**。099/100/101/102 均有正式 AV 交付，绑定见 §8；四项 AC 可以分别推进，完整归档仍以 Gallery、Showcase 及四项原合同为准。
- **B-03 已解除**。MAP、ASSET、PBR、CLIP 已接原图形入口及仓外预编译启动，MAP 作者回调已复验。Gallery 动态入口与 Showcase 原发布入口已独立冷重放。完整固定组按 §9 冻结待合入门。
- **B-04（T-02 原输入实探）**。Gallery 12 个原包、22 入口、47 变体均经公开入口真实冷窗。G01–G12 各原独立判据见 §9，G10 保留上游 AutoUI/034 三个原共享贴图像素格 HOLD，G04 保留其上游 D-02。G12 完成 8/8 smoke、30/30 非静默 PCM/GPU/控制和原公开包 A→B。Showcase 原 054 生成行为 AC 已接原混合区域宿主、离屏 ROI、posted 实窗与原公开工具 A→B。现用生成器按原 `products_identity` 重放成功。保留原具名手工 OS 格及历史生成器限制。旧语法签和包路径诊断差异见 §9，最终冻结复验须回读归因。
- **B-05 已解除**。B1 和列表夹具的原 Rust 编译改由现有进程树执行器托管。完整 `ace-av` 同一选择及工具身份重放，严格计量无残留。三个已知基线失败保留原归因。
