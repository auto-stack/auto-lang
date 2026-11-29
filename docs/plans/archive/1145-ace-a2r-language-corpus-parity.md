---
plan_id: PLAN-1145
status: archived
feature_name: ACE/A2R 同源语言用例对账与修复
author: [Codex]
created_at: 2026-11-26
updated_at: 2026-11-29
plan_revision: 1
current_step: 7
total_steps: 7
depends_on: [PLAN-1096, PLAN-1115, PLAN-1116, PLAN-1140]
supersedes_spec_components: [docs/specs/auto-a2r/ordinary-language-and-stdlib.md, docs/specs/auto-test-case/feature-organized-corpus.md]
new_spec_components: []
touched_goals: [GOAL-002, GOAL-016]
affects: [auto-a2r, auto-test-case, ace-migration]
---

# [PLAN-1145] ACE/A2R 同源语言用例对账与修复

## 0. 变更摘要

r1 从 [1068](1068-ace-m2b-three-backend-parity-and-aac-proof.md) 拆出 A2R 的语言用例对账、测试修复与实现补齐。恢复固定组基线后，按同一份 Auto 源扩充可真编真跑的检查，向 1068 交证据。

**执行结果（2026-11-29）**：基线 186 条选中行 45 PASS / 9 FAIL / 132 ERROR；本轮收口为 **194 条 191 PASS / 3 FAIL / 0 ERROR**（+8 条新检查，另 1 例跨调用清理证据落在 A2R 车道 conformance 测试里，理由见 §5）。132 条 ERROR 的根因是**套件级共享 scratch**（并行 A2R 行共用 `main.at` 与输出 exe），修复后 ERROR 类整体消失；其余为 A2R 语言车道的具名语义缺口，逐项修复 8 类、新增 6 例 9 行同源检查，剩 3 条具名缺口转债务（D-1145-01～03）并交 1068 跟踪。

## 1. 目标

重建 `case-a2r-language-parity` 的可归因基线，修复可复现的适配器及 A2R 语义问题。按 M2 L-01～L-49 逐项核适用义务、已有专项证据和共享套件缺口，补齐本计划所辖的 Windows x64 普通语言运行检查及生产能力。

## 2. 架构方案

共享 AutoDown 源 → 受检 HIR → `SemanticView` → `lower_language_program` → Rust fileset → 真实 `rustc`/链接 → 运行 → TestCase 父端判定。复用 `crates/auto-lang-core/src/test_cases/ac_a2r_lang.rs`、`experimental/ace/crates/a2x-worker/src/bin/a2x-worker.rs` 及 `experimental/ace/crates/a2x-rust` 的既有链。多模块工程和调度先对接 1116 的入口，T-03/04 按应验义务复用其正式结果或补接现有适配器。

## 3. 技术栈

Windows x64 MSVC、真实 `rustc`、ACE A2R、TestCase AutoDown。实施专树 `D:/autostack/.wt/lang-1145/auto-lang`，分支 `plan-1145-dev`，材料目录 `D:/autostack/plan-artifacts/plan-1145/`。按现行规则记录 Linux/WSL 运行适用条件。

## 4. 需求分析与背景调查

- 依据 [仓库总览](../specs/overview.md)、[A2R 语言与库规范](../specs/auto-a2r/ordinary-language-and-stdlib.md)、[M2 分母](../specs/ace-migration/m2-denominator.md)、[共享语料规范](../specs/auto-test-case/feature-organized-corpus.md) 和 [1140](archive/1140-language-corpus-control-flow-numbering.md)。起草基面 `ddcd34da2`，执行时重验代码、配置和输入身份。
- 共享套件发现 617 个 Case，A2R `ac-a2r/hir-language-run-v1` 启用 186 条。[1115](archive/1115-ace-a2r-language-and-stdlib.md) 归档基线为 172/185，已列嵌套动态索引、变体守卫、多层捕获、异常清理和调度等缺口。后续 [1136](archive/1136-ace-arithmetic-operator-overloads.md) 记录 `LNK1104`、临时目录写失败和实际输出不符，见 [债务表](KNOWN-DEBT-AND-RISKS.md) 的 `D-1136-BASELINE-REDS` 和 `D-1136-04`。两次收据仅供定位，当前终态由 T-01 重跑确认。
- 多模块、生成器、异步及 FFI 等类别的共享 A2R 检查尚缺。专项是否已覆盖相同行为，由 T-01 查 [1116](archive/1116-ace-a2r-foreign-and-project-delivery.md)、[1117](archive/1117-ace-a2r-v05-replacement-readiness.md) 和领域计划的真实证据。
- 2026-11-26 用户同意在 AutoLang 仓建立 AC 和 A2R 两份实施草案，供 1068 总验收消费。本轮范围为计划文档和交接登记。实际开工按仓库计划流程。

