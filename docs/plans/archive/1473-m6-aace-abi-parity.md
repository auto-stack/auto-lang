---
plan_id: PLAN-1473
status: archived
feature_name: "M6 B2 · AAPCS64 混合标量与聚合三端实测"
author: [Codex]
created_at: 2026-12-26
updated_at: 2026-12-26
plan_revision: 1
priority: P0
depends_on: [PLAN-1398, PLAN-1403, PLAN-1468, PLAN-1469, PLAN-1472]
supersedes_spec_components: [docs/specs/auto-abi/linux-aggregate.md, docs/specs/auto-abi/linux-dynamic-scalar-provider.md]
new_spec_components: []
touched_goals: []
affects: [auto-abi, auto-av, auto-native, auto-a2r]
current_step: 6
total_steps: 6
---

# [PLAN-1473] M6 B2 · AAPCS64 混合标量与聚合三端实测

## 0. 变更摘要

重建 1398 和 1403 的 C、Rust 对端。让同一份受检 Auto 源经 AV、直接 AC、A2R 真实调用 Rust provider，补齐 ARM64 参数和返回适配，交 1474 使用。

## 1. 目标

让 AAC、AAV、AA2R 能依赖同一套已验证的同步参数、布局和返回规则。保留既有 C↔Rust 对照，分列调用结果、错件拒绝与恢复。

## 2. 架构方案

从声明、生成 shim、目标分类追至机器调用。用直接 Rust、独立 C 消费者和手写预期核对结果。动态库与静态归档分别绑定，三端只更换执行路径，不改函数原型或输入来迎合某一后端。

## 3. 技术栈

Spark Linux ARM64、AAPCS64、Rust、C、AutoABI、Cranelift、LLD、Cargo 离线锁、受检 AV 与 A2R。

## 4. 需求分析与背景调查

