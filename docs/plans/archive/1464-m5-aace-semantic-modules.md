---
plan_id: PLAN-1464
status: archived
feature_name: "M5 · 生成前端适配层与语义树独立装配"
author: [Codex]
created_at: 2026-12-25
updated_at: 2026-12-25
plan_revision: 1
priority: P0
depends_on: [PLAN-1438, PLAN-1441, PLAN-1451, PLAN-1452, PLAN-1454]
supersedes_spec_components: [docs/specs/auto-ac/aac-service-boundary.md]
new_spec_components: []
touched_goals: []
affects: [auto-lang/auto-ac]
current_step: 6
total_steps: 6
---

# [PLAN-1464] M5 · 生成前端适配层与语义树独立装配

## 0. 变更摘要

**P0 · archived 6/6 · 已合入 `master@941f026eec`（SD-01 `3bf76bceb8`，[交付报告](../../reports/plan-1464.md) · [独立复审](../../reviews/plan-1464.md)）。** 在完整受信包之外，分别验证 `semantic_frontend` 与 `semantic_tree` 所需的最小模块集合，给出真实装载、执行与拒绝依据。独立于 1457 的身份单元，不动现有发布入口。

## 1. 目标

把 1441 排在装配身份之后的拆分候选落实为两个可单独调用的 Auto 模块边界。明确前端适配所需输入、语义树单向依赖及外部标准库边。两档都能按原接口得到一致的树、来源和诊断，缺失依赖能指出具体边。

## 2. 架构方案

先从磁盘严格重开已核准的完整包，再从原字节分别组装两个独立的内存输入。前端驱动无树依赖，语义树驱动显式导入前端。每个驱动在新环境独立绑定、执行，另取完整九模块装配和人工预期作对照。保留发布文件与原有身份校验。

## 3. 技术栈

仅在 Spark Linux ARM64 工作。合流前从 1454 签收的 C4（`a62544e3e83b3881a8a265ec37bd3101fc8ea1fb`）显式建 `plan-1464-dev`，专树 `~/.codex/worktrees/lang-1464/auto-lang`。登记 `P=~/autostack/plan-artifacts/plan-1464`，真实同级检出，禁止链接。单独使用 target、工件与可写缓存。主检出只记账、接收与跑规定批次。重构建与 1455 错峰。RACE 保持产品默认，AACE 显式启用。Windows、Aunix 验收及替换归 M8.5。

## 4. 需求分析与背景调查

