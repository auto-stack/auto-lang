---
plan_id: PLAN-1479
status: archived
feature_name: "M6 B5 · Spark 直接 AC 零 CRT 异步运行库与实链"
author: [Codex]
created_at: 2026-12-26
updated_at: 2026-12-26
plan_revision: 1
priority: P0
depends_on: [PLAN-1471, PLAN-1472, PLAN-1473, PLAN-1475]
supersedes_spec_components: [docs/specs/auto-ac/linux-native-platform.md, docs/specs/auto-abi/resource-and-callback-bridge.md]
new_spec_components: []
touched_goals: []
affects: [auto-ac, auto-abi, auto-native]
current_step: 6
total_steps: 6
---

# [PLAN-1479] M6 B5 · Spark 直接 AC 零 CRT 异步运行库与实链

## 0. 变更摘要
提议采用 [1471 路线 A](../reports/plan-1471.md)，让受检 Auto 源生成的 ARM64 静态 ELF 能调用无 libc 依赖的异步 provider，并在本进程内等待、唤醒和归还端口。路线待确认。语言级有限等待与取消交 1480，`D-1405-01` 本案保持 OPEN。

## 1. 目标
用同一条直接 AC 生产路径验证即时完成和提交返回后才完成的调用。保持零 CRT、外部能力校验、已有同步调用、失败保旧及独立 POSIX 对照。

## 2. 架构方案
按受检调用决定运行库和归档。`build_direct_ac_linux_for_target` 经现有 ARM64 发射、`link_arm`、受检 ELF 执行入口消费真实 provider。静态端口复用现行槽表与代次，只隔离底层同步原语。未签署新宿主协议，依赖 pthread 的提供方保留已有宿主路径。

## 3. 技术栈
Spark Linux ARM64 GNU、AAPCS64、Cranelift、LLD、Rust 无标准库静态运行库、C 对端、单调时钟与 futex。仅在 Spark 开发、复审和验收。产品默认 RACE，AACE 显式使用。

## 4. 需求分析与背景调查

