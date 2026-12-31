---
plan_id: PLAN-1521
status: executing
feature_name: aace-bridge-codegen
author: [Codex]
created_at: 2026-12-28
updated_at: 2026-12-31
plan_revision: 2
priority: P1
depends_on: [PLAN-1520]
supersedes_spec_components: [docs/specs/auto-ac/aac-service-boundary.md]
new_spec_components: []
touched_goals: []
affects: [auto-ac/aac-service-boundary, auto-ac/linux-native-platform]
current_step: 3
total_steps: 6
---

# [PLAN-1521] AACE 共享 Bridge 的代码生成配置与真实消费

## 0. 变更摘要

**r2 已确认，Spark 执行中（2026-12-31）。** 1520 r3 与 1540 r2 均已合入主线并归档；按用户 `/goal` 授权在当前已验 `master` 推进本案。把配置对照放到 AAC 用户工程和自举真实调用的 Bridge 上，建立按实际通路核验的实验入口。保留现有 AQ01/AR01、普通工具链与公开模式。T-04 计量沿用 1520 r3 共用绑核窗口（`--pinned-cores`、`taskset -c 15-18`，保留默认严格模式并如实记录外部负载观测）。

## 1. 目标

同一 ABC、同一角色只改变一个后端选项。核实实际 ISA、对象、链接与运行结果，给出日常和批量独立取舍。为后续发射、缓存、驻留与并行实验提供独立开关与身份边界。

## 2. 架构方案

受信实验宿主 → 核准的实验 Bridge 进程 → 原生授权与 ABC 复验 → 集合函数发射器 → 既有 AR01 → 父侧核本次请求及有效配置 → LLD。只有集合函数对象进入配置试验。标量、外部 provider、包装、shim、CT 维持原实现并作对照。

## 3. 技术栈

仅 auto-lang，Spark Linux ARM64、Rust 共享 Bridge、Cranelift、regalloc2、LLD。复用 AACE 的 Auto 编译器、[M8 CLI 与 SDK](../guides/m8-aace-cli-and-sdk.md) 和 gen-next，禁止另改 RACE 编译链。

## 4. 需求分析与背景调查

