---
plan_id: PLAN-1193
status: archived
feature_name: Topdown 双端触碰路由与 A2R 资源准入
author: [Codex]
created_at: 2026-12-02
updated_at: 2026-12-03
plan_revision: 2
current_step: 6
total_steps: 6
depends_on: [PLAN-981, PLAN-1097, PLAN-1074, PLAN-1103, PLAN-1187]
supersedes_spec_components: [docs/specs/ace-migration/m2-age.md]
new_spec_components: []
touched_goals: [GOAL-002]
---

# PLAN-1193 · Topdown 双端触碰路由与 A2R 资源准入

## 0. 变更摘要

2026-12-02 r2。按用户要求将未启动草案按交付范围合并。实施和证据按阶段登记。

## 1. 目标

在同一计划交付 W-TOUCH 和 W-A2R，保留 AC 触碰、A2R PNG/字符串、A2R 触碰各自的正式证据与阶段验收。

## 2. 架构方案

冻结 1187 正式宿主基线。AC 触碰阶段可以先用实例语义控制验证，原样资源实跑取 1189 正式输入，并可在 A2R 资源阶段完成前独立复核交付。A2R PNG 阶段先用 UI058 既有资源调用完成生成、rustc 和 GPU 实证；随后用同一正式版本完成 A2R 触碰。资源准入链本身可独立于新增触碰端口验证。

## 3. 技术栈

ACE typed AGE、原生 AC、A2R 生成与真实 rustc，AutoUI 真实包宿主与实例读回。ACE A2R、Rust、AutoUI AGE 图形宿主。验 `cargo t ace-a2x` 受影响组及 driver 的实际 GPU 路径。准备与实跑分别登记，新增用例含设置与清理逐例核对 ≤10 秒。

## 4. 需求分析与背景调查

本次授权为整合已有立项草案。执行时绑定实际源、资产和正式消费版本。现有依据包括 [103 W-A2R 合同](../../../../auto-ui/docs/plans/103-topdown2d-ac-a2r-wave-consumption.md)、[UI058 受检源](../../../../auto-ui/experimental/autographics-auto-driver/fixtures/plan058/topdown-node/main.at)、[AGE ForNode](../../../experimental/ace/crates/core/src/source/age_component.rs)、[A2R 正式宿主与 AGE 规范](../../specs/ace-migration/m2-age.md)、[1187 A2R 公共宿主线](1187-ace-a2r-graphics-host-lane.md)、[A2R 降级实现](../../../experimental/ace/crates/a2x-rust/src/lower.rs)。

## 5. 详细设计

### 5.1 AGE Topdown 实例触碰路由

生产并签发 IF-TOPDOWN-TOUCH-ROUTE，使受检接触发起的事件到达具体实例，在 AC 和生成后 A2R 上实际处理。按 UI-103 §5.3 和 V-T3 冻结寻址、回调预算、时序和后端边界，提供分端交付与控制。

先沿 UI058 的两个 Target 实例、ForNode 与受检行关系找到可判别身份，确定合法派发时点和实例生命周期。典型 Tick 已用满 32 credits，合同需明确可运行的派发位置、计费及同回调超额后语义。AC 与 A2R 分端提交；保留规范要求的 TS/WEB 明确拒绝或复放边界。

| 用例 | 验收 | 实际路径与可区分结果 |
|---|---|---|
| V-01 | AC-01/02 · 触碰与身份 | 同一作者输入触发 A 两次、B 一次。核 host 接收次数、每实例 handler 状态和未命中零派发。用同定义双实例区分组件级与实例级错误。 |
| V-02 | AC-01/02 · 预算与恢复 | 每回调最大 32 credits。超额具名拒、本回调后续收费操作保持拒绝且无副作用。验证顺序、旧实例身份及新回调的正常状态。 |
| V-03 | AC-01/02 · 双端实证 | AC 机器 guest 与 A2R 生成、rustc、宿主分别重放，错误实例或关闭真实派发的控制失败。一个端的收据记录对应正式版本。 |