[规范入口](../../specs/overview.md) · [服务边界](../../specs/auto-ac/aac-service-boundary.md) · [Design 78](../../design/78-v06-aace-and-product-architecture.md#m5-third) · [M5 第三批](../../design/strategy/v06-m5-delivery-roadmap.md#third) · [1454 C4](../../reports/plan-1454.md) · [1455 生效条件](../../design/strategy/v06-m4-delivery-roadmap.md#mainline)

- [1441](../../reports/plan-1441.md) 及 C4 的 `docs/guides/aace-module-dependencies.md` 已给出两档实际导入边。[1457](../1457-m5-aace-module-extraction.md) 独占 `profile_identity` 的构造、提取、登记和依赖检查，不需要提前取其分支。
- C4 的 `tests/aac-syntax/src/m4_profiles.rs::reopen_assembled_profile` 要求九模块与 `manifest.json`，含独立锁定的五个生成模块。包内 `semantic_frontend.at` 来自 `tests/aac-syntax/aace_generated_frontend.at`，不能误取 `aac/semantics/semantic_frontend.at` 的手写实现。
- `aac/semantics/semantic_tree.at` 调用前端查询，依赖 `paged` 和标准库。`tests/aac-syntax/src/m4_generated_replay.rs` 已有完整消费路径。现有整包通过不能单独证明删掉树仍能执行前端，也不能证明不存在隐式导入。

## 5. 详细设计

1. 新增 `tests/aac-syntax/examples/m5-semantic-modules.rs` 及同名子目录的独立 Auto 驱动、夹具和断言。示例显式运行，独立实现按模块名选择与核对输入的逻辑。只调用公开重开接口。在完整包核准后从内存取模块，禁止重写包、锁或生成体，禁止从缺件目录直接构造已验身份。
2. F 由 `paged`、生成五模块和生成适配层组成，调用 `frontend_parse_semantic_source` 及字段、规则、角色查询。T 在 F 上加入 `semantic_tree`，显式提供 `std.bytes` 和 `std.text` 等实际外部依赖，调用 `parse_semantic_source → append_source → build_child_index`。列出实测导入与可达符号。驱动在集合外，`profile_identity` 留在重开及外部校验层。
3. 每次独立编译、绑定和 AV 执行。用预先写明的原文切片、父子关系、字段和角色期望对照完整装配。交换文件顺序、变更第二文件内容时检验源编号、基址、根与索引。区分合法空角色与缺表。人工负控只改本案复制的输入，分别验证磁盘拒绝和模块层拒绝，不靠破坏清单掩盖模块错误。
4. 1455 前禁止改 `m4_profiles.rs`、`m5-module-inputs.rs`、1441 检查器及其注册表、共用测试、Cargo 清单与实际入口。不得改 1458 会话、1459 SDK、1463 桥或 Parser 生成器。若 1457 的严格调用者登记识别到新增入口，先记录差额，待 1457 边界稳定后由指定单一维护方登记并跑反向控制，不提前并入对方工作。
5. **合流门。** 提前只做 T-01～03，记录 C4、工作提交 W、路径、首败和未验项，留树并保持 `executing`。不把实现、工件或结论带入 1455 的任一父或候选。若 1455 在此期间生效，按实际进度交接。须等两父合流点 M 快进、落地复核且登记生效。确认 M 未撤销且为最新已验主线 H 的祖先，核 `C4..W`、`C4..H`，在原树合入 H 得 N，独立核 `H..N` 仅本案变更。在合流后才开工的直接从 H 建树，在 T-04 核 C4 差额与实际工作提交。工具、依赖及受影响结果在新树重验。回退或结论未定时保留原证据，暂停迁移、采用与合入，不双写。
6. 与 1457 分树独立迁移。后合入方在包含双方的候选上复验完整装配、F/T、依赖检查和已有消费者。若登记必须依赖 1457，先合 1457 再补登记，不能放宽检查。结果交 1460 判明真实调用，M6 再决定是否调整公开边界。

### 规范增量

SD-01 · [aac-service-boundary.md](../../specs/auto-ac/aac-service-boundary.md#plan-1464-semantic-modules) · AC-02～05。由整包消费说明补充两层已验证的导入方向、外部依赖、来源与失败边界。注明最小集合仅供核验，不能替代九模块发布合同。按最终实测更新 1441 指南相应段，与 1457 的身份段分开。

## 6. 测试设计

均待执行。`P` 为本案绝对路径，每轮使用全新输出目录。示例新增 `--frontend` 和 `--plain` 两参数供正反例驱动使用。以下从语言仓专树执行，若采用独立 target，指向对应实际二进制。

```bash
cargo build --offline --locked -p ace-aac-syntax-conformance --features m4-generated-driver --bin prepare-m4-profile --example m5-semantic-modules
target/debug/prepare-m4-profile aac "$P/aac"
target/debug/prepare-m4-profile auto-plain "$P/auto-plain"
target/debug/examples/m5-semantic-modules --frontend "$P/aac" --plain "$P/auto-plain"
cargo test --offline --locked -p ace-aac-syntax-conformance --features m4-generated-driver --example m5-semantic-modules
```

| 用例 | 输入与可观察判据 | 验收 |
|---|---|---|
| V-01 | 两档在干净目录严格重开，逐文件核实来源、摘要与模块名。删件、改字节、换档、代入手写同名文件均在核准前拒绝，无回退 | AC-01 |
| V-02 | 两档各用 F 独立编译执行，无树、无隐式身份模块。合法输入的 AST 列、字节范围、字段和角色与完整装配及人工期望一致。非法输入核首诊断与区间 | AC-02 |
| V-03 | 两档各用 T 执行单文件和双文件，含多字节字符、改第二文件与交换顺序。核源号、根、基址、父子和兄弟次序，坏输入不发布伪树 | AC-03 |
| V-04 | 核准后单独去掉一个必要模块、隐藏被用符号、插入前端向树的反向导入、移除必需外部依赖。按例在依赖检查或编译绑定层定位调用者与缺失目标。复原原件后两层恢复，完整消费者仍通过 | AC-04 |

按 [1449](../../reports/plan-1449.md) 自备 `AAC1053_GEN1_DIR`，按 [1452](../../reports/plan-1452.md) 用真实驱动制备八档 32 份回放包，运行 `cargo t ace-aac-frontend ace-aac-incremental`，复核 1441 依赖、1451 重开及 1452 回放。准备缺件必须先记录再补，全组绿不能代替示例实跑。

## 7. 验收标准

- AC-01 · work · 原发布合同、身份和锁保持，两个配置均有正反证据。
- AC-02 · work · F 独立装配并执行真实前端，合法结果与拒绝均可核。
- AC-03 · work · T 显式消费 F，多文件来源与索引正确，无逆向依赖。
- AC-04 · work · 缺模块、缺符号与反向边可定位。迁移后重验，交叉登记有唯一负责人。
- AC-05 · review · 独立重开两档并复跑 F/T、错配、反向边和一个真实消费者，核 SD-01。
- AC-06 · merge · 主线保留原入口，登记合入顺序、实际范围和双方已验或待补的交点。

## 8. 执行步骤

跟踪器与 §9 逐任务记录基面、提交、命令、输入、首败与复验、执行与排除数、准备与运行用时、未验范围。复审查遗漏、延后、绕行、格式与告警。按最终受审提交核固定组与消费者并集，按 `covered_commit` 核到期批次，`cargo t all` 仅在规定窗口于主检出单实例运行。

- [x] T-01 · work · 冻结来源与两档完整对照，补磁盘拒绝。V-01，AC-01。
- [x] T-02 · work · 接 T-01，独立装配运行 F，核模块清单和字段角色。V-02，AC-02。
- [x] T-03 · work · 接 T-02，运行 T、负控和完整对照，保留 W。V-03、04，AC-03、04。
- [x] T-04 · work · 接 T-03 和 1455 生效，按 §5 迁移，核 1457 差额，重建双档并重放 V-01～04。AC-01～04。
- [x] T-05 · review · 接 T-04，独立复审，新增 `docs/reviews/plan-1464.md`。AC-05。
- [x] T-06 · merge · 接 T-05 通过，冻结复验，仅合回 `master`。沉淀规范、更新指南与路线，新增 `docs/reports/plan-1464.md`，归档并按守卫清理。AC-06。

## 9. 复审记录

2026-12-25 · stage: new · PLAN-1464 r1 · outcome: pass · next: work / T-01。用户批准 M5 第三批四案。依据 `master@73837dd000` 上的 Design 78、M5 §2～3、1454 r3 报告与 C4 源码，Spark 取号 `68335d28d1`。仅立案，未执行实施与验收测试。

2026-12-25 · stage: work · PLAN-1464 r1 · outcome: execution_done（T-01～T-04 完成，AC-01～AC-04 已取证）· next: review / T-05（独立复审）。
- **专树、基面与迁移身份**：专树 `~/.codex/worktrees/lang-1464/auto-lang`，分支 `plan-1464-dev`，材料目录 `P=/home/zpm/autostack/plan-artifacts/plan-1464`（已登记 `policy.json`，零符号链接）。合流前起点 `C4=a62544e3e83b3881a8a265ec37bd3101fc8ea1fb`（`aace-dev`，1454 签收点），提前实施工作提交 `W=de8a690c56ebe8e7596afcf63d82c44e533a5601`（`C4..W` 仅新增 5 个文件）。确认 PLAN-1455 合流点 `M=67eb8bdc2defc925d49ea54789cf313f9e0f42ef` 已快进落地并归档、未撤销且为迁移时主线 `H=8d02877c1312c6252227087ed0be59b9532eb0ec` 的祖先。`C4..H` 在 `aac/`、`tests/aac-syntax/`、`scripts/`、`Cargo.{toml,lock}` 仅涉及 `Cargo.lock`（1455 预期 4 边）与 `tests/aac-syntax/tests/m4/generated_profiles.rs`（1455 r2 `config-document` 1436 EOF 守卫）。在原树合并 `H` 得迁移提交 **`N=9b518326c5a4fd39d19bbb028ccd137c3c8a8aa8`**，`git diff --name-status H..N` 仅含本案 5 个新增文件：`tests/aac-syntax/examples/m5-semantic-modules.rs` 与 `tests/aac-syntax/examples/m5-semantic-modules/{fixtures.rs,harness.rs,frontend_driver.at,tree_driver.at}`；`git diff --check` 与 `rustfmt --check` 干净，`ace-aac-syntax-conformance` 编译 0 告警。未触碰 `m4_profiles.rs`、`m5-module-inputs.rs`、1441 检查器、`Cargo.{toml,lock}` 或任何共享测试/生产入口。
- **1457 差额核对**：读取 `plan-1457-dev:scripts/aace-module-dependencies.py` 的 `IDENTITY_FACADE_SYMBOLS`（`profile_identity_source`/`custom_identity_source`/`locked_identity_source`/`custom_identity_source_checked`）与 `unit_refs`（`profile_identity::`/`mod profile_identity`），本案 5 个文件仅调用公开 `m4_profiles::reopen_assembled_profile`（及单测夹具准备 `publish_assembled_profile`），零触发 1457 调用者登记，与 1457 无登记差额（1457 尚未合入 `master`，若 1457 后合由后合方在双含候选上复验交点）。
- **实现与实测边界摘要**：
  - **V-01（严格重开与磁盘负控）**：仅通过 `reopen_assembled_profile` 重开 `aac` 与 `auto-plain` 两档完整 9 模块 + `manifest.json`，逐文件核实来源与 SHA-256（确认 `semantic_frontend.at` 逐字节等于 `tests/aac-syntax/aace_generated_frontend.at` 且异于手写 `aac/semantics/semantic_frontend.at`）。隔离副本上 8 类磁盘负控（删 `semantic_tree.at`、`aace_gen_parser.at`、`profile_identity.at`、`manifest.json`；篡改 `aace_gen_kinds.at`、`semantic_frontend.at`；代入手写 `aac/semantics/semantic_frontend.at`；互换 `aac`/`auto-plain` 档）均在核准前具名拒绝，无回退，禁止从缺件目录直接构造 F/T。
  - **V-02（层 F：`semantic_frontend` 独立装配）**：核准后仅从内存按名选出 7 模块（`paged`、生成 5 模块、`semantic_frontend`）+ 闭包外 `main` 驱动（仅导入 `app.paged`、`app.semantic_frontend`），**0 个 `std.*` 外部依赖**，无 `semantic_tree` 与 `profile_identity`。两档实测绑定图：`app` 单元 8 个、`std` 0 个、跨模块直接调用 14 条，入口可达符号 `aac=1915` / `auto-plain=1285`。`frontend_parse_semantic_source`、字段/规则/角色字典查询、合法空角色（`aac`: 32 行/0 角色行但 `n_domain_roles=11` 与非空 `domain_map_hash`；`auto-plain`: 29 行/0 角色行但 `n_domain_roles=3`）、带角色节点（`aac`: `age-node-c-item`/`age-view-item` 等 6 角色行；`auto-plain`: `age-node-item`/`age-text-item` 3 角色行）与非法语法（`rc=-7`、0 AST 行、首诊断 `0..28 recovered at malformed`）均与人工预期及完整 9 模块装配逐字节一致。
  - **V-03（层 T：`semantic_tree` 独立装配）**：核准后在 F 上加入 `semantic_tree`（8 模块 + 闭包外 `main` 驱动，驱动仅导入 `app.paged`、`app.semantic_tree`）并显式提供 `std.bytes`、`std.text`。两档实测绑定图：`app` 单元 9 个、`std` 恰为 `["std::bytes", "std::text"]`、跨模块直接调用 18 条（严格单向 `semantic_tree -> semantic_frontend`、无逆向边）、无 `profile_identity`，可达符号 `aac=1828` / `auto-plain=1238`。单文件、含多字节 UTF-8 双文件（`"中文_α"`/`"π_β"`）、改第二文件 + `copy_unchanged_module`、交换文件顺序（源号/基址/根/父子兄弟链与 `spelling` 全部一致）及坏输入（`rc=-7`、`rows=0`、`build_child_index=false` 不发布伪树）均与人工预期及完整 9 模块装配逐字节一致。
  - **V-04（模块层负控与恢复）**：核准后仅修改内存副本，两档 11 项检查全数精准定位调用者与缺失/违例目标：缺 `aace_gen_parser`（`app::aace_gen_ast -> aace_gen_parser`）、缺 `paged`（`app::main -> paged`）、缺 `semantic_frontend`（`app::semantic_tree -> semantic_frontend`）、隐藏 `parse_cst_for_semantics`（`app::semantic_frontend -> parse_cst_for_semantics`）、隐藏 `frontend_parse_semantic_source`（`app::semantic_tree -> frontend_parse_semantic_source`）、前端向树插入反向导入（F/T 依赖检查均报 `app::semantic_frontend -> app::semantic_tree::row_count`，F 绑定器报 `app::semantic_frontend -> semantic_tree`，T 绑定器拒绝环）、省略 `std.bytes`（`app::semantic_tree -> bytes`）与省略 `std.text`（`app::semantic_tree -> text`）。复原原件后 F、T 及完整 9 模块装配均恢复通过。
- **首败与修正记录**：(1) 首跑 `r01`（`W` 前）`aac/legal_empty_roles` 夹具把 `program` 根跨度写成含尾随换行，且多声明文件根 `len` 为末声明相对长度，修正为逐项断言两声明 `item` 及其 `fn-require-p`/`fn-tail`/`int-literal` 切片并保留根 `parent=-1/role=_/kind=program` 断言；(2) `std.bytes` 属组装标准库模块，初次未传 `IN_CAPABILITY` 触发 `ace.stdlib-reserved`，按 `m5-module-inputs.rs` 补传 `needs_in` 对应能力；(3) `aac` 含 `age-node-c-item`/`age-view-member`/`age-view-item` 组件规则而 `auto-plain` 走 `age-node-item`/`age-text-item`，分别写入两档独立预期；(4) 初版单测 `v04_module_negative_controls_and_restore_*` 将 12 次顺序绑定打包在同一用例导致 `aac=15.445s`、`auto-plain=10.460s` 超出 10s 门禁，按 4 类故障拆为独立单测并在 V-02/V-03 整包对照中双线程并发与接入 `retain_entry_closure` 裁剪后，18 例全部 ≤6.807s。
- **迁移后实测（`N=9b518326c5`）**：

| 测试模块 / 实际范围 | 结果（执行 / 排除） | 准备 / 构建 | 发现 | 测试运行 | 清理 | 总墙钟 |
|---|---|---|---|---|---|---|
| `prepare-m4-profile` + `m5-semantic-modules --frontend "$P/t04/aac" --plain "$P/t04/auto-plain"`（dev 档） | PASS（2 档 × V-01～04 全过） | 约 24s（`N` 增量重建） | — | 256.504s（aac 151.45s / auto-plain 104.90s） | 含于运行 | 256.50s |
| `cargo test --offline --locked -p ace-aac-syntax-conformance --features m4-generated-driver --example m5-semantic-modules`（test 档） | PASS（18 执行 / 0 排除） | 24.01s（首次 test 档构建）；复用 0.11s | 未单测 | 8.90s（并行）；逐例串行 18/18 均 ≤6.807s | 含于运行 | 9.06s（热） |
| `python3 scripts/aace-module-dependencies.py --assembled "$P/t04/aac" --assembled "$P/t04/auto-plain" --check` | PASS（0 违规 / 0 缺口；84 包，37 调用点） | 复用已建二进制 | — | 14.66s | — | 14.66s |
| `PLAN_1441_ARTIFACTS="$P/t04/dep-test" python3 scripts/test_aace_module_dependencies.py` | 22/23 PASS（1 项既有基线失败：`test_real_closure_scan_equals_binder_imports` `466 != 464`，系 1451 重锁 `7f1e5428d1` 新增 1 导入，由 1457 修复，本案不改） | 16.34s（`--prepare`） | — | 39.23s | — | 55.57s |
| `cargo t --timings ace-aac-frontend ace-aac-incremental`（占机等待 90s 后空闲执行；自备 1449 Gen1 release 108.49s + 1452 32 份回放包 116.90s + 8 档装配） | PASS（`ace-aac-frontend` 149/3 既有忽略；`ace-aac-incremental` 41/0） | 18.364s（`--prepare-only --debug-tools`） | 未单列 | `ace-aac-frontend` 186.694s / `ace-aac-incremental` 9.712s（驱动墙 196.432s） | 含于运行 | 196.77s（运行） |

- **新增单测逐例计时（`N=9b518326c5`，`test` 档，独立 `--exact` 含准备与清理，全部 ≤10.000s）**：
  `v01_strict_reopen_and_disk_refusals_aac` 0.200s、`v01_strict_reopen_and_disk_refusals_auto_plain` 0.137s、`v02_frontend_standalone_and_oracle_aac` 4.921s、`v02_frontend_standalone_and_oracle_auto_plain` 2.843s、`v02_frontend_vs_full_closure_parity_aac` 5.131s、`v02_frontend_vs_full_closure_parity_auto_plain` 3.013s、`v03_tree_standalone_and_multifile_aac` 6.478s、`v03_tree_standalone_and_multifile_auto_plain` 4.569s、`v03_tree_vs_full_closure_parity_aac` 6.807s、`v03_tree_vs_full_closure_parity_auto_plain` 4.642s、`v04_drop_required_module_aac` 3.260s、`v04_drop_required_module_auto_plain` 2.306s、`v04_hide_used_symbol_aac` 2.745s、`v04_hide_used_symbol_auto_plain` 1.910s、`v04_reverse_import_and_external_deps_aac` 5.381s、`v04_reverse_import_and_external_deps_auto_plain` 3.650s、`v04_restore_after_faults_aac` 4.260s、`v04_restore_after_faults_auto_plain` 2.960s（18/18 PASS，0 超限）。
- **未验范围与待办**：Windows、Aunix 与 x64 ELF 归 M8.5；`cargo t all` 未触发（1464 非 10 的倍数且无具名里程碑）。待 T-05 独立复审（AC-05）及 T-06 合入 `master`、沉淀 SD-01/更新指南与路线、写报告、归档并执行守卫清理（AC-06）。

2026-12-25 · stage: review · PLAN-1464 r1 · scope: final · outcome: pass · reviewed_commit: `9b518326c5a4fd39d19bbb028ccd137c3c8a8aa8` · next: merge / T-06。独立终审子代理在专树 `lang-1464/auto-lang` 核实基线链 `C4→W→N` / `M→H→N`、`H..N` 严格仅本案 5 文件、1457 登记零差额、格式与 0 新告警、无隐式构建，在新鲜目录独立重开 `aac`/`auto-plain` 并复跑全部 18 例（`0.041s～6.480s`，全部 ≤10.000s，并行 8.88s）、CLI 缺参/相对路径/错档拒绝、2 个真实消费者单测（`v01_external_reopen_aac`、`v01_ordinary_function_pair_and_checked_stage`）与 1441 依赖检查（14.77s PASS），审定 SD-01 写入目标（0 阻塞发现，3 条非阻塞注记，含 F-02 指南表格勘误于 T-06 同步校准）。详见 [独立终审报告](../../reviews/plan-1464.md)。

2026-12-25 · stage: merge · PLAN-1464 r1 · outcome: archived（6/6；`prepared` → `landed` → `canonical_verified` → `archived` → `cleaned` 全闸门完成）。
- **冻结合并与落地（`prepared` / `landed`）**：将 `plan-1464-dev` 干净变基至 `master@8c191a28a0` 得 **`L=941f026eec0209bf210be05c4e62333cc1298b02`**（`git range-diff a62544e3e8..de8a690c56 8c191a28a0..941f026eec` 精确 `=`；`git diff 9b518326c5 941f026eec -- tests/aac-syntax/examples/m5-semantic-modules*` 为空）。在全机空闲下于 `L` 复跑冻结门禁：`cargo build` 3.23s（0 告警）、`cargo test --example m5-semantic-modules`（新鲜 `$P/merge`）18/18 PASS 8.64s（墙钟 11.85s）、`scripts/aace-module-dependencies.py --assembled "$P/merge/{aac,auto-plain}" --check` PASS 14.63s、`cargo t --timings ace-aac-frontend ace-aac-incremental` PASS（prep 4.84s，`ace-aac-frontend` 149/3 29.245s，`ace-aac-incremental` 41/0 9.476s，驱动 38.758s，总墙钟 39.07s）。随后 `git merge --ff-only plan-1464-dev` 快进落地至 `master@941f026eec`。
- **规范沉淀与指南验证（`canonical_verified`）**：合入 `master@3bf76bceb82a48d61dd3c695f135cefa0e8a6803` 沉淀 SD-01 至 [`docs/specs/auto-ac/aac-service-boundary.md`](../../specs/auto-ac/aac-service-boundary.md#plan-1464-semantic-modules) 并更新 [`docs/guides/aace-module-dependencies.md`](../../guides/aace-module-dependencies.md)（含校准复审 F-02：`aace_gen_parser` 直接调用方仅 `aace_gen_ast`；保留 37 条既有调用点表）。更新指南后复跑 `scripts/aace-module-dependencies.py --check`（主仓及 `--assembled "$P/merge/{aac,auto-plain}"` 双检均 PASS，15s，84 包/6 根/37 调用点/0 违例/0 缺口）。
- **合入顺序、报告与归档（`archived`）**：PLAN-1464 先于 PLAN-1457 合入 `master`（0 调用者登记差额；PLAN-1457 后合入时负责双含候选交点复验）。已发布 [交付报告](../../reports/plan-1464.md)，同步更新 [Design 78](../../design/78-v06-aace-and-product-architecture.md#m5-third)、[M5 第三批路线](../../design/strategy/v06-m5-delivery-roadmap.md#third) 与 [独立复审](../../reviews/plan-1464.md) 归档链接，移入 `docs/plans/archive/`（`master@538251c912`）。批量回归核查：`.last-batch-regression.json` 覆盖 `master@4434860b59`（`last_covered_plan_id=1456`），1464 非 10 的倍数且 M5 未签收，不触发 `cargo t all`。
- **守卫清理收据（`cleaned`）**：清理前复核专树干净、`plan-1464-dev` 已为 `master` 祖先且零符号链接（专树 `0`、材料目录 `0`）。依次移除专树 `~/.codex/worktrees/lang-1464/auto-lang` 及父目录（31,267 文件 / 10,322,774,583 字节，1.650s）、删除分支 `plan-1464-dev`（0.004s）、移除材料目录 `~/autostack/plan-artifacts/plan-1464`（73,443 文件 / 1,149,894,942 字节，0.995s），并在 `~/autostack/plan-artifacts/.retention/policy.json` 将 `PLAN-1464` 更新为 `deleted`（`holds: []`）。落盘文档 SHA-256（归档提交 `538251c912`）：`docs/reviews/plan-1464.md` `d755f5e8381e…`、`docs/reports/plan-1464.md` `724d7fa7f493…`、`docs/specs/auto-ac/aac-service-boundary.md` `e9510134b03d…`。

## 10. 待澄清事项

无开工阻塞。T-04 由 1457、1464 负责人核对登记顺序。若现有公开边界确实阻断独立执行，记录具体缺口并协调归属，禁止复制生产实现或隐式注入整包。
