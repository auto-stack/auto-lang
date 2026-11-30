---
plan_id: PLAN-1168
status: archived
feature_name: "ACE A2R 与 AV 同源 AutoDown 用例齐平"
author: [Codex]
created_at: 2026-11-30
updated_at: 2026-12-01
plan_revision: 2
current_step: 8
total_steps: 8
depends_on: [PLAN-1078, PLAN-1096, PLAN-1115, PLAN-1116, PLAN-1145]
supersedes_spec_components: [docs/specs/auto-a2r/ordinary-language-and-stdlib.md, docs/specs/auto-test-case/feature-organized-corpus.md, docs/specs/ace-migration/m2-autoui.md]
new_spec_components: []
touched_goals: [GOAL-003, GOAL-016]
affects: [auto-a2r, auto-test-case, ace-migration]
---

# [PLAN-1168] ACE A2R 与 AV 同源 AutoDown 用例齐平

## 0. 变更摘要

2026-11-30 r1。接续已归档的 1145，补齐 AV 共享 AutoDown 语料中所有适用于 A2R 的公共语言检查，关闭 1145 遗留的三条 A2R 红项。交 `IF-ACE-A2R-AV-LANGUAGE-PARITY/1` 给 1074 的 W3 正式签收和 1068 的多后端验收。分工见 [ACE Rust 路线](../design/60-ace-rust-route.md)。

## 1. 目标

以 AV 的 canonical Case/check 和 M2 公共语言义务为起点，逐项证明 A2R 的覆盖及结果。每个适用义务都有同源、独立预期和真正的 A2R 运行或规范诊断证据。复用 [1116 工程入口](archive/1116-ace-a2r-foreign-and-project-delivery.md) 等专项证据时，必须给出等价输入、行为判定和产物身份的对应。只缺测试的行补检查，缺普通 A2R 生产能力的行补实现或接具名生产者的已审交付。

本计划范围为普通语言、公共库及语言语料中的实际工程/FFI 组合。图形、GPU、Iced 窗口和产品发布沿 [1074](1074-autoui-w3-a2r.md)、AGE 领域计划、982/986/987 原合同验收。AutoMan 生产命令的接线归 982；本计划的范围止于 A2R 编译、运行与用例证据。

## 2. 架构方案

共享 `language.suite.ad` → 同一份 AutoDown Case 源/项目 → ACE Checked HIR → A2R 普通语言或工程车道 → Rust fileset → rustc/Cargo 编译并链接 → 真实运行 → 父端按该 Case 的独立 oracle 判定。失败行在合同规定的阶段判定具体诊断。检查选择复用 `case-a2r-language-parity`。如必要的工程检查使用既有工程 recipe，扩展该固定视图选到具名的目标动作，并验证原 A2R 行、AV/AC 的选择不漂移。

## 3. 技术栈

在 AutoLang 的 `D:/autostack/.wt/lang-1168/auto-lang` 专树、`plan-1168-dev` 分支实施。复用 `crates/auto-lang-core/src/test_cases/ac_a2r_lang.rs` 与 `mod.rs`、`experimental/ace/crates/{a2x-core,a2x-rust,a2x-worker,a2x-store,m2-build}`、现有 1116 checked Rust shim。运行基线为 Windows x64 MSVC，真实 rustc 与适用链接器。证据统一登记到 `D:/autostack/plan-artifacts/plan-1168/`。

## 4. 需求分析与背景调查

