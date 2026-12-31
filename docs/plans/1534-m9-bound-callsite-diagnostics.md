---
plan_id: PLAN-1534
status: executing
feature_name: m9-bound-callsite-diagnostics
author: [Codex]
created_at: 2026-12-30
updated_at: 2026-12-31
plan_revision: 3
priority: P1
milestone: v0.6-M9
depends_on: [PLAN-1533, PLAN-1535]
supersedes_spec_components: []
new_spec_components: []
touched_goals: []
affects: [auto-ac/aac-instantiation-and-cte, auto-ac/aac-service-boundary]
current_step: 1
total_steps: 9
---

# [PLAN-1534] M9 · 泛型名义约束的原始调用与实参定位

## 0. 变更摘要

**r3 · 2026-12-31**　用户同意先做不依赖 1535 的产品功能。增设 T-08，接 T-00 并在原 T-01 前执行，沿用原步骤编号、产品验收和合入顺序。在 `aac/semantics/instances/` 的 solve、core、types 及 expand 的需求检查处实现每次调用及槽位的来源、记录应用位置和共用名义约束求解。保留明确冲突、缺证、环与预算耗尽的区别。保留现有工作表兼容路径，不改 1533 的 concrete_fn_text。

**r2 · 2026-12-31**　用户批准提前建专树做测试准备。当时仅 T-00 可独立执行，原 T-01 起的产品依赖、验收与合入顺序不变。

AAC 已能逐槽检查名义约束，[1527 §9](1527-m9-spark-constraint-prototype.md) 已冻结原始七例与调用换序对照。补齐求解至产品首诊的原文位置、失败槽和约束依据，关闭 D-1527-01。

## 1. 目标

同一模板三次调用，仅中间违反约束时，四个 CLI 入口均在原模块指出这次调用和对应实参。换序、插入中文或编辑声明后定位与当前源码一致。恢复后合法实例可执行，错误工程不发布成功结果。

## 2. 架构方案

在 Auto 侧沿用调用需求和类型实例表，重写前保存每处来源，去重后仍能按出现位置回查。两条约束检查路径共享判断与出错依据。语义驱动按原始模块基址生成诊断，CLI 只投影，判定不依赖消息反查或测试模型。

## 3. 技术栈

Spark Linux ARM64，Auto AAC，生成式前端，离线 AACE SDK，Rust CLI 和固定组，Python 3 标准库专测。

## 4. 需求分析与背景调查

