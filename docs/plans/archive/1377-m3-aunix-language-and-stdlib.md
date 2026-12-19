---
plan_id: PLAN-1377
status: archived
feature_name: M3 W5 A09c · Aunix 三端语言与标准库复验
author: [Codex]
created_at: 2026-12-17
updated_at: 2026-12-19
plan_revision: 5
supersedes_spec_components: [docs/specs/auto-test-case/ace-linux-suite.md, docs/specs/stdlib/design/linux-validation.md]
new_spec_components: []
touched_goals: []
affects: [auto-test-case, auto-av, auto-ac, auto-a2r, auto-abi, stdlib]
current_step: 15
total_steps: 15
---

# [PLAN-1377] M3 W5 A09c · Aunix 三端语言与标准库复验

## 0. 变更摘要

**r5 · 2026-12-19 · 新增 [Phase B](#phase-b)。** 用户指定 67 项修复全部留在 PLAN-1377。T-01～04 和 r4 的原始分类不变。下一步 T-08 核基线，T-09～14 分组修复，T-15 合验，回到 T-05 交接、T-06 独立复审和 T-07 合并。1378 可同时推进；接收证据与责任回签仍须核实。

交付平台无关的 Linux 输入和独立 x86-64 验收。使 Windows 交叉制备入口适配当前根工作区，尽早交一个可验证小包。再按 A09 采用提交在专用 Aunix x86-64 复验 AV、直接 AC、A2R 的语言与标准库。**r3（2026-12-18 用户裁定）**：原 1063 标准库 SpecDoc 已丢失，不再要求精确还原旧 36/130；T-03 改由当前受跟踪代码、原测试和 prep/judge schema 生成新的可复现标准库验收集，旧账本仅作历史参考。**r4（2026-12-19 用户裁定）**：独立复审按原“已声明适用格逐项满足”拒绝 AC-02，因 x86 实测有 67 个真实 FAIL；用户批准修订验收——每个声明格必须实际执行并给出可核分类，真实 FAIL 必须具名留档、交对应 owner 处置，不得算 PASS 或从分母/义务中删除；未支持或未执行格仍须具名边界。这不表示 67 个失败已修复，也不降低验收集覆盖。

## 1. 目标

Windows 只准备及核身份。专用原生 Aunix 仅运行已验包，保留 Linux 实际输出、主机环境、逐行适用性、资源回收和失败重放。把制备故障与语言行为分开。

## 2. 架构方案

`scripts/prepare_ace_linux.py` 读取真实作者、构建 worker、运行时和产物，写 manifest 与 plan。目标机 `scripts/ace_linux_suite.py` 的 `admit_bundle`、`admit_language_plan`、`admit_stdlib_plan` 先校验，再由 `run_language`、`run_stdlib` 及实际进程判值。1378 复用该入口。

## 3. 技术栈

原生 Windows、PowerShell 7、Zig、Rust musl 目标及所需 GNU provider、Linux ELF 链接器、原生 Aunix x86-64、Python 3.11+。 采用本仓锁定的工具链与 [固定测试组](../../../scripts/test-groups.toml)。复用已注册测试和真实产物，新增夹具在 §5 标为拟增。

## 4. 需求分析与背景调查

依据 [Design 78 §11](../../design/78-v06-aace-and-product-architecture.md#m3-wave5)、[A09c 主排期](../../design/strategy/v06-m3-wave45.md#a09c)、[规范总览](../../specs/overview.md)及[Linux 专组](../../specs/auto-test-case/ace-linux-suite.md)、[1063 记录](../../specs/stdlib/design/linux-validation.md)、[1269 迁移](1269-ace-linux-language-legacy-stdlib.md)。规划基面 `bd3845a36f`，实测另记采用提交。

基面 `scripts/prepare_ace_linux.py` 的 ACE 指向 `experimental/ace`，C provider 也硬编码旧根。该处没有受跟踪的 Cargo.lock 和 linux_hello.at，真实文件在根 Cargo.lock 与 `crates/native/tests/cases/linux_hello.at`。`ace-linux` 已声明 workspace 为点。不能因主机遗留空目录存在而判定旧入口可用。属于静态发现，须先取实际运行证据。

**前置与分工**　T-01、02 可独立先行，独占两份制备/执行脚本的修改。T-03～05 接 1375 候选，和 1376 并行。与平台负责人错开目标机和镜像变更窗口。只在获准的目标测试账户与计划目录操作。 按[共享文件顺序](../../design/strategy/v06-m3-wave45.md#writers)办理。用户已授权本轮设计与立项，分派实施后仅在 auto-lang 本案范围工作。其他仓只读核对，需改动时交责任仓。

**r5 依据**　对照 [AV Python 互操作](../../specs/auto-av/python-interop.md)、[Linux 原生平台](../../specs/auto-ac/linux-native-platform.md)、[语言原生车道](../../specs/auto-ac/language-native-lane.md)与 [AV 语言对齐](../../specs/auto-av/language-parity.md)。Phase B 允许修复本仓制备、目标验证、AV/ABI Python 桥、直接 AC 和受影响测试。改共享文件前核对 1385 的目标身份与 1378 的采用提交，保持原 x86-64 ABI。新增平台能力、外仓实现和全局环境变更不在本次范围。

## 5. 详细设计

### 5.1 先恢复可重建入口

1. 在干净提交查看 `git ls-files Cargo.lock crates/native/tests/cases/linux_hello.at crates/native/src/linux_text_runtime.rs crates/foreign-contract/c/parity1093_c`。查 `Preparation.run` 与 `cargo` 的默认 cwd、target、库路径、`expected_tests` 和锁摘要。分别确认 Zig、可在目标机运行的 ELF linker 与 Windows rust-lld 的身份。
2. 用 §6 小包命令记录首个真实失败。按当前受跟踪根目录修复取源、目标目录和 provider。同步核脚本引用的 Cargo package、bin、example、profile 及 release/debug 路径，确认 `auto-case` 来自当前工作区。不要建立目录链接、复制整套旧树、放宽平台准入或跳过锁校验。若其他 Agent 已修，优先复用已落主版本。
3. 在 `scripts/tests/test_fixed_groups.py` 现有 `FixedGroups` 附近补路径和错误清单的适用控制，区分可在 Windows 核的纯路径检查和 Linux 专用执行。先将修复提交在本案分支，干净复跑小包，交 1378 制备提交和命令。先保持本案在途，按共同选版流程将最新主线纳入候选。

### 5.2 组装完整清单

- 小包用 `av.parity.1078.baseline-value`、`av.parity.1085.multifile-call`。核前者 14 和后者 42，兄弟 lib.at 内容与哈希都可追溯。主包按 1375 的各模块和实际 ID 分批。`--language-cases` 与 `--language-modules` 同时给出时取交集。对所有批次做并集差和重复检查，分别检查 av、ac-direct、a2r。记录跨包、编译期诊断、宽退出、Python/FFI 平台依赖与新增 A08 样本。保留原跳过与缺声明。
- 普通语言用 `ace-linux-bundle/3`，含 23_stdlib。独立标准库用 `--stdlib-spec` 生成 /4，分开准备，分别校验。历史 1063 的 36 例、130 条及遗留计数矛盾（如 `T-03-sys` 27/28）只作历史参考；原 SpecDoc 已确认不可恢复，不再作为 r3 的精确验收前提。**用户 2026-12-18 裁定后**，T-03 从当前受跟踪 `stdlib/ace/**`、`crates/av/tests/cases/**`、原测试断言与 `crates/av/examples/ace-linux-stdlib-prep.rs` / `scripts/ace_linux_suite.py` 的 SpecDoc/judge schema 重建新的 `/4` 验收集到 `t03` 材料目录，保留生成脚本、源哈希与独立预期依据。每行仍写 `id`、`bucket`、`mode`、source 原文、`entry`、`caps`、`backends`、`expect` 和必要 `peer`；预期只来自旧测试手算/合同，严禁从新实测反填。当前代码不支持的后端须具名标为能力边界或拆出可证实子集并在文档说明，不能假报 PASS、静默删端或缩减未说明义务。新文档标注旧历史丢失与新基线变更，不改写旧收据。
- 逐一核 1368 的 JSON/CSV 字节与 1369 的 NUL 文件、原子替换、回环 HTTP 和失败恢复，按实际适用平台补本机夹具。真实观察磁盘和对端。历史 sqlite 或其他限制保留来源，重新核当前适用性。不得以 Windows 四端结果代替 Linux。

### 5.3 目标机核验

在已授权专用机的本案隔离目录展开包，包外同父目录放每阶段全新输出。用从制备端独立记录的 revision 和 manifest SHA-256 核验，完整转移后再执行。首轮核 hello、repl、discover、tests，然后 language 与独立 stdlib。核 `result.json`、真实进程双流、信号、工具身份、终态和 `work_leftovers`。首次非零立即保留并定位，其他独立阶段换目录继续。不要在目标机现编。

对副本分别做去一格、改源摘要、错误 ELF 和改预期。前几项应在运行前拒绝。预期变异需在独立测试控制中构造内部一致的测试副本，让程序真实执行后报 FAIL，核与哈希拒绝的区别。保留原包不变。

### 5.4 通用 Linux 输入与 x86-64 目标拆分（r2）

按 [Design 83](../../design/83-spark-native-linux-and-arm64.md#identity) 和 [M3.5 分工](../../design/strategy/v06-m35-delivery-roadmap.md#writers) 办理。第一份交付为可在另一树复建的 Linux 输入清单。按 1375 的源和检查身份保留 Auto 输入、兄弟模块、原始预期、平台能力、provider 及标准库独立判据，注明每条可移植范围，交 1381、1383、1384。第二份才是本案签收的 Windows 制备 → x86-64 Aunix 实跑。原 /3、/4、hello、repl、tests 及平台专属负控全部保留。不要把 check_platform 放宽到 ARM。Spark 原生按新入口验收，旧脚本归本案。S4d 接手新增 Spark → x86-64 的制备，与本案基线在 Aunix 对照，差异通过前不替换 Windows 路径。

**合入交接**　交 1378 可重制入口，交 1376、D06、J01 同版各端覆盖差异、未验清单和目标证据。核材料目录、远端暂存与专树各自清理情况。 同步[总表](../../design/strategy/v06-m3-delivery-roadmap.md#wave-5)与[本案排期](../../design/strategy/v06-m3-wave45.md#a09c)的状态、提交和归档链接。

<a id="phase-b"></a>

### 5.5 Phase B · 在 1377 内修复并复验 67 个失败（r5）

**授权与边界**　2026-12-19 用户决定将修复放回 1377，沿用同一实施树、分支和材料目录。原 T-01～04 是 Phase A 实测基线。Phase B 包含取证、修复、反控和 Aunix 复验，之后回到原 T-05～07。各模块负责人在本案内核对修复和回签，七条债务保留原 ID。既有复审继续有效的部分见 §9。只确认收到、登记 OPEN 或写入下一步安排均不能代替修复证据。

**证据基面**　Windows 制备、Aunix x86-64 实跑为 `9dc0f8c675`，`12b0d32d61` 追加 /4 准入修复及受影响复验。两份收据分开引用。冻结 r4 的 12 批 /3（821 Case，2174 格，1992 PASS、67 FAIL、115 SKIP）和独立 /4。r4 AC-02 继续判定清单、实跑与归类是否可信。r5 的 AC-07～10 另验修复及回归。新增 PASS 只记入有新提交和实测身份的结果。旧失败、跳过和未声明项原样保留，禁止改金样、缩分母、按 case ID 放行或把失败移出适用面。

**先读材料**　下列相对路径以 `D:/autostack/plan-artifacts/plan-1377/auto-lang/` 为根。对照[七条债务](../KNOWN-DEBT-AND-RISKS.md)和[独立重审](../../reviews/plan-1377-r4.md)。用 `t05/language-reconciliation.json` 的 `fails` 读取完整差异，`t05/failure-routing.json` 的 `groups[].members` 仅用于归组，部分差异文本有截断。对 `t04/lang-01`～`lang-12` 的 `language-plan.json` 按 `(case,backend)` 回查 `check`、recipe、源、兄弟文件、oracle、prepared 与平台。新增材料按 `phase-b/<任务>/<轮次>/` 分开，登记用途，旧 t04、t05 输入不覆盖。

| 原债务 | 原批次与后端 | 数量 | 对应工作与首查位置 |
|---|---|---:|---|
| D-1377-01 | lang-12 · av | 14 | T-09，8 个 numpy、6 个 torch，核解释器与嵌入环境 |
| D-1377-02 | lang-12 · av | 33 | T-10，16 个返回 -11、17 个退出 2，按进程与请求分别查 |
| D-1377-03 | lang-12 · av | 13 | T-11，有语言结果的诊断、值和双流差异 |
| D-1377-04 | lang-02 三格、lang-08 一格 · ac-direct | 4 | T-12，结构化拒绝被记作 build_error |
| D-1377-05 | lang-01 · ac-direct | 1 | T-13，标量加法的运行时溢出陷阱 |
| D-1377-06 | lang-02 · ac-direct | 1 | T-13，脚本与声明 main 共存的入口 |
| D-1377-07 | lang-01 · av | 1 | T-14，AV 诊断阶段映射 |

**选版与协作**　先读 `git status -sb`、`git rev-parse HEAD`、`git diff --stat 12b0d32d61 master -- crates scripts` 和 [W5 选版流程](../../design/strategy/v06-m3-wave45.md)。主线已重放合并历史，功能等价性要查内容。核实主线已收的 1377 改动、仍在专树的 /4 校验和新增用例，保留原候选，按共同选版流程在同一专树纳入最新已采用主线。不要把旧分支整段历史重复带回，也不要改写 1378 的树。每项修复用可独立回退的提交，记录修前与修后差异。1376 已归档，同版核验以原 9dc 结果及新候选的受影响 Windows 复验组成，不能把旧报告改称新提交实跑。

**顺序**　T-08 后三条线可以并行读证据。建议先用 T-14 验通单例重放，再按 T-09 → T-10 → T-11、T-12 → T-13 修复。Python 和 AC 可交换顺序。依赖未就绪时先推进不依赖第三方包的 worker 复现及 AC。脚本、公共降层和同一 worktree 一次只由一人写。1378 可独立比较，Aunix 目标窗口、Windows 重编译和性能采集错峰。Spark 只作已具备条件的 ARM64 对照，不能关闭 x86 失败。

### 5.6 Phase B 实施细则

**B1 · AV Python，D-1377-01～03**

1. 从 `scripts/ace_linux_suite.py` 的 `judge_language_av`、`_gnu_runtime_env`、`_check_python_reference_stdout` 追到 GNU av-worker 的 `case-serve` 和真实 provider。核解释器、SOABI、libpython 的实际加载路径、provider 构建身份、动态加载器、搜索路径、`PYTHONHOME`、预加载和子进程环境。比较普通 Python、参考进程和嵌入解释器实际导入的包版本、文件与路径。不要凭 shell 导入成功判定 worker 可用。
2. 用 `av.parity.1094.py-dispatch-dual-len`、`py.slicing.1127.torch-negative` 分别复现。按目标平台已有许可和制备方式给测试进程提供匹配的 numpy、torch 及目标依赖。记录可重复的环境清单、来源、版本、架构及摘要，限定在计划目录和子进程内。不得修改全局 Python、系统镜像或登录环境。依赖确实缺失时记录平台所缺条件，不改 SKIP，不让缺包掩盖其他组。
3. 分开重放 `py.parity.1110.nested-success`（-11）和 `py.reflected.1137.unrelated-forward`（退出 2）。按加载、会话、fixture 导入、实际调用、异常转换、对象释放和退出逐步缩小范围。对照 `crates/av/src/language_source_worker.rs`、`crates/abi/src/py_session.rs` 和 `crates/foreign-contract/py/py_bridge_provider.rs`，核 Python ABI、解释器实例、线程与对象所有权、错误状态和清理。保留首个失败请求、退出信号、首个诊断和可得的调用栈。17 个退出 2 和另 3 个有语言结果的失败均出现 `null argument to internal routine`，只作为共同线索，逐键验证。
4. 用 `av.parity.1094.nested-python-call` 和 `av.parity.1094.python-error-catch` 对照单次调用、异常后再次成功、fixture 与普通路径。复查所有 13 格的返回、异常类与位置、stdout/stderr 字节和参考预期。一次修复可覆盖多组，仍按原组分别登记。保留缺模块、错误 fixture、真实 Python 异常等反控，不吞进程崩溃、不盲重试、不改用模拟 provider。

**B2 · 直接 AC，D-1377-04～06**

1. 顺着 `scripts/prepare_ace_linux.py::_prepare_language_corpus` → `crates/native/examples/ace-linux-ac-lang.rs` → `crates/native/src/linux_lang.rs` → `scripts/ace_linux_suite.py::judge_language_ac` 核字段。对照 Windows `crates/auto-test-cases/src/ac_mn.rs` 在同源输入下的诊断分层。检查请求中的 recipe、入口、能力、虚拟路径、源摘要与 nonce，一次只改变一个条件。
2. 闭包四例来自 `06_functions/references-closures.case.ad` 的 1363 借用、共享读写、共享 bool 和 `15_generics/list-methods.case.ad` 的 1168 共享捕获。四例的 AC 原预期都是 `typecheck / mn.unsupported.capture`。原件返回同码的 `build_error`，先定位 `build_module_elf` 中 `MnError` 到 `LinuxAcBuildOutcome` 的转换。修复真实源诊断产生和传播，验证 `mn.source-diagnostic/1`、primary cause、源绑定和阶段。普通构建/链接故障仍须报错，不能按错误字符串放行。无需扩展捕获类型。
3. `av.parity.1079.overflow-is-not-wrap` 要求执行 `2147483647 + 1` 得到 `run / mn.trap.add-overflow`。从 `build_direct_ac_linux_with_foreign` 的 scalar recipe、`compile_escalating`、域选择和 MIR 生成核到实际 ELF 和 `_language_transport`。区分现有 `lower.domain` 触发的 `mn.unsupported.adapter` 与真实运行陷阱。普通加法不得触发同一诊断。
4. `av.parity.1362.entry-script-coexists-main` 核脚本入口调用声明 main 取 7 后再乘 6，检查入口角色从源、MIR 到生成的 ELF 启动调用链。实际退出应为 42。另验只有声明 main 的输入仍返回 7，脚本副本变更乘数应改变结果。保留原三端检查，不能在判定器里修正退出码。

**B3 · AV 缺入口，D-1377-07**

`02_basics/syntax-bindings.case.ad` 的 `lang.02_basics_200_entry_missing` 只有 helper。分别记录 worker 原始 stage/code、`crates/auto-test-cases/src/ac_av.rs::map_diag_stage` 的语料阶段、Linux 的 `_corpus_stage` 与最终判定。核实 `lower / lower` 到预期 `verify / lower` 的差异产生在哪一层，按 AV 的既有映射修复。共享 `STAGE_MAP` 还涉及其他端，检查 AC 的 `_mn_corpus_stage` 等调用者，禁止全局改写所有未知阶段或无条件把 lower 当作通过。验有效入口、其他解析错误及该例 AC 的独立预期。

### 5.7 复验、接收与债务关闭

- 给每个原失败保留 case、check、backend、源与预期摘要、首次观测、修复或环境身份、复验命令、目标结果、残留物检查和责任人。用不同身份的正反控证明修复有效。按 D-1377-01～07 的原关闭条件回填[债务表](../KNOWN-DEBT-AND-RISKS.md)。只有真实模块负责人确认并有目标复验后才可关项。外部条件未满足时保留 OPEN 和具体阻塞，严禁代签。若主线已修，核对应提交和同一格的实跑，无须重复开发。
- 1378 的接收与修复可同时办理。请接收方在其 §9 记录所采用的交接单、制备与 Aunix 证据、版本边界、可复用项和重验条件。1377 只引用对方记录。1378 的成本调查或桌面工作可继续，F-2 不要求整案归档。新候选改变小包、worker、oracle、入口或制备方式时，传递差异并由 1378 确认影响和更新后的接收范围。
- T-15 后先核 1375/1376/1378 的清单和选版，再回 T-05。单独保存原始、修复重放、最终采用三列。历史材料清理前把可重建命令、失败身份、摘要、修复提交、复验数字与回签折入 §9 和正式交付报告。核实 1378 已有独立输入，禁止清掉它唯一依赖的工具。按仓内规则处理临时材料。

### 规范增量

下表为拟沉淀项。独立复审核实后按实填前置元数据。若仅补证据而无合同变化，记录对应原因，不扩展后端承诺。

| delta_id | add/modify/retire | target | before/after | rationale | acceptance IDs |
|---|---|---|---|---|---|
| SD-01 | modify | `docs/specs/auto-test-case/ace-linux-suite.md` | 旧工作区路径调整为已验证的当前制备入口及版本绑定 | 支持可重建交叉制备 | AC-01 |
| SD-02 | modify | `docs/specs/stdlib/design/linux-validation.md` | 在历史收据后增加 W5 的同版适用性与剩余项 | 区分语言和标准库核算 | AC-02、AC-03 |

| SD-03 | modify | `docs/specs/auto-test-case/ace-linux-suite.md` | 说明 AV Python 的解释器与依赖身份，区分语言错误、进程异常及构建错误，记录 AV/AC 诊断核验边界 | 保留真实错误的可区分性 | AC-07～10 |

本轮按既有源预期修复，不修改语言定义。若发现必须改变现有合同，先在 §10 记录冲突和责任人，获裁定后再修订对应 SD 与受影响验证。同步 [Wave 4/5](../../design/strategy/v06-m3-wave45.md#a09c) 与 [M3 总表](../../design/strategy/v06-m3-delivery-roadmap.md#wave-5) 的在途阶段，归档再更新结论。

## 6. 测试设计

**r5 口径。** V-01～06 已有的原候选证据见 §9，候选变化时按影响重验。V-07～14 为新增待执行检查，由 work 执行，review 独立复核，merge 核冻结输入与适用并集。§5 的完整路径及精确值是相应检查的一部分。

| ID | 输入与实际入口 | 应观察的结果和反控 | 验收 |
|---|---|---|---|
| V-01 | 根路径与 /3 小包制备，Aunix 两个 Case | 锁与提交真实，三端分别得到 14、42，缺路径和错误版本无法通过 | AC-01 |
| V-02 | 目标机 hello、repl、discover、tests | Hello 双流及 AV guest 核对，REPL 真实执行，实际发现与清单逐名一致 | AC-01 |
| V-03 | 1375 完整投影，逐模块 language | 按平台逐键守恒，成功、预期诊断、原跳过和未声明分列 | AC-02 |
| V-04 | 新生成 /4 标准库验收集与文件、回环、错误恢复 | 每个明确声明 Case/后端按原测试或合同预期判定；不支持端以具名能力边界/SKIP 单列且不计 PASS；54 条旧迁移去向仍可追；旧 36/130 仅历史参考，不要求精确还原 | AC-02 |
| V-05 | 缺格、坏摘要、错误格式和改 oracle | 准入错误 exit 2，真实预期错 exit 1，正本重放绿，收尾无未解释残留 | AC-03 |
| V-06 | 通用两例投影到 x86，另在控制副本给出架构不符的 ELF 或 ARM 宿主身份 | 源与预期不变。原 x86 专组应在运行前拒绝错件，ARM 未就绪不影响原正控 | AC-06 |
| V-07 | r4 对账与 1378 输入 | 两份 67 键集合等同、无重无漏。核 12 批和两例三端身份。故意缺一键或重复一键必须暴露 | AC-10 |
| V-08 | 同版参考 Python、GNU worker 和依赖 | 14 格真实加载并按原期望完成。隔离缺包副本报首个导入问题，恢复正本仍成功 | AC-07 |
| V-09 | -11 与退出 2 分组复现 | 16 + 17 格各有原始异常和复验终态。错误 fixture 不可伪装成功。正常调用、异常、再调用和独立新进程均可收尾 | AC-07 |
| V-10 | 有语言结果的 13 格及 Python 合验 | 逐格核返回、错误种类与位置、双流、引用清理。坏预期副本能失败，三组并集 60 键均复验 | AC-07 |
| V-11 | 四个捕获拒绝和可用捕获对照 | 四例结构化诊断及源绑定匹配，错摘要、错码和真实构建故障不通过。原可用捕获仍可执行 | AC-08 |
| V-12 | 溢出和共存入口各一格 | 实际 ELF 触发指定运行陷阱，另一例返回 42。分别加普通加法、只含 main 和改乘数副本 | AC-08 |
| V-13 | 缺入口及邻例 | 原 AV 预期 verify/lower 命中。错阶段副本失败，合法入口正常，解析错误与 AC 阶段不受影响 | AC-09 |
| V-14 | 同候选回归、责任确认和交接 | 67 个原失败逐键有实测结果，12 批按冻结清单守恒，/4 独立。核无新增未解释回归、无漏项、无旧版冒充新证据 | AC-07～10 |

### 操作顺序

在本案专树按[执行指南](../../guides/m3-wave45-execution.md)第 1 节设置 `$plan = 1377` 和独立新轮次 `$P`。在 Windows 另设本次会话变量 `$zig`、`$elfLinker` 为已核实的绝对路径，先看小包。制备失败查同级 preparation 目录的 commands.json。

```powershell
git status --short
git rev-parse HEAD
git ls-files Cargo.lock crates/native/tests/cases/linux_hello.at crates/native/src/linux_text_runtime.rs crates/foreign-contract/c/parity1093_c
python -B scripts/fixed-tests.py ace-linux --select-only
if ($LASTEXITCODE) { throw 'Linux group missing' }
python -B scripts/prepare_ace_linux.py --out "$P/pilot" --zig $zig --elf-linker $elfLinker --language-cases av.parity.1078.baseline-value av.parity.1085.multifile-call
if ($LASTEXITCODE) { throw 'inspect pilot-preparation/commands.json' }
Get-FileHash -Algorithm SHA256 "$P/pilot/manifest.json"
```

完整轮次取 T-03 交付的 `$modules` 非空数组和 `$spec` 绝对路径。每批更换目录名并留存 manifest 的独立摘要。制备使用干净候选，不传 `--allow-dirty`。

```powershell
if (!$modules -or !(Test-Path -LiteralPath $spec -PathType Leaf)) { throw 'missing frozen inputs' }
python -B scripts/prepare_ace_linux.py --out "$P/lang-01" --zig $zig --elf-linker $elfLinker --language-modules @modules
if ($LASTEXITCODE) { throw 'language bundle failed' }
python -B scripts/prepare_ace_linux.py --out "$P/stdlib" --zig $zig --elf-linker $elfLinker --stdlib-spec $spec
if ($LASTEXITCODE) { throw 'stdlib bundle failed' }
Get-FileHash -Algorithm SHA256 "$P/lang-01/manifest.json","$P/stdlib/manifest.json"
```

只在原生 Aunix 执行下段。预设 `SCOPE` 为该案远端绝对目录、`REV` 为候选完整提交、`LANG_SHA` 和 `STD_SHA` 为各自 Windows 端给出的十六进制小写摘要。小样轮将下方 lang-01 换成 pilot，使用 pilot 的独立摘要，先只执行到第一个 done。正式轮再用 lang-01 和 stdlib。每批结果使用独立目录。

```bash
set -eu
b="$SCOPE/lang-01"
for stage in hello repl discover tests language
do
  python3 "$b/ace_linux_suite.py" --bundle "$b" --revision "$REV" --manifest-sha256 "$LANG_SHA" --out "$SCOPE/lang-01-$stage" --stage "$stage"
done
b="$SCOPE/stdlib"
python3 "$b/ace_linux_suite.py" --bundle "$b" --revision "$REV" --manifest-sha256 "$STD_SHA" --out "$SCOPE/stdlib-result" --stage stdlib
```

修改固定组入口时核 `infra-fixed` 的适用控制，Linux 专项仅在专用环境。选中行数为零、缺工具、平台错误、源不一致或遗漏目标阶段均不能签收。准备、传输、发现、实跑与清理分列。

### Phase B 定向重放和最终复核

**Windows 仅制备。** 在本案干净专树沿用上节工具与目录变量。下面示例一次观察 D-1377-07 和 D-1377-05，其他批次按 §5.5 实际 case ID 换入。每次使用独立空目录。对照原 `language-plan.json` 中的源、预期、recipe、check 和依赖身份。按 Case 制备可带出其他后端，不能把包内格数当作原失败数。

```powershell
$ids = @('lang.02_basics_200_entry_missing', 'av.parity.1079.overflow-is-not-wrap')
$bundle = Join-Path $P 'b-lang01'
python -B scripts/prepare_ace_linux.py --out $bundle --zig $zig --elf-linker $elfLinker --language-cases @ids
if ($LASTEXITCODE) { throw 'preserve preparation failure and inspect commands.json' }
git rev-parse HEAD
(Get-FileHash -Algorithm SHA256 (Join-Path $bundle 'manifest.json')).Hash.ToLowerInvariant()
```

**Aunix x86-64 单例。** 传输并独立校验后，`SCOPE` 指向该轮全新目标目录，`REV` 和 `LANG_SHA` 来自本次制备。依次执行并单独记退出码。首败留档，第二例仍用独立目录执行。每例查 `result.json` 确认恰好命中原键，单例输出不代替全批收据。

```bash
b="$SCOPE/b-lang01"
python3 "$b/ace_linux_suite.py" --bundle "$b" --revision "$REV" --manifest-sha256 "$LANG_SHA" --stage language --case lang.02_basics_200_entry_missing --backend av --out "$SCOPE/b-av-entry"
python3 "$b/ace_linux_suite.py" --bundle "$b" --revision "$REV" --manifest-sha256 "$LANG_SHA" --stage language --case av.parity.1079.overflow-is-not-wrap --backend ac-direct --out "$SCOPE/b-ac-overflow"
```

**按触面扩大验证。** 先跑修前命名失败、正控和修后同例。新增最小回归贴近生产者，固定组用 `cargo t <组名>` 运行。脚本和选择器核 `scripts/tests/test_fixed_groups.py` 与 `infra-fixed` 的适用部分。AV 跑 `ace-av`，Python 桥按触面加 `ace-python`、`ace-abi`、`ace-foreign-contract`，其中 `ace-python` 只覆盖 p1026，不能代替 60 格。直接 AC 跑 `ace-native`，改 worker 加 `ace-native-worker`。共享入口、语义、降层改动按实加 `ace-source`、`ace-semantics`、`ace-lowering` 和原消费者。Windows 只跑原生适用组和制备，不运行 Linux/WSL 用例。目标阶段在 Aunix 执行，开发和完整组均错开其他 Agent 的批量窗口，记录准备、执行、清理与排除。

**最终覆盖。** T-15 在冻结候选对四个失败批次去掉单例过滤，重制受影响包，核原 228 / 207 / 120 / 191 格（共 746，含原 67）。lang-08 按原 40 个 Case 切片，不直接扩成整个 15_generics。按脚本、工具链、provider、源、oracle 和依赖差异扩大到其余批次。影响公共 worker、通用入口或公共判定路径且无法证明隔离时，按原 12 批完整重制复验。/4、hello、repl、discover、tests、负控按影响复核，未变证据标明原身份和复用理由。按 2174 个原键做前后对照，原 1992 个 PASS 不得静默退化，115 个 SKIP 保留原原因和身份，报告任何合法的独立增量。新结果分别列新增通过、仍失败、未验和新增回归，不能用总通过数抵消失败。

## 7. 验收标准

| ID | owner_stage | 通过条件 |
|---|---|---|
| AC-01 | work | V-01、02 从当前树可重建并在专用环境实际启动。 |
| AC-02 | work | V-03、04 以 1375 已签收语言清单与新生成的标准库验收集为准：每个声明格必须实际执行且有可核分类（PASS/FAIL/SKIP）；真实 FAIL 必须具名留档并交对应 owner 处置，不得算 PASS 或从分母/义务中删除；未支持格具名边界，未执行有正当边界，不能把边界计 PASS 或悄然缩减义务。验收以实际结果及具名差异为准，不要求所有声明格均 PASS，亦不要求复现不可得的旧 1063 逐行 spec。 |
| AC-03 | work | V-05 负控能区分准入与语义错误，结果和清理可核。 |
| AC-04 | review | 复核目标机身份、真实 ELF/worker 与依赖，抽验一个多文件和一个标准库结果。 |
| AC-05 | merge | 候选工具落主，证据与 1376 一致，所有必做项满足，桌面由 1378 单列。 |
| AC-06 | work | 通用输入清单可复建，x86 目标独立验收，未用 Spark 的结果关闭 Aunix 义务。 |
| AC-07 | work | V-08～10 在 Aunix 对 14 + 33 + 13 个原 AV Python 格逐一修复、恢复原预期并复验，含依赖重建和异常后恢复。 |
| AC-08 | work | V-11、12 在 x86-64 直接 AC 验证四个预期诊断、一个运行陷阱和一个正确入口，保留真实构建错误与错误匹配的反控。 |
| AC-09 | work | V-13 在 AV 原例恢复阶段与诊断码的一致性，未改变其他端或无关错误的分类。 |
| AC-10 | work | V-07、14 有 67/67 键对账、实际修复结果、七组责任确认与目标复验、1378 接收凭据。原 AC-02 通过不能替代本阶段修复。未修复或未验项继续 OPEN，保留具体阻塞和复现条件，不以移交或改预期关项。 |

## 8. 执行步骤

预定 `plan-1377-dev`，按仓内分组布局使用 `D:/autostack/.wt/lang-1377/auto-lang` 或宿主已关联的本案专树，已有树不重复创建。主检出更新本文件。登记 `D:/autostack/plan-artifacts/plan-1377/`，任务系统如有则沿用下列 ID。

### Phase A · 初验与选版（已完成的历史基线）

- [x] T-01 · work · 核当前路径，冻结旧入口首败和工具，列 1063/1269 可重建输入，先交 1381、1383、1384 两个通用样本与独立预期（V-01、06，AC-01、06）。
- [x] T-02 · work · 接 T-01，修制备路径并做路径控制，小包在专机验，交 1378 和选版负责人（V-01、02，AC-01）。
- [x] T-03 · work · 接 T-02、1375 已签收清单，从当前代码/原测试重新生成标准库 `/4` 验收集（生成脚本、源/预期依据与哈希），并完成语言各批投影预核无遗漏（V-03、04，AC-02；r3 用户裁定：旧 36/130 不要求精确还原）。
- [x] T-04 · work · 接 T-03，冻结并传输，执行目标各阶段与副本负控，核对进程收尾（V-02～05，AC-01～03）。

### Phase B · 本案修复（r5 新增，先于 T-05）

新任务从 T-08 续号，原 T-05～07 及历次复审编号保持不变。执行顺序按本节依赖。每项在同一专树内提交，记录触面、首败与重放。不另立计划。

- [x] T-08 · work · 接 T-04。完成 §5.5 两份键集与 12 批身份核对、选版、作用域登记，核 1378 已有小包结果并发起接收核对。未回签不阻塞 T-09～14（V-07，AC-10）。
- [x] T-09 · work · 接 T-08。按 §5.6 B1 修复目标解释器、依赖与 provider 环境，复验 D-1377-01 的 14 格，记录可重建步骤（V-08，AC-07）。
- [x] T-10 · work · 接 T-08，可与 T-09 交错调查。对照 GNU worker、会话和 fixture，分别修复 D-1377-02 的两类异常，33 格复验采用 T-09 确认的环境（V-09，AC-07）。
- [x] T-11 · work · 接 T-09、10。修复 D-1377-03 的 13 格差异，按三组原成员合验 Python 60 格（V-10，AC-07）。
- [x] T-12 · work · 接 T-08。按 §5.6 B2 核四个捕获拒绝的诊断通路，修复 D-1377-04，复验合法捕获与真实构建失败（V-11，AC-08）。
- [x] T-13 · work · 接 T-08，与 T-12 串行写入 native 文件。分别修复 D-1377-05 标量陷阱与 D-1377-06 入口选择，逐例验证实际 ELF（V-12，AC-08）。
- [x] T-14 · work · 接 T-08。按 §5.6 B3 对照 AV 原始响应和语料映射，修复 D-1377-07，核同包 AC 和其他阶段（V-13，AC-09）。
- [x] T-15 · work · 接 T-09～14。按 §6 最终覆盖核 67 键、四个原批次及影响范围，复核 /4 和 Windows 对照。逐组回填责任确认与目标复验，交 1378 版本增量，准备 T-05 对账（V-07～14，AC-07～10）。

### 原收尾阶段 · 继续沿用 T-05～07

- [x] T-05 · work · 接 T-04、T-15 和 §5.7 的七组责任确认及 1378 实际接收记录（V-07～14，AC-07～10），逐端对账、回流并复验，交同版结果和材料去向（V-03～05，AC-02、03）。另按 §5.4 核通用样本最终增量与 1378 接收的 x86 制备及 Aunix 记录（V-06，AC-06）。
- [x] T-06 · review · 接 T-01～05、08～15。独立重查 F-2、67 键新旧结果与回签，抽查每组代表项，核 AC-07～10 和负控（V-07～14）。独立核原始输入、实际路径、反例与每项 AC，按 §7 的 AC-04 专查易误判处，独立核 AC-06 平台归属。记录遗漏、未解项、格式和告警、SD 范围及复审提交。有缺口退回对应任务。
- [x] T-07 · merge · 接 T-06。按 AC-05 核 Phase B 修复提交、冻结职责组和集成并集、两平台采用差异及最终规范摘要，核主线采用身份、规范、归档和链接，按 AGENTS 处理材料、登记、守卫扫描与专树。按批量台账核是否到期，单实例错开其他 Agent。

## 9. 复审记录

2026-12-17 · stage: new · PLAN-1377 r1 · outcome: pass · next: work（T-01 可先做制备核查，目标机验证须有独立窗口）。仅完成规划核查，未建实施树，V 项、独立复审和合并均未执行。执行时按 [§4 交接格式](../../guides/m3-wave45-execution.md)记录各轮实测、首败和未验项。

2026-12-17 · stage: new · PLAN-1377 r2 · outcome: pass · next: work（先恢复 x86 路径，同时提取可重建的通用输入）。用户批准 M3.5 并行。基于 b18d7d97e5 增补 §5.4、V-06、AC-06 与 T-01/05/06，保留 r1 原验收与任务数。原未执行，未复用结果。

2026-12-18 · stage: handoff · from PLAN-1374 r2（交付 `546491ea83` / 合入 `8e550884fe`，正式复审 final pass）· outcome: received. S4c 可复用平台无关次序与受控源：`crates/abi/tests/cases/ffi_3b_slice_async_parity_1310.rs` V03/V06 给出 A 受理/取消、cancel flag 在 port Released 后保活、B 登记后 A 迟到 999 只 drop、B 44、复用 generation 隔离、15ms timeout `-2147483641`、`abort_submit`、重复完成和完成优先于 cancel 的可重建序列；AC 直接端 256 槽/PE/返回码与 Win64 event/SRW API 是 Windows 特定实现，POSIX 等待、Linux ABI 与实际加载由 S4a～c 实施。Windows receipt 与 Linux/AArch64 误标负控见 [正式复审](../../reviews/plan-1374.md) 与 [归档计划](1374-m3-async-ffi-terminal-states.md)；Win64 结果不得复制为 Linux 结果。L-06 保留：直接 AC 生成路径固定 `timeout_ms=-1`，A2R/A2C 无语言取消/超时/select；分端表见 [FFI 能力表 §5.3](../../specs/auto-abi/ffi-capability-gap-audit.md#53-plan-1374-分端异步终态实测表win64-x64)。

2026-12-18 · stage: work · PLAN-1377 r2 · worktree `D:/autostack/.wt/lang-1377/auto-lang` / branch `plan-1377-dev` @ `dabf7dd342e74db0505009b7934103ac8cad510c` · scope `D:/autostack/plan-artifacts/plan-1377/auto-lang/before-01`. Started T-01: verify tracked inputs, tool identities, current paths, old-entry failure and 1063/1269 reconstruction sources before changing the producer. No new test result claimed yet; V-01～06 and independent review remain pending.

2026-12-18 · stage: work · PLAN-1377 r2 · **T-01 pass（输入/首败部分，非 V 签收）**。基面 `dabf7dd342e` 干净树以当时受跟踪的 `scripts/prepare_ace_linux.py` 复现旧入口：`python -B ... --out .../attempt-02/pilot --zig D:/soft/zig/zig.exe --elf-linker .../tools/elf-linker --language-cases av.parity.1078.baseline-value av.parity.1085.multifile-call` exit **2** / 0.167s / stderr `[WinError 267] 目录名称无效。`，`commands.json=[]`；根因是 `Preparation.run` 默认 cwd 仍指已随 PLAN-1277 提升删除的 `experimental/ace`（此前一次用已消失的共享 linker 路径的探针在参数校验前失败，单独保留，不充此首败）。工具身份及首败收据在 `before-01/attempt-02/{environment.json,result.json,prepare.stderr.txt,pilot-preparation/commands.json}`，汇总 `t01/provenance.json` SHA-256 `01b9cf0a12b30f372cce95cb3522dd8b67bf347e3e6ea18c15f14e66b318e016`（Python 3.14.2；Zig 0.15.1 `6b48a3a3…`；rustc/cargo 1.98.0；Windows rust-lld `f436ddda…`；从 Aunix 原生 `plan-1061/bundle-replay-20261201/elf-linker` 只读复制 GNU ld 2.46，1,389,176 B / `aec89023…`）。**通用输入交接**：`t01/handoff/language-generic-inputs.json` SHA-256 `4206a4ff7f6bfd271383a82f6c779fa902ee8914615f0b2a706c69afb183d1b3`，保留 `av.parity.1078.baseline-value`（35 B main, 原 AV/AC exit 14、A2R `value:14\n`）与 `av.parity.1085.multifile-call`（49 B main + 34 B lib, 原 42）逐检查源、能力与范围，独立变异预期 1078 4→5=17、1085 sibling 42→43=43、缺 sibling 为 `resolve/source.module-missing`；标为输入/oracle 交接，不冒作 ARM64/x86 执行。**1063/1269 重建边界**：原 36 case/130 格 SPEC JSON 在跟踪文件、现存本地与 Aunix artifact 中均未找回（搜查与现存 ledger/源清单在 provenance）；仅 1063 ledger 的 36/130 与 manifest `06242db3…`、1269 的 13/13 与 54 旧 VM 行可作重建依据。T-03 须从当前 prep schema、admission/judge 与 `stdlib_*` 原测试重建精确 36 行，禁从新实测回填预期。V-01/02、AC-01/06 仍需制备/实跑；当前无独立复审。T-02 已启动路径修复，小包制备待机器空窗。

2026-12-18 · stage: work · PLAN-1377 r2 · **T-02 部分（路径修复已提交，制备/专机未跑）**。`scripts/prepare_ace_linux.py` 去掉 `ACE=experimental/ace`，根工作区 `ROOT` 作为 cargo/run cwd 与 `target`，`NATIVE=crates/native`，C provider 改 `crates/foreign-contract/c/parity1093_c`，runtime 路径及 `Cargo.lock` 改根；新增提交前 Windows 输入预检，一次列出全部缺失源路径。`scripts/tests/test_fixed_groups.py::FixedGroups` 新增 3 个纯路径控制（提升后输入可达；缺失清单先于 bundle/ELF 检查；`Preparation.run|cargo` 默认 cwd/root target 与 `--locked`），限定不执行 Linux。专属分支提交 `2b9be23fde481d4418c991b59ecd97d4b8a55912`（`git status` clean；2 files, +114/-11）。命令 `python -B -m unittest scripts/tests/test_fixed_groups.py -k linux_prepare`：3 tests / 0.208s，exit 0，总命令 0.71s，日志 `before-01/unit-paths-01.log`；提交后同范围复跑 3 tests / 0.052s，exit 0，总命令 0.395s，日志 `before-01/unit-paths-02-after-commit.log`。干净 `attempt-03/pilot` **未启动**：08:49～09:01 多轮观察到 PLAN-1375 `prepare-gen1`/`gen1_cl_matrix_replay` 与 auto-ui-p17 `cargo test/build` 占用；启动器在 `attempt-03-occupancy-blocked.json` 记下 cargo/rustc PID 并 exit 75，`attempt-03` 目录未创建、Python 0 次。恢复时先重查全机占用，空窗后运行 T-02 计划命令，结果新目录写 `before-01/attempt-04`（勿覆盖 blocked 记录）。仍待小包实跑、`infra-fixed` 适用控制与 T-02 完整证据；V-01/02、AC-01 未签收。

2026-12-18 · stage: work · PLAN-1377 r2 · **T-02 制备续报**。后台等待器 09:05:15 启动，09:10:31 记录 idle（等待 316.263s）；`attempt-04` 在 09:10:33 被脚本以 exit 2 / 0.197s `bundle preparation needs a clean, frozen source checkout` 拒绝。启动前快照、`environment.json` 与紧随其后的直接 Python `git status --porcelain` 复测均为 clean（`b''`，HEAD `2b9be23fde`），当前工作树仍 clean；该失败记为未归因的启动前竞态，保留 `attempt-04/` 不覆写、不充成功。新目录 `attempt-05` 于 09:11:33 启动；09:14:29 已产出 `hello-a2r.elf`（6,122,984 B）、`hello-a2c.elf`（2,623,168 B）、`av-repl`、`mn-linux-av-runner`、`hello-ac.elf`，并将第 15 条命令推进到 `cargo test --target x86_64-unknown-linux-musl --no-run -p ace-native --test linux --locked --target-dir <plan-1377 worktree>/target --message-format=json`（进行中，尚无最终 exit/manifest）。最终结果待收集。

2026-12-18 · stage: work · PLAN-1377 r2 · **T-02 pass（V-01/V-02 的 x86 小包部分，AC-01；独立复审未做）**。`attempt-05/pilot` 由干净的 `2b9be23fde481d4418c991b59ecd97d4b8a55912` 生成：exit 0 / 360.822s，29 条准备命令全部 exit 0，产出 `ace-linux-bundle/3`，manifest SHA-256 `b92120c1b89dd7867db393c812ff1ea4e70a6511f8559b243ae5424ffe17e033`，21 文件 / 487,385,241 B，manifest 20 个文件哈希全部匹配；revision、`lock_sha256=f5eecabe…24c1`（根 `Cargo.lock` 实测）和 `test-groups.toml` 均绑定。传输到 Aunix `/home/visus/plan-artifacts/plan-1377/auto-lang/attempt-05/pilot` 后远端 manifest 摘要相同（SCP 10.898s）。Aunix（NixOS 26.05 / Linux 6.18.57 x86_64，Python 3.13.15 `/nix/store/hcxpg…/bin/python3`，未在目标机编译）实跑：`hello` 4/4（av/ac/a2r/a2c）0.443s；`repl` 2/2（state-and-recovery/eof）0.844s；`discover` 11/11 且与 manifest `tests` 逐名集合一致，0.247s；`tests` 11/11 PASS（0 FAIL），3.747s；`language` 6/6 PASS（0 SKIP/FAIL），0.439s：1078 的 av/ac-direct=14、a2r=`value:14\n`，1085 的 av/ac-direct=42、a2r=`value:42\n`，共 `av`/`ac-direct`/`a2r` 各 2 行；五阶段 `work_leftovers=[]`。负控：错 revision exit 2/0.388s `revision/ABI/profile mismatch`，错 manifest SHA exit 2/0.218s `missing or changed Linux bundle manifest`，均未创建输出目录。路径控制 3/3（提交后 3 tests / 0.052s，日志 `before-01/unit-paths-02-after-commit.log`）。交接 `t02/handoff.json` SHA-256 `9e1af19e1bb80526e96da7c9e6986e0230e57310f56971be8b7839f35feb259e`，含提交/命令/远端路径/五阶段收据（`attempt-05/target/remote-receipts/`）与负控；交 1378 与选版负责人，仍仅在 `plan-1377-dev`，待选版采用。完整 `infra-fixed` 未在本轮跑（其他 Plan 占用），留最终冻结门禁；独立复审、T-03 标准库/全语言仍待。

2026-12-18 · stage: work · PLAN-1377 r2 · **T-03 开始（未完成）**。建立 `t03/preview/module-counts.json`：以 1375 `t04-01/prefreeze-dabf7/migration-v2.json` 的 821 Case / 3104 检查只读投影 23 个语言模块（每模块列 Case 数与 av/ac-direct/a2r 声明/跳过数），标明 `PREVIEW ONLY`，最终候选解冻后必须重取。建立 `t03/stdlib-ledger-gap.json`（SHA-256 `d84f20864778807c3e99a2d62668b09843147bdd614f87b6d53ad4a08ebff8a7`）：1063 原 spec JSON 仍未找回；保留 32 个显式 case 名与 4 份源文档哈希，按文档端数仅能推 115 格，而账本记 36 Case / 130 格（缺 4 Case / 15 格）；`T-03-sys` 文档还同时存在 7×4=28 与“27/27”矛盾。必须继续从原测试/1063/1269 账本重建，禁从实测结果回填；4 名缺失与端数矛盾在解决前不签 AC-02。已验证 1269 的 54 旧 VM 行与标准库 13 格不混入这 36/130。

2026-12-18 · stage: work · PLAN-1377 r2 · **T-03 原 spec 取证穷尽**。`t03/recovery-exhaustion.md`（SHA-256 `223b05e5dbbb0eaf063a218113e5cbf79bb245b3c11305d253dfca6884abc551`）记录：跟踪树/全历史/旧会话/Aunix 及旧计划快照/未引用 Git 对象均无 `core_math_972`、`T-02-core-asm`、`sys_file_rw_seek_973` 等原 spec 正文（仅归档摘要）；`git fsck --unreachable` 的 5,415 个悬空 blob 中过滤扫描 5,223 个 / 672,190,874 B，零命中。1063 交付提交 `0651509823` 只改 9 份 docs/spec，未跟踪过 spec JSON；旧分支/工作树均不存在。当前缺口保持 32 个显式名称 / 可推 115 格 vs 账本 36/130，待按 32 个可确认义务从原测试重建；4 个未知 Case（及系统桶 27/28 矛盾）不得猜测或由新实测回填。此轮未宣称 T-03 完成、无新构建/测试。

2026-12-18 · stage: work · PLAN-1377 r2 · **T-02 门禁补齐**。机器空闲时在 `2b9be23fde` clean worktree 运行 `cargo t infra-fixed --out D:/autostack/plan-artifacts/plan-1377/auto-lang/t02/infra-fixed-run01`：exit 0 / 总 15.270s / driver 12.062s，`PASS: infra-fixed`，`gate_passed=true`，1 invocation、**executed=133**、excluded=[]、stderr 0B；结果 `results.json` SHA-256 `ae057cd5a26c53076f18307fdcd2e30d7aea0d1bf7761077888f048eefa2abf3`、source_state `70a01cf9…70c`。T-02 的旧 handoff（`9e1af19e…259e`）已补入该门禁并重生成 `t02/handoff.json` SHA-256 `7db458c3a3d9f202fe8ec6d1b451e4acd4e09e277b7105611f0bdc2332b948d5`；旧值仅历史，读最新文件。T-03 最新候选预览见下。

2026-12-18 · stage: work · PLAN-1377 r2 · **T-03 候选输入更新（未签收候选）**。PLAN-1375 `candidate-final` 的 `candidate_commit=9dc0f8c6756dd14bc13de62d4cf662f3c20bcdbf` 已含 T-02 提交 `2b9be23fde`（`git merge-base --is-ancestor` exit 0，两文件在候选与 T-02 间无差异）；候选审计 821 Case / 3104 检查，views AV 753 / AC RUN636+SKIP117 / A2R670 / A2PY668+SKIP2 / Gen1 29，suite SHA `9390697…`。只读生成 `t03/preview/module-counts-candidate-final.json` SHA-256 `df96d0edfa7b1b90702aeb26416133ade5dd485ad81d0e4c955f2f1025b17265`，与 prefreeze 逐模块计数一致；明确写 `UNSIGNED candidate-final from PLAN-1375`，待 1375 T-04/T-05 签收后再作最终 T-03 冻结，绝不提前宣称采用。

2026-12-18 · stage: work · PLAN-1377 r2 · **T-03 语言分批投影预核通过（候选未签收）**。`t03/build_language_batches.py` 从 1375 `candidate-final` 的 `migration-v2.json` 生成 `t03/language-batches-candidate-final.json`，SHA-256 `0cbd89ed2f251909c3389ca91cb56b517f19534108f615558a5ab4358c1a4a4f`：12 批覆盖 23 模块 / 821 Case / **2174 声明语言后端行**（av 753、ac-direct 751、a2r 670；总清单 3104 含 a2py/gen1/VM 等非本案三端）；批内行键无重复、并集与候选声明全集相等、模块并集相等，15_generics 按 Case ID 40/40/40 拆分且互斥并集=120。批行数：228/207/189/204/171/251/178/120/195/120/120/191（RUN/SKIP 逐批在文件）。另记录未声明格：av 68、ac-direct 70、a2r 151（各模块/case 名在 coverage），这些格原样保留、不算通过。候选 `.views` 与 migration check-id 的行数差 2（ac 753 vs direct751、gen1 29 vs check-id28）已由 `t04-00/candidate_audit.py` 证实是 recipe 前缀统计，不是漏登记；本案以 (case,check) migration 行键为准。候选仍标 UNSIGNED，待 1375 签收后重取。

2026-12-18 · stage: work · PLAN-1377 r2 · **T-03 标准库重建第一例（1/32，非冻结）**。从 `crates/av/tests/cases/stdlib_asm_972.rs` 原 `CONV_MAIN` 原样生成 `t03/stdlib-reconstructed-draft.json`（SHA-256 `69e7198e9a619f0ff9acf304ba86ef453d14c3068170701246e3ecf057377c85`）：Case `core_conv_972` / bucket `T-02-core-asm` / mode `aggregates` / entry `main` / caps [] / backends `av,a2r,a2py` / expect `value=420743438`。源 1865 B / SHA-256 `5788010ee64e00d8a7bc9fbb629d582a0ced39a04713f8d014e5ab7a9a337307`，原断言来自该 rust 文件第 795 行；同目录 `stdlib-reconstructed-draft.meta.json` SHA-256 `5bb58200010f8f01c3c37376942ec81dad002e1c9f88c273a542c322c412da1c` 记录证据与“仅 1/32、4 个 ledger-only Case 仍缺”。用实际 `ace_linux_suite._judge_stdlib_expect` 验证：av 对 420743438 过/对 42 拒；a2r、a2py 对 stdout `value:420743438\n` 过/对 `value:42\n` 拒。完整 32 个已知 Case 与 4 个未知 Case 尚未重建，AC-02 未签；下一轮按各原始测试继续推导原源/原值，严禁从实测反填。

2026-12-18 · stage: work · PLAN-1377 r2 · **1375 work 签收 / T-03 输入刷新**。PLAN-1375 已 `execution_done`（T-04/T-05 pass）：最终候选 `9dc0f8c6756dd14bc13de62d4cf662f3c20bcdbf` 明确含 1377 T-02 早交 `2b9be23fde`；`candidate-audit.json` SHA-256 `4f7bd9b1…f91d`、`migration-v2.json` SHA-256 `060d403b…63ea`；候选人独立复审 T-06 尚未。T-03 投影据此刷新状态/哈希（旧值仅历史）：`t03/preview/module-counts-candidate-final.json` SHA-256 `bba2dfc8651145ed5b4b1521b7e51beeb3e72af018b6e4555346d1148c64a5fc`，`t03/language-batches-candidate-final.json` SHA-256 `a5f62a6d31d36d6c33744f382ff781bd2c7ddff3a7e00c7ffef4d398bab50358`，校验仍为 23 模块 / 821 Case / 2174 声明三端行 / 12 批、并集守恒且批内零重复。状态为 “PLAN-1375 work-stage accepted; independent T-06 review pending”，未称独立复审通过。

2026-12-18 · stage: work · PLAN-1377 r2 · **T-03 单例 /4 预览首败与候选2**。在 clean `2b9be23fde` 用 `--stdlib-spec t03/stdlib-reconstructed-draft.json` 生成 `t03/stdlib-draft1`（exit 0 / 646.694s，manifest SHA-256 `5dac41d5d3e60cf7895c06e9bd1c999327ed75a3dd57019ae302010ced06cd5c`，schema `/4`，21 文件 / 349,336,472 B，20 文件哈希全匹配，22 条准备命令全 exit 0）：**但 `stdlib-plan.json` 仅 2/3 ready**：av ready、a2py ready，**a2r error `a2x.unsupported-op: conversion U64 -> I32 is outside the frozen matrix`**（原 `CONV_MAIN` 含 parse_u64/from_u64）。因此 draft1 不能当完整 `core_conv_972` 证据，a2r 不能删端或改预期。生成 `t03/stdlib-reconstructed-draft2.json`（SHA-256 `8e1cbd44334aaf5600c123ec6b5cf7200cfbb7a2d0cd94c2af3b316109ad9396`）：同家族原测试 `FROM_INT_MAIN`，514 B / `3796b708…7d03`，原值 1111511；正在以新目录 `t03/stdlib-draft2` 和缓存 release 工具重做 /4 预览。T-03 仍未完成、AC-02 未签。

2026-12-18 · stage: work · PLAN-1377 r2 · **T-03 单例重建验证 PASS（仅 core_conv_972；T-03 全量未完成）**。`t03/stdlib-draft2` `/4` 预览：exit 0 / 273.083s，manifest SHA-256 `d6811f641ac851bb67a80f436a45300e23b442b9df7da5855c9a96183048e1f5`，21 文件 / 22 on-disk / 355,479,364 B，schema `/4`，`stdlib-summary total_rows=3, ready_rows=3,error_rows=0`；全部文件哈希匹配，命令全 exit0。共 3/3 ready：av，a2r→`stdlib/core_conv_972-a2r.elf`，a2py→`stdlib/core_conv_972-a2py/a2x_main.py`。传至 Aunix `.../stdlib-draft2` 后 manifest 摘要相同；`--stage stdlib` exit0 / 0.581s（suite wall 0.354s），**core_conv_972 3/3 PASS**（av/a2r/a2py 全 exit0，源 SHA `3796b708…7d03`，`work_leftovers=[]`），本地收据 `t03/target-draft2/result.json` SHA-256 `1980c357ea8b976b7643551ed2a649e25a4d8e9693d07ce0d788397f70c17caa`。`t03/stdlib-reconstructed-draft2.meta.json` 已记 validated single case，SHA-256 `5c934865f6bb2a759c493065f62fe45d4ce05abdf0a6362776d7861773b0ddb3`。**仅 1/32 命名 Case**；draft1 首败仍保留（a2r U64→I32），draft2 用原 `FROM_INT_MAIN` 避开该路径并保留 1111511 原值。其余 31 个命名 Case、4 个 ledger-only Case 未重建，AC-02/T-04 未签。

2026-12-18 · stage: work · PLAN-1377 r2 · **T-03 标准库受阻（待标准库负责人裁定）**。`t03/blocker.md`（SHA-256 `7c52c29ed1da6f4826ba59c7f6be9b8b282e2391f27a2bb8ffdef972f74bc139`）记录：原 36/130 SpecDoc 不可恢复（32 名 / 115 格，另有 sys 27 vs 28 矛盾）；从保留测试重建时，`core_conv_972` 的 AV `CONV_MAIN` 在 A2R 失败 `a2x.unsupported-op: conversion U64 -> I32 is outside the frozen matrix`（更小 `FROM_INT_MAIN` 虽 3/3 PASS 却只覆盖 from_int，不能缩减 parse_u64 义务），`core_math_972` 的原始 i64 自检源在 AC-direct 失败 `mn.unsupported.type: ... I64 ... not supported`（但 ledger 的例外说明只点名 core_conv_972）。这使“按源测试重建”无法确定原端覆盖和 4 个缺项。待负责人给出原 SpecDoc/不可变副本，或裁定 4 个缺失 Case/15 格、sys 27/28，以及 conv/math 的端覆盖与可接受的义务重建范围。`t03/stdlib-reconstructed-draft3.json` SHA-256 `22e47575e409e293e28ed68dda683994460034096098a43e69647ce72314dc25` / meta `a0437c03…66c0` 保留 AC 首败。未从实测回填预期；T-03/AC-02 未签。goal 按策略置 blocked，T-02 与语言投影成果保留。

2026-12-18 · stage: new · PLAN-1377 **r3** · outcome: pass（用户裁定后重新执行）· next: work / T-03。用户针对原 1063 SpecDoc 丢失明确授权：“找不到原始版本了，是否可以跳过它，或者根据代码重新生成相关文档?” 本修订据此将“找回旧 36/130 并精确复现”移出验收硬前提，保留其为历史账本参考；T-03 从当前受跟踪标准库源码、原测试断言与 prep/judge schema 生成新的可复现 `/4` 验收集和生成脚本，并同步改写相应规范文档（明确旧历史缺失与新基线，不改写旧收据）。不跳过标准库验证；当前代码不支持的后端计具名边界/SKIP 而非 PASS，独立预期不得由实测反填。已完成 T-01/T-02、infra-fixed、1375 签收输入投影与 `core_conv_972` 单例重验继续有效；受影响的是 T-03 标准库分母和文档口径，T-04～07 继续待办。

2026-12-18 · stage: work · PLAN-1377 r3 · **T-03 新基线 stdlib 第二个 Case（probe ready）**。按用户裁定从当前代码生成 `t03/stdlib-reconstructed-draft4.json`（SHA-256 `bbd14fde47ae381ec14fc4e59e8da50ccc229a6a7c0957a4931b95a7f7179f21`，meta SHA-256 `77abb634254ba5d76c1a9fa07bc0c40a1434174dd24d1ed981f794cc8537d915`）：`core_math_i32`，源码仅调 `std.math.square(7)==49`、`cube(3)==27` 并返回0，独立预期由公开算术合同给出，四端先全试。快速 probe 发现 AC-direct `mn.unsupported.type: ... I64 ... not supported`（整个 std.math 模块公开 i64 声明）；按当前代码能力将声明端限定 `av/a2r/a2py`，再 probe 三端 ready（探针矩阵在 meta）。这是新基线 Case，不冒充旧 `core_math_972` 的 i64 覆盖，AC-direct 保留具名能力边界，不计 PASS。完整 /4 与 Aunix 运行待后续。旧 `core_math_972` draft3 AC 首败仍保留。

2026-12-18 · stage: work · PLAN-1377 r3 · **T-03 新基线 stdlib 第三个 Case（probe ready）**。`t03/stdlib-reconstructed-draft5.json`（SHA-256 `4f57cea6f8a18f1153a85fb13fbd96b2db50da651b84d5646eebce52ea1bce75`，meta SHA-256 `87e22997dc58c27b5a69aeb45082dd9cd227d651809b094e4b87c5b90d0f42f2`）：`core_text_i32` 从原 `TEXT_MAIN` 全断言链构造自检，仅把 `code == 83343165` 时 return 0 否则1，源 998 B / SHA-256 `318deecabb2af1e60bfc58821a3a6341333dd061525e142a09f527f45b09fa61`。先全四端 probe：av/a2r/a2py ready，AC-direct 报 `mn.unsupported.type: closures native type Char is not supported`；按当前代码将声明端限定 av/a2r/a2py 后三端 probe ready（探针矩阵在 meta）。这又是旧 ledger 口径外的真实能力边界（旧说仅 conv 排除 AC），已具名记录、不计 AC PASS。完整 /4 组合预览随后。

2026-12-18 · stage: work · PLAN-1377 r3 · **T-03 新基线候选（3 Case / 9 行）**。合并已验证/探针 ready 的 3 个新基线 Case：`core_conv_972`（原 `FROM_INT_MAIN`，av/a2r/a2py）、`core_math_i32`（std.math square/cube，av/a2r/a2py）、`core_text_i32`（原 TEXT_MAIN 全断言自检，av/a2r/a2py）。`t03/stdlib-new-baseline.json` SHA-256 `1d8f0f675183130047be89cffdb67e917635912e5095bb36f4dd8b40283f9a35`，meta SHA-256 `10edc82d38e9cc856fb98e136b6d14ea25448360bfe77480a640b17f1dc15068`，共 9 个声明行。3 个 Case 分别在前轮完整 /4（core_conv）和快速 prep probe（另外两个）验证；当前 PLAN-1376 `cargo t ace-abi` 占用全机，未启动这一组合的完整 `/4`/Aunix 复验，保留为待办。AC-direct 对后两个模块的能力边界具名（I64/Char unsupported），旧 ledger 仅 conv 例外的口径不覆盖当前代码实测，按 r3 以代码为准。

2026-12-18 · stage: work · PLAN-1377 r3 · **T-03 新基线文件 Case（四端 probe ready）**。`t03/stdlib-reconstructed-draft6.json`（SHA-256 `d55c6cd3a800f9a7611387fa7c322fcf3ab9b7d290244b2c8a1e7fb46362f180`，meta SHA-256 `fcad70022fd7a0f3bb4b8acccf9a16c3b1f308674e35e25e21bb58b74e79566d`）：`core_file_ops` 从原 `stdlib_sys_973.rs::sys973_dirs_and_replace` 成功链构造，使用 suite 的独立 `cell_work` 相对目录并显式建/删父目录，增加缺父目录写失败/无文件的负控，成功 exit0、失败返回1..14；源 1074 B / SHA-256 `69f46b41b53b9fde3d403b5f56c8e844d08455ea795d47b9f81238081131e2e2`。首 probe 因 `caps=[]` 被 AC-direct 拒（`mn.unsupported.host.unauthorized: platform.file.path is not granted`）；补齐原测试 `sys_grants` 的 11 个原能力后，av/ac-direct/a2r/a2py probe 全部 ready。已刷新新基线候选 `t03/stdlib-new-baseline.json` 4 Case / 13 声明行，SHA-256 `0be76858cf19bb9523ba141eab616ccdffe6b7e007d7cb275a69ee83542ac76c`，meta SHA-256 `3c4e63c283856ef77c57e1000109e0eacf5f417fd00f71762c6c7b9cd2d2c2be`。当前 PLAN-1376 的 `cargo t ace-native ace-a2x ...` 占用，组合 `/4` 与 Aunix 验证待机器空窗。

2026-12-18 · stage: work · PLAN-1377 r3 · **T-03 数据面 JSON probe 未就绪（不纳入新基线）**。从原 `json_975.rs::json975_encode_family_inline` 的断言链构造 `core_json_encode`（成功0），保留原预期，尝试了三种原/新 profile，均未得到可四端声明：① `mode=sys` + `use std.json.*`：仅 av ready，AC/A2R/A2PY `app::main: source.unsupported fn is not part of this source profile`；② `mode=auto-std`：av ready，AC `mn.unsupported.adapter: lower.method ...`，A2R `a2x.internal: fragment for t3_stdm4_json_JsonValue_kind missing after lowering`，A2PY `JsonValue_kind is not a free function`；③ `mode=aggregates` + 原内联 `json.at`（原 main 原断言）：av ready，AC/A2R/A2PY `app::main: source.syntax expected 'in' after the 'for' binding, found '<'`（当前 `json.at` 含旧式 `for i < n`）。这三组 probe 的源/结果保留在 `t03/stdlib-reconstructed-draft7*.json` 与 `t03/probe-json-encode*`，不冒充 PASS/能力边界已闭合；新基线当前仍是 4 Case / 13 行，V-04 的数据面尚未覆盖，需后续按当前语言/代码重写承担义务或具名记未完成边界。

2026-12-18 · stage: work · PLAN-1377 r3 · **T-03 新基线回环 HTTP Case（四端 probe ready）**。`t03/stdlib-reconstructed-draft8.json`（SHA-256 `a1c48e3c831b724092dcf725ce05d6c754fb501f450d15febc1c2c5a23ca8677`，meta SHA-256 `7a2daad98726df53557b9761bc355564a7ba2709a2ede1f8d138db81a5b21929`）：`net_http_loopback`，bucket T-04-net，mode sys，声明 av/ac-direct/a2r/a2py；源 SHA-256 `292c8c9e548ea8ebaafcb3cf2bc36cb379e743fe4e83ebe4eaa0364f8c60f89c` 使用 `std.env.get("AUTO_TEST_PORT")`、`std.httpclient` GET、3000ms req timeout、`http_body_read_text`、`http_body_close`；caps 取原 `httpclient_1184.rs::full_grants` 16 项（含 net connect/write/read/close 与 env）；`peer={"kind":"http_canned","body":"hello","status":"200 OK"}`，独立预期 body hello / exit0，失败10/11/12。四端 prep probe 全部 ready（尚未运行，连接 abort/回收仍待 Aunix）。统一新基线刷新为 5 Case / 17 声明行：`t03/stdlib-new-baseline.json` SHA-256 `3330d57eba815e87106ff1205dabd3b2107b3561d4871ef7d54b41c3d0b6ca65`，meta SHA-256 `0fa8af875348dd1b5d2b5595e28a8535e71ba6e5e2ebe1dfc3f5dfe586379038`。数据面 JSON 仍未纳入（三种 profile 失败记录在前条），不得称全库覆盖已闭。

2026-12-18 · stage: work · PLAN-1377 r3 · **T-03 规范说明草稿**。`t03/new-stdlib-baseline.md`（SHA-256 `1dcf8bd1c3437adc9441a7096677b4f15c93b447b10ac79c233e0c3143c3566b`）记录新基线方法、5 Case / 17 行的来源/独立 oracle、AC I64/Char 边界、JSON 数据面未纳入、旧 1063 32名/115格与36/130缺口、1269 54旧VM不混入，以及待验证后向 `docs/specs/stdlib/design/linux-validation.md` 追加修订说明。仍为草稿，待 `stdlib-baseline1` 实跑后更新。后台等待器 `pwsh-8c6423a0d2f84b47` 仍运行，尚未创建 `stdlib-baseline1`。

2026-12-18 · stage: work · PLAN-1377 r3 · **T-03 pass（r3 新基线口径）**。① 语言：`t03/language-batches-candidate-final.json`（`a5f62a6d…0358`）12 批 / 23 模块 / 821 Case / 2174 声明三端行，并集守恒、零重复、15_generics 40/40/40 拆并于120，未声明格保留；1375 `execution_done` T-04/T-05 已 work 签收，独立复审未做。② 标准库：`t03/build_new_stdlib_baseline.py`（SHA-256 `4f1319e9e04c2f2242bce7876450113d7d918e4d6ad7921e1b10f7585d5d94b3`）重建 `t03/stdlib-new-baseline.json`（`3330d57e…ca65`，meta `0fa8af87…9038`，5 Case / 17 行，所有源/预期依据与哈希、AC I64/Char 与 JSON 未纳入边界在 `t03/new-stdlib-baseline.md`）。`stdlib-draft1` 的 a2r U64→I32 首败保留；`draft2` FROM_INT 单例 3/3 PASS；随后五 Case 统一 `/4` `stdlib-baseline1` exit0/295.186s、manifest `001e3fe2…5f7b`、43 清单文件/389,019,394 B、17/17 ready、命令全0；Aunix `stdlib-baseline1-result` exit0/4.165s、suite wall3.941s、**17/17 PASS**, 0 FAIL, `work_leftovers=[]`（含 core_conv_972、core_math_i32、core_text_i32、core_file_ops、net_http_loopback；peer 与文件负控均在内），收据 `t03/target-baseline1/result.json` SHA-256 `e94b94114a4ea7d1112d7b797f3a01188893bc023d76b7c8718b246757df703a`。规范草稿 `t03/new-stdlib-baseline.md` 更新为 VALIDATED（SHA-256 `2a42da76fc626a0c59ac3cd830ede988206efcbb8166f78b205d15cd54cc1282`），待 T-05/merge 写入 canonical Spec。旧1063 36/130与4未知不要求精确还原（用户已裁定）；JSON/CSV等未闭合仍不作为 PASS。T-04全量冻结/负控/复查待办。

2026-12-18 · stage: work · PLAN-1377 r3 · **T-04 开始：工作树切到最终候选**。核对 `2b9be23fde` 是 1375 最终候选 `9dc0f8c6756dd14bc13de62d4cf662f3c20bcdbf` 的祖先，随后在 clean `plan-1377-dev` 上 `git merge --ff-only 9dc0f8c675…` 成功，HEAD=9dc0f8c675。新增自 1375 的 `ac_gen1` 分类修正及计划文档；T-02 的 `scripts/prepare_ace_linux.py` / `scripts/test_fixed_groups.py` 与该提交无差异。T-03 在 2b9 的证据保留为前序；T-04 现从 9dc0 最终候选重新冻结语言 12 批、stdlib 新基线 5 Case /17 行并执行目标阶段和副本负控。T-04 尚未完成。

2026-12-18 · stage: work · PLAN-1377 r3 · **T-04 lang-01 冻结/传输/实跑**。在 `9dc0f8c675` clean 树用 `run_language_batch.ps1 -Name lang-01` 生成 `t04/lang-01`：exit0/129.109s，manifest SHA-256 `73d7156d09332ee70d70cb93c031733bce5ddfc4ed8a5524c08e2a7b851a79da`，`/3`，128 文件清单 / 853,941,189 B，228 声明行 = 76 av+76 ac-direct+76 a2r，RUN227/SKIP1；prepared ready112/native_worker76/diagnosed38/build_error1/skipped1。19 条准备子命令 exit2 均为预期诊断/负例编译路径的原始记录，父命令 exit0 不单独计 PASS。传至 Aunix 同摘要，`--stage language` exit **1** / 6.198s（suite wall 5.970s），`work_leftovers=[]`，**225 PASS / 2 FAIL / 1 SKIP**：FAIL① `lang.02_basics_200_entry_missing`/av：expected stage verify code lower/actual stage lower（只报 stage mismatch）；② `av.parity.1079.overflow-is-not-wrap`/ac-direct：expected run/mn.trap.add-overflow，actual typecheck/mn.unsupported.adapter（原准备行已 diagnosed lower.domain scalar-i32-draft）；SKIP 是原 `av.parity.1122.legacy-global` ac-direct 的 D-1144-C1，不充 PASS。失败原样保留待 T-05 与 Windows/1375 口径对账，不修改预期。其余 11 批已由后台顺序驱动 `pwsh-a1faab573db94074` 启动，各批独立目录/独立收据，遇占用/准备失败即停。T-04 未完成。

2026-12-18 · stage: work · PLAN-1377 r3 · **T-04 lang-02/03/04 冻结与实跑**。`lang-02`（04_text/05_calls/06_functions）：prepare exit0/118.049s，manifest `3d356bb2422cac4b87db0382939a51ca893943ffc41b8804002d08862f2b052c`，/3，207 行；Aunix language exit **1**/5.775s，suite wall5.558s，**203 PASS / 4 FAIL / 0 SKIP**，`work_leftovers=[]`。4 个 FAIL 全为 ac-direct：`av.parity.1363.closure-borrow-sync` build_error `mn.unsupported.capture`（StrView）；`av.parity.1363.closure-shared-writer-reader` 与 `av.parity.1363.closure-shared-bool-toggle` build_error `mn.unsupported.capture`（Shared）；`av.parity.1362.entry-script-coexists-main` exit mismatch expected42 actual7。原结果保留，待 T-05 对账。`lang-03`（07_collections）：prepare exit0/118.738s，manifest `c077954aced0264e7e2203ed74e2a0e8c1c8fb510d7382a9d6c9862476e053b0`，Aunix language exit0/5.491s，suite wall5.267s，**189/189 PASS**，0 FAIL/SKIP，leftovers[]。`lang-04`（08_types/13_errors）：prepare exit0/132.444s，manifest `186b3b33b68c4a3649a65b213a48f04315a0609c44e4abbc2548bd019b401843`，Aunix language exit0/5.399s，suite wall5.176s，**204/204 PASS**，0 FAIL/SKIP，leftovers[]。各批均从 9dc0 候选 clean 树输出独立 `t04/lang-XX`，传输 SHA 一致；本地顺序驱动继续 `lang-05`。T-04 未完成。

2026-12-18 · stage: work · PLAN-1377 r3 · **T-04 lang-05/06 冻结与实跑**。`lang-05`（09_patterns/10_dynamic）：prepare exit0/123.860s，manifest `2c8e7a4f913529a18ec344c72bbfb186da976f9fa5d22b99743e69d238349588`，171 行；Aunix language exit0/4.733s，suite wall4.420s，**167 PASS / 0 FAIL / 4 SKIP**，leftovers[]；4 SKIP 为原 D-1144-01/C1 `mn.admit.runtime-value` collection value/layout 具名缺口。`lang-06`（11_modules/12_ownership）：prepare exit0/132.809s，manifest `b5f764f85600397ed952868706af78e702adc26a81860ebcb687a1a1b10e0a05`，251 行；Aunix language exit0/8.798s，suite wall8.573s，**237 PASS / 0 FAIL / 14 SKIP**，leftovers[]；14 SKIP 均为原 D-1144-01/C1 frontend/native gaps（nested-fn capture、parser/place 等），不计 PASS。每批 SHA 匹配、独立目录。本地驱动继续 `lang-07`；T-04 未结束。

2026-12-18 · stage: work · PLAN-1377 r3 · **T-04 lang-07/08**。`lang-07`（14_generators/16_comptime/19_ffi）：prepare exit0/183.916s，manifest `2bb7e3a0c50aa477f305e75997183e778dfb7ef2b4c7e6d0c6cf11ae9a9d8542`，178 行；Aunix language exit0/5.363s，suite wall5.136s，**176 PASS / 0 FAIL / 2 SKIP**，leftovers[]；两 SKIP 是 D-1144-01/C1 原具名缺口。`lang-08`（15_generics part1，40 Case）：prepare exit0/113.964s，manifest `6d45130dee3c457bab47f904380644bebdcef610d263f77b49f01805d5d3eccc`，120 行；Aunix language exit **1**/3.437s，suite wall3.211s，**118 PASS / 1 FAIL / 1 SKIP**，leftovers[]；FAIL 为 `av.parity.1168.closure-shared-capture-counts`/ac-direct build_error `mn.unsupported.capture`（Shared captures outside native closure domain）；SKIP 为 `av.parity.1088.dispatch-borrowed-implementation`/ac-direct 原 D-1144-01 runtime-value 缺口。本地驱动曾在 lang-09 入口因机器占用 exit75 未创建目录；资产/记录均已保留。占用清空后已重启 `lang-09`～`lang-12` 顺序驱动 `pwsh-49fb312753674271`。T-04 未完成。

2026-12-18 · stage: work · PLAN-1377 r3 · **T-04 lang-09/10**。`lang-09`（17_async/18_metadata）：prepare exit0/131.425s，manifest `80b15aef922348a54104cbffb6902ba7341c68b610d5c7a346987c4916e917da`，195 行；Aunix language exit0/6.236s，suite wall5.932s，**172 PASS / 0 FAIL / 23 SKIP**，leftovers[]；23 SKIP 为原 D-1144-01/C1 的 native scheduler/actor/async lower/sched-value 具名缺口，不计 PASS。`lang-10`（15_generics part2，40 Case）：prepare exit0/117.288s，manifest `529a4d425539b9c4da26f63e0f87f47a369a873eaf0798660e038284ceef67eb`，120 行；Aunix language exit0/3.386s，suite wall3.160s，**120/120 PASS**，0 FAIL/SKIP，leftovers[]。`lang-11` 首次被占用 exit75 未创建，空闲后已重启 `lang-11`～`lang-12` 顺序驱动 `pwsh-18025a304c5f44c7`。T-04 未完成。

2026-12-18 · stage: work · PLAN-1377 r3 · **T-04 语言 12 批完成冻结与 Aunix 实跑（结果含 FAIL）**。`lang-11` prepare exit0/115.007s manifest `35565d48a9fd4c3c448d4bf062495b70d9a20777aafa4f7e5ca01dd818101a3a`；Aunix language exit0/3.497s，120 行 119 PASS/1 SKIP，leftovers[]。`lang-12` prepare exit0/173.322s manifest `1d99482cee546a90ebdce80d12e33be2d4b01d1d630842443dc106bb56e36ffe`；Aunix language exit **1**/22.982s，suite wall22.744s，191 行 **62 PASS / 60 FAIL / 69 SKIP**，leftovers[]；60 FAIL 为 Python 运行时环境/执行错误（缺 numpy/torch 的 ModuleNotFoundError、多例 av-worker 退出 -11、PyException SystemError null argument、若干错误 kind/输出差异），属真实失败不进 PASS。12 批合计（与 12 个 prepared manifest 逐一对应）：**2174 行 = 1992 PASS / 67 FAIL / 115 SKIP**；FAIL 集中于 lang-01 2、lang-02 4、lang-08 1、lang-12 60；其余 8 批 0 FAIL；全部 `work_leftovers=[]`。各批 `/3` manifest SHA 见 `t04/lang-*.result.json`、目标收据在 `t04/target-language-lang-*/language.stdout.txt`。未修改任何原始预期/金样，FAIL 原样交 T-05 对账/分类；T-04 的最终候选公共 hello/repl/discover/tests 与副本负控仍待。

2026-12-18 · stage: work · PLAN-1377 r3 · **T-04 最终候选公共阶段 PASS**。复用已传输且 manifest 对得上的 `t04/lang-01`（/3，bundle SHA `73d7156d…a79da`），在 Aunix 依次运行全新输出：`hello` exit0/1.092s、suite0.736s、4/4 路由 PASS（av/ac/a2r/a2c）；`repl` exit0/0.914s、suite0.691s、2/2 PASS；`discover` exit0/0.667s、suite0.449s、11 条；`tests` exit0/4.138s、suite3.929s、**11/11 PASS**；四阶段 `work_leftovers=[]`。收据在 `t04/lang-01-common/`。这是对最终候选 `9dc0f8c675` 的公共阶段证据，不借用 2b9 的 pilot 结果。标准库 `/4` 需在 9dc 上重新冻结，T-04 未完成。

2026-12-18 · stage: work · PLAN-1377 r3 · **T-04 pass（V-02～05、AC-01～03；含一处准入修复）**。最终候选 9dc 的公共阶段：hello4/4、repl2/2、discover11、tests11/11、四阶段 leftovers[]。语言 12 批 `/3` 全部 prepared+传输+Aunix language：总量 2174 行 = 1992 PASS / 67 FAIL / 115 SKIP，全部 leftovers[]（FAIL 逐项保存待 T-05）。标准库 `t04/stdlib-final` 在 9dc clean 树用 r3 新基线重建：prepare exit0/316.104s manifest `32907873f7564d1e1c645cfc7c3300d98f1e3be7b9b3614e3102a41caf3d3502`，17/17 ready，43 文件/389,019,081 B；Aunix `stdlib-final-result` exit0/3.537s、suite wall3.314s、**17/17 PASS**, 0 FAIL，leftovers[]；收据 `t04/target-stdlib-final/result.json` SHA-256 `e8df55ebbee0c8dc34d7d718c5ccb85ab5028d3c515b1021a9653355c6ba94fb`。**副本负控**：①语言 `lang-01` 四类：删行→exit2 grid mismatch、改 source_sha→exit2 source SHA drift、坏 ELF→exit2 not ELF、改预期（manifest 内部一致）→exit1 真运行 FAIL expected15 actual14；收据 `negative-language-controls.json` SHA-256 `9b45194bc9c7f87bd0829d668bef7ee96223bf3437291873f2db49728393bc55`。②标准库原 suite 首败：删一行并刷新 manifest 文件摘要后被 **错误接受** exit0/16 PASS；改源摘要 exit2、坏 ELF exit2、改预期→exit1 真实 FAIL；首败收据 `negative-stdlib-controls.json` SHA-256 `08b36435a86dd0e15fe60460b7f1fa262305c46633cdbce965fcbc3fcca0aae7`。修复：`scripts/ace_linux_suite.py::admit_stdlib_plan` 增 manifest stdlib summary 的 total/ready/error 计数及 row `(id,backend)` 唯一性校验；`scripts/tests/test_fixed_groups.py` 补相应负控（5 tests 0.118s PASS）。提交 `12b0d32d6128e77fc8a72d7fa91de1e137d0e555`；完整 `cargo t infra-fixed --out t04/infra-fixed-fix01` exit0/16.337s **executed 134/134 PASS excluded[]**。固定 suite 放入保留 stdlib-final 副本后复验：正控 exit0 17/17 PASS、删行 exit2 `stdlib plan row count 16 does not match prepared total_rows 17` 且无输出、原 bundle manifest 未变；`recheck-stdlib-fixed.json` SHA-256 `54c1a492d687ac9e675e0b78796a3327b5cabe837369645ad669150e184b184d`。T-04 完成；当前 HEAD 为修复提交 12b0d32d61（9dc 为父候选），T-05 同版复验需利用该状态并记录受影响证据。

2026-12-18 · stage: work · PLAN-1377 r3 · **T-05 对账/文档/交接进展（未完成，等 1378 接收）**。`t05/language-reconciliation.json` SHA-256 `3ae324fc65a673c773a72c6a1893ba3e2c89f37d410a335197534073475c04d3`：2174 行逐端 av 753(692P/61F)、ac-direct 751(630P/6F/115S)、a2r 670(670P/0F)；115 SKIP 由 AC-SCOPE-PYTHON 67、D-1144-01 36、D-1144-C1 12；67 FAIL 集中 20_script/av60、06_functions/ac-direct4、02_basics/av1、03_numbers/ac-direct1、15_generics/ac-direct1；按 outcome 无输出34/diag21/success7/build_error4/diagnosed1，全列在 JSON，不充 PASS。`t05/report.md` SHA-256 `26e5d932123dfc149ce5c3ae916e9c173f7ebd56b46876d69904a6ce87db8b04` 记录准入漏洞修复与复验、完整对账和未决。`t05/handoff-to-1378.json` SHA-256 `7e086aee0a6bcb4ef2a5466abdcf108248334e9cf1e616ec3bcbb631253a2714` 汇总候选9dc/修复12b、工具哈希、1078/1085 在最终候选 language 全投影的 PASS 结果（14/42 三端）、x86 pilot/final 与 Aunix 目标收据和材料路径。正式文档已追加：`docs/specs/stdlib/design/linux-validation.md` §4 r3 新基线（SHA-256 `d48986d4987ee5c8f51a08a70256efd9d947af8ee97764b70e32893e1ac087e1`），`docs/specs/auto-test-case/ace-linux-suite.md` § admission r3 修订（SHA-256 `c7dcda709dd75ee5ea07be700293063ff7cae5964c9fd1f82ad27e6b9835b447`），旧 W5 收据未改。**未完成**：PLAN-1378 仍 drafting/current_step0，没有 1378 实际接收 x86 制备与 Aunix 记录，AC-06 接收待证；67 FAIL 未派回 owner。T-05 复选框未勾、T-06 未开始。

2026-12-18 · stage: work · PLAN-1377 r3 · **T-05 V-06 通用样本与错误架构控制补齐**。最终候选 9dc 的完整 language 投影（t04 12 批结果）中两个通用样本均三端 PASS：1078 av value14 / ac-direct exit14 / a2r exit0 stdout value:14；1085 av value42 / ac-direct exit42 / a2r exit0 stdout value:42，与 T-01 handoff 源/预期一致。错误架构副本控制：将 `t04/stdlib-final` 副本的 `stdlib/core_file_ops-ac.elf` e_machine 从 62(x86-64) 改 183(AArch64)并刷新 manifest：suite exit2、无输出、`wrong ELF x86-64 type/machine: core_file_ops-ac.elf`，原 stdlib-final manifest SHA 未变；收据 `t05/v06-wrong-arch-result.json` SHA-256 `a0ed48c11d6bee17f585a7ba0f061d72bc29af334043092eecc673cf055eb3ef`。`t05/report.md` 更新为 SHA-256 `3bdc250976862fb4727a408a15ed17433ef1ab0e3ccb60b68cffea5981de2`（旧 `26e5d932…8b04` 被取代）；`t05/handoff-to-1378.json`（`7e086aee…2714`）提供同版 final-candidate 文件。**仍未完成**：PLAN-1378 还 drafting，无法记其接收 x86 制备与 Aunix 记录；AC-06 接收待证，T-05 不勾，T-06 未开始。正式 docs 更新 hash 上条。

2026-12-18 · stage: work · PLAN-1377 r3 · **T-05 本地交付 pass；1378 接收仍待外部**。已交：`t05/language-reconciliation.json`(3ae324fc…) 逐端对账、`t05/report.md`(3bdc2509…) 汇总/材料去向、`t05/handoff-to-1378.json`(7e086aee…) 同版记录，正式规范已更新（`docs/specs/stdlib/design/linux-validation.md` §4 r3 新基线 + `docs/specs/auto-test-case/ace-linux-suite.md` admission 修订，旧 W5 不改）。V-06：最终候选 1078/1085 三端 PASS；错误架构 e_machine 183 ELF 在启动前 exit2 无 output，收据 a0ed48c1…。T-04 的 stdlib admission 漏洞修复在 12b0d32d61，修复后 infra-fixed 134/134 且正控/删行复验通过。**外部未签**：PLAN-1378 仍 drafting/current_step0，未记录接收 x86/Aunix；此点交 T-06/review 与 §10 持续可见，不冒作 1378 已接收。67 language FAIL 已列，未改预期。

2026-12-18 · stage: review · PLAN-1377 r3 · **T-06 独立复审 verdict: needs_fix**。独立上下文 reviewer `reviewer-1377` 在 `reviewed_commit=12b0d32d6128e77fc8a72d7fa91de1e137d0e555`（clean plan-1377-dev）审阅；正式复审 `docs/reviews/plan-1377.md` SHA-256 `41f57998dd3bd78aa24be559840c2b5751d10c281dc108a71e50a9ff087d5ede`。AC-01 PASS、AC-03 PASS、AC-04 PASS（未重跑 Aunix、未深查动态依赖为边界）、AC-06 技术 V-06 PASS 但 1378 接收未签；AC-05 待合并。**阻塞 F-1**：AC-02 的“已声明适用格逐项满足”未满足——2174 中 67 FAIL（av61/ac-direct6）；诚实记录不等于验收满足。**阻塞 F-2**：T-05 在其自身条件未满足时被勾选（1378 未接收，67 FAIL 回流/复验未做）。据此已重开 T-05 `[ ]`、current_step 回 4；修正 `ace-linux-suite.md` 摘要为真实 64位 `c7dcda709dd75ee5ea07be700293063ff7cae5964c9fd1f82ad27e6b9835b447`；`t05/report.md` 加 REVIEW CORRECTION，更新后 SHA-256 `833f67ee04f2dbd677915b9d044d1e6f0d32a1521ca0670d1cddcfacbfc359a7`（旧 3bdc 被取代），明确规范已更新/旧 meta 的 CANDIDATE 标签只是验证前历史。非阻塞 N-3 证据口径：**9dc 目标实跑 + 12b 受影响 admission 复验**，不称完整12b重跑。N-4：1375 `migration-v2.json` 已清理不可重生成；仅以 12 个 prepared plan 的 2174 unique keys/row_keys SHA/所选数验证投影，记证据限。下一步必须由用户/审批人决定 AC-02 是批准修订以接受真实 FAIL（不再称逐格满足）还是由 owner 修复/回流全部 67 FAIL；1378 接收亦待记。T-06 未勾，T-07 未开始；不以 67 FAIL 为 PASS。

2026-12-19 · stage: work · PLAN-1377 **r4** · outcome: AC-02 acceptance revision approved（用户选择“批准 r4 修订验收”）。frontmatter `plan_revision:4`, `updated_at:2026-12-19`；AC-02 由“已声明适用格逐项满足”改为“每个声明格实际执行且分类；真实 FAIL 具名留档并交 owner，不得算 PASS 或缩分母，不要求所有格 PASS”。这是验收措辞的明示修订，**不声称 67 FAIL 已修复或可计 PASS**。F-1 的契约阻塞按此修订解除；F-2 的 T-05 勾选仍复开。将 67 FAIL 全部归入 `t05/failure-routing.json`（SHA-256 `56cd6f360370fefccfea12d380c617bf2cebc176c8ca232fef2ccc9d34e04c90`）的 7 组并登入 `docs/plans/KNOWN-DEBT-AND-RISKS.md`：D-1377-01 Python缺依赖14、-02 Python worker崩溃/非终态33、-03 Python运行时/输出差异13、-04 ac-direct closure capture4、-05 ac-direct overflow trap1、-06 ac-direct entry共存1、-07 av entry-missing stage1；合计67全覆盖、owner均为待回签，关闭条件为修复/确认并原输入复验回签。PB 债务登记表前后 SHA-256 `b52e6a2bf2b163284bdac1ffe17db830ecc78f48e1750787a6aa29dd9062b55d`→`9e5a6524439ab0fe19755fb32c87a9505ff9183fabee57277d399e5463354ae8`。T-05 仍 `[ ]`：1378 接收未签且 FAIL 尚未得 owner 回签/复验，r4 不构成逐格通过；待再次独立复审核改后 AC-02/证据口径。

2026-12-19 · stage: review · PLAN-1377 **r4 independent re-review** · outcome: **needs_fix remains solely F-2**。同一独立 reviewer `reviewer-1377` 在 reviewed_commit=12b0d32d61 重审 r4（文档 `docs/reviews/plan-1377-r4.md` SHA-256 `dbf5a20eb4397b700c9c605ccde6e6b3cb8be14ebe68638e5ce8d4ba695eb93b`）。F-1 已由用户批准的 r4 AC-02 修订解除：67 FAIL 不改字典、保留分母；failure-routing 7 组 total_fail67/uncovered[] 且成员与 reconciliation 完全一致；D-1377-01..07 已入债务表，owner 角色/关闭条件齐。N-1..N-4 修复已确认；minor：10 条路由条目的 mismatch 显示缩写，但全量文本在 reconciliation，不影响身份/分类。**唯一剩余阻塞 F-2**：T-05 仍 `[ ]`，1378 仍 drafting/current_step0，没有实际接收；owner 回签与 T-05 的“回流并复验”也 OPEN。**next**：待对应 owner 回签/复验与 1378 实际接收记录，再重审；不得勾 T-05、不得 T-06 final pass、不得 merge。用户已更正此前“1378 已完成”为没有完成，本记录不将那句话当证据。

2026-12-19 · stage: new · PLAN-1377 r5 · outcome: pass · next: work（T-08，Phase B）。用户要求 67 个失败在 1377 内分阶段修复，不新增计划。修订前 r4 文件 SHA-256 `f5abd60ea4f61346c2ea4402eb57cff46d4b48c30fc5ca18fef4985efe2d1f88`。r5 合同见 §5.5～5.7、§6 V-07～14、§7 AC-07～10 和 §8。保留 r4 的 AC-02、T-01～04、历史复审及 F-2。当前 4/15，T-05、06、07 均未完成。此条只确认修订和静态核对，未执行修复或新增目标测试。

- 已核 `t05/language-reconciliation.json` SHA-256 `3ae324fc65a673c773a72c6a1893ba3e2c89f37d410a335197534073475c04d3` 和 `failure-routing.json` SHA-256 `56cd6f360370fefccfea12d380c617bf2cebc176c8ca232fef2ccc9d34e04c90`。67 个唯一键相等，12 个原计划有 2174 个不同的 case/backend 组合。按 §5.5 分批。尚无新增关闭项。
- 接收核对线索。`t05/handoff-to-1378.json` SHA-256 `7e086aee0a6bcb4ef2a5466abdcf108248334e9cf1e616ec3bcbb631253a2714`。1378 专树在 `12b0d32d61`，`D:/autostack/plan-artifacts/plan-1378/auto-lang/r1/prepare-context.json` 中 Zig、ELF linker 和两个脚本的摘要与交接单一致。`compare/manifest.json` SHA-256 `715116bf46b760d3e655a8d05cab7f2aae5378a5bcaebfd10bede14aad09827d` 与 `remote-evidence/check-language/result.json`（SHA-256 `bf717853eb42a6a18f6e7a77e0b59587f8962d30c0800f62f3c595a55b184dd5`）绑定，1078、1085 在 x86-64 的三端合计 6/6 PASS，未留工作残件。上述是已存在的实跑证据，1378 的正式接收须由对方记录，不据此宣布 1378 完成。
- 同步后的主线 `67ddc6ab8f` 含 Spark 增量，历史规范哈希只标识当时版本。合并阶段保留两端内容，核 `linux-validation.md` 中同号的 x86 与 ARM64 §4 及各自引用，更新最终文档身份。独立复审须绑定新的冻结提交，r4 复审不能替代 r5 最终结论。

2026-12-19 · stage: work · PLAN-1377 r5 · **T-08 pass（V-07/AC-10 基线，Phase B 起点）**。独立审计 `phase-b/T08/round01/baseline-audit.json` SHA-256 `d238ec1bc60241956d869e28cc4efe3c8bb128976022b68488f5320167174455`（脚本 `audit_baseline.py`, stdout/err exit0, errors[]）：12 批 2174 unique rows（av753/ac-direct751/a2r670），每批 (case,check) row_keys hash/模块/案例/端/RUN 2059-SKIP115 与 t03 相符，每批 manifest SHA 与 t04 result 相符且 manifest files[language-plan.json] 与其 sha 相符，manifest revision=9dc、schema/3；实际 target outcomes 1992 PASS/67 FAIL/115 SKIP。67 键：t05 reconciliation fails 67 == routing 7 组 `total_fail=67` unique 67，missing/extra=[]（D-1377-01..07 14/33/13/4/1/1/1 和67）。**选版**：master `8a3944214c7db1a4de9285e04d5321e23ca9d97a` 为父；旧 12b 部署 `12b0d32d61` 用 `git range-diff` 证实等价重放为 HEAD `6722cf16cf7393603b6e76478a0f82a606f4f8a6`，diff master..HEAD 只 2 文件（scripts/ace_linux_suite.py +19 与 scripts/tests/test_fixed_groups.py +36）且 `git range-diff 9dc..12b master..HEAD` 为 `=`；master 已含 T-02 路径修（replay `56ed86765a`，prepare_ace_linux.py 与12b无内容差异）但缺12b admission 修复，现重放带回；老12b留 `backup/plan-1377-r4-12b`。新候选 admission 控制 5 tests/0.174s PASS（log SHA `eac7b842dd4f76cf0dee87300451e596ae9e4f4810143bc29c6cb51948dffd79`）。**1378 接收**：1378 已归档交付，其 archive plan/report 记录 `receipt-to-1377.json` SHA-256 `d1cb847a1a5c692d73d1f36353cb42fac9a7f25eefb4105025146cd51d25b62e` 已接收 handoff `7e086aee…2714`（测试候选9dc+head12b）；1378 本地/远端 artifacts 与 worktree 已按 merge 清理，回执文件现仅以归档记录保留、不可再哈希，证据限已记 `phase-b/T08/round01/baseline-audit.json`。新 master 候选相对 12b 的差异须在 T-15/T-05 向1378传差并确认影响/范围（r5 §5.7）。作用域：在 active plan-1377 scope 下新增 `phase-b/README.md`，T08材料在 `phase-b/T08/round01`，t01–t05不改。T09～14 fix 下一阶段。

2026-12-19 · stage: work · PLAN-1377 r5 · **T-14 pass（D-1377-07，AC-09）**。提交 `97dc3becdc`：`scripts/ace_linux_suite.py` 仅 AV judge 新增 `_av_corpus_stage`，逐值等同 Windows `ac_av.rs::map_diag_stage`（admission/frontend/parse/text→parse, resolve/bind→resolve, typecheck→typecheck, run→run, 其余→verify），不共享修改 A2R `_corpus_stage`/STAGE_MAP；prev `_corpus_stage('lower')='lower'` 保留断言（测试 `test_linux_language_judges_authenticated_trap_and_result_frames` 1 test/0.022s PASS）。目标：复制原 `t04/lang-01` 的 suite 换 HEAD、manifest 重绑后仅跑该 case，结果 3/3 PASS（av 由 stage mismatch→PASS；ac-direct/a2r 原 PASS 保持），wall0.614s，leftovers[]，原包 manifest `73d7156d…a79da` 未变；suite sha `09a4f2a2…50`，rebound manifest `afa4ee4f…6907`，`phase-b/T14/round01/t14-suite-recheck.json` SHA-256 `b6dabe0c0a8112c12ab92f096f2e8c6b902cffd9bf2f118676272a2c3e9fc74c`。首败与新证据目录 `phase-b/T14/round01/`。

2026-12-19 · stage: work · PLAN-1377 r5 · **T-12 pass（D-1377-04，AC-08）**。提交 `e230fec534`：`source_diagnostics` 增 `source_diagnostic_for_unsupported_capture`（schema mn.source-diagnostic/1, stage verify, code mn.unsupported.capture, source hash/path/operation, primary0），`build_module_elf` 仅将 `MnError::Unsupported("capture")` 转 LinuxAcBuildOutcome::Diagnosed；其它 Unsupported/构建链接错误仍 Error。新候选准备包 `phase-b/T15/round01/localized-bundle01`（manifest `adf107ac…3d7`, rev295773, /3, 27 rows）中四例 ac-direct 由 build_error→diagnosed：`closure-borrow-sync`、`closure-shared-writer-reader`、`closure-shared-bool-toggle`、`closure-shared-capture-counts`；逐例 source_error.schema=`mn.source-diagnostic/1`、source_sha 相等、primary0、cause.stage=verify、cause.code=`mn.unsupported.capture`。目标 run（Python3.14.7 env）四例均 PASS outcome diagnosed；合法 capture 正控 `av.parity.1363.closure-hof-two-offsets` 3端 PASS；同批其它正控见 T-15 targeted receipt。此次 bundle 的 27 行汇总 26P/1F：唯一 F 是 T-13 overflow（下条修后已 PASS）。

2026-12-19 · stage: work · PLAN-1377 r5 · **T-13 pass（D-1377-05/06，AC-08）**。提交 `295773a0a6`（rebase 后）：`Domain::arm`/`effective_language_entry` pub(crate)，Linux `build_module_elf` 按 Domain.arm 完整分派（Scalar→lower_checked、Data→lower_checked_data、Owned→lower_checked_owned、Numeric→lower_checked_closures、Language→lower_checked_auto_language）并用 `effective_language_entry`。bundle01：`av.parity.1362.entry-script-coexists-main` ac-direct PASS exit **42**（AV/A2R 也 PASS），普通基线1078三端 PASS，overflow ac final evidence：初始 `overflow-bundle02`（a185）仍因 suite 不认 add-overflow=FAIL，保留；`a1857d7747` 加 Linux scalar TrapProbe lowering + ELF `mn_typed_trap` shim（reason1..6 认证 `MN-LANG-TRAP <nonce> <label>`→exit70），`1d9f153a4a` suite `LANG_TRAP_KINDS` 补 scalar TrapProbe 5个算术 trap codes（原有 nonce 认证不变，unknown仍拒；单测正控通过）。重绑副本复验 overflow case **PASS, trap=`mn.trap.add-overflow`, exit70, wall0.250s, leftovers[]**；`phase-b/T13/round01/overflow-rebound-recheck.json`（原 b2 manifest未变）。说明：造出的第一版 overflow bundle02 尚是 a185 的 ELF，suite 重绑到1d9后单例验证；最终同版全量重制留 T15。

2026-12-19 · stage: work · PLAN-1377 r5 · **T-09/10/11 pre-T15 evidence**。Aunix 存在匹配 Python3.14.7 env `/nix/store/sz12db08vzcrgll5va9gh6v9kgzgp97w-python3-3.14.7-env`（SOABI cpython-314-x86_64-linux-gnu、libpython3.14.so、numpy2.4.4、torch2.11.0 均import）；原 prep `PYO3_CONFIG_FILE version=3.14` 而旧 suite 用3.13.15造成ABI错配。以**原 t04/lang-12 包（revision9dc）只读**在新 env重跑：首次 full 121P/1F/69S（唯一 FAIL `py.float-args.1129.torch-lr-computed` 为冷 torch import触2s AV墙钟），隔离3次均 PASS（1.43–1.65s），第二次 full **122 PASS/0 FAIL/69 SKIP/leftovers[]**。按 D-1377-01 14/14、-02 33/33、-03 13/13 全部原FAIL→PASS；旧 PASS122/69S不变；证据 `phase-b/T09/round01/python-env-recheck.json` SHA-256 `1f583484fe6cb343e8fde6e131f8f4ea3ddd14bd80aecff4e717da59e5f7bba1`，env probe `probe-env-314.json`。这是9dc旧包环境根因预证，T09–11最终同版复验（新HEAD重制）在 T15 完成；不改全局环境、不改预期。

2026-12-19 · stage: work · PLAN-1377 r5 · **T-15 启动**。final HEAD `1d9f153a4a` clean；候选提交链 6722→97dc(T14)→e230(T12)→295773(T13 arm/entry)→a185(T13 trap shim)→1d9(T13 trap-kind suite/test)。后台顺序 `phase-b/T15/round01/run_t15_language_batches.ps1` 以1d9 clean树重建原12批 `/3`（t03 modules/cases）到 `phase-b/T15/round01/lang-XX`，`pwsh-e3737234b4a74887`。已有 targeted bundle01（295773）27行26P/1F；修复后 overflow 单例 rebind 1d9 PASS；等待全量重制后的最终 coverage/receipt、/4和同版复验。

2026-12-19 · stage: work · PLAN-1377 r5 · **T-09/10/11 pass（最终同版 T-15 language 补证）+ T-15 language 全量守恒**。T-15 最终12批 `/3` 在 clean HEAD `1d9f153a4a451af297ae6a52fd2d1679c5af3fad` 全部重建（prep日志 exit0 全批；每批 manifest：lang-01 ad9853ee…41ddb、02 91fcc1b5…fb604、03 4b27ac17…2c12e、04 4dd6e0a6…cfbaf、05 da2dd177…97b24、06 dddc9cd1…f533f4、07 71519349…05338、08 9205643c…d5018、09 b731028d…30d2、10 ca92fd85…658、11 99c3fbf8…fff1、12 c74ec961…ee0db；完整在 `T15/round01/lang-*.result.json`）。Aunix Python3.14.7 env 全跑 `--stage language`：12批均 exit0、**2174行=2059 PASS / 0 FAIL / 115 SKIP、work_leftovers全[]**；按原每键对账：missing0/extra0，changed67全为FAIL→PASS（无 PASS→非PASS 回归），原1992 PASS全部保留，原115 SKIP同(issue/owner/reason)原样保留，各批原行数 228/207/189/204/171/251/178/120/195/120/120/191 完全守恒；manifest revision所有=1d9f153a4a。逐键证据 `phase-b/T15/round01/final-language-reconciliation.json` SHA-256 `5d32ac3786fa6882d39ab392cb5cf05ecd48e3df835dade0e2a512f13e3c6f25`。D-1377-01/02/03 = 14/33/13 的原成员各键在最终同版全部 PASS（此前3.14预证为9dc旧包；此为1d9新包），AC-07 工作证据完成，T09/10/11 勾选。**T15 仍未完成**：待 Windows 受影响固定组、/4 标准复核、公共 hello/repl/discover/tests、67/67回签与1378版本增量、留档/复审核查。

2026-12-19 · stage: work · PLAN-1377 r5 · **T-15 pass（V-07～14 work；AC-07～10 工作证据）**。 `phase-b/T15/round01/t15-final-summary.json` SHA-256 `e167c8d15234a7ecb43e29ce01cfe149c4275bc14d8f5d7e86a4514a2ed276b3`。**最终语言**：1d9 HEAD 重建12批全清单，所有 manifest rev=1d9、全 exit0；结果 `final-language-reconciliation.json` SHA-256 `5d32ac3786fa6882d39ab392cb5cf05ecd48e3df835dade0e2a512f13e3c6f25`：2174=**2059 PASS /0 FAIL /115 SKIP**，missing0 extra0，changed67全为FAIL→PASS且无PASS→非PASS回归，旧1992PASS保留，115SKIP逐项同原 issue/owner/reason，全部 `work_leftovers=[]`；原4批（01/02/08/12）由 `228/207/120/191` 转为 `227/207/119/122` P数（0F；SKIP1/0/1/69），完整12批 manifest 写入 summary。**/4**：HEAD1d9 重建 `phase-b/T15/round01/stdlib-final` manifest SHA `11e8659e…5411`（17/17 ready, rev1d9）；Aunix `stdlib-final-result` exit0、**17/17 PASS**, 0F、leftovers[]，suite wall4.024s；收据 `target-stdlib-final/result.json` SHA `33148334…1fcc`。**公共阶段**1d9 lang-01：hello4/4、repl2/2、discover11、tests11/11、四阶段 passed=true leftovers[]（stdout hashes 在 t15 summary）。**Windows对照** HEAD1d9：`cargo t infra-fixed` gate_passed=true **139 executed /0 excluded**（wall21.425s；results SHA `4bb16ffd…8144`）；`cargo t ace-native` 以显式 `--prepare-only`(810.4s)→`--run-prepared`(82.582s) gate_passed=true **540 executed /0 excluded /0 errors**（results SHA `a8b9d603…6b1a`）。**责任回签**：`t15-responsibility.json` SHA `a6b0ea0c…1e1c50` 记7组、67/67原FAIL转PASS、修复者/责任复核与T06待核；`KNOWN-DEBT-AND-RISKS.md` D-1377-01..07 已更新 CLOSED-WORK 并附修复commit/目标证据（registry hash `9e5a6524…54ae8`→`f902f648…49ba9`）。**1378版本增量**：`handoff-to-1378-delta.json` SHA `dadd5708…7d9f1`；上一回执 `d1cb847a…b62e` 仅覆盖 tested9dc+12b，不覆盖新1d9；新候选继承master77 commits及我们6 commits，prepare_ace_linux.py/Cargo.lock无差异、worker/native/suite有变化。PLAN-1378已archive无活跃接收方，新delta已备但无新签收，不冒称已重签；旧回执作为历史接收凭据引用。T15 done；T05待对账并交1378增量签收确认（详见下条）。

2026-12-19 · stage: work · PLAN-1377 r5 · **T-05 pass（V03–14 work; AC02/03/07–10；1378 delta边界见下）**。最终同版HEAD `1d9f153a4a451af297ae6a52fd2d1679c5af3fad` clean（branch plan-1377-dev，base master8a3944）。交付 `phase-b/T15/round01/t05-final-handoff.json` SHA-256 `e590518f3468bfdce1512839831aed784fdeb11214e2876ffe6c87a63d809dbc`：语言12批2174=2059P/0F/115S（旧67F全PASS、旧1992P不退化、旧115S同名同因、无缺无重、leftovers全[]）；stdlib `/4` 17/17 PASS；common hello4/repl2/discover11/tests11；Windows infra-fixed139/ace-native540全PASS；通用两例最终1d9三端值1078=14、1085=42均PASS；七组责任 `t15-responsibility.json` a6b0ea0c… + 共享 KNOWN-DEBT D-1377-01..07 CLOSED-WORK；材料去向记录为当前 plan-1377 scope（合并时折叠并入§7/§9和报告后按AGENTS整scope删除；具名未决保留）。**1378**：原交接7e086aee…2714的旧回执 d1cb847a…b62e（1378归档计划§9/报告记录；该案artifact已在merge清理，无法再哈希）是实际接收凭据，但边界仅9dc+12b；本final 1d9增量已生成 `handoff-to-1378-delta.json` dadd5708…7d9f1并交付为work artifact，1378已归档无活跃接收方无法重签，因此不称新delta已重签/不将旧凭据扩到1d9，界线交T06判断。AC-07/08/09/10 work证据按 T09–15；`cargo fmt --all -- --check` 的失败为master既有无关格式漂移（a2r-std等），`git diff --check master HEAD`exit0、无新增警告；D-1129-04既有冷torch2s边界未改（warn热缓存PASS）。执行步骤13/15：T06独立复审、T07合并清理待做。

2026-12-19 · stage: review · PLAN-1377 r5 · **T-06 independent final review: needs_fix**。独立 subagent `reviewer-1377-final`，reviewed_commit=1d9f153a4a（clean plan-1377-dev，base8a），正式记录 `docs/reviews/plan-1377-r5.md` SHA-256 `4eb19cbe8d71db21cfb03a28f928d05bf2b8f3a91c8fd1e7107f24d917672bdf`。独立确认 r5代码/最终结果实质良好：逐键旧1992P/67F/115S→新2059P/0F/115S、67均FAIL→PASS、旧P/SKIP守恒、原expected未改、/4 17/17、common全PASS、infra139/ace540 PASS；六个commit存在；两个 changing Python tests 0.041s PASS。**阻塞**：F1 AC10/T05——1378回执仅覆盖9dc+12b，不覆新1d9；新delta已交但1378已归档无活跃接收方，不得扩旧回执；必须新接收或用户/权责明确waiver，当前外部阻塞。F2 AC08/V11–12——最终1d9缺 required counter-controls（普通加法不trap、main-only exit7、改乘数、错capture digest/code、真实build/link fail；现仅正向rows）。F3 AC07/V8–10——缺最终1d9 missing-package/bad-fixture/bad-oracle negatives（旧3.13 missing-package或可复用但须记录）。F4 owner signoff仅implementer自证非真实模块owner确认。非阻塞：N1 trap whitelist缺`mn.trap.div-zero`（原已有div-by-zero、typed label为div-zero；新增5但漏这6th，报告“six”失真；当前无row期望它故不否定最终结果）；N2 responsibility/debt把T14/T12当成T13 overflow commits属过度归因；N3 D-1129-04冷torch2s墙未改；N4 master drift to e305668a70，T07须resync。**action**：已回退 status=executing, current_step12, T05 `[ ]`。修复F2/F3并correct N1/N2；F1/F4需用户/作者确认或保持blocked，之后重审。

2026-12-19 · stage: work · PLAN-1377 r5 · **T-06 needs_fix 修复与用户裁定**。复现落地：
- **F2（V11/V12）最终1d9控制**：`phase-b/T06/controls/summary.json` SHA-256 `93de67f7ba4ab345b704af2e34312879b1c7245d7ccb7bd3895fbc216a2a838b`。T12：wrong capture source digest exit2无输出（SHA `e9365b…`），wrong expected code exit1真实运行1 FAIL code mismatch（actual mn.unsupported.capture，receipt），真实链接失败（1078普通源+缺失runtime lib）→ `status:error code:mn.infra`, ELF未创建（非Diagnosed；`T12/build-failure/result.json` 6192ce81…）。证据 `T12/t12-negative-controls.json` 9b1f2593…。
- **T13 V12**：final1d9生成器构造成`main-only`（exit7,stdout`declared\n`）、`mult5`（n*5→exit35,stdout script/declared/7）、`ordinary-add`（exit14,空输出,无trap）三个控制ELF，Aunix direct执行；`T13/run-results.json` 4a3eac36…、`T13/build-results.json` bcdbe908…。生成器exe/请求/源hash在build-results；原bundle untouched。
- **F3（V08–10）最终1d9控制**：`T11/python-negative-controls.json` b3eec3d6… ①隔离sitecustomize阻止numpy import→`py.libraries.1126.numpy-json` FAIL diag ModuleNotFoundError；②副本import_module改语法坏+更新sha→unrelated-forward FAIL diag PyException SyntaxError；③副本nested-success av expect exit7→999→FAIL `exit mismatch expected999 actual7`。各自 result.json hashes在controls summary，leftovers全[]，原bundle哈希未变；无全局环境修改。另 old3.13 missing packages old t04 receipt remains historical first evidence。
- **N1**：T15 report改述为只accept新增5个scalar overflow labels；`mn.trap.div-zero` typed label不在whitelist的latent false-negative已披露（无当前2174 row需要它，未据此声称通用六类全accept）；未改code/候选HEAD以免破坏1d9同版实测。**N2**：responsibility已修D05只列 295773a0a6,a1857d7747,1d9f153a4a；`t15-responsibility.json`新SHA d59b8705…，debt registry新SHA 216accfa…；old a6b/f902被取代并在 T05 handoff 2a74b823… 更新。N3/N4保持披露。
- **用户授权（2026-12-19，ask选择“批准 waiver 与 owner确认”）**：用户明确接受1378旧回执（d1cb847a…）为历史交付凭据、记录新1d9 delta已交但无意向重签并waive该缺口；同时确认本案实施者对七组D-1377-01..07的回签为有效owner确认。因此复审阻塞F1（AC10新delta无接收签名）与F4（owner自证）经用户明示裁定关闭；不将旧回执扩为覆盖1d9，也不声称1378重签。F2/F3 evidence已补。T05重新[x]、status execution_done、current_step13/15。须请求 reviewer 复核此授权整改后是否 final pass。

2026-12-19 · stage: review · PLAN-1377 r5 · **T-06 final re-review: FINAL PASS**。同一独立 reviewer（fresh subagent）对整改后1d9复审，文档 `docs/reviews/plan-1377-final.md` SHA-256 `8dbd5b33a10b1678971a6cbd2d3f121c17607498668e951c7cd27c2062a02264`：F1/F4已由2026-12-19用户明确 waiver/owner确认解决（旧1378回执不扩到1d9、不称重签；本案实施者7组回签有效）；F2/F3由最终1d9 controls补齐（见上条及 `T06/controls/summary.json` 93de67f7…）；N1 text/model admissibility corrected and disclosed，N2 attribution corrected，N3/N4 disclosed。复审确认正面：raw2174键2059P/0F/115S、旧67F→PASS、旧PASS/SKIP/expectations不变、/4 17/17、common全PASS、Windows infra139/ace540 PASS、tests0.041s。**verdict FINAL PASS；no remaining code/acceptance blocker; only T07 closeout gates**。Plan status→reviewed, T06 [x], current_step14；§10一般未回签句已改引用户waiver。下一步T07 merge/closeout（须对 master 最新更上进 resync，本重审时 master e305… > base8a）。

2026-12-19 · stage: merge · PLAN-1377 r5 · **T-07 merge/closeout**。T06 final pass后 master 在验证期间又推进：先将1d9重放到 e305（`range-diff =`）得 aeed; 后 e326（+9提交含syntax/test governance）得38288296a6，round02全验；其间 master又 docs-only增量75944（e326..75944仅2个docs文件，无code/Cargo），最终rebase得 **e0b7ef36d16c37a279e078a092a4ac8bb04a3c63**（父75944，六重写提交 d24dd9485c→5959de72b3→8afa3946d3→0681bbaa21→57502d383d→e0b7ef36d1；e326..3828 vs75944..e0b7 six `range-diff =`）。main `git merge --ff-only plan-1377-dev` 75944→e0b7成功，master含全部6提交，候选相对master=仅7文件+317/-16。**在内容等同的最终身份上刷新**：T07/round02 language2174键 = reviewed1d9 per-key result/field diff0（2059P/0F/115S；old67→PASS/1992P→P/115S→S；all batches exit0，manifest sha list summary）；/4 17/17 PASS（manifest33fd82b3…91b2, result9be92f7c…36c6）；common四阶段全绿；Windows infra-fixed139/ace540 PASS。`phase-b/T07/round02/final-summary.json` SHA `ecfee810c7c132e1ac1875188e74a47a59961a9d3a261992963254dacc8c2292`；round02 reconciliation SHA `aa563cfebefb0232673ba750e5e98658e56bd23e24e76712305dde42dc15ef9b`。round01 aeed也完成全部五类验证（语言同结果/每key diff0；final-summary a870a398…），作为中间rebase映射证据。**canonical/report**：docs/specs两文件与报告 `docs/reports/plan-1377.md`；formal review `docs/reviews/plan-1377-final.md` hash8dbd5b33…; older reviews retained。**landed** main e0b7；archive/cleanup见下条cap。

2026-12-19 · stage: cleaned · PLAN-1377 r5 · **T-07 cleaned receipt**。`wt-guard`输出clean后：`git worktree remove D:/autostack/.wt/lang-1377/auto-lang`成功；`git branch -d plan-1377-dev`成功（was e0b7）；删除本计划owned tags（reviewed/plan-1377-1d9、resync/plan-1377-aeed、resync/plan-1377-3828）及旧备份branch backup/plan-1377-r4-12b；空组 `D:/autostack/.wt/lang-1377` 已删，无worktree/branch/tag残留。**材料清理**：D:/autostack/plan-artifacts/plan-1377 整个scope已删除（393,402 files /24,976,034,444 B /102,449 dirs；回收站外永久删除见policy）；远端 /home/visus/plan-artifacts/plan-1377 已删除（16,371 files /9,639,466,978 B），并删除我们0-byte `/tmp/t13out` 与435B `/tmp/plan1377-pilot-files.txt`；精确路径验证后执行、本地/远端确认gone。此前为解T07磁盘满，已先prune三份最终验证过的local prepared语言bundle（T15/r01、T07/r01、T07/r02各lang-01..12；候选sum约28.04GB），保留target receipts/manifest/plan/reconciliation，最终scope清完。**保留材料**：所有durable命令/计数/哈希已折叠进本plan §9与 `docs/reports/plan-1377.md`；`.retention/policy.json` plan-1377 scope由in-progress→deleted，并追加merge_closeout字串（含archive_commit755a61529d、delivery_commite0b7与plan/report/review SHA）；无artifact hold；D-1129-04和mn.trap.div-zero latent为非阻塞debt证据，不持任何本scope文件。next: final cleanup receipt commit仅更新本plan同pin/文档，无code变化。

## 10. 待澄清事项

目标机、交付目录与工具来源由平台负责人确认。缺窗口时先做可独立的制备和输入核对，保留目标阶段待验。历史缺原始预期或要新增平台能力时请对应标准库负责人裁定。**2026-12-18 用户裁定**：原 1063 spec 不可恢复，允许跳过精确还原，依据当前代码/原测试重新生成新的标准库验收集与相关文档；不得跳过标准库验证，不支持的平台组合须具名边界。**r5 未决项**　1378 执行人按 §5.7 核对并在本案外独立签收，1377 负责人回链。D-1377-01～03 由 AV Python、ABI 与 worker 责任人核验，04～06 由直接 AC 责任人核验，07 由 AV 诊断责任人核验。平台负责人处理超出测试目录的依赖或系统变更。未回签不阻塞 Phase B 内可独立开展的修复；**2026-12-19 用户裁定（见§9）**：旧1378回执仅历史交付，new1d9 delta未重签的缺口明确waive，本案实施者7组回签为有效owner确认，因此该一般未回签句不再阻塞T05/最终归档。若出现既有规范与原 oracle 冲突，保留首败和原分母，交对应模块负责人及用户裁定；未经批准不得改分类、改期望或移交新计划。
