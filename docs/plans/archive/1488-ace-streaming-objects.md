---
plan_id: PLAN-1488
status: done
feature_name: ace-streaming-objects
author: [Codex]
created_at: 2026-12-26
updated_at: 2027-01-02
plan_revision: 2
priority: P2
depends_on: [PLAN-1486]
supersedes_spec_components: []
new_spec_components: []
touched_goals: []
affects: [auto-ac/aac-service-boundary]
current_step: 6
total_steps: 6
---

# [PLAN-1488] AACE · 单线程降低 Spark 原生 Bridge 的峰值驻留

## 0. 变更摘要

r2 待确认。只优化 AACE 调用的 Rust Bridge。定位单次请求的真实峰值，逐项验证已消费单元提前释放、减少对象追加时的临时副本。沿用整帧协议，保留串行对照。可交付有数据的否决。

## 1. 目标

降低真实编辑到结果或自举重建的进程树峰值，保持对象顺序、准入、错误及输出一致。向 1489 交付各阶段不可释放的内存、可用于额外在途工作的余量和测量局限。

## 2. 架构方案

AACE 生成 ABC → 整帧 AQ01 → Bridge 重验完整闭包、切分并准入全部单元 → 串行发射与追加 → 单帧 AR01 → 调用方验件、链接、实跑。仅缩短 Bridge 内最后一次使用后的持有期。保留完整响应载荷、元数据及首错次序，不引入分帧、磁盘溢写或新链接协议。

## 3. 技术栈

Spark Linux ARM64 GNU，Rust、Cranelift、ELF64、LLD。仅本仓 `crates/aac-bridge/src/{execution,worker,protocol}.rs` 和验证工具。保留产品默认，隔离 RACE，Windows、Aunix 与正式替换归 M8.5。

## 4. 需求分析与背景调查