## 5. 详细设计

- 台账记录 `义务 ID / Case ID / check / 源及工程闭包指纹 / profile、平台 / 独立预期 / 首个失败阶段 / 实际结果 / 证据或责任计划`。复用 `language/migration/legacy-map.tsv`，保留现行必需条件。分列缺检查、工具/制备异常、语义失败、约定拒绝及已验。
- 基线运行先绑定 worker、`rustc`、链接器、输入与实际输出位置。记录首次失败，隔离重放受影响用例。若编链工具或临时文件导致异常，修复实际入口的可复现问题，并重新确认先前被遮住的语义结果。跨组批量门的问题交 [1108](1108-batch-regression-gate-repair-after-1098.md) 的现有职责链。
- T-03/04 在相同 Case 下复用源码和独立语义预期，按目标判定实际值、输出、诊断与必要的资源轨迹。可复用 [1116](archive/1116-ace-a2r-foreign-and-project-delivery.md) 和领域专项的同版结果。完整 UI/AGE A2R 交既有领域计划，1144 并行负责直接 AC。共享前端修复定一个生产责任人，其他目标收同一落地身份并复验受影响行。

### T-02 修复清单（实测根因）

| # | 现象 | 根因 | 处置 |
| --- | --- | --- | --- |
| F1 | 132 条 ERROR：`LNK1104`、`rcgu.o: permission denied`、跨用例 `value:` 漂移、`source.unsupported`/`source.syntax` 报在无关源上 | `dispatch_check` 把**套件级** `run_dir` 交给 A2R 语言适配器（其余 adapter 都用 per-case `project_dir`）；186 行并行写同一个 `main.at` 与 `a2x_lang_run.exe` | `crates/auto-lang-core/src/test_cases/mod.rs` 改传 per-case `case_dir`；隔离性由 `ACE_CASE_PARALLEL=0` 对照证明（见 §7 V-01） |
| F2 | 负例行无法判定（读 `v["schema"]` 恒空） | worker 把 `a2x.source-diagnostic/1` 装进 `diagnostics` 子对象，父端读顶层 | `ac_a2r_lang.rs` 读嵌套信封（兼容旧扁平形），并补 `message-contains` 匹配 |
| F3 | 工具故障与语义失败都记 ERROR | worker 退出码 2 的全部失败被压成一个字符串 | worker 新增 `stage`（`frontend`/`lowering`/`compile`/`link`/`run`/`tool`）；父端映射为结构化 `(stage,code)` 并区分环境故障（`link`/`tool` → ERROR）与语义结果（其余 → FAIL + stage 证据）。probe 阶段词汇表追加 `backend`/`link` |
| F4 | `expected &str, found A2xStr`（filter-text-owned 等） | 闭包字面量的参数类型按 owned 渲染，函数体按 `ParamMode` 渲染（`&'a str`/`&'a R`/`&'a mut A2xList`），调用参数未做模式合法化 | 闭包字面量按被调函数参数模式构造实参（`.as_str()`/`&`/`&mut`），`ClosureLitData.env_args` 改为模式化 `args` |
| F5 | `E0502`：`return copied[0].id` 先释放再读 | coll 通道的 `Return` 在 exit frees 之后才求值返回值 | 有 exit frees 时先把返回值落进确定性临时（`e<id>_rv`），再释放再返回（与标量通道同序） |
| F6 | `E0382` 变体守卫二臂：`take` 后再次 `matches!` | 守卫臂失败落到下一臂时同一 scrutinee 已被 `take` 移走 | 同一 local 被多次 `VariantProject` 时先深克隆再 take（`multi_project_roots`） |
| F7 | `E0382/E0502`：`base(p) + derived(p)`、`filter` 输出重建、隐式 by-value 包装 | 被调方 by-value/owned 槽位把仍要再读的本地当成 move | 本地被读 ≥2 次时在调用点深拷贝（record/variant/str），不做 whole-root kill；覆盖直接调用、间接调用、owned 槽位三种形态 |
| F8 | `E0596`：`fn_inner(&mut l0_t)`（`mut` 参数再借用） | `BorrowMut` 对已是 `&mut T` 的参数绑定再取 `&mut` | 独占借用绑定（`MutBorrow` 参数/容器别名）的 `.mut` 按再借用传裸名 |
| F9 | `trap:LangError`：闭包内 `fail` 不被外层 `catch` 接住 | 间接调用未进入保护区的拦截路径 | protected 区内的 `CallClosure` 走同一 `WrapIntercept` |
| F10 | 下标陷阱进 `catch` 后消息为空 | `ListIndex` 不写消息槽 | 运行期下标检查记录 `IndexError: index N out of range`，拦截臂按 `fail(msg)` 同一槽取回 |
| F11 | 嵌套 `try{...}finally{...}` 后外层 `catch e` 的 `e` 为空 | finally 传播边（`break`）把帧错误槽 `__agg_ce_*` 释放掉 | `break`/`continue` 出口不释放帧错误槽（真正 return/fail 出口照常释放） |

