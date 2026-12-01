---
plan_id: PLAN-1169
status: drafting
feature_name: ACE/A2PY 与 AV 的 AutoDown 语料逐例对账和补齐
author: [codex]
created_at: 2026-11-30
updated_at: 2026-11-30
plan_revision: 1
depends_on: [PLAN-1078, PLAN-1096, PLAN-1042, PLAN-1110, PLAN-1137, PLAN-1148]
supersedes_spec_components:
  - docs/specs/auto-test-case/feature-organized-corpus.md
  - docs/specs/auto-test-case/document-cases.md
  - docs/specs/auto-a2x/python-stdlib-readiness.md
  - docs/specs/auto-a2x/python-ecosystem-integration.md
new_spec_components: []
touched_goals: []
affects: [auto-test-case, auto-a2x, ace-migration]
current_step: 0
total_steps: 8
---

# [PLAN-1169] ACE/A2PY 与 AV 的 AutoDown 语料逐例对账和补齐

## 0. 变更摘要

2026-11-30，用户要求新立计划，按 AV 当前启用的共享 AutoDown 语料逐例检查 A2PY 适用性、补齐测试并修复实际引擎缺口。验证可分批。最终所有适用检查必须通过，具名跳过依据逐行复核。首批将 1137 已有专项证据的 17 条反向算术用例接入 A2PY 日常共享语料。

## 1. 目标

- 以同一份 Auto 作者源、工程闭包和独立预期，对账 `language.suite.ad` 的所有启用 AV Case 及其义务。当前初始盘点为 623 个 AV Case，其中 38 个已启用 A2PY，另有 585 个待对账。实施以冻结清单为准。
- 逐例检查平台、声明解释器、第三方包和夹具、可用 A2PY profile、入口与应验语义。补齐所有适用检查，实际生成并运行 Python，或命中本例应验的前端拒绝。遇到可复现的语义、代码生成或执行缺口，按根因修共享引擎、A2PY 引擎或实际适配器，复跑到通过。
- 保原 Case ID、共享作者源、功能分母、独立预期及 AV 检查。每批均有实际结果，最终汇总逐例证据。缺失、未跑、失败与工具错误保持待办。不扩大到旧 A2PY、AutoVM 兜底或新发布门。

## 2. 架构方案

`language.suite.ad` → `auto-case inventory` 与逐 Case/check 的适用性台账 → 共用源与 TestCase 适配 → ACE 受检前门/HIR → ACE A2PY 生成 → 声明 CPython 真实执行 → TestCase 父侧以独立预期判定。按首个失败阶段反馈到对应代码责任面。运行错误、受检负例和准备失败分别记账。

## 3. 技术栈

Windows x64，声明的 `A2PY_PYTHON`、CPython 3.14.2 基线，AutoDown TestCase、现有 `case-av-language-parity` 与 `case-a2py-language-parity`、`ace-a2x-python` 与 `a2x-worker run-py`。实施树为 `D:/autostack/.wt/lang-1169/auto-lang`，分支 `plan-1169-dev`，计划材料统一在 `D:/autostack/plan-artifacts/plan-1169/`。

## 4. 需求分析与背景调查

