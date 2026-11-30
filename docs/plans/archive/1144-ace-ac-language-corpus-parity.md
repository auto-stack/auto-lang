---
plan_id: PLAN-1144
status: archived
feature_name: ACE/AC 同源语言用例对账与修复
author: [Codex]
created_at: 2026-11-26
updated_at: 2026-11-29
plan_revision: 3
current_step: 5
total_steps: 7
depends_on: [PLAN-1067, PLAN-1096, PLAN-1140]
supersedes_spec_components: [docs/specs/auto-ac/project.md, docs/specs/auto-test-case/feature-organized-corpus.md]
new_spec_components: []
touched_goals: [GOAL-002, GOAL-016]
affects: [auto-ac, auto-test-case, ace-migration]
---

# [PLAN-1144] ACE/AC 同源语言用例对账与修复

## 0. 变更摘要

r1 从 [1068](1068-ace-m2b-three-backend-parity-and-aac-proof.md) 拆出直接 AC 的语言用例对账、测试接线与实现修复。完成后按条交证据给 1068 的 M2-B 总体验收。

2026-11-28 r2。按用户顺序先补共享 AutoDown 的直接 AC 检查，然后按实跑结果修实现。直接 AC 首批接入与全分母对账分开记录进度。

## 1. 目标

对照 M2 的 L-01～L-49、当前 AC 后延账和共享 `language.suite.ad`，落实适用于本阶段 Windows x64 直接 AC 的语言义务。现有专项结果按输入、行为、目标与产物身份引用。缺检查的行为在共享 Case 补 AC 检查，缺生产能力的行为修到真实原生构建及运行通过，负例验证约定阶段和诊断。交付逐行结果、专项证据引用及可复跑入口。

## 2. 架构方案

共享 AutoDown 源 → ACE 受检前端与 Typed MIR → `ace-native` / Cranelift → COFF 和 Windows PE → TestCase 父端判定。T-02 先用 `crates/auto-lang-core/src/test_cases/ac_mn.rs` 及其子模块、`case-ac-native`/`case-ac-mn` 的现有 recipe 查证普通源码、工程、输出和资源观测入口，再选共享套件的 AC 入口。需要扩接时补既有 adapter 与固定组选择，沿用公共 TestCase 判定。

## 3. 技术栈

Windows x64 MSVC、ACE Rust 前端、共享 lowering、Cranelift、TestCase AutoDown。实施专树 `D:/autostack/.wt/lang-1144/auto-lang`，分支 `plan-1144-dev`，材料目录 `D:/autostack/plan-artifacts/plan-1144/`。按现行规则记录 Linux/WSL 运行适用条件。

## 4. 需求分析与背景调查

- 依据 [仓库总览](../specs/overview.md)、[AC 规范](../specs/auto-ac/project.md)、[M2 分母](../specs/ace-migration/m2-denominator.md)、[共享语料规范](../specs/auto-test-case/feature-organized-corpus.md) 和 [1140](archive/1140-language-corpus-control-flow-numbering.md)。起草基面 `ddcd34da2`，执行时重验代码、配置和输入身份。
- 当前共享 `language.suite.ad` 有 623 个 Case 和 1,668 条检查。直接 AC 只有 `av.parity.1080.pipe-method-and-field` 与 `av.parity.1092.with-unconstrained-type-parameter` 的两条 `ac-native` 检查，均带阶段 `#ignore`。另有 42 个 Case 的 `ac-native.suite.ad` 和独立的 `ace-native`、`case-ac-mn`，需要逐项核其可复用证据。1141 的 AAC Gen1 重放有独立编译器身份。
- 先复核 [1067](archive/1067-ace-ac-native-async-and-task-parity.md) 的原生异步、`D-1129-06` 链接失败和 `D-1136-BASELINE-REDS` 的原生问题。用例是否属于环境、适配器或生产缺口由 T-01 实测判定。
- 2026-11-26 用户同意在 AutoLang 仓建立 AC 和 A2R 两份实施草案，供 1068 总验收消费。本轮范围为计划文档和交接登记。实际开工按仓库计划流程。