端口设计可以先做。使用原 Topdown 资源的 AC 实跑接 1189 正式输入；对应 A2R 原资源实跑接本计划资源阶段的正式输入。两端生产可先跑最小实例语义控制，原源最终验收具名保留。

### 5.2 AGE A2R Topdown PNG 与字符串端口交付

承接 W-A2R。消费 1187 正式通用字符串调用和 host table，在原 UI058 Node 源上验 `render2d.spawn`、`render2d.frame` 的字符串用途及 `image2d.png` 的包级资源准入和实际运行。交付真实生成、rustc 编译与 GPU 宿主实跑。

T-01 固定 1187 同组版本，复跑真实 UI058 并区分已交的 host algorithm 字符串参数与 HostIdentity。参考 1187 的 `p1187_unsupported_image2d_png_is_named_rejected` 边界，验证包级声明及实际资源调用处的 `Image2D` 字段、归属和 PNG 来源；按实际生成器、guest 与消费入口补齐。

| 用例 | 验收 | 实际路径与可区分结果 |
|---|---|---|
| V-04 | AC-01/02 · 字符串与资源 | 用原样 UI058/atlas 断言 spawn/frame 标识保持、PNG 真实资源身份字段与独立预期吻合，包级声明及调用处证据俱全。 |
| V-05 | AC-01/02 · 真实发行链 | 公开生成器产生 Rust，经 rustc 编译并在真实 GPU 宿主启动/运行，记录原源和模块身份、机器轨迹与无 VM 证据。 |
| V-06 | AC-01/02 · 失败恢复 | 坏类型、缺失/损坏 PNG 和错资源身份具名拒绝；由同一入口用修复后的原资源恢复。 |

W-TOUCH 由本计划的分端触碰阶段交付。资源阶段使用 UI058 已有输入生产 W-A2R 收据。最终 Topdown 专项签发按 UI-103 原双端合同。

### 规范增量

| delta_id | 类型 | 规范目标 | 变更与验收 |
|---|---|---|---|
| SD-01 | modify | `docs/specs/ace-migration/m2-age.md` | 按对应阶段的审定实证记入行为、适用范围和正式版本，关联 AC-01/02/04。 |

## 6. 测试设计

保存各阶段原失败、实际入口、修复后行为及适用旧输入控制。结果按源、资产、SDK/ABI、编译和运行工件绑定，记录实测范围和耗时。阶段移交包含触达生产者、宿主和公开消费端的证据。§5 所列用例待执行。

## 7. 验收标准

| ID | owner_stage | 关闭条件 |
|---|---|---|
| AC-01 | work | 每个阶段的原入口、独立判据和发布版本证据齐。 |
| AC-02 | work | 所有本计划负责的必验项及其反例通过，具名先决缺口保持待验。 |
| AC-03 | review | 对冻结修订独立复核，受影响的已交阶段按变更范围复验。 |
| AC-04 | merge | 正式合入和规范登记，向对应接收方交逐项结果。 |

## 8. 执行步骤

开工时在可用待办工具登记任务。预定工作树 `D:/autostack/.wt/lang-1193/auto-lang`、`D:/autostack/.wt/lang-1193/auto-ui`，分支 `plan-1193-dev`。实际开工核对仓、树、版本及写入范围。证据位于 `D:/autostack/plan-artifacts/plan-1193/`。

- [x] T-01 冻结实例身份、预算及资源基线
  - `owner_stage: work` · AC-01/02。落实 32 credits 时序、错实例、派发/生命周期与后端边界，同时固定 1187、资源准入与原源。
- [x] T-02 交 AC 触碰阶段收据
  - `owner_stage: work` · AC-01/02。接 1189 原样资源实跑，真实 AC 两实例和负控通过后独立阶段复核并交 UI-103。
- [x] T-03 交 A2R 字符串与 PNG 阶段收据
  - `owner_stage: work` · AC-01/02。按 1187 通用调用补齐包级 PNG 和实际返回身份，用 1193 的资源阶段交 W-A2R 正式版本。