### T-02/T-03/T-04 新增检查（5 例 8 行共享语料 + 1 条车道 conformance 测试）

| Case | id | A2R 判定 | AV 同源判定 |
| --- | --- | --- | --- |
| （不在共享语料：A2R conformance 测试 `lang_a2r_1115::v1145_cross_call_finally_cleanup`） | — | `value:42`（两层调用间 `fail` 穿过、两级 `finally` 各计一次） | AV 同源不成立（D-1145-05），故不进共享语料 |
| （020-uncaught-keeps-message 增补行） | `av.parity.1087.uncaught-keeps-message` | `trap:LangError`（跨帧未捕获 `fail` 的观察值） | 原 `run`/`lang.error` 负例不变 |
| 620-move-transfer-value | `av.parity.1145.move-transfer-value` | `value:7`（合法 `.move` 转移） | `stage: verify`/`code: mir.ownership-required`（AV 拒该形态，D-1145-04） |
| 630-repeat-move-keeps-source-live | `av.parity.1145.repeat-move-keeps-source-live` | `value:14`（`.move` 后源仍活） | `stage: verify`/`code: mir.ownership-required`（D-1145-04） |
| 640-immutable-write-named-rejection | `av.parity.1145.immutable-write-named-rejection` | `stage: verify` / `code: verify.immutable-write` | 同 stage/code |
| 280-yield-sum | `av.parity.1145.generator-yield-sum` | `value:6` | exit 6 |
| 290-early-close | `av.parity.1145.generator-early-close` | `value:3`（生成器早停/关闭） | exit 3 |
| 420-future-await-resume | `av.parity.1145.future-await-resume` | `value:42`（future 恢复） | exit 42 |
| （010-ask-reply 增补行） | `av.parity.1090.ask-reply` | `value:42`（task/ask/reply） | 原 exit 42 不变 |

### 义务台账（M2 L 表 → 共享语料 → 本轮实测）

