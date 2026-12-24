---
plan_id: PLAN-1456
status: archived
completion_kind: delivered
feature_name: "M4 · AAC 1044 基线核准与双分支修复"
author: [Codex]
created_at: 2026-12-25
updated_at: 2026-12-25
plan_revision: 1
priority: P0
depends_on: [PLAN-1416, PLAN-1445]
supersedes_spec_components: []
new_spec_components: []
touched_goals: []
affects: []
current_step: 6
total_steps: 6
---

# [PLAN-1456] M4 · AAC 1044 基线核准与双分支修复

## 0. 变更摘要

**P0 · 与 1454 同步开展。** 闭合 [D-BATCH-1440-AACE-DESIGN59-PIN](../KNOWN-DEBT-AND-RISKS.md)。1454 可同时核其他交件，签收前必须取得本案已验结果并复核差额。

## 1. 目标

在各自真实版本上恢复 1044 的 11 项身份核验，保留 PLAN-985 原始收据与拒绝能力。给 1455 一份可复查的合并决议，防止合流时用错分支的摘要。

## 2. 架构方案

一个计划、一棵专树、两个分支基面顺次处理。对主线和研发线各生成只属于本线的最小修复提交。按文档承诺逐项审核后才允许重新绑定。1454 负责签收，1456 负责修复，Web 历史对象由治理维护方单独处理。

## 3. 技术栈

