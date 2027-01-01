---
plan_id: PLAN-1485
plan_revision: 2
status: done
feature_name: ace-native-emission-reuse
author: [Codex]
created_at: 2026-12-26
updated_at: 2027-01-02
priority: P1
depends_on: [PLAN-1520, PLAN-1521]
supersedes_spec_components: []
new_spec_components: []
touched_goals: []
affects: [auto-ac/linux-native-platform, auto-ac/aac-service-boundary]
current_step: 6
total_steps: 6
---

# [PLAN-1485] AACE · 在一次 Bridge 请求内复用集合函数的发射状态

## 0. 变更摘要

**调整，r2 待确认。** 保留 ISA、布局与 Cranelift 上下文三项独立实验。把原先的 Rust 种子制备改为 AAC 自举及工程构建真正调用的 Spark 集合发射路径。只在同一次串行请求内复用。

## 1. 目标

缩短 AACE 生成下一代编译器和编译用户工程的总等待时间，量出每项节省及常驻内存代价。逐函数保持入参、错误顺序、导入、重定位、运行值和清理责任。

## 2. 架构方案

Auto AAC 生成 ABC → Bridge 校验整包、拆分函数、全体准入 → 按原次序发射独立 ELF 对象 → 原 AR01 → 宿主链接并执行。保留逐次新建对照。只在受检单元及配置的有效期内持有状态，不共享到另一个请求或线程。

## 3. 技术栈

Spark Linux ARM64，Auto AAC、Rust 的 `ace-aac-bridge` 和 `ace-native`、锁定版 Cranelift、ELF64、LLD。只改 auto-lang，保持 AQ01/AR01、ABI、授权和资源上限。产品默认、认证及 M8.5 切换均沿用原责任。

## 4. 需求分析与背景调查