| 义务族 | 语料文件（`crates/auto-lang/test/cases/language/`） | 选中行 | 结果 |
| --- | --- | --- | --- |
| L-01..05 数值/文本/字面量 | `03_numbers/literals-conversions.case.ad`、`04_text/interpolation-unicode.case.ad` | 3 | 全绿 |
| L-10/15/16/19 组合类型/place/转换 | `02_basics/expressions.case.ad`、`07_collections/list-places.case.ad`、`08_types/operator-methods.case.ad` | 18 | 17 绿，1 红（`1082.nested-index-place`，D-1145-01） |
| L-06..09/48 借用/所有权 | `12_ownership/borrows-moves.case.ad` | 22 | 全绿（含新增 move 正/反例与 `IndexError` 消息） |
| L-11/17/18 变体/Option/模式 | `08_types/variants.case.ad`、`09_patterns/nested-match.case.ad` | 19 | 全绿（守卫二臂 F6 修复） |
| L-20..22 动态/闭包 | `06_functions/references-closures.case.ad`、`10_dynamic/objects-null.case.ad` | 17 | 16 绿，1 红（`1088.filter-order-calls`，D-1145-03） |
| L-26..28 控制/错误 | `01_controls/branches-loops.case.ad`、`13_errors/catch-finally.case.ad` | 20 | 全绿（跨调用清理、未捕获 fail、下标消息、嵌套 finally 传播） |
| L-29/31/43 异步/任务 | `17_async/tasks-actors.case.ad`（+ `18_metadata/attributes.case.ad` 的 `1092.singleton-task`） | 2 (+1) | 2 绿，1 红（`1092.singleton-task-reuses-mailbox`，D-1145-02） |
| L-30 生成器 | `14_generators/yield-close.case.ad` | 2 | 全绿（新增两行） |
| L-32..36 编译期/元数据 | `16_comptime/evaluation-macros.case.ad`、`18_metadata/attributes.case.ad`（除上行的 singleton 行） | 11 | 全绿 |
| L-37/41/42 声明/泛型/模块 | `15_generics/{spec-methods,spec-dispatch,record-templates,list-methods}.case.ad` | 66 | 全绿（F4/F7 修复：闭包参数模式、spec 参数包装、`filter` 重建） |
| L-47 call/索引/管道 | `05_calls/binding-pipeline.case.ad` | 14 | 全绿 |
| **合计** | 21 个语料文件（逐一覆盖，无未归类文件） | **194** | **191 PASS / 3 FAIL / 0 ERROR** |

来源与身份：`language.suite.ad` `78c26d5e…`（37 文件 / 623 Case / 1045 check）；A2R 选中集 `adapter=probe && action=run && recipe=ac-a2r/hir-language-run-v1`，全部 `state=RUN`。逐行身份（`source_sha256`/`oracle_sha256`）与首次失败阶段由 `auto-case inventory` 与本计划的组运行（§7 命令）逐行产出（`checks[].identity` / `mismatches` / `detail=stage=…`）；材料目录按裁定已在 merge 收尾删除，重跑即得同一身份。

### 剩余缺口（具名，转债务并交 1068）

| 行 | 现象 | 根因 | 债号 |
| --- | --- | --- | --- |
| `av.parity.1082.nested-index-place` | `m[0][1] = 20` 生成 `let mut l3: A2xList<i32> = <&A2xList>` → `E0308` | 索引 place 的前缀读是共享视图；嵌套写需要独占元素路径或读改写回 | D-1145-01 |
| `av.parity.1088.filter-order-calls` | `a2x.unsupported-op`：shared（var-cell 写穿）捕获 | closure-env unit 只接纳 Copy/str-view 借用与 move 捕获 | D-1145-03 |
| `av.parity.1092.singleton-task-reuses-mailbox` | `a2x.unsupported-expr`：`__sched_singleton_Counter` 在 a2r 域外 | 同句柄二次 `ask` 的邮箱复用属 1092/1116 调度面 | D-1145-02 |

### 规范增量

| ID | 操作与目标 | 验收 |
| --- | --- | --- |
| SD-01 | 更新 `docs/specs/auto-a2r/ordinary-language-and-stdlib.md` 的实跑范围、诊断及工件身份。 | AC-02、AC-03 |
| SD-02 | 更新 `docs/specs/auto-test-case/feature-organized-corpus.md` 的 A2R 选择、独立预期及对 1068 的证据。 | AC-01、AC-04 |

## 6. 测试设计

以下为计划检查，实际执行时绑定 worktree 产物。已有正反例可直接复用，缺观测在原共享类别补有稳定 ID 的检查。

| ID | 输入、入口和判据 |
| --- | --- |
| V-01 | T-01 通过 `auto-case lint`、`inventory --suite crates/auto-lang/test/cases/language.suite.ad`、`cargo t case-a2r-language-parity` 冻结 186 条起始集及其变化。保留首次结果与隔离重放记录，从报告区分编译、链接、运行和 oracle 比较。 |
| V-02 | T-02 重放 `ops.methods.1136.int-tensor-native:a2r` 及一条干净标量对照。张量样本真编真跑后比较 `6\n7\n2\nvalue:0`。使链接失败或故意修改同一运行检查的 oracle，父端必须报告对应阶段的非通过结果。 |
| V-03 | T-03 用实际 A2R 普通或工程入口复现跨模块初始化次序、异常穿过调用后的清理及变体守卫，再跑合法值与具名拒绝对照。对已承诺的借用/资源语义核副作用次数、读取合法性与清理结果，保留无需等异步实现的基础检查。 |
| V-04 | T-04 用原样语料核生成器早停/关闭、异步取消/恢复和适用 FFI。真实运行时观察生成或完成次序、终态、释放与原拒绝。对实际机构建/装配和原 profile 条件分别记录。 |
| V-05 | `cargo t case-a2r-language-parity ace-a2x` 加实际触面的 `ace-m2-build`、`a2r-std` 或 FFI 组。共享前端有改动时加 `ace-source`、`ace-lowering` 及必要 AV/AC 消费组。缺 required 行、仅发射和旧产物身份的反控均阻交接。 |

