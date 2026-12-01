---
plan_id: PLAN-1102
status: executing
feature_name: AGE Gallery、混合场景与扩展能力 AC
author: [Codex]
created_at: 2026-11-19
updated_at: 2026-12-01
plan_revision: 2
current_step: 0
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

## 1. 目标

以真实 AC guest 接同一 typed 宿主，交 Gallery、混合场景、MAP/ASSET/PBR/CLIP 对应的 IF-AGE-GFX-AC/<cap>。

## 2. 架构方案

消费已交 UI-W2-AC、各组同源 AV 及 typed 服务/资源。取 MAP ← auto-ui/PLAN-099、ASSET ← PLAN-100、PBR ← PLAN-101、CLIP ← PLAN-102 的各自 AV 正式来源，独立按 cap 落结果。适用公共语言用 1078 同源 Case 加 AC 实际动作和独立检查。

## 3. 技术栈

沿 981 原 Windows 目标、978 SDK、Schema、源和资源版本。实施用 D:/autostack/.wt/lang-1102/auto-lang、分支 plan-1102-dev。按写面开同组 auto-ui 或 age-examples 树。材料归 D:/autostack/plan-artifacts/plan-1102/。

## 4. 需求分析与背景调查

授权范围为规划拆分。来源为 [981 归档合同](archive/981-ace-m2-age.md) §5–8、[AGE 当前规范](../specs/ace-migration/m2-age.md) 及 [AGE 交付顺序](../design/strategy/age-m2-three-route-strategy.md)。规划基面 104074a5b。

2026-11-30，用户以 `/goal 完成計劃1102` 授权 r1 范围内实施、独立复审、合同内修复及合入归档。工作树 `D:/autostack/.wt/lang-1102/auto-lang`，分支 `plan-1102-dev`，基面 `5829341b2b16ea4e46dc0787f70578b549eaa102`。保留原验收分母与分阶段来源门。

## 5. 详细设计

**交付范围**。接 1097 原 T-05/T-06 的公共 AGE 分母、981 LANGUAGE/FUSION/PROOF/AUDIT 的公共 AC 格及 V-AC-DESKTOP-PRODUCT/V-AGE-CAP 的适用行。两个完整游戏的 AC 归 1104、1105。

与 AG029 国风和 AG030 光影等原产品共享的宿主能力，按其真实用例和原支持格交对应能力结果。产品侧行为和最终验收仍由各产品及 AG031 按原合同负责。共享语料只接本计划实际用到的 Case，按后端逐 check 恢复原验收。

**实施入口**。确认1097 的 W2、1075/1099 的同源 AV、各扩展实际 AV 交付与 1078 所用协议，在相应用例开工前钉正式版本、源码/资源哈希、SDK/ABI、原入口和运行参数。逐 cap 可独立复审、合入、交 1103 或直接消费者。W2 归 1097，G2/G3 独立出件。

### 规范增量

| delta_id | 操作 | 目标 | 变化与验收 |
|---|---|---|---|
| SD-01 | modify | docs/specs/ace-migration/m2-age.md | 按实际入口、目标、原 oracle 和正式身份登记本交付的支持范围。AC-01/02/03。 |

## 6. 测试设计

运行 Gallery 与原 Showcase 图形入口，四项扩展取各自原 AV/GPU oracle 的 AC 对应格。核机器 handler、实际窗口和 GPU、资源卸载、错 ABI 拒绝、恢复及仓外冷包。切断机器 dispatch 或换成 AV fallback 必须失败。 语言仓有对应代码改动时运行受影响固定组，例如 cargo t ace-native ace-abi，图形验收走上述原入口。

复用同源独立预期，记录源码/资源、Schema、SDK、宿主、平台、实际命令及子终态。已有证据按同一身份和支持范围复用。Windows 的 Linux/WSL 腿按项目裁定登记。

## 7. 验收标准

| ID | owner_stage | 完成条件 |
|---|---|---|
| AC-01 | work | §5 原分母逐条映射到正式输入、实现入口和原独立预期，缺失依赖可定位到生产方及所需交付。 |
| AC-02 | work | §6 的实际后端、受影响原入口、适用图形行为及负控全部通过。故障后可按原合同恢复，资源完整且可回收。 |
| AC-03 | review | 独立复核冻结版本、原义务、真实行为轨迹和至少一个区分性反例。 |
| AC-04 | merge | 交付合入，发布具名收据，记录 Spec 支持范围及下游消费版本。 |