## 5. 详细设计

- 台账按 `义务 ID / Case ID / check / 源及工程闭包指纹 / profile、平台 / 独立预期 / 首个失败阶段 / 实际结果 / 证据或责任计划` 记录。按 `language.suite.ad` 的最新发现集和 M2 必需义务逐项核对。旧义务通过 `language/migration/legacy-map.tsv` 追溯。
- **先补测试接线。** 对 623 个启用 AV 的共享 Case 按现有 M2/profile 合同逐项标记直接 AC 适用范围。适用项优先在同一个 Case 下补检查和独立预期；已有专项覆盖的须绑定同源输入、行为和受检产物。区分未接、旧 `#ignore`、缺实现、工具错误和具名不适用。
- T-02 先用 `av.parity.1078.baseline-value`（退出 14）和 `legacy.03_variables.001_var`（退出 3）证明简单的直接原生源码路径，再对 `av.parity.1078.syntax-neighbor` 核 `parse/source.syntax`。复用 `case-ac-native` 的普通 `AC run/check` 或 `case-ac-mn` 的适用 recipe。原 `ac-native` 标题也用于 Gen1，新增直接 AC 检查使用独立 ID，固定组按 adapter/recipe 识别。首批还要复跑两条旧禁用检查，按实际结果启用、选择适用 recipe 或具名记录实现缺口。正例运行真实 PE，诊断例比较阶段、诊断码和已有位置或消息义务。保留原预期和平台、资源条件。使用现有的原生执行、stdout/stderr 和资源报告器。
- 本计划负责直接 AC 入口的语言及相关运行时接缝。可复用公共前端修复按根因与 1145、1142 对账并单独交接。1068 T-11～T-17 继续交其已认领的 AAC 切片，[1142](1142-aac-cl-compiler-implementation-and-hir-verification.md) 处理 AAC 主体，[1143](1143-aac-cl-three-generation-certification.md) 做独立代际认证。领域宿主和专项库由 1068 已列的负责人交付，本计划吸收适用证据。各端可按现有入口开展基线，合入前核共享写入范围。

### 规范增量

| ID | 操作与目标 | 验收 |
| --- | --- | --- |
| SD-01 | 更新 `docs/specs/auto-ac/project.md`，记录已验直接 AC 的源码、原生执行入口及适用范围。**已交**（§「直接 AC 共享语料入口（PLAN-1144）」）。 | AC-02、AC-03 |
| SD-02 | 更新 `docs/specs/auto-test-case/feature-organized-corpus.md`，登记共享 AC 选择、独立预期及对 1068 的证据。**已交**（§2.1「命名缺口跳过」）。 | AC-01、AC-04 |

## 6. 测试设计

以下为计划检查，执行时使用 worktree 的产物。优先复用已有用例，缺断言时在原共享类别补有稳定 ID 的检查。

| ID | 输入、入口和判据 |
| --- | --- |
| V-01 | T-01 用 `auto-case lint`、`inventory --suite crates/auto-lang/test/cases/language.suite.ad` 和专项清单核当前义务。验证两条阶段忽略、专项测试归属、零匹配或缺必要行时门禁失败。 |
| V-02 | T-02 先跑基线值、变量与语法拒绝小批（§5），再用 `av.parity.1080.pipe-method-and-field` 和 `av.parity.1092.with-unconstrained-type-parameter` 核直接 AC 真 PE，两案原预期均为 42。语义反例用同族 `av.parity.1092.with-rejects-a-duplicate-parameter` 保留可比较的 `resolve/source.attribute-duplicate` 义务。缺运行入口时先补接线。错误期望及错产物身份两项反控必须失败。 |
| V-03 | T-03/04 从共享语料取泛型模块、全局初始化、owned 值与闭包、跨调用清理、生成器/异步和适用 FFI 组合，正例核真实 PE 结果和已声明的调用/生命周期，负例核移动后读、异常清理、取消和已有拒绝条件。应用已有 profile 和能力合同，复用 1067 的适用运行证据。 |
| V-04 | 按实际修改跑 `cargo t ace-native case-ac-native case-ac-mn` 及 T-02 接通的共享 AC 选组。改共享 source/lowering 时加 `ace-source ace-lowering` 和受影响 AV/A2R 消费组，改 ABI/调度时加实际职责组。检查源码、工具、PE/worker、运行结果与平台身份。 |