- [x] T-04 交 A2R 触碰阶段收据
  - `owner_stage: work` · AC-01/02。使用已验 PNG/字符串路径真实生成、编译、启动，验证同一作者面与 A:B=2:1。
- [x] T-05 独立复核阶段证据
  - `owner_stage: review` · AC-03。在同一冻结工作树核对阶段输入、机器路径与负控，确认已给消费者的收据与实际版本一致。
- [x] T-06 合入、交付与归档
  - `owner_stage: merge` · AC-04。合入验收范围并落实规范增量，向有关计划交正式 SHA、命令和逐项结果，再按规则清理归档。

## 9. 复审记录

2026-12-02 | stage: new/revision | PLAN-1193 r2 | outcome: pass（草案合并） | next: work T-01。

2026-12-03 | stage: work | plan_id: PLAN-1193 | plan_revision: r2 | task_ids: T-01, T-02, T-03, T-04 | outcome: **execution_done（等待 T-05 独立复审）** | worktrees: `D:/autostack/.wt/lang-1193/auto-lang`（branch `plan-1193-dev`, base `b42d03503c`, HEAD **`3b8a8f7022459f4ebd1bd08616e9a2c091649d99`**）; `D:/autostack/.wt/lang-1193/auto-ui`（branch `plan-1193-dev`, base `4c0864dcbb`, HEAD **`8fe11e0495255eff67626b94ba69662da0f003ae`**，经 `9757f98a25`→`e410b7dc` 无冲突变基至 `4c0864dcbb`）; sibling `auto-down` detached `ab065c6a` | scratch: `D:/autostack/plan-artifacts/plan-1193/`（已登记于 `.retention/policy.json`，含 `t01-baseline.log` SHA-256 `fd7720fed273c62b...` 与 `modules/` 8 个预构建 AC/A2R Topdown 模块）

### T-01 基线与冻结契约（AC-01/02）

- **冻结输入**：原样 UI058 `main.at` SHA-256 `d39b786ee9850114029e7d0f6938dd5d3bc4f11857968d7c6f8d5ee4dfe357e6`；原样 `atlas.png` SHA-256 `95a08525ebe48c2423f04ecb8105965109c5a1c6b55fb6d15c154f3338a5bbb1`（258 字节，`96x32`）；1187 公共宿主线基线（`auto-lang` `b42d03503c` 含 1187/1189/1191；T-01 修复前实测 `plan1187_a2r_gfx_host::p1187_unsupported_image2d_png_is_named_rejected` 仍拒 `age.image2d.png.v1`，`t01-baseline.log` 存证）。
- **冻结 `IF-TOPDOWN-TOUCH-ROUTE` 契约**：
  - 作者端口：`instance.dispatch(row: i32, msg: str) -> i32`，稳定符号 `age.instance.dispatch.v1`，能力 `age2d.scene`（`CAP_AGE2D_SCENE`），车道 `AgeGfxLane::HostAlgorithm`，计费 `1` credit（`GFX_CALLBACK_CREDIT_BUDGET = 32` 保持不变）。
  - 受检行→实例映射：`ace_core::source::age_package::checked_scene_instances(&description, owner_module, owner_node)` 输出 `CheckedSceneInstance { row_ordinal, row_name, target_module, target_node, for_node_index, instance_index, accepted_unit_messages }`（UI058 `Player`：行 4→`target_a`/`Target` `for_node=0, inst=0, ["Touch"]`；行 5→`target_b`/`Target` `for_node=0, inst=1, ["Touch"]`；行 0..3 非实例）。
  - 合法派发时点与预算边界：（1）两阶段帧保留 UI058 满额 32-credit `on Life.Tick`，后接新回调 `on RouteTouch`（1 credit，未命中 0 credit / 0 派发）；（2）单回调 ≤32 credit（如 `on DirectTouch` = 11 credits）。在 32-credit `on Life.Tick` 直接追加 `instance.dispatch` 于 AV/AC/A2R 均静态具名拒 `lower.age-gfx-credits`（33 > 32）；运行期同回调第 33 credit 具名拒 `age-gfx.credits` / `ST_BUDGET (-1109)` 并保持粘性拒绝且零副作用，下一回调恢复。
  - 生命周期与错误码：`age-gfx.not-an-instance`、`age-gfx.bad-instance`、`age-gfx.bad-message`、`age-gfx.stale-instance`（死亡实例或查询观测代次与活代次不一致）、`age-gfx.credits`。
  - 宿主表与后端边界：`acmod_host.rs` 保持 `ac.host.table/1..5`（27/29/44/45/46）零漂移，新增 `ac.host.table/6`（`INSTANCE_DISPATCH_TABLE_ABI = 6`，47 服务，索引 46 = `age.instance.dispatch.v1`，`HostTable::with_instance_dispatch`）；`ace-a2x-ts` 对全部 `view.gfx_symbol`（含 `age.instance.dispatch.v1` 与 `age.image2d.png.v1`）保持显式具名拒 `a2ts.age-gfx-unsupported`。