[Design 85](../design/85-aace-native-optimization.md) · [专项顺序](../design/strategy/v06-ace-performance-roadmap.md#order) · [计量与取舍](../design/strategy/v06-ace-performance-roadmap.md#gates) · [总览](../specs/overview.md) · [AAC 服务](../specs/auto-ac/aac-service-boundary.md) · [代际认证](../specs/auto-ac/aac-certification.md)。基面 `master@2753f8ddfe`，实施前在当前已验主线复核。

- 接 [1520](archive/1520-aace-native-baseline.md) 的真实父代、两类工程与原路结果。1540 已定量否决并恢复原路（[1540 报告](../reports/plan-1540.md)），1491 零规则未启动，中端规则保持关闭。沿用 1483 的单因素方法和负控，不套用其配置优劣。
- `crates/auto-lang-ace-host/examples/m8-aace-cli.rs` 的 route_abc_header 将 profile 4/6 发往 native_hosted_collections，invoke_sdk_bridge 直接启 worker。现有代码核帧校验和与单元摘要。实验采信前还要像 `crates/aac-bridge/src/worker.rs` 一样核 ID 与 request_hash。`tests/aac-gen1/src/bin/gen-next.rs` 通过 Client 自举，Spark 会把 NativeCollections 改为 hosted；stage2 整包命中可跳过发射。
- `crates/aac-bridge/src/execution.rs::spark_collections_objects` 调用 `crates/native/src/collections_lower.rs`，托管函数用 make_isa_for_target_speed，普通集合用 make_isa_for_target。`emit.rs` 两者都没有显式指定分配器。必须读取有效值。普通集合若仅能由服务用例覆盖，单独报告。

## 5. 详细设计

1. **身份边界。** 由实验驱动从白名单构造不可变参数，在实验 CLI、gen-next、Client 和 Bridge 共同绑定本次请求、工具摘要、目的、目标/ABI、CPU、权限、预算、代码生成选项、规则版本、运行库和输入。拟增内部实验 worker 启动方式与独立执行记录，沿用原帧；未显式选择的进程不读实验设置。不允许 Auto 源、AQ01 输入、继承环境或不匹配工具控制选项或输出根。保持原版认证、默认和 SDK 清单严验。
2. **单因素。** 先以正常入口和显式同值实验各发一次，核目标、默认分配器、逐函数选项与真实对象。固定实测分配器，单改 speed/none；再固定原有效优化级，单改 backtracking/single_pass。读回不同于预期、缺单元或不支持请求则拒绝该候选，保留原始原因和无发布证明。MIR 规则和其他优化固定关闭。未改变的包装和 runtime 单列。
3. **证明消费。** 在实际构造 ObjectModule 处读 ISA，核有序符号、对象、wrapper、nonce、链接输入与执行。实验客户端检查回复 ID、AQ01 请求内容摘要和独立配置记录，逐段拒绝错件。用实际父件重算 stage1，发射身份进入 passes、请求和 stage2 键及实验目录，强冷关闭 seed 与整包命中；另测 A→B→A 同根失效。现有 load_stage1_cache / load_stage2_cache 按相邻元数据核载荷；实验恢复须从本轮可信输入和独立生产记录核键与用途、ABC、单元表、长度、符号、wrapper、运行库及对象摘要，不匹配时拒用并重建，重开验证修复。私有上下文只由受信宿主下发，1486 再接对象库。拒绝工具或配置串用，不能回落原配置掩盖失败。
4. **独立选型。** 分别记录发射、整轮、内存、代码段、对象、同等剥符号 ELF 与运行差异。计数轮与计时轮分开，保留必要的身份核验并计入真实成本。按路线 D/B 区分有净收益、限场景和否决。保留受控对照入口供后续实验，即使所有非默认选项均未获推荐。将结论写回专项路线与后端设计。

### 规范增量

| delta_id | add/modify/retire | target | before/after | rationale | acceptance IDs |
|---|---|---|---|---|---|
| SD-01 | modify | docs/specs/auto-ac/aac-service-boundary.md | 在原 Bridge 合同之外列出隔离的实验配置、实际 ISA 与请求绑定、关闭和拒绝行为 | 让后续实验能确认实际采用并隔离错件 | AC-01、AC-02 |

## 6. 测试设计

全项待执行。按 1520 用本案 `$P` 重建预备输入。T-02 拟新增 Bridge conformance 负控与 CLI 实验校验，T-03 接入 configs。普通 Client 及 CLI 与实验入口分测。实验组的 gen-next 由驱动另传 1520 拟设的 `--experiment-parent "$RECEIPT"`。

```bash
cargo test --offline --locked -p ace-aac-bridge --test conformance
cargo test --offline --locked -p ace-aac-gen1-conformance --bin gen-next stage2_cache_roundtrip_and_tamper_rejection
cargo build --offline --locked -p auto-lang-ace-host --example m8-aace-cli
python3 -B scripts/aace_native_cycle.py --suite configs --root "$P"
python3 -B scripts/aace-module-dependencies.py --check --check-m8-isolation
cargo t ace-native ace-aac-bridge ace-aac-gen1 ace-facade
```

| 用例 | 判别方式 | 关联 |
|---|---|---|
| V-01 | SDK 标量 42 与集合 42、Compiler 和 Boot 子代、普通集合服务。逐函数对账，故意改首单元优化级或分配器，核错位序号、无错误发布，普通入口保持原值 | AC-01 |
| V-02 | 相同合法 ABC 更换配置，调换两份内部校验均正确的回复、改工具或选项声明、换 SDK、缩权。两宿主均须在链接前拒绝，完整同根切回能用。对 gen-next 另将合法缓存与元数据整套换键，替换单元表或运行库，核旧件未送链、重建与再次命中。改 AR01 ID 和 request_hash 分别验证 | AC-01、AC-02 |
| V-03 | 每配置用 1520 编辑及撤销 42→43→42、错误名、签名、溢出、除零、集合清理和自举探针。核原始 ABC 一致、结果与首诊、退出、零残留；check、run、CT、AA2R、正式准入和未启用组无污染 | AC-02 |
| V-04 | 原路 A/A 及逐因素 D/B；重建和暖批分列，缺发射的整包命中不可计入发射提速。回放最差项与恢复 | AC-03 |

若 ace-native 的平台准备仍受限，记录未跑，按[1482 报告](../reports/plan-1482.md)及实际新函数补 Spark 定向覆盖，不计整组通过。

## 7. 验收标准

- AC-01 · work　V-01/02 两类宿主命中目标发射器，采信行 100% 按实际 ISA 和请求对账，非适用对象独列，负控全部检出。
- AC-02 · work　V-02/03 合法通路零语义差异、错件、旧件顶替或授权扩大。A→B→A 与失败后真实重开保持正确。
- AC-03 · work　V-04 记录逐因素数据与噪声。D 或 B 通过且超噪声才推荐对应场景。完整否决可接受，缺项待验。
- AC-04 · review　独立核配置路径、错误注入、默认兼容、统计、遗漏、告警与 SD-01。
- AC-05 · merge　冻结受影响组和两类入口复验，记录排除、时间、实际结论与清理。

## 8. 执行步骤

确认后在 Spark 从已验 `master` 建 `$HOME/autostack/.wt/lang-1521/auto-lang`、`plan-1521-dev`。登记唯一材料根 `P="$HOME/autostack/plan-artifacts/plan-1521"` 的 owner、用途、路径和在途状态，核实际依赖与任务跟踪。同树实施与独立复审，主检出仅记进度。

- [✅] T-01 work · 接 1520。核两客户端和 emit.rs，重建默认值与分母，锁 V-01～04 判据，AC-01～03。
- [✅] T-02 work · 接 T-01。接通实验 worker、两宿主和 collections_lower，跑 V-01/02，AC-01。
- [✅] T-03 work · 接 T-02。在 gen-next、实验 SDK 和共用驱动补隔离与消费核对，V-02/03，AC-02。
- [ ] T-04 work · 接 T-03。执行 V-04、固定组及恢复，交逐场景结论与 1485 可用入口，AC-03。
- [ ] T-05 review · 接 T-04。独立复审并记录 `docs/reviews/plan-1521.md`，AC-04。
- [ ] T-06 merge · 接通过。复验并集、合入、沉淀实际规范与报告、归档，按守卫清理和核批量到期，AC-05。

## 9. 复审记录

2026-12-28 · `stage: new` · `PLAN-1521` · `plan_revision: 1` · `outcome: pass`（仅编制）· `next: work`（须先确认本版，接 1520，同一入口按顺序集成）。当前授权限设计与计划。尚未实施、实测或独立复审。

### 2026-12-31 · r2 启动

`stage: work` · `PLAN-1521` · `plan_revision: 2` · `executing` · T-01。用户于 2026-12-31 `/goal` 授权完成 1540 后继续端到端完成 1521（含 T-04 绑核计量、T-05 独立终审、T-06 合入归档清理），保留主检出用户 WIP（`crates/auto-ape/*`、`time_shims.rs`）。专树 `/home/zpm/autostack/.wt/lang-1521/auto-lang`（分支 `plan-1521-dev`），唯一材料根 `P=/home/zpm/autostack/plan-artifacts/plan-1521`，已在 `.retention/policy.json` 登记在途。

### 2026-12-31 · T-01～T-03 完成，进入 T-04 计量

`stage: work` · `PLAN-1521` · `plan_revision: 2` · `executing` · T-04（`plan-1521-dev@6b71bb7b84`）。
- **T-01 基线与有效默认值确认**：Cranelift `0.126.2` / regalloc2 `0.13.5` 在 Spark Linux ARM64 上托管集合（`emit_hosted_unit_elf_for_target`，`m8-aace-cli` profile 4/6 与 `gen-next`）有效默认为 `speed + backtracking`（`is_pic=false`、`enable_verifier=true`、`has_lse=false`），普通集合（`emit_unit_elf_language_with_sched_for_target`，Bridge conformance 覆盖）有效默认为 `none + backtracking`。单因素对照矩阵固定为控制 `speed+backtracking`、优化级因子 `none+backtracking`、分配器因子 `speed+single_pass`（MIR 规则固定 `off`）。重建基线 `compiler-1`（`compile_ms=250385`、`bridge_ms=6505`、`link_ms=1229`、`object_bytes=22174800`、`elf=13943488 B`/`.text=12296324 B`/`stripped=12488104 B`）、`boot-1`（`boot-exit=1272708636`、`elf=1205344 B`）、AAV、AA2R、APA 与基线 SDK（`sdk_digest=3d45dfadf253dd5c…`）。
- **T-02 / T-03 实施与 V-01～V-03 验证**：新增隔离 `--worker-experiment <cfg> <blake3> <witness>`（公开 AQ01/AR01 与正常路径零改动）、`collections_lower` 在 `ObjectModule::isa()` 构造处逐单元回读核验、两宿主（`m8-aace-cli` 与 `gen-next`）链接前 AR01 `id`/`request_hash` + witness 独立校验与 `stage2-exp` 独立账本隔离缓存。`ace-native::gen1_codegen`、`ace-aac-bridge`（4 lib + 11 conformance）、`m8-aace-cli`（2/2）、`gen-next`（13/13）、Python 28/28、`aace-module-dependencies --check --check-m8-isolation`（0 违规）、`--suite configs`（V-01/V-02/V-03 全通，显式 `speed+backtracking` 与默认 ELF 逐字节一致，标量非适用且逐字节一致，首单元双故障在 `index=0` 拦截，`divzero`/`overflow` 同陷阱零泄漏，`check`/`run`/`emit-rust` 零污染）与 `gen-next-configs`（Boot 160 单元三配置、A→B→A 命中、首单元双故障拦截、实盘 `stage2-exp` 整套换键篡改拒用→重建→重开命中）全部通过。

## 10. 待澄清事项

T-01 由 Bridge 负责人核实每种默认分配器和可选值，固定后再查看收益。若必须改变公开协议、权限或引入未登记配置，先修订供确认。
