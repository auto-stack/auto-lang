---
plan_id: PLAN-1537
status: archived
feature_name: m9-aav-borrowed-task-execution
author: [Codex]
created_at: 2026-12-30
updated_at: 2026-12-30
plan_revision: 3
priority: P1
milestone: v0.6-M9
depends_on: [PLAN-1532]
supersedes_spec_components: [docs/specs/auto-av/language-parity.md]
new_spec_components: []
touched_goals: []
affects: [auto-av/language-parity]
current_step: 7
total_steps: 7
---

# [PLAN-1537] M9 · AAV 执行挂起前已结束借用的合法程序

## 0. 变更摘要

[1370](1370-m3-async-task-cancellation.md) 已给出合法程序与非法捕获的对照。[1529 §9](../1529-m9-spark-borrow-boundaries.md) 复验发现，合法程序已经能产出 ABC，纯 Auto AAV 在执行前拒绝。沿用原程序和现有线格式，补足从 ABC 到运行值及清理见证的这一段。与 [1536](../1536-m9-suspension-borrow-checks.md) 的源码检查分开实施，在 [1539](../1539-m9-query-and-cte-handoff.md) 用同一候选复核。

## 1. 目标

在 Spark Linux ARM64 上，原例 460 先读取字符串长度，再将整数送入任务，等待完成得 42。用调度事件和资源记录证明等待、恢复及释放。错误字节码在执行前拒绝，禁止切回 Rust AV、硬编码返回值或把等待改为同步直调。

## 2. 架构方案