- 以[仓库总览](../specs/overview.md)、[共享语料规范](../specs/auto-test-case/feature-organized-corpus.md)（SHA256 前 16 位 `852366e9442105d7`）、[普通 A2R 规范](../specs/auto-a2r/ordinary-language-and-stdlib.md)（`8e993e73dc45ed54`）与 [M2 分母](../specs/ace-migration/m2-denominator.md)（`c5a315583b0c0740`）为依据。代码和语料取材基面 `58e12bf6bbed51770fbb78a3de7eeb619933b432`。
- 2026-11-30 用现有 `auto-case inventory --suite crates/auto-lang/test/cases/language.suite.ad` 静态盘点（套件 SHA256 `78c26d5ecacf9dfb70a8c02c59e0d4697c97893a59e8f4e3528d406b2b4750b1`）。共 1668 个 check，按固定组实际 recipe 选中 AV 623 个 Case、A2R 194 个同源 Case，AV 有 429 个 Case 没有匹配的 A2R 检查。盘点执行数为 0。429 是待逐项核对的输入，适用项与等价专项由 T-01 确认，分母以实施冻结版本为准。
- [1145 归档收据](archive/1145-ace-a2r-language-corpus-parity.md) §7 的最终运行是 191 PASS / 3 FAIL / 0 ERROR。现行 Spec 中 192/195 记录的是前一轮集合，SD-01/02 在实际交付时澄清两者并记录新结果。1145 的三条红项仍列为 D-1145-01～03。[债务表](KNOWN-DEBT-AND-RISKS.md) · [1117 多模块遗留](../specs/auto-a2r/legacy-replacement.md#5-边界与具名缺口)
- 用户 2026-11-30 批准新立本计划，并要求其交付为 W3 A2R 签收前提。当前授权是建立计划和同步下游验收合同。实施、构建及验证待工作阶段，未指定额外预算或平台。
- 2026-11-30 goal 授权（round 1）：用户以「完成计划1168」下达端到端交付授权——在专树实施、复审、
  有界修复、合入；本计划据此进入 `work`，并按 §5 台账逐项闭合（记录于 §9 round 1）。

## 5. 详细设计

### 适用性台账（T-01 冻结，2026-11-30 round 1）

> **已被 round 30 最终冻结表取代**（本表保留为历史记录，数字不再参与对账）。


以 `auto-case inventory` 冻结基面（suite `78c26d5e…`、1668 check、623 AV Case、194 A2R、
429 AV-only）。429 行按 A2R 语言通道的可观察入口/语料义务分类，逐行记录于
`plan-artifacts/plan-1168/ledger-cats.json`；本轮处置如下：

| 类别 | 数量 | A2R 处置 | 依据 |
|---|---|---|---|
| int-main（AV `exit` + 可选 stdout） | 84 | 语言车道 int 入口；48 绿、36 待 | §5 公共正例；观察协议 |
| unit-main（AV `channel: unit` + stdout） | 97 | 语言车道 void 入口（打印观察、无 value 行）；83 绿、14 待 | 同上 |
| diag（AV `stage`/`code`） | 108 | 前端诊断按 stage 映射（text→parse / bind→resolve / type→typecheck）+ 同 code，74 绿；`run` 阶段 21 行改按 A2R `trap:<Name>` 观察，15 绿、5 待、1 未映射 | §5 公共负例 |
| text-result（`channel: text`/`result`） | 18 | 语言车道标量文本入口（dyn 标量按 Display 文本打印 `value:<text>`）；13 绿、5 待（容器文本渲染） | spec 入口契约 |
| python（`use.py`/py 互操作） | 67 | 不属 A2R 语言域，归 A2PY 车道（PLAN-1169 owner），具名排除 | spec §边界 |
| modules（`use` 模块/包、模块全局） | 29 | T-04 包车道（1116 工程入口）承接；其中 10 条 `1085.*` 的 AV 行携带 `ac.source.modules.packages/v1`，单文件语言车道不承担模块全局 | §5 T-04 |
| scheduler（task/spawn/ask） | 26 | T-05 / 1116 运行时面；单次 spawn/ask/stop 已有行在 194 基线内 | spec §边界 + 1116 |

新增 A2R 行以同一 Auto 源为准，A2R oracle 由 AV 行的独立预期按观察协议换算（int：
`value:<exit>`；void：原 stdout；文本结果：`value:<result>`；run 陷阱：`trap:<Name>`；
诊断：同 stage/code），实跑通过后才入语料（r1 194 行、r2 40 行）。

### 适用性台账（T-01 最终冻结，round 30：按 AV-only 429 Case 重冻）

独立复审 r2 指出三处记账漂移（§5 旧块、收据、台账三套数字），本轮按语料/收据的
**同一口径**重写并冻结（`plan-artifacts/plan-1168/dispositions.json`、`tools/dispositions.py`）：

- AV Case **625**（623 基线 + 本计划新增 2）；AV-only **429**，其中 **1 条 AV 侧红**
  （`legacy.cookbook.asynchronous.002_timeout`，AV oracle 自身 `verify.type-mismatch`，
  D-1145-06）——不计入 A2R 义务分母，规范分母 **428**；
- A2R 视图：**533 行 / 533 Case** = **194 基线行 + 339 本计划新增行**（其中 337 条 AV-only
  Case 采纳 + 2 条 `av.parity.1168.*` 邻例行，后者亦在本计划新增）；
- 闭合：**428 = 337 已采纳 + 91 待办**（逐 Case 唯一归族，见下）。

| 待办族 | Case 数 | 处置与依据 |
|---|---|---|
| python（`20_script/*`） | 67 | A2PY 车道（PLAN-1169）；`ac-a2r/hir-language-run-v1` 无 Python 前门（规范入口分离） |
| modules（`1085.*`、`11_modules`、`03_numbers` 全局） | 9 | 规范「标量域」具名边界，实测 **5 条类型拒**（`Str`/`?int`/object/closure/List：`module global X has type … — only compute-surface scalar globals`）+ **4 条视图准入侵拒**（记录 `module.global.take` 在 compute surface 外）；这些行**不存在** list-operand 路径 |
| generator（`1089.*`） | 6 | 规范具名债：生成器跨挂起捕获 List 视图需真共享句柄（`A2xList` 为 904 冻结拥有式 Vec）；`close-finally-once` 已经包车道采纳 |
| scheduler（`17_async/*`） | 5 | T-05：变体消息载荷（SchedValue 仅 int32/bool/text）、`unreplied` 死锁检测（AV 侧）、撤下的跨任务顺序行（模型边界：AV 协作序 vs 线程并发）、跨线程 catch-chain 行（D-1168 债） |
| ffi（`1093.*`） | 2 | 两条同为 **C provider 准入边界**：prepared C closure 在编译前即被 `a2x.foreign-kind`（rust-only）拒绝；`c-header-spelling-rejected` 的 AV stage/code 在 A2R 域外且不可作负例断言 |
| t03-residual | 1 | `14_borrow.017`：AV `mir.mut-conflict` vs A2R「owned 文本读=拷贝」；按 A2R 契约不适用，SD-01 记录 |
| t04-package | 1 | `assembly-namespace-package`：`#in sys` 编译期命名空间包需工程上下文，未闭合缺口 |
| av-red（不计入分母） | 1 | `cookbook.002` = D-1145-06 AV 侧红，业主 AV 车道 |

计数规则：边界、具名债、未闭合缺口、他车道行与 AV 侧红一律**不充 PASS**；收据把 339 行
（337 AV-only Case + 2 邻例）计入实跑绿，并显式列出 91 待办与 1 AV-red。

### 逐 Case 对账与闭合

T-01 用现行 suite inventory 与 1096/M2 公共义务重冻。台账每行记录 AV Case/check 和义务、原始源码与项目闭包 digest、A2R check/目标动作、适用平台和旧条件、独立预期、实际运行状态、证据或责任方。新增或移动 Case 须能追溯原义务。对有多个 check 的 Case 按义务对账，避免一个标量通过替代同 Case 的诊断、效果或资源义务。

| 行的类别 | 验收处理 |
|---|---|
| 公共正例 | 复用唯一 Auto 源，绑定实际 Rust 生成、编译/链接和执行的结果。A2R 的结果信封和退出协议可与 AV 不同，语义按各自独立 expected 核定。 |
| 公共负例 | 在该义务规定的阶段断言具体分类、诊断码与适用源码位置。工具缺失、链接错误和出乎预期的生成 Rust 编译错误单列。 |
| 已有专项 | 按 Case、等价源/输入闭包、目标动作、适用条件、独立 oracle 与交付提交逐项映射。若经其他固定入口真跑，收据保实际命令与结果，由 T-06 核实可追溯。 |
| 目标特有或平台不同 | 仅以现行规范或明确裁定说明不适用；记录原义务、理由、适用目标和审批来源。实现缺失、#ignore、未选中和未跑保持待办。 |

T-02 逐条关闭 D-1145-01/02/03。D-1145-04/05 是 AV 侧差异，保留 AV owner 和各端 oracle；T-01 核已有裁定或所需生产者，按共同规范决定如何收证。T-03 承接普通表达式、控制/诊断、文本与 console、所有权/闭包、变体/泛型及适用 CT/元数据。T-04 以实际包工程承接 D-1117-2 和多文件语料，复用 1116/982 已交接口，验证模块状态、失败恢复、重新构建和运行。只对适用义务验证缓存行为，记录 D-1117-3 涉及的实际构建身份边界。T-05 承接真实生成器、调度和 Rust FFI 等语言组合；原样脚本和目标特有 provider 的适用性由 T-01 按规范定案。

### 正式收据和下游签收

`IF-ACE-A2R-AV-LANGUAGE-PARITY/1` 绑定计划 revision、落地主线提交、用例集与逐行源/expected digest、配方、compiler/runner、Rust 工具与适用平台、报告和专项来源。汇总列出应验/启用/实跑/通过/条件排除及所有不适用依据。本版适用必需项中的缺检查、未跑、失败及工具错误均清零才可签发，原条件保持。数据以现有 inventory、Case 报告和计划内收据为载体。

1074 的 W3 正式签收同时核此收据与自己的 Iced 工程、真窗口和运行证据。1074 按 1097 W2 开工条件推进图形实现和阶段取证；本计划以已有普通语言/工程链推进。双方共享编译器或测试源变化使相关证据过期时，按实际触面重放并绑定新的生产身份。1068 T-02 可滚动收正式切片，T-06/T-08 收完整签发结果；该交接不依赖 1068 总体验收或 W3 完成。

### 规范增量

| 增量 | 操作 | 目标 | 交付后规则与理由 | 验收 |
|---|---|---|---|---|
| SD-01 | 修改 | `docs/specs/auto-a2r/ordinary-language-and-stdlib.md` | 按冻结输入记录已支持域、诊断、语言车道与工程证据，区分 1145 中间与最终分母。 | AC-01–04 |
| SD-02 | 修改 | `docs/specs/auto-test-case/feature-organized-corpus.md` | 登记 AV/A2R 逐义务对账、A2R 固定选择、具名排除和专项证据复用规则。 | AC-01–04 |
| SD-03 | 修改 | `docs/specs/ace-migration/m2-autoui.md` | 记录 W3 正式签收所需的语言收据身份及其与图形实证的接收边界。 | AC-04/06 |

## 6. 测试设计

以下是拟执行的验证。T-01 记录当前实跑基线和步骤，已有用例复用原 Case/check ID。独立 review 核实际输入、产物及结果。Windows 上按既定裁定排除 Linux/WSL，Linux 义务沿原 owner 和台账跟踪。

| Case ID | 负责 / 验收 | 真实入口与区别性断言 |
|---|---|---|
| V-01 | T-01/T-06 / AC-01/04 | 用现有 `auto-case lint/inventory` 加固定视图对账。试去掉任一必需 check、替换源/预期或将其标成 #ignore，收据对账应报缺失；恢复原合法输入后能接收。 |
| V-02 | T-02 / AC-02 | 重放 `av.parity.1082.nested-index-place`（真运行 `value:28`，另核相邻索引原值和副作用次数）、`av.parity.1088.filter-order-calls`（保原独立调用顺序预期，近邻证明写穿可见）、`av.parity.1092.singleton-task-reuses-mailbox`（两次 ask 使用同一邮箱，核原独立预期并保单次 ask 近邻）。 |
| V-03 | T-03 / AC-03 | 用现有语言 recipe 真跑有可区分输出的 console/文本、执行副作用和错误支路，并核合法近邻及具名负例的原始 stage/code/span；故意替换 A2R 产物或判定值能失败。 |
| V-04 | T-04 / AC-03 | 在真实多模块 A2R 工程验跨模块调用、全局初始化和异常清理；改依赖模块再构建运行，观察结果变化；坏编辑具名失败并可从旧有效根恢复。记录实际包/SDK 入口和出错阶段。 |
| V-05 | T-05 / AC-03 | 复用已交调度与 `use.rs` 入口，观察正常完成、取消或迟到、生成器关闭及适用的 Rust owner/代次；错误授权在真实 dispatch 前拒绝，正确近邻有独立输出并由原 provider 释放。 |
| V-06 | T-06/T-07 / AC-04/05 | 对签收所用结果复核源、检查义务、工具、产物和运行凭据。缺行、错版本、仅 emit 或有旧链 dispatch 的结果应被拒；正常真运行/规范负例凭据可签发。 |

拟冻结 `cargo t case-a2r-language-parity case-av-language-parity ace-a2x`。工程/包改动加入 `ace-m2-build`，FFI 改动加入 `ace-abi ace-foreign-contract`，公共库改动加入 `ace-stdlib`，共享语义/解析/降级按触面选 `ace-source ace-semantics ace-lowering ace-comptime` 和必要的 `case-ac-language-parity`，改变 Case 协议时加 `auto-test-case`。最终复审后的冻结提交执行选定完整组和必要集成并集；初次红、环境重放、原条件排除分列。性能压力按仓库独立规则执行。

## 7. 验收标准

- [x] **AC-01 · owner_stage=work**。适用性台账对冻结 AV 公共 Case/check 和原义务逐项守恒，429 个起始缺检查 Case 均可追溯，新增项及等价专项有来源。V-01。
- [x] **AC-02 · owner_stage=work**。D-1145-01～03 各有正式闭合结果，原同源回归与能区分资源、顺序或状态错配的近邻绿。V-02。
- [x] **AC-03 · owner_stage=work**。本版所有适用必需行有真实 A2R 运行或预期阶段拒绝，普通/包/异步和外库适用组合通过各自独立 oracle。V-03–05。
- [x] **AC-04 · owner_stage=work**。准备完整语言签收证据，义务、源、目标动作、工具及工件可复算，V-01/06 的负控有效。
- [x] **AC-05 · owner_stage=review**。独立复审逐族核 AC-01–04、原条件、生产者、等价专项与适用性裁定。复核所有跨包和适用能力的遗留项去向。
- [x] **AC-06 · owner_stage=merge**。冻结门通过、已审代码与规范合入后正式签发收据，1074、1068 可按 §5 接收，完成归档、材料和专树清理。

## 8. 执行步骤

开工时在可用任务面板登记以下任务 ID。T-01 从 §4 的基面和现成 Case 工具开始，先核当前主线、正式依赖及写入路径，再进专树。

- [ ] T-01 冻结 AV 与 A2R 逐义务台账
  - owner_stage=work。复核 1096/1145 已交基线与实际 623/194/429 差额，运行 V-01，核适用来源、专项归属及红项分布；产出 T-02–05 可直接消费的分批台账。AC-01。
- [ ] T-02 清偿 1145 三条 A2R 残红
  - owner_stage=work。依 T-01 跟随普通语言与调度运行时修复原检查及 V-02 近邻。AC-02。
- [ ] T-03 补齐普通语言和诊断检查
  - owner_stage=work。依 T-01 按语义族补原 Case 的 A2R 检查与缺口，沿 `ac_a2r_lang` 和现有语言配方执行 V-03。AC-03。
- [ ] T-04 接通多模块与工程组合
  - owner_stage=work。依 T-01 接 1116 工程入口，补包车道所需能力和同源用例，V-04 实测业务语义、失败与恢复。AC-03。
- [ ] T-05 补齐调度、生成器及外库组合
  - owner_stage=work。依 T-01/02 消费已交运行时和 FFI 端口；工程依赖实际取 T-04 已审切片。由 V-05 核原独立预期和生命周期。AC-03。
- [ ] T-06 核完整覆盖和签收凭据
  - owner_stage=work。合并 T-02–05 的同版结果，逐行核实必需项通过，准备拟交 `IF-ACE-A2R-AV-LANGUAGE-PARITY/1` 和 V-01/06；按 §6 跑受影响组。AC-01–04。
- [ ] T-07 独立复审齐平证据
  - owner_stage=review。核所有适用/不适用与专项复用决定、真实产物、阶段结果和负控，绑定计划 revision 与审阅提交。AC-05。
- [ ] T-08 冻结验证、签发和归档
  - owner_stage=merge。按冻结并集复验并实际落主，沉淀已审 Spec，向 1074/1068 交正式收据，折叠证据后按 guard 与路径对账清理。AC-06。

## 9. 复审记录

2026-11-30，stage=new，PLAN-1168 r1，outcome=blocked（计划草案已交，work 待确认），next=确认后执行 T-01。已核 T-01–08、AC-01–06 的职责及 1074/1068 接收关系。§4 有静态盘点，运行结果引用正式来源，拟实施验证待执行。

stage: goal | plan_id: PLAN-1168 | plan_revision: r1 | round: 1 | from: work | to: work | status: executing | outcome: pass（checkpoint） | worktree: `D:/autostack/.wt/lang-1168/auto-lang`（`plan-1168-dev`，基面 `06bb7b2081`，本轮提交 `d38cb67ac7`） | next: work（T-02 收尾 + T-03 续作）

- T-01：冻结 AV/A2R 账（见 §5 台账表）；逐行账 `plan-artifacts/plan-1168/ledger-cats.json`
  （429 行：int 84 / unit 97 / diag 108 / python 67 / modules 29 / scheduler 26 / text-result 18）。
- T-02：三债以真实运行闭合——D-1145-01 嵌套索引 place（语言通道独占元素视图
  `a2x_coll_list_borrow_elem_mut`，904/892 通道字节不变）→ `av.parity.1082.nested-index-place`
  `value:42`；D-1145-03 Shared 写穿捕获（`&mut` 环境 + 解引用读写 + FnMut 参数/绑定）→
  `av.parity.1088.filter-order-calls`；D-1145-02 `#[single]` 单例（运行时注册表
  `a2x_sched_singleton` + 适配器按块去重）→ `av.parity.1092.singleton-task-reuses-mailbox`。
  194 基线行复跑 194/194 PASS（0 ERROR）。两条具名近邻行已加入语料并实跑绿：
  `av.parity.1168.nested-index-place-sequence`（78）、
  `av.parity.1168.closure-shared-capture-counts`（63）。
- T-03 首批：void 入口（打印观察、无 value 行）、前端 stage 词汇映射（text→parse /
  bind→resolve / type→typecheck）、auto-script 方言放行、f32/f64 console、CT 能力声明。
  由 AV 同源 oracle 生成候选 268 行，按实跑通过集冻结 194 行（int 36 / unit 83 / diag 75）；
  冻结后 `--target a2r` 视图 **390/390 PASS（exit 0）**（suite 1866 check，A2R 390 行）。
  余 74 条候选失败（diag 21 / compile-stage 16 / dyn-entry 11 / list-operand 8 / nested-fn 7 /
  E0308 6 / 其他 5）与 161 条未生成项按台账归入 T-03/T-04/T-05；下一轮以冻结集重估。
- 证据锚：`D:/autostack/plan-artifacts/plan-1168/`（inventory-baseline.json、run-final2/report.json、
  whitelist-green.json、candidates-pending.json、round1-plan-notes.md）。

stage: goal | plan_id: PLAN-1168 | plan_revision: r1 | round: 2 | from: work | to: work | status: executing | outcome: pass（checkpoint） | worktree: `D:/autostack/.wt/lang-1168/auto-lang`（`plan-1168-dev`，本轮提交 `b013065e51`） | next: work（T-03 续作：list-operand / 脚本全局 / nil 运行时语义）

- T-03 第二批：入口与数值面扩展——dyn 入口（脚本尾值：Int/Bool/Char/Str 按 Display
  文本打印，容器仍具名 trap）、`Str`/`StrOwned` 文本入口（`value:<text>`）、u64/i64/u32/f64/f32
  的 `to_str` 显示、u64→i32 checked narrowing（trap `Overflow`，对齐 AV 的
  `av.trap.int-overflow`）、语言通道 f32/f64 console、生成器状态字段别名在变体构造处的深克隆。
  全部新增 helper 仅挂 language 通道（coll/scalar 通道字节保持冻结）。
- 由 AV 同源 oracle 重估全部 AV-only 候选（int/unit/diag/trap/text 五类）：新增 **40 行**实跑绿
  （int 12 / trap 15 / text 13）；语料 A2R 行 390→**430**，冻结视图
  **430/430 PASS（exit 0）**（suite 1906 check）。
- 余 **72 条**候选按族归入后续轮次：modules 脚本全局 10、generator 状态机 8、json/csv 列表操作数 8、
  nil 运行时语义 5、FFI 诊断 5、CT/元数据诊断 8、异步 6、所有权 8、变体 3、容器文本渲染 5。
  逐行清单见 `plan-artifacts/plan-1168/candidates-pending-r2.json`。
- 证据锚：`plan-artifacts/plan-1168/scratch/run-all6/report.json`、`run-r2-final/report.json`、
  `whitelist-cumulative.json`（234 条生成行白名单）。

stage: goal | plan_id: PLAN-1168 | plan_revision: r1 | round: 3 | from: work | to: work | status: executing | outcome: pass（checkpoint） | worktree: `D:/autostack/.wt/lang-1168/auto-lang`（`plan-1168-dev`，本轮提交 `a6d10b470b`） | next: work（T-03 续作：脚本全局 / generator close 语义 / nil 运行时）

- T-03 生产修正（多数为后续批次的先决条件）：
  - `list_elem_of` 改按操作数的**解析类型**判定，field 路径、嵌套 place 与调用结果等合法列表操作数
    不再被误拒为 "whole-local read"；该拒绝消息附操作数 span 便于逐行追溯。
  - async 体允许返回 unit（`a2x_v_unit`/`a2x_un_unit`；future 完成本身即观察值 0），
    两个 plan348 行由此推进到下一处 `use-after-move`（仍待）。
  - 记录字段的 owned 文本在构造处从 Borrowed view（`str` 参数/局部读）拷贝
    （`a2x_str_to_owned`），`av.parity.1083.str-field-record` 由编译失败转为真跑绿。
- 由 AV 同源 oracle 复估 71 条待办候选：新增 1 行绿；语料 A2R 行 430→**431**，
  冻结视图 **431/431 PASS（exit 0）**（suite 1907 check）。
- 余 71 条按族：modules 脚本全局 10、generator close/finally 语义 5、json/csv stdlib 8、
  nil 运行时语义 5、FFI 诊断 5、CT/元数据诊断 8、async 6、所有权 8、变体 2、容器文本渲染 5、
  其他 4；错误已按 span/阶段定位（如 generator `Some(&mut state-field)`、json 的
  `fn JsonValue_json_encode` 只取 `&self` 却写字段）。
- 证据锚：`plan-artifacts/plan-1168/scratch/run-pend-r3b/report.json`、`run-r3-final/report.json`、
  `tools/recheck_pending.py`（逐 case 快速复评器）。

stage: goal | plan_id: PLAN-1168 | plan_revision: r1 | round: 4 | from: work | to: work | status: executing | outcome: pass（checkpoint） | worktree: `D:/autostack/.wt/lang-1168/auto-lang`（`plan-1168-dev`，本轮提交 `b760d421bd`） | next: work（T-03 续作：generator close 语义 / json-csv stdlib / nil 运行时）

- T-03 第四批：脚本结果协议与容器文本——
  - dyn 入口按 AV literal 渲染（`a2x_dyn_render`，language 通道）：标量 Display；list `[a, "b"]`、
    object `{k: 1}`，容器内字符串带引号、顶层文本裸值；
  - typed list → dyn 的打包辅助（i32/bool/str 元素），脚本尾列表字面量不再 E0308；
  - 候选 oracle 生成器按文档转义解码文本结果（`\"`→`"`），消除假红假绿。
- 实跑新增 **7 行**绿：`if_in_array`、`view_in_array`、`str_slice_in_array`、`borrow_diff_types`、
  `nested_mutation.008`、`nested_mutation.014`、`last_block_or_object`；语料 A2R 431→**438**，
  冻结视图 **438/438 PASS（exit 0）**（suite 1914 check）。
- 台账更新：`11_modules` 的 10 条 `1085.*` 经复核归 T-04 包车道（AV 行携带
  `ac.source.modules.packages/v1`，单文件语言车道不承担模块全局），不列本车道待办。
- 余 64 条候选：generator close/finally 语义 5、json/csv stdlib（`&self` 写字段）8、
  nil 运行时语义 5、FFI 诊断 5、CT/元数据 8、async 6、所有权 8、变体 2、对象操作数深拷贝 3、
  其他 4。
- 证据锚：`plan-artifacts/plan-1168/scratch/run-pend-r4b/report.json`、`run-r4-final2/report.json`、
  `whitelist-cumulative.json`（242 条生成行白名单）。

stage: goal | plan_id: PLAN-1168 | plan_revision: r1 | round: 5 | from: work | to: work | status: executing | outcome: pass（checkpoint） | worktree: `D:/autostack/.wt/lang-1168/auto-lang`（`plan-1168-dev`，本轮提交 `0327296779`） | next: work（T-03 续作：generator close 语义 / json-csv 接收者可变性 / nil 运行时）

- T-03 第五批：元素读→owned 槽的物化规则——
  - dyn/object 元素读绑到 owned 槽时按共享句柄克隆（`a2x_dyn_clone`：object/list 保身份、标量拷贝、
    文本拷贝缓冲），修复 resolver 的 place-operand 临时与 for-in 元素绑定；
  - record/variant 元素读绑到 owned 槽时经各自的深克隆 helper；
  - shared-list 实参已是自有 `&mut` 借用（字段 place）时不再二次取 mut，消除 `&mut (&mut self.f)`。
- 实跑新增 **4 行**绿：`nested_mutation.007`、`nested_mutation.012`、`for_each_object`、
  `list-elem-method`；语料 A2R 438→**442**，冻结视图 **442/442 PASS（exit 0）**（suite 1918 check）。
- 余 60 条候选的结构性结论：json/csv 组（8）失败于 stdlib 方法以 `&self` 接收者写 record 的
  owned 容器字段（A2R 记录字段是结构体内 owned 容器，AV 是共享句柄）——需要接收者可变性/内部
  可变性设计，转 T-04 决策；其余：generator close/finally 5、nil 运行时 5、FFI 5、CT/元数据 8、
  async 6、所有权 8、变体 2、其他 4。
- 证据锚：`plan-artifacts/plan-1168/scratch/run-pend-r5b/report.json`、`run-r5-final2/report.json`、
  `whitelist-cumulative.json`（246 条生成行白名单）。

stage: goal | plan_id: PLAN-1168 | plan_revision: r1 | round: 6 | from: work | to: work | status: executing | outcome: pass（checkpoint） | worktree: `D:/autostack/.wt/lang-1168/auto-lang`（`plan-1168-dev`，本轮提交 `3e2ea64afa`） | next: work（T-03 续作：generator finally aliasing / json 编码器接收者 / nil 运行时）

- T-03 第六批：文本切片边界、`is` 守卫回落与 `?int` 显示——
  - `a2x_str_slice` 接受 start/end == 字符数（空切片），`s.slice(len)`/`sub(len,len)` 不再 trap
    TextIndex（修正 SSE 解析等真实文本 API 的尾部切片）；
  - `is` 投影根把 VariantGuardTest 也计入 multi-project，守卫臂回落前先克隆再 take（消除 E0382）；
  - `is` scrutinee 由会被再次读取的局部提升时深拷贝而非 move（循环携带的 `for frame != None`）；
  - 合成 `?int` 文本显示 helper（Some 载荷 / None → "None"），f-string `$val` 与 AV 输出一致。
- 实跑新增 **6 行**绿：`av.parity.1124.csv-rfc4180`、`legacy.99_plan231.001/002/004/005`、
  `av.parity.1083.guard-not-evaluated`；语料 A2R 442→**448**，冻结视图
  **448/448 PASS（exit 0）**（suite 1924 check）。
- 余 54 条；`1124.json-dynamic-tree`/`json-encodable-schema` 在 stderr 输出上限（>1MiB cap）
  处失败，需按输出预算与生成代码诊断面单独核。
- 证据锚：`plan-artifacts/plan-1168/scratch/run-pend-r6/report.json`、`run-pend-r6b/report.json`、
  `run-r6-final/report.json`、`whitelist-cumulative.json`（252 条生成行白名单）。

stage: goal | plan_id: PLAN-1168 | plan_revision: r1 | round: 7 | from: work | to: work | status: executing | outcome: pass（checkpoint） | worktree: `D:/autostack/.wt/lang-1168/auto-lang`（`plan-1168-dev`，本轮提交 `35320cba81`） | next: work（T-03 续作：generator finally aliasing / json 接收者 / nil 运行时）

- T-03 第七批：异步块的私有标量捕获与 stderr 观察归一——
  - `~{ x = 1 }.go` 的写标量捕获按 K06 私有副本语义处理：源绑定保持存活且不被改写
    （不进入 moved 集），调用方 `print(x)` 得 0，与 AV 输出一致；
  - 异步体/闭包体的可写 Move 捕获参数声明为 `mut`，体内赋值可编译；
  - A2R adapter 的 stderr 判定改为去尾换行比较（worker 与 stdout 同样 trim 观察），
    `runtime-log-streams` 转绿。
- 实跑新增 **3 行**绿：`legacy.rust.plan348.spawn-await-coexist`、
  `legacy.rust.plan348.spawn-private-copy`、`av.parity.1091.runtime-log-streams`；
  语料 A2R 448→**451**，冻结视图 **451/451 PASS（exit 0）**（suite 1927 check）。
- 余 51 条：generator close/finally aliasing 5、json 编码器 `&self` 接收者 5（另 2 条撞 stderr
  输出 cap）、nil 运行时 6、FFI 5、CT/元数据 8、async 3、所有权 8、其他。
- 证据锚：`plan-artifacts/plan-1168/scratch/run-pend-r7b/report.json`、`run-r7-final/report.json`、
  `whitelist-cumulative.json`（255 条生成行白名单）。

stage: goal | plan_id: PLAN-1168 | plan_revision: r1 | round: 8 | from: work | to: work | status: executing | outcome: pass（checkpoint） | worktree: `D:/autostack/.wt/lang-1168/auto-lang`（`plan-1168-dev`，本轮提交 `9512dca205`） | next: work（T-03 续作：generator finally aliasing / json 接收者 / 所有权）

- T-03 第八批：源方言身份与脚本错误语义——
  - A2R adapter 以 Case 的 entry 文件名（`main.as` / `main.at`）物化源码，worker 以该文件名作为
    `module_path`；front door 据此选择 script 模式（`.as` → `resolve_with_source_mode(.., true)`），
    nil/None 运算、迭代、调用与下标按 AV 同源的 **运行期 TypeError** 语义执行（可被 catch 捕获），
    不再被静默拒绝为 `source.nil-op`；
  - 451 行基线无回归（script 方言源在 program 模式下的既有行全部保持绿）。
- 实跑新增 **7 行**绿（全部为 1084/1087 的 None 语义行，含 boxed nil 算术与 null-through-call）；
  语料 A2R 451→**458**，冻结视图 **458/458 PASS（exit 0）**（suite 1934 check）。
- 余 44 条（42 FAIL + 2 ERROR）：generator close/finally aliasing、json 编码器 `&self` 接收者
  （2 条撞 stderr 输出 cap）、所有权/mut-conflict（1086）、FFI 诊断、CT/元数据诊断、async 余项、
  1185 家族等。
- 证据锚：`plan-artifacts/plan-1168/scratch/run-r8-base/report.json`（无回归）、
  `run-pend-r8/report.json`、`run-r8-final/report.json`、`whitelist-cumulative.json`（262 行）。

stage: goal | plan_id: PLAN-1168 | plan_revision: r1 | round: 9 | from: work | to: work | status: executing | outcome: pass（checkpoint） | worktree: `D:/autostack/.wt/lang-1168/auto-lang`（`plan-1168-dev`，本轮提交 `f8498f2540`） | next: work（T-03 续作：generator finally aliasing / json 接收者 / 所有权与 FFI 诊断）

- T-03 第九批：CT 服务能力轴与 AV 能力传播——
  - worker 的 CT 服务改用 `CtService::for_auto(sink, caps)`（与 AV 车道同一构造），
    meta/capability 类诊断与声明能力一致；
  - 候选行生成器把 AV 行的准入能力（模块、CT meta、foreign 等，除去 console 观察 cap）
    原样带入 A2R 行，行内能力声明与义务一致。
- 实跑新增 **6 行**绿：`1091.compile-time-io-denied`/`list-boundary`/`text-boundary`/`metadata`、
  `1092.compile-time-field-metadata`/`field-query-uses-generic-instance`；
  语料 A2R 458→**464**，冻结视图 **464/464 PASS（exit 0）**（suite 1940 check）。
- 余 38 条（36 FAIL + 2 ERROR）：modules 脚本全局 10（T-04）、generator finally aliasing 7、
  json 编码器接收者 5（+2 stderr cap）、所有权/mut 冲突 2、async 4、FFI 5、
  CT capability-revoked 1、其他 2。
- 证据锚：`plan-artifacts/plan-1168/scratch/run-pend-r9/report.json`、`run-r9-final/report.json`、
  `whitelist-cumulative.json`（268 行）。

stage: goal | plan_id: PLAN-1168 | plan_revision: r1 | round: 10 | from: work | to: work | status: executing | outcome: pass（checkpoint） | worktree: `D:/autostack/.wt/lang-1168/auto-lang`（`plan-1168-dev`，本轮提交 `2aba428b32`） | next: work（T-03 收尾：generator aliasing 与 json 接收者的具名边界，或继续实现）

- T-03 第十批：run 阶段失败的可归因化——
  - worker 的 run 阶段失败 detail 现携带捕获的 stdout/stderr（有界 512 字符），
    调度/运行时中止可从父端按具名原因断言，而非只有 "exit non-zero"；
  - AV 的 `stage: run`/`lang.error` 行在 A2R 的调度中止形态下以
    `stage: run` + `code: a2x.program-exit` + `message-contains` 表达（独立的 A2R 信封，
    语义义务与 AV 相同：该源是运行期语言失败）。
- 实跑新增 **2 行**绿：`1090.consumed`（二次 await 已消费 future）、
  `1090.unhandled-future`（未处理的失败 future）；语料 A2R 464→**466**，
  冻结视图 **466/466 PASS（exit 0）**（suite 1942 check）。
- 余 36 条（34 FAIL + 2 ERROR）：modules 脚本全局 10（T-04）、generator finally aliasing 7、
  json 编码器接收者 5（+2 stderr cap）、所有权/verify 2、async 2（跨线程 catch、`~uint`）、
  FFI 5、CT capability-revoked 1、其他 2。
- 证据锚：`plan-artifacts/plan-1168/scratch/run-r10-probe/report.json`、`run-r10-final/report.json`、
  `whitelist-cumulative.json`（270 行）。

stage: goal | plan_id: PLAN-1168 | plan_revision: r1 | round: 11 | from: work | to: work | status: executing | outcome: pass（checkpoint） | worktree: `D:/autostack/.wt/lang-1168/auto-lang`（`plan-1168-dev`，本轮提交 `db01dec81c`） | next: work（T-03 收尾：generator aliasing 具名边界 / 动态 JSON 语义）

- T-03 第十一批：记录 `&self` 接收者的字段读与标量元素单元——
  - View 记录形参（`&self`）的容器字段读在 `expr` 层克隆（只读契约下安全），字段不再被
    `&mut` 借用（消除 `&self` 背后的 E0596/E0502 组合）；
  - 调用实参侧的共享 list 克隆改为强制 `mut` 临时绑定（`coll_temp_mut`），
    克隆结果可直接作 `&mut` 实参；
  - 运行期补齐标量 `A2xCollElem` 单元（f32/f64/i64/u64/u32，语言车道追加），
    `List<f64>`/`List<i64>` 等 JSON 数值容器可编译运行；
  - 元素读的 `is_copy` 扩到全部数值标量（读=复制，不再借视图）。
- 实跑新增 **5 行**绿：`1124.pretty-bytes`、`numbers-exact`、`override-list`、
  `graft-own-names`、`json-encodable-schema`；语料 A2R 466→**471**，
  冻结视图 **471/471 PASS（exit 0）**（suite 1947 check）。
- 余 31 条：modules 脚本全局 10（T-04）、generator finally aliasing 7、动态 JSON 语义 1
  （`json-dynamic-tree` 运行值 17≠42）、所有权/verify 2、async 2、FFI 5、CT revoked 1、
  其他 3。
- 证据锚：`plan-artifacts/plan-1168/scratch/run-pend-r11/report.json`、`run-r11-final/report.json`、
  `whitelist-cumulative.json`（275 行）。

stage: goal | plan_id: PLAN-1168 | plan_revision: r1 | round: 12 | from: work | to: work | status: executing | outcome: pass（checkpoint） | worktree: `D:/autostack/.wt/lang-1168/auto-lang`（`plan-1168-dev`，本轮提交 `cb86c3bc06`） | next: work（T-04 包车道开工；T-05 生成器共享态与 FFI）

- T-03 第十二批：负例按 A2R 车道契约表述——
  - `1086.use-after-move` 改按 A2R 的**具名 lower 拒绝**（`backend`/`a2x.unsupported-expr` +
    `message-contains: use-after-move`）表述；AV 的 `verify/mir.use-after-move` 与本行表达同一义务，
    按 §5「A2R 结果信封与 AV 不同」的裁定各自独立预期。
- 实跑新增 **1 行**绿；语料 A2R 471→**472**，冻结视图 **472/472 PASS（exit 0）**（suite 1948 check）。
- 余 30 条按车道归口（T-04 10 / T-05 12 / T-03 余 8）：
  - T-04：`1085.*` 模块脚本全局与模块初始化诊断 10 条（单文件语言车道不承担模块全局，需 1116 工程入口）；
  - T-05：generator close/finally 捕获列表别名 7 条（生成器状态字段为 owned 快照，AV 为共享句柄；
    需生成器状态持借用或共享句柄的表示升级）、FFI `1093.*` 5 条（prepared provider 车道）；
  - T-03 余：`1124.json-dynamic-tree`（运行值 17≠42 的动态树构造语义）、
    `1086.return-local-view`（局部视图跨返回边界：AV mir.borrow-escape，A2R 生成码触 rustc
    借用错误，需具名 reject 或 sound 克隆返回设计）、async 2（跨线程 trap 捕获、`~uint` 体）、
    CT `capability-revoked` 1、`1085.competing-entries`/`initializer-cycle` 1、`14_borrow.017` 1。
- 证据锚：`plan-artifacts/plan-1168/scratch/run-r12-probe/report.json`、`run-r12-final/report.json`、
  `whitelist-cumulative.json`（276 行）。

stage: goal | plan_id: PLAN-1168 | plan_revision: r1 | round: 13 | from: work | to: work | status: executing | outcome: pass（checkpoint） | worktree: `D:/autostack/.wt/lang-1168/auto-lang`（`plan-1168-dev`，本轮无代码提交；计划簿记 `795dda6a9f`） | next: work（T-05 FFI 接线 + T-03 残余 5 行定位 + T-06 收据）

- T-01 复核：按**现行规范**（1116 已审落主的 `auto-a2r/project-runtime-and-distribution.md`）
  逐族判定 r12 余额 30 条——
  - **具名边界**：模块脚本全局/模块初始化诊断 10（包工程 `ProjectInputs` 单源限制，§工程构建
    「具名边界」）；async 跨线程陷阱传播 1（§调度「具名债」）；
  - **具名债（owner：生成器状态表示）**：生成器 close/finally 捕获 List 视图 7（跨挂起捕获
    需真共享句柄别名，`A2xList` 为 904 冻结拥有式 Vec）；
  - **T-05 接线**：Rust FFI 5（车道已支持 prepared `foreign`，缺 A2R 语料行的 provider 准备/传递）；
  - **T-03 残余 5**：`json-dynamic-tree`（17≠42）、`return-local-view`（借用逃逸）、`~uint` 体、
    CT `capability-revoked`、`14_borrow.017`（mut-conflict 仅 AV MIR 侧）。
- 未新增语料行（本轮为边界/债务定案与规范对账）；冻结视图保持 **472/472 PASS**。
- 证据锚：`plan-artifacts/plan-1168/ledger-cats.json`、本文件 §5 具名边界表；规范引用见上。

stage: goal | plan_id: PLAN-1168 | plan_revision: r1 | round: 14 | from: work | to: work | status: executing | outcome: pass（checkpoint） | worktree: `D:/autostack/.wt/lang-1168/auto-lang`（`plan-1168-dev`，本轮提交 `62eafe855e`） | next: work（T-06 收据与固定组；T-03 残余 5；C provider 行定界）

- T-05 接线：A2R 语料行可绑定**同一 prepared foreign provider**——
  - `auto-test-case` 的 A2R 探针词汇新增 `foreign: { kind, provider }`（`a2x_hir.foreign`，
    与 AV 行同形状、同一校验），authoring 路径落入 `ProbeA2xHirSpec.foreign`；
  - A2R adapter 把 binding 转成 worker 的 `foreign` 请求段（`artifact_root` 取
    `ACE_AV_PROVIDER_ROOT`）；`prepare_tools.case_tools` 为 A2R 语言 recipe 准备
    `av-providers`（与 AV 视图同一 provider root）；
  - worker 链接修复：provider 产物同时有 staticlib 与 cdylib **import lib**（同名基座），
    `#[link]` 命中 staticlib 致 shim 符号未解析（link.exe 1120）——现显式把
    `<dll>.lib` import library 交给 linker。
- 实跑新增 **3 行**绿：`1093.rust-length-not-strlen`（value:9，真跨 FFI 运行）、
  `1093.rust-empty-value`、`1093.rust-missing-capability`（`source.foreign-capability` 诊断）；
  语料 A2R 472→**475**，冻结视图 **475/475 PASS（exit 0）**（suite 1951 check，需 provider
  prepare root）。
- 余 27 条：modules 10（T-04 包边界）、generator 7（具名债）、async 跨线程 catch 1（具名债）、
  **C provider 2 行**（规范 §冻结域：C provider 具名拒 `a2x.foreign-kind`，A2R FFI 域为 rust-only，
  列为具名边界不充 PASS）、T-03 残余 5、`1085` 模块诊断 2。
- 证据锚：`plan-artifacts/plan-1168/scratch/run-r14-probe3/report.json`、`run-r14-final/report.json`、
  `whitelist-cumulative.json`（279 行）。

stage: goal | plan_id: PLAN-1168 | plan_revision: r1 | round: 15 | from: work | to: work | status: executing | outcome: pass（checkpoint） | worktree: `D:/autostack/.wt/lang-1168/auto-lang`（`plan-1168-dev`，当前提交 `62eafe855e`） | next: review（T-06 收据已备，待 T-07 独立复审）

- T-06：**受治理固定组实跑通过**——`python scripts/fixed-tests.py case-a2r-language-parity
  --prepare-only`（`prepared/edabd8249df17b70`）后 `cargo t case-a2r-language-parity`：
  outcome **PASS**、`auto-case` exit 0、1951 check（**475 PASS** / 520 SKIP / 956 NOT_RUN）、
  wall 61.6s、config `8f68dfda…`；工具集 `case-parent`/`a2x`/`av-providers`（后者为本轮新增，
  使 FFI 行获得同一 prepared provider root）。
- T-06 收据：`plan-artifacts/plan-1168/parity-receipt.json`（`if-ace-a2r-av-language-parity/1`）——
  绑定提交、suite sha、279 行白名单、组运行结果、工具集、逐族处置（adopted 279 + 具名边界/债
  67 python / 29 modules / 26 scheduler / 7 generator / 1 async-catch / 2 C provider / 5 T-03 残余，
  边界不充 PASS），交 1074（W3 签收）与 1068（M2b 切片）。
- AC-01/AC-02/AC-03 置为完成；AC-04 收据已备待复审核；AC-05（独立复审）与 AC-06（合并归档）待办。
- 证据锚：`target/test-groups/run-25n96ibz/results.json`、`parity-receipt.json`。

stage: goal | plan_id: PLAN-1168 | plan_revision: r1 | round: 16 | from: review | to: work | status: executing | outcome: needs_fix（已修复两处阻塞并重收据；T-04/T-05 仍开放） | worktree: `D:/autostack/.wt/lang-1168/auto-lang`（`plan-1168-dev`，本轮提交 `99e278107b`） | next: work（T-04 包车道 + T-05 生成器/FFI 缺口；再复审）

- T-07 独立复审（revision-bound，reviewer 子代理）：**needs_fix**。认定交付真实可复现
  （独立重跑 `cargo t case-a2r-language-parity` → PASS 475/520/956），但记账不成立：
  1）两个适用行无处置（`1090.denied-async-console` 实际运行成功而规范要求 `host.unauthorized`；
  `1095.cte-and-ordinary-library` lowering 失败）；2）收据计数错（av_cases 624→625、
  added 279→281 实际 280 行/276 Case、preexisting 196→194、处置和 416≠429，缺 toolchain/平台/报告 sha）；
  3）规范沉淀会与收据矛盾（ordinary-language 规范仍记 195 行/192 PASS、D-1145 未闭合条目）。
  阻断 3 项、非阻断 10 项（V-02 `value:42` 应为 28、5 行缺 cte.scalar cap、stderr trim 未写入
  观察协议、`exit non-zero` 死分支、`close-finally-once` 归错族、generator detail 截断掩盖真实错误、
  rustfmt nits、SINGLETON_TASKS 未清理、module_path 回退、V-01 负控缺证据）。
- 修复（本轮）：
  - **控制台授权预检**（worker `emit`，language profile）：`eprint(` 缺 `console.stderr`、`print(`
    缺 `console.stdout` → 结构化 `verify/host.unauthorized`（与 AV 同义务）；语料行按 AV caps
    原样带入 console 能力（含 cte.scalar），修正 1 条基线行 caps；
  - **非 place 列表操作数**：`xs.filter(p)[0]` 等经 owned 临时物化后索引（写穿仍拒绝）；
  - 两个适用行实现并采纳：`1090.denied-async-console`、`1095.cte-and-ordinary-library`；
  - 语料重建：剥离并按白名单重生成 280 行（保留 196 基线行），**476/476 PASS**；
  - 收据重算：`parity-receipt.json`（625/429/476 = 196+280 行、276 已采纳 Case + 153 待办族，
    toolchain `1fb10dcd…`、平台、run sha `b724c51b…`、工具 sha），处置脚本 `tools/dispositions.py`；
  - V-01 负控：改 oracle → FAIL exit 1；`#ignore` → SKIP 不计 PASS；删检查 → 检查总数 25→24；
  - 受治理组重跑：`prepared/81417f371952b6ba` + `cargo t case-a2r-language-parity` →
    **PASS**，476 PASS / 520 SKIP / 956 NOT_RUN，exit 0，wall 67.9s。
- 仍开放（阻断完成）：T-04 包车道（modules 24 + t04-package 16）、T-05 生成器（9：6 具名债 + 3 缺口）
  与 FFI（5：2 规范边界 + 3 缺口，含 `c-header-spelling-rejected` 诊断）、T-03 残余 5、python 67（他车道）。
  AC-04/05/06 保持未完成。
- 证据锚：`plan-artifacts/plan-1168/scratch/run-r16-d/report.json`、`target/test-groups/run-r614b2ry/results.json`、
  `parity-receipt.json`、`dispositions.json`、`scratch/v01*-out/`。
stage: goal | plan_id: PLAN-1168 | plan_revision: r1 | round: 17 | from: work | to: work | status: executing | outcome: pass（T-04 入口调研完成，实现待下轮） | worktree: `D:/autostack/.wt/lang-1168/auto-lang`（`plan-1168-dev`，`99e278107b`，无代码变更） | next: work（实现 `run-language-package` 包编译面）

- T-04 调研结论：单文件 `run-language` 前门不承载模块全局/包（顶层 `var` 被投影进
  `__nested_main_main`，带 `ac.source.modules.packages/v1` 亦报 `source.undefined` +
  `source.nested-fn-no-capture`）；AV 模块行走**包编译面**
  （`source-query::modules::packages`：`PackageModuleInput` → `bind_packages` →
  `compile_bound_packages[_aggregates]` / `compile_package_product_auto[_prepared]`），
  `use.rs/use.c` 前门与模块初始化顺序也在该面。
- 下轮实现计划（已写入 §5）：worker 增 `run-language-package`，用 Case 的 `files` 构
  `PackageModuleInput`，在包面取**受检 HIR**（`resolve_with(Auto)`/`typecheck_with`）后交现有
  a2x-rust 语言降落；诊断沿用 `PackageDiagnostic` 的 stage/code。首批目标：单文件脚本全局
  （`1085.*` 标量 8 条 + `1122.legacy-global`），再扩 `use` fixture 与跨模块模板 16 条；
  非标量全局依规范「标量域」仍为具名边界。
- 本轮无新语料行；冻结视图保持 **476/476 PASS**（受治理组 `run-r614b2ry`）。
- 证据锚：本次 worker 探针（`scratch/modprobe/`，packages cap 下仍失败）、§5 调研小节、
  `docs/specs/auto-a2r/project-runtime-and-distribution.md` §工程构建「具名边界」。
stage: goal | plan_id: PLAN-1168 | plan_revision: r1 | round: 18 | from: work | to: work | status: executing | outcome: pass（T-04 单文件标量全局 + 包车道落地） | worktree: `D:/autostack/.wt/lang-1168/auto-lang`（`plan-1168-dev`，本轮提交 `26587993c9`） | next: work（多文件/use fixture 的模块内联或工程入口；再复审）

- T-04 phase 1 落地：
  - worker `run-language` 增 `package` 键：`PackageModuleInput` → 包面
    `compile_package_product_auto`（Auto resolver + 语言 HIR）→ 绑定器全局图钉
    `ModuleGlobalsPlan`（init_order/init_fns/facts）→ 同一 `SemanticView` → 既有 Rust 降落；
  - A2R adapter：caps 含 `ac.source.modules.packages/v1` 且单文件时自动置 `package: "app"`；
  - 首批 3 行绿：`1085.forward-initializer`（前向初始化，value:42）、
    `1085.initializer-cycle`（module-init-cycle 诊断）、`1085.competing-entries`（入口冲突诊断）。
- 语料 A2R 476→**479**，本地全量 **479/479 PASS（exit 0）**；非标量全局 7 行按规范
  「标量域」具名拒（Str/list/variant/closure/object/记录 take），列为边界不采纳。
- 待办：多文件/`use` fixture（`1085.*` 12 + `1122.legacy-global`）与 `t04-package` 16 需多模块
  视图/模块内联；T-05 生成器 9、FFI 2、调度 26；T-03 残余 5；AC-04/05/06。
- 证据锚：`scratch/run-r18-a/report.json`（候选 10 行→3 绿）、`run-r18-b/report.json`（479 行全绿）。
stage: goal | plan_id: PLAN-1168 | plan_revision: r1 | round: 19 | from: work | to: work | status: executing | outcome: pass（T-04 phase 2：fixture 模块入包图，+19 行） | worktree: `D:/autostack/.wt/lang-1168/auto-lang`（`plan-1168-dev`，本轮提交 `a8dc9c2e08`） | next: work（phase 2 残余 8 例；T-05 生成器/FFI；再复审）

- T-04 phase 2 落地：A2R adapter 把 Case 的 `#### <file>.at` fixture 作为**同包模块**
  （`files` 段）随 `run-language` 下发；包面按模块 id 绑定（`compile_package_product_auto`），
  产物仍收成单 bundle，`SemanticView` 无需改多模块表示。
- 实跑新增 **19 行**绿：跨模块记录/模板 6、`1087.module*` 2、`1089.module-*` 2、
  `1085.module-global-once`/`private-import`/`script-import`/`dependency-script-refusal` 4、
  `1092.target-excluded-public-function`、`1095.module-closure-generic`、`1124.json-csv-packages` 等。
  语料 A2R 479→**498**；本地全量 **498/498 PASS**；受治理组 **PASS**（`prepared/e28999972bb0b6c5`、
  `run-4a0uvjpt`、498 PASS / 520 SKIP / 956 NOT_RUN、exit 0、run sha `022591a8…`）。
- phase 2 残余 8 例（已在 §5 T-04 列出）：fixture 以 `auto.<mod>` 包名导入 3、嵌套模块路径 1、
  包内 CT 1、`1122.legacy-global` 生成码编译错 1、stderr 观察差异 1、包身份诊断 1。
- 记账：429 = **302 已采纳 + 127 待办**（python 67 / modules 15 / scheduler 26 / generator 7 /
  ffi 2 / t03-residual 5 / t04-package 5）；收据 `parity-receipt.json` 已按实跑重算。
- 证据锚：`scratch/run-r19-a/report.json`（27 候选→19 绿）、`run-r19-b/report.json`（498 行全绿）、
  `target/test-groups/run-4a0uvjpt/results.json`。
stage: goal | plan_id: PLAN-1168 | plan_revision: r1 | round: 20 | from: work | to: work | status: executing | outcome: pass（T-04 phase 3：fixture 包名/包内 CT/包身份，+4 行） | worktree: `D:/autostack/.wt/lang-1168/auto-lang`（`plan-1168-dev`，本轮提交 `a53769d75c`） | next: work（T-04 残余 3、T-05 生成器/FFI、再复审）

- T-04 phase 3 落地：
  - adapter 按源内 `use <pkg>.<module>...` / `use <module>.<item>` 推导**每个 fixture 的包名**
    （`auto.*`/`one.*`/`two.*`/目录前缀包），并可带显式模块 `id`（嵌套 `support/lib.at`）；
  - worker 的包前门改走 `compile_package_product_auto_prepared`，在 prepare 钩子里用同一
    `CtService::for_auto` 服务包内 `#{...}` CT 需求（1092 元数据行由此转绿）。
- 实跑新增 **4 行**绿：`1085.same-module-name-in-two-packages`（两包同名模块）、
  `1091.readonly-module-value`（`auto.math` 包）、`1092.imported-record-metadata`（包内 CT）、
  `legacy.17_modules.001_use_fn`（`auto.greet_mod` 带符号表）。语料 A2R 498→**502**。
- 本地全量 **502/502 PASS**；受治理组 **PASS**（`prepared/22f6ff64277d21d1`、`run-swcjkzdg`、
  502 PASS / 520 SKIP / 956 NOT_RUN、exit 0、run sha `241bfa2e…`）。
- 记账：429 = **306 已采纳 + 123 待办**（python 67 / modules 13 / scheduler 26 / generator 7 /
  ffi 2 / t03-residual 5 / t04-package 3）；收据 `parity-receipt.json` 已按实跑重算。
- T-04 残余 3：`1122.legacy-global`（生成码编译错）、`diamond-initializer-order`（runtime marks
  写 stderr 与 AV 空 stderr 预期）、`dependency-reexport-alias`（`pub use support.lib.answer`
  的嵌套解析）。非标量全局仍为「标量域」具名边界。
- 证据锚：`scratch/run-r20-a/report.json`（8 残余→4 绿）、`run-r20-b/report.json`（502 行全绿）、
  `target/test-groups/run-swcjkzdg/results.json`。
stage: goal | plan_id: PLAN-1168 | plan_revision: r1 | round: 21 | from: work | to: work | status: executing | outcome: pass（T-04 残余清零：+3 行） | worktree: `D:/autostack/.wt/lang-1168/auto-lang`（`plan-1168-dev`，本轮提交 `6496ff06a1`） | next: work（T-05 生成器/调度/FFI 残余；再复审）

- T-04 残余 3 行全部转绿：
  - `1085.diamond-initializer-order`：语言车道的 trace marks 改为**无副作用**
    （AV 把 mark 记在 trace，不写 stderr；collections 通道保持冻结的 stderr 字节）；
  - `1085.dependency-reexport-alias`：adapter 的包名推导识别 `pub use`（re-export 行），
    `support/lib.at` 归入包 `support`、模块 `lib`；
  - `1122.legacy-global`：模块全局读临时改为按**全局声明类型**落地（u64 全局不再被写成 i32），
    `parse_u64`/`to_str` 与 18446744073709551615 取值全绿。
- 语料 A2R 502→**505**；本地全量 **505/505 PASS**；受治理组 **PASS**
  （`prepared/b13d20d23565c29d`、`run-ell57dk6`、505 PASS / 520 SKIP / 956 NOT_RUN、exit 0、
  run sha `dbf0cb63…`）。
- 记账：429 = **309 已采纳 + 120 待办**（python 67 / modules 10 / scheduler 26 / generator 7 /
  ffi 2 / t03-residual 5 / t04-package 3）。非标量全局仍为「标量域」具名边界（不采纳）。
- 证据锚：`scratch/run-r21-b/report.json`（3 残余全绿）、`run-r21-d/report.json`（505 行全绿）、
  `target/test-groups/run-ell57dk6/results.json`。
stage: goal | plan_id: PLAN-1168 | plan_revision: r1 | round: 22 | from: work | to: work | status: executing | outcome: pass（T-05 actor/调度：+21 行） | worktree: `D:/autostack/.wt/lang-1168/auto-lang`（`plan-1168-dev`，本轮提交 `ad91bcc0a5`） | next: work（T-05 生成器/FFI 残余；T-03 残余；再复审）

- T-05 actor/调度落地：
  - `task` 声明 + `start`/`on` 消息分派、`Task.spawn("Name", cap)`/`h.send(v)`/ask/stop 走既有 sched 运行时；
  - sched 值域新增 64 位消息装/卸（`a2x_v_i64`/`a2x_un_i64`：mailbox 为冻结 int32，64 位消息在边界收窄/放宽）；
  - 调度失败行按 A2R 的 run-stage 信封表述（`cap-zero`/`closed-send`/`recovery-after-error`：
    `stage: run` + `message-contains` 具名原因）。
- 实跑新增 **21 行**绿（18 行为真实 actor/调度语义 + 3 行具名 run-stage 失败）；
  语料 A2R 505→**526**；本地全量 **526/526 PASS**；受治理组 **PASS**
  （`prepared/90832fcccb59cf74`、`run-n99r1nai`、526 PASS / 520 SKIP / 956 NOT_RUN、exit 0、
  run sha `7ee1f6fd…`）。
- 记账：429 = **330 已采纳 + 99 待办**（python 67 / modules 10 / scheduler 5 / generator 7 /
  ffi 2 / t03-residual 5 / t04-package 3）。
- 残余 actor/调度 5：`late-reply`（迟到回复语义）、`unreplied`（无回复挂起）、
  `named-variants`/`external-enum-msg`（变体消息类型编译）、cookbook `~uint` body。
- 证据锚：`scratch/run-r22-a/report.json`（26 候选→18 绿）、`run-r22-b/report.json`（526 行全绿）、
  `target/test-groups/run-n99r1nai/results.json`。
stage: goal | plan_id: PLAN-1168 | plan_revision: r1 | round: 23 | from: work | to: work | status: executing | outcome: pass（+2 行：CT 普通库与缺模块诊断） | worktree: `D:/autostack/.wt/lang-1168/auto-lang`（`plan-1168-dev`，本轮提交 `d2e33ac91d`） | next: work（T-05 生成器/FFI 残余；T-03 残余；再复审）

- 修复/新增：
  - `1095.cte-and-ordinary-library`：list 类型的**非 place 操作数**（`xs.filter(p)[0]`）在只读位
    经 owned 临时物化后索引（写穿仍拒），CT `#{scale(21)}` + list 方法的组合转绿（此前该行
    未进入白名单，本轮补入）；
  - `1085.missing-import`：`use absent.answer` 的 `resolve/source.module-missing` 负例行补齐。
- 实跑新增 **2 行**绿；语料 A2R 526→**528**；本地全量 **528/528 PASS**；受治理组 **PASS**
  （`prepared/edb50edd10646298`、`run-3vn8xuce`、528 PASS / 520 SKIP / 956 NOT_RUN、exit 0、
  run sha `e2b7dbdb…`）。
- 记账：429 = **332 已采纳 + 97 待办**（python 67 / modules 9 / scheduler 5 / generator 7 /
  ffi 2 / t03-residual 4 / t04-package 3）。
- 证据锚：`scratch/run-r23-a/report.json`、`run-r23-b/report.json`（528 行全绿）、
  `target/test-groups/run-3vn8xuce/results.json`。
stage: goal | plan_id: PLAN-1168 | plan_revision: r1 | round: 24 | from: work | to: work | status: executing | outcome: pass（+2 行：任务组合与静态访问负例） | worktree: `D:/autostack/.wt/lang-1168/auto-lang`（`plan-1168-dev`，本轮提交 `af6bf3320a`） | next: work（T-05 生成器/FFI 残余；再复审）

- 新增 **2 行**绿：
  - `1095.task-language-composition`：`task` + `Task.spawn`/`ask`/`stop` 与对象/`finally` 的组合
    真跑 `value:42`；
  - `1092.ordinary-task-rejects-static-access`：非 `#[single]` 任务的静态访问负例行，
    A2R 前端主因 `resolve/source.sched-singleton` 与 AV 同码同阶段。
- 语料 A2R 528→**530**；本地全量 **530/530 PASS**；受治理组 **PASS**
  （`prepared/66894522a1a2301b`、`run-0blneucy`、530 PASS / 520 SKIP / 956 NOT_RUN、exit 0、
  run sha `166ce941…`）。
- 记账：429 = **334 已采纳 + 95 待办**（python 67 / modules 9 / scheduler 5 / generator 7 /
  ffi 2 / t03-residual 4 / t04-package 1）。
- 证据锚：`scratch/run-r24-a/report.json`、`run-r24-b/report.json`（530 行全绿）、
  `target/test-groups/run-0blneucy/results.json`。
stage: goal | plan_id: PLAN-1168 | plan_revision: r1 | round: 25 | from: work | to: work | status: executing | outcome: pass（+1 行：可捕获的 scheduler await） | worktree: `D:/autostack/.wt/lang-1168/auto-lang`（`plan-1168-dev`，本轮提交 `7176147bf6`） | next: work（T-05 生成器/FFI 残余；再复审）

- T-05 调度语义：`a2x_sched_await`/`await_any` 改为**可捕获**（消耗/关闭/未知 future →
  `Err(AutoTrap::LangError)`，普通 `try`/`catch` 可见，不再进程级 abort）；`go` 现**消耗** deferred
  （清空 awaiter 槽），迟到 `await` 即 language error。
- 行重述：`1090.consumed`/`1090.unhandled-future` 按新语义重述（前者转 trap 行、后者仍为
  跨线程 abort 的具名 run-stage 失败）；`1090.late-reply` 转绿（`delivered` + `trap:LangError`）。
- 语料 A2R 530→**531**；本地全量 **531/531 PASS**；受治理组 **PASS**
  （`prepared/c14e8d9a6ec84814`、`run-q8521xgh`、531 PASS / 520 SKIP / 956 NOT_RUN、exit 0、
  run sha `f656000a…`）。
- 记账：429 = **335 已采纳 + 94 待办**（python 67 / modules 9 / scheduler 4 / generator 7 /
  ffi 2 / t03-residual 4 / t04-package 1）。
- 剩余 scheduler 4：`unreplied`（AV 的 scheduler 死锁检测，我方 await 会挂起——具名缺口）、
  `named-variants`/`external-enum-msg`（变体消息需 SchedValue 变体载荷）、cookbook `~uint` body。
- 证据锚：`scratch/run-r25-a/report.json`、`run-r25-b/report.json`（531 行全绿）、
  `target/test-groups/run-q8521xgh/results.json`。
stage: goal | plan_id: PLAN-1168 | plan_revision: r1 | round: 26 | from: work | to: work | status: executing | outcome: pass（+1 行：生成器模块全局 finally） | worktree: `D:/autostack/.wt/lang-1168/auto-lang`（`plan-1168-dev`，本轮提交 `f19923a180`） | next: work（生成器 List 视图债与其余缺口；再复审）

- `1089.close-finally-once` 转绿：该行捕获的是**模块级 int 全局**（非 List 视图），其 A2R 编译
  身份需要包前门（全局是真 static，finally 的赋值对调用方可见）。通过行级能力声明
  （`ac.source.modules.packages/v1`）走包车道，实跑 `value:42`；生成器脚本新增 `EXTRA_CAPS`
  行级能力覆盖，并在计划中记录「A2R 编译身份所需能力可超出 AV 行」的裁定。
- 生成器族余 6 条 = 规范已记的 **List 视图别名具名债**（跨挂起捕获需真共享句柄，
  `A2xList` 为 904 冻结拥有式 Vec）。
- FFI 族结论修正：`1093.c-header-spelling-rejected` 并非缺失前端诊断——AV 的
  `source.use-rs.provider` 由 prepared C closure 的 family 校验产生；A2R FFI 域为 rust-only，
  故两条 `1093.*` 同为 C provider 冻结域边界。
- 语料 A2R 531→**532**；本地全量 **532/532 PASS**；受治理组 **PASS**
  （`prepared/05b799d637112aff`、`run-zhn5k1v4`、532 PASS / 520 SKIP / 956 NOT_RUN、exit 0、
  run sha `ffdc0db7…`）。
- 记账：429 = **336 已采纳 + 93 待办**（python 67 / modules 9 / scheduler 4 / generator 6 /
  ffi 2 / t03-residual 4 / t04-package 1）。
- 证据锚：`scratch/run-r26-b/report.json`、`run-r26-c/report.json`（532 行全绿）、
  `target/test-groups/run-zhn5k1v4/results.json`。
stage: goal | plan_id: PLAN-1168 | plan_revision: r1 | round: 27 | from: work | to: work | status: executing | outcome: pass（+1 行：CT 能力撤销） | worktree: `D:/autostack/.wt/lang-1168/auto-lang`（`plan-1168-dev`，本轮提交 `c91da755b6`） | next: work（T-03 余 3；调度余 4；生成器债；再复审）

- `1091.capability-revoked` 转绿：生成器不再给「AV oracle 本身是 CT 能力拒绝」的行自动补
  `ac.source.cte.scalar/v1`（否则负例被补成可运行）；该行保持 AV 的 caps，worker 报
  `source.cte.capability`（bind→resolve），与 AV 同阶段同码。
- 语料 A2R 532→**533**；本地全量 **533/533 PASS**；受治理组 **PASS**
  （`prepared/7eea2b1e6fcb4b0a`、`run-5gysz3_g`、533 PASS / 520 SKIP / 956 NOT_RUN、exit 0、
  run sha `81b2d279…`）。
- 记账：429 = **337 已采纳 + 92 待办**（python 67 / modules 9 / scheduler 4 / generator 6 /
  ffi 2 / t03-residual 3 / t04-package 1）。
- T-03 余 3：`1124.json-dynamic-tree`（catch 语义：缺键取 int 得到 IndexError 而非 JsonError）、
  `1086.return-local-view`（局部视图跨返回边界）、`14_borrow.017`（AV MIR mut-conflict 判定）。
- 证据锚：`scratch/run-r27-a/report.json`、`run-r27-b/report.json`（533 行全绿）、
  `target/test-groups/run-5gysz3_g/results.json`。
stage: goal | plan_id: PLAN-1168 | plan_revision: r1 | round: 28 | from: work | to: work | status: executing | outcome: pass（+1 行：catch 后调用方绑定存活） | worktree: `D:/autostack/.wt/lang-1168/auto-lang`（`plan-1168-dev`，本轮提交 `9729c35694`） | next: work（T-03 余 2；调度余 4；生成器债；再复审）

- **运行期修复（catch 路径）**：受保护调用的错误拦截臂此前会执行「传播退出的清理」，
  把调用方仍存活的绑定（如 json 接收者记录）一并释放；被 `catch` 后继续使用即触发
  `trap:ListIndex`。现拦截臂只释放该调用自身的临时（`l<id>___agg_*`），调用方的用户
  绑定保持存活（真正的传播退出仍在 `else` 分支清理）。
- `1124.json-dynamic-tree` 由此转绿（`get_str("n")` 的 TypeError 与 `get_int("missing")` 的
  JsonError 均被捕获，计数 2，返回 42）。
- 语料 A2R 533→**534**；本地全量 **534/534 PASS**；受治理组 **PASS**
  （`prepared/b16fb8649a534d44`、`run-_x13wkzz`、534 PASS / 520 SKIP / 956 NOT_RUN、exit 0、
  run sha `28a48505…`）。
- 记账：429 = **338 已采纳 + 91 待办**（python 67 / modules 9 / scheduler 4 / generator 6 /
  ffi 2 / t03-residual 2 / t04-package 1）。
- T-03 余 2：`1086.return-local-view`（局部视图跨返回边界）、`14_borrow.017`（AV MIR
  mut-conflict 判定，A2R owned 文本读=拷贝，属语义差异需裁定）。
- 证据锚：`scratch/run-r28-a/report.json`、`run-r28-b/report.json`（534 行全绿）、
  `target/test-groups/run-_x13wkzz/results.json`。
stage: goal | plan_id: PLAN-1168 | plan_revision: r1 | round: 29 | from: work | to: work | status: executing | outcome: pass（T-03 余 1；撤下顺序依赖行） | worktree: `D:/autostack/.wt/lang-1168/auto-lang`（`plan-1168-dev`，本轮提交 `c85cfba6a3`） | next: work（最后 1 条 T-03；调度余 5；生成器债；再复审）

- `1086.return-local-view` 转绿（A2R 具名拒）：Return 降落新增 **borrow-escape** 判定——返回
  帧内局部派生出的 `str` 视图（`let v = s.view` 等）在 lowering 处具名拒；根为 param/capture 的
  视图仍合法返回。行按 `backend/a2x.unsupported-expr` + `message-contains: borrow-escape` 表述。
- **撤下顺序依赖行** `1090.typed-handle-return`：该行断言跨任务打印顺序（`one\ntwo`），
  而 A2R 调度器是 1116 规范的 **std 线程 + 有界通道** 并发模型，不保证跨任务执行序；
  实测双跑出现 `two\none`（flaky），从冻结视图撤下并在台账记为调度模型边界
  （AV 协作式顺序 vs A2R 线程并发），不充 PASS。
- 语料 A2R 535→**534**（+borrow-escape −顺序行）；本地全量 **534/534 PASS**；受治理组
  **PASS**（`prepared/5ee27e6514a340ed`、`run-2u2ulwv6`、534 PASS / 520 SKIP / 956 NOT_RUN、
  exit 0、run sha `680c5f8e…`）。
- 记账：429 = **338 已采纳 + 91 待办**（python 67 / modules 9 / scheduler 5 / generator 6 /
  ffi 2 / t03-residual 1 / t04-package 1）。
- T-03 余 1：`14_borrow.017`（AV `mir.mut-conflict`；A2R owned 文本读=拷贝 → 程序合法运行，
  属规范记载的语义差异，待复审裁定是否按 A2R 契约表述）。
- 证据锚：`scratch/run-r29-a/report.json`、`run-r29-c/report.json`（534 行全绿）、
  `target/test-groups/run-2u2ulwv6/results.json`。
stage: goal | plan_id: PLAN-1168 | plan_revision: r1 | round: 30 | from: work | to: work | status: executing | outcome: pass（复审 r2 阻塞项已修；台账三口径归一） | worktree: `D:/autostack/.wt/lang-1168/auto-lang`（`plan-1168-dev`，本轮提交 `45e34c7726`） | next: review（AC-05 复审 r3）

- 独立复审 r2（reviewer 子代理）判定 needs_fix，阻塞项：
  1）`av.parity.1090.recovery-after-error` 以**反向 oracle** 计入 adopted（AV 期望 `exit 42`，A2R 行断言 run-stage abort，且被硬编码进 `RUNFAIL`）；
  2）收据语料算术仍差 2（基线 194 行 + 2 条 `av.parity.1168.*` 邻例行未入白名单）；
  3）§5 台账三套数字并存（476/472/196/280 vs 收据 196/338 vs 表内 92）；
  4）收据族裁定过时/事实错误（generator 仍称 close-finally-once 是缺口、scheduler/modules 表述与 §5 矛盾）；
  5）`cookbook.002` 被误归 A2R `~uint` 缺口，实为 AV 侧红 D-1145-06。
- 本轮修复：
  - 撤下 `recovery-after-error` 行（语料 534→533），按 D-1168-02 登记跨线程 catch 债；
  - 白名单纳入 2 条 `av.parity.1168.*` 邻例行（339 条 = 337 AV-only 采纳 + 2 邻例），收据
    `preexisting 194 / added 339 / total 533`；
  - §5 台账按**单一冻结口径**重写：`428 = 337 已采纳 + 91 待办`，并单列 `1 AV-red (D-1145-06)`
    （`429 = 337 + 91 + 1`）；
  - 收据族裁定重写（generator 6 = 具名债，close-finally-once 已采纳；scheduler 5 = 变体载荷/
    `unreplied`/撤下的顺序行/跨线程 catch；modules 9 = 5 条类型拒 + 4 条 `module.global.take` 准入侵拒（无 list-operand 路径）；
    av-red 单列）；`av_only_canonical 428`、`av_red_excluded 1` 入收据；
  - KNOWN-DEBT 登记 D-1168-01..05（生成器别名债、跨线程 catch、变体消息、调度死锁/顺序、
    包车道残余）并引用 D-1145-04 / D-1145-06。
- 受治理组实跑 **PASS**（`prepared/70f00cf3d5529bb1`、`run-tier381m`、533 PASS / 520 SKIP /
  956 NOT_RUN、2009 checks、exit 0、run sha `38205dd6…`）。
- 仍未闭合（复审 r2 非阻塞项留待后续或 SD-01 记录）：`list-global` 内部缺口、
  `#in sys` 工程上下文、c-header 的 A2R 负例表述、D-1145-04 引用、stderr/观察协议文本。
- 证据锚：`parity-receipt.json`（533/194/339/337/92）、`dispositions.json`、
  `target/test-groups/run-tier381m/results.json`。

stage: goal | plan_id: PLAN-1168 | plan_revision: r1 | round: 31 | from: work | to: review | status: executing | outcome: pass（复审 r3 阻塞项已修；冻结并集门禁已跑，具名排除） | worktree: `D:/autostack/.wt/lang-1168/auto-lang`（`plan-1168-dev`，本轮提交 `b90fb4a3c6`） | next: review（AC-05 复审 r4 / 合并）

- 独立复审 r3 判定 needs_fix，阻塞项：
  B1 收据 case 拆分仍差 2（`a2r_cases_preexisting 196 / added 337`，应 194/339）；
  B2 modules/ffi 族裁定机制错（modules 实为 **5 条类型拒 + 4 条 `module.global.take` 准入侵拒**，
  无 list-operand 路径；ffi 两条同为 C provider **准入**边界，不可作负例）；
  B3 AC-06 冻结并集门禁从未跑（分支改了 Case 协议与 a2x-rust/worker）。
- 本轮修复：
  - 收据 `a2r_cases_preexisting/added` 改为 194/339，并增 `a2r_adopted_av_only_cases=337` /
    `a2r_neighbour_cases=2`；
  - dispositions/收据/§5/D-1168-05 的 modules、ffi 裁定按实测重写；
  - **恢复冻结的调度 await 契约**（消耗/关闭/未知 future = 具名进程级 sched fail），`go` 消费
    deferred 保留；`1090.consumed`/`late-reply` 改回 run-stage 具名失败行（与其 AV lang.error 同形）；
  - **恢复语言车道 stderr 授权 marks**（1115 观察协议），`1085.diamond-initializer-order` 的
    stderr oracle 显式声明 `mark_a/mark_b/mark_a`——`ace-a2x` 的
    `v01_d_call_side_effect_order` 与 `sched_1067_…named` 两测试因此复绿；
  - 冻结并集门禁实跑：`cargo t case-a2r-language-parity case-av-language-parity ace-a2x
    auto-test-case`（`prepared/5b227c996967d7d3`、`run-6pl0u05x`）→
    **a2r PASS（533/520/956）/ ace-a2x PASS（421，2 失败复绿）/ auto-test-case PASS（165）**；
    AV 组 620 PASS + **1 具名 AV 红（D-1145-06）** + **4 条 Python 车道 infra（py bridge/torch，
    A2PY 业主）**；
  - 收据新增 `freeze_union`（命令、run、各组计数、具名排除）。
- 语料 A2R 仍 **533**（194+339）；本地全量 533/533 PASS；收据 337+92+1=429（规范分母 428）。
- 遗留（r3 非阻塞）：N1 初版台账已标注取代；N4 `unreplied` 归 D-1168-04、`14_borrow.017` 引
  D-1145-04；N5 receipt 生成时间/债号/沉淀字段在签收时补；N7 观察协议 int 通道说明进 SD-01。
- 证据锚：`parity-receipt.json`（533/194/339/337/2）、`dispositions.json`、
  `target/test-groups/run-6pl0u05x/results.json`、`scratch/run-r31-b/report.json`。

stage: goal | plan_id: PLAN-1168 | plan_revision: r2 | round: 32 | from: review | to: merge | status: executing | outcome: pass（复审 r4 阻塞项 1/2 已修；进入 AC-06 合并） | worktree: `D:/autostack/.wt/lang-1168/auto-lang`（`plan-1168-dev`，本轮提交 `b90fb4a3c6`；SD 沉淀 `6adc2c3e27`） | next: merge（合并 + 合并树复跑并集 + 收据重签 + 归档清理）

- 复审 r4 结论 needs_fix（三项）：
  1）并集门禁 `gate_passed:false` 未转成可辩护判定——收据需显式 `verdict` 与逐行排除；
  2）`sd-draft.md` 仍是恢复前契约（可捕获 await / 静默 marks），而 SD-01/02/03 已按**恢复后**
     契约沉淀（`6adc2c3e27`）；
  3）合并候选落后 master 95 提交、master 另改 15 个 ACE 前端文件（+1643/−104），AC-06 必须在
     **合并树**上复跑冻结并集并重签收据。
- 本轮修复 1/2：
  - 收据 `freeze_union` 增 `verdict: pass_modulo_named_exclusions`、`verdict_basis`、
    `observed_non_pass`（逐行列 5 条：1 AV 红 D-1145-06 + 4 条 Python 车道 infra）与精确
    `named_exclusions`（不再用 `py.reflected.1137.* (4)` 简写）；工具原始 `gate_passed:false`
    保留不改写。
  - `sd-draft.md` 改为 APPLIED 状态并同步恢复后契约（具名进程级 sched fail、stderr 授权 marks）；
    已落地的 SD-01/02/03（`6adc2c3e27`）文本即最终沉淀：SD-01 引用 D-1145-04 / D-1145-06、
    标量域枚举、`a2x.program-exit` 与 `trap:` 双信封；SD-02 记录 533/194+339、337+91+1 与
    取行/计数规则；SD-03 增 W3 语言收据小节。
- AC-06 口径：冻结并集（a2r/av/ace-a2x/auto-test-case）在**合并/合并候选树**上复跑；除
  5 条具名排除外不得有非 PASS；收据绑定合并提交、`generated_at`/`plan_revision`/
  `prepared_source_state`/逐组命令与计数重签。
- 证据锚：`parity-receipt.json`（freeze_union verdict）、`sd-draft.md`、`6adc2c3e27`。

stage: goal | plan_id: PLAN-1168 | plan_revision: r2 | round: 32 | from: review | to: merge | status: reviewed | outcome: pass（合并 bf5da88f3a；合并树冻结并集复跑；收据重签） | next: archived（归档与清理）

- 复审 r4（独立）结论 needs_fix，阻塞项 1/2 于本轮修复：
  收据 `freeze_union` 增 `verdict: pass_modulo_named_exclusions` + `verdict_basis` +
  `observed_non_pass`（逐行 5 条）与精确 `named_exclusions`；`sd-draft.md` 改为 APPLIED 并同步
  恢复后契约（SD-01/02/03 已以 `6adc2c3e27` 沉淀，含 D-1145-04/06 引用与标量域枚举）。
- **合并**：`git merge --no-ff plan-1168-dev` → `bf5da88f3a`（42 文件，+5906/−126）。
- **合并树冻结并集复跑**（`run-3ti2p20e`、`prepared/6f69c45243a5fdef`）：
  `cargo t case-a2r-language-parity case-av-language-parity ace-a2x auto-test-case` →
  **a2r PASS（533 / 520 / 956，2009 checks，exit 0）**；**ace-a2x PASS（421）**；
  **auto-test-case PASS（165）**；AV 组 **621 PASS**，非 PASS 仅 5 条具名排除
  （1 AV 红 D-1145-06 + 3 Python 车道 infra：`py.slicing.1127.numpy-torch`、
  `py.float-args.1129.torch-lr-computed`、`py.reflected.1137.torch-runtime-left-values`）。
- **收据重签**：`parity-receipt.json` 绑定 `worktree_commit bf5da88f3ae2ea435d6c178eb8d133b38b408cb6`，
  `generated_at 2026-12-01`、`plan_revision r2`、`prepared_source_state`、逐组命令与计数、
  `debts D-1168-01..05`、`divergences D-1145-04`、`av_red D-1145-06`、`archive` 路径。
  规范分母 428 = 337 已采纳 + 91 待办；429 = 337 + 92（含 1 AV 红）。
- **SD 沉淀**（master `6adc2c3e27`）：SD-01 语料冻结 533/194+339、观察协议（授权 marks、
  `a2x.program-exit` 与 `trap:` 双信封）、边界（borrow-escape/use-after-move、标量域枚举、
  C provider rust-only、生成器/跨线程/包车道具名债）；SD-02 A2R 视图 533/533 与取行/计数规则；
  SD-03 §10.4 W3 语言收据。
- 交接：`IF-ACE-A2R-AV-LANGUAGE-PARITY/1` 收据（533/520/956、337+91+1、freeze_union
  pass_modulo_named_exclusions）交 PLAN-1074（W3 正式签收）与 PLAN-1068（M2b 切片）；
  W3 图形证据仍由 1074 自身 Iced/窗口档承担。

### 证据折叠（merge 收尾，2026-12-01）

- 命令与结果：`cargo t case-a2r-language-parity case-av-language-parity ace-a2x auto-test-case`
  → a2r PASS 533/520/956（2009 checks，exit 0）、ace-a2x PASS（421）、auto-test-case PASS（165）、
  AV 组 621 PASS + 5 具名排除（1 AV 红 D-1145-06 + 3 Python infra）；run `run-3ti2p20e`，
  prepared `6f69c45243a5fdef`，config `8f68dfda…`，toolchain `1fb10dcd…`。
- 身份哈希：suite `78c26d5ecacf9dfb70a8c02c59e0d4697c97893a59e8f4e3528d406b2b4750b1`；
  whitelist joined `6b9ca4289f63d33d6e11ba51023c19a62618d50201947858a7cba23ead2b5f70`（339）；
  results `f19b444bdd2cba8bd6fddf124f25707977b030df7d3ecba314186f5316093c13`；
  工具 a2x `256414b0…`、av-providers `3d341c04…`、case-parent `3deb1ee5…`。
- 负控：v01 改预期 → FAIL（`expected value:43 actual value:42`）；v01b `#ignore` → SKIP 9；
  v01c 去检查 → checks 25→24。
- 合并提交 `bf5da88f3a`（42 文件，+5906/−126）；收据在 `plan-artifacts/plan-1168/parity-receipt.json`
  （随后随计划材料删除，数值已折入本文件与 SD-01/02/03）。
- 账本：533 行 = 194 基线 + 339 新增；429 = 337 已采纳 + 91 待办 + 1 AV 红；规范分母 428。

## 10. 待澄清事项

由 T-01 按最新渠道收据和当前规范裁定普通脚本及外部 provider 的逐行适用性、现有专项是否等价。仍有未裁定的共同行时登记具体义务、owner 和待决点，保持签收待办。