## 7. 验收标准

| ID | owner_stage | 可验收结果 |
| --- | --- | --- |
| AC-01 | work | 每个现行 AC 语言义务有共享检查或可核的专项绑定，原义务、条件、预期和未观察项可追溯。V-01。 |
| AC-02 | work | 共享入口用同一份 Auto 源得到直接 AC 的真实编译和执行结果，或得到协议规定的具名拒绝。错预期、错身份和缺 required 行均能使相应门失败。V-01/02。 |
| AC-03 | work | 本计划承接的必需行为已修正和复验。外部生产事项保行、证据与唯一 owner，交由 1068 跟踪至关闭。V-03/04。 |
| AC-04 | review | 逐项核原契约、阶段、真实运行和剩余责任，复核 SD-01/02。 |
| AC-05 | merge | 发布对应规范和版本绑定的结果，1068 可按表消费；完成归档、材料与专树收尾。 |

## 8. 执行步骤

开工时在可用任务面板登记下列 ID。

- [x] T-01 冻结直接 AC 基线和现存专项
  - owner_stage: work。核 1140、1067、1068、`scripts/test-groups.toml` 和旧义务映射，按 V-01 对账。隔离确认首个失败阶段。AC-01。
  - 结果（2026-11-29，基面 `66ffbcee8`）：`auto-case inventory` 语料 623 Case、1,668 条检查
    （AV recipe 623 条全 RUN；直接 AC 625 条＝623 `ac-direct` + 2 旧 `ac-native`；第三个 `ac-native` 是 Gen1 车道，不入本视图）。首轮（rebase 后语料）533 条
    启用行实测：21 PASS / 491 FAIL / 21 ERROR，按首个失败阶段具名（见 T-02/T-03）。两条旧
    `#ignore`（`av.parity.1080.pipe-method-and-field`→`|` 解析拒绝、`av.parity.1092.with-
    unconstrained-type-parameter`→`#` 解析拒绝）证实是生产缺口而非环境问题。
- [x] T-02 接通共享 AC 检查
  - owner_stage: work。依赖 T-01。通过现有 adapter 和固定组定向完成 V-02，记录真实原生产物和独立预期。AC-02。
  - 结果：`--target ac`（`Selection` 第四视图，recipe `ac/mir-native-scalar-v1`）＋固定组
    `case-ac-language-parity`（runner=case，target=ac）＋驱动侧同名过滤；`av`/`a2r`/`gen1`
    视图不受影响。阳性控制：`av.parity.1078.baseline-value` 真实 PE exit 14；`1078.syntax-
    neighbor` 在 `parse/source.syntax` 具名拒绝。阴性控制：把该行 exit 13→14 后单行复跑得
    `exit[exit] mismatch: expected "13", actual "Some(14)"`（门红）；运行期改源码得
    `gate_passed=False, error="code/config/inputs changed during execution"`（身份漂移门）。