- **冻结 W-A2R 资源与导出扩展**：`ace-a2x-rust` 准入 `age.image2d.png.v1`（`a2r_host_image2d_identity` 校验 `out.kind == 7` / 64B hex / `byte_length > 0` / 正宽高，错帧返回 `AutoTrap::Foreign(-1108)`，按 `AGE_PORT_FIELDS` 构造 `RecImage2D`），修复 `frame2d.at(atlas, ...)` 借用全局记录深拷贝及标量 `HostAlgorithm` 临时 `StrOwned` 释放；新增 `check_age_gfx_static_credits` 与 `a2r.hook.result.v1(out, cap) -> i32`（保留 `a2r.hook.v1` 不变）；`auto-ui` `ac_asset`/`a2r_asset` 扩展 `AssetProfile::Topdown`、`open_topdown`/`load_topdown`/`build_topdown`、`tick_with_graphics`/`dispatch_message_with_graphics`/`run_graphics_hook_i32` 及 `Image2DFrame` 桥接。SDK overlay 重钉至 `auto-lang@3b8a8f7022`，`tools/prepare_sdk.py --verify-only` 与 `tools/verify_overlay.py` 均 PASS（675 base + 1927 overlay）。

### T-02 / T-03 / T-04 验证与逐例实测耗时（2026-11-14 纪律：全例 ≤10.000s、日常零 `rustc`、仅 dev/debug）

#### 1. `auto-lang`（`D:/autostack/.wt/lang-1193/auto-lang` @ `3b8a8f7022`）

