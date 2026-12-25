---
plan_id: PLAN-1455
status: archived
feature_name: "M4 主线合流计划"
author: [Codex]
created_at: 2026-12-24
updated_at: 2026-12-25
plan_revision: 2
priority: P1
depends_on: [PLAN-1454]
supersedes_spec_components: []
new_spec_components: []
touched_goals: []
affects: []
current_step: 7
total_steps: 7
---

# [PLAN-1455] M4 主线合流计划

## 0. 变更摘要

**P1 · r2 · archived 7/7 · 已合入 `master@67eb8bdc2defc925d49ea54789cf313f9e0f42ef`（2026-12-25）。** [1454 r3](1454-m4-aace-joint-signoff.md) 已签收归档 7/7。只在 Spark Linux ARM64 完成 `auto-lang/aace-dev` 合回 `master`。M5～M8 后续 AACE 研发统一从 `master` 分专树并合回，`aace-dev@a62544e3e8` 只读保留。生产默认保持 RACE，正式替换归 M8.5。[报告](../../reports/plan-1455.md) · [复审](../../reviews/plan-1455.md)。

**在途交接（2026-12-25）。** V-01 区分已交 1439、1441～1444 与[提前开发的 1457～1459](../../design/strategy/v06-m5-delivery-roadmap.md#migrate)。三案均在 `80670887db` 基础上完成 T-01～03，当前工作提交依次为 `f08b63eefe`、`29e436da12`、`901855a5b6`。T-01 核实三案专树、起点、工作提交及风险，未纳入任一父或合流候选。V-05 对照 [1456](1456-m4-aace-baseline-reconciliation.md) 两线核准清单，按合流树最终文档与合同复验。AC-07 记录实际 `M2=67eb8bdc2d` 和生效状态，交各案在原树迁移复验。

**[第三批交接](../../design/strategy/v06-m5-delivery-roadmap.md#third)（2026-12-25）。** 1463（`5961a0062f`）、1464（`a62544e3e8`）的提前起点为 C4 `a62544e3e8`，只登记进度、W 与移交人。Parser-028、UI-292 在外仓独立验收，未改变 `c72274ca` 与 `5edaca1e`。初版候选 `237459d8fd` 的第一父 `509f1c99a4` 已落后，已按 §5.3 在最新 `P2=1f185ec173` 重建 `M2=67eb8bdc2d` 并完成独立终审与落地。

## 1. 目标

- 主线保留双方提交历史、M3/M3.5 产品行为、M4 签收范围与已交付的 M5 成果。给出可复建、可撤销的合流提交。
- 默认构建、安装和调用不新增 AACE 准备依赖。显式研发入口可独立复现 M4 结果，缺件、错代或损坏可识别。
- 交付一份基面迁移清单，列明在途案去向、旧分支保留条件、故障恢复与重试方法。

## 2. 架构方案

以冻结的 `master` 提交 P 为第一父、已验 `aace-dev` 提交 D 为第二父，在专树形成唯一合流提交 M。先验证 M 和撤销路径，独立复审及冻结验证通过后再快进主线。主线落地复核通过并登记前不切换开发基面。合流只改变源码集成方式，保留独立的产品和研发入口、工具、缓存及验收流程。

## 3. 技术栈

Git 双父合并、第一父撤销、Spark 原生 Rust/Cargo 与 [固定测试组](../../../scripts/test-groups.toml)、Gen0、Gen1 `debug`（AC → Cranelift）与 `release`（A2R → Cargo）、生成前端和真实 UI 宿主。复用 1454 冻结的同级仓检出、工具链、用例及预期。

## 4. 需求分析与背景调查

依据 [Design 78](../../design/78-v06-aace-and-product-architecture.md#m4-mainline)、[M4 实施顺序](../../design/strategy/v06-m4-delivery-roadmap.md#mainline)、[M5 交接](../../design/strategy/v06-m5-delivery-roadmap.md#base)、[仓规 §2](../../../AGENTS.md)、[规范总览](../../specs/overview.md)、[AAC 前端](../../specs/auto-ac/aac-source-frontend.md)和 [M3/M3.5 冻结清单](../../design/strategy/v06-m3-m35-execution.md#joint-tag)。

- 立案前 `master@830db65d38` 与 `aace-dev@8472c2b47a` 的共同祖先为 `3e839ef02e`。研发线除 `aac/` 和 `tests/aac-syntax/` 外，已改 `Cargo.lock`、`.config/nextest-full.toml`、`crates/{syntax-grammar,lowering,native,av,a2x-rust}/` 等共享路径。主线有 1436、EOF 等参考修复。以上仅供查差，禁止以立案时的分支尖端代替 1454 实际版本。
- 两线在上述提交都新增了 `docs/reviews/` 下 1431、1432、1440、1443、1444、1448 的同名复审文件。1432 内容相同，其余五份有差异。尤其要保留主线 1440 r2 第二阶段的复审。锁文件核 `crates/a2r-std/Cargo.toml` 的 `chrono` 以及 `tests/aac-syntax/Cargo.toml` 的 `ace-artifacts`、`auto-test-case`，按冻结时两份清单逐项验证。执行时重算完整差额。
- 必读 1454 归档正文、独立复审、报告及签收组合。核 1449～1453、UI-289～291、采用的 Parser 版本、1439 和 1441～1444 的实际交付。1454 未通过、只完成实现、缺少可复建组合或仍有阻断项时不开工。1455 不反向阻塞 1454。
- 只改语言仓合流所需的冲突解法、兼容接线、验证及交接文件。外仓按冻结版只读消费。产品缺陷、新接口、跨仓功能修复分别交原责任方。禁止借本案更换默认实现、启用全产品双轨、退役 RACE、改发行标签或删除远端分支。

## 5. 详细设计

### 5.1 冻结与专树

1. 协调在途负责人，核对本地与上游两线差额、未提交工作、计划状态及占用的专树。记录 P、D、共同祖先、1454 实际签收点、各仓锁和工具摘要。逐项列出签收点至 D 的变化及采用依据。未复审、未验或归属不清的工作先隔离或等责任方交付，不能直接合入最新分支头。
2. 保全 P、D 的可恢复引用和已验工具、制备清单，核验可从指定版本复建。安排合入窗口，暂停两线相关写入，主检出仍按仓规记账。若期间有取号、计划进度或其他提交，按 §5.3 重新冻结。
3. 显式从 P 建立 `plan-1455-dev`。仅在该专树运行 `git merge --no-ff --no-commit "$D"`，逐项审核再提交 M。核对两侧独有变更、自动合并和手工解冲突的结果。共享文件指定唯一负责人，按依赖源重建并解释锁差额，禁止整侧覆盖或夹带无关升级。
4. 保持 `master` 的取号簿、归档终态、既有产品修复、批次和标签，保留研发线对应的代码、测试、复审及规范。按计划版本、复审阶段和受审提交逐份核对 §4 的同名记录，保留双方独有证据。核 `docs/specs/` 与交付来源，防止旧版覆盖新版。保留原测试样本、资源预算、平台条件和拒绝用例。
5. [AAC 路线](../../design/strategy/aac-delivery-roadmap.md#frontend)受 1044 合同约束。按候选中的真实消费关系核对分支说明，涉及身份变化时交基线维护方逐项审核并在冻结前交付，禁止为通过测试自行改写摘要。

### 5.2 隔离与恢复

- 产品验证使用干净环境、独立 target 和缓存，不暴露 AACE 工具目录或预制件。以 P 的真实入口、依赖图、运行路径、诊断、输出和副作用为对照。AACE 使用独立工具及目录，显式选择并核实际生产者，不能在失败时偷用 RACE 结果。
- **落地前失败**时停止快进，未提交合并可在本案专树中中止。保留首败和 P、D，解除冻结后沿用原分工。不得改写共享引用或丢弃他人工作。
- **落地后出现默认路径变化、共享回归、漏合、误用缓存或无法复建**时暂停相关合入，隔离失效产物。查 M 之后的依赖，按逆序处理受影响的后继改动，保留无关提交。在当前主线起点的隔离专树执行 `git revert -m 1 "$M"`，逐项解决冲突、复验并独立复审，以新提交恢复主线。回到 P 对应的 RACE 工具、锁和可用制品，保留后续独立修复。若旧分支已退役，按保留的 D 恢复研发分支。核 D 仍可复建后恢复 `aace-dev` 分线研发，回填实际撤销点和在途案去向。若本案已经归档，另案记录恢复结果，不重开归档计划。禁止强推、硬重置共享分支或修改已签收标签。
- 若恢复也失败，维持冻结并使用上次已验产品组合，交主线和故障模块负责人处理，不能宣告回退成功。重新合流须明确修复提交，复核已撤销的改动如何重新引入（如撤销回退并带上修复），重走本案验证。Git 仍记得 D 的祖先关系，单纯再次合并 D 不会恢复被撤销的内容。

### 5.3 落地与交接

1. 复审后在最终窗口核两端仍为 P、D。若含本案簿记在内的任一父提交已变化，暂停快进，更新基面并重建候选。单纯簿记也须核对父链、树差额和身份依赖，说明可复用证据。涉及源码、测试、依赖、生成包或冻结输入时补复审并重验受影响项。最终结论绑定实际 M，窗口内后续记录在落地后补入计划，避免记录本身反复改变父提交。
2. 专树验证通过、主检出干净且 `master` 仍为 P 后，仅以 `git merge --ff-only "$M"` 接收原提交。核实际父链、树和关键入口，再登记 M、生效点与两线去向。若已发布共享引用，回退同样通过经复审的新提交传播，禁止改写远端。
3. 更新 [M4 主线合流状态](../../design/strategy/v06-m4-delivery-roadmap.md#mainline)、Design 78、设计索引、M5、平台表、版本路线和开发规约。将已合入、仍在途、待迁移工作按计划号和负责人列清。在途案保留原专树，按新基面核差额、更新计划并补验后合回，禁止双写。新案从 `master` 独立建树。
4. `aace-dev` 只读保留，确认 D 及待交提交均已覆盖、无独有工作或依赖专树、恢复引用与工具可用，经负责人确认后再单独退役。分支清理不作为本案验收前提。M5～M8 仅 Spark。按 [M8.5](../../design/strategy/v06-m4-m13-platforms.md#m85) 依次进行 Spark 双轨、Spark 上的 Aunix ARM64、Windows x64、VMware Aunix x64 与联合批准替换。

### 规范增量

本案按原样集成已复审的契约，不新增用户可见行为、语言语义或实现选择接口，无新增 SD 项。对照 D 和 P 的现行模块规范，核实交付来源及冲突解法。若必须改变契约，停止相关集成，由责任方先完成相应设计和计划。上节分支与进度记录单独维护。

## 6. 测试设计

以下均未执行。命令中的 P、D、M 用实际完整提交标识。对照、候选、恢复在本案专树分阶段使用独立目录和工具，验证时不借用主检出产物。逐项保留命令、版本、实际执行数、排除、首败、重放、时长与结果。

| 用例 | 操作与独立判据 | 验收 |
|---|---|---|
| V-01 | 核 1454 的归档、复审和报告。用 `git worktree list --porcelain`、`git merge-base "$P" "$D"`、`git log --left-right --oneline "$P...$D"` 与两侧 `git diff --name-status` 查清差异。模拟研发头多一个未核提交，必须阻断直接采用 | AC-01 |
| V-02 | 以 `git rev-list --parents -n 1 "$M"` 核父序恰为 P、D。对两父分别运行 `git diff --stat`、`git diff --check` 和逐文件复核，核对冲突表、取号与归档、模块规范、依赖锁、测试组与实际编译闭包。`cargo metadata --offline --locked --format-version 1` 必须成功，禁止漂移锁 | AC-02 |
| V-03 | P 与 M 分别使用隔离环境，不设置 `AAC1053_GEN1_DIR`，不提供 Gen1 预制目录，独立运行 `cargo build --offline --locked -p auto-lang --bin auto-case`、`cargo t`、`cargo t ace-spark-av ace-spark-a2r auto-ace-config`。按 1454 的 RACE 对照入口重放同一组正常和错误工程，核实际加载来源、诊断位置、输出和退出码。无 AACE 工具仍能构建和执行，默认 SDK、安装清单和普通测试不新增 AACE 依赖 | AC-03 |
| V-04 | 在 M 按 1454 §6 V-01～04 实际命令重建 1451 包，重验 1452 七类语义、1453 增量与损坏恢复。按 1449 分目录制备 `debug`、`release` 并分别设置 `AAC1053_GEN1_DIR`，重放 1430 事件与 1446 形参、错误与陷阱。验 LSP 错误修复清空、AGE `(7,7) → (12,5)`、组件多载荷顺序和一次求值。换错生成包、去掉生产者、输入过期会话必须具名拒绝且保旧 | AC-04 |
| V-05 | 核共享语法、1436 与 EOF、降层、AV、原生和 A2R 两侧差额及 1439、1441～1444 的受影响入口。按 1454 V-05 重核 [AAC 1044 身份和 Web 历史基线](../KNOWN-DEBT-AND-RISKS.md)，核 985 冻结段、缺行与篡改拒绝。不得直接抄摘要、减样、把旧失败记成通过 | AC-02、04 |
| V-06 | 落地前在干净专树临时分离到 M，执行 `git revert -m 1 "$M"`，以 `git diff --exit-code "$P" HEAD --` 验无后继时源码树完全恢复，重跑 V-03 的关键构建与正反例。核 D 可独立复建，切回本案分支并核仍指 M。演练不移动共享分支。真实回退另核后继独立改动仍在 | AC-05 |
| V-07 | 复审者重验父序、两侧共享差额、一次无预制默认运行、一次显式错代拒绝和撤销结果。落地后记录主线实际提交与 M 的树身份，从该提交在专树重放两种入口及关键宿主，复核迁移清单和停用旧写入口的条件 | AC-06、07 |

**冻结验证。** work 和 review 先按改动及反例选组。merge 在最终 M 运行受影响完整并集，含 V-03 和下列入口，按实际交付补充共享消费者及 1454 三个 UI 专测与负控。

- `cargo t ace-syntax ace-semantics ace-lowering ace-native ace-av ace-a2x`
- `cargo t ace-aac ace-aac-frontend ace-aac-incremental`，按 1454 制备和适用范围运行 `cargo t ace-aac-gen1 ace-aac-host ace-aac-bridge`。Windows 专项、空集、未启用、未执行单列，Spark 实际交点须有可观测结果。
- `cargo t auto-test-cases case-pilot`，按 V-05 执行适用的 `cargo t web-delivery-controls`。核上次批次 `covered_commit` 与 1454 里程碑收据。`cargo t all` 仅按仓规到期在 Spark 主检出单实例执行，分清覆盖的提交。不可用旧主线批次替代 M 的验证。

## 7. 验收标准

- AC-01 · work · 1454 签收通过并归档，P、D、签收点与回退组合可重建，所有差额和在途案可归责，未验提交不得进入候选。
- AC-02 · work · M 父序和树内容正确，共享改动、锁、规范、测试及计划记录逐项对账。保留 M3/M3.5 和已验 M5 工作，未篡改历史收据。
- AC-03 · work · 干净环境的默认 RACE 构建、执行与测试不依赖 AACE，真实程序行为和默认交付依赖无未解释退化。
- AC-04 · work · M 上显式 AACE 及共享消费者复验通过，两种模式和三类真实宿主有独立预期及拒绝反例，必验失败清零。
- AC-05 · work · 撤销演练恢复 P 的树与产品行为，D 可继续独立工作。能说明后继改动保护和重新引入已撤销内容的步骤。
- AC-06 · review · 独立核验 AC-01～05 和 V-07，检查遗漏、延期、规避、告警与证据有效性，记录最终提交和未验平台。
- AC-07 · merge · 冻结并集通过，主线实际接收并复核 M 后才登记生效。移交在途案和恢复依据，旧分支保留，M5～M8 及 M8.5 范围不变。已回退时不得按合流成功归档。

## 8. 执行步骤

满足 §4 后，在 Spark 将 P、D 设为 T-01 核准的提交，执行 `git worktree add -b plan-1455-dev "$HOME/.codex/worktrees/lang-1455/auto-lang" "$P"`。全程仅用该专树，真实同级依赖不建链接。登记 `~/autostack/plan-artifacts/plan-1455/`，专用材料和外置缓存只写该目录。按任务号在本计划和可用的任务跟踪器登记，证据摘要回填 §9。

- [x] T-01 · work · 接 1454 归档、复审与报告，核 §4 前置、两线历史、所有在途专树，登记 P、D 和恢复清单，建专树。V-01，AC-01。
- [x] T-02 · work · 接 T-01，按 §5.1 形成 M，复查 `Cargo.lock`、共享 crate、测试选择、`docs/specs/` 和 `docs/plans/`。V-02、05，AC-02。
- [x] T-03 · work · 接 T-02，在 P 和 M 的干净环境分别验证 `crates/auto-lang/src/bin/auto-case.rs` 构建、默认及实际产品路径。V-03，AC-03。
- [x] T-04 · work · 接 T-03，核 `aac/`、`tests/aac-syntax/`、`tests/incremental/`、共享后端与 1454 三类宿主，复验正反例和基线。V-04、05，AC-02、04。
- [x] T-05 · work · 接 T-04，在同一专树演练第一父撤销和恢复，登记回退命令、工具、结果与重试条件。V-06，AC-05。
- [x] T-06 · review · 接 T-05，复核两父与实际内容、独立重放关键观察及反控，写 `docs/reviews/plan-1455.md`（新增）。V-01～07，AC-06。
- [x] T-07 · merge · 接 T-06 通过，复核最终提交、冻结并集与批次归属，快进并验证主线，按 §5.3 更新路线与规约，写 `docs/reports/plan-1455.md`（新增），归档和守卫清理仅限本案专树与材料。V-01～07，AC-07。

## 9. 复审记录

2026-12-24 · stage: new · PLAN-1455 r1 · outcome: pass · next: 待 1454 联合签收通过并归档后 work / T-01。用户同意在 `master@830db65d38` 的 [1454 §4～7](1454-m4-aace-joint-signoff.md) 之后单列 M4 主线合流计划，沿用 M5～M8 仅 Spark 和 M8.5 正式替换的安排。Spark 取号提交 `13209632bd`。本次仅立案和更新文档，未执行 §6、未合分支。

**1456 合流冲突说明（2026-12-25，由 1456 写入）。** 两父现已各带 1456：`master@802916714b`（`2a73289e1f`）、`aace-dev@a6e6c78749`。合流时 `crates/auto-lang/test/cases/ace-m2/aac-baseline-1044/contract-profile.tsv` 的 `design59`、`roadmap` 两行与 `crates/auto-test-cases/src/aac_baseline.rs` 测试模块会冲突。合同表取主线（`E4FF…` / `31CB…`，合流后两份文档即主线字节）；测试模块两线的助手与测试名逐字相同，仅注释和过期值清单不同，取并集（届时两份清单里的值全部过期）。合流树必须重跑 `cargo t auto-test-cases case-pilot`，不能用任一父的结果。见[报告](../../reports/plan-1456.md)。

**2026-12-25 · 开工前核对。** 当前可进入 work / T-01。[1454 终审](../../reviews/plan-1454.md)通过，[C4 签收报告](../../reports/plan-1454.md)已归档。签收点 `aace-dev@a62544e3e8`，UI 消费侧 `5edaca1e`，生成器 `c72274ca`。`master@4434860b59` 只标识上次批次覆盖范围，P、D 及其差额由 T-01 现核。

**2026-12-25 · stage: work (r2) · T-01～T-05 完成。** 冻结 `MB=3e839ef02e`、`P=509f1c99a4`（初版 `M1=237459d8fd`）、`P2=1f185ec173`、`D=a62544e3e8`（PLAN-1454 C4）。`M1` 验证暴露 `config-document` 3 行 PLAN-1436 EOF trivia 属主差异（`master` `e0ed4efab2` 含 `self.stack.len() == 1`，冻结 `auto-parser@c72274ca` `aace_codegen.rs:5260` 缺 `top == 0 &&`）。经用户裁定选项 1（r2），仅对 `config == "config-document"` 两处调用点接入精确 3 行守卫 `assert_config_document_cst_parity_or_1436_eof_trivia` + 拒绝单测 `v01_config_document_1436_eof_trivia_guard_rejects_other_diffs`（`0.0056 s`），在 `docs/plans/KNOWN-DEBT-AND-RISKS.md` 登记 `D-M4-1455-AUTOPARSER-1436-EOF`，并在 `P2` 重建 `M2=67eb8bdc2defc925d49ea54789cf313f9e0f42ef`。10 处冲突按规范解决，`Cargo.lock` 4 边离线校验通过，零 `specs.json` 写入。V-03 干净 RACE 全绿（`cargo tree` 差额为空、`auto-case` `EXACT_MATCH`、`daily` 74、`a2r-std` 120、`ace-spark-av` 4、`ace-spark-a2r` 19、`auto-ace-config` 1、`case-pilot` 45）；V-04 显式 AACE 全绿（Gen1 `release` `28f1aeb3…` 与三套前端均与 C4 一致、1451 8/8 复建、1449/1450 `debug`/`release` 各 84/84、`m4-project-check` 22/22、24 包回放、`incremental` 串行 17/17、`session_restore` 12/12、`store` 12/12、`m5-frontend-cache` 23/23、1442 SDK 10/10、UI-289/290/291 各 10/10、真实 `auto-lsp` 探针 7/7）；9 组冻结并集 `union-results-r2.json` 801/801 `gate_passed=True`（`source_state=dd3fafa0…`）。T-05 撤销演练 `72ea96bbb4` 对 `P2` 零字节差异（exit 0）。

**2026-12-25 · stage: review · PLAN-1455 r2 · outcome: pass · reviewed_commit: `67eb8bdc2defc925d49ea54789cf313f9e0f42ef`。** 独立终审子代理完成 V-01～V-07 核验并写 [docs/reviews/plan-1455.md](../../reviews/plan-1455.md)：AC-01～AC-06 `pass`，无阻塞发现（观察项 O-1～O-3 非阻塞）；独立重放 `auto-case lint`、`case-pilot` 45/45（19.421 s）、`baseline-a2r` 拒绝（`rc=3`）、`m4-project-check` `config-mismatch` 拒绝（`rc=2` 空快照）、r2 守卫单测与两项 `config-document` 及第一父撤销演练 `462ce48420`（exit 0）。已知非 PASS 项单列（`D-M4-1455-AUTOPARSER-1436-EOF`、`D-BATCH-1440-WEB-MIGRATION-HISTORY-PIN` 18/19、`ace-a2x` 103/665 非 ok、`ace-native`/`ace-av` 工具缺口与 `ace-native --lib` 57/58、`test_aace_module_dependencies.py` 22/23）。

**2026-12-25 · stage: merge · T-07 落地与生效。** 确认 `master == P2`（`1f185ec173`）且 `aace-dev == D`（`a62544e3e8`）后以 `git merge --ff-only 67eb8bdc2defc925d49ea54789cf313f9e0f42ef` 快进 `master`；核树 `31aff66129d3e2e5ea4967e305ce52518cbf8dd9` 与 `M2` 精确一致，`aace-dev` 仍指向 `a62544e3e8`（只读保留）。V-07 落地后重放：干净 RACE `auto-case lint`（`rc=0`/`rc=2`）+ `case-pilot` 45/45（`6.999 s`），显式 AACE `m4::checked_events` 12/12 + `v01_profile_config_document` 1/1（`0.16 s`），`UI-290 m4_aace_checked_events` 10/10，`m4-project-check` 原始 `M4PC/1` `config-mismatch` 拒绝（`rc=2`，快照为空 `[]`）。发布 [报告](../../reports/plan-1455.md)、[复审](../../reviews/plan-1455.md)并同步 7 份 §5.3.3 文档；在途迁移清单见报告 §4（1457 `f08b63eefe`、1458 `29e436da12`、1459 `901855a5b6`、1463 `5961a0062f`、1464 `a62544e3e8`；Parser-028、UI-292 外仓独立）。批次回归核对：`docs/plans/.last-batch-regression.json` 已覆盖 `master@4434860b59`（1454 里程碑），1455 非 10 的倍数不新增触发。

**2026-12-25 · 守卫清理与登记收据。** 文档与归档提交 `b591c02edf4b769eba807f322f41cfb87e717759`。守卫校验通过（6 棵专树均 `dirty=0`、`symlinks=0`，无活动进程占用）：已通过所属父仓 `git worktree remove` 移除 `/home/zpm/.codex/worktrees/lang-1455/auto-lang` 及 `/home/zpm/.codex/worktrees/lang-1455-ui/{auto-down,auto-lang,auto-parser,auto-ui,auto-web}` 并删除空组目录；验证祖先关系后仅删除 `plan-1455-dev`（曾为 `67eb8bdc2d`），**`aace-dev` 仍只读保留于 `a62544e3e83b3881a8a265ec37bd3101fc8ea1fb`**。`/home/zpm/autostack/plan-artifacts/plan-1455` 删除前核验并解绑 2 条内部测试符号链接（`v04/m4ce-ext-{debug,release}/wrong-package-gen1/aac1053-compile.exe` 指向同目录 `gen1-m/{debug,release}/aac1053-compile.exe`），确认 `symlinks=0` 后删除 **241,820 文件 / 18,116,982,507 字节**；`.retention/policy.json` 已更新为 `status: "deleted"`（归档计划在本次收据提交前的 SHA-256 为 `1bc0bb740cf3c17effafc3acba16842fd297de49a23668c60319aa6652931417`，`docs/reports/plan-1455.md` 为 `0303c7e17f81f44bb79dbebefa9b792e02b31e9e3678e0c9502ec6d228a1dca9`，`docs/reviews/plan-1455.md` 为 `9d02f0ca3e31443c6858a95314051305a9724c73675f5b30260627e05024f983`）。未触及 `lang-1457`、`lang-1458`、`lang-1459`、`lang-1463`、`lang-1464` 等在途专树。

## 10. 待澄清事项

无待定的路线决策。1454 已交付实际签收组合，1455 负责人在 T-01 核准 P、D、在途工作及恢复版本。差额未核、冲突归属未定或必验回归未闭时，由相应模块负责人提交修复及复验结果后再推进。
