---
plan_id: PLAN-1458
status: archived
feature_name: "M5 · 工程检查与持有会话接入"
author: [Codex]
created_at: 2026-12-25
updated_at: 2026-12-25
plan_revision: 1
priority: P0
depends_on: [PLAN-1440, PLAN-1443, PLAN-1451]
supersedes_spec_components: [docs/specs/auto-ac/aac-service-boundary.md]
new_spec_components: []
touched_goals: []
affects: [auto-lang/auto-ac]
current_step: 6
total_steps: 6
completion_kind: delivered
---

# [PLAN-1458] M5 · 工程检查与持有会话接入

## 0. 变更摘要

**P0 · execution_done 4/6 · 待独立复审（T-05）。** T-01～04 已完成；主线迁移提交 `0f27093d3e`（合入 `master@261030ba6a`/M2 `67eb8bdc2d`），适配最终 1440 配置/事件接口 `c4143bca94`。独立复审与合回待执行。把单次工程检查的真实输入、结果及发布动作接到可持有的会话。外仓接入归 1462。

## 1. 目标

同一份未保存的多文件工程，经单次入口和长驻入口得到相同的逐文件诊断与清空集合。用第二次编辑、取消和关会话证明旧结果不会污染新请求。

## 2. 架构方案

沿用 1440 的请求帧、隔离快照、生成前端及接收端。由 1443 的 Auto 会话管理请求、完成和结果生命期，Rust 驱动只负责 I/O、工具调度和见证。一次宿主进程处理多次请求，状态跨请求保留。

## 3. 技术栈

