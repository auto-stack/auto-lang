---
plan_id: PLAN-1530
status: reviewed
feature_name: m9-spark-fact-handoff
author: [Codex]
created_at: 2026-12-28
updated_at: 2026-12-30
plan_revision: 1
priority: P1
milestone: v0.6-M9
depends_on: [PLAN-1527, PLAN-1528, PLAN-1529]
supersedes_spec_components: []
new_spec_components: []
touched_goals: []
affects: [auto-ac/aac-instantiation-and-cte, auto-ac/aac-incremental-driver, auto-ac/aac-complete-semantics]
current_step: 5
total_steps: 6
---

# [PLAN-1530] M9 预研 · 具体实例向 M10 提供可核验的事实

## 0. 变更摘要

r1 预研已独立复审通过。首批收尾只验证一个只读消费者能否区分已确定、失败、缺失和失效的事实，并交付接管后的重放清单。首批前三案分别通过独立复审后才启动本案。无须等它们合回主线。

## 1. 目标

给定同一调用的约束、实例版本、借用和效果，判断哪些查询可以回答，何时必须重新检查。只读签名和允许编译期求值的条件分别定义。目标是让下游知道缺少哪一项证据，不从执行成功推定纯度或借用安全。

## 2. 架构方案

以 [Design 42 §8.1](../design/42-semantic-metadata-inference-and-comptime.md#amp-m9-m10) 与 [Design 86 §2～3](../design/86-v06-typed-instances-and-task-lifetimes.md#instances) 为依据。三个独立提交提供静态样例和各自的模型，1530 负责对齐原文、重新执行并将结果分为模型推断和当前编译器观测。新建测试专用读取器，纯度作为有来源的显式输入。不给编译器、缓存和语言增加接口。

## 3. 技术栈

Spark Linux ARM64，Python 3 标准库、当前 Auto、独立制备的 AAC、AAV、显式 AACE CLI。只新增 `tests/m9/facts/` 下的 `sources.json`、`queries.json`、`consume.py`、`replay.py` 与 `test_facts.py`，不修改三个上游案。

## 4. 需求分析与背景调查

- [规范总览](../specs/overview.md) · [首批路线](../design/strategy/v06-m9-m13-delivery-roadmap.md#first) · [实例化和 CT](../specs/auto-ac/aac-instantiation-and-cte.md) · [增量读取](../specs/auto-ac/aac-incremental-driver.md) · [控制效果分类](../specs/auto-ac/aac-complete-semantics.md)。编制时核 `0a8f688635`。短路表达式右侧的 `CTL-LAZY` 分类不能说明整个函数为纯。
- [1527](1527-m9-spark-constraint-prototype.md) 给逐槽约束，[1528](1528-m9-spark-instance-edits.md) 给版本、调用位置和失效预测，[1529](1529-m9-spark-borrow-boundaries.md) 给人工资源流与观测边界。以各案 §9 复审核定的提交和输入摘要为依赖，不能取分支最新值或读取其他计划的临时输出。
- [1514](../reports/plan-1514.md) 已在 M8 区分静态展开、AAV 执行和脚本读取持久化结果。[现有入口](../../scripts/m8_b4_safety_amp_verify.py) 的 `run_sdk_aav_cte` 可验证权限和步数拒绝。尚未证明 M9 的实例事实已供真实反射读取。
- 遵循[隔离约束](../design/strategy/v06-m9-m13-delivery-roadmap.md#isolation)。不消费或修改 1520/1526 产物，不改 Windows 输入、默认实现、SDK 格式和认证。M10 正式生成、公开语义查询和通用效果推断均在范围外。

## 5. 详细设计

1. `sources.json` 锁三个经审提交、允许读取的 Git 普通文件、相对路径及内容摘要。用 `git show <完整提交>:<已核文件>` 领取各案 `cases.json`、必要原文与模型到本案 P，核类型与摘要再按原命令适配重放。明确拒绝路径逃逸、链接、错版本、重复或丢失记录。无上游材料目录依赖。
2. 对齐[1364 交替实例](../../crates/auto-lang/test/cases/language/15_generics/record-templates.case.ad#L1043)的 `main.at`（582 B，保留末尾 LF）。以源码摘要、模块、UTF-8 半开字节范围、有序实参关联三次调用。前后两处同实例不同位置。版本、目标、证据来源和工具身份另列。重算原文切片并核对每项来源，拒绝按行号或名称合并。编辑后须重新定位，不继承旧调用授权。
3. `consume.py` 按请求声明读取项。有效且可见的签名可回答签名查询。需要求值时再核函数体、效果、借用、目标、权限和预算。缺一项时给出阻止该请求的原因。错误、未决和预算耗尽不得变成纯或无借用。即使值可以复用，也重新核当前位置和权限。模型假设只能在模型结果中生效。
4. 复用 1514 的三条真实 AAV 语料独立做控制。观察现有执行器的行为，禁止将其记作新读取器已实际接入 AAV。按可采用、需改写和缺证三类报告各案结论、仍缺的编译器能力及 E 后重放顺序。

### 规范增量

无。测试模型只交接已核样例，保留 AMP L0～L2 范围。更新首批路线状态，正式发布事实、反射和生成由后续实施案分别审查。

## 6. 测试设计

执行记录见 §9。按 [M8 SDK 指南](../guides/m8-aace-cli-and-sdk.md)显式制备本案 CLI 和离线 SDK，核实际路径、目标、锁、五模块和工具摘要。拟提供以下入口，日常单测不构建。拟新增自动用例及测试包装各自计时，含子进程、清理均 ≤10 s。制备与集成开销另列。

```bash
python3 -B -m unittest discover -s tests/m9/facts -p 'test_*.py' -v
python3 -B tests/m9/facts/replay.py --sources tests/m9/facts/sources.json --out "$P/replay" --cli "$CLI" --sdk "$SDK"
```

| ID | 输入与独立判据 | 验收 |
|---|---|---|
| V-01 | 在无上游暂存目录的环境重建 1527～1529 锚点，要求两个实例、三处调用，求值预期 42、43、42。交换第二处实参、错用第一处跨度、删一行、替换提交或文件分别拒绝 | AC-01 |
| V-02 | 明确给出已决纯、借用安全的模型正例。逐个改为冲突、未知、过期、错目标、缺权限、预算耗尽。合法的签名读取与需要更多事实的求值分开判定。把模型纯度标为实际观测须被检出 | AC-02 |
| V-03 | 只改体、只移调用、撤掉 Beta 的 First 后恢复、缓存后撤销权限。核实际读取集合、失效原因与新位置。失效或未决时没有成功发布或外部调用，修复后与干净重算一致 | AC-02 |
| V-04 | 从 `FROZEN_SOURCES` 取 `samp_cte_ok`、`samp_cte_foreign`、`samp_cte_fuel_loop`，经 `run_sdk_aac` 得各自 ABC，再 `"$SDK/bin/aav" cte-eval "$ABC" - strict`，循环例追加 2000。依次核退出 0、`i32:42` 且步骤数大于 0，退出 3 与 `cte.foreign-forbidden`、退出 2 与 `av.resource.instr-steps`。核零外调、零存活分配 | AC-03 |

## 7. 验收标准

- AC-01 · work　V-01 关联无歧义，负控各自命中正确原因，凭冻结提交可从零重建。上游缺失、中途改变或版本不一致不得报通过。
- AC-02 · work　V-02/03 的模型结论可重算。对真实 AAC 缺失的证据显式报未决，禁止拿人工标注替代，负例无错误授权。
- AC-03 · work　V-04 经实际工具验证，保留首败、重放和未覆盖项。预研仅运行本案脚本、显式集成与三个定版模型，不改固定组。正式接入另案按触面复核 ace-aac-gen1、ace-aac-incremental、ace-comptime 和下游实际消费者。交正式 M9 与 M10 的逐项复验表。
- AC-04 · review　独立核对三个冻结提交、工具身份、运行路径、诊断、反控、耗时、失败与规范影响，换新目录重放。
- AC-05 · merge　E 后按实际采用范围同步、重验并独立复审。仅合获准资产，核固定组及整十交付批量责任，完成归档和守卫清理。

## 8. 执行步骤

仅在确认且三案审定提交可领取后从已核主线建 `~/autostack/.wt/lang-1530/auto-lang`、`plan-1530-dev`，登记 `P="$HOME/autostack/plan-artifacts/plan-1530"` 的 owner、用途和在途状态。主检出仅做计划簿记。

- [✅] T-01 work · 核依赖与提交，冻结 `sources.json`、`queries.json` 和原文核对表，V-01～03，AC-01/02。
- [✅] T-02 work · 接 T-01。实现 `replay.py` 的输入核对和三案重放，V-01，AC-01。
- [✅] T-03 work · 接 T-02。实现 `consume.py`、`test_facts.py` 和状态反例，V-02/03，AC-02。
- [✅] T-04 work · 接 T-03。补显式 AAV 对照并完整运行 §6，汇总接管后的逐项决策，V-01～04，AC-01～03。
- [✅] T-05 review · 接 T-04。独立复审并登记 AC-04，E 前最多到 reviewed。
- [ ] T-06 merge · 接 T-05 和 E 签收。按 AC-05 核取舍与复验，未经确认不推广产品功能。

## 9. 复审记录

2026-12-28 · `stage: new` · PLAN-1530 r1 · `outcome: pass`（仅编制）· `next: work` 待用户确认和前三案独立复审通过。未建树，未验证。

### 2026-12-29 · 用户确认 r1

批准文本为 `0bdc9c67ec:docs/plans/1530-m9-spark-fact-handoff.md` §1～8（blob `2ef7ceae729dbc22b0528b82ba25579dd761afc7`）。仅限 Spark 独立预研。Windows 1526 及 M8.5-C/D/E 独立推进，E 前保留专树，不合入、归档或替换产品。

本案保留 `drafting`。待 1527、1528、1529 分别达到 `reviewed`，才可领取审定提交、建树及执行 T-01。用户已批准该顺序，无需重复确认。

### 2026-12-29 · T-01 启动

`stage: work` · PLAN-1530 r1 · executing。主线 `7c38e53483` 已记录 1527、1528、1529 全部独立复审通过。1529 首审的 F-01 由 `89c6f29aa2` 修复，再审通过后才建树。领取以下审定的代码提交，不以分支或复审文档作为代码源。

| 上游 | 审定代码 | 复审文档所在提交 |
|---|---|---|
| 1527 | `6a81dfe50f38f04d8866aca1fd47181844d1812d` | `67013b4bfb` |
| 1528 | `f7331789d7440cac9eb75185ac6d713293ad0e2e` | `457af4d379` |
| 1529 | `89c6f29aa2c8848274262d8f4430a7bb2a3ba4b4` | `a9a2198343` |

Codex 使用 `~/autostack/.wt/lang-1530/auto-lang` 的 `plan-1530-dev`，沿用共同基面 `0bdc9c67ec848a11f94d681a83409d5ed3782581`（到审批提交仅文档差异），兄弟 `auto-parser@58dfaa8437`、`auto-down@ec81459e1b`。无链接，`P=~/autostack/plan-artifacts/plan-1530` 已独立登记。按共同制备步骤另核 1510 工具和库，七项 SHA 一致，显式打包 0.49 s，独立校验 0.11 s。SDK 摘要 `2d33ca91844c6757880b4a3da26598b2d65101c4aa275ea4fafca555bf127bf7`。与 1520、1526 分离。

### 2026-12-29 · Spark 工作交接

`stage: work` · PLAN-1530 r1 · T-01～04 / AC-01～03 · `outcome: pass` · `next: review`。仅预研。专树 `~/autostack/.wt/lang-1530/auto-lang`，分支 `plan-1530-dev`，基面 `0bdc9c67ec848a11f94d681a83409d5ed3782581`，冻结 `f762c28573884dc11e171d01340cc883c4fea9e6`。仅 `tests/m9/facts/` 五个新文件，差异格式检查通过，专树净。组内只读 `auto-down@ec81459e1b`、`auto-parser@58dfaa8437`。未改默认、产品代码、既有测试、规范、Windows 输入或收据。无固定组及自动批量回归，E 后按实际交付核整十批次。

- 已核三案均由同一基面分出，三份独立复审文档提交 `67013b4bfb`、`457af4d379`、`a9a2198343` 对应实施提交 `6a81dfe50f38f04d8866aca1fd47181844d1812d`、`f7331789d7440cac9eb75185ac6d713293ad0e2e`、`89c6f29aa2c8848274262d8f4430a7bb2a3ba4b4`。1529 使用 F-01 修复后版本。三案共读取 4+4+3 份 Git 普通文件。共用宿主 6 份文件与各实施提交一致。`sources.json` SHA-256 `5a0b68cf237de87754908c823fbc6d4e4833a54a01f149eef8476feea5a60945`，`queries.json` 为 `27478266247211b09819b00d42c7a6e00e558794a594c03bcbfbc6456fc7ad0c`。每轮独立导出，复核脚本、语料、锁、应用工具和导入文件，未借用上游工作区或暂存件。
- `P=$HOME/autostack/plan-artifacts/plan-1530`，`export AUTO_PLAN_ARTIFACTS="$P" TMPDIR="$P/tmp" CLI="$PWD/target/debug/examples/m8-aace-cli" SDK="$P/prep/sdk"`。设置 `ulimit -s 32768`，`export ACE_LINUX_ELF_LINKER="$(rustc --print sysroot)/lib/rustlib/aarch64-unknown-linux-gnu/bin/gcc-ld/ld.lld"`，PATH 需 strace。制备沿用 1510 定版输入，显式本案路径，组装 0.49 s、校验 0.11 s。dev `cargo --config 'profile.dev.package.sha2.opt-level=2' build --offline --locked -p auto-lang-ace-host --example m8-aace-cli` 用时 61.66 s，退出 0，保留原有依赖告警。CLI SHA-256 `02a04a1b9c63de6228f6b63e328a43a000efe52e701cd0074db9ae8b3cd64e1a`，SDK 摘要 `2d33ca91844c6757880b4a3da26598b2d65101c4aa275ea4fafca555bf127bf7`，前端 `4721173dc13c1efd2df0b1aea64bd333e00a701471c263273a5c24536a8c3129`，五份已生成源码、手写零。宿主与目标均为 aarch64-unknown-linux-gnu。

**§6 专树实测。** 两命令均退出 0，复审改用新输出根。定向脚本无统一组排队。1520 同期仅低优先级探针，无正式计量。单元临时文件由用例回收，集成输出按案留存。无跳过，未执行后续产品验收。首轮 5 项单测与完整重放用时 0.036738801 / 5.264174328 s，补两项反控及编辑交接断言后结果如下。

- 单元 7/7 含发现与进程 0.035585654 s，发现未单计。test_bijection、test_cache_and_denials、test_identity、test_missing_evidence、test_occurrence_authentication、test_provenance、test_read_sets 各 0.000308169、0.000236567、0.001580157、0.000020976、0.000037009、0.000045105、0.000113811 s。真实入口附加错交 1529 首轮提交、越界文件、错 CLI，各拒绝于建目录前，0.074502484、0.073648109、0.059260681 s。
- 显式集成含子进程总计 5.163610633 s，脚本内部 5.136007993 s，预核 0.125776928 s。1527 锚点、1528 全版干净与重开、1529 模型 22+9 从 Git 导出及实跑各 1.891540521、2.805660564、0.063593073 s。`$P/replay/facts.json` SHA-256 `350ec61e040d88f133f82cc3c972371ba214a3208d540409bbba491e46fa80f4`。两份工作表逐字节一致，1364 三处位置与 §5 一致，首尾同键。ABC SHA-256 `055114c78a953b2c484f32180dc63bafca6a9fceef71d3fe2df1ff7d11e628ae`，原生 guard 得 42，SDK AAV 在第 19 步 `av.trap.unsupported`，不计成功。
- base / shift / body / signature / missing / restore 每组 3 个位置，查询分别用时 0.000172677、0.000163205、0.000154100、0.000152597、0.000121475、0.000147924 s。原文及恢复后模型 42/43/42，移位后仅复用值，改体 43/44/43，改签名需要重新读取，撤销声明后仅第二处冲突，不产整体值。许可撤销后拒答，恢复与干净重算一致。真实 AAC 有工作表时可读本地签名，无工作表时报可见性未决。逐调用约束证据、效果与借用证明不足，18 个真实求值请求均阻止。人工模型没有外部调用接口。
- 三项独立 SDK CTE 用时 0.028499812、0.039780835、0.063920747 s。按 §6 跑 `run_sdk_aac` 与 `run_sdk_aav_cte`，4 步退出 0 得 i32:42，11 步退出 3 得 cte.foreign-forbidden，燃料 2000 时第 2001 步退出 2 得 av.resource.instr-steps。外调和存活均零，只证明现行 AAV 行为。

**E 后正式复验顺序。** 先重建已接管工具。可采用 1527～1529 已核语料、跨度、负控与独立判据。需改写模型读取器接实际编译器事实并逐轮对照干净重算。缺证和未支持项保留如下。

1. M9 先重跑 1527 的混合实例、名义约束、嵌套及诊断跨度，补逐槽成功和拒绝依据。
2. 再跑 1528 三处绑定、签名与体的版本和编辑恢复，检查真实缓存，复现并定位 AAV 与原生差异。
3. 重跑 1529 调用失败的原子性、跨挂起和跨线程反例，补真实借用流、释放与终态观测。
4. 1530 在同一基面核实例和效果来源，补纯度与权限事实，重验跨案失效。M10 再接真实反射与求值入口，复跑本案三项独立 CTE 并核新入口拒绝与清理，保留既有 AMP 边界。

`stage: work` · PLAN-1530 r1 · `outcome: pass`（预研取证）· `execution_done` · 冻结 `f762c28573884dc11e171d01340cc883c4fea9e6`。已知产品差距不计语义通过。规范增量为空，`next: review`。

### 2026-12-29 · 独立复审 · 37af818e0d

`stage: review` · PLAN-1530 r1 · `review_scope: final` · `outcome: needs_fix`。复审人 Codex 独立上下文 `review_1530`，基面 `0bdc9c67ec`，`reviewed_commit` 为 `f762c28573884dc11e171d01340cc883c4fea9e6`。正式记录见专树文档提交 `git show 37af818e0d27489354f32341b3ebc324a1b93b73:docs/reviews/plan-1530.md`。

AC-01/03 通过，AC-02 有两处阻断。单测 7/7，整案重放 5.346338321 s。F-01 由缓存将 False、0.0 与 0 比较为相同导致错误复用。F-02 在缺少签名、体或任一实参依赖时可能抛出异常。须明确阻止原因，保留合法签名查询。 暂停签收，先修复、冻结并重新独立复审。

### 2026-12-29 · 修复首审 F-01、F-02

`stage: work` · PLAN-1530 r1 · repair 1 · AC-02、T-03/04 · `outcome: pass` · `next: review`。原专树、同基面，承接首审文档 `37af818e0d`，冻结 `7ae63d0523ef31a6bd4f3205d6eb332c19574550`。仅改 `tests/m9/facts/consume.py` 和 `test_facts.py`，两份输入锁、SDK、CLI 与复审依赖不变。差异格式检查通过，工作树净，无规范增量。

- F-01 在比较缓存前检查 body 元组形状、表达式和两个整数的精确类型，同时查 site 的当前及证据两端，保留预算的整数检查。对 1364 第二处调用，False 或 0.0 替代 0 时两路均报 invalid:body。F-02 适配器分别保存缺失字段，查签名不要求函数体。未知或缺失导致求值被阻止，不能复用旧值。
- 首次新增反控的计时辅助方法错误引用 super，改用共同测试基类。三个新用例在首版实际检出 5 个失败及 10 个错误，覆盖跨类型复用、形状与六个 KeyError。临时复核脚本初版也曾在合法签名已加入缓存后比较旧缓存。改为逐个拒绝操作前后核缓存，使用本案新重放的 1528 base 第二处记录复核，合计 0.000524104 s。False、0.0 各用 23.216、16.768 μs，删除模型 body、Beta.first、Alpha.second、signature 各 77.282、77.745、72.593、64.193 μs，删除工作表 body、signature 各 69.409、65.520 μs。缺证均无越权结果或拒绝写入，恢复后求值 43。
- §6 同环境新目录 `--out "$P/repair"`，仅定向，无统一组排队和额外制备。单元 10/10 含发现、回收、进程 0.048347456 s。新增 partial_model、partial_worksheet、warm_validation 各 0.000335045、0.000079377、0.000579081 s。原七项按首轮顺序各 0.000305252、0.000241124、0.010923346、0.000024944、0.000038801、0.000044992、0.000069873 s。
- 显式集成 5.331477492 s，预核 0.129305093 s。三案导出及执行各 2.011512248、2.817493083、0.075325349 s。base、shift、body、signature、missing、restore 六组各 0.000383542、0.000406806、0.000376918、0.000377589、0.000301668、0.000351269 s。独立三项 CTE 各 0.020303114、0.039988125、0.076934253 s，仍为 4/11/2001 步，外调及存活全零。原生 42、AAV 陷阱等既有结论不变。两命令退出 0，零跳过。材料在途留存，未清理。记录 `$P/repair/facts.json` SHA-256 `acde1b01918ab8b66910715b6929c19d33f81426268a40266dfef6945b92c17e`。

### 2026-12-29 · 独立复审 · 1e0957ec04

`stage: review` · PLAN-1530 r1 · `review_scope: final` · `outcome: pass`。复审人 Codex 独立上下文 `review_1530`，基面 `0bdc9c67ec`，`reviewed_commit` 为 `7ae63d0523ef31a6bd4f3205d6eb332c19574550`。正式记录见专树文档提交 `git show 1e0957ec04b35c06d029eb862f48510c342e5e0e:docs/reviews/plan-1530.md`。

F-01、F-02 已关闭，AC-01～04 通过。单测 10/10，0.047396842 s。三案完整重放 5.175963290 s。对第二处调用另跑 14 组反例共 0.001561234 s，冷、暖均拒绝无效输入，恢复得 43。三项真实 CTE 分别 4、11、2001 步，外调和存活均为零。保留原生与 AAV 的差异及零跨度。规范无增量。保留分支与材料，T-06 等 M8.5-E 后的采用决定与复验。

### 2026-12-30 · M8.5-E 后在原专树复验

r1 · `stage: work` · `outcome: pass`（仅预研）。原专树合入 `v0.6-M8.5`（`8fa5460e5f`），双父保留原复审与签收历史，无冲突。组内 `auto-parser@ec94e23571`、`auto-down@ec81459e1b`。沿用 §9 环境，`D="$P/post-e"`，`SDK="$D/sdk"`。按[首批复验记录](../design/strategy/v06-m9-m13-delivery-roadmap.md#post-e)离线重建 CLI 26.32 s，复核 1510 签收输入并用 E 源重组 SDK 0.51 s，校验通过。旧包与重组包分列。无产品代码改动，构建仅既有告警。

- 启动前逐案核对 1527、1528、1529 新复审提交 `f184a29439`、`2d58ec9aa8`、`763ed5ec93` 的唯一父、仅增复审文档、当轮通过结论、4+4+3 个文件摘要和 6 份共用输入。1529 的复审提交尚未产生时检查中止，三案均通过后才同步 `db451e4078`。原脚本对 E 基面在 `stale input Cargo.lock` 处拒绝，退出 1（0.07 s）。
- `6db5486f8727ed2488c48fbd2d69b78b7311b76b` 只更新 `sources.json` 和 `replay.py` 的锁。三案各一件变化，依次是约束重放程序、实例样本的 SDK 摘要和借用重放程序。宿主仅锁与制备器两件变化，查询、语料和判据全保留。新锁 SHA-256 `4d67a91eddb5bad5b37079907b40631e2f7119752d7f11903e107a0ab904ba9b`。传旧清单或 A 原包分别在复审提交、清单身份处拒绝，退出 1（0.07/0.12 s），未创建成功目录。
- §6 单元 10/10（进程 0.06 s，正文 0.013 s，最长 0.009722 s）。集成 `--out "$D/e-replay"` 5.29 s，预核 0.130648 s，三案从 Git 导出及运行各 2.031204/2.784423/0.065292 s。均退出 0，无跳过。六版查询每版 0.000156～0.000208 s，模型基例 42/43/42、缺约束 42/`conflict:bounds`/42、恢复 42/43/42。与旧版 `P/repair` 比对，ABC、实例表、原生 42、AAV 中止及查询结果相同。
- 三项独立 CTE 控制各 0.038101/0.031521/0.063913 s。4 步得 42，11 步拒绝外调，2001 步因预算耗尽中止，退出 0/3/2，均零外调、零存活。未证明借用、纯度、调用点诊断或真实求值接入。`D/e-replay/facts.json` SHA-256 `244d38f3059e4ddb9b38ebd06022fb0e186d8e8a3336fc103b1a40eb07a3eaab`。

`stage: review` · r1 · `review_scope: final` · `outcome: pass`。独立复审 `review_e1530` 核 AC-01～04，审定上列复验提交。见专树 `git show caa1ebeacd7b252d8cbdc216fb03b6ff8c5fc3f2:docs/reviews/plan-1530.md`。另核 AC-05 的同步与复验部分。独立 SDK 校验 0.093357 s，单元 10/10 用时 0.049944 s，完整重放 5.167624 s。六项真实入口反控以及中途改动导出的求解器均被拒绝，未发布总报告。七项关联及十二项冷热反例通过。F-01/02 保持关闭，整十批次在实际交付时核对。规范无增量。保留专树与登记，T-06 待采用决定。

## 10. 待澄清事项

执行人须在 T-01 确认三份输入是否来自相容语义基面。若调用或工具身份无法对应，先由相应上游补齐或重放，禁止猜测配对。是否向产品提供查询接口留待 E 后正式设计。