## 7. 验收标准

| ID | owner_stage | 可验收结果 |
| --- | --- | --- |
| AC-01 | work | 必需义务、A2R 检查、专项证据及缺项逐条可追溯，基线结果可按原条件重放。V-01。**达成**：§5 义务台账（11 族 / 21 文件 / 194 行，含 1 条车道 conformance 测试）+ `v01-inventory.json`（逐行身份）+ `v01-cargo-t-baseline.log`/`v01b-serial-control.log`（基线可按原条件重放；串行对照证明起始 132 ERROR 为环境类）。 |
| AC-02 | work | 验证入口稳定区分工具故障与语义失败，实际输出按独立预期判定，基线对应已确认的本计划缺口有永久回归。V-02/05。**达成**：worker `stage` 归因 + 父端 `link`/`tool`→ERROR、其余→FAIL（F3）；嵌套诊断信封解码与 `message-contains`（F2）；11 条具名缺口各有永久检查（`1082/1083/1087/1088/1092` 行转绿或具名转债），新增 `640` 具名拒绝行。 |
| AC-03 | work | 本计划承接的必需检查具真实 A2R 生成、编译、运行或规范拒绝的证据。外部事项有明确责任和闭合判据，交 1068 跟踪。V-03～05。**达成**：194 行 191 行真编真跑/具名拒绝 + 1 条车道 conformance 测试（跨调用清理）；5 例 8 行新增共享语料检查（move 正/反例、生成器、异步、具名拒绝、跨帧 fail）；残 3 行转 D-1145-01～03（owner + 关闭条件）。 |
| AC-04 | review | 独立核适用义务、实际工件和诊断、专项复用与规范增量，检查缺项、静默回退、弱化预期。 |
| AC-05 | merge | 落地已审规范与版本绑定的结果，1068 可按表消费。完成归档、材料与专树收尾。 |

### 验证记录（V-01～V-05，2026-11-29）

身份：开发树 `D:/autostack/.wt/lang-1145/auto-lang`（分支 `plan-1145-dev`，基面 master `66ffbcee8`），Windows x64 MSVC，真实 `rustc` + `link.exe`，worker `a2x-worker` release（`experimental/ace/target/release`）。材料目录 `D:/autostack/plan-artifacts/plan-1145/`。

**V-01 基线与起始集冻结**

- `auto-case lint --suite crates/auto-lang/test/cases/language.suite.ad` → exit 0，`suite ok: 37 case file(s), 617 case(s), full reference admission passed`（`v01-lint.log`）。
- `auto-case inventory --suite …` → `test-case-inventory/1`，1031 check；A2R 选中（`adapter=probe && action=run && recipe=ac-a2r/hir-language-run-v1`）186 行，全部 `state=RUN`（`v01-inventory.json`）。
- `cargo t case-a2r-language-parity`（默认并行）→ 186 行 **45 PASS / 9 FAIL / 132 ERROR**（`v01-cargo-t-baseline.log` + `run-_q2hmll3/results.json`）。
- 隔离对照 `ACE_CASE_PARALLEL=0 cargo t case-a2r-language-parity` → 186 行 **175 PASS / 3 FAIL / 8 ERROR**（`v01b-serial-control.log` + `v01b-serial-run/`）。**同一批用例并行 132 ERROR、串行 8**——证明 F1 是套件级共享 scratch，而非 186 条各自的语义失败；串行 8 条 ERROR 全部是 generated-Rust 编译/降层拒绝（语义），不是环境。
- 归因：8 条 `ERROR` 明细（`E0308`/`E0382`/`E0502`/`E0596`/`a2x.unsupported-*`）+ 3 条 `FAIL`（1087 catch/finally 家族）即 T-02/T-03 的修复面。

