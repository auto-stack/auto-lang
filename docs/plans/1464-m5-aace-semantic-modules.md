---
plan_id: PLAN-1464
status: drafting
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
current_step: 0
total_steps: 6
---

# [PLAN-1464] M5 · 生成前端适配层与语义树独立装配

## 0. 变更摘要

**P0 · drafting 0/6 · 现在可做 T-01～03。** 在完整受信包之外，分别验证 `semantic_frontend` 与 `semantic_tree` 所需的最小模块集合，给出真实装载、执行与拒绝依据。独立于 1457 的身份单元，不动现有发布入口。

## 1. 目标

把 1441 排在装配身份之后的拆分候选落实为两个可单独调用的 Auto 模块边界。明确前端适配所需输入、语义树单向依赖及外部标准库边。两档都能按原接口得到一致的树、来源和诊断，缺失依赖能指出具体边。

## 2. 架构方案

先从磁盘严格重开已核准的完整包，再从原字节分别组装两个独立的内存输入。前端驱动无树依赖，语义树驱动显式导入前端。每个驱动在新环境独立绑定、执行，另取完整九模块装配和人工预期作对照。保留发布文件与原有身份校验。

## 3. 技术栈

仅在 Spark Linux ARM64 工作。合流前从 1454 签收的 C4（`a62544e3e83b3881a8a265ec37bd3101fc8ea1fb`）显式建 `plan-1464-dev`，专树 `~/.codex/worktrees/lang-1464/auto-lang`。登记 `P=~/autostack/plan-artifacts/plan-1464`，真实同级检出，禁止链接。单独使用 target、工件与可写缓存。主检出只记账、接收与跑规定批次。重构建与 1455 错峰。RACE 保持产品默认，AACE 显式启用。Windows、Aunix 验收及替换归 M8.5。

## 4. 需求分析与背景调查

[规范入口](../specs/overview.md) · [服务边界](../specs/auto-ac/aac-service-boundary.md) · [Design 78](../design/78-v06-aace-and-product-architecture.md#m5-third) · [M5 第三批](../design/strategy/v06-m5-delivery-roadmap.md#third) · [1454 C4](../reports/plan-1454.md) · [1455 生效条件](../design/strategy/v06-m4-delivery-roadmap.md#mainline)

- [1441](../reports/plan-1441.md) 及 C4 的 `docs/guides/aace-module-dependencies.md` 已给出两档实际导入边。[1457](1457-m5-aace-module-extraction.md) 独占 `profile_identity` 的构造、提取、登记和依赖检查，不需要提前取其分支。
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

SD-01 · [aac-service-boundary.md](../specs/auto-ac/aac-service-boundary.md) · AC-02～05。由整包消费说明补充两层已验证的导入方向、外部依赖、来源与失败边界。注明最小集合仅供核验，不能替代九模块发布合同。按最终实测更新 1441 指南相应段，与 1457 的身份段分开。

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

按 [1449](../reports/plan-1449.md) 自备 `AAC1053_GEN1_DIR`，按 [1452](../reports/plan-1452.md) 用真实驱动制备八档 32 份回放包，运行 `cargo t ace-aac-frontend ace-aac-incremental`，复核 1441 依赖、1451 重开及 1452 回放。准备缺件必须先记录再补，全组绿不能代替示例实跑。

## 7. 验收标准

- AC-01 · work · 原发布合同、身份和锁保持，两个配置均有正反证据。
- AC-02 · work · F 独立装配并执行真实前端，合法结果与拒绝均可核。
- AC-03 · work · T 显式消费 F，多文件来源与索引正确，无逆向依赖。
- AC-04 · work · 缺模块、缺符号与反向边可定位。迁移后重验，交叉登记有唯一负责人。
- AC-05 · review · 独立重开两档并复跑 F/T、错配、反向边和一个真实消费者，核 SD-01。
- AC-06 · merge · 主线保留原入口，登记合入顺序、实际范围和双方已验或待补的交点。

## 8. 执行步骤

跟踪器与 §9 逐任务记录基面、提交、命令、输入、首败与复验、执行与排除数、准备与运行用时、未验范围。复审查遗漏、延后、绕行、格式与告警。按最终受审提交核固定组与消费者并集，按 `covered_commit` 核到期批次，`cargo t all` 仅在规定窗口于主检出单实例运行。

- [ ] T-01 · work · 冻结来源与两档完整对照，补磁盘拒绝。V-01，AC-01。
- [ ] T-02 · work · 接 T-01，独立装配运行 F，核模块清单和字段角色。V-02，AC-02。
- [ ] T-03 · work · 接 T-02，运行 T、负控和完整对照，保留 W。V-03、04，AC-03、04。
- [ ] T-04 · work · 接 T-03 和 1455 生效，按 §5 迁移，核 1457 差额，重建双档并重放 V-01～04。AC-01～04。
- [ ] T-05 · review · 接 T-04，独立复审，新增 `docs/reviews/plan-1464.md`。AC-05。
- [ ] T-06 · merge · 接 T-05 通过，冻结复验，仅合回 `master`。沉淀规范、更新指南与路线，新增 `docs/reports/plan-1464.md`，归档并按守卫清理。AC-06。

## 9. 复审记录

2026-12-25 · stage: new · PLAN-1464 r1 · outcome: pass · next: work / T-01。用户批准 M5 第三批四案。依据 `master@73837dd000` 上的 Design 78、M5 §2～3、1454 r3 报告与 C4 源码，Spark 取号 `68335d28d1`。仅立案，未执行实施与验收测试。

## 10. 待澄清事项

无开工阻塞。T-04 由 1457、1464 负责人核对登记顺序。若现有公开边界确实阻断独立执行，记录具体缺口并协调归属，禁止复制生产实现或隐式注入整包。
