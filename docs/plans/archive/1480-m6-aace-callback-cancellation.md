---
plan_id: PLAN-1480
status: archived
feature_name: "M6 B5 · 回调租约、有限等待与语言级取消"
author: [Codex]
created_at: 2026-12-26
updated_at: 2026-12-26
plan_revision: 1
priority: P0
depends_on: [PLAN-1474, PLAN-1476, PLAN-1478, PLAN-1479]
supersedes_spec_components: [docs/specs/auto-abi/resource-and-callback-bridge.md, docs/specs/auto-abi/ffi-capability-gap-audit.md]
new_spec_components: []
touched_goals: []
affects: [auto-abi, auto-av, auto-native, auto-a2r]
current_step: 6
total_steps: 6
---

# [PLAN-1480] M6 B5 · 回调租约、有限等待与语言级取消

## 0. 变更摘要
承接 1479 的真实 ARM64 异步端口，将 Auto 侧的截止和取消传至受检外部调用，核 Rust 宿主回调从注册、执行到注销和最后释放。按实际使用分别判定 SVC-10/11、L-04/06 与 [D-1405-01](KNOWN-DEBT-AND-RISKS.md)。

## 1. 目标
运行同一组延迟、迟到和重复完成样本，证明超时后调用方能返回、外部最后一次访问前资源仍有效、旧回调不能进入新会话。逐端列实际消费和未覆盖项。

## 2. 架构方案
复用 `CancelScope` 树的单调截止与父子传播、1476 的 Rust→Auto 进程内 owned 所有权及 1478 的执行许可。每次受理对应一个受检等待记录，区分业务结果发布、回调撤销、外部访问结束与回收。无期限旧调用保持兼容，进程外看门狗只保护测试。

## 3. 技术栈
Spark Linux ARM64、Auto 标准库、AV、Cranelift 直接 AC、A2R 生成 Rust、C/Rust 线程对端。产品仍默认 RACE，AACE 显式启用，跨端验收归 M8.5。

## 4. 需求分析与背景调查

