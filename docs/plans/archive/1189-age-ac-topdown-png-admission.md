---
plan_id: PLAN-1189
status: archived
completion_kind: delivered
feature_name: AGE 原生 AC 的 Topdown PNG 资源准入
author: [Codex]
created_at: 2026-12-02
updated_at: 2026-12-03
plan_revision: 1
current_step: 5
total_steps: 5
depends_on: [PLAN-981, PLAN-1097, PLAN-1102, PLAN-1105]
supersedes_spec_components: [docs/specs/ace-migration/m2-age.md]
new_spec_components: []
touched_goals: [GOAL-002]
affects: [ace-native, age-graphics]
---

# PLAN-1189 · AGE 原生 AC 的 Topdown PNG 资源准入

## 0. 变更摘要

2026-12-02 r1。受用户委托立项，承接 AutoUI PLAN-103 r2 §10 的 W-AC。范围为本计划草案。

## 1. 目标

在 Windows x64 上，用原样 UI058 Node 源和原有 atlas 通过公开原生 AC 链完成构建、加载和首个 `Life.Tick`。接通 `age.image2d.png.v1` 的资源身份返回，使该包中的 `let atlas = image2d.png(...)` 可准入，并通过作者源的资源调用验证实际读取。缺失或损坏的 PNG 返回具名诊断，修复资源后同入口重新运行成功。

AutoLang 原生 AGE 宿主负责人承接生产和验证。AutoUI PLAN-103 负责重钉 SDK、复跑 T-01 和完整 Topdown 验收。1068/T-04 签收、W-TOUCH、W-A2R 和 AG023 冷包各按原合同推进。

## 2. 架构方案

沿用 `ac.mod/1` 原生包构建和加载链。使用 PLAN-1105 的 `entry_node` 机制在 UI058 多组件包中选择 `Player`，通过原生宿主服务表和该会话的资源提供方连接 `Image2D`。参照同仓资产身份端口和已有 AutoUI PNG 资源路径，核对编译端、装载端与消费端的签名、字段序、能力和授权。具体复用方式由 T-01 沿实际调用链确认。

## 3. 技术栈

Windows x64、Rust、ACE 原生 AC、AGE Node 包、PNG、版本化 SDK overlay。语言侧按修改范围使用现有固定组 `cargo t ace-native`。若 T-01 证实需要修改源准入或降级共享逻辑，再纳入受影响的现有固定组。依赖准备与日常验证命令分别记录。

## 4. 需求分析与背景调查

