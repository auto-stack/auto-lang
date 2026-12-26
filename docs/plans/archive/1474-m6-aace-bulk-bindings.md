---
plan_id: PLAN-1474
status: archived
feature_name: "M6 B2 · Rust 生成绑定、批量数据与 A2R 资源终态"
author: [Codex]
created_at: 2026-12-26
updated_at: 2026-12-26
plan_revision: 1
priority: P0
depends_on: [PLAN-1468, PLAN-1469, PLAN-1473]
supersedes_spec_components: [docs/specs/auto-abi/resource-and-callback-bridge.md, docs/specs/auto-a2r/project-runtime-and-distribution.md, docs/specs/auto-abi/ffi-capability-gap-audit.md]
new_spec_components: []
touched_goals: []
affects: [auto-abi, auto-av, auto-native, auto-a2r]
current_step: 6
total_steps: 6
---

# [PLAN-1474] M6 B2 · Rust 生成绑定、批量数据与 A2R 资源终态

## 0. 变更摘要

接 1473 的本机三端调用，在真实 Rust provider 上验证具体类型、批量视图、失败回滚及自动释放，为 AA2R 离线恢复交付可重建的绑定。

## 1. 目标

同源 Auto 经 AV、直接 AC、A2R 调用同一批量接口。成功提交完整结果，失败保留调用者原值。逐项核清 L-05 的 `Result`、`Option`、类型化句柄及释放规则。

## 2. 架构方案

从公开方法和具体类型实例生成显式适配层，以 AutoABI 声明约束入参、写回和所有权。调用方按实际持有状态释放。把业务错误、非法外部值与运行时故障分开，禁止传递 Rust 私有布局。

## 3. 技术栈

Spark Linux ARM64、AutoABI、`auto-bindgen`、Rust 静态库与动态库、受检 AV、直接 AC 和 A2R 生成的 Rust 工程。

## 4. 需求分析与背景调查