- **准备阶段（独立于用例）**：`cargo build --profile runtime-dev -p ace-text-runtime` → `target/runtime-dev/ac_text_runtime.lib`；`python scripts/fixed-tests.py ace-a2x ace-native --prepare-only` → `target/test-groups/prepared/382ce4582fbae480/prepared.json`。
- **新增/修改永久用例逐例耗时**：
  - `ace-native::acmod_plan1193_topdown_touch::v01_ac_touch_routing_reaches_distinct_instances_2_to_1_and_miss_zero`：**0.579s**（PASS，T-02/V-01：真实 AC `Player` + 2×独立 `Target` DLL，`target_a=2, target_b=1`，未命中 0，单回调 G2 ≤32 credit）
  - `ace-native::acmod_plan1193_topdown_touch::v02_ac_budget_sticky_refusal_ordering_stale_identity_and_recovery`：**1.076s**（PASS，T-02/V-02：静态 33-credit 拒、动态第 33 credit `ST_BUDGET` 粘性拒零副作用、非实例/越界/错消息/旧代/死实例拒、次回调恢复）
  - `ace-native::acmod_plan1193_topdown_touch::v03_ac_wrong_instance_and_disabled_dispatch_controls_fail`：**0.471s**（PASS，T-02/V-03：错实例 1:2、广播 3:3、禁派发 0:0、`table/5` 降级均与 2:1 区分）
  - `ace-native::acmod_host::tests::table_contract_preserves_legacy_tiers_and_admits_image2d_table_v5`：**0.013s**（PASS，`ac.host.table/1..6` 合同）
  - `ace-a2x-rust::plan1193_a2r_topdown_png_and_touch::v01_a2r_touch_route_lowers_player_and_target_modules`：**0.101s**（PASS，daily 零 `rustc`）
  - `ace-a2x-rust::plan1193_a2r_topdown_png_and_touch::v04_a2r_ui058_verbatim_source_lowers_spawn_frame_and_package_image2d_png`：**0.090s**（PASS，daily 零 `rustc`）
  - `ace-a2x-rust::plan1193_a2r_topdown_png_and_touch::v06_a2r_bad_types_and_over_budget_touch_are_named_rejected`：**0.071s**（PASS，daily 零 `rustc`）
  - `ace-a2x-rust::plan1193_a2r_topdown_png_and_touch::v05_v06_a2r_ui058_rustc_cdylib_png_identity_tick_and_recovery`（`#[ignore]` 显式 `rustc` 集成）：**0.290s**（PASS，T-03/V-04..06）
  - `ace-a2x-rust::plan1193_a2r_topdown_png_and_touch::v01_v02_v03_a2r_rustc_cdylib_touch_routing_2_to_1_budget_stale_and_controls`（`#[ignore]` 显式 `rustc` 集成）：**0.507s**（PASS，T-04/V-01..03）
  - `ace-a2x-ts::ts_named_rejections::tsrej_03_age_instance_dispatch_and_image2d_are_named_rejected`：**0.052s**（PASS，TS/WEB 明确拒收边界）
  - `ace-av-core::age_gfx::tests::host_symbols_are_the_graphics_service_families_only`：**0.009s**（PASS）
- **固定组与回归**：
  - `cargo t ace-a2x`：**PASS**（436/436 执行通过，0 失败，12 项既有/显式 `#[ignore]` 排除；其中 `ace-a2x-rust::plan1187_a2r_gfx_host` 4/4 PASS，`ace-a2x-worker::conformance p981_gfx` 11/11 PASS，`ace-a2x-ts::ts_named_rejections` 3/3 PASS）。
  - `cargo t ace-native`：504 例中 **481 通过、23 失败、19 跳过**；本计划全部新增及受影响用例（`acmod_plan1193_topdown_touch` 3/3、`acmod_plan1189_topdown_png` 3/3、`acmod_plan1191_root_receipt` 7/7、`acmod_host` 等）全部 PASS；全部 23 项失败为 `docs/plans/KNOWN-DEBT-AND-RISKS.md` 既有主线基线红（`D-1190-01` / `D-1129-06` / `D-1142-05`：`sched_m2_1067` × 22 缺 `mn_pio_*`、`console_out_native_1041` × 1 `GetEnvironmentVariableA`），非本计划引入；Linux/WSL 腿按 2026-11-14 裁定排除。
  - `ace-av` `conformance plan981_gfx`：19/19 PASS（`0.18s`）。

#### 2. `auto-ui`（`D:/autostack/.wt/lang-1193/auto-ui` @ `8fe11e0495`，SDK overlay 锚定 `auto-lang@3b8a8f7022`）

- **显式预构建阶段（独立于 daily 测试）**：
  - `ACE_TEXT_RUNTIME_LIB=.../ac_text_runtime.lib PLAN1193_PREBUILT_MODULES=D:/autostack/plan-artifacts/plan-1193/modules cargo test --test plan1193_topdown_ac_a2r p1193_prepare_prebuilt_modules -- --ignored --nocapture`：**PASS（1.80s）**，构建并冻结 8 个 AC/A2R Topdown 模块及 `.ac-assets.json`/`.a2r-assets.json`。