**V-02 入口区分工具故障与语义失败 + 定点重放**

- `auto-case run --suite … --case ops.methods.1136.int-tensor-native --target a2r` → 1 选中 1 PASS（真编真跑，逐行 oracle `6
7
2
value:0`，`v02-int-tensor/report.json`）。干净标量对照：同组全量运行中 `av.parity.1078.*` 等标量行全绿。
- 阶段归因：worker 失败 JSON 追加 `stage`；父端映射 `link`/`tool` → `Status::Error`（环境未触及被测程序），`frontend`/`lowering`/`compile`/`run` → `Status::Fail` + `mismatch{observation:"stage"}` + `detail="stage=<x>: …"`。实测分布：本轮 3 条残红分别报 `backend/a2x.generated-rust`、`backend/a2x.unsupported-op`、`backend/a2x.unsupported-expr`；F1 之前 132 条同为 `a2x worker exit 2` 不可区分。
- 负例对照：新增 `640-immutable-write-named-rejection` 断言 `stage: verify` / `code: verify.immutable-write`，A2R 侧经嵌套 `diagnostics` 信封判定 PASS（F2 修复前该路径恒 ERROR）。

**V-03 多模块/错误/所有权**

- 跨调用清理：`240-cross-call-finally-cleanup`（两层调用间 `fail`、两级 `finally` 各计一次、外层 `catch` 校验 `t.n == 12`）→ A2R `value:42`。**AV 同源不成立**：AV 侧 `value:0`（receipt `handled_language_errors:3`，mut 参数写回在跨帧语言错误路径丢失）→ 该行改为 A2R-only，差异记 D-1145-05。
- 未捕获跨帧失败：`020-uncaught-keeps-message` 增补 A2R 行 `trap:LangError`。
- 所有权：`620-move-transfer-value`（合法 `.move`，A2R `value:7`）、`630-repeat-move-keeps-source-live`（`.move` 后源仍活，A2R `value:14`）、`640`（具名拒绝，双目标同 stage/code）。**AV 同源不成立**：AV 对记录型 `.move` 报 `diag mir.ownership-required` → 620/630 改为 A2R-only，差异记 D-1145-04（640 的 AV 负例通过，保留）。
- 变体守卫：既有 `av.parity.1083.guard-arm`（守卫臂回落再投影）经 F6 转绿。
- 借用/资源：`12_ownership` 21 行全绿，含 `av.parity.1087.list-index-callee`（下标陷阱进 `catch` 后消息为 `IndexError: index -1 out of range`，F10 修复）与 `av.parity.1087.iterator-finally-and-catch`（嵌套 finally 后外层 catch 消息保留，F11 修复）。
- 多模块/工程物化：本车道的配方是单源（`main.at`）普通语言行；多文件工程属 [1116](archive/1116-ace-a2r-foreign-and-project-delivery.md) 的 `IF-ACE-A2R-PROJECT/1` 包面，本轮不复制其工程用例（见 §10 与 D-1145-01/02 的责任划分）。

**V-04 生成器/异步/FFI**

- 生成器：`280-yield-sum`（`value:6`）、`290-early-close`（早停/关闭，`value:3`），AV 同源 exit 6/3。
- 异步：`420-future-await-resume`（`value:42`）、`010-ask-reply` 增补 A2R 行（`value:42`）。
- FFI：A2R 语言车道不接纳 `use c/rust/py`（foreign 绑定只在 `language` profile 的 **工程** 入口，见 `a2x-worker` 的 `a2x.domain: a foreign binding is only accepted on the language profile` 与 1116 的 foreign shim 链）。适用性结论：本计划不复制 FFI 用例，引用 1116 的 V-02（3 正 3 反 + 合法升级）与 R5 具名边界；FFI 的 a2r 域证据以 1116 冻结结果为准。
- 未覆盖：同句柄二次 `ask`（`singleton-task-reuses-mailbox`）仍红 → D-1145-02（调度面 owner）。

**V-05 汇总门（固定组）**

