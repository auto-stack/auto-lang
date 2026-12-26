---
plan_id: PLAN-1471
status: archived
feature_name: "M6 · 直接 AC 的 ARM64 异步端口实链调查"
author: [Codex]
created_at: 2026-12-26
updated_at: 2026-12-26
plan_revision: 1
priority: P0
depends_on: [PLAN-1405, PLAN-1412, PLAN-1467]
supersedes_spec_components: []
new_spec_components: []
touched_goals: []
affects: []
current_step: 6
total_steps: 6
---

# [PLAN-1471] M6 · 直接 AC 的 ARM64 异步端口实链调查

## 0. 变更摘要

重测 [D-1405-01](KNOWN-DEBT-AND-RISKS.md) 在 1412 之后的实际边界。用一条受检 Auto 调用，定位从编译、发射、静态归档、等待到回收的第一处阻断，给出可裁定的实现路线。

## 1. 目标

为 [M6 B5](../design/strategy/v06-m6-delivery-roadmap.md#services)提供真实可重放的 ARM64 程序、ABI 和缺口说明。回答“现有直接 AC 能否调用、能否等待、谁负责最后释放”。这是有界调查，结论允许是已定位的失败。不在本案变更生产链接策略、引入新的 libc 依赖或关闭原债务。

## 2. 架构方案

保留三组对照。用 1405 的 AV 与 POSIX 端口验证夹具及原协议，用 1412 的同步外部库验证 ARM64 直接 AC 制备，用同源异步请求从直接 AC 真实入口逐层核实。若真实入口提前拒绝，仅在隔离探针单独检查下层对象与符号，分开报告。

## 3. 技术栈

Spark Linux AArch64 GNU、Rust、C、AAPCS64、Cranelift、LLD、ELF、`readelf` / `nm`、`ace-collections-runtime`。只在 Spark 本机验证。测试体不编译 provider，不并发争用同一端口表。

## 4. 需求分析与背景调查

[Design 78 §3.1](../design/78-v06-aace-and-product-architecture.md#m6-gate) · [M6 首批](../design/strategy/v06-m6-delivery-roadmap.md#first) · [M5 交接](../reports/plan-1467.md) · [规范总览](../specs/overview.md)

规划基线为 Spark `auto-lang/master@0a43610bb3`。当前授权限规划。确认后只在语言仓实施，产品默认 RACE、显式 AACE，`aace-dev` 只读。外仓按提交只读。Windows、Aunix 和默认切换归 M8.5。

- [1405](../reports/plan-1405.md) 的 `crates/av/tests/plan1405_callbacks.rs::sysv_async_object` 检查 SysV 对象，`crates/av/tests/linux_async.rs` 直接引入端口模块。[Linux 端口合同](../specs/auto-abi/resource-and-callback-bridge.md#linux-ports)没有用它们证明 ARM64 直接 AC 的静态运行库已实链。
- [1412](../reports/plan-1412.md) 已让 `crates/native/src/link_driver.rs::ArmRuntime::Language` 接收受检 `extra_libs`。应重核历史“外部归档被拒”的适用条件，单列线程、时钟、同步原语和宿主依赖。
- `crates/native/src/lower.rs` 在 `ace_async_port_wait` 前生成 `-1`。`crates/collections-runtime/src/async_port.rs` 的有限超时与 `crates/a2x-rust/src/foreign_bridge.rs` 的等待是另外两条路径。语言级等待与取消归 [L-06](../specs/auto-abi/ffi-capability-gap-audit.md)，不以进程截止冒充语言取消。

## 5. 详细设计

1. 新增 `crates/native/examples/m6-async-probe.rs` 与必要的同名夹具目录，用现有 `crates/av/tests/plan1405/` 的头、实现和实测输入。准备阶段以本机目标生成审核清单和独立静态归档，核逻辑声明及实际异步尾参 `done / ctx / cancel_flag`。保持真实 C 实现，动态对象和静态归档分别查来源与机器。沿用 `ace-linux-ac-lang` 的请求和 `build_direct_ac_linux_with_foreign` 正常入口。
2. 对 `use.c cb_c` 的 `twice(18, 2.5.to(f64))` 记录实际达到的声明准入、受检 MIR、外部调用、发射、归档与链接、ELF 执行和端口终态。逐层用对象或实际错误印证，列首败前最后成功步骤、生产入口、符号和诊断。检查 `libace_collections_runtime.a` 实际编入的定义、未解析引用与最终链接依赖。缺符号时定位到条件编译或链接环节，禁止用空实现或手工伪造返回值补齐。
3. 现有 `twice` 在提交内完成，只能证明即时完成。另用可控门闩确保一次完成发生在提交返回后。受检路径未到达时，独立端口/AV 证据单列，未到达阶段写待验。对可执行程序给出外层截止和进程回收。拒绝、超时、关闭后核旧 ELF、临时目录与未完成工作。
4. 比较保留零 CRT 静态运行库、由已核准的宿主服务承接两种路线，按调用级授权、实际链接依赖、资源所有者、取消与重入、迁移成本和独立恢复列优劣。明确下一案最小改动、兼容风险、验收输入与需裁定的运行时边界。任何替代路线须过同一外部语义验收，只有直接 AC 条件满足才可另行关闭 D-1405-01。

更新 M6 首批与 B5，按 1468 的消费清单说明哪些 M7 调用会受阻。未查到必要调用仍须归还原债务责任人。

### 规范增量

无。新增显式探针与调查结论，生产 ABI、目标、等待和权限约定保持。若后续改变合同，另案登记。

## 6. 测试设计

全部待执行。work 在 `P` 内使用独立输出。按 [1407 §6](archive/1407-m35-spark-s3e-arm64-parity.md)仅构建 ARM64 三库、worker 和 Linux 示例，设置 `ACE_LINUX_ELF_LINKER`，不制备 x64 或 Python provider。下列 `m6-async-probe` 参数为本案拟交接口，`prepare` 仅在准备阶段编译夹具，`run` 使用已准备的库和工具。

```bash
set -e
P="$HOME/autostack/plan-artifacts/plan-1471"
mkdir -p "$P/tmp"
export AUTO_PLAN_ARTIFACTS="$P" TMPDIR="$P/tmp"
cargo build --offline --locked -p ace-av --example prepare_1405
export AV_CALLBACK_FIXTURES="$P/callbacks" RUST_MIN_STACK=16777216
target/debug/examples/prepare_1405 "$AV_CALLBACK_FIXTURES" aarch64-unknown-linux-gnu
cargo test --offline --locked -p ace-av --features test-toolchain --test plan1405_callbacks --test linux_async -- --test-threads=1
python3 -B scripts/spark_parity.py language --case av.parity.1093.explicit-c-library --out "$P/sync"
cargo build --offline --locked -p ace-native --example m6-async-probe
target/debug/examples/m6-async-probe prepare --root "$P/static"
target/debug/examples/m6-async-probe run --root "$P/static" --out "$P/run"
cargo test --offline --locked -p ace-native --lib arm64_extra_archive_rejects_wrong_machine_and_preserves_previous_elf
```

- V-01 / AC-01　核 C↔Rust 与 AV 的 `6.5 / 63 / 45`、拒绝提交、取消后旧 A 的 999 不得替代 B 的 44，端口复用后 256 空闲。同步直接 AC 真实 `c_strlen("hello")` 得 5。缺制备或只有 SysV 结果不能作为正控。
- V-02 / AC-02　原生主路径必须实际尝试。成功时核 ELF64 AArch64、实调计数、`45` 与依赖。失败时保存首个生产错误并以只改变一个条件的对照验证归因。用 `readelf -hW -dW`、`nm -u` 和定义表区分丢失端口、宿主依赖及错机器。单独运行成功的 C/端口程序不填入 AC 结果。
- V-03 / AC-02/03　旧单测用 `not-an-archive` 与 `OLD_ELF_BYTES` 见证拒绝和保旧。新增探针须另用格式正确但机器字段不符的真实成员及此前可运行的 ARM64 ELF。错机器、缺 `foreign.async`、服务拒绝、完成两次、注销后迟到，列每项实际可达层次。验证已发布旧 ELF 字节和下一次运行、端口余额和进程终态。可控延迟须见等待或未完成状态，再放行完成，禁止仅凭休眠或杀进程判定。若直接路径未到达，保留上游阻断和下层独立对照。
- V-04 / AC-04　review 选择一个不同有效入参，例如 20 与 2.5 对应 50，或对首败给独立最小反例。work / review 核定向目标及 `cargo t ace-foreign-contract ace-spark-av`。merge 在冻结提交复核显式探针、原受影响用例和上述组，核 `ace-native` 在本机的工具条件，适用时纳入。无法制备则保留首错和差额。`ace-linux` 是 x86-64 专项。

## 7. 验收标准

- AC-01 · work　同步与异步对照实跑，目标、库和实际调用链可核实。
- AC-02 · work　受检 AC 主路径有可重复的完整结果或定位到具体层的首败与区分性对照。环境未准备、只见超时或零命中不足以交付。
- AC-03 · work　即刻/延迟完成、取消/超时、最后释放、静态/宿主路线和 L-06 各自有证据或具名未达原因，B5 可据此立案。
- AC-04 · review / merge　核原算法、运行库及目标约束无改动，区分调查结论与能力交付，保留真实债务状态。

## 8. 执行步骤

确认后从当时已验 `master` 建 `$HOME/autostack/.wt/lang-1471/auto-lang`（`plan-1471-dev`），核对实际基面、锁与同级依赖。计划簿记留主检出。登记 `P=$HOME/autostack/plan-artifacts/plan-1471`，日志和夹具副本仅存此处。复审沿用同树冻结提交。合回 `master` 后按仓规核对输出、守卫和清理。

- [x] T-01 work · 重建 1405 与 1412 对照，核 1468 消费方和实际符号，V-01、AC-01。
- [x] T-02 work · 接 T-01，新建探针与单独制备入口，重放受检路径及首败，V-02、AC-02。
- [x] T-03 work · 接 T-02，用错机器、缺权与延迟完成区分失败层，复核恢复与资源，V-03、AC-02/03。
- [x] T-04 work · 接 T-03 与 1468 首版清单，在本计划记录矩阵和两种路线，给 B5 交复建命令、风险与关闭判据，AC-03。
- [x] T-05 review · 接 T-04，独立复核 V-01～04、AC-01～04，查未达项和替代路径误报。
- [x] T-06 merge · 接 T-05 通过，冻结 V-04，提交调查报告及 B5 交接、归档和清理，AC-04。

## 9. 复审记录

- `stage: new` · `PLAN-1471 r1` · `outcome: pass`（草案已备）。
- `stage: final` · `PLAN-1471 r1` · `verdict: pass`（0 阻塞）· 受审实现 `dadc14b76c` / 复审文档 `f39cc130b3`（[docs/reviews/plan-1471.md](../../reviews/plan-1471.md)）。
- `stage: merge` · 冻结固定组并集 `ace-foreign-contract`（70/70，`0.259s`）+ `ace-spark-av`（4/4，`49.097s`）全绿（`gate_passed=true`，`source_state == prepared_source_state == a380348d202c…`）；显式对照 `plan1405_callbacks` 6/6、`linux_async` 1/1、`1093` 同步 `av=5`/`ac-direct=5`、`m6-async-probe` 默认 `18, 2.5` 与 V-04 异参 `20, 2.5` 全通过、`arm64_extra_archive_rejects_wrong_machine_and_preserves_previous_elf` 1/1。`D-1405-01` 保持 `OPEN`。完整实链定位矩阵与路线 A/B 对比见交付报告 [docs/reports/plan-1471.md](../../reports/plan-1471.md)。

## 10. 待澄清事项

Native 与 ABI 负责人在 T-04 明确现有目标上可复现的约束。需改变零 CRT、引入线程宿主或新增运行库协议时，在 B5 实施前提交选择依据并取得裁定。