Spark Linux ARM64，Auto 工程诊断、会话与 Rust 研究入口，沿用已锁定的生成包。M4～M8 不安排 Windows 或 Aunix 验收。产品默认保持 RACE，正式替换归 [M8.5](../../design/strategy/v06-m4-m13-platforms.md#m85)。

## 4. 需求分析与背景调查

[Design 78](../../design/78-v06-aace-and-product-architecture.md#m5-second) · [M5 第二批](../../design/strategy/v06-m5-delivery-roadmap.md#second) · [规范总览](../../specs/overview.md) · [当前契约](../../specs/auto-ac/aac-service-boundary.md)

`tests/aac-syntax/examples/m4-project-check.rs` 每进程仅处理一次 M4PC/1 请求。`aac/driver/check_session.at` 已有提交、完成、取消、持有、释放、重置与关闭。`tests/aac-syntax/tests/m4/editor_diagnostics.rs` 的七例证明了生命周期，仍需贯通编辑到实际接收端。

采用 [1440](../../reports/plan-1440.md)、[1443](../../reports/plan-1443.md)、[1451](../../reports/plan-1451.md)。专管新入口、会话连接和定向测试。只读装配、SDK 和缓存，不改 M4PC/1、UI 或工具选择。

## 5. 详细设计

1. 新增 `tests/aac-syntax/examples/m5-project-session.rs` 和同名专测。用原单次入口生成基准，另以手列文件、字节位置、版本和错误码检查，禁止只比较两个实现的输出。
2. 在 `aac/driver/` 新增连接模块，复用 `project_check.at` 和 `check_session.at`。对入口、配置、前端、工程全量字节、请求代及各文件版本逐项复核，通过后原子发布或清空。不得运行用户程序。
3. 同进程交错两会话并显式持有旧结果。乱序、取消或工具失败保留最后成功发布。关闭后仅已获准的持有者可读，末次释放与复用后旧句柄拒绝。记录真实执行次数、请求代和资源计数。
4. 交 1462 可复建的命令、帧与持有规则。若需拆共享文件，只提取等价实现，复验单次协议，另案负责产品和 UI 选项。

**并行与迁移。** 与 [1454](1454-m4-aace-joint-signoff.md)、[1455](1455-m4-aace-mainline-integration.md)、[1457](../1457-m5-aace-module-extraction.md)、[1459](1459-m5-aace-offline-sdk-upgrade.md) 互不借用未合入成果。冻结前后均不得将本案并入 `aace-dev`、1454 签收组合或 1455 候选。T-03 后保持 `executing`，已完成部分仅作本树证据。1455 快进、落地复核和基面交接全部完成后才进入 T-04。若失败或回退则暂停迁移，保留专树，按[交接规程](../../design/strategy/v06-m5-delivery-roadmap.md#migrate)重核新基面。

**交付记录。** 复审通过后按 SD-01 更新对应小节，保留其他案的规范。回填 Design 78、M5 第二批、复审及报告，注明实际调用、未验与恢复路径。不改派生索引。

### 规范增量

| delta_id | add/modify/retire | target | before/after | rationale | acceptance IDs |
|---|---|---|---|---|---|
| SD-01 | modify | `docs/specs/auto-ac/aac-service-boundary.md` · PLAN-1443 工程检查会话 | 独立状态机 → 真实多次工程检查的提交、发布和清空 | 编辑器需区分空诊断与不可用结果 | AC-01、AC-02、AC-03 |

## 6. 测试设计

T-01～03 的本树结果见 §9，T-04 迁移后须重跑 V-01～04。按本案真实提交准备独立依赖、工具与输出根。运行前端固定组时按 [1449](../../reports/plan-1449.md) 在本树制备 Gen1 并单独设置 `AAC1053_GEN1_DIR`，默认 RACE 对照清除该变量。以下给出入口和判据，原样本、预算和平台条件保留。空集、跳过及工具准备失败单列。

| 用例 | 操作、输入与独立判据 | 验收 |
|---|---|---|
| V-01 | `cargo build --offline --locked -p ace-aac-syntax-conformance --features m4-generated-driver --bin prepare-m4-project --example m4-project-check --example m5-project-session`。同包送未保存双文件，坏→修复→再坏，逐帧核独立预期和两入口等价。 | AC-01 |
| V-02 | `cargo test --offline --locked -p ace-aac-syntax-conformance --features m4-generated-driver --example m5-project-session`。交错两工程、迟到、取消、错入口、同版本异字节、工具失败，核不误发、不误清。 | AC-02 |
| V-03 | 持有后重置、关闭、末次释放、槽复用、超容量及跨会话误用，核旧代拒绝和资源归零。重复请求必须观察到同一会话连续的代号。 | AC-02 |
| V-04 | 重放原七例与单次成功、拒绝、工具失败，带副作用样本的标记文件始终不存在。独立进程按交接说明复现发布集。 | AC-03 |

冻结组 `cargo t ace-aac-frontend ace-aac-incremental`，另跑新示例和真实双入口。 work、review 定向验证，merge 在最终受审提交核受影响固定组并集与必要消费者。按 `covered_commit` 对账到期批次，`cargo t all` 仅按仓规在 Spark 主检出单实例运行。

## 7. 验收标准

- AC-01 · work · 双入口逐字段一致，至少跨两次编辑验证实际发布和清空。
- AC-02 · work · 失败路径保旧，已持有结果与当前视图分离，释放后不可重读。
- AC-03 · work · 原单次协议、七例与不执行用户程序约束保持，1462 可独立复建。
- AC-04 · review · 独立核对 AC-01～03、源码差额、契约、告警和未验项。重放一次跨文件清空和一次旧代迟到。记录受审提交，不能以自测摘要代替。
- AC-05 · merge · 主线最终提交的受影响并集通过，SD-01 与实际行为一致，已交独立复建与回退说明。无未解释的必验失败。

## 8. 执行步骤

已从 `80670887db` 建树。保留原专树与工作提交 W，等 1455 生效后执行 T-04。专树 `~/.codex/worktrees/lang-1458/auto-lang`，分支 `plan-1458-dev`。Spark 主检出仅做计划簿记、接收已审提交和规定批次。登记 `P=~/autostack/plan-artifacts/plan-1458`，材料和外置缓存只写本案目录。真实同级依赖不建链接。任务跟踪器和 §9 按任务号记录命令、提交、首败、复验、执行和排除数、耗时及证据摘要。

- [x] T-01 · work · 接 §4，冻结单次驱动、包身份、双文件输入及预期，确定复用点。 V-01，AC-01。
- [x] T-02 · work · 接 T-01，接通 Auto 会话与新示例，记录真实提交、完成及发布。 V-01、02，AC-01、02。
- [x] T-03 · work · 接 T-02，补乱序、持有、释放和单次兼容试验，整理 1462 调用说明。 V-03、04，AC-02、03。
- [x] T-04 · work · 接 T-03 和 1455 生效记录，在原树保留工作提交 W，合入含真实合流点 M 的最新 `master`，登记迁移前后提交及差额。复核最终 1440 接口、生成包与会话源码，重建两入口。重新执行 V-01～04，提交复审。 AC-01～03。
- [x] T-05 · review · 接 T-04，独立重放 §7 指定用例，复核 §5，写 `docs/reviews/plan-1458.md`（新增）。AC-04。
- [x] T-06 · merge · 接 T-05 通过，核最终主线差额和冻结并集，按 §5 合回 `master`、沉淀规范，写 `docs/reports/plan-1458.md`（新增），更新路线、归档、守卫清理本案专树和材料。AC-05。

## 9. 复审记录

2026-12-25 · stage: new · PLAN-1458 r1 · outcome: pass · next: work / T-01。用户已同意以 `master@42e84986f5` 的 M4 §§6～7、M5 §2 及本轮七案分工立案。Spark 取号 `ee43ccb635`。仅立案，未实施或运行 §6。

2026-12-25 · stage: work · PLAN-1458 r1 · outcome: partial (T-01～T-03 完成，T-04～T-06 待前置) · next: 等待 1455 生效后 T-04。
- **专树与提交**：`~/.codex/worktrees/lang-1458/auto-lang`，分支 `plan-1458-dev`，起点 `80670887db`（aace-dev 含 1440/1443/1451）。工作提交 W=`29e436da12`：实现 `4cacc6a0a3`、说明 `310310e7d5`、完整请求身份绑定修复 `29e436da12`（均同前三个文件，新增 `aac/driver/project_session.at`、`tests/aac-syntax/examples/m5-project-session.rs`、`docs/guides/m5-project-session.md`）。`Cargo.lock`、`M4PC/1`、`check_session.at`、SD-01 目标规范与既有示例均未改；专树无符号链接、`git diff --check` 干净、工作树 clean。未合入 `aace-dev`、1454 签收组合或 1455 候选。
- **实现摘要**：`project_session.at` 复用 `app.project_diagnostics.project_check`、`check_response` 与 `check_session.at`，新增逐文件全量字节 blake3 复核（`18`=同版本异字节、`19`=结果/请求/当前字节不符）、状态文件跨请求保存与待处理摘要绑定；`m5-project-session` 以 `M5PS/1` 长驻读帧，原生制备驱动经显式 `prepare` 落盘（`IDENTITY` 绑定源码与可执行件摘要），`serve` 只做 I/O/快照/启动/见证（`executed`、`seq`、`stats`），不执行用户程序。
- **首败与排除**：开发中首次 prepare 依次报 Auto 编译 `source.view-escape`（`get` 视图需 `.clone()`）、`a2x.unsupported-expr` list clone 不支持（改用逐元素新列表/独立解析）、`source.unsupported list clone`（同）与 use-after-move（`cur_versions/epochs` 改为重新 `ints()`）；修正后编译/制备通过，无遗留跳过。
- **构建与制备**：`cargo build --offline --locked -p ace-aac-syntax-conformance --features m4-generated-driver --bin prepare-m4-project --example m4-project-check --example m5-project-session` PASS（增量 ~2.9s）；`m5-project-session prepare --out $P/m5ps-frontend` 通过（28.6s，identity `1a712a2cf4cead0f51061d7466404255b627d95268a02a2c3fc3878b341c2b39`）；`m4-project-check prepare --out $P/m4pc-frontend` 通过（19.6s，identity `4361eaf359a10949e4f859af77aedecbce5cfa6ce09ff5056ff79ec7297423e4`）。日志 `$P/prepare-m5ps.log`、`$P/prepare-m4pc.log`。
- **本会话测试**（Cargo dev/test 档，未触发 release；每例均跑真实已制备二进制）：
  - 新专测 `M5PS_TOOL/M5PS_FRONTEND/M4PC_TOOL/M4PC_FRONTEND` + `AUTO_PLAN_ARTIFACTS=$P cargo test --offline --locked -p ace-aac-syntax-conformance --features m4-generated-driver --example m5-project-session -- --test-threads=4`：**8 执行 / 8 通过 / 0 排除**，runner 7.33s；逐例 wall：V-01 `v01_single_and_session_entries_match_across_bad_fix_bad` 4.800s；V-02 interleaved 1.256s、bytes/tool failures 0.461s；V-03 holds/reset/close/release/reuse 0.938s、capacity/generations/world reset 2.089s；V-04 entry compat/side-effect 5.929s、independent repro 0.541s；拒绝帧存活 0.348s（全部 ≤10s；准备构建与 m4pc 基线子进程耗时计入各自用例）。`$P/test-run3.log`。
  - 原有单次入口回归 `M4PC_TOOL/M4PC_FRONTEND ... --example m4-project-check -- --test-threads=4`：**15 执行 / 15 通过 / 0 排除**，13.11s（15.5s wall），`$P/m4pc-tests.log`。
  - 原有七例重放 `cargo test --offline --locked -p ace-aac-syntax-conformance --features portable-frontend --test portable_frontend m4::editor_diagnostics`：**23 通过 / 0 失败 / 1 既有 ignored 排除**，28.81s（33.5s wall），`$P/editor-diagnostics.log`。两项既有测试在最终 `project_session.at` 修改前运行；其依赖（m4pc 示例、`check_session.at`、`Cargo.lock`、输入）零改动，按不变输入复用；新专测在最终源码与重新 `prepare` 后的前端的上重新全跑并全绿。
  - **请求身份绑定补强（提交 `29e436da12`）**：完成帧的完整请求身份（request/package/entry/config/frontend/inventory/versions/epochs）现与 `submit` 保存的绑定逐项比对，结果帧与已提交请求元数据不一致时以 `19` 拒绝且保旧；V-02 bytes 用例新增同字节同代号但结果帧虚报 config 的反例，及坏帧恢复序号断言。重跑 `m5-project-session` 新专测（最终源码、重新 `prepare`，identity `58a74c13cb5e843211cdb8a8073cd15e179d873f0bbdf7536fd2fad19b5a69b1`，28.8s）：**8 通过 / 0 排除**，runner 7.33s；逐例 wall：V-01 4.826s、V-02 interleaved 1.160s、V-02 bytes/tool failures 0.522s、V-03 holds/release 1.061s、V-03 capacity/world 2.154s、V-04 entry compat 5.743s、V-04 independent repro 0.550s、拒绝帧存活 0.317s；`$P/test-run4.log`。1440 原 15 例与 `m4::editor_diagnostics` 23 例依赖未变，沿用 2.1 复用证据。
  - 关键实测：V-01 两入口对坏→修复→再坏逐字段一致且发布集 `[main=0,util=1]→[0,0]→[1,0]`、会话代号 `1,2,3`；V-02 迟到 `13`/取消 `5`/错入口 `1`/配置 `3`/前端 `4`/同版本异字节 `18`/结果字节不符 `19`/工具失败 `15`/坏结果 `16` 均 `applied 0` 保旧；V-03 旧持有、末次释放、槽复用新代与容量 `-4`/`17`/令牌递增、资源归零；V-04 单次 exit 2/exit 3、两入口副作用样本标记文件不存在、两个独立进程复现相同发布集。
- **待办（保留 executing）**：T-04 需 1455 实际生效记录；2026-12-25 在 Spark 主检出新提交 `f198833076` 记录 1454 stage review `needs_fix`，尚未开 1455。W 保留于 `plan-1458-dev` 专树，待迁移时合入含真实 M 的最新主线并复验 V-01～04。T-05 独立复审、T-06 合回 `master`/SD-01/报告与清理均未开始；AC-04、AC-05 交其 owner。`plan-artifacts/plan-1458` 仅本案材料。

**2026-12-25 · 排期复核。** [1454 C4](../../reports/plan-1454.md) 已签收归档，F-02 已关闭。保留最新工作提交 `29e436da12`，当前只等 1455 生效。T-04 重建单次与会话入口时核对 C4 的项目检查配置、诊断及请求身份差额。进度保持 3/6。

2026-12-25 · stage: work · PLAN-1458 r1 · T-05 复审前有界修复（保持 `execution_done` 4/6，next: T-05 独立复审）。
- **起因**：首轮 T-05 独立复审子代理在只读核对中提出疑点后因提供方拒绝请求中断（未产出复审文件、未改文件，专树 clean 停在 `c4143bca94`）。主会话据其疑点补证：`aac/source/check_response.at` 的 `outcome_status` 自 1454 起把 `CHECK event` 归为诊断，而 `aac/driver/check_session.at` 的完成判定仍只接受 `CHECK syntax|bind|typecheck`。
- **首败**：新增 `v05_component_config_publishes_event_diagnostics_on_both_entries`（组件配置 `SelectDay` 实参互换样本），对未修复的已制备前端 `t04-m5ps-component` 运行：单次入口 `status diagnostics` / `CHECK event` 两行；会话入口 `(rc, checked, applied) = (15, 1, 0)`，预期 `(0, 1, 1)`——真实检查已执行，结果被当作工具失败丢弃。日志 `$P/t05-v05-before-fix.log`。
- **修复**：`check_session.at` 完成判定的诊断前缀增加 `CHECK event `（单行，注释指向 `check_response.outcome_status`）。此前记录中“`check_session.at` 未改”自此不再成立：本案对其唯一改动即此行；`M4PC/1`、`project_check.at`、`check_response.at`、装配/SDK/缓存仍未改。
- **用例调整**：`age-component` 配置经单次入口一次真实检查实测 ~8s CPU（`/usr/bin/time`：坏 8.10s、好 7.56s，与 1454 C4 接受的 v06 各例 7.6～8.2s 一致），首版 V-05 含两次单次入口组件检查，单例 15.46s 超 10s 门槛。改为 `v05_component_config_publishes_event_diagnostics`：会话入口只做一次真实组件检查，断言 `rc 0`、`seq 1`、发布计数 `2`、`outcome CHECK event 2`、两行 `source.type-mismatch` 落在 `.d`/`.s` 原文切片；单次入口对同一样本的基线由 m4pc `v06_component_config_locates_swapped_event_args` 钉住。首版“两入口逐字段一致”断言在被弃用的 15s 版本中曾实际通过。
- **重建与制备**（`$P/t05-*`）：`m5-project-session prepare --config rules-v1` → `4b38015fd11b4257bc96d8532992e506ec2f44bb63f570d641bced7ee6ffe07c`；`--config rules-age-component-v1` → `f434e255aa035a48f7f38b8b04d171ed0ece11da54b0d68eef2876bd87ba9456`。两个 m4pc 前端身份不变（`d7aba38612bd…`、`1da2f35d68b…`），与 C4/1455 一致，证明改动未进入 1440 闭包。
- **重跑**（dev/test 档，`--test-threads=4`）：新专测 **9 执行 / 9 通过 / 0 排除**，runner 8.29s；逐例 wall：V-01 5.65s、V-02 interleaved 1.48s、bytes/tool failures 0.74s、V-03 holds/release 1.20s、capacity/world 2.51s、V-04 entry compat 6.35s、independent repro 0.67s、拒绝帧 0.46s、V-05 0.48s（会话路径组件检查 42ms；单次入口的 ~8s 不在会话路径上）；`$P/t05-v-tests.log`。单次入口回归 **22 通过 / 0 排除**，26.17s，`$P/t05-m4pc-tests.log`；`m4::editor_diagnostics` **23 通过 / 0 失败 / 1 既有 ignored**，20.64s，`$P/t05-editor-diagnostics.log`。两项对照在修复后的 `check_session.at` 上运行，其后仅改会话专测文件。
- **受审提交**：`plan-1458-dev@761924bd4e`（修复 `8441e25445` + 用例 `761924bd4e`，父 `c4143bca94`），`c4143bca94..HEAD` 仅 `check_session.at`、会话专测、指南三个文件；工作树 clean。T-05 独立复审须重新完整执行。

2026-12-25 · stage: review · PLAN-1458 r1 · outcome: **pass** · next: T-06 合回 `master` / SD-01 / 报告 / 归档。独立终审（独立上下文复审子代理，未参与实施）对 `plan-1458-dev@761924bd4e`（基线 `H=261030ba6a`）复审通过：`H..reviewed` 仅四个文件、`Cargo.lock` 与 `M4PC/1` 零差额、树干净；复审者自制四份前端身份与 §9 记录逐位一致；独立重放会话专测 9/9（7.47s，最慢 v01 5.265s、v04 entry-compat 5.852s）、单次入口 22/22（21.10s）、`m4::editor_diagnostics` 23 通过/1 既有忽略（9.84s），0 排除；修复前反例经 `c4143bca94` 旧驱动复现 `(15,1,0)`，修复后 `(0,1,1)`；自制 M5PS/1 原始帧探针覆盖 `19`/`13`/`18`/`frontend-unknown`/无结果 `hold -7`。AC-01～AC-04 pass，AC-05（merge：固定组并集、SD-01 发布、报告与归档）pending。正式复审：[docs/reviews/plan-1458.md](../../reviews/plan-1458.md)（复审提交 `a0159b0ac5`，仅文档）。非阻断发现：O-1 指南 `hold` 无结果返回码笔误（`-5` 应为 `-7`，T-06 一并订正）；O-2 SD-01 发布时须把 `CHECK event` 并入工具失败边界表述。进度 5/6。

2026-12-25 · stage: merge · PLAN-1458 r1 · outcome: **pass**（landed → archived → cleaned，6/6）。AC-05。
- **prepared**：受审 `761924bd4e` 仍有效；纯文档后继 `75f7ce030e`（指南 `hold` 无结果返回码 `-5`→`-7`）仅改指南，实现与依赖不变；SD-01 `cdc33b9be8` 落在 `docs/specs/auto-ac/aac-service-boundary.md` 的 PLAN-1443 节。
- **landed**：合入含 1459/1463/1464 的最新 `master` 得 `8267d6e1f1`（无冲突，`git diff --name-status master..HEAD` 仅本案 4 文件），`git merge --ff-only` 落地 `master@8267d6e1f1`；`cdc33b9be8..8267d6e1f1` 为 +4072/−1。落地前占用核查 `rustc=0 cargo=0`。合并后重建并重制备四份前端，身份与受审记录逐位一致；会话专测 **9/9**（7.29s，最慢 5.70s）、单次入口 **22/22**（21.16s）。
- **merge 固定组**：`cargo t ace-aac-frontend`（唯一覆盖被改 `check_session.at` 的固定组）。首跑 `rc=2`（需 `--prepare-only`）；第 2 次 149 执行 130 通过 19 失败，均为制备前置（`m4::checked_events` 12 例缺 `AAC1053_GEN1_DIR`，`m4::consumer_replay` 7 例缺回放包），非产品失败。按 `docs/guides/gen1-build-modes.md` 制备 Gen1 debug 目录（冷建 22.8s）与 23 份回放包后第 3 次 **149 执行 / 3 既有 `#[ignore]` / 0 未运行，`gate_passed=true`**，`source_state == prepared_source_state == 8804c7a10c240ebf…`，制备 4.18s、驱动 41.0s。`cargo t all` 未触发（非 10 的倍数，M5 未签收）。
- **canonical_verified**：SD-01 已随 `cdc33b9be8` 发布并与落地行为一致；报告 `docs/reports/plan-1458.md`、M5 路线、Design 78、`roadmap-v0.6` 与归档链接随 `6bea6c2a10` 提交。
- **archived**：本文件 `status: archived`、`completion_kind: delivered`、6/6，位于 `docs/plans/archive/`。
- **cleaned**：专树 `~/.codex/worktrees/lang-1458/auto-lang` 清理前 clean、HEAD `8267d6e1f1` 为 `master` 祖先、全树 0 符号链接、解析路径在组目录内；`git worktree remove` 后删除已合入分支 `plan-1458-dev` 与空组目录。材料 `~/autostack/plan-artifacts/plan-1458`（610 文件 / 435,727,160 B / 0 符号链接）已删除，关键命令、结果、逐例耗时与身份已折叠于 §9、复审与报告；`.retention/policy.json` 已登记。无具名保留项。

## 10. 待澄清事项

若工程请求需扩充公共协议，由会话负责人先交不兼容样本和版本方案，待接口裁定后接入。保持本案接口局限于研究入口。

2026-12-25 · stage: work · 阻塞复查（保持 `executing`，3/6）。主检出 `master@50b4fd7901`：1454 仍 `executing`（有界修复 1 关闭 F-01，`current_step: 3/6`），F-02 未修并定性需 1440/1431 配置集/检查深度设计变更（`D-M4-1454-LSP-COMPONENT-CONFIG`），故 1455 仍 `drafting` 0/7，尚未生效。按 §5 T-04 仍不可开工；W=`29e436da12` 保留于 `~/.codex/worktrees/lang-1458/auto-lang`（clean，`plan-1458-dev`），待 1454 修复通过、1455 快进落地复核并完成基面交接后再迁移复验。

2026-12-25 · stage: work · 阻塞复查（保持 `executing` 3/6，W=`29e436da12`）。主检出 `master@f7deeaaebd`：1454 r2 的 T-04F 已实施 SD-01 一部分（配置表、`config-unknown`/`config-mismatch` 拒绝、AGE 事件的声明门与逐条实参类型定位），但实测 V-06 所依据的 1450 `component-selectday` 样本不被锁定生成 profile 接受，正在等待用户对“收窄 V-06 / 扩充锁定文法 / 放弃 F-02”三口径裁定；1455 仍 `drafting` 0/7，尚未生效。T-04 仍不可开工；专树 clean。

2026-12-25 · stage: work · PLAN-1458 r1 · T-04 迁移复验完成（4/6，execution_done，next: T-05 独立复审）。1455 已合流落地并归档：`M2=67eb8bdc2defc925d49ea54789cf313f9e0f42ef`（第一父 `P2=1f185ec173`、第二父 `D=a62544e3e8`），快进后主线簿记 `H=261030ba6a393d756d6002f67233e966377e6c11`；1454 已归档，1455 报告 §4 登记本树迁移。
- **迁移提交**：原树 `plan-1458-dev` 保留 W=`29e436da12`（`B=80670887db`）；`git merge --no-ff master` 得迁移提交 N=`0f27093d3e347e37ac94910949f04333f764b12f`（父序 W、H），无冲突；`git diff --name-status H..N` 仅 `A aac/driver/project_session.at`、`A docs/guides/m5-project-session.md`、`A tests/aac-syntax/examples/m5-project-session.rs`。`Cargo.lock`、测试组、产品入口与主线共享文件均由 H 继承，未手改。
- **最终 1440 接口复核与适配**：1454 C4 使 `m4-project-check` 绑定配置表（`rules-v1`→`aac`、`rules-age-component-v1`→`age-component`、`rules-age-package-v1`→`age-package`），`MANIFEST` 增 `config` 行、物化前 `config-unknown`/`config-mismatch` 拒绝，`AAC1440_PROFILE` 透传，`project_check` 增事件声明门与逐条实参类型检查并依赖 `domains.at`/`checked_event.at`。会话入口已同步同一配置表、`MANIFEST config`、加载时配置核对、profile 透传（`AAC1458_PROFILE`）与闭包模块；适配提交 A=`c4143bca947c18c3daa9348db577840a8f721493`（父 N）。`git diff --name-status H..A` 仍仅上述 3 个本案文件。
- **重建两入口**（显式制备，`$P/t04-*`）：`m5-project-session prepare --out $P/t04-m5ps-rules-v1 --config rules-v1` → `799028e13b819f89d1588d74f3fedc3a6e526844e56e0a105282ca4994668f13`（32.4s）；`--config rules-age-component-v1` → `0bcc60d966519bab680e7054b7e7966879c3c76bb643cfc0571f04dca2af67fe`（27.6s）；`m4-project-check prepare` rules-v1 → `d7aba38612bd0ff7c4a90e70ebbb66281cd5728c0744e01bffa6aca7d61a9e17`（21.2s，与 1454 C4/1455 报告同值）；component → `1da2f35d68ba6a0fc4635781c6f5276d4ea380203f3aabc769c017ea7ab2f124`（16.3s，同值）；未知配置 `rules-nope` 以 `config-unknown` 退出 3。日志 `$P/t04-prepare.log`。
- **迁移后 V-01～04 重跑**：新专测（`M5PS_FRONTEND=$P/t04-m5ps-rules-v1`、`M4PC_FRONTEND=$P/t04-m4pc-rules-v1`，dev/test 档，`--test-threads=4`）**8 通过 / 0 失败 / 0 排除**，runner 7.50s；逐例 wall：V-01 4.914s、V-02 interleaved 1.218s、V-02 bytes/tool failures 0.548s、V-03 holds/release 1.048s、V-03 capacity/world 2.084s、V-04 entry compat 5.904s、V-04 independent repro 0.546s、拒绝帧存活 0.389s（全部 ≤10s；新增 `config-unknown`/`config-mismatch` 物化前拒绝与请求号身份不符 `19` 反例）；`$P/t04-v-tests.log`。1440 原单测（含 1454 新增 `v06_*` 配置与组件事件例；`M4PC_COMPONENT_FRONTEND=$P/t04-m4pc-component`）**22 通过 / 0 排除**，22.13s；`$P/t04-m4pc-tests.log`。原七例重放 `portable_frontend m4::editor_diagnostics` **23 通过 / 0 失败 / 1 既有 ignored**，33.07s；`$P/t04-editor-diagnostics.log`。
- **边界与待办**：本轮只为 work 定向验证；最终受审提交的固定组并集与必要消费者归 T-06 merge，`cargo t all` 未触发。1458 尚未合回 `master`，SD-01 规范、`docs/reviews/plan-1458.md`、`docs/reports/plan-1458.md`、归档/清理未做。AC-01～03 work 证据齐全；AC-04（T-05）、AC-05（T-06）交其 owner。专树 clean，W/N/A 均保留。