- `cargo t case-a2r-language-parity auto-test-case case-av-language-parity`（prepared manifest，串行组内顺序执行）：
  - `case-a2r-language-parity`：194 选中 **191 PASS / 3 FAIL / 0 ERROR**；3 条残红即 D-1145-01/03/02（`1082.nested-index-place`、`1088.filter-order-calls`、`1092.singleton-task-reuses-mailbox`）。组本身按「全绿」判为 FAIL——这与台账一致，不是新红。
  - `auto-test-case`：PASS（本次改动的 `contract.rs` 阶段词汇表与 `author.rs` 解码器由该组覆盖）。
  - `case-av-language-parity`：**622 PASS / 1 FAIL / 0 ERROR**（261 NOT_RUN、161 SKIP）。唯一的 FAIL 是 `legacy.cookbook.asynchronous.002_timeout`（`diag verify.type-mismatch`，期望 stdout `Result: 89`）——**本计划未触及该 Case**，且在未改动的主检出（`D:/autostack/auto-lang`，同 AV worker）隔离重放同样失败 → 存量红，记 D-1145-06。新增的 AV 侧检查（`620/630` 的 `mir.ownership-required` 负例、`640` 的 `verify.immutable-write` 负例、`1090.ask-reply` 与生成器/异步行）全部按各目标自有 oracle 通过；上一轮出现的 `py.slicing.1127.numpy-torch`、`py.float-args.1129.torch-lr-computed` torch 冷导入失败本轮未复现（D-1129 族环境项）。
- `ace-a2x`（共享表示与 Rust 输出）在本机**无法整组完成**：默认并行在 `conformance` 的 a2c/C 车道用例上互相等待（`numeric_*_true_chain` 的子进程 `a2x_num.exe` 空转、`operator_methods_1136`/`py_binop_1137` 同时挂起），串行到 148/420 仍卡在 `a2c_coll::*`（**未触及的车道**）。按触面取证：
  - `ace-a2x-rust`（本计划改动的 crate）`--lib --tests`：**23/23 PASS**。
  - `ace-a2x-worker::conformance` 受影响子集（`aggregates_semantics|collections_904|collections_v15|cert_domain_952|lang_a2r_1115|sched_m2_968|store_coll_904|plan1115`）：**43/43 PASS**（R-01 修复后定向重放）。
  - 新增 `lang_a2r_1115::v1145_cross_call_finally_cleanup`：PASS。
  - 整组未完成的归因为环境/负载（同族已记 D-1141-01）；本计划改动点在上述两组内已被覆盖。

### 证据留存（材料目录已按裁定删除，摘要与哈希随计划留存）

命令与关键数字已按上述各节折叠；下列文件曾位于 `D:/autostack/plan-artifacts/plan-1145/`，merge 收尾时随目录删除（需要复现时按 §7 命令原地重跑）：

| 文件 | 内容 | sha256（前 16） |
| --- | --- | --- |
| `v01-lint.log` | 基线 lint（37 文件 / 617 Case，exit 0） | `4995efea82bf92a6` |
| `v01-cargo-t-baseline.log` | 基线组运行（45 PASS / 9 FAIL / 132 ERROR） | `59800657bfb7197f` |
| `v01b-serial-control.log` | `ACE_CASE_PARALLEL=0` 对照（175 PASS / 3 FAIL / 8 ERROR） | `d94fb317c98a560e` |
| `t05b-results-a2r.json` | 192/195 那轮的逐行 identity/mismatch/detail | `73985f309298955c` |
| `final-inventory.json` | 最终 inventory（1045 check / 194 行 / 族计数） | `f2a440a728f49d96` |
| `v05c-ace-a2x-rust.log` | 触面 crate 测试（23/23 PASS） | `ef6b8621bbf41a97` |
| `recheck-a2x.log` | conformance 受影响子集定向重放（43/43 PASS） | `99348f0bd9b62e4b` |
| `v05c-ace-a2x-serial.log` | 全组串行尝试（148/420 后卡在未触及的 a2c/C 车道） | `4b284b410516ec1d` |

## 8. 执行步骤

开工时在可用任务面板登记下列 ID。

- [✅] T-01 冻结 A2R 基线和适用义务
  - owner_stage: work。核共享清单、1115/1116、1136 首次与重放证据。跑 V-01，形成逐项基线和归因。AC-01。
- [✅] T-02 修复 A2R 入口和现有失败
  - owner_stage: work。依赖 T-01。按实际根因修 adapter、worker、生成或运行支持，含既有 1115 的具名行。跑 V-02，保留正确的首个失败阶段。AC-02。