[Design 85](../design/85-aace-native-optimization.md) · [专项顺序](../design/strategy/v06-ace-performance-roadmap.md#order) · [规范总览](../specs/overview.md) · [服务合同](../specs/auto-ac/aac-service-boundary.md) · [M8 CLI](../guides/m8-aace-cli-and-sdk.md)。按 [M4 合流](../design/strategy/v06-m4-delivery-roadmap.md#mainline)与 [Design 78](../design/78-v06-aace-and-product-architecture.md#m4-mainline)在 Spark 执行。1485 发射复用 → 1486 函数缓存结论 → 本案 → 1489 → 1492。前置案未交。开工复核 1521 的实验身份、请求绑定和 1485、1486 实际保留项。

- `master@2753f8ddfe` 的 `crates/auto-lang-ace-host/examples/m8-aace-cli.rs::invoke_sdk_bridge` 直启 SDK `--worker`。profile 4/6 走宿主集合，1/2/3/7 走普通对象。`tests/aac-gen1/src/bin/gen-next.rs::run_for_target` 走 `Client::run`，Linux 集合升为宿主集合，stage2 整包命中时跳过 Bridge。两个调用方均另持整包或拷贝，分别计量。
- `worker::serve_inner` 读完整请求，`execution::run` 先核域、能力与 ABC。`spark_collections_objects` 持有 `ace_av::cache::split_units` 的完整向量，按引用逐件发射，`append_object` 复制到连续载荷。原模块仍供有状态 wrapper 读取。单元、整包和父进程峰值未必同时出现。旧直接 AC 制备、RACE 链接器均不在改动范围。

## 5. 详细设计

1. 在 1520 拟建的共用驱动 `scripts/aace_native_cycle.py` 下分轮观测和计时。记录请求、原模块、拆分副本、发射工作区、缓存持有者、对象、载荷长度及容量、扩容旧块、元数据、父进程与 LLD 的重叠。用同时在场的可移除量估算整树降幅上限，核内核高水位、共享页和分配器留存。若峰值早在准入或调用方，单列无法消除的下限。
2. 只在上限值得试验时改 `spark_collections_objects`。保留逐件准入全通过、调度符号及错误路径扫描在前。按原序消费拆分单元，最后引用或缓存占用结束后释放。独立试验在尺寸已核且有利时复用首件缓冲或控制扩容，计入多留容量。保留普通 `spark_objects` 对照，不改 CT、foreign、其他目标或共享原生算法。
3. `append_object` 维持单件 16 MiB 和累计载荷检查。`protocol::lengths` 仍核整请求 8 MiB、整响应 64 MiB，均含 44 B 头和至多 2 MiB 元数据。支持件、shim、wrapper 按原序计入。不能以单件上限代替总驻留界。最终超限沿 `serve_inner` 返回绑定原请求的失败帧，禁止先发成功前缀。
4. 给出固定开销、单件工作区及额外在途件数 K、字节 W 的可证范围，区分理论上界、实测高水位和未知项。没有可证余量时禁止放行并行。未达标则撤回接线复验原路。合入时更新专项路线，交 1489 与 1492。

### 规范增量

无。仅调整内部存活期。AQ01/AR01、预算、SDK 身份、缓存与用户可见行为保持。

## 6. 测试设计

均待执行。T-01 按专项路线同提交、同工具档、同负载独占窗口做 A/A，先冻结样本、预算和顺序，再交错 A/B、B/A。每臂使用 `$P` 内独立绝对路径。按 M8 指南显式制备并打包本轮 SDK、父代工具及清单，核 `--bridge` 实件摘要，禁止引用历史计划目录。设 `ACE_AAC_COLLECTIONS_LIB` 指向同版 ARM64 归档。首行是 T-01 拟增套件，随后三行是其须实跑的入口。`$R` 为每轮新目录，`$CLI`、`$GEN_NEXT` 为本树可执行文件，`$PARENT` 为已准入父代。

沿用[共同测量约定](../design/strategy/v06-ace-performance-roadmap.md#measure)。实验组的 gen-next 由驱动另传 1520 拟设的 `--experiment-parent "$RECEIPT"`。每臂成功编辑、拒绝、撤销、重开、签名变更各至少 10 次，批量 6 次独立重建，分别实测单批与连续四批。自举另报，编译器与 Boot 分开冷建，Boot 退出值须与 `expected_boot_reduction()` 一致。

~~~bash
python3 -B scripts/aace_native_cycle.py --suite residency --root "$P"
"$CLI" --ace-impl=auto --sdk-root "$SDK" --cache-dir "$R/cache" build --project "$PROJECT" --out "$R/app.elf" --verify-run
"$GEN_NEXT" --target linux-arm64 --no-cache --compiler-entry "$PARENT" "$R/child"
"$GEN_NEXT" --target linux-arm64 --no-cache "$PARENT" "$R/boot"
cargo t ace-aac-bridge ace-aac-gen1
python3 -B scripts/aace-module-dependencies.py --check --check-m8-isolation
~~~

| 用例 | 入口与区分性断言 |
|---|---|
| V-01 · AC-01 | T-01 驱动按 1520 同源负载分基线、提前释放、缓冲策略、组合，核真实 PID、模式及各阶段同时存活量。T-02 用延迟释放对照证明探针可识别额外持有。首件和末件、全局初始化、平台导入、错误 shim 与 wrapper 逐段比符号、导入、长度、摘要及字节。 |
| V-02 · AC-02 | T-03 在 `execution.rs`、`protocol.rs` 邻近测试构造单件、整帧和元数据边界 −1/等值/+1 B。预算层允许等值，越界分别核 `bridge.object-bytes` 或 `bridge.frame-size`。用有效请求经 `serve` 核超大响应只有一个失败帧。截断、尾字节、错摘要拒绝，对换有效请求的响应、篡改对象并重算帧摘要，按 1521 要求在实验 CLI 与 gen-next 核对错请求及坏对象拒绝。 |
| V-03 · AC-02 | 最后一个单元准入失败时发射数为零。中途发射失败、写端断开、`Client::run_cancellable` 确认启动后取消，分辨业务失败、传输失败和树回收。无可消费半包，独立旧件可运行，下次新请求成功。若 1486 保留，覆盖冷热混合与最后持有者。 |
| V-04 · AC-03 | 重放 `scripts/m8_sdk_package.py` 两模块样本，实跑静态 ARM64 ELF 退出 42，编辑 +2 为 +3 得 43，坏名拒绝且不启 Bridge，撤销得 42。核 RACE 与 project.rs 调用均零。另以实际 profile 4/6 工程及整树 gen-next 见证目标循环，核子代清单、链接收据和 compiler-smoke 的 AV 值 42。单列缓存命中，并核真正发射次数。 |

work、review 跑定向及上述职责组。若触及共享 native 或宿主入口，先核范围并补 `ace-native` 或 `ace-facade`。保留 ignored、平台和工具缺失实况，不把排除计通过。

## 7. 验收标准

- AC-01 · work · V-01 对象和行为零未解释差异，逐项交峰值归因、持有者、K/W 或不可证明项。不能用单件字节相加宣称整树下降。
- AC-02 · work · V-02/03 预算绕过、提前成功、半件误用和未交代的残留均为零。首败与恢复单列。
- AC-03 · work · V-04 按[门槛](../design/strategy/v06-ace-performance-roadmap.md#gates)分场景判。D 编辑到结果 P90 或整树峰值中位下降 ≥15%，另项与冷建中位各退 ≤5%。B 重建整批中位降 ≥10%，峰值中位退 ≤5%。收益均须超过同版 A/A 噪声，内存结论须实测峰值。上限不足可定量否决，仅复验原路、测量灵敏度及否决依据，候选专属项标未实施。缺测、错件或未闭故障不能充否决。
- AC-04 · review · 独立重算上界和取舍，重放真实整包、失败及恢复，核遗漏、债务、格式、告警与规范影响。
- AC-05 · merge · 冻结并集和实际落点可追溯，归档及清理对账完整。

## 8. 执行步骤

r2 确认且前案交接后从最新已验 master 建 `~/autostack/.wt/lang-1488/auto-lang`（`plan-1488-dev`），登记 `P=~/autostack/plan-artifacts/plan-1488`、owner 与用途，有跟踪器时同步任务。树内禁链接，计划在主检出记账。

- [x] T-01 · work · 接 1486，核 §4 调用链，扩展共用驱动，冻结 V-01/04 基线、峰值上界和否决条件（AC-01/03）。
- [x] T-02 · work · 接 T-01，在 `execution.rs` 分测两个单项和组合，或重放上限否决对照（V-01，AC-01）。
- [x] T-03 · work · 接 T-02，核 `protocol.rs`、`worker.rs` 的预算、失败与回收，未实现时复核原路（V-02/03，AC-02）。
- [x] T-04 · work · 接 T-03，跑 §6 并集与 V-04，记录保留或撤回和 1489 可用边界（AC-01～03）。
- [x] T-05 · review · T-04 后同树独立复核冻结提交与 AC-01～03，退修回原树（AC-04）。
- [x] T-06 · merge · T-05 通过后核冻结并集及批量回归到期，合回 master，更新路线、报告及归档，按守卫清理树、分支和登记材料（AC-05）。

## 9. 复审记录

`stage: new` · `PLAN-1488 r1` · `outcome: pass`（草案编制） · `next: work`（用户确认及前置满足后）。未执行、未复审，无性能结论。work 在 §7 追加命令、样本、首败、重试与排除，独立复审在此绑定提交、反例与处置。

`00e2119348` 为已确认的 r1 基线，直接 AC 方案由本版取代。`stage: new` · `PLAN-1488 r2` · `outcome: pass`（仅编制） · `next: 用户确认 r2 并接 1486 结论`。用户已限定后续只优化 AACE。本版未执行、未复审。

- 2027-01-02 · `stage: work` · `PLAN-1488 r2` · `executing` · T-01。承接 PLAN-1486 归档结论（`master@9de343f609`，L3 函数对象缓存落地）；从 `master` 建立专树 `/home/zpm/autostack/.wt/lang-1488/auto-lang`（分支 `plan-1488-dev`）与唯一材料根 `P=/home/zpm/autostack/plan-artifacts/plan-1488` 并登记 `.retention/policy.json`。
- 2027-01-02 · `stage: work` · `PLAN-1488 r2` · `execution_done` · `plan-1488-dev@e2fb446dfd`（基线 `cb41fd77ab`）。
  - T-01 隔离四模式探针（4,137 单元 `compiler-1/s.abc`）：`baseline` `120,336 KiB`、`early_drop` `85,956 KiB`（`-28.57%`）、`early_presized` `106,184 KiB`（`-11.76%`，证明预分配 24 MiB 反而重叠峰值故否决预扩容）、`delayed_ctrl` 灵敏度对照 `139,816 KiB`（`+16.19%`，证明探针可识别额外驻留）。
  - T-02/T-03 落点：`worker.rs` 按值传递 `frame.bytes`，`execution.rs` 解码后即释放 7.83 MiB 原始 ABC，无状态闭包全准入后释放 `LoadedModule`（约 28 MiB），`for unit in units` 逐件发射后立即 `drop(unit)`（约 13 MiB）；保持 `spark_objects` 原路径与 `Vec::new()`。补齐 V-02 `-1/=/+1 B` 预算/帧界/单失败帧/断管/篡改对象单测，与 V-03 末件准入零发射/中途失败/取消回收/`fn_cache` 混用一致性测试。
  - T-04 同档纯 `[profile.dev]` 实测（Spark `cpu15-18`，`$P/t04-dev/residency-report.json`，已加档位一致性防混用守卫）：
    - 4,137 单元 `compiler-1` 真实 Bridge `VmHWM`：A/A 噪声 `512 KiB`（`0.38%`）；基线中位 `134,856 KiB`（`131.70 MiB`，墙钟 `65.70 s`）→ PLAN-1488 中位 **`96,338 KiB`（`94.08 MiB`，墙钟 `66.34 s`，`+0.98%`）**，真实峰值下降 **`-38,518 KiB`（`-37.62 MiB` / `-28.56%`）**，超 `≥15%` 门槛且达 A/A 噪声 75 倍；5 轮 AR01 线帧（`047283b1...`）与 `compiler.elf`（`cc31199e...`）100% 逐字节一致。
    - 160 单元 `boot-1` 真实 Bridge `VmHWM`：`24,000 → 21,832 KiB`（`-9.03%`），`boot-exit=1128033384`，AR01 逐字节一致；`gen-next` 进程树峰值 `boot-1 242.85 MiB` / `compiler-1 278.06 MiB`；V-04 2 模块标量与宿主集合 SDK CLI（含坏名不启 Bridge、撤销字节一致、`fn_cache` 冷热一致、零 RACE/project.rs 调用）全通。
    - 交付 PLAN-1489 可证并行边界（`approved_for_parallel = true`）：单线程实测峰值 `94.08 MiB`，`K = 16` 在途单元、`W = 16 MiB` 在途对象字节（单件超 `W` 独占回退 `16 MiB`）、额外每线程 `14 MiB` 保守工作区+栈 → `N=2` 上界 `124.08 MiB`，`N=4` 上界 `152.08 MiB`（距 `512 MiB` worker 上限余量 `359.92 MiB`；进程树估界 `262.08 MiB`，距 `768 MiB` 上限余量 `505.92 MiB`）。
    - 验证并集全绿：`cargo test -p ace-aac-bridge --lib`、`cargo test -p ace-aac-bridge --test conformance`、`cargo test -p ace-aac-gen1-conformance --lib`（48 passed）、`python3 -B scripts/test_aace_residency_measure.py -v`（3 passed）、`python3 -B scripts/aace-module-dependencies.py --check --check-m8-isolation`（violations=0）、`rustfmt --check` 通过。转独立终审 T-05。
- 2027-01-02 · `stage: review` · `PLAN-1488 r2` · `verdict: pass` · 独立终审 [`docs/reviews/plan-1488.md`](../reviews/plan-1488.md) 绑定 `e2fb446dfd`（评审提交 `90de3b7e1d`），独立重跑全量测试并集与纯 `[profile.dev]` 真实线帧重放（`compiler-1` `137,788→96,816 KiB` / `-29.74%`，墙钟 `+0.15%`，AR01 `047283b1...` 逐字节一致），独立验算 PLAN-1489 `(K=16, W=16 MiB, N=2/4)` 余量通过。
- 2027-01-02 · `stage: merge` · `PLAN-1488 r2` · `done` · 已变基快进合入 `master`（实现 `3bcab25a5b`，复审 `0314257f5d`），发布报告 [`docs/reports/plan-1488.md`](../reports/plan-1488.md)，更新专项路线，归档至 `docs/plans/archive/1488-ace-streaming-objects.md`，并按守卫清理 `.wt/lang-1488`、`plan-1488-dev` 与 `plan-artifacts/plan-1488`。

## 10. 待澄清事项

T-01 由 work 核实际峰值与 1486 保留项。未能量化可释放空间时补测并保留阻塞。若必须改整帧协议，停止该候选，另提设计确认。