[Design 78 §3.1](../design/78-v06-aace-and-product-architecture.md#m6-gate) · [M6 第二批](../design/strategy/v06-m6-delivery-roadmap.md#services) · [服务清单](../guides/m6-service-inventory.md) · [总览](../specs/overview.md) · [端口合同](../specs/auto-abi/resource-and-callback-bridge.md#linux-ports) · [差距审计](../specs/auto-abi/ffi-capability-gap-audit.md)

- 规划基线 `master@280aa28c7e`。`stdlib/ace/asm/cancel.at` 有 `scope_cancel`、`scope_check` 和分段截止。`crates/native/src/lower.rs` 向 `ace_async_port_wait` 固定传 `-1`。`crates/a2x-rust/src/foreign_bridge.rs` 生成无期限条件变量等待。现有 AV `CancelFlag` 或底层 POSIX 端口成功均不足以证明 Auto 语言入口可取消。
- 先接 1479 直接 AC、1476 进程内调用、1478 授权和 1474 的批量调用与 AA2R 实际形状。`D-1405-01` 保留原始首败及 [1471 分层实证](../reports/plan-1471.md)。仅获规划授权，实施限语言仓，不启动通用调度器、自举或 A2C 全面扩展。

## 5. 详细设计

1. 以 SVC-10/11 逐项锁定发起者、受理方、回调形状、期限单位、错误及最后持有者。由现有作用域提取有效截止，取父子中更早者。提交前已取消或过期时外部调用为零。受理后通过受检等待记录传播取消，不向外部暴露 Auto 可变列表地址。保持 `scope_check` 的取消与过期分类，禁止截断大期限为负数。
2. `crates/native/src/lower.rs` 从有界调用上下文向 1479 端口传剩余毫秒及取消信号。AV 经 `crates/av-core/src/foreign_exec.rs` 的登记、拒绝撤销与 `async_done_trampoline` 对拍。用真实待完成请求验证等待中取消可达。保留完成先赢、撤销先赢和拒绝提交三条互斥终态，超时和取消在服务层区分，不修改既有底层返回码。
3. `crates/av-core/src/callback_bridge.rs` 登记、撤销、换代时核来源、许可、线程和有效期。同步回调限当前帧，可存储回调须有能力和可发送快照。重入不得在持有注册锁时调用外部代码。撤销阻断新进入，已入场者持有至返回。无 userdata 的 64 槽须先确认提供方停止调用才复用，驻留镜像和每次租约分别记账。
4. 按 1474 和 AA2R 实际消费核 L-04 通用回调与 L-06 取消。必需形状走 `crates/a2x-rust/src/foreign_bridge.rs` 生成、编译、实跑和同一终态验收。受理后采用有代次的单次取回机制，避免重复消费原始持有指针。未用形状保留具名拒绝、调用图依据、责任人和重开条件。L-05 归 1474，完整并发调度另列。
5. 仅当 1479 与本案同版受检直接 AC 通过即时、可控延迟、有限超时、取消、双完成、错机器、旧 ELF 恢复和资源回收，才由独立复审核准在合入时关闭 D-1405-01。宿主替代、AV 或端口单测单列。L-04/06 各按实际覆盖更新，不能随该债务一并关闭。

合入更新 M6 B5、SVC-10/11、M7 消费方和 C1/C2 重放入口，未达必需项阻止对应签收。

### 规范增量

| delta_id | add/modify/retire | target | before/after | rationale | acceptance IDs |
|---|---|---|---|---|---|
| SD-01 | modify | docs/specs/auto-abi/resource-and-callback-bridge.md | 端口和宿主取消 → 补 Auto 调用级截止、回调入场、受理终态与释放 | 区分返回和最后外部访问 | AC-01、AC-02 |
| SD-02 | modify | docs/specs/auto-abi/ffi-capability-gap-audit.md | L-04/06 历史差距 → 按已验后端、形状和剩余限制登记 | 明确 AA2R 可领取范围 | AC-03、AC-04 |

## 6. 测试设计

全部待执行。按 1479 重建本树 ARM64 三库、运行工具和静态夹具。`--require-static` 接 1479，`--scope-cases` 是本案拟增入口。使用新输出目录，显式计数每种实际调用。

```bash
set -e
P="$HOME/autostack/plan-artifacts/plan-1480"
mkdir -p "$P/tmp"
export AUTO_PLAN_ARTIFACTS="$P" TMPDIR="$P/tmp" AV_CALLBACK_FIXTURES="$P/callbacks" RUST_MIN_STACK=16777216
export ACE_LINUX_ELF_LINKER="$(rustc --print sysroot)/lib/rustlib/aarch64-unknown-linux-gnu/bin/gcc-ld/ld.lld"
cargo build --offline --locked --profile runtime-dev --target aarch64-unknown-linux-gnu -p ace-text-runtime -p ace-collections-runtime -p ace-sched-runtime
cargo build --offline --locked -p ace-av --example prepare_1405
cargo build --offline --locked -p ace-native --example m6-async-probe
target/debug/examples/prepare_1405 "$AV_CALLBACK_FIXTURES" aarch64-unknown-linux-gnu
cargo test --offline --locked -p ace-av --features test-toolchain --test plan1405_callbacks --test linux_async -- --test-threads=1
cargo test --offline --locked -p ace-av-core --lib callback_bridge -- --test-threads=1
cargo test --offline --locked -p ace-av-core --lib async_wait_ -- --test-threads=1
target/debug/examples/m6-async-probe prepare --root "$P/static"
target/debug/examples/m6-async-probe run --root "$P/static" --out "$P/scopes" --require-static --scope-cases
```

- V-01 / AC-01　新增受检 Auto 样本，验无期限即时返回 45、延迟门闩、零期限、父域更早截止、兄弟隔离和提交前取消。等待中取消须先见已受理且等待未完成，再由独立发起者撤销，核取消字节、调用方分类和最后访问。另验完成先于取消仍取原值。
- V-02 / AC-02　用 1405 真实跨线程 provider 和 1476 进程内服务验获准回调、重入、撤权、关闭、换代和旧 token。去掉存储能力、换会话或改为未授权 CT，回调及外部效果计数为 0。合法线程调用得 63。核无 userdata 64 槽耗尽与安全复用。
- V-03 / AC-02/03　拒绝提交 `-7` 立即回收，双完成只发布 42，取消后旧 A 的 999 不覆盖新 B 的 44。迟到前保留占用，迟到后端口恢复 256，登记、快照和持有回到基线。对 AA2R 必需调用以新增 `cargo test --offline --locked -p ace-a2x-rust --lib m6_callback_cancellation` 和 1474 真实生成工程重放，核生成物行为与资源。无消费时核拒绝案例和依据。
- V-04 / AC-04　重跑 1479 真归档、保旧和恢复，核同版 ELF 与完成次序。work、review 定向验证并跑适用组，merge 冻结 `cargo t ace-foreign-contract ace-spark-av ace-spark-a2r`，按触面核 `ace-native ace-av ace-a2x` 的 Spark 工具适用性。记录原错、显式补验和未覆盖项，零选择不能计通过。

## 7. 验收标准

- AC-01 · work　Auto 侧有限等待和取消实际贯通直接 AC 与 AV，保留旧无期限语义，三类终态可观察。
- AC-02 · work　跨线程和重入符合许可与代次约束，迟到无污染，外部最后访问前不释放，回收恰好一次。
- AC-03 · work　AA2R 消费判据、执行结果与保留限制可复核，必需形状无未解决项。
- AC-04 · review / merge　按直接 AC 同版证据单独判定债务，冻结验证与十倍号批次分开登记。

## 8. 执行步骤

确认后在 Spark 已验 `master` 建 `$HOME/autostack/.wt/lang-1480/auto-lang`（`plan-1480-dev`）。登记 `$HOME/autostack/plan-artifacts/plan-1480`。主检出记进度，有原生跟踪器时同步 T 项。

- [x] T-01 work · 核四个前置交件和 `cancel.at` 的实际调用上下文，冻结 SVC-10/11 与 L 项适用矩阵，V-01/03、AC-01/03。
- [x] T-02 work · 接 T-01，接通语言作用域、Native 等待及 AV 取消，补受检门闩样本，V-01、AC-01。
- [x] T-03 work · 接 T-02，核回调租约、线程与终态，在 1405 夹具和 1479 探针补跨代反例，V-02/03、AC-02。
- [x] T-04 work · 接 T-03，按真实需求补 A2R 生成适配或拒绝用例，重放 V-01～04、AC-01～03。
- [x] T-05 review · 接 T-04，同树独立复核竞争顺序、外部最后持有和债务关闭条件，AC-01～04。
- [x] T-06 merge · 接 T-05 通过，验证冻结并集、合回、按证据更新 SD 与债务、报告归档及守卫清理。1480 十倍号交主检出按 `covered_commit` 单实例核 `cargo t all`，AC-04。

## 9. 复审记录
- `stage: new` · `PLAN-1480 r1` · `outcome: pass`（草案）。
- `stage: review`（R1）· 冻结提交 `573c1b0311` · `outcome: needs_fix`（`1b858d5dba`）：阻断项 `F-01`（`cancel_flag_ptr`/`abort_submit` 提交前并发取消空指针与槽泄漏）与 `F-02`（A2R `scope_cancel` 未锁 `w.result` 致 `DEADLINE_NONE` Condvar 丢失唤醒）。
- `stage: review`（R2）· 冻结修复提交 `cd5212940c` · `outcome: pass`（`aaee9dd5d8`，[plan-1480.md](../reviews/plan-1480.md)）：`F-01`/`F-02` 全部闭环，独立复审正式核准关闭 `D-1405-01`（`L-04` 保持 OPEN、`L-06` 分端登记），12 项新增 `--exact` 均 `0.13s`～`0.52s <= 10.000s`，`nm -u` 零 POSIX/pthread 导入，`rustfmt` 与告警清零。
- `stage: merge` · 变基主线（`git range-diff` 4/4 精确 `=`：`bdec3969da`/`31be63e77d`/`fba6c5de99`/`0c1a11c8fb`），冻结固定组并集 `ace-foreign-contract`(72)+`ace-spark-av`(4)+`ace-spark-a2r`(19) `gate_passed=true`（`85.173s`），全量 Spark 显式目标与 `--require-static --scope-cases` 全绿，`--ff-only` 合回 `master`，沉淀 SD-01/SD-02、关闭 `D-1405-01`、发布[报告](../reports/plan-1480.md)、归档清理，并于主检出单实例完成 1480 十倍号 `cargo t all` 批次对账。

## 10. 待澄清事项
T-01 由语言与运行库负责人核定现有作用域到在途请求的可达性，AA2R 负责人核定最小消费面。若需要新语法、共享 MIR 变更或新增宿主许可，先交反例及修订方案，确认前不扩面，阻断项保持未通过。