- 用户授权建立计划，要求实施时保证测试通过，必要时修复引擎，验证可分批。当前交付为计划文档。按 [Specs 总览](../specs/overview.md) 检查 [A2PY 运行规范](../specs/auto-a2x/python-stdlib-readiness.md)、[Python 生态规范](../specs/auto-a2x/python-ecosystem-integration.md) 和 [共享语料规范](../specs/auto-test-case/feature-organized-corpus.md)。
- 2026-11-30，基面 `58e12bf6bbed` 用现有 `auto-case inventory --suite crates/auto-lang/test/cases/language.suite.ad` 盘点，suite SHA256 为 `78c26d5ecacf9dfb70a8c02c59e0d4697c97893a59e8f4e3528d406b2b4750b1`。发现 1668 条跨目标检查，623 个启用 AV Case，38 个同 Case 的运行型 A2PY 检查，585 个缺 A2PY 检查，没有挂出的 A2PY SKIP。本次 discovery 执行数为 0。缺项中脚本目录 34 例（夹具 17、`python-context` 10、`python-mixed` 7），其余 551 例，缺项里有 28 个多源 Case。
- [1148 真实回归](archive/1148-av-corpus-python-fixtures.md) 记录 `case-a2py-language-parity` 38 PASS，AV 的 17 条夹具检查已进入日常。1137 的 [同源语料](../../crates/auto-lang/test/cases/language/20_script/python-reflected-arithmetic.case.ad) 和 [独立 Python 参考](../../crates/auto-lang/test/cases/ace-m2/python-1137/reflected_ref.py) 可复用。用已声明解释器 `-I -B` 实测 PyTorch 2.14.0+cpu、NumPy 2.5.1 和 stdlib 依赖可导入，默认路径缺 `pyops_1137`。这只证明依赖现状，不能为未执行语料签通过。
- [文档用例合同](../specs/auto-test-case/document-cases.md) 的 `import-module` 由 1148 在 AV 落地。当前 [A2PY TestCase 适配器](../../crates/auto-lang-core/src/test_cases/ac_a2py_hir.rs) 只取入口源传给 [A2PY worker](../../experimental/ace/crates/a2x-worker/src/bin/a2x-worker.rs)，尚未消费夹具和完整工程闭包。隔离启动见 [pyrun.rs](../../experimental/ace/crates/a2x-worker/src/pyrun.rs)。T-01 核普通 `.at`、`python-script`、多文件和 host 场景的实际入口，不能从扩展名或当前 profile 缺口直接推导不适用。
- [1136 归档](archive/1136-ace-arithmetic-operator-overloads.md) 与 [D-1136-01](KNOWN-DEBT-AND-RISKS.md) 有现成引擎证据。A2PY collections 记录 seed 对 `float/double` 字段具名拒绝。T-04 用原浮点 Tensor Case 检查，并按根因补齐适用行为。[1168](1168-ace-a2r-av-autodown-parity.md) 提供同套件逐义务对账办法，负责 A2R。1068 现有 A2PY 义务可消费本计划的适用结果，原验收范围沿现行合同公开。

## 5. 详细设计

### 5.1 逐例判断、分派和通过条件

T-01 先用当前 inventory 和真正的目标选择规则重冻。每条记录包括 Case/check、原义务、源码及工程输入指纹、AV oracle、声明解释器和依赖、A2PY profile/recipe、适用性依据、实际失败阶段、证据及根因责任。同一 Case 的多个义务分别对账。环境支持检查逐用例审查入口、平台、依赖和所需能力，试跑后才能认定生成与运行支持。共享源包含所有工程文件与显式输入。

| 分类 | 处理与完成证据 |
|---|---|
| 已有检查或专项 | 逐条绑定同 Case、源/工程闭包、语义义务、目标动作、独立 oracle 和工具身份。已有专项真运行证据可用于归因，适用项须进入正式共同验收并补 A2PY 检查。必须保留专项入口时，逐条说明与常规入口的等价和不能合并的实际原因。 |
| 公共正例 | 适用就添加或修复运行型检查。经 AV 与真实生成 Python，分别按独立预期核值、输出、退出、错误或资源效果。现有公共用例的要求和源保持。 |
| 公共负例 | 使用原先应验的阶段、错误码、原始位置及相关副作用，断言实际诊断，符合预期记 PASS。工具失败、无执行记录或意外崩溃按实际阶段记账。 |
| 环境或工具缺件 | 记待准备或未执行。补真实解释器、包、权限或依赖且复验后才能判定结果。 |
| A2PY 实现或入口缺口 | 按解析、语义、HIR、装配、生成或执行的首个失败阶段定位，修共享引擎、A2PY 运行时或适配器，增加区分性反例并复跑到通过。当前实现的 `unsupported` 属证据，适用范围内仍须修复。 |
| 规范或平台明确不适用 | 逐例记录限制来源、原义务和适用条件。需要 `SKIP` 时沿既有 `skip-issue / skip-reason / skip-owner` 规范，保原判据供重开条件复验。Windows 对 Linux/WSL 按仓规具名排除，单列实际归属和验证条件。 |

原 AV oracle 作为已冻结义务保留。A2PY 的结果信封、输出格式与分类可按目标合同投影，必须保留被验证的语义。Python 互操作用原手写参考，普通语言保独立固定预期与 AV 同源对照。两端同错、以观察值重写期望、移除失败检查或用旧链替代都应被拒绝。涉及既定范围或语义的冲突先据证明确责任和裁定，所有仍属本范围的未完成项继续在本计划跟踪。

### 5.2 第一批和后续批次