[总览](../specs/overview.md) · [Design 78 §3](../design/78-v06-aace-and-product-architecture.md#ffi) · [M6 B2](../design/strategy/v06-m6-delivery-roadmap.md#services) · [服务清单 §4](../guides/m6-service-inventory.md) · [资源合同](../specs/auto-abi/resource-and-callback-bridge.md) · [A2R 外库](../specs/auto-a2r/project-runtime-and-distribution.md)

- 规划基线 `auto-lang/master@280aa28c7e`。当前仅规划，确认后限语言仓实施，外仓只读。待 1473 交付后复核实际基面。默认 RACE、显式 AACE，`aace-dev` 只读。Windows 与 Aunix 归 M8.5。
- `crates/abi/tests/conformance.rs` 将 1307、1310 的句柄及切片样本限定在 Windows。复用语义与预期，新增 Spark 实测。`crates/a2x-rust/src/foreign_bridge.rs::structured_i32` 已处理非异步 `ResultI32`，`TypedHandle` 仍按 `i64` 传递。核生成调用者及实际析构，不能只看桥接签名。
- 本案只管一次同步外部调用的资源。1475/1476 管跨请求持有、会话代次和进程内宿主。1479/1480 管异步端口、回调和取消。L-07 通用 Rust 扩面与 L-08 异步 pinned 协议不在范围内。

## 5. 详细设计

1. 冻结一个公开方法与一个指定类型实例的真实批处理操作，使用 `crates/auto-bindgen/src/rust_auto_import.rs::import_rust_auto_for_crate` 或显式适配再经 `rust_import.rs::generate_shim`。核生成源、导出、依赖锁、目标、声明、静态归档与动态库。未知形状具名拒绝，禁止手改生成物和自动放宽裸指针能力。
2. 沿 `crates/foreign-contract/src/resource.rs`、`crates/av-core/src/foreign_exec.rs` 与 `crates/native/src/lower.rs` 核 UTF-8 文本、任意字节、结构片、枚举及有界可写切片。校验长度单位、对齐、容量与别名。借用不逃逸，可失败写入先存私有副本，仅完整成功时写回。记录批量调用数、复制量及回退原因。
3. 在 `crates/a2x-rust/src/foreign_bridge.rs` 与 `lower_coll.rs` 按声明保持 `ResultI32`，补同步 `Option` 和类型化句柄的所有者、借用、消费移交及作用域析构。原始 ABI 值留在适配层，宿主不得复制可析构所有者。枚举未知值、非法文本及 panic 不得跨 ABI 展开或提交部分结果。
4. 合入更新 SVC-11/12、B2 与 L-05 的逐形态结论。交 C1 一批多元素的计数与复制基线，交 C2 锁、生成命令和重建输入。保留 C2 换目录离线复建及 B5 异步门。

### 规范增量

| delta_id | add/modify/retire | target | before/after | rationale | acceptance IDs |
|---|---|---|---|---|---|
| SD-01 | modify | docs/specs/auto-abi/resource-and-callback-bridge.md | 既有资源约定 → 补 Spark 实测批量适配、写回及释放边界 | 明确失败时所有者 | AC-01、AC-02 |
| SD-02 | modify | docs/specs/auto-a2r/project-runtime-and-distribution.md | 旧外库适用面 → 补实测同步生成桥、结构化错误与句柄释放 | 支撑 AA2R 恢复 | AC-02、AC-03 |
| SD-03 | modify | docs/specs/auto-abi/ffi-capability-gap-audit.md | L-05 合并描述 → 分列 A2R 已验形态、未验条件与 A2C 原状态 | 避免跨后端代签 | AC-03 |

## 6. 测试设计

全部待执行。work 按 1473 重建 ARM64 工具和三库。T-01 新增 `crates/av/examples/prepare_m6_bulk.rs`、`crates/av/tests/m6_bulk/` 夹具和 `scripts/m6_bulk_bindings.py`，复用 1473 驱动及进程回收。制备只在准备阶段运行，原生和 Rust 产物显式指定输出及 target 目录。

```bash
set -e
P="$HOME/autostack/plan-artifacts/plan-1474"
mkdir -p "$P/tmp"
export TMPDIR="$P/tmp" AUTO_PLAN_ARTIFACTS="$P"
cargo run --offline --locked -p ace-av --example prepare_m6_bulk -- "$P/bulk"
python3 -B scripts/m6_bulk_bindings.py --root "$P/bulk" --out "$P/run"
cargo test --offline --locked -p ace-a2x-rust --test a2r_rich_foreign_bridge_1250 -- --test-threads=1
```

- V-01 / AC-01　两次生成比较声明、源码、导出和绑定。换库、旧声明或缺能力须在调用前拒绝且计数为 0。合法恢复后真实重开。直接 Rust 与三端核 `A中😀\0` 长 9、空值、含 `00 ff` 的字节及记录数组顺序。多元素一批只发起一次业务调用。
- V-02 / AC-02　用可写 `[3,5,8]` 成功加一得 `[4,6,9]`。先写再返回 `Err(-7)` 时仍为原数组，下一次有效写入成功。核零长、边界与越界长度、非法 UTF-8 和枚举值。panic 在可展开的 shim 内捕获，`panic=abort` 以隔离进程终态和重开证明，禁止宣称已捕获。
- V-03 / AC-03　用生成 Rust 的真实调用者对比 `Ok(0)`、`Err(-7)`、`Some`、`None`。核正常退出、提前返回、错误传播、消费及借用后退出。每个实际创建的句柄或拥有型缓冲只释放一次，未创建不释放，终态存活为零。错类型、消费后再用及非可选空句柄拒绝，合法零值不误拒。
- V-04 / AC-04　work、review 复验显式用例、1473 同源交点及受影响组。merge 在冻结提交核 `cargo t auto-bindgen ace-foreign-contract ace-spark-av ace-spark-a2r`，按实际改动补 `ace-abi`、`ace-native`、`ace-a2x` 等职责组。核工具适用性与子项，平台排除列明首错和本机替代覆盖，保留未验差额。

## 7. 验收标准

- AC-01 · work　适配可重建，三端同源实际批量调用与直接 Rust 相符，拒绝路径零派发。
- AC-02 · work　正常结果一次写回，失败保留旧值，panic 受隔离且可恢复。
- AC-03 · work　L-05 指定同步形态有真实生成物和调用证据，所有权转移、早退、异常和回收计数精确。
- AC-04 · review / merge　独立复核后冻结验证并沉淀 SD-01～03，清单与 C1/C2 交接一致。

## 8. 执行步骤

确认并接收 1473 后从 `master` 建 `$HOME/autostack/.wt/lang-1474/auto-lang`（`plan-1474-dev`），登记 `$HOME/autostack/plan-artifacts/plan-1474`。计划簿记留主检出，按任务号同步可用跟踪器。

- [x] T-01 work · 核 1473 与 SVC-11/12，新增准备器、夹具和三端驱动，固定原始结果及首败，V-01～03、AC-01～03。
- [x] T-02 work · 接 T-01，补公开方法与具体类型生成适配、身份核对与批量传输，V-01、AC-01。
- [x] T-03 work · 接 T-02，核 AV、Native 与 A2R 的失败写回和隔离，补对应缺口，V-02、AC-02。
- [x] T-04 work · 接 T-03，补 A2R 结构化返回与句柄析构，重放 V-01～04、AC-01～03。
- [x] T-05 review · 接 T-04，同树独立检查 AC-01～04，复核先写后错、消费及早退析构。
- [x] T-06 merge · 接独立通过，冻结 V-04、合回主线、沉淀规范与报告、归档、守卫清理，AC-04。

## 9. 复审记录

- `stage: new` · `PLAN-1474 r1` · `outcome: pass`（草案已备）。
- `stage: review`（R1）· 冻结提交 `7530d479bf` · `outcome: needs_fix`（`7de4818410`）：阻断项 `F-01`（`m6_bulk_bindings.py` 缺 `ld.lld` 自动解析与宽泛负控断言）与 `F-02`（`List` 65536 上限标注与 A2R `> 1 MiB` / 非法 UTF-8 / panic 回滚直测缺口）。
- `stage: review`（R2）· 冻结修复提交 `b8d3fbfa76` · `outcome: pass`（`9dd294deec`，[plan-1474.md](../reviews/plan-1474.md)）：`F-01`/`F-02` 全部闭环，`env -u ACE_LINUX_ELF_LINKER python3 -B scripts/m6_bulk_bindings.py` 通过，`a2r_rich_foreign_bridge_1250` 4/4（`0.17s`～`1.51s <= 10.000s`），1473 交点 14/14 通过，`rustfmt` 与告警清零。
- `stage: merge` · 变基主线（`git range-diff` 4/4 精确 `=`：`10e95cdebc`/`114caa43f9`/`91f21aad73`/`4c3ee27774`），冻结固定组并集 `auto-bindgen`(49)+`ace-foreign-contract`(72)+`ace-spark-av`(4)+`ace-spark-a2r`(19) `gate_passed=true`（`86.159s`），Spark 显式目标与 `aace-module-dependencies.py --check` 全绿，`--ff-only` 合回 `master` 并沉淀 SD-01～SD-03、[报告](../reports/plan-1474.md)、清单与归档清理。

## 10. 待澄清事项

T-01 由绑定和 A2R 负责人确认实例、真实调用方与是否需新类型语义。若现有声明不能表达所需所有权，先交反例与修订方案，受影响路径保持未验，禁止以裸整数或进程退出替代析构。