[Design 85](../design/85-aace-native-optimization.md) · [顺序](../design/strategy/v06-ace-performance-roadmap.md#order) · [规范总览](../specs/overview.md) · [AAC 服务](../specs/auto-ac/aac-service-boundary.md) · [Linux 原生](../specs/auto-ac/linux-native-platform.md) · [M8 CLI](../guides/m8-aace-cli-and-sdk.md)

- `master@2753f8ddfe` 的 `tests/aac-gen1/src/bin/gen-next.rs::run_for_target` 将 Spark 的 NativeCollections 请求改送 NativeHostedCollections。`crates/auto-lang-ace-host/examples/m8-aace-cli.rs::route_abc_header` 把 profile 4/6 送 hosted，标量走 NativeObjects。按实际请求分组。1483 的种子配置与 `closures_lower.rs` 计时只能提出假设。
- `crates/aac-bridge/src/execution.rs::spark_collections_objects` 先 `split_units` 并全体准入，再计算模块错误通道与调度表，逐个请求 `crates/native/src/collections_lower.rs` 发射。后者的 `admit_layouts_lane(hosted, language_program)` 在普通通道两次均为 `(false,true)`，托管通道先 `(true,false)` 再 `(true,true)`。发射分别调用 `make_isa_for_target` 和 `make_isa_for_target_speed`。两类配置及两次托管判定不得混同。
- 接 [1520](1520-aace-native-baseline.md) 的同源负载、[1521](1521-aace-bridge-codegen.md) 的配置核验结论。若候选配置被否决，固定实测原配置。与 1486、1488、1489 串行修改共同入口。1483 和 1490 保持原专树与任务。

## 5. 详细设计

1. 量原路每种有效配置的调用次数、时间和在途字节，分解准入、ISA、上下文、CLIF、机器码、对象与链接。冻结输入、峰值预算和[选型判据](../design/strategy/v06-ace-performance-roadmap.md#gates)。将插桩与正式计时分开。仍需执行的检查不得计入可省上限。
2. **ISA** 在 `emit.rs` 和 `collections_lower.rs::emit_admitted` 之间传递请求内的只读句柄。按真实目标、CPU 特性、ABI、PIC、有效 flags 与分配器分组，逐单元核实际 ISA。包装、shim 和支持对象保持原路。
3. **布局** 保持完整准入次序。仅当受检单元、MIR 内容、模式、授权、有效判定参数和布局版本均相同，才借用与单元绑定的只读描述符。托管的两组参数不同，保留两次检查。计入延长持有期的峰值。
4. **上下文** 每函数新建 ObjectModule 和符号表。只有构造器 finalize 成功、模块完成定义且清理上下文后才试复用临时存储。重建签名、栈槽、块、导入、字面量和重定位。中断或失败丢弃状态，测大函数后容量残留。
5. 在 1521 的隔离实验范围逐项开关，再测合格组合。即使配置变更全被否决，也沿用 1521 的受控入口固定原配置。无对象缓存、并行和中端候选干扰。按真实负载分别建议保留或撤销，向 1486 交单元准入与发射边界，更新专题路线。

### 规范增量

无。单次请求的内部资源持有方式变化，既有服务格式、错误语义、布局准入与对象身份不变。

## 6. 测试设计

全部待执行。按 [M8 指南 §3](../guides/m8-aace-cli-and-sdk.md) 在本案根 `$P` 重建工具、运行库及隔离 SDK。按 1520 准备同源父代和工程，显式指定本树 Bridge 和各轮绝对路径，关闭 gen-next 整包缓存与种子捷径。实验组的 gen-next 由驱动另传 1520 拟设的 `--experiment-parent "$RECEIPT"`。T-02 拟在 `crates/aac-bridge/tests/conformance.rs` 增加 Spark 集合请求，T-04 拟为 1520 驱动增加 `emission` 套件。

| 用例 | 入口与反控 | 判定 |
|---|---|---|
| V-01 · AC-01 | 同一配置大小函数交替，普通与托管分别请求，再切回原配置。故意错配首单元实际 ISA | 逐对象生效值符合独立预期，错配无对象发布。统计真实构造数和复用数，分列容量回收 |
| V-02 · AC-02 | 用真实平台导入及同模块无导入单元，切换普通与托管。更改能力、槽号或布局来源 | 合法托管仍可运行，普通拒绝平台导入，能力不符报 `bridge.capability`，非法槽和过期描述符不能发射。不得绕过全体准入 |
| V-03 · AC-02 | 多函数含集合、文本、不同调用签名。构造中途注入失败及真实取消，再发合法请求 | 首错、清理、原已验件与重试均正确。相同输入同 nonce 对比全部函数对象的机器号 183、符号、节、重定位和实际链接结果，另验越界陷阱和资源余额 |
| V-04 · AC-03 | `gen-next --target linux-arm64 --no-cache --compiler-entry` 实编及子编译器的 42 探针，另去掉 --compiler-entry 冷建 Boot 并核 `expected_boot_reduction()`，显式 M8 CLI `--ace-impl=auto build --verify-run` 复建原 42 工程和新增集合工程 | 逐项核 ABC、模式、对象及运行值。至少在下一代编译和一个用户工程证实真实集合发射，标量 42 仅作回归。分别计编辑、拒绝、撤销、整批、峰值与冷建 |

~~~bash
cargo t ace-native ace-aac-bridge ace-aac-gen1
cargo test --offline --locked -p ace-aac-bridge --test conformance -- --test-threads=1
cargo build --offline --locked --profile runtime-dev -p ace-collections-runtime -p ace-text-runtime -p ace-sched-runtime
M35_RUNTIME_DIR="$PWD/target/runtime-dev" cargo test --offline --locked -p ace-native --test spark_runtime_1404 collection_error_cleanup -- --ignored --exact
python3 -B scripts/aace_native_cycle.py --suite emission --root "$P"
~~~

运行库用例只旁证清理。核注册和实际选中数，平台排除、工具受限、失败与重放单列。若改动 CLI 补 `cargo t ace-facade` 和显式例程复建。

## 7. 验收标准

- **AC-01 · work** 逐项证明少做的工作。启用 ISA 复用时每请求每种配置至多构造一次函数 ISA，布局只省同条件的重复计算，成功序列上下文构造数确实下降。
- **AC-02 · work** V-02/03 全部适用正反例符合预期，零跨单元串用、错件消费、权限扩大或资源泄漏。任何未解释差异阻止采用。
- **AC-03 · work** V-04 按同版 A/A 噪声与 D、B 分场景判定。D 编辑 P90 或峰值下降 ≥15%，另一项与冷建各退 ≤5%。B 重建批中位下降 ≥10%，峰值退 ≤5%。可省上限已足以否决时只核原路和定量依据，未实施检查具名不适用。缺测不得判否决。
- **AC-04 · review** 独立重算各项贡献并重放异域准入、失败后重试和代表性真实发射。核遗漏、债务、警告、格式与 Spec 影响。
- **AC-05 · merge** 冻结受影响组并集及实际消费验证，记录执行、排除、用时、提交、结论与清理。

## 8. 执行步骤

r2 获确认后从 Spark 已验 `master` 建 `~/autostack/.wt/lang-1485/auto-lang`、`plan-1485-dev`。登记 `$P=~/autostack/plan-artifacts/plan-1485` 与任务，簿记留主检出。

- [x] T-01 work · 接 1520、1521。复核 §4 入口与 `emit.rs`，冻结 V-01/04 原路、上限与预算，AC-01/03。
- [x] T-02 work · 接 T-01。在 `execution.rs` 与 `collections_lower.rs` 逐项核 ISA 与布局传递，V-01/02，AC-01/02。
- [x] T-03 work · 接 T-02。在 `emit_admitted` 核成功复位和失败丢弃，V-03，AC-01/02。已定量否决的项只核原路。
- [x] T-04 work · 接 T-03。在 `scripts/aace_native_cycle.py` 复验组合和撤回，运行 §6 适用组与 V-01～04，AC-01～03。
- [x] T-05 review · 接 T-04。同树独立复核冻结提交与 §7 结论，AC-04。
- [x] T-06 merge · 接独立通过。执行 AC-05、核批量到期，合回 master、更新路线与报告、归档，守卫 clean 后清理专树与材料并对账。

## 9. 复审记录

- `stage: new` · `PLAN-1485 r1` · `outcome: pass`（草案）· `next: work`（当时待确认及 1483 结论）。原快照 `00e2119348`，调查基面 `595d7013f1`。原批获确认，未实施、未实测、未复审。旧路径停止调度。
- `stage: new` · `PLAN-1485 r2` · `outcome: pass`（仅编制）· `next: work` 须先确认 r2 及核验 §4 两案交付。用户已决定转向 AACE，本案未获实施授权。确认时登记批准快照。
- 2027-01-02 · `stage: work` · `PLAN-1485 r2` · `executing` · T-01。用户授权 `/goal` 继 PLAN-1583（`master@50fd4a5cfa`）后按序推进 `1485 → 1486 → 1488 → 1489`；从 `master` 建立专树 `/home/zpm/autostack/.wt/lang-1485/auto-lang`（分支 `plan-1485-dev`）与唯一材料根 `P=/home/zpm/autostack/plan-artifacts/plan-1485` 并登记 `.retention/policy.json`。
- 2027-01-02 · `stage: work` · `PLAN-1485 r2` · `execution_done` · T-01～T-04（冻结提交 `plan-1485-dev@9aef16a052`，**定量否决全部三项复用候选并维持已验原路**）。在 Spark `cpu15-18` 实测 79 模块 `compiler-1/s.abc`（4,137 单元，冷建 `353.53 s`，Bridge `66.56 s`）与 `boot-1/s.abc`（160 单元）：Cranelift `define_function` 占发射 `93.01%`（`57,328.43 / 61,637.03 ms`）；`make_isa × 4137` 仅 `18.55 ms`（冷建 `0.0053%`）、托管布局两组参数不同可省上限 `0.00%`（普通布局上限亦仅 `0.475%`）、`Context+FBC` 复用实测仅省 `89.83 ms`（`-0.15%` 发射 / `-0.025%` 冷建，且 `VmHWM` 反增 `+536 KiB`），三项合计远低于 B `≥10%` 与 D `≥15%`（D 上限 `0.034%`）门槛。已撤回临时探针保持 `collections_lower.rs` 与 `execution.rs` 原路零增复杂性，补齐 `conformance::spark_emission_reuse_original_path_v02_v03`、`scripts/aace_emission_reuse_ceiling.py`（`--suite emission`）与 `test_aace_emission_reuse_ceiling.py`，全部 §6 适用套件通过。交付 T-05 独立终审。
- 2027-01-02 · `stage: review` · `PLAN-1485 r2` · `verdict: pass`（[docs/reviews/plan-1485.md](../reviews/plan-1485.md)，合入后 `caacaf6de9`）。
- 2027-01-02 · `stage: merge` · `PLAN-1485 r2` · `done` · fast-forward 合入 `master@caacaf6de9`，发布 [docs/reports/plan-1485.md](../reports/plan-1485.md)，更新专项路线，归档至 `docs/plans/archive/1485-ace-native-emission-reuse.md`，并完成专树、分支与材料目录守卫清理。

## 10. 待澄清事项

T-01 由 Bridge 负责人确认实际配置及可复用上限。若缺受控配置入口，先补验 1521 的交付。不能验证身份或恢复正确性时暂停相应候选并记录缺口。