1. **Python 夹具 17 例。** 复用 1148 的夹具虚拟路径、准入字节和 SHA256。A2PY runner 将同一份已验证字节交给该次 worker，隔离子进程导入，保 `-I -B`，无需永久安装或全局路径修改。导入的内容和源码闭包绑定，缺件、错哈希、外部同名替代及跨用例泄漏有反例。收复 17 条运行检查，保已有两条 Torch 检查、独立 Python 输出/事件/异常/位置。
2. **其余脚本 17 例。** 先核 `python-context` 的 10 例和 `python-mixed` 的 7 例，用真实语义与各自入口通过。若 profile、异常数据或实际 lowering 缺失，在适用范围修复。17 为当前冻结候选，实施按 T-01 重核。
3. **普通语言。** 按控制流/基础表达式/数值/文本、调用/闭包、集合/记录/泛型、所有权/错误分批。先加可真实运行的检查，再按根因补引擎。用 `ops.methods.1136.tensor-forward` 核浮点字段及四种重载，保现有整数对照。复杂或跨功能修复先隔离受影响 Case，避免改公共源规避缺口。
4. **工程和其余适用面。** 核多文件闭包、适用标准库、编译期、生成器、异步及 FFI 等组合。存在可复用工程入口时沿既有 `ace-m2-build`/A2X 规则接线，缺口按实际层修。宿主特有用例按正式合同逐行给证据。设备、插件或包缺失在满足前不得列为环境不适用。

### 5.3 分批验证与最终汇总

每批记录本批清单、源/预期与闭包指纹、提交、编译/运行工具和依赖身份、适用条件、实际执行、首红/修复/重放、命令退出及计数。可以分批得到最终证据。交付冻结时按真实输入身份合并各批：身份不变的证据复用，受代码、用例、预期、工具或环境变化影响的行重放。冻结固定组与完整适用清单同时对账，允许分片运行，覆盖并集须完整。报告按应验、启用、实跑、通过、具名排除及未选分列。

最后以全量逐义务台账核所有确认适用行已通过，缺检查、未跑、失败、工具错误全部为零。适用性尚未确定的行保持待办。具名排除须可复核且可重开。保 AV 同源运行和实际职责组，原通过行无回归。结果可供 1068 和 Python 路线复用，按已有职责分配。

### 规范增量

| ID | 动作 | 目标 | 拟沉淀规则 | 验收 |
|---|---|---|---|---|
| SD-01 | modify | `docs/specs/auto-test-case/feature-organized-corpus.md` | 登记 A2PY 同源逐义务选择、适用条件、见证与批次汇总 | AC-01/03/04 |
| SD-02 | modify | `docs/specs/auto-test-case/document-cases.md` | 增补 A2PY 夹具消费、作用域、哈希和具名准备错误 | AC-02 |
| SD-03 | modify | `docs/specs/auto-a2x/python-stdlib-readiness.md` | 记录实测 A2PY profile、工程入口、预期负例和修复后的能力 | AC-02/03 |
| SD-04 | modify | `docs/specs/auto-a2x/python-ecosystem-integration.md` | 记录 1137 夹具及其余脚本、依赖、解释器和双端验收 | AC-02/03/04 |

## 6. 测试设计

| 编号 | 实际入口与区分性验收 | 关联 |
|---|---|---|
| V-01 逐例清单 | `auto-case lint/inventory` 加 AV 与 A2PY 固定组选择。重现 623/38/585 或说明冻结后的差异，逐条核所有 AV 义务。移除一个必需 check、将其写成无依据的 `SKIP` 或改源/预期哈希，汇总必须报该行缺失或失效。 | AC-01/04 |
| V-02 夹具 17 | `case-a2py-language-parity` 实跑 17 条，父侧核减除顺序、事件、异常及原位置。AV 同源、已有两条 Torch 和独立 Python 参考保持有效。错夹具、同名环境模块、跨用例污染与缺件控制须命中实际失败。 | AC-02/03 |
| V-03 其余脚本 | `python-context` 与 `python-mixed` 逐条检查。以 `av.parity.1094.context-manager-close` 等现有见证实跑，核关闭、异常和逻辑位置。已支持正例与具名预期负例按原 oracle 判定。 | AC-01/03 |
| V-04 普通语言 | 保原基础类型及普通源码检查。对 `ops.methods.1136.tensor-forward` 重放原 `float` Tensor，验证字段表达和重载行为。对本批修复逐根因保失败见证与修复后通过，旧成功项重放无回归。 | AC-03/04 |
| V-05 工程及组合 | 以 `av.parity.1095.module-closure-generic` 等逐例核完整闭包和适用入口。对适用项实跑，删掉依赖文件、改变模块源或只发射产物的控制须分别被识别。目标特有场景核正式排除依据。 | AC-01/03/04 |
| V-06 冻结并集 | 对照每个 check 的源、闭包、预期、工件/解释器身份及实际 PASS。复核所有具名排除和原 AV 正例。聚合器按 Case/check 报漏行、重复、旧身份、非通过和仅生成。所有适用行齐全并通过才可闭合。 | AC-03/04 |