- [x] T-03 补语言值、控制流和工程源检查
  - owner_stage: work。依赖 T-02。先补值/调用、容器/所有权、模块/泛型/编译期组合的 AC 同源检查并记录首个失败阶段，再按根因改 `experimental/ace/crates/{core,lowering,native}` 的实际责任实现。AC-03，V-03。
  - 结果：623 个共享 Case 逐项标记（623 个 `ac-direct` + 2 旧 `ac-native`；collections-source 行先按同源
    实跑，实测 `Text/source.syntax` 后具名 `C1`）。实测矩阵（534 启用行，含 collections-source 行）：前端 parse/surface 面 443（`source.
    syntax`/`source.unsupported`/`source.lex`/`source.fstr-syntax`/`source.entry-order`）、
    语义面 36（Resolve/Typecheck/Verify/Bind 或诊断码与 AV 判定分歧）、脚本尾返回 8（`verify.no-
    return-path`）、运行期观测 5。根因探测：MN 标量事实面（`compile_scalar_source_product`）
    宽度远窄于 AV 的 CST Auto 前端；`native/src/driver.rs` 已有升级阶梯只对 profile-surface
    拒绝升级，**把 `incremental.rs::whole_module_units` 接到该阶梯后 519 条零变化（语法拒绝
    不升级、828 暖会话仍走标量门），按「无实测收益的改动不入库」回退**（`git checkout` 复原，
    `experimental/**` 净零）。承接修正：语料侧 604 条具名缺口（保行保 oracle，owner 单一），
    见 T-05 与 D-1144-01..04。
- [x] T-04 补错误、资源、调度和外部调用组合
  - owner_stage: work。依赖 T-02，组合依赖按 T-03 交付。先接适用行为的检查及原预期，再按真实入口复用 1067 及正式专项，修确认属于直接 AC 的缺口。AC-03，V-03。
  - 结果：错误族（`13_errors`、`1087`）与调度/异步族（`17_async`、`1090`）在标量 AC 面一律
    前端拒绝（`source.syntax`/`source.unsupported`/`source.lex`），逐行具名 C1/C2；资源观测
    2 例（`mn.resource.collections-blob: source has 0 bytes`）记 C4。外部调用族 72 行与节点
    CPU oracle 1 行按「标量 profile 不链接 prepared provider」记缺口（F1/F3，owner 1068，
    **照旧保留 AV exit/stage+code 预期**）；文本/对象返回值 18 行记不适用（N3）。collections-
    source 1 行按同源实测记 C1。未触及 1067 已有专项。
- [x] T-05 汇总并复验 AC 交接
  - owner_stage: work。依赖 T-03/04。冻结逐项测试结果、命令和适用条件，运行 V-04，准备规范差异。AC-01～03。
  - 结果：冻结提交 `b7fc1281e`，V-04 并集全绿——`case-ac-language-parity` PASS（21/21 行
    PASS，wall 约 15 s，单行 89–1577 ms）、`case-ac-native` PASS、`case-ac-mn` PASS、
    `auto-test-case` 固定组 PASS（164 例）、`case-av-language-parity` 622 PASS / 1 FAIL（`legacy.cookbook.asynchronous.002_timeout`
    ＝D-1148-01 基面既有；torch 两例本轮 PASS，属 D-1129-04 负载敏感项，不据此判绿）；
    623 个 AV 块与基面逐字节同一（除尾部空行）。`daily` 17 红在**基面输入**上逐一复现
    （A/B：把本次改动的输入路径退回 `66ffbcee8` 后同 17 条仍红；rebase 到 `c2f475a4e` 后
    同 17 条再红——`aac_baseline` 6、`obligation_ledger` 5、`plan1066_a/b` 3、
    `a2r_std_signature_parity`/`plan702`/`plan872` 各 1），判基面既有，不充 PASS。
    规范差异 SD-01/SD-02 已写入（见 §5）。
  - 复跑入口（在 `D:/autostack/.wt/lang-1144/auto-lang` 内，先 `--prepare-only` 再执行）：
    `python scripts/fixed-tests.py case-ac-language-parity`（直接 AC 视图，本轮墙钟约 15 s）、
    `case-ac-native`、`case-ac-mn`、`auto-test-case`、`case-av-language-parity`（消费方）；
    单元面 `cargo nextest run -p auto-test-case`（164 例）、
    `cargo nextest run -p auto-lang-core --lib test_cases::target_view_tests`。
    逐行命令：`./target/debug/auto-case.exe run --suite crates/auto-lang/test/cases/language.suite.ad
    --target ac --format json`。