[Design 78 §3.1](../design/78-v06-aace-and-product-architecture.md#m6-gate) · [M6 第二批](../design/strategy/v06-m6-delivery-roadmap.md#services) · [服务清单 SVC-10](../guides/m6-service-inventory.md) · [总览](../specs/overview.md) · [Linux 端口](../specs/auto-abi/resource-and-callback-bridge.md#linux-ports)

- 规划基线 `master@280aa28c7e`。[1471 实测](../reports/plan-1471.md)中普通车道选用文本库，缺 `mn_coll_init_hosted`。单换集合库又缺 `ace_foreign_fail`，以及 10 个 POSIX 引用。既有独立门闩程序链接 libc，不能证明直接 AC 已通过。
- 依次接 1472、1473 的 Native 发射与归档准入，开工重查三处阻断，只补未覆盖部分。1474 若触及相同文件按主线先后串行合入。与 1475 对齐持有、代次和关闭语义。仅改语言仓，当前授权为规划。

## 5. 详细设计

1. 在 `crates/native/src/linux_lang.rs` 区分同步、异步与调度车道，保留正确的集合库、实际额外归档及既有身份校验。`crates/native/src/link_driver.rs` 核实际对象导入及库定义、已批准字节和机器。拒绝外部归档冒充运行库、缺件、错版本与未核准导入。静态提供方自身需要 pthread 时具名拒绝，不引入动态依赖。
2. 对齐 `crates/native/src/lower.rs::foreign_failure_on` 的单个 i32 状态与不可正常返回约定，补 ARM64 的 `ace_foreign_fail` 失败出口。沿用实际 trap/错误传输，验证错误码与无后续提交。不能使用空桩、忽略未定义符号或新增宽泛链接豁免。
3. 由 `crates/collections-runtime/src/async_port.rs` 选择静态实现（拟新增 `async_port/linux_arm64.rs`），先核 `pio_linux.rs` 与 `crates/sched-runtime/src/lib.rs` 的既有原语。限定在 ARM64 零 CRT 产物，保留宿主 `posix.rs` 与 `in-process` 行为。按代次和状态检查后休眠，唤醒、竞争、信号打断后重查，有限等待共用同一单调截止，避免丢失唤醒与重复延长。
4. 保留 256 槽及原接口。拒绝提交立即撤销。受理后取消置原子标志，槽保持到第一次外部完成，迟到或重复完成不再交付，已完成优先。底层等待负数无限、零轮询、正数毫秒，超时或取消返回 `-2147483641`。不把进程截止视为语言取消。
5. 扩展 `crates/native/examples/m6-async-probe.rs` 的显式验证模式。保留原调查和 POSIX 对照，新增零 CRT 真实静态提供方及独立完成线程的受控门闩。正常入口必须实链运行，另列底层 ABI 观测。核验 ELF、调用次数、等待顺序、状态值及进程内释放余额，不能从子进程退出推断资源释放。

合回时更新 M6 B5、SVC-10 和 1480 复建说明，列明仍不支持的线程依赖。未通过路径独立登记。

### 规范增量

| delta_id | add/modify/retire | target | before/after | rationale | acceptance IDs |
|---|---|---|---|---|---|
| SD-01 | modify | docs/specs/auto-ac/linux-native-platform.md | 同步归档与异步阻断 → 受检异步静态链接、运行库准入及失败保旧 | 区分实际 ELF 和独立宿主 | AC-01、AC-03 |
| SD-02 | modify | docs/specs/auto-abi/resource-and-callback-bridge.md | GNU POSIX 端口 → 补 ARM64 零 CRT 适用条件、等待与释放约定 | 保留原 ABI 与宿主行为 | AC-02、AC-03 |

## 6. 测试设计

均未执行。work 在专树按 [1471](archive/1471-m6-aace-native-async-probe.md)重建原对照，另用新目录重建候选。以下 `--require-static` 为本案新增强制实链断言。若静态配置需要独立构建选择，在 T-01 固定并分别制备宿主与零 CRT 库，核所用摘要。

```bash
set -e
P="$HOME/autostack/plan-artifacts/plan-1479"
mkdir -p "$P/tmp"
export AUTO_PLAN_ARTIFACTS="$P" TMPDIR="$P/tmp" RUST_MIN_STACK=16777216
export ACE_LINUX_ELF_LINKER="$(rustc --print sysroot)/lib/rustlib/aarch64-unknown-linux-gnu/bin/gcc-ld/ld.lld"
cargo build --offline --locked --profile runtime-dev --target aarch64-unknown-linux-gnu -p ace-text-runtime -p ace-collections-runtime -p ace-sched-runtime
cargo build --offline --locked -p ace-native --example m6-async-probe
target/debug/examples/m6-async-probe prepare --root "$P/static"
target/debug/examples/m6-async-probe run --root "$P/static" --out "$P/run" --require-static
cargo test --offline --locked -p ace-native --lib arm64_extra_archive_rejects_wrong_machine_and_preserves_previous_elf
cargo test --offline --locked -p ace-av --test linux_async -- --test-threads=1
```

- V-01 / AC-01　先用原探针核首败。新入口实际生成 ELF64 AArch64，`readelf -hW -lW -dW` 核无解释器或动态依赖，核符号来源与运行库身份。`twice(18,2.5)` 得 45，换 20 得 50。同步对照仍得 7。
- V-02 / AC-02　同一静态 ELF 内提交成功、等待者挂起后才放行另一线程，核待处理时剩 255 槽，完成得 999，最后 256。另验先完成后等待、零时限、有限超时、显式取消、满表拒绝与复用、旧代及双完成，旧值不得覆盖新槽 44。
- V-03 / AC-03　错机器真实成员、缺 `foreign.async`、替换库、缺端口定义分别在预期阶段拒绝，复跑旧 ELF 得 7。运行时拒绝提交 `-7` 不进入成功分支，验证撤销与失败传输。撤回错误输入再构建、实跑并核临时目录清理。
- V-04 / AC-04　work 和 review 核显式用例与受影响组，merge 冻结 `cargo t ace-foreign-contract ace-spark-av` 并复验 1472/1473 同步调用与 1405 宿主。复核 `ace-native` 工具条件，若仍限 Windows PE，记录缺项并分列 Spark 实链，不能记全组通过。

## 7. 验收标准

- AC-01 · work　两组参数真实直接 AC 编译、实链、执行，归档和运行库来源可复核。
- AC-02 · work　可控延迟发生在提交返回之后，等待和完成竞态符合端口约定，末次持有释放可观测。
- AC-03 · work　错误阶段可区分，旧件可再用，宿主、同步和原权限边界保持。
- AC-04 · review / merge　冻结复验与 SD 对齐，交 1480 原生复建方法和剩余限制，原债务仍 OPEN。

## 8. 执行步骤

确认后从已验 `master` 建 `$HOME/autostack/.wt/lang-1479/auto-lang`（`plan-1479-dev`）。登记 `$HOME/autostack/plan-artifacts/plan-1479` 及用途。主检出记进度，有原生跟踪器时同步 T 项。

- [x] T-01 work · 核 1472/1473/1475 的采用提交及 1474 重叠文件，复跑原探针并定静态选择，V-01、AC-01。
- [x] T-02 work · 接 T-01，在 §5 第 1、2 项 的 Native 路径补运行库选择、失败出口及拒绝用例，V-01/03、AC-01/03。
- [x] T-03 work · 接 T-02，在集合运行库实现隔离的等待原语与生命周期测试，V-02、AC-02。
- [x] T-04 work · 接 T-03，补真实静态门闩和强制实链模式，重放 V-01～04、AC-01～03。
- [x] T-05 review · 接 T-04，同树冻结独立复审来源、等待竞态、失败真值和旧路径，AC-01～04。
- [x] T-06 merge · 接 T-05 通过，执行冻结并集、合回主线、沉淀 SD、更新交接、报告归档与守卫清理，AC-04。

## 9. 复审记录

- `stage: new` · `PLAN-1479 r1` · `outcome: pass`（草案，路线 A）。
- `stage: review` · 冻结提交 `6793931cab` · `outcome: pass`（`cc327528dd`，[plan-1479.md](../reviews/plan-1479.md)）：一次通过，0 阻断项；`nm -u` 确认零 POSIX/pthread 导入，`readelf` 确认 6 枚 ELF 零 `PT_INTERP`/零动态段，受控提交后门闩 `256->255->999->256`、`stale_b_value=44`、`free_final=256`，6 项负控均拒并保旧 `7` + 恢复，`spark_async_port_1479` 128 轮并发压测与 `ace-av::linux_async` 通过，`rustfmt` 7/7 零 diff，0 新增警告，`D-1405-01` 保持 OPEN。
- `stage: merge` · 变基主线（`git range-diff` 2/2 精确 `=`：`240ef02597`/`216ca8a7bf`），冻结固定组并集 `ace-foreign-contract`(72)+`ace-spark-av`(4) `gate_passed=true`（`51.110s`），1405 宿主回调 `plan1405_callbacks`(6)+`linux_async`(1) 与 Spark 显式目标全绿，`--ff-only` 合回 `master` 并沉淀 SD-01/SD-02、[报告](../reports/plan-1479.md)、清单与归档清理。

## 10. 待澄清事项

路线 A 由用户确认后实施。若必需提供方只能借助 pthread 或新宿主，Native 与 ABI 负责人先交实证及路线 B 对应的授权、性能和回收方案，改约前保留阻断。