## 8. 执行步骤

- [ ] **T-01｜work｜冻结输入和验收行（AC-01）**。核 §5 依赖、§6 命名入口和原分母，记录实际消费版本与运行方式。
- [ ] **T-02｜work｜接通正式入口（AC-02）**。在 §2 所列项目复用现有宿主、资源与执行链，必要的共享改动归实际 provider，保独立预期和错误语义。
- [ ] **T-03｜work｜跑实际行为与负控（AC-02）**。执行 §6 原入口和适用固定组，冻结目标、产物、原行为、失败与恢复证据。
- [ ] **T-04｜review｜独立复审（AC-03）**。逐行核原分母、身份、运行路径与负控，发现问题复验后再签。
- [ ] **T-05｜merge｜正式交付（AC-04）**。合入、沉淀、发布具名收据，归档及清理。

### T-01 来源与验收对账（2026-11-30，部分完成）

| 范围 | 已核对的正式输入及原独立预期 | AC 开工条件及状态 |
|---|---|---|
| 共同宿主与 SDK | 1097 T-02 已签 `IF-1068-AC-DESKTOP`，落地 auto-lang `d8f2eec80` / auto-ui `9546befe`，均为当前主分支祖先。Windows x64 的 `ac-native build-module` → DLL + `ac.mod/1` 回执 → `NodeDesktopBridge::load_ac` / `AUTO_UI_ENGINE=ac` → 同一 Iced 窗口，基础机器派发计数与读回见 [宿主规范](../specs/ace-migration/m2-ac-guest-host.md) §6。978 的构建合同落点 `b8f80afcf`；当前 driver 原 AV SDK 身份为 681 文件基座 `932ad487` + 1435 文件 overlay `0a167f611`，AC 产品实跑须另钉实际产物和 ABI。 | **W2 已交**。[985 r43](985-ace-m2-certification.md) 接收 1097 正式 `UI-W2-AC`，配对提交 auto-lang `36f19bdbe9`／AutoUI `3db70f9d`。回 T-01 核同行实际 typed AGE 端口、SDK/ABI 及原入口。 |
| Gallery G01–G12 | 1075 r2 落点 auto-ui `95401c108` / auto-lang `a01c5020e`。age-examples `ea0fc594b2c85620c75b570cda370c31e18b10f0` 的 `catalog/index.json` 钉 22 入口；1075 §9 钉 47 变体、`tools/gallery.py launch <id> --engine <exe>`、各 `verify_*.py` 和 G04 编辑教程入口。逐目录核 `previews/<slug>/acceptance-node*.json` 的原始 oracle 和消费哈希，见 §9。现有 `AgeSession::open_modules` / `update_module` 的 AV 会话证据为 8 用例及 6/56 闭包开会话。 | W2 已交；完整 Gallery 还有 `D-1075-GALLERY-AV-01` 的 50 个闭包（45 嵌套语法、5 场景元素），以及原 AV 未签的真实窗口/GPU/输入/音频格。分行追踪同源正式输入和 AGE 端口。 |
| 混合 Showcase | 1099 r1 落点 auto-lang `b9c805879` / auto-ui `9ccd2ee4`，原工程 `showcases/ui-2d-3d` @ age-examples `ea0fc59`，Schema `autographics.node-ui-mixed-regions/2`。原 `tools/verify.py --controls --engine-root <auto-ui@9c13cca4> --generator <node2d-lower.exe> --engine <mixed_regions_window.exe>`、`tools/run.py`、`tools/package.py` A→B 和 `previews/ui-2d-3d/acceptance.json`；已验 AV 迁移输入见两仓 `fixtures_plan1099`。独立 CPU 轨迹 `Inc×2/Pick2/Pick3/Tick×3 → 2/2/20/5/3`、Reset 全零、Dial 两实例 2:1，原窗、ROI 与资源验收沿原工程。 | W2 已交；保留 `D-1099-MIXED-AV-01..04`（区域组合、054 作者方言、动态属性和 SDK 状态派发）为相应行的待核输入。原引擎入口和 CPU 轨迹用于对照，AC 仍须证明机器派发进入真实场景。 |
| MAP | auto-ui/099 §6 的 `V-MAP-{CPU,DRAW,QUERY,FAIL,LIFE,SOURCE}`。原负坐标/跨块、255/256/257 完整元素、两层独立 ROI/查询、坏块恢复、最后 pin 与原 source/binding 负控。 | **MAP AV 已交**。[099 歸檔](../../../auto-ui/docs/plans/archived/099-age-m2-tilemap-chunks-and-layers.md) 的正式 `IF-AGE-GFX-AV/MAP`，配对 auto-lang `cf81a50014`／AutoUI `983848e48c`。T-01 按其原样 `main.at`／`resources.at`、资产和 oracle 核 AC 所用端口。 |
| ASSET | auto-ui/100 §6 的 `V-ASSET-{GRAPH,GPU,ADMIT,CLOSURE,RESTORE,LIFE}`。原 GLB/glTF 闭包、共享 mesh 的两实例 ROI/上传、非法依赖与准入、真实下一次 read、最后 pin 释放。 | **B-02**。auto-ui/100 正式 ASSET AV 收据、同源资源及 oracle 版本待交。 |
| PBR | auto-ui/101 §6 的 `V-PBR-{BRDF,LIGHT,SOURCE,REJECT,COMPAT,LIFE}`。原 CPU BRDF 与 GPU ROI、1/2/4 灯与唯一 shadow caster、删绑定/禁 shadow 负控、拒绝后恢复、旧 profile 和资源收支。 | **B-02**。auto-ui/101 正式 PBR AV 收据、同源资源及 oracle 版本待交。 |
| CLIP | auto-ui/102 §6 的 `V-CLIP-{SAMPLE,CLOCK,SOURCE,IMPORT,RECOVER,COMPAT}`。原独立采样 2.5/7.5 和 GPU 姿态、单 world Tick、Idle/Move 源变异、坏轨道与更新恢复、原动画兼容。 | **B-02**。auto-ui/102 正式 CLIP AV 收据、同源资源及 oracle 版本待交。 |
| LANGUAGE 与共享 Case | 981 §6 的 `V-B-LANGUAGE`、`V-L-{UI,VIEW,LIFE,COND,COVER}` 及产品适用 `V-EVT-B-*`；沿用选择表、原 span、Start/Tick/Frame=1/5/3、真实定向载荷与迟到处理。1078 r3 的 `language.suite.ad`、`language/migration/legacy-map.tsv` 和 check 级 `#ignore` 合同，沿原 Case/原独立期望逐条恢复本产品用到的 AC 检查。 | 按具体 Gallery、Showcase 或 cap 输入确定实际 Case ID、AC Check 和正式 Schema/ABI。1078 的 AV 结果保留为来源证据。 |
| PROOF / FUSION / AUDIT | 981 的 `V-A-PROOF`、`V-B-FUSION`、`V-DESKTOP-AC`、`V-DESKTOP-AUDIT`、`V-AGE-WAVE`、`V-AGE-TRANSFER` 和 `V-AGE-CAP-HANDOFF`。原 1097 T-05/T-06 的公共 `V-AC-DESKTOP-PRODUCT`、`V-AGE-CAP` 对账用同一窗口的输入/焦点/IME、2:1、单 Tick、GPU/资源轨迹及仓外冷包；删除机器派发、错误 ABI/代际、AV 冒 AC、删除 required 行必须可区分。 | T-02 钉各原入口的实际 AC 接线和参数，T-03 实跑正例、反例与修复重开；逐能力绑定源、资产、宿主、实测结果与消费者。 |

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

## 10. 待澄清事项

- **B-01 的 W2 前置已解除**。T-01 綁 1097／985 正式来源、实际宿主 SDK/ABI、该行的 typed AGE 端口及原入口。Gallery／Showcase 保留各自已登记的有界 AV 缺口，按具备的原行推进。
- **B-02 余三项**。099 MAP 已具正式 AV 输入，可先接 MAP 的 AC 路径。100（ASSET）、101（PBR）、102（CLIP）各等自己的正式 AV 来源。逐 cap 交付，完整归档仍以 Gallery、Showcase 及四项原合同为准。