- [x] T-06 独立复审
  - owner_stage: review。依赖 T-05。复核断言、实际 PE、缺项与邻接后端。AC-04。
  - 结果：见 §9 的 T-06 记录——独立复审首轮 7 项发现全部处置，复验全绿；AC-04 pass。
- [x] T-07 合入并交 1068
  - owner_stage: merge。依赖 T-06。按审定触面执行冻结门，登记正式结果、规范及关闭责任，归档并按仓规清理。AC-05。
  - 结果：见 §9 的 T-07 记录（合并 `b7fc1281e`、规范落库、1068 消费表、归档与清理）。

## 9. 复审记录

- 2026-11-26，`stage: new | plan_id: PLAN-1144 | plan_revision: 1 | outcome: pass | next: work/T-01`。已核共享清单、直接 AC 专项入口及 1068/1142 责任边界。T-01～T-07、AC-01～AC-05 待实施和复验。

- 2026-11-28，r2 开工预检（主检出 `a3c3fd69d`）。公共语料 lint exit 0，37 文件、617 Case。inventory 为 1,031 条检查，AV 已启用 600，直接 AC 已启用 0、阶段忽略 2、同 Case 未声明 598（仅以已启用 AV 为分母），另有 Gen1 声明 29。migration-inventory v2 证实两条旧声明已解析为原生 `d_main` 和默认 Run。当前 `Selection::matches` 及选择器校验只认 av/a2r/gen1，直接 AC 共享选择和真实运行待 T-02。本轮仅作发现及合同检查。
- 专树未建立。主检出执行 `git worktree add -b plan-1144-dev D:/autostack/.wt/lang-1144/auto-lang HEAD` 时，写 `.git/refs/heads/plan-1144-dev.lock` 被权限拒绝。待具备专树后从 T-01 继续，保持 0/7。

- 2026-11-29，work 汇总（`stage: work | plan_revision: 3 | outcome: pass | next: review/T-06`）。
  worktree `D:/autostack/.wt/lang-1144/auto-lang`，分支 `plan-1144-dev`，基面 `66ffbcee8`，
  代码提交 `b7fc1281e` + `ab358a5b8`（rebase 到当前 master `c2f475a4e` 后；原 `825be25ad` 已弃）；依赖 auto-down detached `456c86a`。T-01～T-05 全交（证据见 §8）。
  证据目录 `D:/autostack/plan-artifacts/plan-1144/`（本轮原始日志与矩阵；merge 时折叠删除）。
  关键数字：语料 623 Case / 1,668 检查；直接 AC 625 行＝21 实测 PASS（15 真实 PE + 6 诊断拒绝）+ 604 具名
  （C1 443、C2 36、C3 8、C4 5、F1 72、F3 1、N1 21、N3 18）；AV 623 块逐字节同一；
  缺口行均保留该车道 oracle（exit 或 stage+code），不适用行（N1/N3）无本车道出口。
  反控：错 exit 预期→行 FAIL；运行期改输入→门 `code/config/inputs changed`。已知边界：
  `daily` 17 红为基面既有（A/B 复现），不充 PASS。新增用例耗时：`ac_target_selects_
  exactly_the_direct_ac_native_rows` 0.012 s，`named_skip_*`／`bare_ignore_*`／`skip_
  attributes_without_the_marker_*` 3 例合计 0.14 s。
  复验选择（V-04）：`case-ac-language-parity`、`case-ac-native`、`case-ac-mn`、
  `auto-test-case`、`case-av-language-parity`（消费方）；`cargo nextest -p auto-test-case`
  全包 164 例。未跑 `cargo t all`（非 10 的倍数且无里程碑触发）。