Spark Linux ARM64，Rust、TSV、SHA-256、Cargo 固定组和隔离快照。M4～M8 不安排 Windows 或 Aunix 验收。产品默认保持 RACE，正式替换归 [M8.5](../../design/strategy/v06-m4-m13-platforms.md#m85)。

## 4. 需求分析与背景调查

[Design 78](../../design/78-v06-aace-and-product-architecture.md#m4-baseline-repair) · [M4 修复与签收](../../design/strategy/v06-m4-delivery-roadmap.md#baseline) · [规范总览](../../specs/overview.md) · [当前契约](../../specs/auto-ac/aac-baseline-and-subject.md)

[1416](../../reports/plan-1416.md) 与 [1445](../../reports/plan-1445.md) 规定核准过程。[1450 批次](../.last-batch-regression.json) 在 `master@b49e2b148c` 上两组合计 37/44。当前 [1044 合同](../../../crates/auto-lang/test/cases/ace-m2/aac-baseline-1044/contract-profile.tsv) 在 `42e84986f5` 的 Design 59、AAC 路线图分别为 `1345DE82F8F2A4FF → E4FF16CA7A1D0DDE`、`AD89A6904D953C7A → 31CBADF9B3659172`。`80670887db` 上 Design 59 一致，路线图 `788A30D4072F37B0 → EC482BCCD7D5BA0D`。箭头右侧是立案观察值，不代表已批准写入。

启动时登记 [1454](../1454-m4-aace-joint-signoff.md) 已用输入和签收窗口。`depends_on` 表示核对历史交付，研发线未带 1445 的路线反控，不能整案移入。核查 [校验器](../../../crates/auto-test-cases/src/aac_baseline.rs) 的 `check_path_pin`、`check_a_receipt_pin` 及对应测试。

## 5. 详细设计

1. 先从当前 `master` 的 P 建树，只处理 `contract-profile.tsv` 与 `crates/auto-test-cases/src/aac_baseline.rs` 的必要反控。保存本线提交 P1 和原始失败。树干净后在同树从研发线 D 显式创建 `plan-1456-aace-dev`，独立生成 D1。禁止把 P1 直接套在 D 上，两线不互相合并。
2. 分别定位各旧值对应的文档版本，审 `docs/design/59-aac-native-bootstrap-and-compiler-subject.md` 与 `docs/design/strategy/aac-delivery-roadmap.md` 的历史差异。列主体、资格、阶段、资源、平台承诺的保留与变更依据。仅接受已获批准且不削弱 1044 的变化。禁止改文档凑值、运行时自更新、放宽校验、改写 M2/M3 收据。
3. 采用值绑定文件原始字节，保留完整摘要和旧新版本依据，身份表按原格式存前 16 位。保留 985 的前 6217 字节及完整摘要，不能改成整篇新摘要。只在临时副本做负控，结束核原文件未变。
4. 一份独立复审分别覆盖 P1 与 D1。各线最终门通过后由同一负责人协调对应落点，主线只接收产品基线维护提交，研发线只接收 D1。冻结期间不移动已验引用，向 1454 交两组新旧提交并在协调窗口重新冻结，重验 V-05、所有身份相关输入及受影响交点。已采用一线、另一线失败要分列，暂停签收，不回写旧收据。
5. 1455 在实际合流树按最终文档字节和承诺重核，不能用任一父的 PASS 代替。若需要新增实质修复，交基线负责人另行处理。退回时只撤销对应修复，恢复旧表和原失败可见性。

**交付记录。** 在两线分别登记旧值、来源、语义结论、新值、复审和落地提交，更新遗留台账、M4 路线与 1454、1455 交接。不改派生索引。

### 规范增量

本案修复既有 1044 合同的内容指纹与拒绝验证，不改变认证资格、资源上限、冻结收据或公开语义，无新增 SD 项。发现承诺变化须暂停采用并交设计裁定。

## 6. 测试设计

均待执行。按本案真实提交准备独立依赖、工具与输出根。以下给出入口和判据，原样本、预算和平台条件保留。空集、跳过及工具准备失败单列。

| 用例 | 操作、输入与独立判据 | 验收 |
|---|---|---|
| V-01 | 两基面各运行 `cargo t auto-test-cases case-pilot`，逐项读 11 行、文件来源和拒绝顺序。`git log -p -- docs/design/59-aac-native-bootstrap-and-compiler-subject.md docs/design/strategy/aac-delivery-roadmap.md` 核批准记录，用 `sha256sum` 独立复算。首个失败不能掩盖其余失配。 | AC-01 |
| V-02 | 两文件分别注入确实过期的历史值、改一字节、删对应行。研发线 Design 59 原值本就匹配，须另选已失效的历史值。逐项断言报告正确键、未被另一行先拒。恢复后放行。保留主线 `roadmap_pin_rejects_stale_tampered_or_missing_row_and_restores`，为研发线补等价反控。 | AC-02 |
| V-03 | 对 985 冻结段篡改和截短应拒绝，按原契约仅在尾部追加不得改变冻结段判定。对照完整原摘要和字节数。跨线误用不同的路线摘要应拒绝。 | AC-02 |
| V-04 | 从 P1、D1 分别重跑两组，按本线原清单与新增反控对账，列首败、修复后明细、遗漏和排除。与原 1450 主线 44 项比对，不以固定总数替代新增测试。 | AC-03 |

两线均用 `cargo t auto-test-cases case-pilot`，只在各自专树阶段运行。Web 组不计入本案通过数。 work、review 定向验证，merge 在最终受审提交核受影响固定组并集与必要消费者。按 `covered_commit` 对账到期批次，`cargo t all` 仅按仓规在 Spark 主检出单实例运行。

## 7. 验收标准

- AC-01 · work · 各线 11 项均有独立来源与承诺审查，未批准差额为零。
- AC-02 · work · 两线拒绝和恢复反例均有效，985 冻结段不变。
- AC-03 · work · 两条线的目标组分别通过，交接列出拟采用提交、未覆盖范围及 1455 的冲突处理依据。
- AC-04 · review · 独立核对 AC-01～03、源码差额、契约、告警和未验项。重放两线各一处失配、伪造路线图和 985 冻结段。记录受审提交，不能以自测摘要代替。
- AC-05 · merge · 两线的冻结验证、独立采用与 1454 差额交接可追溯，未关闭的外部问题单列。无未解释的必验失败。

## 8. 执行步骤

从已记录的 P 显式建主线修复分支。按 §5 在同树顺次切换两个私有分支。专树 `~/.codex/worktrees/lang-1456/auto-lang`，分支 `plan-1456-dev`。Spark 主检出仅做计划簿记、接收已审提交和规定批次。登记 `ART=~/autostack/plan-artifacts/plan-1456`，材料和外置缓存只写本案目录。真实同级依赖不建链接。任务跟踪器和 §9 按任务号记录命令、提交、首败、复验、执行和排除数、耗时及证据摘要。

- [x] T-01 · work · 接 §4，在干净专树顺次检出 P、D 重现两线问题，恢复主线私有分支，核 1044 表、源码和历史并登记差额。 V-01，AC-01。
- [x] T-02 · work · 接 T-01，按 §5 核准主线，补齐 Design 59 反控并提交 P1。 V-01、02，AC-01、02。
- [x] T-03 · work · 接 T-02，保存 P1 后切换研发基面，独立核准路线并补反控，提交 D1。 V-03、04，AC-02、03。
- [x] T-04 · work · 接 T-03，在同树顺次验证 P1、D1 的 V-01～04，分别冻结候选，交两线清单与冲突说明。 AC-01～03。
- [x] T-05 · review · 接 T-04，独立重放 §7 指定用例，复核 §5，写 `docs/reviews/plan-1456.md`（新增）。AC-04。
- [x] T-06 · merge · 接 T-05 通过，按 §5 在两线分别接收对应提交，交 1454 核对，写 `docs/reports/plan-1456.md`（新增），更新路线、归档、守卫清理本案专树和材料。AC-05。

## 9. 复审记录

2026-12-25 · stage: new · PLAN-1456 r1 · outcome: pass · next: work / T-01。用户已同意以 `master@42e84986f5` 的 M4 §§6～7、M5 §2 及本轮七案分工立案。Spark 取号 `ee43ccb635`。仅立案，未实施或运行 §6。

2026-12-25 · stage: work · PLAN-1456 r1 · executing 0/6 · 专树 `~/.codex/worktrees/lang-1456/auto-lang`，`plan-1456-dev@b9cef285f2`（P，当前 `master`；自 `42e84986f5` 起仅簿记提交，相关文件逐字节一致）。D = `aace-dev@80670887db`。材料 `~/autostack/plan-artifacts/plan-1456`（owner：本案，在途）。开工时 `lang-1454-ui` 专树占用 cargo，按规等待后再启动本案构建。

T-01 首败（`sha256sum` 按文件原始字节逐项，不靠校验器首败）：
- 主线 P：11 项中 8 项源码/规范身份一致；`design59` 钉 `1345DE82F8F2A4FF` 实 `E4FF16CA7A1D0DDE`；`roadmap` 钉 `AD89A6904D953C7A` 实 `31CBADF9B3659172`。M2-A 收据前 6217 字节 `045340642830E6B0…767665` 两线均一致（整文件 19946 字节，整文件摘要不参与判定）。
- 研发线 D：`design59` 一致；`roadmap` 钉 `788A30D4072F37B0` 实 `EC482BCCD7D5BA0D`。研发线合同不含 1445 的 `4ce6e9d041` 路线反控。
- 完整摘要：D59 `1345de82f8f2a4ffa3dde734e997e62e15c5775f415f0b9f8afe3700385a2af9`（至 `8286e2a28c`）→ `e4ff16ca7a1d0ddec9b74852d3bdb59f661f6bea11e8abc8c9dc83ff4ef8762e`（`4b723c63c4`）；路线 `788a30d4072f37b019f1de42d49f971210eba39d5e3d13f24c16bdffa008b1e7`（`3214208317`）→ `ec482bccd7d5ba0dd768d994c3f8260ec5e8c5fb0e6c7b8bcead6cb088fddab9`（`7fc2f7dd76``）→ `ad89a6904d953c7ada4fc6196a7bef98614bfe6571d6a1a6355c35a220f25ac9`（`8286e2a28c`）→ `31cbadf9b3659172610cb136274ed1fe550bd3b45a816b4b2f0fc4a11c440a4a`（`4b723c63c4`）。

2026-12-25 · stage: work · PLAN-1456 r1 · outcome: execution_done · next: review / T-05。专树同棵，两分支顺次处理，互不合并。

| 线 | 分支 | 基面 | 候选提交 | 改动 |
|---|---|---|---|---|
| 主线 P | `plan-1456-dev` | `master@b9cef285f2` | **P1 `1c42220360`** | `contract-profile.tsv` 的 `design59`、`roadmap` 两值及备注；`aac_baseline.rs` 测试模块 |
| 研发线 D | `plan-1456-aace-dev` | `aace-dev@80670887db` | **D1 `a6e6c78749`** | `contract-profile.tsv` 的 `roadmap` 一值及备注；`aac_baseline.rs` 测试模块 |

**采用值与依据（V-01，逐项审 `git log -p`）。**
- 主线 `design59` `1345DE82F8F2A4FF`（`3167f093cf` 绑定，内容延续到 `8286e2a28c`）→ `E4FF16CA7A1D0DDE`（`4b723c63c4`，Design 78 的 Spark 验收与 M8.5）。差额 3 行：v0.6 联合路线注、§4.1 首段的 M8 表述、M8 表一行标题「独立接管」改「Spark 独立候选」。主体、资格、阶段、资源预算及 1044 的 host/target/CT/ABI 行未动。**采用。**
- 主线 `roadmap` `AD89A6904D953C7A`（`4ce6e9d041`，内容 `8286e2a28c`）→ `31CBADF9B3659172`（`4b723c63c4`）。差额 7 行：M5 表由 M5-W/M5-A 改为 M8.5 按站复建；M4～M8 在 Spark 签收、异机消费归 M8.5；M7 清单改为只在 Spark 验自举；生产切换由 M8.5-E 决定；合流行改为从 AACE 隔离输入移除旧实现。均为排期、前置与范围归属，未改 AAC 1044 冻结承诺。**采用。**
- 研发线 `roadmap` `788A30D4072F37B0`（内容 `3214208317`）→ `EC482BCCD7D5BA0D`（`7fc2f7dd76`）。差额 +15/−3：新增「M4 提前接入生成式 Auto 前端」一节、D3 条的 Windows 结果出处、M7 共享层与合流两行说明。**采用。** 研发线 `design59` 一致，不改（`aace-dev` 不含 `4b723c63c4`）。
- 其余 8 项源码/规范身份两线原本一致；M2-A 收据前 6217 字节两线均为 `045340642830E6B0…767665`（整文件 19946 字节）。未批准差额为零；未改文档，未放宽校验，未改 M2/M3 收据。

**反控（V-02、03）。** 新增共享助手 `assert_pin_negative_control`：把全部身份文件拷入临时根，先证原样放行，再逐个把该行值列改写过期摘要（断言以该行开头、`sha256 mismatch`，不被别的行先拒），改 1 字节拒绝，删行具名拒绝，恢复放行，最后核受跟踪文件字节未变。
- 主线：新例 `design59_pin_rejects_stale_tampered_or_missing_row_and_restores`（过期 `1345DE82F8F2A4FF`、`A85FF540C46BF13E`）；1445 的 `roadmap_pin_rejects_…` 保留名称，改经助手，过期值 `AD89A6904D953C7A` 及研发线的 `788A30D4072F37B0`、`EC482BCCD7D5BA0D`（跨线摘要误用拒绝）。原实现用整表 `replace("AD89…")`，重绑后只会改到备注、碰不到值，且按 `:` 切行会切到单位列 `path:sha16`，故必须改写。
- 研发线：补同名等价 `roadmap_pin_rejects_…`（过期 `788A30D4072F37B0`、`702CDC68452CC9B1` 及主线 `AD89…`、`31CB…`），以及 `design59_pin_rejects_…`（本线 `1345…` 仍有效，取确已失效的 `A85FF540C46BF13E`、`9C1280042AD15C33` 与主线 `E4FF16CA7A1D0DDE`）。
- 985 冻结段：既有 `a_receipt_admits_original_bytes_and_appended_records`、`a_receipt_rejects_tampered_bytes_or_rebound_identity`（篡改、截短、改钉、改路径拒绝，尾部追加放行）两线均过。

**实测（Spark Linux ARM64，`cargo t auto-test-cases case-pilot`，nextest，debug/test profile）。** 每次运行前核对机器无其他 cargo 任务；其间 `lang-1454-ui`、1457 等专树的测试间歇占用，累计等待约 2.5 分钟，未与它们并行。

| 运行 | 提交 | 结果 | 驱动耗时 |
|---|---|---|---|
| 主线首败（P） | `b9cef285f2` | 本案未在未改树上重跑；以逐项 `sha256sum` 复算（两值失配）及 1450 批次在 `master@b49e2b148c` 的 37/44、7 红为据 | 未运行 |
| 研发线首败（D） | `80670887db` | 37/43，6 红（`v01`～`v06`），首报 `roadmap` 钉 `788A…` 实 `EC48…` | 13.382 s |
| P1 修复后 | `1c42220360` | **45/45 PASS** | 7.228 s；提交后复跑 7.690 s |
| D1 修复后 | `a6e6c78749` | **45/45 PASS** | 7.278 s |

基线 11 例逐例：两线均通过，0.005～0.087 s；新例主线 0.087 s / 0.070 s，研发线 0.087 s / 0.081 s。主线 45 = 原 44 + 新增 Design 59 例；研发线 45 = 原 43 + 新增两例。排除：134 项由固定组表达式过滤，非跳过。实现过程中本案自造的三处测试缺陷（`unwrap_err` 带参、按 `:` 切行、改写值时多留冒号）均在该次运行暴露并修正，未提交。

**交 1454 / 1455。** 1454 请登记主线 `b9cef285f2`→`1c42220360`、研发线 `80670887db`→`a6e6c78749`，重冻后重跑 V-05 与 `cargo t auto-test-cases case-pilot`。1455 冲突处理：两线助手与测试名逐字相同，仅注释和过期值清单不同（已 diff 核对）；合流树路线为 `31CB…`、Design 59 为 `E4FF…`，两份清单里的值届时全部过期，冲突取并集即可。未覆盖：Web 组与 `cargo t all` 不在本案；1454 的其他交件由其自核。

2026-12-25 · stage: review · PLAN-1456 r1 · outcome: pass · final。独立上下文复审（未参与实现）：两线 11 项身份 22/22 复算一致；自读三份文档差额，判定未触及 1044 冻结承诺；生产校验器与基面逐字节相同；在真实入口重放主线 Design 59 改回 `1345…`（8/11 红且均点名该行）、研发线路线改回 `788A…`（同），伪造摘要拒绝，恢复放行；两线两组各 45/45，11 例逐例 0.005～0.093 s。发现 F-01（low，主线旧摘要来源误记为 `3167f093cf`，实为合流 `5b9fd50dde`）、F-02（info，助手内一处 rustfmt 合并行）、F-03（info，一次只编译的 check 与他树构建短暂并行，由 cargo 锁串行）。F-01 以 `3009b47f18`（仅备注与注释）更正，定向复核 `pass`，主线受审提交改为 `3009b47f18`，研发线仍为 `a6e6c78749`。见 [复审](../../reviews/plan-1456.md)。

2026-12-25 · stage: merge · PLAN-1456 r1 · outcome: pass · archived 6/6。
- **prepared**　`plan-1456-dev` rebase 到 `master@04df5bfa08`（其间仅计划与台账簿记），`git range-diff` 四个提交逐个 `=`；新梢 `802916714b` 上两组 45/45，driver 6.945 s。研发线头仍为 D1 父提交，证据按身份沿用并落地后复跑。
- **landed**　主线 `04df5bfa08` → **`802916714b`**（`--ff-only`，产品提交 `2a73289e1f`，另三个仅复审文档）。研发线 `80670887db` → **`a6e6c78749`**（快进，只含 D1）。落地后研发线两组 45/45，driver 7.612 s。两线不互含对方提交。
- **canonical_verified**　主检出 `802916714b` 上 10 项文件身份逐项 `sha256sum` 一致，收据前 6217 字节未变；无 SD 增量，未改 Design/Spec 正文。
- **archived**　[报告](../../reports/plan-1456.md)、[复审](../../reviews/plan-1456.md)；遗留台账 `D-BATCH-1440-AACE-DESIGN59-PIN` 关闭；M4 路线 §1.3、M3/M3.5 执行表、1454 与 1455 交接已更新。
- **cleaned**　核对 `plan-1456-dev` 已在 `master`、`plan-1456-aace-dev` 与 `aace-dev` 同为 `a6e6c78749`，专树干净且无链接后，移除专树 `~/.codex/worktrees/lang-1456/auto-lang`（25555 文件、3.27 GB）、两条已合并分支、空组目录，以及材料目录 `~/autostack/plan-artifacts/plan-1456`（28 文件、262 KB）；登记表 `.retention/policy.json` 记为 deleted/cleaned，无持有项。本计划用到的输出目录仅此两处。批次回归未到期（1456 非十倍号，M4 未签收）。
- **剩余（非本案）**　1454 重冻后 V-05 与受影响交点复验；1455 合流树重跑两组（冲突取值见报告 §3）；`cargo t all` 周期批次按到期规则另行触发；Web 组与 `e45399a63` 由主线治理方处理。

## 10. 待澄清事项

基线负责人核准每项历史来源。旧值不可追溯、承诺冲突或分支漂移时停止对应采用，补齐依据、重审差额后再推进。1454 不得无依据豁免。
