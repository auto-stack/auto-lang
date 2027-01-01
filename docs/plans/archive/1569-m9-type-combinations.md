---
plan_id: PLAN-1569
status: archived
feature_name: m9-type-combinations
author: [Codex]
created_at: 2027-01-01
updated_at: 2027-01-01
plan_revision: 1
priority: P1
milestone: v0.6-M9
depends_on: [PLAN-1539]
supersedes_spec_components: [docs/specs/auto-ac/aac-instantiation-and-cte.md, docs/specs/auto-ac/aac-complete-semantics.md]
new_spec_components: []
touched_goals: []
affects: [auto-ac/aac-instantiation-and-cte, auto-ac/aac-complete-semantics]
current_step: 6
total_steps: 6
---

# [PLAN-1569] M9 · 类型组合、方法效果与实例依赖

## 0. 变更摘要

承接 1539 已验的查询与求值入口，将多参数约束、含所有权字段的记录、方法分派和异步调用放进同一受检工程。交 1570 冻结前复验。

## 1. 目标

同一声明不同代换各自得到正确的约束和效果。只改一个实际选中的方法体，依赖它的旧求值结果不可用，仍有效的签名可读。合法运行结果、错误实参和恢复后的读集均可从当前源码复核。

## 2. 架构方案

沿用 Auto 实例展开、受检 HIR 和事实页。原调用保存模块、版本、声明槽和贡献实参，求值重验选中的具体方法、实现选择依据及读集。保留 RACE 默认和现有诊断包络。

## 3. 技术栈

Spark Linux ARM64，Auto AAC/AAV、离线 SDK、Rust 宿主与 Python 3 定向测试。

## 4. 需求分析与背景调查