正式入口为 `cargo t case-a2py-language-parity case-av-language-parity`。按改面并入 `auto-test-case ace-source ace-semantics ace-lowering ace-a2x ace-adapters ace-python ace-m2-build` 的实际职责组。A2PY 专项、工作验证批次和合入冻结并集沿 [固定组](../../scripts/test-groups.toml) 与现行仓规。Linux/WSL 依当前平台裁定排除；周期全量按交付编号与具名里程碑独立判断。

## 7. 验收标准

- [ ] AC-01（owner_stage=work）V-01 对全部冻结 AV Case/check 逐例核适用环境与义务，每行状态、必要依赖、预期和证据可追溯。
- [ ] AC-02（owner_stage=work）V-02 在 A2PY 日常入口以同源夹具真实跑通 17 条，原 AV 证据和两条 Torch 检查保持，越界或未声明夹具反例被正确拒绝。
- [ ] AC-03（owner_stage=work）V-03..06 所有适用检查经真实执行或应验负例判定通过。对本范围的引擎/适配器缺口完成修复，结果汇总无缺检查、未跑、失败或工具错误。
- [ ] AC-04（owner_stage=work）分批结果可复用和重放，最终与冻结身份逐条对齐。原语义与 AV 回归保持，具名排除有正式依据和责任，选择条件变动可重验。
- [ ] AC-05（owner_stage=review）独立抽查代表性正负例及所有分类边界，对账 AC-01..04 每行证据与规范增量。
- [ ] AC-06（owner_stage=merge）执行审定的冻结职责门与必要消费者检查，验完整并集、沉淀规范、正式合入、归档与保护式清理。

## 8. 执行步骤

开工在有原生 TODO 的执行环境登记本节任务。分批证据按 §5.3 绑定，同一计划共有唯一专属树。首个可执行任务为 T-01。

- [ ] T-01 冻结逐例清单和实际环境
  - owner_stage: work。复用 1078/1096 的 AV 语料、1042/1110/1137/1148 的正式接口，按 V-01 得到每条初始归属、解释器、依赖、profile、真实入口和预期。核夹具传递、闭包、负例诊断及既有专项证据。先建台账，再按成本与根因分批。关联 AC-01。
- [ ] T-02 接通 A2PY 夹具并跑 17 例
  - owner_stage: work。前置 T-01。沿 1148 的已验证字节和隔离作用域，补 A2PY 实际适配/worker 接线和原语料的 17 条检查。关闭 V-02。关联 AC-02/03。
- [ ] T-03 补齐其余 Python 脚本语料
  - owner_stage: work。前置 T-01，需夹具的批次消费 T-02。跑 V-03，按实际首个失败阶段修受检语义、Python 生成或 adapter。记录各批通过与原 oracle。关联 AC-01/03。
- [ ] T-04 验证并修复普通语言
  - owner_stage: work。前置 T-01。按 §5.2 分批跑 V-04，修共享前端或 A2PY 实现的实际缺口。浮点 Tensor 和其他适用记录/集合按原范围闭合。关联 AC-03/04。
- [ ] T-05 补齐工程和其余适用面
  - owner_stage: work。前置 T-01。按根因消费 T-02..04 所需结果。按 V-05 修实际工程入口、装配和后端，再跑原同源检查。将具名平台条件写入台账。关联 AC-01/03。
- [ ] T-06 汇总分批通过并核回归
  - owner_stage: work。前置 T-02..05。以冻结候选对账完整并集，按身份重放变动项，修完本范围剩余红项，跑 V-06，并写拟沉淀规则。关联 AC-01..04。
- [ ] T-07 独立复审
  - owner_stage: review。前置 T-06。核每项台账、适用性、skip 与分批实跑身份，复核适用检查全部通过和规范增量。关联 AC-05。
- [ ] T-08 合入归档
  - owner_stage: merge。前置 T-07 pass。跑审定冻结职责与消费者门，核最终分母和新旧证据，正式合入、规范沉淀、归档和守卫清理。关联 AC-06。

## 9. 复审记录

2026-11-30，`stage: new | PLAN-1169 r1 | status: drafting | progress: 0/8 | outcome: pass | next: work/T-01`。已核现有 inventory、独立环境导入结果、夹具与 A2PY 运行入口、现行固定组和相邻计划。新增检查、引擎修复、分批执行与合入均待实施。

## 10. 待澄清事项

T-01 核当前冻结语料数量、A2PY 多文件输入的正式接线、已承诺目标能力及逐例依赖。证据不足的行继续标待查。现有范围内的引擎缺口由执行阶段修复。