- [总览](../specs/overview.md) · [Design 86 §2.1](../design/86-v06-typed-instances-and-task-lifetimes.md#m9-product) · [产品分工](../design/strategy/v06-m9-m13-delivery-roadmap.md#m9-product)。产品基面 `v0.6-M8.5@8fa5460e5f`。[实例规范](../specs/auto-ac/aac-instantiation-and-cte.md) §1、§4～5 与 [1364](../specs/auto-av/language-parity.md#L338) 已明确多形参各一条 `T has S`、多遵从及继承。沿用 [1470](../specs/auto-ac/aac-service-boundary.md#plan-1470-service-diagnostics) 的原始 UTF-8 半开范围和版本关联。
- [discover_demands](../../aac/semantics/instances/instances_solve.at#L684) 保留调用行及有序代换值，[run_instance_pass](../../aac/semantics/instances/instances_expand.at#L677) 在出表前检查。记录模板由 [register_instance](../../aac/semantics/instances/instances_types.at#L428) 按具体名去重，再经 [run_type_pass](../../aac/semantics/instances/instances_types.at#L1553) 检查。[两个 bounds 入口](../../aac/semantics/instances/instances_core.at#L1057) 仅将原因写入消息。[expand_instances](../../tests/aac-syntax/semantic_driver.at#L993) 写死 `0 0..0`。[project_tail](../../tests/aac-syntax/semantic_driver.at#L1680) 仅在 `mir` 自动展开。[CLI](../../crates/auto-lang-ace-host/examples/m8-aace-cli.rs#L318) 只取首行，`check/emit-rust` 走 `verify`，`run/build` 走 `mir`。
- `f1279a9a8f` 记载 `plan-1527-dev` 专树实现 `3b8c7c3649`、终审 `f184a29439`。从该实现读 `tests/m9/constraints/{cases.json,solver.at,replay.py}` 的 12 个源例和 7 个图反控。人工模型只供独立预期。旧 SDK 的 check 全报 pending，混合例零跨度，两条嵌套例在 SDK 失败、独立 1509 Gen1 得 42。旧工具锁及期望原样保留。
- 用户已确认首批计划及 r2 测试准备。待 1533 交形参展开、1535 交检查与定位接口后接管实例模块、`semantic_driver.at` 和必要的 CLI 投影。1536 并行负责异步降糖与捕获，不改其文件。保留双轨、RACE 默认和五份手写源码。

## 5. 详细设计

1. 绑定模板声明、模块和源版本。在 `explicit_iargs`、`positional_arg_values`、`param_slot_for_type` 及记录模板使用点保留调用／类型应用范围、实际贡献的类型或值实参、声明槽、约束和有序实参。显式类型优先定位原类型实参，推断时沿绑定和注解路径定位值实参。没有值实参时记录真实上下文。去重不丢出现位置，重解析与再次展开核对原来源，禁止拿生成文本偏移或模板声明代填。
2. 对 `check_type_param_bounds` 和 `check_type_param_bounds_names` 统一保存逐槽依据。沿用名义声明及继承，区分成立、明确冲突、未知、预算耗尽。核 `spec_inherits` 深度及燃料终止，环保留依赖链，缺证、越界、耗尽不视作成立或已证冲突。保持绑定预算，禁止照搬模型的边数或单父限制。
3. 让 `verify` 和 `mir` 在已支持的模板上执行同一检查，保留显式工作表及 `AAC1047_NO_DESUGAR` 原语义。用 [location](../../aac/semantics/facts_report.at#L31) 和 1535 原始定位接口输出原模块与调用范围，首诊同时展示实参范围、声明槽、类型和缺失约束。保留 `ERROR` 行的码、模块、范围、阶段顺序及既有 CLI 字段。无新公开协议。内部按出现位置保留来源，不从自然语言反解。
4. 首个明确冲突仍报 `resolve/source.instances-bound`。普通 spec 形参、继承默认体、歧义、`#[with]`、错元数和推断冲突沿用原分类。错误不得产生可执行物、成功缓存或可求值事实。交 1538 已核声明、代换、版本、逐槽结果及失败来源。持久化命中、AA2R 后端新增能力与编辑器接入不在本案。合入后更新[产品分工](../design/strategy/v06-m9-m13-delivery-roadmap.md#m9-product)和[债务](KNOWN-DEBT-AND-RISKS.md) D-1527-01。

### 规范增量

| delta_id | 操作 | 目标 | 交付前后与理由 | 验收 |
|---|---|---|---|---|
| SD-01 | modify | `docs/specs/auto-ac/aac-instantiation-and-cte.md` §5 | 由约束错配码扩至逐槽状态、原调用和失败实参的文件内定位，明确两条模板路径和四入口拒绝边界 | AC-01、AC-02 |

沿用现有宿主诊断包络，不改变 `aac-service-boundary.md` 的协议与授权条件。

## 6. 测试设计

**T-00 独立准备。** 从本树原始 case 提取源码，保留末尾 LF。核对 1364 原始七例、混合调用及换序恢复的源文、槽和 UTF-8 半开区间，建立四入口首诊与失败保旧的判据，反控错位、错槽、旧诊断与错误产物。用 `python3 -B tests/m9/product/1534/replay.py --self-test` 核验用例及断言的区分能力。工具自检、历史样本与真实候选分列。不得使用在途上游 SDK 或手工填补产品事实。

**T-08 功能验证。** 用真实 Auto 实现重放 1364 原文和混合、换序、恢复，核重复点、实参和声明槽。对准生产求解入口核继承、缺边、环、未知和耗尽的结果。可在本树 `tests/m9/product/1534/` 和 `tests/aac-gen1/examples/` 增加观察实际生产路径的定向入口。仅用本树源码、锁和显式制备工具，分列改前缺口、通过与待接项。

以下为上游交付后的候选验证，尚未执行。按[共同门禁](../design/strategy/v06-m9-m13-delivery-roadmap.md#m9-gates)在含 1533、1535 的最新候选自举及重装 SDK，核源码、依赖锁、工具、目标与前端身份。`P=$HOME/autostack/plan-artifacts/plan-1534`，`CLI`、`SDK`、`AAC1053_GEN1_DIR` 用本案绝对路径，`OUT` 每轮取 P 下新目录。T-02 按真实候选补齐专测。

```bash
python3 -B scripts/m8_sdk_package.py --validate-sdk "$SDK"
python3 -B tests/m9/product/1534/replay.py --cli "$CLI" --sdk "$SDK" --out "$OUT"
cargo t ace-aac-syntax ace-aac-gen1 ace-facade
cargo test --offline --locked -p ace-aac-gen1-conformance --features spark-integration --test spark_gen1 --test spec_param_hir -- --test-threads=1
```

专测以 `"$CLI" --ace-impl=auto --sdk-root "$SDK" --cache-dir "$CACHE"` 加各子命令及 `--project "$PROJ"`，分别取 `check`、`run`、`build --out "$FRESH/app.elf" --verify-run`、`emit-rust --out-dir "$FRESH/rust"` 的原始 AAC 报告和 CLI 收据。另走 [AAC 工作表](../../tests/aac-gen1/examples/mir-hotspots/instances.py#L91)。拒绝轮核实际子进程，合法轮分列 AA2R 的真实到达阶段，未支持项不计成功。

| ID | 输入与可区分判据 | 验收 |
|---|---|---|
| V-01 | [1364 原始七例](../../crates/auto-lang/test/cases/language/15_generics/record-templates.case.ad#L935)。四正例 check clean，AAV、原生各得 42，嵌套两例核工具差异。三个负例分别锁 SecondOnly/First 槽 1、Plain/Second 槽 2、Lookalike/First 首冲突，均核当前原文切片与 `resolve/source.instances-bound`。 | AC-01、AC-02 |
| V-02 | 1527 mixed 删除 Beta 对 First 的声明、保留方法。仅 `choose(b, a)` 违约，调用 `471..483`、实参 b `478..479`，槽 1，Beta/First。换序并加中文注释后为 `460..472`、`467..468`。两合法调用隔离各得 42。恢复时三处 `453..465 / 478..490 / 503..515`，首尾同键、原文守卫得 42。 | AC-01、AC-02 |
| V-03 | 显式实参和推断对照，交换形参对 T/U 的引用次序，核槽号与实际来源分别正确。非零模块中放同名对照，核模块基址和版本。给嵌套例的 Box 显式提供原值的 `extra` 方法，先验合法，再仅撤销对 Derived 的遵从。定位 `Outer<Box<int>>` 及 `Box<int>`，合法 `Outer<Num>` 不受污染。 | AC-01 |
| V-04 | 将 1527 的充足／刚好／不足、缺边、未知、环和目标在环中映射到生产求解入口。按实际燃料核边界，缺边冲突，未知与环未决，耗尽单列资源拒绝，均无成功发布。核 [默认体与覆盖](../../crates/auto-lang/test/cases/language/15_generics/spec-methods.case.ad#L3324) 为 46、42，既有歧义仍为 `ambiguous-candidates`，[普通未遵从](../../crates/auto-lang/test/cases/language/15_generics/spec-dispatch.case.ad#L806) 仍为 `source.type-mismatch`。 | AC-01 |
| V-05 | 四入口同一混合反例均退出 1、首诊一致，不能以 pending、后端失败或启动失败替代。无新成功表、ABC、ELF、Rust 工程，无 AAV、原生桥、AA2R 启动。原输出预置成功件后核未被替换，恢复与干净目录一致。错槽、错版、字节错一位、冒用旧表或旧首诊均须触发断言。 | AC-02、AC-03 |

固定组覆盖语义装配、Gen1 与宿主。Gen1 两模式按 `debug`、`release` 同级放置，`M7_C1_DIR` 指向 P 下[同源三代认证收据](../../tests/aac-gen1/tests/m7_c1_three_gen_certification.rs#L92)所在目录，缺件或过期先显式制备。保留 Windows 专属测试条件，Spark 独立核 `spec_param_hir` 绕过展开的原口径。新增日常单例及包装含子进程与清理各 ≤10 s，制备及显式集成另计。work 跑定向及受影响组，review 独立复核，merge 核冻结并集。§9 记录指纹、首败、重放、排除数及准备／运行／清理时间。

## 7. 验收标准

- AC-01 · work　V-01～04 两条模板路径均能回查原始调用、实参、声明与约束，各状态有独立依据，无串槽、跨模块误用或错误归类。
- AC-02 · work　V-01/02/05 在同源产品候选验过四入口拒绝、合法执行、失败保旧及恢复，零回落。未完成的必验项不得转审。
- AC-03 · review　独立核冻结提交、V-01～05 原文和真实消费、负控、SD-01、固定组、告警与遗漏，审定 D-1527-01 关闭依据和 1538 交件。
- AC-04 · merge　复核冻结并集、合入身份、规范落地、下游交接、归档和守卫清理。

## 8. 执行步骤

从 Spark 已提交的 `master` 建 `~/autostack/.wt/lang-1534/auto-lang`、`plan-1534-dev`，登记 P、实际基面和同组只读依赖，不建链接。T-00、T-08 先行并保留原树。待 1533、1535 独立复审通过并合入后，同步含前置的主线，核对输入及接口变化，重放准备项，再执行 T-01。主检出仅簿记。

- [x] T-00 work · 独立于上游，仅写 `tests/m9/product/1534/`，完成 §6 测试准备及自检，记录可复用输入和未验项。不得改产品、例外表或提前签收 AC。
- [ ] T-08 work · 接 T-00。在 `aac/semantics/instances/` 的 solve、core、types 及 expand 的需求检查处实现每次调用及槽位的来源、记录应用位置和共用名义约束求解。保留明确冲突、缺证、环与预算耗尽的区别。保留现有工作表兼容路径，不改 1533 的 concrete_fn_text。按 §6 实跑定向正反控，保留独立提交，交 T-01 同步复验。
- [ ] T-01 work · 接 T-08 和 1533、1535。核前置提交、1527 输入、驱动及 CLI，按 §6 重放 V-01/02 改前结果，确定 §10 映射，AC-01。
- [ ] T-02 work · 接 T-01。在 `tests/m9/product/1534/` 补齐 `replay.py` 的产品接入与必要夹具，独立核 V-01～05 原文切片、工具与变异，AC-01/02。
- [ ] T-03 work · 接 T-02。修改 `aac/semantics/instances/instances_{solve,types,expand}.at` 的需求和类型使用来源，保留去重前逐处关联，核 V-02/03，AC-01。
- [ ] T-04 work · 接 T-03。统一同目录 `instances_core.at` 两个约束入口及继承遍历的状态与依据，核 V-01/03/04，AC-01。
- [ ] T-05 work · 接 T-04。接入 `tests/aac-syntax/semantic_driver.at` 的 `project_tail/expand_instances`，必要时调整 `crates/auto-lang-ace-host/examples/m8-aace-cli.rs` 投影。实跑 §6 与共同门禁，冻结 V-01～05 和交件，AC-01/02。
- [ ] T-06 review · 接 T-05。停写，在原树独立核 AC-03，定稿规范影响与交接版本。
- [ ] T-07 merge · 接 T-06。按共同门禁完成 AC-04，交 1538，归档并经守卫清理专树及材料，核终态。

## 9. 复审记录

2026-12-30 · `stage: new` · PLAN-1534 r1 · `outcome: pass`（仅编制）。用户同意立项，`next: work` 待确认 §1～8 并核两案合入。产品实施、验证及独立复审均未执行。

2026-12-31 · `stage: new` · PLAN-1534 r2 · `outcome: pass`。用户确认 1534、1536 测试工具和用例先行，1538、1539 仅整理验收输入。依据 `54d07862eb` 的 r1 与本次 §0、§6、§8 限定调整。`next: work` 仅 T-00，T-01 仍待 1533、1535 交付。

### 2026-12-31 · r2 · T-00 测试准备

`stage: work` · `outcome: pass`（仅 T-00）。Spark ARM64，`~/autostack/.wt/lang-1534/auto-lang`，`plan-1534-dev` 自 `master@0aa502be09650eb479a9ab47a0519d48ff6a425c` 分出。组内 detached Parser `ec94e23571`、Down `ec81459e1b`，Cargo.lock `4b2c13cc23f5…`。已登记 `P=$HOME/autostack/plan-artifacts/plan-1534`，设 `AUTO_PLAN_ARTIFACTS=$P`、`TMPDIR=$P/tmp`。保留在途树和材料。

- 提交 `bb340f9a1bb96e4069b63905243c732234059013` 仅含 `fixtures.py`、`replay.py`。Python 3.12.3，§6 自检退出 0，48/48，无排除。12 份源码、6 个正控、30 个反控，提取 0.000130162 s，脚本主体 0.002968142 s，含启动 0.043315425 s，无构建与资源等待。最慢单项 `new-s.abc` 0.000518184 s，清理计入各项。按 `git show 3b8c7c3649:tests/m9/constraints/cases.json` 独立核对 12 份摘要、21 处应用、40 槽，0.034 s。四入口断言用内存输入，未产生产品收据。
- 自检单项按脚本顺序计时（µs）。原七例 78.657/24.895/36.977/34.240/27.857/31.120/28.256，mixed/swapped/legal-x/legal-z/restored 11.424/9.600/4.768/4.288/9.809。四入口 8.848/4.912/3.791/2.880，零跨度、偏移、错模块、错阶段 4.577/2.815/2.624/2.448，回落与四类泄漏 1.504/2.512/2.288/2.384/2.448，旧报告、错退出 2.976/1.215。入口集合四项及正确冲突 2.832/0.832/0.768/1.616/0.992，位置、槽、类型、约束与错版八项 1.392/1.152/1.104/1.136/1.040/1.000/0.896/1.248。新建/改写 ABC 518.184/416.551，ELF 128.065/344.341，Rust 清单 181.491/406.486，工作表 110.433/278.004。
- 历史对照用已签 1510 SDK `2d33ca91844c…`，`--validate-sdk` 0.146 s。按 `scripts/m8_b4_safety_amp_verify.py::run_sdk_aac`，在 `$P/reference` 各建 `main.at`，inventory 取 main，分跑 verify/mir。mixed、swapped、restored 分别 0.105260/0.114369/0.190435 s，共 0.410225 s。旧 verify 三例均 pending，mir 两负例均 `0..0`，恢复产 1918 B ABC。另用 `first_conflict` 重读确认两项实际位置应为 `471..483`、`460..472`，0.000339 s。旧行为不计通过。
- `next: work` 等 1533、1535 联合合入，同树同步后从 T-01 开始。T-02 用真实记录填 `observed`，在首诊展示格式确定后补验实参范围、槽号缺失和错配，独立核 SDK、子进程及失败保旧。T-00 不覆盖 V-03/04 的生产求解、真实四入口、固定组、自举及正式复审。

2026-12-31 · `stage: new` · PLAN-1534 r3 · `outcome: pass`。按用户要求拆出原计划中独立的功能实现，沿用 r2 `075503a0f7` 的范围和 AC，T-00 结果保留。`next: work` T-08。共享资源与驱动、工具链联合认证、最终复审与合入均待原前置。

## 10. 待澄清事项

T-01 由诊断负责人核 1535 实际定位接口与多轮展开的来源映射。若前置阶段已拒绝环或未知类型，保留该阶段首诊，并用生产求解函数的独立输入验证 V-04。来源无法还原时先补齐传递再验收，禁止填入伪造坐标。