- 2026-11-29，T-06 独立复审（`stage: review | plan_revision: 3 | outcome: needs_fix→pass |
  next: merge/T-07`）。复审由独立只读会话执行（另起 agent，逐项对代码/语料/规范取证），
  覆盖 AC-01～AC-04 条款。首轮 7 项实质发现，全部在本轮处置并复验：
  1. F1/F3 共 73 行的结构性跳过没有带 oracle（生成器只写 issue/reason/owner）→ 生成器改为
     「缺口行照抄该 Case 的 AV oracle」，F1/F3 现带 `exit` 或 `stage`+`code`；不适用行
     （N1/N3）明确无本车道出口。
  2. `F*` 行 `skip-owner` 写 PLAN-1144 与规范/债务（PLAN-1068）矛盾 → 统一：缺口行
     owner=PLAN-1068，不适用行 owner=PLAN-1144，语料/规范/债务三处一致。
  3. N2「collections 源不适用」判错（该 Case 源是 `auto`、标量 recipe 可受理）→ 改为先实跑，
     实测 `Text/source.syntax: unbracketed expression cannot continue across a newline` 后具名 C1。
  4. C4 的 reason 在词中间被截断且不含观测值 → 重写为实测串（`run-exit 70`、
     `mn.resource.collections-blob: source has 0 bytes`），并按观测把 3 条诊断码分歧改归 C2
     （`source.undefined` / `source.syntax`）；复验后类计 C2 36、C4 5。
  5. 规范计数陈旧（「616 个共享 Case」「600 个已启用 AV 检查」）→ 623/623；plan 的
     「622+3」→「623 `ac-direct` + 2 旧 `ac-native`」（第三个 `ac-native` 是 Gen1 车道）。
  6. 规范「错产物身份」措辞过强（driver 比较的是行状态与 source/oracle 文档哈希）→ 改为
     「错源/错 oracle 身份」，并注明反控实测。
  7. 作者机制：只写 `skip-reason`/`skip-owner` 会静默继承 AV 缺口号 → 要求 `skip-issue`
     同时出现，新增负控用例；`auto-test-case` 现 16 例（原 15）。
  另：复审期间 `367b24843` 的 `21_composition/ordinary-projects.case.ad` 曾是整文件 CRLF
  （145 删除）→ 已恢复基面的 1 处 CRLF；`git diff c2f475a4e..b7fc1281e -- <case files>`
  现为纯追加（零删除）。`cargo fmt --check` 在整个仓（含未触文件）本就红，本补丁按其邻居
  风格书写、未做噪声重排，复审确认无 debug 打印/死代码。复审后复验：`case-ac-language-
  parity` PASS（21/21，wall 15 s）、`case-ac-native`/`case-ac-mn`/`auto-test-case` PASS、
  `case-av-language-parity` 622 PASS / 1 FAIL（D-1148-01 基面既有）。
  AC-01～AC-04 判 pass；剩余 merge 门（T-07）与规范落库（已写入 `docs/specs/`）待 T-07。