- **AutoUI Daily 实跑（零 `rustc`、零 `cargo`、零 VM，`--test-threads=1`，总计 `1.26s`）**：
  - `plan1193_topdown_ac_a2r::v01_v02_v03_ac_driver_touch_routing_2_to_1_budget_stale_and_controls`：**0.048s**（PASS，T-02 AutoUI 真实 AC 消费端，`player_sha=ed96e8a4bfd6`, `target_sha=6a85fb9864bd`, `ac.host.table/6`）
  - `plan1193_topdown_ac_a2r::v01_v02_v03_a2r_driver_touch_routing_2_to_1_budget_stale_and_controls`：**0.147s**（PASS，T-04 AutoUI 真实 A2R 消费端，与 AC 逐字同源，`player_sha=360a0b63f910`, `target_sha=27533a81917a`）
  - `plan1193_topdown_ac_a2r::v04_v05_v06_a2r_ui058_png_strings_real_gpu_host_and_recovery`：**1.030s**（PASS，T-03 AutoUI 真实无 VM wgpu GPU 宿主，`module_sha=2c75ce4b2a36`；原样 UI058 `main.at` + `atlas.png` 40-Tick，`tick1=(4.133,0.000)` `last_node=4`，`tick35=(8.600,0.000)` 墙停，`tick36..40` `last_node=-2`；真实 wgpu `SurfaceRuntime` GPU sprite 像素 `[255, 230, 152, 255]` 随帧位移；bad-type `image2d.png(123)` / 缺失 / 损坏 / `load_missing` / 清单身份篡改均具名拒且同入口恢复）
- **受影响 AutoUI 回归（per-plan affected cases only）**：`plan058_t04_arms` 6/6 PASS（`0.00s`）、`plan058_t04_av_chain` 5/5 PASS（`4.81s`）、`plan1103_a2r_asset` 2/2 PASS（`0.00s`）；`tools/prepare_sdk.py --verify-only` & `tools/verify_overlay.py` PASS；全量 AG suite 保持里程碑档 pending。

### 拟沉淀规范增量（SD-01 → `docs/specs/ace-migration/m2-age.md` §23，待 T-05 复审后 T-06 落主）

- 新增 `§23. Topdown 双端触碰路由（IF-TOPDOWN-TOUCH-ROUTE）与 A2R PNG/字符串资源准入（PLAN-1193）`，并在 §21 补充 `age.image2d.png.v1` 自 PLAN-1193 准入的交叉说明；写明正式 SHA、冻结端口与 `ac.host.table/6`、`checked_scene_instances`、32-credit 时序与粘性拒绝、TS/WEB `a2ts.age-gfx-unsupported` 边界、A2R `image2d.png` + `a2r.hook.result.v1` + 真实 GPU 宿主实证及向 UI-103 交付口径（不宣称替代 UI-103 自身 AG023 冷包与最终签发）。next: review (T-05)。