[总览](../specs/overview.md) · [Design 78 §3](../design/78-v06-aace-and-product-architecture.md#ffi) · [M6 B2](../design/strategy/v06-m6-delivery-roadmap.md#services) · [服务清单 §4](../guides/m6-service-inventory.md) · [标量](../specs/auto-abi/linux-dynamic-scalar-provider.md) · [聚合](../specs/auto-abi/linux-aggregate.md)

- 规划基线 `auto-lang/master@280aa28c7e`。仅获规划授权，确认后限语言仓，外仓只读。默认 RACE、显式 AACE，`aace-dev` 只读。Windows 与 Aunix 归 M8.5。
- [1398](../reports/plan-1398.md)、[1403](../reports/plan-1403.md) 已验证 AV 与独立对端。`crates/av/tests/plan1403_aggregate.rs::sysv_native_object` 验 x64 对象。`crates/native/src/foreign_lower.rs::aggregate_call` 现按 `CallConv::SystemV` 选 SysV，不能据此认定 ARM64 间接返回可用。
- [1469](../reports/plan-1469.md) 交声明及 ABC。1472 正实施 Gen1 的 1093 原生执行。本案可先独立准备夹具，涉及 Native 发射和链接的修改待 1472 合回后对齐，保留其拒绝和旧件恢复。Gen1 新语法、异步及宿主会话均不在本案扩大。

## 5. 详细设计

1. 新增 `crates/av/examples/prepare_m6_abi.rs`、`scripts/m6_abi_parity.py` 与同名夹具目录。复用 `prepare_1398`、`prepare_1403` 来源，分别制备 Rust/C 动态库、静态归档及有类型消费者。记录源、锁、编译参数、声明、布局、ABI、每件实物摘要与授权来源。核准后重开，缺件或身份改变即拒绝。
2. `crates/foreign-contract/src/aggregate.rs::LinuxCall` 对照 `crates/av-core/src/foreign_exec.rs`、`crates/native/src/foreign_lower.rs` 与 `lower.rs`。由实际目标选择整浮点寄存器组、整参溢出、HFA、私有副本和 x8 间接返回。保留 16 物理槽、16 字节栈对齐和既有 SysV/Win64 分类。必要适配必须维持对端真实按值原型。
3. 从同源程序经 `run_foreign_chain_primed`、`ace-linux-ac-lang --aarch64`、`a2x-worker` 发射后用 rustc 链接运行。复用 `scripts/spark_parity.py` 的身份及进程控制。补 `crates/a2x-rust/src/foreign_bridge.rs::wrapper_source` 的实际形状缺口。A2R 走 Rust provider，C 为独立对照。核字段、位型及实际调用次数，不能只比较截断的进程退出码。
4. 合入更新 B2 与 SVC-06/07/12、L-01/02，列 1474 可复用的制备命令。保持 SVC-12 批量与资源项待验。1475/1476 负责会话所有权与反向调用，1479/1480 负责异步与取消。

### 规范增量

| delta_id | add/modify/retire | target | before/after | rationale | acceptance IDs |
|---|---|---|---|---|---|
| SD-01 | modify | docs/specs/auto-abi/linux-dynamic-scalar-provider.md | AV 动态实测 → 增补 Spark 同步标量三端适用面与静态身份 | 分开装载和链接 | AC-01、AC-02 |
| SD-02 | modify | docs/specs/auto-abi/linux-aggregate.md | ARM64 AV 与 x64 对象 → 增补 ARM64 实链、A2R 和负控边界 | 确认按值聚合实际调用 | AC-02、AC-03 |

## 6. 测试设计

均待执行。work 依 [1407 §6](archive/1407-m35-spark-s3e-arm64-parity.md)仅制备本机三库、链接器及 AV、Native、A2R 工具。以下末两条为 T-02 新入口，制备在测试体外，输出目录逐轮新建。

```bash
set -e
P="$HOME/autostack/plan-artifacts/plan-1473"
mkdir -p "$P/tmp"
export TMPDIR="$P/tmp" AUTO_PLAN_ARTIFACTS="$P" AV_SCALAR_FIXTURES="$P/scalar" AV_AGG_FIXTURES="$P/agg"
cargo build --offline --locked -p ace-av --example prepare_1398 --example prepare_1403
target/debug/examples/prepare_1398 "$AV_SCALAR_FIXTURES" aarch64-unknown-linux-gnu
target/debug/examples/prepare_1403 "$AV_AGG_FIXTURES" aarch64-unknown-linux-gnu
cargo test --offline --locked -p ace-av --features test-toolchain --test plan1398_dynamic_scalar --test plan1403_aggregate -- --test-threads=1
cargo run --offline --locked -p ace-av --example prepare_m6_abi -- "$P/abi"
python3 -B scripts/m6_abi_parity.py --root "$P/abi" --out "$P/run"
```

- V-01 / AC-01　C 调 Rust、Rust 调 C 和直接 Rust 对照各自复跑。混合 `mix` 得 146.25，核第九个浮点、GP 溢出、负零原始位及声明上限前后的接受与拒绝。
- V-02 / AC-02　保留 1403 六种原型。三端核 `bump` 得 11/22/33、`rotate` 得 5.5/−0.5/3、`swapq` 嵌套 HFA、`mixed` 得 4.5/−12、`big` 得 35/110/18、`pressure` 得 29/34。改变一项输入重跑，确认非恒值、调用者私有副本不被改写。
- V-03 / AC-03　单改字段布局、替换同名不同机器归档、减少能力、错参或过期声明，分别核拒绝阶段和零不兼容调用。复查前一 ELF 摘要并实跑，合法输入重开后再次成功。
- V-04 / AC-04　work 与 review 重放显式用例及受影响组，merge 按冻结提交核 `cargo t ace-foreign-contract ace-spark-av ace-spark-a2r`，有共享修改补实际职责组及 1472 同源回归。核 `ace-native` 工具适用性，保留平台排除和 ARM64 显式实链结果。核子项、零命中及未执行行。

## 7. 验收标准

- AC-01 · work　两套夹具可复建，目标、摘要、来源和直接对端预期完整。
- AC-02 · work　混合标量及六种聚合在三端实际运行且逐项与独立预期一致。
- AC-03 · work　反例均在不兼容调用前拒绝，保旧可重试，进程与暂存资源可核销。
- AC-04 · review / merge　独立重验、冻结并集与 SD-01/02 对应实际路径，无未解释差额。

## 8. 执行步骤

确认后从已验 `master` 建 `$HOME/autostack/.wt/lang-1473/auto-lang`（`plan-1473-dev`），登记 `$HOME/autostack/plan-artifacts/plan-1473`。计划簿记留主检出，按任务号同步可用跟踪器。

- [x] T-01 work · 复跑 1398/1403，核 `LinuxCall`、三端路径及首个差异，V-01、AC-01。 [✅ 已完成]
- [x] T-02 work · 接 T-01，新增准备器与三端驱动，冻结夹具、独立判据及错件控制，V-01/03、AC-01。 [✅ 已完成]
- [x] T-03 work · 接 T-02 与 1472 合回，补 Native 调用分类、发射及 A2R 降低，V-02、AC-02。 [✅ 已完成]
- [x] T-04 work · 接 T-03，复验原拒绝、旧件重开与 1472 交点，V-01～04、AC-01～03。 [✅ 已完成：`8fa9edb176`]
- [x] T-05 review · 接 T-04，同树独立复核 AC-01～04，复跑 HFA 溢出、x8 及错布局。 [✅ 已完成：终审 `pass` `40b720d4b1`]
- [x] T-06 merge · 接独立通过，冻结 V-04、合回主线、沉淀 SD-01/02 与报告、归档、守卫清理，AC-04。 [✅ 已完成：`ace-foreign-contract`(71)+`ace-spark-av`(4)+`ace-spark-a2r`(19)+`ace-aac-bridge`(12) `gate_passed=true`]

## 9. 复审记录

- 独立复审终判 `pass`（`docs/reviews/plan-1473.md`，提交 `40b720d4b1`，0 阻断项）；详见 `docs/reports/plan-1473.md`。

## 10. 待澄清事项

T-01 由 Native 负责人核 x8、HFA 在当前发射器上的实际限制。若须改变共享 IR 或 ABI，先交最小反例与变更方案，确认后再扩面。未达项保持待验。