沿用 [Design 86 §2.1](../../design/86-v06-typed-instances-and-task-lifetimes.md#m9-product) 与 [1370 运行约定](../../specs/auto-av/language-parity.md)。先以同一 ABC 对照生产端、Rust AV 验证器与 AAV 解码，再修复被证明缺失的校验和执行。仅支持此路径必要的现有闭包、Future、计时及等待语义。保留既有普通执行、AGE、严格 CT 的限制。M11 帧变换、M12 任务树、Actor、跨线程调度及新增线格式均不在本案。

## 3. 技术栈

纯 Auto `aav/`，Rust `ace-av` 仅用于显式制备、结构校验和独立对照。以 [M8 离线 SDK](../../guides/m8-aace-cli-and-sdk.md) 的 AAV 入口实跑。测试限定 Spark AArch64，保留 Windows 与 Aunix 的后续实跑责任。

## 4. 需求分析与背景调查

- 依据[规范总览](../../specs/overview.md)、[首批分工](../../design/strategy/v06-m9-m13-delivery-roadmap.md#m9-product)和[平台边界](../../design/strategy/v06-m4-m13-platforms.md#m9)。已验输入为 `v0.6-M8.5@8fa5460e5f`。在 `f1279a9a8f` 记录的 1529 实现 `c65faf209c`、复审 `763ed5ec93` 中，460 的 SDK MIR 产出 794 B，AAV 第 0 步 `abc.decode.opcode`，470 则未产出 ABC。794 B 仅为历史观察。用[原始 460/470](../../../crates/auto-lang/test/cases/language/17_async/tasks-actors.case.ad#L3153) 重建输入，不读取预研材料目录。
- [1498](1498-m7-aav-core-interpreter-foundation.md) 和 [1502](1502-m7-aav-full-semantics-age-and-cte-takeover.md) 已有独立解码、闭包、资源、AGE 和 CTE 路径。沿用 [AAC 指令定义](../../../aac/mir/base_ir.at#L128)和[编码](../../../aac/mir/base_abc.at#L668)。Rust [闭包族解码](../../../crates/av-core/src/abc.rs#L3875)已有 `0x46`、`0x47`、`0x54`，对应 sleep、await、future。[执行器](../../../crates/av-core/src/av.rs#L11156)挂起并由调度器唤醒。不能从错误码直接认定 460 首个不支持的字节。
- 本案独写 `aav/core/{abc_decode,exec,value}.at`、必要的 `aav/driver/aav_main.at` 和专属差分测试。复用既有七文件制备清单。若需要调整 AAV 制备器，仅本案写 `crates/av/examples/prepare_m7_aav.rs`。不改 AAC、Rust AV 语义、旧用例预期或 1536 的源检查。1533、1535 可并行。无 1520 或预研分支合入依赖。

## 5. 详细设计

1. 用 460 原文复现，核对源码、工具与 ABC 摘要。由现有 Rust 解码/验证和 AAV 首次失败偏移、指令及所属函数交叉定位。验证器不可接受的输入先按生产者问题处理。正确实现已随新候选具备时，以真实差分、回归测试和复审证明，不重复开发。
2. 在 [decode_one_instr](../../../aav/core/abc_decode.at#L1127) 和 `validate_one_instr` 同步核 opcode、族、操作数宽度、槽、类型、目标和边界。无效分支也必须在执行前受检。不扩大 CT 和事件入口。不给不支持的操作赋空语义。
3. 在 [exec_core_with_state](../../../aav/core/exec.at#L1112) 及其扩展指令执行路径上实现本例实际所需的调度状态。Future 持有捕获值至完成或失败，等待者只恢复一次；sleep 恢复后继续下一条指令。记录就绪、挂起、唤醒、结果交付和终态。对已经完成的 Future 不制造伪挂起。计时语义按参考调度器，验收依据事件顺序，不靠墙钟阈值。
4. 复用 [val_release](../../../aav/core/value.at#L376) 等现有资源路径，按运行实例和代次核捕获、等待者、结果、定时器的所有者与清理。正常、运行错误、预算中止均不能遗留挂起链或重复释放。差分测试读取真实事件或专用受控观测点，常规输出、SDK 格式、AR01 不变。strict CT 在出现不允许的效果前拒绝，不能通过新路径绕过。
5. 收尾仅更新[首批路线](../../design/strategy/v06-m9-m13-delivery-roadmap.md#m9-product)的运行列。D-1529-01 的源检查和联合验证继续由 1536/1539 核实。

### 规范增量

| delta_id | 操作 | 目标 | 交付前后与理由 | 验收 |
|---|---|---|---|---|
| SD-01 | modify | `docs/specs/auto-av/language-parity.md` §PLAN-1370 | 在已有 Rust AV 等待与恢复合同旁注明纯 Auto AAV 实际支持的受检指令、闭包族限制、等待和清理证据，保留未支持面 | AC-01～03 |

## 6. 测试设计

下列均待执行。按[共用制备与门禁](../../design/strategy/v06-m9-m13-delivery-roadmap.md#m9-gates)建立本案 `P`。T-01 取 E 版参照工具与原文，复用 `scripts/m8_b4_safety_amp_verify.py::run_sdk_aac` 的 `mir` 路径，产出本案 `$ABC`。参照与新工具目录分离。T-02 新增 `tests/m9/product/1537/replay.py`，T-04 在 `crates/av/tests/m7_aav_full_diff.rs` 加入命名差分与负控。未制备时显式报缺件，不自动编译。

```bash
cargo run --offline --locked -p ace-av --example prepare_m7_aav -- "$P/prep/aav"
export M7_AAV_BIN="$P/prep/aav/aav"
"$M7_AAV_BIN" "$ABC" - 1000000
python3 -B tests/m9/product/1537/replay.py --cli "$CLI" --sdk "$SDK" --abc "$ABC" --out "$P/replay-01"
cargo test --offline --locked -p ace-av --test m7_aav_core_diff --test m7_aav_full_diff -- --test-threads=1
cargo t ace-av ace-spark-av
```

`$SDK` 须以 `--aav "$M7_AAV_BIN"` 实际重装并校验，直跑与 CLI 收据的二进制和 ABC 摘要逐项核对。`ace-spark-av` 管 Rust AV 同源对照，`ace-av` 覆盖解码及消费差分。新增自动用例及其包装逐项计时，含子进程与清理各 ≤10 s，显式制备和原集成分列。

| 编号 | 输入、断言及失败对照 | 验收 |
|---|---|---|
| V-01 | 460 源码中 `size()` 已经算出 6，任务只读 n。核 ABC 真实指令和捕获表。Rust AV 独立准入，与新 AAV 跑同一 ABC。旧工具拒绝单列。 | AC-01 |
| V-02 | 在实际指令序列构造错族、截断、越界源/目标槽、错操作数类型、未知 opcode；按原格式重新封装并验证变异确实到达目标校验。逐项受控拒绝、0 步、无外部副作用。未改原件仍成功。 | AC-01 |
| V-03 | 原例 460 为 `OK / i32:42`。另改加数为 37 得 43，加入已就绪和必须等待的顺序对照。未就绪路径真实 park → wake → 恢复各一次，正确恢复程序点，禁止总是同步完成、重复执行和提前读结果。 | AC-02 |
| V-04 | 在挂起后注入步数耗尽、任务失败，再用全新执行上下文恢复。核各分配释放与移交、待唤醒项清空、零重复释放、`LIVE_ALLOCS=0` 与 `MN-COLL live=0`。绕过唤醒或多释放一次的反控须被观测器识别。 | AC-02 |
| V-05 | 原 core/full 差分及 strict CT 的纯值、外调拒绝、预算耗尽保持原约定。对调度样本单独核 CT 不受理实际等待、无执行外调。重组包 CLI run 得 42，默认 RACE 仍不探测 SDK。保留 460 原生 `D-1144-01` 与 A2R `a2x.unsupported-op` 的原边界。 | AC-03 |

## 7. 验收标准

- AC-01 · work　V-01/02 有逐指令证据，错误输入在任何执行前准确拒绝。不能以校验和失败代替操作数验证。
- AC-02 · work　V-03/04 同源实跑、完成值及生命期逐项可核，零借用泄漏、零失效唤醒。总存活数只作补证。
- AC-03 · work　V-05 在独立 CLI/SDK、受影响固定组和差分实测均通过，原排除、首败、重放与新增用例耗时列明。
- AC-04 · review　独立复审核冻结提交、V-01～05、错误对照、调度及资源所有者、执行隔离与 SD-01。无未处置警告、遗漏、伪造或新回落。
- AC-05 · merge　在最新已验主线候选复核受影响组并集和 V-01～05，核同批改动，交 1539 同版复验。沉淀 SD-01、归档、守卫清理。不能凭 AAV 通过关闭 470 或 M9 全期。

## 8. 执行步骤

确认后自 Spark 已验 `master` 建 `~/autostack/.wt/lang-1537/auto-lang`、`plan-1537-dev`。登记 `P="$HOME/autostack/plan-artifacts/plan-1537"` 归属、用途与在途状态。每步独立记录命令、结果和证据。

- [x] T-01 · work · 接 1532。核 460 对照、首拒指令及生产归属，V-01 / AC-01。若源不再产生合法 ABC，按 §10 分流。
- [x] T-02 · work · 接 T-01。在 `abc_decode.at` 及新增重放入口核必需指令准入与负控，V-01/02 / AC-01。
- [x] T-03 · work · 接 T-02。接入 `exec.at` 的受检等待、恢复与结果移交，V-03 / AC-02。
- [x] T-04 · work · 接 T-03。核 `value.at` 清理、受限执行与真实调度差分，V-04/05 / AC-02/03。
- [x] T-05 · work · 接 T-04。执行 §6 全部适用命令，列出实跑、排除和首次失败，冻结提交及 ABC 交件，AC-01～03。
- [x] T-06 · review · 接 T-05。独立重放并提交 `docs/reviews/plan-1537.md`，AC-04。
- [x] T-07 · merge · 接 T-06 通过。核候选、合入、向 1539 给出版本与制备方式、归档和清理，AC-05。

## 9. 复审记录

2026-12-30 · `stage: new` · PLAN-1537 r1 · `outcome: pass`（仅计划起草）。用户同意首批产品立项，执行方案待确认。未建树、未实施、未运行上述测试。`next: work` 须在用户确认本版后启动 T-01。

2026-12-30 · `stage: work` · r1（用户批准 `54d07862eb` §1～8）进入执行。基线 `54d07862eb`，`~/autostack/.wt/lang-1537/auto-lang` / `plan-1537-dev`。同组只读 Parser `ec94e23571`、Down `ec81459e1b`。材料和可删缓存 `~/autostack/plan-artifacts/plan-1537` 已登记。独立终审和合入门待执行。

**T-01 改前实测。** Spark aarch64，rustc 1.100.1，Cargo.lock SHA-256 `4b2c13cc23f5244fa4b8c0a67fb325b1fead0e404c27512b9e91932f10a3bdb9`。签收参照 `plan-1510/sdk-v1` 经 `scripts/m8_sdk_package.py --validate-sdk` 通过，清单 SHA-256 `ed24607fd9ba26e3808c8b1ee4abce67ee95211d36bc42c20461fe10d15ce447`。专树 `CARGO_PROFILE_DEV_DEBUG=0 CARGO_BUILD_JOBS=10 RUSTC_WRAPPER= cargo --config 'profile.dev.package.sha2.opt-level=2' build --offline --locked -p auto-lang-ace-host --example m8-aace-cli` 退出 0，38.574 s，CLI SHA-256 `ac0f92542638a0face75adf7f70e10b5b372263a619674fbf9180e043160e83a`。原有 Rust 告警另核。

- V-01 · 460 原文 SHA-256 `95c4063ae43ed6c648431befafc67229a2e47c4495790389fe1ee780a1302839`，SDK mir 0.134505 s，ABC 794 B SHA-256 `ecd40164fc30f0682dc59394898d7873fbeadb3ed68eff72c0b37d5631c02ba3`。旧 AAV 0.007911 s，退出 3 / abc.decode.opcode，0 步、零存活。Rust 探针制备 1.510 s，verify_abc_bytes 和 execute_sched 0.008 s，33 步 42，挂起、唤醒、文本分配各 1，存活 0。源 n 是 i32，Move 捕获。SchedFuture 0x54 在 285，await 303，sleep 377。解码修正后确实执行到第 11 步才报 av.trap.unsupported。
- `54aee24328` Rust 对照，test 制备 `cargo test --offline --locked -p ace-av --test m7_aav_core_diff --test m7_aav_full_diff --no-run` 41.206 s，增量 2.283 s。运行各 test 二进制筛选 `m9_1537_` 命名项，`M7_AAV_BIN=$P/prep/task1/aav`。实物 ABC（`M9_1537_ABC=$P/baseline/460.abc`）与源码重降两条路径各通过 2/2。正常及 CT 0.027/0.088 s，非法操作数 0.023/0.066 s，均含启动清理，未分开计时。这是中间版本的定向结果，待冻结复验。

**V-01～05 · 工作候选 `185d7408d5261506d7a3e088ef3b32fd26dee74f`。** Rust 对照 `54aee24328`。按 §6 显式制备，专树 runtime-dev 1.118 s、prepare_m7_aav 与 av-worker 编译 29.875 s、`target/debug/examples/prepare_m7_aav "$P/prep/aav"` 9.70 s（364 单元，2,049,840 B）。AAV SHA-256 `a2c32e87ffc2804d755f6f489c473bc6ed315286d617e69ee57d413e8d4264e6`。以 1510 签收四项未改工具、专树 runtime-dev 和新 AAV 独立重装 `$P/sdk-02`，制备和验证 0.517/0.115 s，SDK `9763cb370cafedad68adc82ac4961d3a55c1eb6582d9c7c0d52116a3a18a89b4`。

- `M7_AAV_BIN=$P/prep/aav/aav`，§6 replay.py 的 `--abc "$P/baseline/460.abc" --out "$P/replay-02"` 通过 45/45、零排除，墙钟 1.910 s 含包装，发现 0.005857 s，脚本主体合计 1.805580 s，清理含在各项。原始 ABC 在新包 CLI 与直跑一致。保留捕获第 11 步，13 挂起，14 开始任务，15 计时，16 恢复，19 发布并释放，20 唤醒且同一步取值 42，21 关闭，存活均 0。两个任务逆序等待时虚拟时钟 3→28。四阶段耗尽、任务失败和恢复、strict CT 和默认轨均符合预期。只覆盖延迟启动的无参标量任务，首次 await 先挂起，结果已发布的恢复轮次不重复挂起。
- §6 原 core/full 差分合计 2.657 s，执行 9/9（1.30 s）和 11/11（1.07 s），无排除，未拆其余阶段。`scripts/aace-module-dependencies.py --check --check-m8-isolation` 3.960 s 退出 0。Rust 格式及 git diff --check 通过。固定组、独立复审与合入仍待核。
- 各例秒数（含子进程，首次 43 例版本 1.58 s 另存）。unknown 0.006753、future.src 0.008449、future.dst 0.008284、wait.src 0.008367、wait.dst 0.008231、sleep.src 0.008491、future.not-closure 0.008744、future.not-int 0.008839、wait.not-int 0.009053、wait.not-port 0.008886、wait.dst-not-int 0.005453、sleep.type 0.009011、closure.borrow 0.009144、closure.capture-type 0.009077、closure.field 0.005690、closure.callee 0.008518、dead.sleep 0.005396、future.short 0.005727、wait.short 0.005819、sleep.short 0.004126、data.valid 0.003629、data.84 0.002112、data.71 0.003219、data.70 0.002015、original 0.287113、complete 0.007889、missing-wake 0.000006、duplicate-release 0.000004、edited 0.290842、edit 0.018744、without-timer 0.240811、immediate-return 0.007487、unstarted 0.278582、never-polled 0.011345、reverse-waits 0.314635、reverse-timers 0.018089、negative-delay 0.012867、exhaust-retain 0.011073、exhaust-park 0.011378、exhaust-sleep 0.007475、exhaust-publish 0.012421、task-error 0.012146、cte 0.006414、recover 0.012368、race 0.073282。

固定组平台分工按 [PLAN-1394 SD-01](../../specs/auto-test-case/fixed-regression-baseline-and-ownership.md#L137)。`cargo t --list` 0.256 s 和 `cargo t ace-av ace-spark-av --select-only` 0.110 s 均退出 0，未执行用例。`cargo t ace-av ace-spark-av --prepare-only --debug-tools --out "$P/union01-prep"` 128.221 s 后退出 2，0 执行。两份归档已编，trace-runtime 构建 0.14 s 成功，Spark 产出 libace_trace_runtime.a，[工具清单](../../../scripts/test-governance/toolchains.json#L128) 仍要求 Windows ace_trace_runtime.lib，且 av-providers 仅在 Windows 提供。保留原失败，禁止造同名文件。按既有 `mixed_split_required` 分类分列 Spark 固定组、同源调度和库级对照，Windows 专项留原平台，通用组不记 PASS。

2026-12-30 · stage: work · r1 · outcome: pass · next: final review。T-01～05、AC-01～03，`plan-1537-dev` 提交 `185d7408d5261506d7a3e088ef3b32fd26dee74f`，基面 `54d07862eb`，5 文件，专树干净停写。未变的 SDK 工具、调度与测量见上。SD-01 仅补入语言齐平规范 §PLAN-1370 下的标量任务、拒绝和清理范围。原生与 A2R 的 460 历史边界不变，470 属 1536。

- 等待 1533 专测及 1535 it03，Spark 组制备后让出约 14 s。§6 经平台拆分，`cargo t ace-spark-av --prepare-only --debug-tools --out "$P/spark01-prep"` 2.393 s，`cargo t ace-spark-av --timings --run-prepared "$P/spark01-prep/prepared.json" --out "$P/spark01-run"` 41.212 s（驱动 40.663 s），实跑 4/4、零排除、无漏跑，child_validation.valid，准备与运行 source_state 均 `c72b7fdcc701bab8…`。旧例耗时未作新增用例。其余未拆相位含在整命令。
- `cargo test --offline --locked -p ace-av --features test-case-batch --test conformance -- plan1090_tasks_actors:: sched_m2_968:: plan1086_ownership:: --test-threads=1` 42/42（含 1370），过滤 2048，编译/运行/总 8.61/0.18/8.841 s。`cargo test --offline --locked -p ace-av-core -p ace-av -p ace-session-host --lib --features ace-av/test-case-batch -- --skip '::performance::'` 74+150+1 全通过，无排除，编译 3.14 s，运行 1.09/0.07/0.00 s，总 4.369 s。仅复用身份一致的结果，若改动退回相应验证。

### r1 独立复审 · needs_fix

2026-12-30，独立复审人 final_review_1537 在原树对 `185d7408d5261506d7a3e088ef3b32fd26dee74f` 留下 [复审记录](../../reviews/plan-1537.md)（仅复审提交 `7f4c06c40d0e9547bccf0443d07b0314a9633ecc`）。原例及 45 项 1.833620s、Rust 两例各双路径重放通过。F-01 阻断 AC-01/04。独立变更 460 的读取、操作数类型、形参角色及未启动子任务等九例，Rust Verify 均拒绝，AAV 可进入调度或返回 uninit。重开 T-02/T-05、保留 T-01/03/04 的原版本记录，T-06 待重审。r2 须在准入阶段验证使用前定义及操作数类型，补入可复跑负控，重跑受影响验收。未放行合并。

### r2 · T-02/05 修订与重放

- `1f807afe76` 增加 F-01 九例、分支汇合及同槽复用等对照。`7d88e8f36c35870a46c5fb913310116515d09217` 核签名、槽、操作数与所有入口路径的确定初始化，未启动任务也在解码期核对。旧件 0.191 s 在 sleep.uninitialized 即实跑 15 步，分支漏写时仍得 42。fix1 用保留字制备失败（0.446 s），fix2（10.126 s）虽 66/66，源码重降（0.058 s）误拒同步借用。fix3（10.206 s）区分同步 Str→StrView 和 Future 借用，66/66 及两路 Rust 对照转绿。单槽差分另发现移走后原槽及已消费句柄的普通读值过严，fix4 保留普通值，同时禁止二次等待。
- fix4 `prepare_m7_aav` 10.144 s，375 单元、2103496 B，AAV SHA-256 `0668ea02b11496591c263c5a4ad9e68652a42ff3c5a3ce4e465306fc76437eab`。新包 `$P/sdk-fix4` 组包及校验 0.535/0.103 s，digest `5fb4fd4bbf9bf120c41cf2644e20416f491fb9c2c912e9b1e420271c7aac5d4d`。初跑 74/74（发现 0.005563 s，2.120854 s，整命令 2.207 s），21 项对照 0.272 s。单槽 326 项 3.322 s，276 同拒，38 同成功，另 12 项 AAV 0 步拒绝而 Rust 仍放行，详记 [D-1537-01](../KNOWN-DEBT-AND-RISKS.md)。未改 Rust AV 产品。
- 冻结后实核包内外同件、SDK 校验 0.113 s、`replay-r2-final` 74/74 无排除，1.969323 s（最慢 0.331295 s），总 2.065 s。依赖与隔离 3.546 s。原 `m7_aav_core_diff` 9/9（1.31 s）与 `m7_aav_full_diff` 11/11（1.13 s），含编译整命令 5.106 s。命名 Rust 测试再制备 0.197 s，原件 0.019/0.021 s、源码 0.083/0.086 s，两路各 2/2，发现和清理含各命令内。
- B4 末项 PID 2672783 约等 25 s。确认只有本调度 1535 独立的 Gen3 自举两路且无其它组后，工作阶段单跑 `cargo t ace-spark-av`。制备 6.283 s（整 6.458 s），驱动 40.793 s（整 41.336 s），组 4/4、排除 0、40.417 s，发现及清理未单列。混合组仍按 r1 所列平台拆分，Rust 库和 conformance 无代码变化，保留原证据和未跑边界。T-05 完成，交独立 r2 复审。

### r2 独立复审 · needs_fix

独立复审人 final_review_1537 对 `7d88e8f36c` 追加[第二轮记录](../../reviews/plan-1537.md)（`01f6b30e4f48786dc85f59d8e2c44a33ae4cef96`）。74/74 重放 2.108151 s，Rust 两路 4/4，F-01 九个反例全部关闭。F-02 仍阻断 AC-01/04。SDK 460 原件在 View 至 BorrowEnd 之间的 Drop、Move 未被拒，源码重降的同步借用闭包还会被复制、提前失去来源或漏调。T-02、05 重开，T-06 待重审。

前两轮遗漏源于先测操作数结构、再核定义使用，均未保留借用和来源之间的生存关系。r3 在同一控制流上区分所有前驱都已定义与任一前驱可能持有的借用，关联视图别名及来源，核对持有期间移走、释放和重写的冲突，另按同步闭包的移动、调用与清理约定检查。两种真实形态各需合法释放后操作与非法提前操作的对照，防止放宽或过度拒绝。

### r3 · T-02/05 修订与重放

- `6b54e39c16` 与 `3f744bbb73cee1dfc68ea087f2a0c54ac5409fff` 增加跨块视图别名及闭包捕获的活期核验。确定初始化取交集，每个视图可能引用的根取并集，区分调用时转移和返回视图，另核同步闭包来源、Move 别名、调用及释放。旧版 51 项仅 20 项达标，31 项漏拒（1.230 s），view.drop-before-call 被执行了 22 步。fix5 制备 10.342 s，113/113 及 51 项通过，补循环及调用对照后 60/61，copy-static-without-end 误清旧根。fix6 已修复。
- `$P/prep/fix6/aav` 10.484 s，379 单元、2136416 B，SHA-256 `960613f0b71a5041a8e2bee0435e3af893e661f3bb2da8e975b599847dba0136`，`$P/sdk-fix6` 组包 0.497 s、校验 0.093 s，digest `e9e25191c6be75c307840231d9a6eeeb06003e93b7d2bd1163f3ffb22087f9b5`。123/123（发现 0.004988 s、执行 2.325800 s、整命令 2.404 s）。普通/跟踪/Rust 对照 61/61，1.311 s，含 12 条真实源码重降变更，AAV 21 正、40 零步拒。326 个槽变化 3.302 s，原 276 同拒、38 同成功、12 既有差异保持。另有两例重绑借用来源，Rust 在执行期 InvalidHandle。BorrowEnd 后重读 Rust 仍可返回 42，AAV 三例均在准入期拒。未修改 Rust。
- 冻结后 `sdk-check-r3-final` 0.104 s，`replay-r3-final` 123/123，2.398705 s（最慢 0.330287 s），总 2.516 s，依赖/隔离 3.240 s。原 core/full diff 9/9、11/11（1.31/1.07 s），总 7.901 s。命名两例制备 0.196 s，原件 0.021/0.021 s、源码 0.068/0.094 s，各 1/1、过滤 10，含清理。
- `cargo t ace-spark-av` 在仅本调度 1535 Gen2 两路自举时按工作阶段单组制备 6.464 s（总 6.661 s），驱动 40.689 s（总 41.226 s），组 4/4、0 排除，40.351 s，发现及清理未单列。平台分工及未改 Rust 同 r1/r2。T-05 完成，交独立复审。

**T-06 独立终审。** 2026-12-30 · r3 · review_scope: final · outcome: pass。原复审人独立核 `3f744bbb73cee1dfc68ea087f2a0c54ac5409fff` 和主簿 `519ee451d3`，仅提交[复审记录](../../reviews/plan-1537.md#round3) `73316e08c37513f9e8c567e8f1dfba3dd6516866`。123/123、三方 61/61、追加独立构造 31 项，核两形态及冻结测试收据。F-01、F-02 均关闭，AC-01～04 成立。SD-01 限语言齐平规范 §PLAN-1370，保留 D-1537-01 及平台边界。

**T-07 · 合入和规范。** 以 `master@d7395bf369` 为基线，主检出仅有既存、未暂存的 time_shims.rs，SHA-256 `e2296f0b75ba8aa3f7619a760de2620842728597727dcd47dc12445094fda2c8` 未变，未携入专树。核 r3 实现、独审和 SD-01。主线相对原基线仅文档变化，专树 rebase 后 10 项 range-diff 全等，二进制补丁逐字节一致。修复 `3f744bbb73` → `c210b3c457`，独审 `73316e08c3` → `8742d64050`，规范 `c4ad117c67` → [合入报告](../../reports/plan-1537.md) 的 `28cc4acaee5c682d164398507b921d3f186bec99`。平台分工下复核 r3 同源组并集和依赖，复用未变证据。落地前再跑 123/123（2.549388 s，总 2.638 s），隔离 3.023 s。主检出 ff-only 后核规范 SHA-256 `d2b5b4d87304f0920017f0fb2e6978288fd3ea9a1e829df7238736577f55cc56` 和复审 SHA-256 `7cd03dd385c90c5d7852ead0549d16327c13af4081bb8d17f673b065fec995b5`。AC-05 的交付给 1539 见报告。原料、失败与临时制备均在 P 和专树，无跨案交件依赖。

批次核查以 `d8acc90657` 为上次收据，已归档 1526、1531、1532，没有整十交付。M8.5 既有批次见 1532 §9，`cb0a036d0a` 至本案合入前代码未变，32/35 和三个既有失败见 D-1532-01，未改写批次覆盖。1537 单案无新批次触发。

**归档后核验。** `af50097cac` 中计划、报告和独审 SHA-256 前缀依次为 ed993455e7e1、85766ce5c522、7cd03dd385c9。核 7/7 及相关五文件 127 个本地链接。按 Spark 1525 同等守卫，查 find -P、lstat、实际仓库、已合入祖先、持有与进程引用后，移除专树及组内两个 detached 依赖和临时分支（57542 文件、19798532461 B）。清除本案 P（1132 文件、1507391852 B），加锁更新 policy.json 从 scopes 转 deleted，无持有或遗留。

## 10. 待澄清事项

T-01 由 AAV 负责人定位首个不兼容字段。若 Rust 基准也拒同一 ABC，先保留失败样本，以同一版本有效的最小闭包 ABC 并行验证独立运行时，不对非法输入放宽。生产者缺陷交 1536 及其上游处理，取得合法原例后才能完成 V-01/03。若需要新线格式、改变语言行为或扩大调度能力，先提交影响和修订方案供确认。