2026-12-03 | stage: review | plan_id: PLAN-1193 | plan_revision: r2 | review_scope: final | task_ids: T-05 | outcome: **pass（0 阻塞项，2 条非阻塞 P2 卫生注记）** | reviewer: 独立只读新上下文子代理 | reviewed_commits: `auto-lang` `3b8a8f7022459f4ebd1bd08616e9a2c091649d99`（base `b42d03503c`，worktree `D:/autostack/.wt/lang-1193/auto-lang` clean）、`auto-ui` `8fe11e0495255eff67626b94ba69662da0f003ae`（base `4c0864dcbb`，worktree `D:/autostack/.wt/lang-1193/auto-ui` clean，SDK overlay 675 base + 1927 overlay 锚定 `auto-lang 3b8a8f7022`） | `wt-guard.ps1`: 两工作树均 `clean` | 禁写检查: `.autoos/specs.json` 与 `docs/plans/attachments/` 均零触碰 | 独立复跑实测（全例 ≤10.000s、日常零 `rustc`、仅 dev/debug）：
- `auto-lang`: `acmod_plan1193_topdown_touch` 3/3 PASS（`0.610s` / `1.088s` / `0.500s`），`acmod_plan1189_topdown_png` 3/3 PASS（`0.403s` / `0.525s` / `0.514s`），`plan1193_a2r_topdown_png_and_touch` daily 3/3 PASS（`0.103s` / `0.093s` / `0.080s`），`plan1187_a2r_gfx_host` 4/4 PASS（`0.074s`–`0.093s`），`plan1193_a2r_topdown_png_and_touch --run-ignored only` 2/2 PASS（`0.344s` / `0.553s`），`ts_named_rejections` 3/3 PASS（`0.053s`–`0.057s`），`ace-av-core age_gfx::tests` 1/1 PASS（`0.010s`），`ace-native acmod_host::tests` 1/1 PASS（`0.010s`）。
- `auto-ui`: `plan1193_topdown_ac_a2r` daily 3/3 PASS（`0.047s` AC / `0.150s` A2R / `0.720s` A2R UI058 真实 wgpu GPU 宿主 `tick1=(4.133,0.000)` → `tick35=(8.600,0.000)` `gpu_sprite=[255, 230, 152, 255]`）；`prepare_sdk.py --verify-only` & `verify_overlay.py` PASS。
- 既有主线红核验：`cargo t ace-native` 的 23 红与 `KNOWN-DEBT-AND-RISKS.md` 的 `D-1190-01` / `D-1129-06` / `D-1142-05` 逐项吻合，相关文件未被 `b42d03503c..3b8a8f7022` 触及。
- 非阻塞 P2 注记（不阻断合入，不新立债务）：F-01（`auto-ui` `ac_asset.rs:1351-1398` 手动清 `graphics = None` 可改为 RAII 守卫）、F-02（`auto-lang` `a2x-rust/src/lower.rs:1515-1526` `a2x_age_host_call(...)` 报错早退时跳过 `temps_to_free`）。
- SD-01 核验：PASS（`m2-age.md` §21 交叉注记 + §23 全部与冻结代码和证据一致）。next: merge (T-06)。

2026-12-03 | stage: merge | key: `PLAN-1193:r2` | completion_kind: `delivered` | outcome: **pass（`prepared`/`landed`/`canonical_verified`/`archived`/`cleaned` 全部完成并验证）**
- **`prepared`**：`auto-lang` 自 `3b8a8f7022` 变基至主线 `9a144e2b81` 得代码提交 **`534855a9172edb6124428d7b83355481dcdd4d90`**（`git range-diff b42d03503c..3b8a8f7022 9a144e2b81..534855a917` 完全等价 `=`，全部受影响用例复跑 PASS：`ace-a2x-ts` 3/3 `0.072s`、`ace-a2x-rust` daily 7/7 `0.114s` + `--run-ignored only` 2/2 `0.553s`、`ace-native` `acmod_plan1193_topdown_touch`+`acmod_plan1189_topdown_png` 6/6 `1.016s`、`acmod_host` 1/1 `0.015s`、`ace-av-core` 1/1 `0.020s`）；在其上提交纯规范增量 SD-01 提交 **`7730ceb083bce6c947479fd31f1ef4d6ff71b73d`**（仅改 `docs/specs/ace-migration/m2-age.md`）。`auto-ui` 自 `8fe11e0495` 变基至主线 `253e117e6d`（`git range-diff` 完全等价 `=`）并刷新 `sdk/overlay/overlay.json` 锚定 `auto-lang 534855a917`（675 base + 1927 overlay，`prepare_sdk.py --verify-only` & `verify_overlay.py` PASS），重建 8 模块（`1.88s`）并复跑 3 个 daily 用例全 PASS（`1.10s`：`0.046s` AC / `0.146s` A2R / `0.876s` A2R UI058 GPU）得交付提交 **`d3f553c2ea77189c03149dada3146878b8a4f9aa`**。三工作树（`auto-lang`、`auto-ui`、`auto-down`）均经 `pwsh -NoProfile -File D:/autostack/wt-guard.ps1` 验 `clean`。
- **`landed`**：`auto-lang` `master` 经 `git merge --ff-only plan-1193-dev` 线性推进 `9a144e2b81..7730ceb083`（无 merge commit）；`auto-ui` `master` 经 `git merge --ff-only plan-1193-dev` 线性推进 `253e117e6d..d3f553c2ea`（无 merge commit）。
- **`canonical_verified`**：`docs/specs/ace-migration/m2-age.md` 已落主于 `7730ceb083`，内容 SHA-256 = `af7af2ab2286b2f4374e40c72e65f4ce8643e7923e74a17cf89188266a70c9ed`（§21 交叉注记 + §23）；零 `.autoos/specs.json` 或 `docs/plans/attachments/` 写入。
- **`archived`**：归档至 `docs/plans/archive/1193-age-topdown-dual-backend-prerequisites.md`（`status: archived`，所有 6 条 §4 相对链接均已实测可达；预清理归档提交 `45750a8673`）。
- **向 UI-103（`auto-ui/docs/plans/103-topdown2d-ac-a2r-wave-consumption.md`）正式移交清单**：
  - 正式 SHA：`auto-lang` 代码 **`534855a917`** / 规范 **`7730ceb083`**；`auto-ui` **`d3f553c2ea`**（SDK overlay 锚定 `auto-lang 534855a917`）。
  - 正式接口：`IF-TOPDOWN-TOUCH-ROUTE`（`instance.dispatch(row: i32, msg: str) -> i32`，`age.instance.dispatch.v1`，`CAP_AGE2D_SCENE`，`1` credit，`ac.host.table/6`，`checked_scene_instances`）、W-A2R `age.image2d.png.v1` + `a2r.hook.result.v1` + `AcAssetModule`/`A2rAssetModule` `Topdown` 公开入口。
  - 可复跑验证命令：`auto-lang` `cargo t ace-a2x`、`ACE_TEXT_RUNTIME_LIB=.../ac_text_runtime.lib cargo nextest run -p ace-native --test acmod_plan1193_topdown_touch`、`cargo nextest run -p ace-a2x-rust --test plan1193_a2r_topdown_png_and_touch`（加 `--run-ignored only` 跑显式 `rustc` 集成）、`cargo nextest run -p ace-a2x-ts --test ts_named_rejections`；`auto-ui` 显式预构建 `p1193_prepare_prebuilt_modules -- --ignored` + daily `cargo test --test plan1193_topdown_ac_a2r -- --test-threads=1`。