- 2026-11-29，T-07 合入（`stage: merge | plan_revision: 3 | outcome: pass | next: archived`）。
  `master` 快进到 `b7fc1281e`（`git merge --ff-only plan-1144-dev`，合并后 master 树与被门禁
  验证的提交完全相同，无需重复冻结门）；复审收口后再顺次合入 `ab358a5b8`（C4 具名实测
  观测、诊断码分歧改归 C2）与 `0912505a6`（混合 EOL 文件复原），**交付终态 `0912505a6`**
  （其后 `b4b0d7082`/`27491505d` 仅计划与规范簿记）。`ab358a5b8` 与 `0912505a6` 亦在
  同一 `case-ac-language-parity` 树上复跑 PASS。规范落库：`docs/specs/auto-ac/project.md`
  （直接 AC 共享语料入口）与 `docs/specs/auto-test-case/feature-organized-corpus.md`
  §2.1（命名缺口跳过）随合并提交入库；共享状态由应用派生，未写 `specs.json`/索引。
  **交 1068 的消费表**：

  | 义务面 | 共享检查 | 本轮实测 | 证据/责任 |
  | --- | --- | --- | --- |
  | 直接 AC 语言行（L 表适用项） | `--target ac`（`case-ac-language-parity`） | 21/625 PASS（15 真实 PE + 6 诊断拒绝） | 冻结门 PASS；逐行 exit/stage+code |
  | 前端覆盖缺口 | 443 行 `D-1144-C1` | `source.syntax`/`unsupported`/`lex`/fstr/entry-order | D-1144-01（owner 1068） |
  | 语义分歧 | 33 行 `D-1144-C2` | Resolve/Typecheck/Verify/Bind 与 AV 判定不同 | D-1144-01 |
  | 脚本尾返回 | 8 行 `D-1144-C3` | `verify.no-return-path` | D-1144-02 |
  | 运行期观测 | 8 行 `D-1144-C4` | trap 出口/资源码与声明 oracle 不同 | D-1144-03 |
  | 外部 provider / 节点 oracle | 72 + 1 行 `F1/F3`（保 oracle） | 标量 profile 不链接 prepared provider | D-1144-04 |
  | 不适用面 | 21 行 `N1`（auto-script）、18 行 `N3`（文本返回值） | 无本车道出口 | owner PLAN-1144；若需覆盖须先立 profile |

  档案与清理：计划归档为 `docs/plans/archive/1144-ace-ac-language-corpus-parity.md`
  （status archived）；`D:/autostack/plan-artifacts/plan-1144/`（533 文件 / 7,732,736 B、树前缀 `b7a967812ce16692` 的
  日志、矩阵、探针套件与输出）按 2026-10-31 裁定在本轮全删，无保留件、无具名持有；
  `.retention/policy.json` 登记删除；专树 `D:/autostack/.wt/lang-1144/auto-lang` 经
  `wt-guard`（clean）后移除，分支 `plan-1144-dev` 删除，组内 auto-down worktree 一并移除并
  删除空组目录。`daily` 的 17 条基面红仍由原 owner 负责（本轮 A/B 证明与计划无关）。

## 10. 待澄清事项

T-01 核旧预期与现行 AC profile 的差异。遇到需要改变已批准语言义务、平台范围或资源限额的情况，保留原行和实际结果，单列需裁定的具体差异。

### 2026-11-29 新增待裁定

- **直接 AC 的能力边界需要路线决定（建议交 1068 与 L2 设计）**：实测普通语言语料在
  `ac/mir-native-scalar-v1` 上只有 21/625 行可真实编译运行；443 行在标量事实面的 parse/
  surface 即被拒，根因是 MN 标量面用的 AST Auto 前端宽度远小于 AV 车道所用的 CST Auto
  前端（`ace_core::source::cst` + packages）。把普通语言源接到原生后端需要「CST Auto 前端
  →Typed MIR→ace-native」的桥接，属架构级改动（L2 设计与单独计划），不在本计划授权内。
  本计划的处置：保行保 oracle 的 604 条具名行（D-1144-01..04，owner 1068），未改任何
  语言义务、平台范围或资源限额。请裁定：(a) 立 L2 设计推进桥接；(b) 接受现有 21 行为
  直接 AC 的当前能力并把其余族交给各自语言族计划在标量面补齐。默认不阻碍 1068 消费本
  台账（AC-01/AC-02 已满足）。
- **`auto-script`（`.as`）语料 21 行**与**文本/对象返回值 18 行**判「不适用本车道」而非缺口：
  若产品要求 AC 侧覆盖脚本入口域或文本返回值，需先在 `docs/specs/auto-ac/` 立该域的
  profile 义务与出口。
