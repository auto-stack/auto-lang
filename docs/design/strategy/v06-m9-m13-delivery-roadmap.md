# v0.6 · M9～M13 研发与交付路线

2027-01-02 · 预研已复验 · M9 产品第一批七案（1533～1539）与最终批 [1569](../../reports/plan-1569.md) 已在 Spark Linux ARM64 全部合入归档（关闭 `D-1527-01`、`D-1528-01`、`D-1529-01`），推进 1570 线程转交冻结与 M9-W/M9-A 平台复验 · [版本总表](../../roadmap-v0.6.md#joint-m4-m13) · [Design 86](../86-v06-typed-instances-and-task-lifetimes.md) · [各期平台责任](v06-m4-m13-platforms.md#stage)

**[M8.5-E 已签收](../../plans/archive/1532-m85-final-closure-and-dual-track-signoff.md)，M9 首批四案在各自原分支完成[签收后复验](#post-e)和独立复审。** 保留 RACE 默认、RACE/AACE 双轨及五份手写语法源码。[M9 产品第一批](#m9-product)七案已获确认，按依赖实施。预研分支尚未合入，M9 正式产品能力尚未签收。[M9 收官五案](#m9-final)和 [M10 八案](#m10)的 r1 方案已获用户确认。M9 线程转交和 M10 首两案并行实施。M11～M13 维持路线规划。[AACE 优化](v06-ace-performance-roadmap.md#parallel)贯穿五期，单独排期。

<a id="order"></a>

[Spark 桌面试点接续](#spark-handoff) · [AutoUI 020–024 验收顺序](https://github.com/auto-stack/auto-ui/blob/master/docs/design/autoui/desktop-release-roadmap.md#spark-handoff)

## 1. 先交什么，什么可以并行

| 时段 | 由谁推进 | 可独立交付 | 下一步的条件 |
|---|---|---|---|
| C/D 复验期间（已完成） | Windows 与 OS 负责人 | 同版 Windows x64、VMware Aunix x64 的实测和修复 | [原五站条件](v06-m85-delivery-roadmap.md#station-e)不变；E 完成四站双轨联合签收（`v0.6-M8.5`）并保留 RACE 默认与双轨并行 |
| M9～M13 全程并行 | AACE 编译器优化 | 按[专项顺序](v06-ace-performance-roadmap.md#order)串行推进，按期接收真实样本，独立复审与合入 | 计量按各案冻结的独占或绑核模式执行，资源冲突时另约窗口。各期按候选实测正确性，不等待性能目标。专项不签发产品种子 |
| 预研首批（已复验） | Spark 语言仓 | 仅在独立分支研究约束、实例、借用和受检事实，交模型、同源语料、实测差距 | 三项基础研究可以并行。第四项取三案独立复审核定的结果，验证跨案组合 |
| E 签收之后 | 语言仓主办，各后端及宿主复验 | 在 M8.5-E 双轨签收基线上保持 **RACE/AACE 双轨并行**，同步推进 AACE 的库级能力、`AA2R` 转 Rust 对齐与真实应用（`auto-ui` 示例、`auto-os` 桌面、`auto-edit` 等）齐平，按 M9 → M10 → M11 → M12 → M13 交付 | 每期在正式候选上完成受影响的自举和真实消费者复验。平台交接依各期 Mx-W、Mx-A 办理；正式切默认与删 RACE 仅在齐平达标或 **v0.6 终局收官**时执行 |

可优先整理 M11 的取消顺序、M12 的队列样本和 M13 的消息字节样本。独立运行时原型另案确认。M11 的帧依赖 M9 的持有事实，M12 的调度依赖帧终态，M13 的请求生命周期依赖任务取消和类型化消息。准备工作无需先引入新语法，也不提前把后期依赖加入编译器。

<a id="isolation"></a>

## 2. 预研分支隔离与签收后复验规则

- 在 Spark 的 `master` 主检出取号和提交设计、路线及计划簿记。确认后从同一已核主线提交分出各案 `plan-<NNN>-dev`，在 `~/autostack/.wt/lang-<NNN>/auto-lang` 实施。若基线变化，先对源码、锁和语料做差异核对。按需在组内以 detached 方式固定只读依赖。各树无链接。
- 各案只写自己的预研子目录。不得写入 1526 或 1520 的树、配置、制备缓存、冻结包和收据，不修改 `aace-dev`、RACE 默认、五份手写源码、产品入口、生成器、SDK、CI 或全仓固定组。使用独立 `~/autostack/plan-artifacts/plan-<NNN>`，登记 owner、状态、用途。原始证据不进仓。
- 先在专树逐案提交和独立复审。E 前保持分支隔离，禁止将预研代码并入 `master` 或 C/D/E 候选。下游凭复审记录中的提交与文件摘要读取冻结输入，不能依赖其他方案的暂存目录、工作区或二进制。明确代码归属，保留未合入的专树和登记。
- Windows 验证期间 1526 优先。Windows 修复改变语义、装配或工具时，记录受影响的预研用例，验收后对正式基面复测。不能用旧版预研结果签发新版本。E 后在各案原树核对已验主线，保留双方提交与冲突决策。采用前重放原案、更新受影响结论并独立复审。只合经批准的成果，改变产品合同另立实施案。放弃的原型记录否决和反例，依仓规确认处置后清理。

<a id="first"></a>

## 3. 已有工作 · Spark Linux ARM64 预研四案

预研四案以相同源程序和可独立核验的预期比较当前 AAC 与研究模型。各案独占写入目录，不修改现有测试预期。实际命令、义务与待确认项在各自计划中维护。

| 计划与独占目录 | 前置与可复核结果 | 当前状态 |
|---|---|---|
| [1527 · 泛型约束](../../plans/1527-m9-spark-constraint-prototype.md) · `tests/m9/constraints/` | 1509、1510 已交。Auto 有限求解原型定位同源三次调用中仅第二次违反约束的原因，附原始七例 | reviewed · 5/6 · `3b8c7c3649` → 复审 `f184a29439` |
| [1528 · 实例和编辑](../../plans/1528-m9-spark-instance-edits.md) · `tests/m9/edits/` | 1509、1510 已交。只改体、签名、位置、撤销声明再恢复，分列工作表、实际运行和依赖失效模型 | reviewed · 5/6 · `ad2ea38388` → 复审 `2d58ec9aa8` |
| [1529 · 借用与移动](../../plans/1529-m9-spark-borrow-boundaries.md) · `tests/m9/borrows/` | 1510、1514 已交。移动与恢复、冲突借用、跨挂起和线程交接，区分准确拒绝、其他拒绝与模型假设 | reviewed · 5/6 · `c65faf209c` → 复审 `763ed5ec93` |
| [1530 · 事实交接](../../plans/1530-m9-spark-fact-handoff.md) · `tests/m9/facts/` | 接 1527、1528、1529 各自通过复审的提交。M10 只读查询原型核缺证、错版与失效，另用 AAV 实测权限及预算 | reviewed · 5/6 · `6db5486f87` → 复审 `caa1ebeacd` |

**已确认的顺序**　先并行 1527、1528、1529 的独立实现与定向验证。1530 在三案达到 `reviewed` 后取定版输入。各案都在 E 前停于独立复审，合入、归档与产品采用分开决定。1530 的整十批量回归在实际交付时核对，取号不会触发该批次。

### 2026-12-30 · 签收后重放结果和正式实施缺口

表中左侧提交是签收后各案的复验版本，右侧为独立复审文档。命令、实测、首败和反控见各案 §9。正式产品实现、公开查询接口与语言规范均未随预研交付。

| 顺序 | 可复用的验证材料 | 接管后仍需证明的行为 |
|---|---|---|
| 1 · 1527 | 名义约束与单继承正反例、混合调用和顺序互换 | 移除 Beta 的 First 时，模型只判第二处冲突。SDK 拒绝整体，位置为 `0..0`，仍需准确归属。嵌套样本仍有 SDK 与独立 1509 Gen1 的差异。 |
| 2 · 1528 | 两个实例、三处调用的工作表，编辑及撤销的七组对照 | 同一份 ABC，原生执行返回 42，AAV 第 19 步 `av.trap.unsupported`。最小反例中，泛型形参为 Record，具体形参为 RecordView。先查只读参数在实例展开时为何转换为移动。重开与干净运行一致，实际缓存命中仍缺观测。 |
| 3 · 1529 | 22 组资源流及 9 项反控，包含调用被拒绝时状态不变 | 1338 的四项合同已复现。保留 1086 检查和运行差异、1370 解码和捕获拒绝缺口。需要真实借用、跨挂起与按资源释放的事实。 |
| 4 · 1530 | 按审定 Git 输入重建关联，验证签名与求值读集、权限撤销、冷暖拒绝及恢复 | 模型可给出 42、43、42。当前 AAC 缺少逐调用的纯度和借用证明，不能授权求值。M10 接入真实接口后，再对照 AAV 的 42、禁止外调、耗尽指令预算三条实测。 |

**共同对照**　取[1364 交替实例](../../../crates/auto-lang/test/cases/language/15_generics/record-templates.case.ad#L1043)的 `main.at` 原文，保留末尾 LF。三个调用按 UTF-8 半开区间 `453..465`、`478..490`、`503..515` 对齐。预期 42、43、42，首尾同实例。只去掉 Beta 对 First 的名义声明，保留方法，观察第二次拒绝和恢复。记录源码字节、声明及实参、诊断原文、模型预期和实际观测来源。没有真实事实时不能推断“安全”或“纯”。

**共同制备**　按 [1510 指南](../../guides/m8-aace-cli-and-sdk.md)在各自 P 准备已核工具。旧示例中的路径必须替换，打包时向 [SDK 制备器](../../../scripts/m8_sdk_package.py) 显式传 `--aac --bridge --aav --aa2r --auto-parser-auto --runtime-dir` 的本案绝对路径，执行 `--validate-sdk "$SDK"`，记录工具、前端、目标、依赖锁与来源。缺件回到制备，测试不隐式构建。按案运行新增脚本及真实消费者验证。若触及产品语义、降层或 SDK，另案核定完整固定组和下游复验。

<a id="post-e"></a>

### 2026-12-30 · M8.5-E 签收后的 Spark 复验输入

[1532 的 E 签收](../../plans/archive/1532-m85-final-closure-and-dual-track-signoff.md#9-复审记录)对应 `v0.6-M8.5`（`8fa5460e5fce13b05847b12bfd50068696ef8251`）。与首批旧基面 `0bdc9c67ec` 相比，三份同源语料未变，AAC 六份源、前端、标准库、CLI、制备器及 Cargo.lock 有变化。各原分支仅向内同步标签，分别固定组内 Parser `ec94e23571`、Down `ec81459e1b`，在自己的专树和材料目录制备。旧锁与首轮复审按原 Git 提交保留。

- 每案以 `P="$HOME/autostack/plan-artifacts/plan-<编号>"`、`D="$P/post-e"`、`CARGO_TARGET_DIR="$PWD/target"` 独立重建。命令 `CARGO_PROFILE_DEV_DEBUG=0 CARGO_BUILD_JOBS=4 RUSTC_WRAPPER= cargo --config 'profile.dev.package.sha2.opt-level=2' build --offline --locked -p auto-lang-ace-host --example m8-aace-cli`。CLI SHA-256 `ac0f92542638a0face75adf7f70e10b5b372263a619674fbf9180e043160e83a`，Cargo.lock SHA-256 `4b2c13cc23f5244fa4b8c0a67fb325b1fead0e404c27512b9e91932f10a3bdb9`。
- 1532 交接清单的 `plan_1510_offline_sdk` 是 A 站签收原包，SDK 摘要 `2d33ca91844c6757880b4a3da26598b2d65101c4aa275ea4fafca555bf127bf7`，清单 SHA-256 `ed24607fd9ba26e3808c8b1ee4abce67ee95211d36bc42c20461fe10d15ce447`。各案先执行 `python3 -B scripts/m8_sdk_package.py --validate-sdk "$S"`，其中 `S="$HOME/autostack/plan-artifacts/plan-1510/sdk-v1"`。
- **本次复验包**使用 E 版前端和标准库。逐件复制并比对原包的 AAC、Bridge、AAV、AA2R、Auto Parser 和两份运行库至 `$D/inputs`。用同一脚本 `--build-sdk --target aarch64-unknown-linux-gnu --out "$D/sdk"`，显式传入 `--aac --bridge --aav --aa2r --auto-parser-auto --runtime-dir`，再校验输出。SDK 摘要 `722b21445bf03d18db59adeeb19839e192f8f4faa0b0ba1f6f86627d55f42130`，清单 SHA-256 `4b2e761bd835379fe30bb793f99b76a3dfddb50674ef83a8f956c2850b7c2c52`。此次复验没有从 E 源自举这七件，也未替换任何签收包。

<a id="m9-product"></a>

## M9 产品第一批 · 七案实施与测试准备

用户已同意启动泛型参数所有权、约束诊断、借用与挂起、向 M10 交接四项工作。2026-12-30 用户确认七案 r1（`54d07862eb`）。先按[既有能力表](../86-v06-typed-instances-and-task-lifetimes.md#m9-product)接续产品实现。下表的每项代表一个计划，一案一个独立分支。首波 1533、1535、1537 已从同一基线并行启动，其余四案的集成等待各自前置独立复审和合入。

**2026-12-31 · 测试准备并行。** 用户确认 1534、1536 r2 可先从已提交主线分专树，独立准备约束定位、挂起借用用例和验证工具（T-00）。[1534](../../plans/1534-m9-bound-callsite-diagnostics.md#9-复审记录) 与 [1536](../../plans/1536-m9-suspension-borrow-checks.md#9-复审记录) 已完成 T-00，测试提交仅在专树。1538、1539 已整理[六版源码与预期](../../plans/1538-m9-checked-instance-facts.md#edit-inputs)及读写、撤权反例，未启动产品实施。下图与下文的前置指产品集成、验收与合入。1534、1536 保留各自原树，待前置合入后同步，核对输入、重放准备项，再从 T-01 开始核验真实候选。

**2026-12-31 · 独立功能先行（r3）。** 两案已按用户确认在原树完成 T-08。1534 `3e1bcaefa2` 逐处保留实参来源及约束依据，定向验证 41/41。1536 `05b9f4a041` 在原始 AST 识别同步闭包调用、捕获和挂起点，定向验证 30/30。提交仅在各自分支，未改共享资源模块、语义驱动或 CLI。前置合入后接 T-01 核基面变化，再完成依赖上游的接入及联验。1538、1539 的依赖不变。

| 计划 | 直接前置 | 本案交付及独占修改范围 | 可判定的出口 |
|---|---|---|---|
| [1533 · 泛型参数所有权，已合入 4a92bb82f2](../../plans/archive/1533-m9-generic-parameter-ownership.md)（[报告](../../reports/plan-1533.md)） | 1532 已归档 | 模板形参展开，保留借用、移动及转移语义 | 同一记录两次只读正常，1364 逐调用 42/43/42，原生和 AAV 原例均得 42。返回与移入字段仍正确，按原所有权合同，非法复用不能进入执行。 |
| [1535 · 同步借用与移动，已合入 4a92bb82f2](../../plans/archive/1535-m9-borrow-move-consistency.md)（[报告](../../reports/plan-1535.md)） | 1532 已归档 | 同步绑定、HIR/MIR 检查及检查与运行共用的驱动路径 | 1086 合法检查通过、运行 42，第二次独占指向冲突实参。1338 返回 12/20，移动后再读与不可变写入在检查时已拒绝。 |
| [1537 · AAV 合法等待，已合入 28cc4acaee](../../plans/archive/1537-m9-aav-borrowed-task-execution.md) | 1532 已归档 | AAV 闭包族解码、执行、资源清理及差分 | 1370 的 460 同一 ABC 得 42，有真实等待、唤醒、清理见证。变异 ABC 执行前拒绝。 |
| [1534 · 约束定位，已合入 8265cfb869](../../plans/archive/1534-m9-bound-callsite-diagnostics.md)（[报告](../../reports/plan-1534.md)） | 1533、1535 已归档 | 接管实例需求与共用驱动的诊断接线，保留原文位置 | 混合例只指向第二次调用及有错实参。交换顺序、跨模块和 UTF-8 位移仍准确，拒绝无产物，恢复无旧错。 |
| [1536 · 跨挂起借用，已合入 2a795be2d5](../../plans/archive/1536-m9-suspension-borrow-checks.md)（[报告](../../reports/plan-1536.md)） | 1535 已归档 | 异步降糖、闭包捕获和挂起时的活值检查 | 460 检查通过并产出受检 ABC，470 准确拒绝 `verify.closure-borrow-escape`，无输出、无执行。 |
| [1538 · 受检实例事实，已合入 3409573af8](../../plans/archive/1538-m9-checked-instance-facts.md)（[报告](../../reports/plan-1538.md)） | 1534、1536 已归档 | 在 Auto 实例与受检语义汇合处发布可验证的签名、约束、借用、效果及实际依赖 | 3 处调用对应 2 个实例，缺证、冲突、错版和耗尽不能发布可求值结果。 |
| [1539 · M10 内部消费与联合复验，已合入 e7dfabd691](../../plans/archive/1539-m9-query-and-cte-handoff.md)（[报告](../../reports/plan-1539.md)） | 1538、1537 已归档 | 只读签名、求值准入、撤权、缓存和真实消费者。冻结同一候选 | 重放编辑和恢复、实证权限与预算拒绝，复验 460/470 端到端、三代自举和受影响恢复路径。交付本批结果及 M9-W/A 验证输入。 |

```mermaid
flowchart LR
    A["1533 参数所有权"] --> D["1534 约束定位"]
    B["1535 同步借用"] --> D
    B --> E["1536 挂起检查"]
    D --> F["1538 受检事实"]
    E --> F
    F --> G["1539 M10 交接"]
    C["1537 AAV 执行"] --> G
```

**并行与合入顺序。** 1533、1535、1537 从同一已验主线分树。1535 通过后，1536 可先行。1533 和 1535 都通过后，1534 启动，与 1536 并行。1538 汇合 1534 和 1536，独立于 1537。到 1539 才需要 AAV 与语义两线全部就绪。1537 先按既有 MIR 产物和同版独立有效样本定位，最终必须接收真实 460。若生产端也有缺陷，合法原例的复验等 1536 交件，静态检查不反向等待 AAV。

**前置的含义。** 实施依赖要求上游独立复审通过、已合入并在候选上可核实；并行案各自通过后逐个合入，后合者同步最新主线，复验交叉路径。1533 负责实例展开与本案测试，对 HIR/MIR 的共同需求交 1535。V-03/04 原生复验另需修正现有 CLI 漏传 ABC 记录能力和漏链文本库的问题，由 1533 单独提交并核原桥接与宿主边界，保持 SDK 合同与默认路径。1535 先为检查/运行对齐提供共用路径和异步检查接入点。若 1533 在共用路径发现必修项，先让 1535 交付对应修复，1533 同步后再签收，1535 不等待 1533。第二波 `semantic_driver.at` 由 1534 写，1536 只经该接入点处理异步路径。需要同改文件时由先行案落地接口，后案同步再接入。共享清单、依赖登记与规范按同一顺序串行整合，不在公共检出写实现。

**执行核对（2027-01-01）。** M9 第一批 **7/7 全部独立复审通过、合入主线并归档**：首波 [1537](../../reports/plan-1537.md)（`28cc4acaee`）、[1533](../../reports/plan-1533.md) 与 [1535](../../reports/plan-1535.md)（`4a92bb82f2`，关闭 `D-1528-01`）；第二波 [1534](../../reports/plan-1534.md)（`8265cfb869`，关闭 `D-1527-01`）、[1536](../../reports/plan-1536.md)（`2a795be2d5`，470 毕业推进三代 CL 至 647 PASS）；第三波 [1538](../../reports/plan-1538.md)（`3409573af8`，48/48 `.facts` 双 SDK 零差）；以及终章 [1539](../../reports/plan-1539.md)（`e7dfabd691`，第二轮独审 `pass` 92/92 对抗探针全绿，同候选 1536→1537 真实 460/470 联验关闭 `D-1529-01`，三代固定点与完整三路恢复零字节收敛，交 M10 契约与 M9-W Windows x64 / M9-A Aunix AMD64 复验清单；整期 M9 签收仍待 M9 最终批与两平台实跑）。

**已有预研如何取用。** 保留 [§3](#first) 四个原树及其审定版本。1528 的最小例及编辑对照交 1533/1538，1527 的名义约束和位置对照交 1534，1529 的同步与跨挂起样本交 1535～1537，1530 的关联、拒绝和恢复对照交 1538/1539。只从 Git 审定提交读取已核文件，例如 `git show 6db5486f87:tests/m9/facts/sources.json` 可核上游 4+4+3 项。产品用例从主线原文重建，确需采纳的最小反例在本案单独审查。旧锁、旧错误和模型保留作对照。不会整支合入、覆盖原期望，或让产品依赖研究目录。四案 T-06 的采用与处置继续单列。

**范围。** 1539 只交 M9 第一批。通用跨线程所有权、更多类型组合、库与真实应用齐平、完整 M10 反射生成、M11 帧与 M12 调度仍按各期路线交付。按[平台分工](v06-m4-m13-platforms.md#m9)，Windows 服务/FFI 负责人接 M9-W，Aunix OS/ABI 负责人接 M9-A，冻结点为 1539 同候选及后续 M9 增量。两站须另验目标行为，首批 Spark 通过不等于整期签收。

<a id="m9-gates"></a>

### 共用制备与验收约定

1. **取件。** 用户确认的 r1 文本和提交是计划依据。T-01 记录专树、父提交、工具链、编译器种子、Parser、Down、锁文件、语料与目标身份。版本参照为 `v0.6-M8.5`，此前预研核对的组内依赖是 `auto-parser@ec94e23571`、`auto-down@ec81459e1b`。变动先按影响补验。以 Spark 主检出已提交的 `master` 建每案 `~/autostack/.wt/lang-<编号>/auto-lang` 与 `plan-<编号>-dev`，组内只读依赖用 detached 同级检出，禁止链接。主检出只做计划和文档簿记，不携入未提交修改。
2. **隔离。** 开工即登记本案 `P="$HOME/autostack/plan-artifacts/plan-<编号>"` 的 owner、用途、状态与缓存。导出 `AUTO_PLAN_ARTIFACTS="$P"`、`TMPDIR="$P/tmp"`、`CARGO_TARGET_DIR="$PWD/target"`、`AUTO_PARSER_DIR` 的组内绝对路径，准备临时目录。制备、拒绝、恢复各用新输出根。禁止改签收件、共享缓存或读其他案的在途产物。专项计量不作为种子、性能门或依赖。按案核独占或绑核条件，资源不足另排计量。
3. **用改过的源码制备。** 参照 [1508 §6](../../plans/archive/1508-m8-a2-gen1-generated-frontend-and-autoparser-self-compile.md) 与 [SDK 指南 §3](../../guides/m8-aace-cli-and-sdk.md)，按案将所有输入、目标、缓存、链接器及输出改为本树/本案绝对路径。先用已验种子构建可用过渡代，再让新编译器源码使用新增能力。显式构建运行库，指定 `ACE_AAC_COLLECTIONS_LIB`、`ACE_AAC_TEXT_LIB` 和 `ACE_LINUX_ELF_LINKER`。触及 AAC 时按适用路径选择下列显式入口。先创建父目录，制备输出使用未用过的绝对路径。

```bash
cargo build --offline --locked --release -p ace-aac-gen1-conformance --bin prepare-gen1 --bin gen-next
./target/release/prepare-gen1 --mode debug --cold "$P/gen1/debug"
./target/release/prepare-gen1 --mode release --cold "$P/gen1/release"
export AAC1053_GEN1_DIR="$P/gen1/release"
cargo test --offline --locked -p ace-aac-gen1-conformance --features spark-integration --test spark_gen1 --test spec_param_hir -- --test-threads=1
./target/release/gen-next --target linux-arm64 --no-cache "$P/gen1/release" "$P/three-gen/gen2/compile" 1800 --compiler-entry
```

   **固定组前置。** 选择 `ace-aac-gen1` 时，[三代认证测试](../../../tests/aac-gen1/tests/m7_c1_three_gen_certification.rs)还需要本案与当前源码、锁、语法和生成器一致的 `m7-c1-receipt.json`。核定 `M7_C1_DIR`，缺失或失效时在本案新目录显式执行 `cargo run --offline --locked -p ace-aac-gen1-conformance --example prepare_m7_c1_three_gen -- --out "$P/m7-c1"`，并导出对应路径。仅准备 Gen1 不足以通过。制备前检查 Spark 占用，同一输入可复用已核的本案制备，耗时和正式计量分开。不得为减少制备而跳过必测项。

4. **真实入口。** 新 CLI 用 `cargo build --offline --locked -p auto-lang-ace-host --example m8-aace-cli`。指定 `CLI="$PWD/target/debug/examples/m8-aace-cli"`。每案显式重建受影响的静态工具，未变依赖逐件核来源。用 `scripts/m8_sdk_package.py --build-sdk --target aarch64-unknown-linux-gnu` 显式传 `--aac --bridge --aav --aa2r --auto-parser-auto --runtime-dir --out` 各自路径，`SDK` 指向独立新包，执行 `python3 -B scripts/m8_sdk_package.py --validate-sdk "$SDK"`。核工具摘要对应本次编译、生成式前端五模块，盘上手写源码不动。旧 1510 七件重包仅作差分。用 `"$CLI" --ace-impl=auto --sdk-root "$SDK" --cache-dir "$CACHE"` 加各案 check/run/build/emit-rust 参数，核 AACE 实调次数、RACE 和 project.rs 零回落、错误阶段、原文位置、ABC、实际消费者退出与新产物。默认 RACE 单独核。显式 AACE 不准由其他后端代跑。
5. **分层验证。** work 与独立 review 跑各案的定向用例、负控、受影响完整组与实际集成，登记首败、修复、重放、列出/执行/跳过数量及原因。新增自动用例及包装含子进程、清理分别 ≤10 秒，冷制备与显式集成单列。核 `python3 -B scripts/aace-module-dependencies.py --check --check-m8-isolation` 和改动范围的格式与告警。Windows 专属或 ignored 项不得计入 Spark 通过数。merge 在冻结候选上按实际触面执行 `cargo t <组名…>` 并集和必需消费者，输入未变的证据按身份复用。整十或里程碑批量另核收据，不因立项、分支复验或 1530 未交付触发。合入后依仓规沉淀、归档，核对外部输出、登记与守卫清理。
6. **同版交接。** 1539 在同一冻结提交重建所需工具，核上一代 → 过渡代 → 当前代、Boot 与 compiler 的 Gen2/Gen3 固定点，按[三路恢复](../../guides/m8-three-path-recovery.md)核受影响的种子、隔离与恢复结果。使用当前候选输入，不能把历史摘要当作新候选通过值。按每个原样本的适用面实跑 AAV、原生、AA2R 及生成 Rust 的编译执行，区分程序值、进程退出和标准输出。正式排除/后端拒绝逐项列出，新增差异须归因并处理。交接包括版本、命令、同源输入、预期、实测和未覆盖项。不能把单次脚本返回 0、静态模型或模拟命中记作产品成功。

<a id="m9-final"></a>

## M9 最终收官批次 · 五案

[Design 86 §2.2](../86-v06-typed-instances-and-task-lifetimes.md#m9-final) 定义边界。[1539](../../reports/plan-1539.md) 已完成首批七案的内部消费与联合复验。2027-01-02 用户确认本批 r1。1569 已交付（报告提交 `adb09a1704` 与当前主线 `9c466fd572` 的八项补丁逐项等价），1570 执行中，1571～1573 按下表等待上游合入。沿用[共用制备](#m9-gates)和[分站交接](#platforms)。

| 计划 | 接收 | 独立交付与判据 |
|---|---|---|
| [1569 · 类型组合，已合入 9c466fd572](../../plans/archive/1569-m9-type-combinations.md)（[报告](../../reports/plan-1569.md)） | 1539 已归档 | 交叉约束、含所有权字段的实例和方法分派。只变选中方法的效果，核调用位置、读集和执行资格（4 轮独审 pass、双 SDK 0 差、75/75 探针通过；1370 `440` AAV 实跑 `42`，Native `D-1144-01` 与 AA2R 记录型边界如实分列） |
| [1570](../../plans/1570-m9-thread-transfer.md) 线程转交（执行中） | 1569 已归档 | 对照真实交接、拒绝后原主仍可用、接收后只释放一次。复验首批与组合，冻结 Spark 候选 |
| [1571](../../plans/1571-m9-windows-validation.md) M9-W | 1570 | Windows x64 实跑同源输入，核 Win64、服务、FFI、诊断和恢复 |
| [1572](../../plans/1572-m9-aunix-validation.md) M9-A | 1570 | Aunix AMD64 来宾实跑 ELF，核 SysV、平台选择、值和拒绝位置 |
| [1573](../../plans/1573-m9-joint-signoff.md) 联合签收 | 1570、1571、1572 | 对账三站及逐代恢复，逐项处置差异。交 M10 已决事实、M11/M12 持有与释放边界，更新 M9 结论 |

<a id="m10"></a>

## M10 架构与分案 · 六项交付、八案

以 [Design 88](../88-v06-amp-comptime-and-generation.md#m10) 为设计基线。前五项在 Spark 实施，第六项拆为两站独立验收及联合签收。2027-01-02 用户确认八案 r1（`9fcbd43757`）。1574、1575 已从同一主线 `568d0bf1e2` 分树开工，1576～1581 已确认，前置未齐，保持 `drafting`。表内判据按实测签收。

| 计划 | 接收 | 独立交付与判据 |
|---|---|---|
| [1574](../../plans/1574-m10-frozen-values.md) 复合值冻结（执行中） | 1539 已归档 | AAV 受限执行，嵌套记录可重开消费。非法句柄、错误类型与超限不发布 |
| [1575](../../plans/1575-m10-instance-reflection.md) 实例反射（执行中） | 1539 已归档 | 只读当前可见字段及方法签名，区分空集合、缺项与无权。缺项后来出现须失效 |
| [1576](../../plans/1576-m10-controlled-generation.md) 受控生成 | 1574、1575 | 生成带来源的私有函数，限定引用和作用域。缺映射、重名和越界拒绝 |
| [1577](../../plans/1577-m10-generated-recheck.md) 普通回检 | 1576、1570 | 生成与手写走相同检查。合法执行、非法借用拒绝、定位到当前原文 |
| [1578](../../plans/1578-m10-target-cache.md) 跨目标缓存 | 1577 | 在 Spark 对比冷建、命中、编辑、重开和失败恢复。轮换三种 ABI，重建 1574～1577 联合候选 |
| [1579](../../plans/1579-m10-windows-validation.md) M10-W | 1578 | Windows x64 验路径、撤权、Win64 库、PE 及逐代重建 |
| [1580](../../plans/1580-m10-aunix-validation.md) M10-A | 1578 | Aunix AMD64 验目标布局、库选择、真实 ELF 执行及拒绝恢复 |
| [1581](../../plans/1581-m10-joint-signoff.md) 联合签收 | 1573、1578、1579、1580 | 合同、三站与三代同版，核对受影响的恢复路径。交 M11 普通受检生成项、来源、活值与清理事实 |

**并行与写入顺序。** 1539 与 1569 已合入。1574 先做 AAV 冻结与释放，1575 先做实例只读投影及读集，各自维护测试。M9 优先写入共享语义与驱动，1570 先冻结 M9。1574、1575 的独立部分可提前实施，合入顺序为 1570 → 1574 → 1575，逐案吸收最新主线并重验。1571 与 1572 可并行，不占用 M10 的独立实现窗口。1579 与 1580 同理。1573 约束 M10 最终签收。若 M9 修复改变基础事实，沿影响链重制、重验，不能沿用旧通过记录。

**同版的含义。** 各站从交接的已提交源码、锁、语法、工具版本和同源样本复建，记各目标实际工具、SDK、库与产物摘要。站点脚本单列其版本，禁止把较新主线产品静默带入旧候选。上一案归档后不依赖其暂存件。平台缺测、目标错配、错误产物发布或必要消费者回退须先闭合。两期均不改变默认实现，不授权打标、发布或删除 RACE。真实应用齐平与[编译器专项](v06-ace-performance-roadmap.md#parallel)分别记账。

<a id="delivery"></a>

## 4. M8.5-E 后的双轨正式研发与 AACE 齐平批次

各期在 **RACE/AACE 双轨并行** 下先在 Spark 固定输入、适用后端和独立预期，同步推进 AACE 的库级能力、`AA2R` 转 Rust 产物对齐与真实应用（`auto-ui` 示例、`auto-os` 桌面、`auto-edit`、首发应用全量源码）验证；正式默认切换与 RACE 物理退役待齐平达标或于 **v0.6 最终收官阶段里程碑**执行。沿用 [Design 86 的贯穿样本](../86-v06-typed-instances-and-task-lifetimes.md)，每期另有能区分正确与错误实现的独立用例。

| 里程碑 | 分批实施与真实消费者 | 退出判据和下游交件 |
|---|---|---|
| [M9 高级类型](v06-m4-m13-platforms.md#m9) | 在接管基线重放首批 → Auto 求解器与实例身份 → 移动、借用、效果和线程条件 → 共享检查、诊断、增量及三个后端 | 同一泛型一处冲突时只定位对应实参和调用，合法组合有正确运行值，错误无产物。用跨挂起和线程转交正反例核边界。交 M10 可读事实与依赖，交 M11/M12 持有约束 |
| [M10 编译期与元编程](v06-m4-m13-platforms.md#m10) | 复核 [1514](../../reports/plan-1514.md) 的 AAV、持久化与恢复 → 可冻结复合值、预算和权限 → 只读反射、生成、回到普通检查 → 缓存与逐代重建 | 新增字段与只移调用位置分别判定。ARM64 → Linux AMD64 → ARM64 各次与干净结果比较，读取目标布局和纯函数分列。拒绝非法生成、依赖环、错权限和超预算。交可追溯的生成项与确定性重放 |
| [M11 无栈协程](v06-m4-m13-platforms.md#m11) | 盘点既有协作调度 → 受检状态机、帧保活与清理 → 单线程执行器和可控唤醒 → Linux 真实 I/O、宿主关窗 | 完成先到、取消先到、重复唤醒、异常退出及旧代回调均只有一个终态，帧只释放一次。交 M12 可复用的挂起、取消和清理契约 |
| [M12 结构化任务](v06-m4-m13-platforms.md#m12) | 任务树与 Actor → 有界 Channel、背压和关闭 → M:N 调度、阻塞隔离、UI 主线程派发 | 控制队列满、关停、取消和接收顺序，核每个值的交付或释放、任务树退出及界面响应。交 M13 请求归属和失联清理约定 |
| [M13 类型化 IPC](v06-m4-m13-platforms.md#m13) | 字节服务上定义版本与拒绝 → 双进程请求应答、Topic、Action → 断连、重试、共享区 → 真实产品及 ROS2 SDK 联调 | 新旧端互读，截断和错版拒绝。对进程异常退出、重连、重复请求与最后持有者退出核业务结果和释放。按实际跨机支持面补双向实跑，再交[最终联合验收](../../roadmap-v0.6.md#v06-joint-acceptance) |

<a id="desktop-parity"></a>

### 4.1 桌面 AC 与 A2R 的双轨交接和后续优化

2026-12-30 · **候选，尚未立项**。本表负责语言仓与跨仓验收顺序，依据 [Design 78 §5.1](../78-v06-aace-and-product-architecture.md#desktop-parity)。[AutoUI 路线](https://github.com/auto-stack/auto-ui/blob/master/docs/design/autoui/desktop-release-roadmap.md)单独跟踪界面、宿主和应用场景。沿用 §1 和 §5 的分站安排。开始时先保存现有材料，正式实施随 M8.5-E 后的真实应用齐平批次推进。下列步骤没有占用计划编号，也不改变 M8.5 的前置或签收状态。

| 优先顺序与依赖 | 工作和责任方 | 完成时应能回答的问题 |
|---|---|---|
| 先保留样本，双仓共同维护 | 从本地两仓快照和原应用提取最小源码、独立预期和失败反例。固定工具、输入清单、资源与离线构建命令。复用 [AA2R 差分](../../../crates/a2x-rust/tests/m7_aa2r_full_diff.rs)与 [M8 驱动](../../../scripts/m8_b2_apps_host_verify.py)的隔离方法，补全应用入口 | 在缺少原工作树和缓存时能否重放。每个样本均列 RACE × AC、RACE × A2R、AACE × AC、AACE × A2R 的状态、首败及接手层。先收录红例，避免旧链继续变化后无从追查 |
| Hello 与 Counter 的共享前端 | [语言侧](../../plans/local-aace-hello.md) 与 [AutoUI](https://github.com/auto-stack/auto-ui/blob/master/docs/plans/local-aace-hello.md) 从同一源文件生成共享 AGE 树及桌面组件表示，先在 AAV 验证 | 通过受限静态视图子集。两份样本各自的三路 AST、字段、文本、处理器、绑定和设计一致 |
| Hello 和 Counter 的 AAC、AA2R | 以相同的模型与事件计算单元生成 COFF 或 Rust，与生成的原生窗口代码一起链接 | 两路均通过 Windows 单文件隔离验证。13 帧状态与像素逐帧一致。按钮经渲染节点触发。普通 SDK 的工程入口及全量组件降低待接入 |
| Calc 2.1.1 Windows x64 原文试点 | [七模块桌面驱动](../../plans/local-aace-hello.md) 已接入同级模块、样式、带参消息和条件视图。AAV 执行 ABC，AAC 与 AA2R 生成单文件原生程序 | 各 10 个真窗场景，74 条事件、12 张截图和独立存储一致。后续将应用级入口并入普通 CLI，完善跨模块 ABI 与资源诊断，另测跨平台与长会话 |
| Calc r5 三路成本 | [Windows r5 记录](../../plans/local-aace-hello.md#windows-r5)以同一份源码做 9 次构建、18 个真窗和 4,257 个主计时样本。六项连续计算中 AAV 的单次中位耗时为原生的 135–183 倍。AAC 与 AA2R 的 EXE 相差 136.5 KiB | 先验证常量和切片复用、跨单元有类型调用和 AAV 调用帧复用。再核受检整数与状态传播，保留错误和预算反例。独立复测温热宿主复用、冷构建与空壳尺寸。共享桌面的首帧无法单独给后端排名 |
| Calc r6 实测 | [Windows r6 记录](../../plans/local-aace-hello.md#windows-r6)完成字符串复用、受检整数、8 个单元的跨模块调度与 AAV 帧复用。三路 391 个应用入口和 2,535 项算术边界已核对 | 下一步按热点分组，降低 VM 跨单元开销，核对部分视图回退、代码尺寸、冷构建和其他应用。仅本机 Windows 试点，未改 Cranelift |
| 原始示例 r7 | [Windows r7 记录](../../plans/local-aace-hello.md#windows-r7)以 001–010 扩展共享标量事件，验证无消息初始化、内联输入、类型推断、取整与只读记录。与 Calc 共用 SDK 和桌面入口 | r7 预检时另 25 个目录有阻断。011–019 已在 r8、r9 按窗口场景复验，其余目录仍需逐项验证 |
| 原始示例 r8 | [Windows r8 记录](../../plans/local-aace-hello.md#windows-r8)扩展到 011–015，三路原始输入、可变集合、双参数、Store 服务调用和保存恢复均有窗口证据。单列示例计算与城市数据错误 | 把兼容语法归入 AGE，统一 Store 与一般组件的类型表示，逐步消除跨事件 JSON 转换。016 见 r9，继续验证时间范围、状态隔离、并发请求和超时 |
| 原始示例 r9 | [Windows r9 记录](../../plans/local-aace-hello.md#windows-r9)覆盖 016–019。AAV、AAC、AA2R 在同一包内解析类型化服务和路由。独立查询帧和页面重定向支持错误回滚 | 从 020 验证媒体事件与资源回收。继续完善流式订阅、取消、异步错误与并发状态隔离，向 AGE 迁移兼容处理。仅验证 Windows 试点 |
| AC 扩面，依赖受检事实 | AAC 与运行库对接多根静态装配、Store、生命周期、列表所有权、嵌套记录、可达服务及失败回滚。先验清单兼容性，分开测检查、MIR、ABC、对象、归档及链接成本 | 三应用的服务、存储、根和视图可联动，误裁回调、跨根写入、错版布局均可检出。对照触达单元数、生成字节、峰值和重编范围，只有真实命中的重复工作才做缓存或裁剪 |
| A2R 扩面，可与 AC 分开验证 | AA2R 从受检 HIR 补齐表达式、闭包、容器与服务绑定，复核 [AGE 多实例输出](../../../aa2r/core/ffi_age_emit.at)、标准库兼容导出和 UI 边界。分开测 HIR 转换、Rust 生成、依赖编译、rustc 和链接 | 相同业务数据有相同结果与副作用，离线工程可重建。按生成行数、重复辅助函数、泛型实例、字符串及 JSON 拷贝次数排序。先验证共用辅助函数、按需依赖和稳定模块边界能否减少重编，再决定保留 |
| 两路会合后做性能取舍 | 接 AutoUI 的三应用实窗和持久化验证。先固定宿主、分配器与后端，对相同实现做单项开关和组合回退，再对比同一路径跨实现、同一实现跨路径。同步路径先验，通用挂起和任务分别衔接 M11/M12 | 能否将收益归到编译器、链接、宿主或业务层。分列冷构建、无改动、局部编辑、跨模块签名变更和缓存失效。错实现、错依赖、工具更新及撤销后必须与干净构建行为一致 |
| 交付给切换评审 | 按 §5 复验 Spark、Windows、Aunix 的适用产物，附两条生成链、回归清单、性能差异、未覆盖项和回退演练 | 三应用证据只覆盖桌面子集。继续按 [M8.5 后置条件](v06-m85-delivery-roadmap.md)核库级能力、AutoUI 示例集、完整 AutoOS、首发应用及恢复。切换与删除仍需独立裁定 |

**数据口径。** 各版本保留全量签收记录和可重放差异，禁止只替换最快样本。按[性能专项测量约定](v06-ace-performance-roadmap.md#measure)先做 A/A 校准、交错配对、分离诊断与计时，记录 P50、P90、峰值内存、最终 PE 或 ELF 及各段字节。先冻结指标和噪声范围。若正确性回归则保留旧实现和失败样本，差异落在噪声内则标未证实。新增真实消费样本交给 [Design 85](../85-aace-native-optimization.md) 对应专项，桌面侧固定并记录 Cranelift 配置，不另开后端改动。

<a id="spark-handoff"></a>

### 4.2 Spark Linux ARM64 接续 · 2026-12-31

**从 auto-lang 和 auto-ui 的 `master` 接续。** 已有干净主线检出时，分别运行 `git pull --ff-only origin master`。不能快进时先核对本地独有提交及改动。原 `fix-aace-hello` Windows 试点代码基线为 auto-lang [`50a862b36f`](https://github.com/auto-stack/auto-lang/commit/50a862b36fcfc490ce60d3aa9f8f54b17160d048)、auto-ui [`663a8bd032`](https://github.com/auto-stack/auto-ui/commit/663a8bd032bcbf80d4fbb7b537298c37a4adb238)。主线包含重放后的试点提交。Windows x64 已做 AutoCalc 与 001–019 的三路试点。[AutoUI 接续页](https://github.com/auto-stack/auto-ui/blob/master/docs/design/autoui/desktop-release-roadmap.md#spark-handoff)给出同级检出方法、起步检查和 020–024 逐项验收表。020 尚未开始。

| 顺序 | 接手工作 | 可核查的结果 |
|---|---|---|
| 1. 固定输入 | 在 Spark 记录两仓提交、主机架构、Rust 目标、SDK 清单和前端身份，先跑包、服务与视图检查。保留未修改的示例 | 记录首个失败的文件、命令和阶段。无窗口检查与真窗验收分开报告 |
| 2. 拆开平台假设 | [编译驱动](../../../scripts/aace_app_codegen.py) 在分派前校验 Windows SDK 和 `aac1053-compile.exe`，生成流程还使用 Windows 目标、MSVC 链接器及 `app.lib`。先按宿主和目标选择工具、清单、归档格式，再核对 Linux 原生 ABI | 从 001 Hello 开始，AAV 能执行预编译字节码，AAC 链接本机目标代码，AA2R 生成 Rust 并编译。两条原生路径均须脱离 AAV 执行业务 |
| 3. 复验窗口与退出 | UI 侧替换测试器中的 EXE 和 Win32 窗口假设。用 002 Counter 对照三路点击、状态、重绘，再复验 018、019 的关闭与重开 | 记录独立进程、保存结果和资源释放，保留超时日志。Windows 两次偶发退出超时仍待定位 |
| 4. 从 020 扩面 | 每个原包依次跑 AAV、AAC、AA2R。先覆盖媒体扫描、队列、控制与生命周期，再推进博客、看板、RealWorld 和图表 | 分开登记语言语义、UI 生成、宿主缺口及示例自身问题。继续维护旧样例和受检运算边界，Cranelift 优化由另一工作线负责 |

**对照来源。** 主线也保留了[早期桌面实验](../../plans/local-desktop-ac-roots.md)，原 `codex/spark-desktop-handoff` 基线为 auto-lang [`0f088be555`](https://github.com/auto-stack/auto-lang/commit/0f088be555575f490f6b1fe53c5fa0141286b330)、auto-ui [`09568c64b4`](https://github.com/auto-stack/auto-ui/commit/09568c64b4d7faaee36f224462aa157e5716f900)。应用和发布规范分别查看 auto-edit、auto-jade 和 auto-pacs 的 `main`。旧实现需要逐项核对移植，不能把它们的运行结果计入 AACE。

**2026-12-31 Spark Linux ARM64 本地进展（未推送）：** 已在独立工作树 `.wt/aace-spark`（`aace-spark-lang` / `aace-spark-ui`）完成上述 1–4 步：消除构建/归档/窗口脚本中的 Windows 专有假设（保留 Windows 兼容），在 Spark ARM64 复验 `001`、`002`、`AutoCalc`、`016`–`019`（含 `018`/`019` 18 场零超时压测），并逐项打通未改源码的 `020-music-player`、`021-blog-viewer`、`022-kanban`、`023-realworld`、`024-charts` 三路（AAV/AAC/AA2R）真窗验证，完成 12 应用宏观矩阵与 AutoCalc 微基准及宿主下沉归因（详见 [local-aace-hello.md](../../plans/local-aace-hello.md) r10）。仍待推进：正式 `m8-aace-cli` 接入、AGE 原生支持 `$event.target.value`/`$0`/多行字面量、远程异步事件流订阅，以及上述五类高频宿主能力下沉。

<a id="platforms"></a>

## 5. 每期如何交给平台与产品

1. **语言仓**负责受检语义、工具链与同源输入。生成器变化由 Parser 仓核配置、来源和重生成。每期固定源与依赖、种子、目标 ABI、调用路径、可观察值、诊断阶段和资源预期。上代先能构建过渡代，随后才让编译器源码采用新能力。重验受影响的固定点、离线 SDK 和恢复入口。
2. **Mx-W** 由 Windows 验真实 x64 服务与 FFI、生成器权限和路径、I/O 等待与取消、UI 主线程、IPC 句柄和进程退出。**Mx-A** 在 Aunix AMD64 验 ELF 和实际 ABI、生成程序、挂起恢复、Wayland 线程亲和及本机双进程。对应项目按期取用，未执行独列。Spark 交叉编译只能证明产物制备。
3. **UI/OS 与应用**沿用受检组件、编辑器、服务和安装恢复入口。至少保留一个失败后重新打开或恢复的例子。平台差异追到适用条件与服务，发现回归只重验本次变化及受影响上游，不能拼接不同候选。
4. **ROS2 SDK** 依[独立专项](ros2-sdk-delivery-roadmap.md)推进 1018 → 1019 → 1011 → 1012。M13 领取实际交付结果，重新核对版本、IPC、Topic、Action 和失败恢复。保留规定的 Humble AMD64、Aunix 与实板验证。
5. **各案交付**按受影响的固定组与真实消费者复验。列出首败、重放、原条件排除和未执行项，计时区分制备、执行与清理。正式压力另排，批量回归按实际交付触发。由独立复审核对提交、证据、规范增量和剩余债务。