- **`cleaned`**：移除前再次对 `D:/autostack/.wt/lang-1193/{auto-lang,auto-ui,auto-down}` 逐一运行 `pwsh -NoProfile -File D:/autostack/wt-guard.ps1` 全部 `clean`；三工作树已移除、`auto-lang`/`auto-ui` `plan-1193-dev` 已用 `git branch -d` 删除、组目录 `D:/autostack/.wt/lang-1193` 已删；统一暂存目录 `D:/autostack/plan-artifacts/plan-1193/`（45 文件、7,317,625 字节）已整目录删除，无具名未决持有；全盘对账 `D:/autostack`、`D:/autostack/.wt`、`D:/autostack/plan-artifacts` 零遗留 `1193` 目录；`D:/autostack/plan-artifacts/.retention/policy.json` 已刷新为 `deleted-at-merge`。
- **部署新鲜度与批量回归门**：本次仅交付语言/驱动代码与调试测试门禁，未触动或重建任何发布态桌面二进制/Web bundle（按日常核验规约保持未刷新观察）；`1193 % 10 != 0` 且非具名里程碑收口，`cargo t all` 批量回归未到期（NOT_DUE）。

2026-12-03 | stage: goal | plan_id: PLAN-1193 | plan_revision: r2 | outcome: **pass（delivered & archived，6/6）** | delivered: `auto-lang` `534855a917`（代码）/ `7730ceb083`（SD-01），`auto-ui` `d3f553c2ea` | archive: `docs/plans/archive/1193-age-topdown-dual-backend-prerequisites.md` | next: none（交接至 UI-103 消费验收）。

## 10. 待澄清事项

1189 仍是 AC PNG 的独立生产者。UI-103 按自身合同进行阶段验收；1193 的生产阶段不等待 UI-103 的最终签发。
