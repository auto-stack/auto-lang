---
plan_id: PLAN-1569
status: executing
feature_name: m9-type-combinations
author: [Codex]
created_at: 2027-01-01
updated_at: 2027-01-01
plan_revision: 1
priority: P1
milestone: v0.6-M9
depends_on: [PLAN-1539]
supersedes_spec_components: []
new_spec_components: []
touched_goals: []
affects: [auto-ac/aac-instantiation-and-cte, auto-ac/aac-complete-semantics]
current_step: 0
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

- [ ] T-01 work · 接 1539。核实 §4 接口，在 `tests/m9/product/1569/replay.py` 建 V-01～04 原始与变体对照，记录改前结果，AC-01/02。
- [ ] T-02 work · 接 T-01。沿实例展开与语义驱动核实并补齐组合来源，重放 V-01/02，AC-01。
- [ ] T-03 work · 接 T-02。核 `checked_facts.at` 和 1539 两个读者，补齐方法效果及失效，重放 V-03/04，AC-02。
- [ ] T-04 work · 接 T-03。重建候选，执行 §6、1539 §6 受影响入口，冻结交件，AC-01/02。
- [ ] T-05 review · 接 T-04。停写并独立核同一提交，问题回本树重验，AC-03。
- [ ] T-06 merge · 接 T-05 通过。核并集及基面变动，合入、交接和清理，AC-04。

## 9. 复审记录

2027-01-01 · `stage: new` · PLAN-1569 r1 · `outcome: pass`（仅草案编制）。设计基面 `abb849267f`，Spark 取号 `a6e7ad563f`。已获规划授权，尚未实施或验收。`next: work` 须确认本案范围并核实前置交付。

## 10. 待澄清事项

T-01 由实例负责人先核 440 的实际 AAV/AA2R 支持面及 1539 准入范围。若求值入口仅接标量，以同一具体实例的标量读者验 V-03，仍保留异步原例和运行时效果证明。新退化须定位修复，既有未覆盖项按原责任单列。
