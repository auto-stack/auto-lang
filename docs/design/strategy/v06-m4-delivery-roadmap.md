# 联合 M4 · 可配置生成式前端与共享语言语义统一

2026-12-23 · r4 · [版本路线](../../roadmap-v0.6.md#joint-m4-m13) · [研发分支](../78-v06-aace-and-product-architecture.md#aace-dev) · [前端职责](../78-v06-aace-and-product-architecture.md#generated-frontend) · [AutoParser Phase 8](../../../../auto-parser/docs/design/roadmap.md#phase8)

**前两批已归档 9/11 案，M4 尚未签收。** [首批](#spark-first) 5/5，[第二批](#spark-second) 4/6。[1430 受检事件](../../plans/1430-m4-aace-checked-events.md)仍在实施。[第三批与 M5 前置](#spark-third)新增语言仓三案、解析器仓一案，均为草案。另将 [1432](../../plans/1432-m4-aace-consumer-replay.md) 的无事件测试工作前移。各案确认后可以独立开工。

<a id="entry"></a>

## 1. 当前实施顺序

以下状态按 2026-12-23 Spark 本地提交核对。语言研发线为 `aace-dev@7018b42c7`，含 1429、1428 和 1431。生成器取 [Parser-021 r3](../../../../auto-parser/docs/plans/021-aace-frontend-integration-and-m4-m5-parity.md#m4-handoff) 的 `8125b5c`，该提交是原锁来源。Parser 变基后 `main@e7a09b4` 包含 `6ca4374`，其生成模板与原提交相同，core 等输入存在差额。取工具时记录实际来源并按 §3 中 1428 交付的锁复验，不能更名冒认。1428 重锁的八套配置以 `tests/aac-syntax/fixtures/aace-frontend/profiles.locked.json` 为准。异机先核提交可达性，不能直接把远端分支名当作这一组合。

| 顺序 | 当前可执行的内容 | 交给下一步的条件 |
|---|---|---|
| 1 · 继续 1430 | 沿用 `plan-1430-dev` 原树。先保全未提交的事件代码，核对并同步包含 1428、1431 的研发线，随后复现装配问题 | 确认五模块来自重锁版本，保留事件、工程与编辑诊断测试注册。按 T-01 → T-01b → T-02～T-04 验真实处理器和 Counter，再独立复审、合入 `aace-dev` |
| 同期 · 1432 T-00 | **可写代码**。在本案专树修比较器和连续增量测试，清点七类样本、Config、UI 参考与 1431 诊断序列 | 保留在 1432 专树，记录未完成的事件结果。先不冻结候选，不取 1430 未提交代码，不改共享注册 |
| 同期 · [第三批](#spark-third) | 1437、1438、1439 和 Parser-027 独立开发。若有两名空闲实施者，优先 1432 T-00 和 Parser-027，第三名接 1438 | 每案交独立实测和适用版本。无须等待 1430，也不把第三批全部列作 1432 的前置 |
| 2 · 1432 合流 | 1430 合入后从包含全部来源的提交执行 T-01 → T-02 → T-02b。以实际受检事件复验 1431 的诊断消费，逐项核对下方修复记录 | T-03 对照真实 AGE 会话、坏编辑与回退，T-04 完成同版复验。通过 T-05 独立复审和 T-06 合入后才算第二批交付 |
| 3 · 真实宿主接入 | 依据 1432 交接，由 auto-ui 按[联合路线 §9](../../../../auto-ui/docs/design/autoui/m3-linux-runtime-and-delivery.md)分别接入 AGE 会话、AutoUI 组件事件与 LSP | 追溯到实际生成包，验证热更失败保旧、迟到事件拒绝和诊断清空，逐项清退重复检查及运行时文本改写 |
| 4 · 联合签收 | 复核 M3、M3.5 候选差额，冻结同版输入，交 [M4-W、M4-A](v06-m4-m13-platforms.md#m4) | 汇总 Windows 和 Aunix x64 的独立结果、剩余差异与恢复证据，再决定 M4 签收，向 M5 交付版本、消费者与依赖清单 |

**1430 同步点。** 实施树检查时位于 `e03ffbb90`，已含 1429，尚缺 1428 和 1431。原树的 `app.desugar_gen` 装配曾报缺少 `app.source_ast`。1428 的 `e0d8cf72d` 已将该引用改到 `app.semantic_frontend`，同步后在原树复验。重点核对双方都改动的 `tests/aac-syntax/src/native.rs` 和 `tests/aac-syntax/tests/m4/mod.rs`，保留生成版无手写语法表的约束。1430 是 10 的倍数，交付时按 `AGENTS.md` 核对批量回归收据，分开记录主检出与研发线的实际覆盖。

<a id="spark-first"></a>

## 2. Spark 首批 · 已归档

生成器由 auto-parser 维护。语言仓只消费确定版本的生成物。以下提交是各案交付点，后续组合按 §1 取用。

| 计划 | 研发线提交 | 已交结果及证据 |
|---|---|---|
| [1422 · 语料对照](../../plans/archive/1422-m4-aace-corpus.md) | `d82213dfd` | 47 文件、821 Case、3104 检查、69 项无标准配对 AV。初始清单与七类配对由 1432 复算。[报告](../../reports/plan-1422.md) · [复审](../../reviews/plan-1422.md) |
| [1423 · 前端装配](../../plans/archive/1423-m4-aace-frontend.md) | `2ff93402e` | 显式选择手写或生成版，五模块 scalar 经 Checked HIR、280 B ABC 执行为 14。[报告](../../reports/plan-1423.md) · [复审](../../reviews/plan-1423.md) |
| [1424 · 原文位置](../../plans/archive/1424-m4-aace-source-map.md) | `2a7d4813b` | 原生目录 512 KiB 准入、UTF-8、跨页、插值与修复。生成版工程由 1428 复验。[报告](../../reports/plan-1424.md) · [复审](../../reviews/plan-1424.md) |
| [1425 · 领域与普通语义](../../plans/archive/1425-m4-aace-domain-semantics.md) | `5fd9e92e2` | 处理器作用域、角色与结构检查。载荷类型和真实执行交 1430。[报告](../../reports/plan-1425.md) · [复审](../../reviews/plan-1425.md) |
| [1426 · 增量与合流](../../plans/archive/1426-m4-aace-incremental-parity.md) | `4f01269d7` | 前端六轴身份、失效及恢复，旧组合下 scalar、JSON 各 100 步。身份实际接线见 1431，连续状态重放交 1432。[报告](../../reports/plan-1426.md) · [复审](../../reviews/plan-1426.md) |

[Parser-021 r3](../../../../auto-parser/docs/plans/021-aace-frontend-integration-and-m4-m5-parity.md) 进行中，5/7。T-01～T-04 与 T-04b 已交付 Spark 阶段结果，T-04b 原复审记录与断言加固分别见 `6093321`、`0ee413d`，变基后的对应提交为 `08bda3b`、`d086940`。原文捕获、跨页与配置包已可供下游使用。V-05 双端实测仍待执行。T-05 的 SDK 重建和插件生命周期测试已完成本仓阶段复审（变基后 `cfaab0d`、`e7a09b4`）。语言仓替代与实际退役仍待验，T-06 为该案最终复核与归档。1432 无需等待这两步或 Parser-022。

<a id="spark-second"></a>

## 3. Spark 第二批 · 工程、事件与编辑诊断

按[生成模块的消费边界](../78-v06-aace-and-product-architecture.md#m4-generated-consumers)区分现有宿主参考、AACE 实际执行和宿主已采用。已交项按合入先后列出。1431 先行归档，1430 的新事件结果在 1432 复验，不重开 1431。

| 计划 | 状态 | 交付范围或下一步 |
|---|---|---|
| [1427 · 多配置装配](../../plans/archive/1427-m4-aace-generated-profiles.md) | 已归档 · `434d6f74e` | 七配置加普通 Auto 对照，严格与容错入口。初版生成器 `2f7175c` 已由 1428 重锁。[报告](../../reports/plan-1427.md) · [复审](../../reviews/plan-1427.md) |
| [1429 · 方言角色](../../plans/archive/1429-m4-aace-domain-rows.md) | 已归档 · `e03ffbb90` | 同代十列 AST 与五列角色行、真实 Config 结构与消息声明。交 1430 载荷来源，交 1432 独立 Config 样本。[报告](../../reports/plan-1429.md) · [复审](../../reviews/plan-1429.md) |
| [1428 · 目录、插值与跨模块编译](../../plans/archive/1428-m4-aace-generated-project.md) | 已归档 · `94a3e0c2c` | 八配置重锁，512 KiB 格式串实跑。两文件执行 1 → 9 → 拒绝 → 1，交 `catalog_project` 的导入边、文件身份与原文位置。[报告](../../reports/plan-1428.md) · [复审](../../reviews/plan-1428.md) |
| [1431 · 编辑诊断](../../plans/archive/1431-m4-aace-editor-diagnostics.md) | 已归档 · `7018b42c7` | 文件位置、版本接收、旧结果拒绝和前端身份恢复。交 1432 工程、会话及原始诊断序列。[报告](../../reports/plan-1431.md) · [复审](../../reviews/plan-1431.md) |
| [1430 · 受检事件](../../plans/1430-m4-aace-checked-events.md) | 执行中 · r2 | 按真实 `age-on-*` 节点绑定载荷，核 Counter 依次接收 7、5 后的两字段 (7,7) → (12,5)。错类型、错数量和越域必须在效果前拒绝，保留作者实参位置 |
| [1432 · 同源复验与宿主交接](../../plans/1432-m4-aace-consumer-replay.md) | 草案 · r3 | T-00 先做比较器与连续增量。合流时核七类独立预期、执行者与回退。普通函数及事件要有执行值，Config 核结构，IDE 核版本及位置。保留各平台差异和未验范围 |

### 1432 的合流检查

- **上游修复。** T-02b 逐项查 Parser-021 T-04b、1428 T-02b、1429 T-02b、1431 T-02b 的提交和实际调用链，补齐 1430 T-01b 后统一核销。已归档只说明来源案已交付，第二批仍须按同版复验。
- **比较与增量。** 复核 `corpus.rs` 的真实无损重构、执行身份和预设 Verified，在 T-00 修正 `incremental.rs` 每步重置为冷结果的问题，T-02b 再按合流版本核验。scalar 和 JSON 各 100 步串联上一增量状态，含错误步、真实插值、复用和等长变异。旧轮次全绿不能代替本项。
- **诊断与边界。** 用 1430 实参错位对照 1431 的原文件、阶段与版本。仅有字符串的领域诊断仍标 `UNLOCATED`。保留 1431 的旧 store 无前端轴、生成版分隔符样本仅有 EOF 记录，以及 Parser-021 增量路径未合并 `lexd` 的限制。影响本批判据时交来源方修复并重放。
- **共享输入。** 远端产品线 `origin/master@6a814b4e0` 已归档 1418，按 `docs/reports/plan-1418.md` §7.2 接收 3104 键语言矩阵及 AGE 边界。对照 1422 时区分 752 个标准 AV 和另 1 个 collections AV。另核 1436 的语法及增量修复是否影响参考路径。输入不等价时复验受影响项，保留原候选和首次差异。

<a id="spark-third"></a>

## 4. 第三批与 M5 前置 · 按可独立验证的输入分工

[Design 78 提案](../78-v06-aace-and-product-architecture.md#m4-parallel) · [生成器候选规则](../../../../auto-parser/docs/design/06-aace-generated-auto-frontend.md#candidate)。本批各案只需要已交提交。表中任务分别交给不同实施者。同仓每案一个专树，合入串行，先检查前案实际修改再重跑受影响项。

| 调度 | 计划及现状 | 独占写入与立即可做的工作 | 交付对象和边界 |
|---|---|---|---|
| 优先 · 第二批 | [1432 r3](../../plans/1432-m4-aace-consumer-replay.md) · 草案 0/8 | T-00 只写 m4 下 corpus、incremental 及其专属子模块。清除预设通过，核执行身份与无损，串联错误、修复和各 100 步 | 合流前同步 1430，按 T-01～T-02b 再验七类输入和上游修复。T-00 不代签 |
| 优先 · 生成器 | [Parser-027](../../../../auto-parser/docs/plans/027-aace-incremental-diagnostics-and-host-output.md) · 草案 0/6 | 在解析器专树改 `aace_codegen.rs` 及本仓测试，核增量词法诊断、头部整数和宿主结果的完整性 | 交新旧八套差异和恢复命令。仅候选，不能自动升级已锁输入 |
| M4 → M5 | [1438 · 外部生成包消费](../../plans/archive/1438-m4-aace-external-bundles.md) · 已归档 · `e279d405a` | 已交 `prepare-m4-profile --bundle`、严格五文件/CRLF 校验、原子发布与纯磁盘重开 `reopen_assembled_profile`（[报告](../../reports/plan-1438.md) · [复审](../../reviews/plan-1438.md)） | Spark 离线复建 `auto-parser@8125b5c` 8 配置 40/40 一致、18 项 CLI 负控及 11 新测例全绿（固定组 `ace-aac-frontend` 98/98 + `ace-aac-incremental` 26/26，`gate_passed: true`）；交 Parser-021 V-04 语言侧证据，`M4-W`/`M5-W`/`M4-A`/`M5-A` 仍待复验 |
| M4 | [1437 · 严格恢复](../../plans/archive/1437-m4-aace-strict-restore.md) · 已归档 · `c0db8f28f` | 已交 `FrontendRestorePolicy::{Compat, Strict}` 与 `restore_strict*`（缺失前端记录先拒后冷建，单元冲突 fail-closed，兼容入口保留；[报告](../../reports/plan-1437.md) · [复审](../../reviews/plan-1437.md)） | Spark 固定组 61/61 + `ace-av` 消费端 136/136 PASS；`cargo t ace-av` 的 Windows `ace_trace_runtime.lib` 阻断交 `M4-W` |
| M5 | [1439 · 旧表独立重建与旧工具退役](../../plans/archive/1439-m5-aace-grammar-rebuild.md) · 已归档 · `ef7e6bf27` | 已交 `aac-grammar-table` 离线替代工具并在 `aace-dev` 退役 `generate-grammar.rs`、切换 `SD-01`/`SD-02`（[报告](../../reports/plan-1439.md) · [复审](../../reviews/plan-1439.md)） | Spark 替代证明与退役闭环（固定组 267/267 + 退役前后隔离重建 PASS）；`M5-W`/`M5-A` 跨端回执仍待独立复验，不动 `master` 候选 |

**两组交接。** 1430 和 1432 沿用 1428 的锁。027 可与 1438 同时开工，双方以原锁为对照。两案都交付后才具备评估新包采用的输入。若影响已冻结结论，保留原始差异、按受影响范围重锁重放并演练旧版恢复，不能以候选通过消除原版失败。1439 与上述升级互不依赖。1438、1439 的 Spark 交件不等于 Parser-021 可归档。

**共享文件。** 1430 先维护事件驱动、`native.rs` 和 `m4/mod.rs` 的注册。1432 的新消费测试在合流时接入。1438 与 1439 同时涉及 `aac-source-frontend.md`，各自只沉淀外部装配或手写重建小节，由后合入者核对两段。多案同步发生时只用各自的提交、target 与材料目录，重型验证错峰。

<a id="workflow"></a>

## 5. 研发线操作与验证

1. **记录基面。** 指定两端迁移负责人和目标冻结点，登记 `auto-lang/master`、`aace-dev`、`auto-parser/main` 与需要的 `auto-down` 提交、依赖锁、编译器/生成器、GrammarId、配置与生成摘要。首次建线按 [Design 78](../78-v06-aace-and-product-architecture.md#aace-dev) 办理，后续从已验集成点继续。分支名不能代替提交身份。
2. **独立专树。** 语言仓按已分配编号建 `plan-<NNN>-dev`，显式指定 `aace-dev` 为起点。现有 [new-wt-group.sh](../../../scripts/new-wt-group.sh) 固定 `master`，不直接用于此分支。Parser-021 沿用 `plan-021-dev`，Parser-027 另用 `plan-027-dev`，各组配只读语言仓提交。语言案反向消费指定 Parser 提交。各组用同级真实检出，禁止链接。沿用各仓材料登记、独立复审、移除前守卫和清理规则。
3. **Spark 本机验证。** Parser 按其计划执行生成、AV 和差分验证。语言仓以 [1395 的复建命令](../../reports/plan-1395.md) 和 [固定组](../../../scripts/test-groups.toml) 为起点。前端与存储选 `cargo t ace-aac ace-aac-frontend ace-aac-incremental`，增补实际受影响的语义、HIR、AV、直接 AC、A2R 及集成测试。改动原生入口按 1406 预制后补 `ace-aac-host`、`ace-aac-bridge`、`ace-aac-gen1` 的适用用例。旧固定组未执行生成版时须加入真实入口和反控。`ace-aac-syntax` 的 Windows 专项交 M4-W，空集和排除单列。
4. **分批合入。** 生成器回 `auto-parser/main`，语言实现回 `auto-lang/aace-dev`。复审记录列出输入、实际路径、首次失败、差异归属、复验、合入点与两端影响。任一项失败时保留已验组合，仅阻塞相应采用。主线同步后按差集重跑，禁止更改 M3/M3.5 已冻候选。

<a id="exit"></a>

## 6. 正式签收

- **前端与语言矩阵。** 接 [1375](../../reports/plan-1375.md) 和[语言矩阵](../../specs/auto-test-case/language-feature-matrix.md)，按实际配置复核四个 Overlay、八门示范语言及真实工程。共同能力逐字节核 CST、十列 AST、诊断和原位置，再核绑定、类型与受检结果。新能力保留独立判据。`AC-SCOPE-PYTHON` 的 67 项按 [Gen1 外部服务归类](../../../crates/auto-test-cases/src/ac_gen1.rs)单列。
- **平台与候选。** [1418](../../plans/archive/1418-m3-language-candidate-acceptance.md) 的 J01 交件不涵盖 GUI。远端产品线 `origin/master@1f018a591` 已归档 1419，M3 为有条件联合签收。按该版 `docs/reports/plan-1419.md` 核 J01、D06 和 OS-109 转交差异，保留原失败和未验项。接 [1420](../../plans/1420-m35-joint-milestone-signoff.md) 后再核 M3.5 采用差额。1425 在 Spark 遇到的 `ace-source` Windows 静态库问题单列，原组、真实 LSP 进程和 IDE 交 M4-W，Aunix x64 实际装载、UI 和 Wayland 事件交 M4-A。
- **同版签收。** 宿主接入计划和两端迁移案在输入明确后由 Spark 按主办仓取号。两端沿用同一冻结候选。必验缺项、未解释差异或回退未验证时保持未签。M7、M8 仍分别负责自举与生产接管。