依据 [Design 86 §2.2](../design/86-v06-typed-instances-and-task-lifetimes.md#m9-final)、[最终批路线](../design/strategy/v06-m9-m13-delivery-roadmap.md#m9-final)和[模块总览](../specs/overview.md)。

- [实例规范 §6～8](../specs/auto-ac/aac-instantiation-and-cte.md)和[语义规范 §7～9](../specs/auto-ac/aac-complete-semantics.md)已约束调用点、借用及效果。[1538](../reports/plan-1538.md)验证 1364 的六版编辑。现有 [replay.py](../../tests/m9/product/1538/replay.py) 的 1370 输入是 460/470，尚不足以证明 440/450 中实例与方法选择的组合。
- 开工核 1539 最终读集和宿主实际派发记录。只用其已合入版本。与 M10 冻结值、反射案按文件协调，M10 可先准备消费者，本案不改公开反射或生成接口。

## 5. 详细设计

1. 从 [run_instance_pass_with_provenance](../../aac/semantics/instances/instances_expand.at) 跟至 [observe_bound](../../tests/aac-syntax/semantic_driver.at) 和 [build_checked_facts_page](../../aac/semantics/instances/checked_facts.at)。按声明、模块、有序代换和目标关联每次应用，核嵌套与跨模块展开后仍指向原文。
2. 在 `walk_fn_effects` 和事实页准入处核对具体接收者、选中实现版本和查找时的负依赖。经 `aac/driver/query.at` 与 `aac/store/store.at` 重开，分别核 1539 的签名和求值读者。视首处分歧修复，保持 1535 的所有权与 1536 的挂起事实。缺证、冲突、耗尽、旧代次不能签发纯度。
3. 交 1570 可重建的原文、编辑操作、应读依赖和适用后端清单。合入后在最终批路线记录实际覆盖。

### 规范增量

| delta_id | 操作 | 目标 | 行为变化与理由 | 验收 |
|---|---|---|---|---|
| SD-01 | modify | `docs/specs/auto-ac/aac-instantiation-and-cte.md` §8 | 从分项来源扩到跨模块、嵌套及异步组合，防同名实例串用 | AC-01 |
| SD-02 | modify | `docs/specs/auto-ac/aac-complete-semantics.md` §9 | 明确方法选择和体编辑对已证效果、签名读者和求值复用的不同影响 | AC-02 |

## 6. 测试设计

均未执行。按[共同门禁](../design/strategy/v06-m9-m13-delivery-roadmap.md#m9-gates)显式制备同源 CLI、SDK、双模式 Gen1 和三代收据，导出本案绝对路径。新增入口由 T-01 建立。

```bash
python3 -B scripts/m8_sdk_package.py --validate-sdk "$SDK"
python3 -B tests/m9/product/1569/replay.py --cli "$CLI" --sdk "$SDK" --out "$P/combinations"
python3 -B tests/m9/product/1538/replay.py --cli "$CLI" --sdk "$SDK" --out "$P/facts"
python3 -B scripts/aace-module-dependencies.py --check --check-m8-isolation
cargo t ace-aac-syntax ace-aac-gen1 ace-aac-incremental ace-comptime
```

用 `--ace-impl=auto` 驱动真实 check/run/build/emit-rust，按既有支持面取 AAV、原生、AA2R 产物和运行值。默认 RACE 另验，禁止显式路径回退。涉及宿主或降层时补 `ace-facade` 或 `ace-lowering`。工作和复审核定向项及受影响完整组，合入核冻结并集及批量到期。新增日常单例和包装含子进程与清理各 ≤10 秒，制备、集成单列。

| 项 | 实际输入、反控与观察 | 验收 |
|---|---|---|
| V-01 | [1088](../../crates/auto-lang/test/cases/language/15_generics/record-templates.case.ad#L438) 的 510、515、535 各得 42，525 同方法未声明仍拒绝。派生两模块同名记录，一边持有 `Box<Str>`，一边标量。分别显式、推断调用，先核均可读取，再仅撤一边的遵从。核具体绑定、槽和模块内 UTF-8 区间，合法侧不背错，失败无新产物。 | AC-01 |
| V-02 | [1370](../../crates/auto-lang/test/cases/language/17_async/tasks-actors.case.ad#L3019) 440 原文核同步与异步两次反序代换、输出 42/40/2/43 和结果 42。450 指向 `Plain(2)`、第二槽 Second，`resolve/source.instances-bound`，无执行或 must-not-run。分列原生 D-1144-01 和 AA2R 实际到达阶段，不以历史跳过代签。 | AC-01 |
| V-03 | [1364](../../crates/auto-lang/test/cases/language/15_generics/record-templates.case.ad#L1042) 三处两键。仅在中间调用选用的 `Beta.first` 增打印，保返回值，再恢复。核纯度及效果链只沿实际选择传播，运行时确见打印，受影响求值即使命中旧值亦不得执行或返回该值，签名查询无执行。用未选方法同宽编辑作对照。 | AC-02 |
| V-04 | 同工程加、删候选方法或遵从关系，故意重送旧关联、改依赖再重算页摘要，核 1538 真实准入与 1539 真实消费均不信错证。分别记录冷建、重开、撤权、恢复的读取及发布，恢复和新目录同源冷建一致。 | AC-02 |

## 7. 验收标准

- AC-01 work · V-01/02 的合法值、违规阶段、出现点、后端边界与原始调用对应。
- AC-02 work · V-03/04 在真实读取、授权及发布点观察到独立失效，旧良品未被错误替换。
- AC-03 review · 独立核 V-01～04、适用组、首次失败与修复、未覆盖项和 SD-01/02。
- AC-04 merge · 冻结复验后合回、沉淀规范、交 1570、归档并按守卫清理。

## 8. 执行步骤

确认后从含 1539 的 Spark `master` 建 `~/autostack/.wt/lang-1569/auto-lang`、`plan-1569-dev`。登记 `P=$HOME/autostack/plan-artifacts/plan-1569` 和组内只读依赖，主检出仅簿记。

- [x] T-01 work · 接 1539。核实 §4 接口，在 `tests/m9/product/1569/replay.py` 建 V-01～04 原始与变体对照，记录改前结果，AC-01/02。
- [x] T-02 work · 接 T-01。沿实例展开与语义驱动核实并补齐组合来源，重放 V-01/02，AC-01。
- [x] T-03 work · 接 T-02。核 `checked_facts.at` 和 1539 两个读者，补齐方法效果及失效，重放 V-03/04，AC-02。
- [x] T-04 work · 接 T-03。重建候选，执行 §6、1539 §6 受影响入口，冻结交件，AC-01/02。
- [x] T-05 review · 接 T-04。停写并独立核同一提交，问题回本树重验，AC-03。
- [x] T-06 merge · 接 T-05 通过。核并集及基面变动，合入、交接和清理，AC-04。

## 9. 复审记录

2027-01-01 · `stage: new` · PLAN-1569 r1 · `outcome: pass`（仅草案编制）。设计基面 `abb849267f`，Spark 取号 `a6e7ad563f`。已获规划授权，尚未实施或验收。`next: work` 须确认本案范围并核实前置交付。

### 2027-01-01 · T-01..T-04 候选冻结与验证回执（`plan-1569-dev@7755be1925`）

`stage: work` · `outcome: pass`（T-01～T-04 冻结，待 T-05 独立复审）。专树 `/home/zpm/autostack/.wt/lang-1569/auto-lang`，`plan-1569-dev@7755be1925f1756e1009432864f955bcdcef097e`（基于 `master@6f63d6b09c`，同级只读 `auto-parser@ff72b3c7535c`、`auto-down@ec81459e1b`）。

- **改前缺口与定向修复（8 文件，+1450/-23）**：（1）`aav/core/abc_decode.at` 补齐调度器准入对 `Record`/`RecordView` 与 `print`/文本指令的支持（保活 1537 全部借用逃逸拒绝），解决 1370 `440` `abc.verify.scheduler-operand`；（2）`aav/core/exec.at` 在运行期模式（`ct_mode == 0`）补齐 `exec_platform_io_call` / `exec_console_host_call` 控制台输出（严格保持 `ct_mode == 1` `cte.foreign-forbidden` 与 `EXTERNAL_CALLS=0`）；（3）`aac/semantics/instances/checked_facts.at` 在 `resolve_checked_call` 补齐 `direct_callee` 跨模块限定调用解析，闭合 1088 `535` 伪 `unknown`/`NEG-DEP`；（4）`aac/semantics/cte/cte.at` 匹配 `generic-call`，`semantic_driver.at` 为非根模块（`qmod_id > 0`）增设 module-0 桥接（零改 `core_hir.at`）；（5）`aac/semantics/instances/{instances_core,instances_solve}.at` 补齐 `use <mod>.<Type> as <Alias>` 跨模块别名类型解析；（6）新增 `tests/m9/product/1569/replay.py`。边界：`core_hir.at = 524,000 B <= 524,288 B`（未改）、`desugar_source.at = 429,081 B < 429,632 B`（未改）、`aace-module-dependencies` **0 违例**、5 份手写语法与默认 RACE 不变。
- **冻结产物摘要（`P=/home/zpm/autostack/plan-artifacts/plan-1569`）**：Debug SDK（`$P/pair01/sdk`，`sdk_digest=a5a88bc622fe…`，manifest `b87d73ce3d50…`）；静态 Gen2 SDK（`$P/gen2-v1/sdk`，`sdk_digest=3ea00565fbb2…`，manifest `4c142da4d4d0…`，含 C1 Gen2 `aac=ca26873454ad…` 与 `auto-parser-auto.elf=83cb900cbe05…`、post-1569 `aav=284acd3a40df…`、`aa2r=3dc58f850cfe…`）；三代 C1（`$P/m7-c1-v1`，`1921.82s`，收据 `29599fa93260…`，**Gen2 == Gen3 4/4 + 生成器 5/5 逐字节一致**，Boot 退出 `1128033384`，CL 821/821 零差 `647 PASS / 101 named_gap [26 M8-DIAG-TAXONOMY, 67 AC-SCOPE-PYTHON, 8 other] / 4 FAIL / 0 adapter_error / 69 no_paired`）。
- **验证与门禁结果**：`1569/replay.py --self-test` PASS（`0.0003s`）；双 SDK `1569/replay.py`（V-01..V-04）全绿：Debug **`6.724s <= 10s`** / Gen2 **`4.143s <= 10s`**，**0 语义差异**（V-01 1088 `510/515/535` AAV/Native 均 `42`、`525` 四入口原位拒绝、双模块同名 `Box<Str>` vs 标量显式/推导调用与双向单边撤权原位精准归因；V-02 1370 `440` AAV 输出 `42/40/2/43` 得 `42` `LIVE_ALLOCS=0`，`450` 四入口指向 `Plain(2)` 第二槽 `Second` `291..323` 零执行，Native `D-1144-01` 与 AA2R 如实分列；V-03 1364 仅改 `Beta.first` 增打印时仅 `Beta,Alpha` 变 `impure/console` 且拒热缓存、只读签名仍可读、`Alpha,Beta` 保 `pure` 热命中 `42`、`unused` 未选方法同宽对照零污染；V-04 候选方法与负依赖增删及重签篡改在 1538/1539 双端全拒、恢复与独立冷建一致）。上游双 SDK 回归：`1538` PASS（`6.453s`/`4.074s`）、`1539`（含 1533..1538）PASS（日常 `9.094s`/`5.660s`）；`m7_c1_three_gen_certification` **4/4**、`m7_aav_full_diff` **11/11**、`ace-aac-syntax` **13/13**、`ace-aac-gen1` **89/89**（13 excluded）、`ace-aac-incremental` **41/41**、`ace-comptime` **137/137**（5 项 Windows PE 排除如实单列）、默认 RACE clean。停止在冻结态，转 T-05 独立复审。

**2027-01-01 · T-05 第一轮独审 `needs_fix`。** [第一轮独审](../reviews/plan-1569.md#round1)（`plan-1569-dev@31f3144b23`）核 `7755be1925`：硬边界、三代固定点（4/4 + 生成器 5/5 零字节差、CL 821/821 零差 647 PASS）、双 SDK `1569`/`1538`/`1539`、`m7_aav_full_diff` 11/11 与 `ct_mode == 1` 严格 CTE 隔离均通过，SD-01/SD-02 元字段预审通过；但对抗探针检出 3 项阻断缺陷：（1）**F-01** `aav/core/abc_decode.at` 调度器验证器弱化 1537 借用追踪与操作数类型检查（`View(StrView)` 未追踪原槽借用、`op_platform_call` 漏校目标/实参类型与活借用、未在 `task_borrow_layout`/`task_borrow_step`/`term_return` 追踪 `Record`/`RecordView` 根与借用行，4/4 构造坏 ABC 在双 SDK 返回 `STATUS=OK`）；（2）**F-02** `instances_core.at::imported_type_alias_decl` 与 `nominal_node_code`/`resolve_type_code` 丢弃模块路径走全工程 `type_decl_row`，被未导入同名类型劫持；（3）**F-03** `semantic_driver.at:1089-1098` 非根 CTE 模块 0 桥接 `return <short_mod>.__aac_ct_eval()` 可被 `main.at` 同名函数劫持返伪值 `999` 或误派发 AAV；另附 NB-01～NB-03 清理项。转原树第 1/3 轮自动修复并全量重建复验后进入第二轮独立复审。

### 2027-01-01 · Round-1 阻断缺陷修复与 v2 候选冻结回执（`plan-1569-dev@ca8e670e79`）

- **冻结提交与修复要点**：在 `plan-1569-dev`（保留一轮评审 `31f3144b23`）上先提交冻结 v2 提交 `ca8e670e79`（10 文件 `+929/-175`，工作树 100% 干净，`NB-01` 38 个反斜杠临时目录已清）：**F-01** `aav/core/abc_decode.at` 拒绝 `View(StrView)`、严校 `op_platform_call` 目标（`i32`）与按流类实参类型且不覆写活借用行、全链补齐 `ty_record()` 根与 `ty_recordview()` 视图借用追踪（含 `Record -> RecordView -> FieldGet(StrView)` 多跳与悬空返回拒控），并在 `crates/av/tests/m7_aav_full_diff.rs` 新增 6 项构造绕过回归；**NB-02** 对齐 `op_host_call` 验证器与 `exec_console_host_call`（`{i32, bool, Str, StrView, char}`，拒 `f32`/`f64`，`char` 按 UTF-8 输出）；**F-02** 在 `instances_{core,solve,types,methods,expand}.at` 改为严格模块作用域 `find_type_decl_in_scope`（本模块 → 显式导入目标模块 → 唯一非模板回退）并修复未使用模板的 `instances_types.at` 剥离；**F-03** `semantic_driver.at` 改用无冲突显式别名 `use <qmod>.__aac_ct_eval as <unique_alias>` 桥接（`cte_pick_unique_bridge_alias`）；`tests/m9/product/1569/replay.py` 补齐 F-02/F-03 与 `mod_b` 撤权回归。边界：`core_hir.at = 524,000 B`（未改）、`desugar_source.at = 429,081 B`（未改）、`aace-module-dependencies` 0 违例。
- **v2 产物摘要（`P=/home/zpm/autostack/plan-artifacts/plan-1569`）**：新 `aav` `4458ea7d52d3…`；Debug SDK（`$P/pair02/sdk`，`sdk_digest=a198e942295c…`，manifest `6296ba9411e3…`）；静态 Gen2 SDK（`$P/gen2-v2/sdk`，`sdk_digest=a6df0ffa0af1…`，manifest `3b2086aaf9c8…`）；三代 C1 v2（`$P/m7-c1-v2`，`1612.36s`，收据 `e6043f977ead…`，**Gen2 == Gen3 4/4 + 生成器 5/5 逐字节一致**，Boot 退出 `1128033384`，CL 821/821 零差 `647 PASS / 101 named_gap [26 M8-DIAG-TAXONOMY, 67 AC-SCOPE-PYTHON, 8 other] / 4 FAIL / 0 adapter_error / 69 no_paired`）。
- **v2 全量门禁结果**：`m7_aav_full_diff` **12/12 PASS**（5 份一轮构造 ABC 均 `STATUS=REJECT STEPS=0`）；`1569/replay.py --self-test` PASS，双 SDK `1569/replay.py` 全通（Debug `7.136s` / Gen2 `4.407s <= 10s`，0 语义差异）；双 SDK `1538` PASS（`6.442s`/`4.122s`）、`1539`（含 1533..1538）PASS（日常 `9.869s`/`6.030s`）；`m7_c1_three_gen_certification` **4/4**、`ace-aac-syntax` **13/13**、`ace-aac-gen1` **89/89**（13 excluded）、`ace-aac-incremental` **41/41**、`ace-comptime` **137/137**（5 项 Windows PE 排除单列）、默认 RACE clean。停止在 v2 冻结态，转第二轮独立复审。

**2027-01-01 · T-05 第二轮独审 `needs_fix`。** [第二轮独审](../reviews/plan-1569.md#round2)（`plan-1569-dev@50caea2254`）核 `ca8e670e79`：首轮 `F-01` 原项、`F-02`（7/7）、`F-03`（5/5）、`NB-01..03`、双 SDK `1569`/`1538`/`1539`、C1 三代固定点与 `SD-01`/`SD-02` 均已闭合通过；仅余唯一阻塞项 **F-04**（严格限于 `aav/core/abc_decode.at`）：调度验证器在 `op_view`/`op_copy`/`op_move`/`op_clone`/`task_call`/`op_field_get`/`term_return` 仅按顶层 `ty_record`/`ty_recordview` 标签放行而未校验具体 `TypeId` 与嵌套字段布局，且 `op_text_display` 漏检源操作数类型（11 份构造 `DEEP_*.abc` 绕过验证，Rust `ace_av_core::verify_abc_bytes` 在 `STEPS=0` 全拒）。转原树第 2/3 轮定向修复并重建 `aav` 与双 v3 SDK 后进入第三轮独立复审。

### 2027-01-01 · Round-2 F-04 定向修复与 v3 候选冻结回执（`plan-1569-dev@04eac29225`）

- **冻结提交与最小修复面**：在 `plan-1569-dev`（保留二轮评审 `50caea2254`）提交 `04eac29225`（仅 2 文件，**零改 `aac/` 与 `semantic_driver.at`**，`git status -s` 100% 干净，`aace-module-dependencies` 0 违例）：`aav/core/abc_decode.at`（+81/-7）新增有界 `record_types_match(types, aux, got_ty, want_ty, allow_view, depth)`（最大深度 8、全路径越界检查）并在 6 处记录传输/投影位点强制精确 `TypeId` 与字段布局一致，同时在 `op_text_display` 严校源操作数类型仅限 `{i32, bool, char, Str, StrView}`；`crates/av/tests/m7_aav_full_diff.rs` 新增 9 项 F-04 构造绕过双轨对齐回归。
- **v3 产物与全绿验证（`P=/home/zpm/autostack/plan-artifacts/plan-1569`）**：新 `aav` `$P/pair03/aav/aav`（`893ca5417be9…`）、Debug SDK `$P/pair03/sdk`（`sdk_digest=4756a3d8217a…`，manifest `3cb01fe83ba6…`）、Gen2 SDK `$P/gen2-v3/sdk`（`sdk_digest=2b1c1ee2d988…`，manifest `99f42dfd393e…`，复用未变的 v2 C1 `aac` 与 `auto-parser-auto.elf`）；全部 11 份二轮 `DEEP_*.abc` + 5 份一轮 `probe_*.abc` + 14 份二轮借用/平台调用探针均返回 `rc=3, STATUS=REJECT, CODE=abc.verify.scheduler-operand, STEPS=0, LIVE_ALLOCS=0`；`m7_aav_full_diff` **13/13 PASS**（`0.14s`）；双 SDK `1569/replay.py` 全通（Debug `6.962s` / Gen2 `4.470s <= 10s`，0 语义差）；Gen2 `1538` PASS（`4.060s`）、Gen2 `1539`（含 1533..1538）PASS（日常 `5.860s <= 10s`）。停止在 v3 冻结态，转第三轮聚焦独立复审。

**2027-01-01 · T-05 第三轮独审 `needs_fix`。** [第三轮独审](../reviews/plan-1569.md#round3)（`plan-1569-dev@bdc26d4bf3`）核 `04eac29225`：`F-04` 已 100% 闭合（15/15 边界探针 + 11/11 二轮 + 5/5 一轮探针均在 `STEPS=0` 拒绝，`m7_aav_full_diff` 13/13，双 SDK `1569`/`1538`/`1539` 全绿）；逐行审计发现 1 处残留借用逃逸 **F-05**（`aav/core/abc_decode.at:2038-2047` `op_aggregate` 仅禁 `ty_closure()` 而放行 `StrView`/`RecordView`/`MutRef`/`Place`/`Fn` 字段装入 `Record`，3 份构造探针 `R3_16`/`R3_16b`/`R3_17` 绕过返回 `STATUS=OK`，Rust `mir_verify` 均在 `STEPS=0` 拒 `mir.field-borrow`），另附非阻塞 `NB-04`（同名异构名义匹配）。转原树第 3/3 轮定向修复后进入第四轮聚焦终审。

### 2027-01-01 · Round-3 F-05/NB-04 定向修复与 v4 候选冻结回执（`plan-1569-dev@ef213cf72c`）

- **冻结提交与最小修复面**：在 `plan-1569-dev`（保留三轮评审 `bdc26d4bf3`）提交 `ef213cf72c`（仅 2 文件，**零改 `aac/` 与 `semantic_driver.at`**，`git status -s` 100% 干净，`aace-module-dependencies` 0 违例）：`aav/core/abc_decode.at`（+95/-15）新增 `record_leaf_allowed` 严格白名单与三色 DFS `record_fields_valid`（拒借用/令牌/函数/闭包字段及循环记录图，并在 `task_function` 全槽/返回类型与 `op_aggregate` 双点强制校验），同时在 `decode_abc_bytes` 计算 `(owner_module, record_name, field_names...)` 双 31-bit 名义哈希并在 `record_types_match` 闭合 `NB-04`；`crates/av/tests/m7_aav_full_diff.rs` 新增 4 项 F-05/NB-04 双轨对齐回归。
- **v4 产物与全绿验证（`P=/home/zpm/autostack/plan-artifacts/plan-1569`）**：新 `aav` `$P/pair04/aav/aav`（`0a3c7ac2c256…`）、Debug SDK `$P/pair04/sdk`（`sdk_digest=70124d2ec0fc…`，manifest `854cf98af014…`）、Gen2 SDK `$P/gen2-v4/sdk`（`sdk_digest=5193049087ff…`，manifest `09f5b97eb3d9…`，复用未变的 v2 C1 `aac` 与 `auto-parser-auto.elf`）；一/二/三轮全量坏探针（5/5 + 11/11 + 14/14 + 3/3 F-05 + 1/1 NB-04 + 15/15 F-04）均返回 `rc=3, STATUS=REJECT, STEPS=0, LIVE_ALLOCS=0`，全部正向对照通过；`m7_aav_full_diff` **14/14 PASS**（`0.22s`）；双 SDK `1569/replay.py` 全通（Debug `7.323s` / Gen2 `4.554s <= 10s`，0 语义差）；Gen2 `1538` PASS（`4.003s`）、Gen2 `1539`（含 1533..1538）PASS（日常 `5.920s <= 10s`）。停止在 v4 冻结态，转第四轮聚焦独立终审。

**2027-01-01 · T-05 第四轮独审 `pass` 与 T-06 合入归档。** [第四轮独立终审](../../reviews/plan-1569.md#round4)（`plan-1569-dev@f12c2d30de`，核 `ef213cf72c`）：F-05 与 NB-04 彻底闭合，75/75 探针全绿（67 畸形 `STEPS=0` 拒 + 8 正向对照 `OK`），`m7_aav_full_diff` 14/14，双 SDK `1569` `7.454s`/`4.404s` 零差，Gen2 `1538` `4.025s`、Gen2 `1539` 日常 `5.848s`，SD-01/SD-02 核准。已无冲突变基并 `--ff-only` 合入 `master@adb09a1704`，变基后 Gen2 `1569/replay.py` 实测 `5.583s` 通过，已沉淀 SD-01/SD-02、交付[报告](../../reports/plan-1569.md)并更新双路线图，转归档与守卫清理。

**2027-01-01 · 守卫清理回执。** 已按无保留持有的守卫清单移除专树组 `/home/zpm/autostack/.wt/lang-1569`、分支 `plan-1569-dev` 与临时产物目录 `/home/zpm/autostack/plan-artifacts/plan-1569`，回收 **36.13 GiB**（`126,689` 文件，耗时 `7.248s`），并更新 `plan-artifacts/.retention/policy.json` 状态为 `deleted`（绑定 `archived_commit=8176b14629`）。

## 10. 待澄清事项

T-01 由实例负责人先核 440 的实际 AAV/AA2R 支持面及 1539 准入范围。若求值入口仅接标量，以同一具体实例的标量读者验 V-03，仍保留异步原例和运行时效果证明。新退化须定位修复，既有未覆盖项按原责任单列。