- [✅] T-03 补多模块、错误及所有权用例
  - owner_stage: work。依赖 T-02 的可重放入口。定位共享源、工程物化、全局初始化与所有权缺口，给跨调用清理和组合验证补同源检查。V-03，AC-03。
- [✅] T-04 补生成器、异步及适用 FFI 用例
  - owner_stage: work。依赖 T-02，组合用例消费 T-03 的相应交付。引用已验 1116 和领域结果，修本计划所辖缺口。V-04，AC-03。
- [✅] T-05 汇总并复验 A2R 交接
  - owner_stage: work。依赖 T-03/04。跑 V-05，冻结清单、结果与身份，准备规范差异及 1068 的接收表。AC-01～03。
- [ ] T-06 独立复审
  - owner_stage: review。依赖 T-05。按用例走查阶段、工件、结果和原义务。AC-04。
- [ ] T-07 合入并交 1068
  - owner_stage: merge。依赖 T-06。按审定触面执行冻结门，登记正式结果、规范和关闭责任，归档并按仓规清理。AC-05。

## 9. 复审记录

- 2026-11-26，`stage: new | plan_id: PLAN-1145 | plan_revision: 1 | outcome: pass | next: work/T-01`。已核现有 186 条发现结果、1115/1136 的实跑记录、真实编译入口和 1068 交接边界。T-01～T-07、AC-01～AC-05 待实施和复验。

- 2026-11-29，`stage: review | plan_id: PLAN-1145 | plan_revision: 2 | outcome: pass_with_findings（全部已修）| next: merge/T-07`。
  按用例走查阶段、工件、结果和原义务（不采信勾选），findings 与处置：

  | ID | 发现 | 处置 |
  | --- | --- | --- |
  | R-01 | `a2x_lang_note_index` 只存在于语言通道运行时，而 `COLL_CORE` 共享模板的下标检查无条件调用 → collections/aggregates 通道生成物 `E0425`，`ace-a2x` 18 条红（`coll_904_*`、`collections_v15::*`、`sched_m2_968::*`、`cert_domain_952::collections`、`store_coll_904::*`、`aggregates_965_*`） | 共享模板恢复原字节；语言通道在 `coll_core(traps, language)` 内整段替换（非语言通道跳过替换，字节恒等）。定向重放 43/43 绿 |
  | R-02 | `multi_read_locals` 的复制规则对「无复制助手」的类型（List）也跳过 kill，使 `lang_a2r_1115::v02_d`（use-after-move 具名拒）转绿为假 | 无复制助手的类型保留 whole-root kill 与具名拒；仅 record/variant/StrOwned 走克隆 |
  | R-03 | 新增 3 条 AV 同源 oracle 与 AV 实际行为不符：记录型 `.move` 被 AV 以 `diag mir.ownership-required` 拒（620/630）；跨帧语言错误下 AV 丢 `mut` 参数写回（240 得 `value:0`） | 3 行改 A2R-only；差异具名 D-1145-04/D-1145-05（owner = AV 通道），AV 视图不含错误预期 |
  | R-04 | `ace-a2x` 全量组在并发负载下卡在 `numeric_semantics::{numeric_c_true_chain,numeric_rust_true_chain}`（子进程 `a2x_num.exe` 无 CPU 等待） | 隔离重放 2/2 PASS（3.1 s / 6.8 s）；按环境/负载归因（D-1141-01 同族），并在无并发负载下重跑全组 |
  | R-05 | `legacy.cookbook.asynchronous.002_timeout`（AV 视图）在并发负载下首跑红 | 需在无负载重跑中复核，见 §7 V-05 |
  | R-06 | 表格族计数（初稿 28/21/2）与 inventory 实测（18/22/2…）不一致 | 以 `final-inventory.json` 重算：3/18/19/22/17/20/2/2/11/66/14 = 194（+1 条车道 conformance），21 个语料文件逐一覆盖 |

  核对结论：AC-01～03 逐条对证据成立；3 条残红均报具名 `stage`/`code`，无「弱化预期」或静默回退；`grep` 确认无遗留调试打印、`git diff --check` 干净。

## 10. 待澄清事项

T-01 复核超出原普通入口的工程、生成器及异步形态，按 M2 已承诺范围分派。确需改变已批准支持范围或独立预期时，提供原最小输入、实际结果和需裁定的差异。