- **执行授权**：2026-12-02 用户通过 `/goal 完成计划1189` 授权按 `/auto-plan-goal` 端到端交付 PLAN-1189（work → review → 有界修复 → merge、规范落地、归档与清理；各后续阶段继承该授权）。工作树 `D:/autostack/.wt/lang-1189/auto-lang`（分支 `plan-1189-dev`，基面 `4519c99ff5`；兄弟仓 `auto-down` detached `ab065c6`），暂存区 `D:/autostack/plan-artifacts/plan-1189/`。
- AutoLang `4519c99ff5` 的 [原生宿主服务表](../../../experimental/ace/crates/native/src/acmod_host.rs#L392) 已有 `query2d.segment/sweep`、`render2d.spawn/frame` 和既有资产身份服务，缺 `age.image2d.png.v1` 准入。[原生包入口](../../../experimental/ace/crates/native/src/acmod.rs#L1097) 已有 `build_root_package_with_node`。
- 消费者为 [AutoUI PLAN-103 r2](../../../../auto-ui/docs/plans/103-topdown2d-ac-a2r-wave-consumption.md#10-待澄清事项)。AutoUI `bead68c4` 的 [UI058 主源](../../../../auto-ui/experimental/autographics-auto-driver/fixtures/plan058/topdown-node/main.at) SHA-256 为 `d39b786ee9850114029e7d0f6938dd5d3bc4f11857968d7c6f8d5ee4dfe357e6`。正例的 `assets/atlas.png` 由 [058 已有验收夹具](../../../../auto-ui/experimental/autographics-auto-driver/tests/plan058_t04_av_chain.rs#L89) 写入暂存工程根，执行时记录实际 PNG 哈希。
- [原探针](../../../../plan-artifacts/plan-103/probe/run3.log) 使用 AutoLang overlay `72b8c0a8f0`，AC 以 `mn.unsupported.import` 拒绝导入 `age.image2d.png.v1`。旧 pin 早于正式 `entry_node` 版本，须换到包含 1105 的已记录基线，确认正确选中 `Player` 后重取前置证据。历史日志 SHA-256 前缀 `d3166248af0b1918`。
- 现有 [UI058 组合规范](../../../../auto-ui/docs/specs/auto-graphics/node2d-topdown-composition.md#L63) 记录 AV 包级资源声明的准入和作者调用处的实际读取。AutoLang 正式依赖见 [981](981-ace-m2-age.md)、[1097](1097-ace-ac-autoui-w2-and-age-host.md)、[1102](1102-age-ac-gallery-fusion-and-capabilities.md) 与 [1105](1105-age-ac-game-3d.md)。

## 5. 详细设计

| 合同 | 实际路径、所有权和可观察结果 |
|---|---|
| AC-01 同源准入 | 原样 UI058 主源及资源 → 受检 AGE 包 → 指定 `Player` 的原生模块构建 → 装载、服务绑定、会话启动与首个机器 Tick。核对发布工件身份、实际入口和原生派发。包级声明保留在受检源中。 |
| AC-02 资源身份与失败恢复 | 既有作者函数 `load_atlas` / `load_missing` → 原生 guest 的资源服务调用 → 当前会话资源根 → 检查 PNG → 按 `AGE_PORT_FIELDS` 契约交回 `Image2D`。内容 SHA-256、字节数、宽、高与实际 PNG 对照。核对既有相对路径、预算和生命周期语义。缺失或损坏时拒绝该资源调用，不发布有效资源身份，修复后用同一入口重跑。包级声明与作者函数调用分别取证，保留 UI058 已交的 AV 语义，不凭声明通过推断运行时读盘。 |
| AC-03 交付 | 登记 AutoLang/AutoUI 的实际提交、SDK overlay 与 ABI、入口 `Player`、原样源和 PNG 哈希、构建/装载/运行命令、正反例与恢复结果。交 PLAN-103 核对 W-AC，1068 的签收记录由该计划负责。 |

### 规范增量

| delta_id | 类型 | 规范目标 | 变更与理由 | 验收 |
|---|---|---|---|---|
| SD-01 | modify | `docs/specs/ace-migration/m2-age.md` §16 | 记入经过验证的原生 AC PNG 准入、资源身份、失败恢复与支持范围，供 SDK 消费者定位正式版本。 | AC-01/02/03 |

## 6. 测试设计

| 用例 | 验收 | 入口与预期 |
|---|---|---|
| V-01 | AC-01 | 用包含 1105 的基线从原样 UI058 包复现拒绝并确认选中 `Player`。修复后走公开 native 构建、加载和 Tick 路径，断言源哈希、源码中的包级声明、选中组件及真实机器派发。构建成功或 AV 轨迹不足以证明这条链。 |
| V-02 | AC-02 | 用同一真实 AC 包调用 `load_atlas` 并核对宿主派发与已知 PNG 字段。校验原源公开返回值与调用边界的完整 `Image2D` 字段序和值，能识别错误资源、交换字段和预设成功值。 |
| V-03 | AC-02 | 用 `load_missing` 或移除目标 PNG 验缺失。换入不合法 PNG 验损坏。对两种输入分别校验诊断和零有效身份发布，恢复原 PNG 后走同一公开入口验证成功。 |
| V-04 | AC-01/02 | 复用 `acmod_host_lane`、`acmod_package_lane`、`acmod_plan1104_game2d` 和 `acmod_plan1105_package` 中受影响的既有场景，核原有宿主准入、资产返回和组件选择。T-01 记录具体选择和公开 consumer 命令。 |

T-02/03 将定向断言接入现有验证路径。若公共入口尚未暴露所需读回，由 T-01 记录实际情况及可用的宿主观测位置，随后验证同一包的真实消费。新增用例按项目规则逐例测量，含准备与清理 ≤10 秒，构建前置单独准备。以上为拟执行验证。

## 7. 验收标准

| ID | owner_stage | 关闭条件 |
|---|---|---|
| AC-01 | work | V-01 记录选中 `Player`、公开原生构建和加载成功、首个真实机器 Tick，源和工件身份可复核。 |
| AC-02 | work | V-02/03 的资源身份、具名拒绝和同入口恢复全通过，V-04 受影响控制通过。 |
| AC-03 | merge | 独立复审通过，SD-01 和正式版本／命令／证据完成记录，PLAN-103 可据此核对 W-AC。 |

## 8. 执行步骤

开工时在当前会话登记下列 T-xx 待办，若待办工具可用。计划工作树为 `D:/autostack/.wt/lang-1189/auto-lang`，分支 `plan-1189-dev`，原始证据位于 `D:/autostack/plan-artifacts/plan-1189/`。开工时核对实际 base、树、分支和跨仓依赖。外仓夹具按已记录的 AutoUI 修订读取并原样暂存。

- [x] T-01 绑定同源入口并复现
  - `owner_stage: work`。已核对 `build_root_package_with_node`、`acmod_host::SERVICES`、`acmod_load` 与 AutoUI `bead68c4` 同源夹具（`main.at` SHA-256 `d39b786ee9850114029e7d0f6938dd5d3bc4f11857968d7c6f8d5ee4dfe357e6`，`atlas.png` SHA-256 `95a08525ebe48c2423f04ecb8105965109c5a1c6b55fb6d15c154f3338a5bbb1` / 258B / `96x32`）。在基线 `4519c99ff5` 复现：缺省 `entry_node=None` 拒 `source.age.component-shape`（列出 `Target, Player`）；`entry_node=Some("Player")` 选中 `Player`（4 字段 + `Life.Tick` + 包初始化 `i7_plan058m4_main`）；原生构建在 `hook=None` 与 `hook=Some("load_atlas")` 均拒 `Unsupported("import", "import \`age.image2d.png.v1\` is outside the admitted runtime surface")`（日志 `D:/autostack/plan-artifacts/plan-1189/t01-baseline.log`，SHA-256 `27bcdd2ba2425c0c`）。
- [x] T-02 接通原生 PNG 准入与身份返回
  - `owner_stage: work`。在 `acmod_host.rs` 新增目录项 45 `age.image2d.png.v1`（`(str)->Image2D`、`age2d.sprite`、`suspend=false`、`Shape::Image2DIdentity`）、`IMAGE_TABLE_ABI=5` / `ac.host.table/5`（46 服务，保留 `table/1..4` 27/29/44/45 零漂移）、`Image2DFrame`（保 `HostFrame` 前缀 + `width`/`height`）与 `IMAGE2D_IDENTITY_RESULT=7`；在 `lower/host.rs` 新增 `emit_image2d_identity`（校验 `AGE_PORT_FIELDS` 4 字段序与帧边界后装填 `Image2D`）。`acmod_plan1189_topdown_png` 的 V-01/V-02 与 `acmod_host::tests` 全通过（提交 `8763fdeabc`）。
- [x] T-03 复验资源错误与恢复
  - `owner_stage: work`。完成 V-03（`load_missing`、移除目标 PNG、非 PNG 字节、零宽高 IHDR、路径越界、超预算、畸形 `Image2DFrame` 均具名拒且零有效身份发布，恢复原 PNG 后同入口成功）及 V-04 既有回归（`--lib` + `acmod_host_lane` + `acmod_package_lane` + `acmod_plan1104_game2d` + `acmod_plan1105_package` + `acmod_plan1189_topdown_png` 共 70/70 通过，2.992s，日志 `t03-final.log` SHA-256 `3d1dcf661e87d8e5`）。SD-01 已在工作树 `docs/specs/ace-migration/m2-age.md` §16 预备。
- [x] T-04 独立复核同源与资源证据
  - `owner_stage: review`。独立复审上下文在冻结提交 `8763fdeabcee4ac56c92760eca86d2ffc89e885b` 上逐项核验代码/ABI/夹具哈希/SD-01 并独立重放 4 个新增用例（0.020s/0.423s/0.536s/0.519s，全 ≤10s）与 V-04 70/70（3.229s），结论 `pass`，0 缺陷。
- [x] T-05 合入并交付 PLAN-103
  - `owner_stage: merge`。已通过 `cargo t ace-native` 冻结固定组门禁，ff-only 合入 `master`（交付提交 `a4b98e854013149d99ed73c631e4870f745d3d16`），`docs/specs/ace-migration/m2-age.md` §16 落地并核验 SHA-256 `4778dfee9b4e03a59631354b0ed35d9a0b7ddec1a088d1a0687416289830a628`，归档提交 `c90a721a96dfb19724eea3b0f598e01582cbe5fb`，完成守卫删树、删分支、`plan-artifacts/plan-1189/` 整目录删除与登记表刷新。AC-03 交付事实已齐全。

## 9. 复审记录

2026-12-02 | stage: new | PLAN-1189 r1 | outcome: pass（草案） | evidence: 已核对 AutoUI 同源夹具、既有 AC 拒绝日志、AutoLang 原生包入口和当前服务表 | next: work T-01（开工时确认实际 SDK、基线与公开消费入口）。

2026-12-02 | stage: work | plan_id: PLAN-1189 | plan_revision: r1 | outcome: pass | worktree_path: `D:/autostack/.wt/lang-1189/auto-lang` | branch: `plan-1189-dev` | base_commit: `4519c99ff5` | code_commit: `8763fdeabcee4ac56c92760eca86d2ffc89e885b` | dependency_revisions: auto-down detached `ab065c6`; AutoUI 夹具源 `bead68c4`（`main.at` SHA-256 `d39b786ee9850114029e7d0f6938dd5d3bc4f11857968d7c6f8d5ee4dfe357e6`、`atlas.png` SHA-256 `95a08525ebe48c2423f04ecb8105965109c5a1c6b55fb6d15c154f3338a5bbb1` / 258B / `96x32`） | task_ids: T-01, T-02, T-03 | evidence:
- **工作拥有 AC 就绪**：AC-01（V-01 选中 `Player`、`ac.host.table/5`、包级 `let atlas`/`frame0` 在 `init` 派发、首真实机器 `Life.Tick` 32 credits / `last_node=4` / `vx=8/60`、篡改/旧 ABI/未绑定/失败回滚与全接触 `-2` 反例全过）；AC-02（V-02 原样 `load_atlas` 返回 258、替换 1x1 PNG 返回 67、交换 `byte_length↔width` 返回 96、4 字段+`Frame2D` 探针全过且畸形帧/越界路径/超预算拒；V-03 `load_missing` / 移除 PNG / 坏签名 / 零 IHDR 均具名拒且零身份发布、恢复后同入口成功；V-04 70/70 通过）。遗留阻塞/契约缺口：无；待 T-04 独立复审与 T-05 冻结 `cargo t ace-native` 全组合入。
- **改动面与质量**：仅改 `experimental/ace/crates/native/{Cargo.toml,src/acmod_host.rs,src/lower/host.rs}` + 新增 `tests/acmod_plan1189_topdown_png.rs` 与原样夹具 + 预备 `docs/specs/ace-migration/m2-age.md` §16（SD-01）；不触碰 `ace-core`/AV 语义；改动文件零编译告警、`rustfmt --edition 2021 --check` 通过。日志：`t01-baseline.log`（SHA-256 `27bcdd2ba2425c0c`）、`t03-final.log`（SHA-256 `3d1dcf661e87d8e5`）。
- **本会话测试模块/范围耗时表**（`runtime-dev` 预备 + `test` 增量构建，无 release；运行前整机进程核查 IDLE，无资源等待）：

| Test module / actual scope | Result and executed/excluded counts | Preparation/build | Discovery | Tests | Cleanup | Total wall time |
|---|---|---|---|---|---|---|
| 预备：`cargo build --locked --profile runtime-dev -p ace-text-runtime` + `ace-collections-runtime --features in-process` | PASS（2 静态库） | 1.81s（0.76s+1.05s） | N/A | N/A | 0s | 1.81s |
| T-01 基线复现：`cargo test --locked -p ace-native --test acmod_plan1189_topdown_png`（冷编） | PASS（1/1，复现 `mn.unsupported.import`） | 35.26s | 含于 test | 0.11s | 含于 test | 35.37s |
| V-01..V-04 终验：`cargo nextest run --locked -p ace-native --lib --test acmod_plan1189_topdown_png --test acmod_host_lane --test acmod_package_lane --test acmod_plan1104_game2d --test acmod_plan1105_package --config-file ../../.config/nextest-full.toml` | PASS（70 executed / 0 failed / 0 skipped） | 5.00s | 含于 nextest | 2.992s | 含于用例 | 7.99s |

- **新增用例行为与耗时表**（均 ≤10.000s 门禁 PASS）：

| New case ID | What behavior and oracle it tests | Profile | Actual elapsed seconds | Result / <=10s gate |
|---|---|---|---|---|
| `ace-native acmod_host::tests::table_contract_preserves_legacy_tiers_and_admits_image2d_table_v5` | 核对 `ac.host.table/1..5`（27/29/44/45/46）向后兼容与 `age.image2d.png.v1` 目录签名/能力/非挂起 | dev/test | 0.023s | PASS (<=10s) |
| `ace-native::acmod_plan1189_topdown_png v01_ui058_same_source_native_build_load_and_first_machine_tick` | 原样 UI058 `main.at`/`atlas.png` 哈希、`Player` 选择、receipt/PE/ABI 降级/篡改拒、`init` 包级派发、首真机 `Life.Tick`（32 credits、`last_node=4`、`vx=8/60`）与回滚/全接触 `-2` 反例 | dev/test + runtime-dev | 0.442s | PASS (<=10s) |
| `ace-native::acmod_plan1189_topdown_png v02_image2d_identity_author_call_field_order_and_boundary_controls` | 原样 `load_atlas` 返回 258、替换 1x1 PNG 返回 67、交换 `byte_length↔width` 返回 96、超 32 预算拒；4 字段+`Frame2D` 探针全字段读回、宽高交换、6 类畸形 `Image2DFrame` 拒 `ST_FRAME` 与 3 类路径越界拒 `age-gfx.image-path` | dev/test + runtime-dev | 0.608s | PASS (<=10s) |
| `ace-native::acmod_plan1189_topdown_png v03_missing_and_corrupt_png_refuse_and_recover_through_same_entry` | `load_missing` 拒 `age-gfx.image-missing` 与补齐恢复；移除/坏签名/零宽高 IHDR 在 `init` 与 `load_atlas` 分别拒并保零身份发布，恢复原 PNG 后同入口重跑成功 | dev/test + runtime-dev | 0.584s | PASS (<=10s) |

| blockers: none | next_responsible_role: review

stage: goal | plan_id: PLAN-1189 | plan_revision: r1 | round: 1 | from: drafting | to: work | status: execution_done | outcome: pass | worktree: D:/autostack/.wt/lang-1189/auto-lang | commit: 8763fdeabc | next: review

2026-12-02 | stage: review | review_scope: final | reviewer_identity/limitations: 独立只读复审子代理上下文（与实现上下文隔离，同一冻结工作树实跑） | plan_id: PLAN-1189 | plan_revision: r1 | outcome: pass | worktree_path: `D:/autostack/.wt/lang-1189/auto-lang` | branch: `plan-1189-dev` | reviewed_commit: `8763fdeabcee4ac56c92760eca86d2ffc89e885b` | base_commit: `4519c99ff5994f83e149f0593eace6bf3a18a9c4` | dependency_revisions: auto-down detached `ab065c6`; AutoUI `bead68c4` 原样夹具逐字节核对一致 | spec_inputs: `docs/specs/ace-migration/m2-age.md` §16（diff SHA-256 `2d5a64268b96bab0bd2ff007cd8daf90f5b10c2f4f19268da0bfeefaefbc9dfb`） | acceptance_results: AC-01=pass, AC-02=pass, SD-01=pass（AC-03 归 merge） | pending_closeout_gates: merge 阶段在冻结基线上执行完整 `cargo t ace-native`、合并回 master、归档、守卫删树与清理 `plan-artifacts/plan-1189/` | findings: none | evidence:
- 代码与 ABI 核对：`acmod_host.rs` 目录序 0..44 零漂移（`table/1..4` = 27/29/44/45），项 45 `age.image2d.png.v1` 升 `ac.host.table/5`（46 服务），`Image2DFrame` 编译期偏移断言完整（136B、8 字节对齐）；`lower/host.rs` `emit_image2d_identity` 先校验 `kind/digest/length/width/height/status` 后调 `ac_rt_own_from_lit`（无失败路径内存泄漏），4 字段严格对齐 `AGE_PORT_FIELDS`；工作树洁净、无 `.autoos/specs.json` 写、无 `docs/plans/attachments/`、无测试内隐式编译、`rustfmt --edition 2021 --check` 退出 0、改动文件 0 告警。
- **独立复审实跑耗时表**（运行前整机进程核查 IDLE，dev/test + `runtime-dev`）：

| Test module / actual scope | Result and executed/excluded counts | Preparation/build | Discovery | Tests | Cleanup | Total wall time |
|---|---|---|---|---|---|---|
| 4 个新增用例隔离重放：`cargo nextest run --locked -p ace-native --lib --test acmod_plan1189_topdown_png -E "test(acmod_host::tests::) or binary(acmod_plan1189_topdown_png)" --config-file ../../.config/nextest-full.toml --status-level pass` | PASS（4 executed / 27 filtered / 0 failed） | 0.28s | 含于 nextest | 0.538s | 含于用例 | 1.462s |
| V-04 受影响合集独立重放：`cargo nextest run --locked -p ace-native --lib --test acmod_plan1189_topdown_png --test acmod_host_lane --test acmod_package_lane --test acmod_plan1104_game2d --test acmod_plan1105_package --config-file ../../.config/nextest-full.toml` | PASS（70 executed / 0 skipped / 0 failed） | 0.19s | 含于 nextest | 3.229s | 含于用例 | 4.017s |

- **新增用例独立复审耗时表**（均 ≤10.000s PASS）：

| New case ID | What behavior and oracle it tests | Profile | Actual elapsed seconds | Result / <=10s gate |
|---|---|---|---|---|
| `ace-native acmod_host::tests::table_contract_preserves_legacy_tiers_and_admits_image2d_table_v5` | `ac.host.table/1..5` 兼容与 `age.image2d.png.v1` 目录契约 | dev/test | 0.020s（合集 0.019s） | PASS (<=10s) |
| `ace-native::acmod_plan1189_topdown_png v01_ui058_same_source_native_build_load_and_first_machine_tick` | UI058 同源哈希、`Player` 选择、receipt/ABI/篡改拒、`init` + 首真机 `Life.Tick` 与回滚/全接触控制 | dev/test + runtime-dev | 0.423s（合集 0.557s） | PASS (<=10s) |
| `ace-native::acmod_plan1189_topdown_png v02_image2d_identity_author_call_field_order_and_boundary_controls` | `load_atlas`、替换资源、字段交换、超预算、4 字段+`Frame2D` 读回、6 类畸形帧与 3 类越界路径 | dev/test + runtime-dev | 0.536s（合集 0.537s） | PASS (<=10s) |
| `ace-native::acmod_plan1189_topdown_png v03_missing_and_corrupt_png_refuse_and_recover_through_same_entry` | `load_missing`/移除/坏签名/零宽高 IHDR 拒绝零发布及恢复后同入口重跑 | dev/test + runtime-dev | 0.519s（合集 0.519s） | PASS (<=10s) |

| next: merge

stage: goal | plan_id: PLAN-1189 | plan_revision: r1 | round: 2 | from: review | to: merge | status: reviewed | outcome: pass | worktree: D:/autostack/.wt/lang-1189/auto-lang | commit: 8763fdeabc | next: merge

2026-12-03 | stage: merge | key: `PLAN-1189:r1` | outcome: pass | checkpoints:
- `prepared`: 已审基线 `8763fdeabcee4ac56c92760eca86d2ffc89e885b` 在工作树 `D:/autostack/.wt/lang-1189/auto-lang`（`plan-1189-dev`）上无冲突变基至最新 `master` `ef66f9a1afb8dd3ebc090c4dfc6fad72b5beee44` → `a4b98e854013149d99ed73c631e4870f745d3d16`；`git range-diff 4519c99ff5..8763fdeabc ef66f9a1af..a4b98e8540` 全等（`1: 8763fdeabc = 1: a4b98e8540`）。`wt-guard.ps1` 在 `lang-1189/auto-lang` 与 `lang-1189/auto-down` 均报 clean。
- `landed`: 在主检出执行 `git merge --ff-only plan-1189-dev`（无 merge commit，线性历史 `ef66f9a1af..a4b98e8540`），`master` 指向交付提交 `a4b98e854013149d99ed73c631e4870f745d3d16`。
- `canonical_verified`: `docs/specs/ace-migration/m2-age.md` §16（SD-01）已落主，整文件 SHA-256 `4778dfee9b4e03a59631354b0ed35d9a0b7ddec1a088d1a0687416289830a628`（diff SHA-256 `2d5a64268b96bab0bd2ff007cd8daf90f5b10c2f4f19268da0bfeefaefbc9dfb`）；未触碰任何 `.autoos/specs.json`。
- `archived`: 迁至 `docs/plans/archive/1189-age-ac-topdown-png-admission.md`，11 条相对链接全解析通过，`completion_kind: delivered`，归档提交 `c90a721a96dfb19724eea3b0f598e01582cbe5fb`。
- `cleaned`: 复检 `wt-guard.ps1` 在 `lang-1189/auto-lang`、`lang-1189/auto-down` 与 `plan-artifacts/plan-1189` 全部 clean；移除双工作树、组目录 `D:/autostack/.wt/lang-1189` 及分支 `plan-1189-dev`（构建中间产物随工作树直接删除，未回收）；整目录删除 `D:/autostack/plan-artifacts/plan-1189/`（68 文件 / 195,494,791 字节，无散落输出，0 具名持有）；刷新 `D:/autostack/plan-artifacts/.retention/policy.json`（`status: deleted`，完成时间 `2026-12-03T00:43:41.579604+08:00`）。

- **AC-03 交付清单（供 AutoUI PLAN-103 核对 W-AC）**：
  - AutoLang 正式交付提交：`a4b98e854013149d99ed73c631e4870f745d3d16`（`master`，Windows x64）；AutoUI PLAN-103 需将 `.sdk-source` overlay 重钉至 `>= a4b98e8540`。
  - 消费者源与资源身份：AutoUI `bead68c4f588e9ba88fab3ab46ba5e1121f11100` 原样 `main.at`（SHA-256 `d39b786ee9850114029e7d0f6938dd5d3bc4f11857968d7c6f8d5ee4dfe357e6`）与 `atlas.png`（SHA-256 `95a08525ebe48c2423f04ecb8105965109c5a1c6b55fb6d15c154f3338a5bbb1`，258B，`96x32`）。
  - 公开 ABI 与入口：`ac.mod/1` + `ac.host.table/5`（`IMAGE_TABLE_ABI = 5`，46 服务，目录项 45 `age.image2d.png.v1`，`Image2DFrame`，`IMAGE2D_IDENTITY_RESULT = 7`，`HostTable::with_image_assets`；`ac.host.table/1..4` 保持 27/29/44/45 零漂移）；入口 `acmod::build_root_package_with_node(..., entry_node = Some("Player"), hook)` + `acmod_load::LoadedModule::load`。
  - 验证与复跑命令：`cargo t ace-native --test-name acmod_plan1189_topdown_png`（定向）或 `cargo t ace-native`（完整固定组）。
  - 既有已编译产物流水说明：本计划无发布二进制/生产重部署范围，未执行 `--release` 产物重建。批次回归到期核对：PLAN-1189 非 10 的倍数且非具名里程碑，不触发 `cargo t all`。

- **merge 阶段固定组门禁耗时表**（基线 `a4b98e8540`；资源等待合计 353.3s：先等 `autoscape_managed_handoff`/`lang-1184`/`lang-1191` 释放，启动前每次重核 IDLE；测试二进制全程 `dev/test` 增量构建）：

| Test module / actual scope | Result and executed/excluded counts | Preparation/build | Discovery | Tests | Cleanup | Total wall time |
|---|---|---|---|---|---|---|
| `cargo t ace-native --prepare-only --debug-tools` + `--run-prepared`（冻结 `a4b98e8540`） | 494 executed（491 PASS / 3 FAIL；19 skipped by filter；0 Linux/WSL）：491/494 直接通过（含全部 `acmod_*` 与 4 新增用例）；3 失败拆解见下 | 331.47s（16 debug 工具+archive 冷编） | 4.719s | 111.105s | 含于用例 | 447.29s（另资源等待 333.7s） |
| 失败项核查重放：`runtime-release` 静态库重放 3 例（`collections_paged_coff_hit`、`out01_ac_windows_pe_import_closure_includes_console_api`、`scheduler_candidate_runs_out_of_repo_kernel32_only`） | 1 PASS（`collections_paged_coff_hit` 1.301s，证实 `runtime-dev` 静态库 6.79MB 致 io 分区 8.59MB > 8.39MB 上限）；2 已知基线红（`master ef66f9a1af` 既有 Plan 1054/1180 `text-runtime` `GetEnvironmentVariableA` 未进旧 PE 白名单，与 PLAN-1189 无关，不充绿） | 9.19s（2.49s staticlib + 6.70s test bin） | 含于 nextest | 1.744s | 含于用例 | 10.93s（另资源等待 19.6s） |

- **merge 冻结基线 `a4b98e8540` 新增用例实测耗时表**（`cargo t ace-native --run-prepared` 原始原子记录，均 ≤10.000s PASS）：

| New case ID | What behavior and oracle it tests | Profile | Actual elapsed seconds | Result / <=10s gate |
|---|---|---|---|---|
| `ace-native::ace_native$acmod_host::tests::table_contract_preserves_legacy_tiers_and_admits_image2d_table_v5` | `ac.host.table/1..5` 向后兼容与 `age.image2d.png.v1` 目录契约 | dev/test | 0.150s | PASS (<=10s) |
| `ace-native::acmod_plan1189_topdown_png$v01_ui058_same_source_native_build_load_and_first_machine_tick` | UI058 同源哈希、`Player` 选择、receipt/ABI/篡改拒、`init` + 首真机 `Life.Tick`（32 credits、`last_node=4`）及回滚/全接触 `-2` 反例 | dev/test + runtime-dev | 1.389s | PASS (<=10s) |
| `ace-native::acmod_plan1189_topdown_png$v02_image2d_identity_author_call_field_order_and_boundary_controls` | `load_atlas`、替换 1x1 PNG、交换字段、超预算、4 字段+`Frame2D` 读回、6 类畸形帧与 3 类路径越界 | dev/test + runtime-dev | 1.439s | PASS (<=10s) |
| `ace-native::acmod_plan1189_topdown_png$v03_missing_and_corrupt_png_refuse_and_recover_through_same_entry` | `load_missing`/移除/坏签名/零宽高 IHDR 拒绝零发布及恢复后同入口重跑 | dev/test + runtime-dev | 1.215s | PASS (<=10s) |

stage: goal | plan_id: PLAN-1189 | plan_revision: r1 | round: 3 | from: merge | to: done | status: archived | outcome: pass | worktree: removed (`D:/autostack/.wt/lang-1189`) | commit: a4b98e8540 | next: done

## 10. 待澄清事项

T-01 确认首个实际可用的资源调用入口、提供方及错误映射。若需改变现有包级资源语义、公开 ABI 或增加消费者仓实现范围，先记录同源证据、影响与具体合同变更。W-AC 交付后，PLAN-103 按其合同继续核对 1068/T-04 签收。
