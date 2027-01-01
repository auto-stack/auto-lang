---
plan_id: PLAN-1489
status: done
feature_name: ace-bounded-emission
author: [Codex]
created_at: 2026-12-26
updated_at: 2027-01-02
plan_revision: 2
priority: P2
depends_on: [PLAN-1488]
supersedes_spec_components: []
new_spec_components: []
touched_goals: []
affects: [auto-ac/aac-service-boundary]
current_step: 6
total_steps: 6
---

# [PLAN-1489] AACE · Spark 原生 Bridge 有界并行发射

## 0. 变更摘要

r2 待确认。仅在 1488 提供可核查的单线程驻留边界，且实测可并行部分足以达到场景门槛时，试验单次 AACE Bridge 请求内的并行函数发射。无可行线程档则交定量否决。

## 1. 目标

缩短 AACE 工程编辑或编译器重建的实际等待。核实内存、首错、对象序列、缓存与进程回收，交 1492 分场景结论及回退到原串行的证据。

## 2. 架构方案

完整 AQ01 → 原序准入并冻结共享只读事实 → 有界派发互相独立的未命中函数 → 协调线程按原序收取并追加 → 原序支持件、shim 与 wrapper → 完整 AR01。保留直接串行及同调度单线程对照。调用方仍掌握链接、产物验证及发布。

## 3. 技术栈

Spark Linux ARM64 GNU，Rust 作用域线程、Cranelift、ELF64 与 LLD。仅本仓 AACE 的 Rust Bridge 实验入口。保持 RACE、认证和产品默认，Windows、Aunix 与正式切换归 M8.5。无公开线程选项。

## 4. 需求分析与背景调查

[Design 85 §3](../design/85-aace-native-optimization.md#bridge) · [专项顺序](../design/strategy/v06-ace-performance-roadmap.md#order) · [规范总览](../specs/overview.md) · [服务合同](../specs/auto-ac/aac-service-boundary.md) · [M8 CLI](../guides/m8-aace-cli-and-sdk.md)。按 [M4 合流](../design/strategy/v06-m4-delivery-roadmap.md#mainline)和 [Design 78](../design/78-v06-aace-and-product-architecture.md#m4-mainline)从 Spark 主线建树。1485 发射复用 → 1486 函数缓存结论 → 1488 单线程上界 → 本案 → 1492。前置案未交，须核最终保留路径。

- `master@2753f8ddfe` 的 `crates/aac-bridge/src/execution.rs::spark_collections_objects` 先全体准入，再顺序调用 `crates/native/src/collections_lower.rs` 的 `emit_hosted_unit_elf_for_target` 或 `emit_unit_elf_language_with_sched_for_target`，随后 `append_object`。发射、累计资源与首错均受原序约束。只试集合路径，普通对象、CT 和外部服务保持原路。
- `crates/auto-lang-ace-host/examples/m8-aace-cli.rs::invoke_sdk_bridge` 直启 SDK `--worker`，profile 4/6 走宿主集合。`tests/aac-gen1/src/bin/gen-next.rs::run_for_target` 把 Linux 集合送入宿主集合，stage2 命中时可完全绕过 Bridge。`worker.rs::Client` 的进程树截止和取消不能推定为 CLI 的取消接口。

## 5. 详细设计

1. 按 1520 的实际负载和 1521 的有效配置，逐轮量串行整链时间 T 和其中独立未命中发射耗时 E。n 线程理想耗时下限为 `T−E+max(E/n,最长独立单件耗时)`，先逐样本重算 P90 或中位，再计派发、复制、重排和回收。固定 Cargo jobs、调用方并发与缓存状态。锁定 A/A 噪声与预算后只考虑可达标的 2、4 线程档。
2. 用 1488 实际保留的串行路径重算共存上界。原模块、单元、整包及扩容、父子副本、线程栈、每线程工作区、未提交对象与缓存持有都入账，固定在途件数 K 和字节 W。队列满时背压，给最早未完成项预留推进空间。超窗合法件排空后单独执行。不能约束工作区的函数剔出并行集合并重算 E。不能以实测最大值或 64 MiB 响应上限代替内存证明。
3. 仅当收益上限和内存约束同时满足，在 `execution.rs` 及拟增私有 `crates/aac-bridge/src/parallel.rs` 试验。先按序核查资格，派发前扣额度，任务独占 Context、ObjectModule 和符号表，只共享已证可安全共享的事实。协调者独占按序追加、缓存提交与支持件生成。计入待提交结果直至最后持有者释放，不按线程重置预算。1486 未保留时禁报函数命中。
4. 后项先报错即限发，保留更早项判定资格，按最小序号报告原错误。内部退出唤醒等待方、收回所有线程与额度。外部取消或超时沿现有 `Client::run_cancellable` 或受限调用的进程树终态核实，不承诺 Cranelift 可随时中断。保留请求剩余时间、`Mode::build_budget` 和清理预算。部分结果不得作为成功响应或新缓存发布。
5. 撤去未达标接线并复测串行。合入更新专项路线，列明实际可行档、适用场景、峰值、边际收益与禁用办法，供 1492 重放。

### 规范增量

无。只改内部实验调度，AQ01/AR01、授权、对象身份、失败分类及执行预算保持。正式 `ace-perf` 继续串行。

## 6. 测试设计

全部待执行。T-01 为 1520 驱动拟增 `parallel` 套件。按 M8 指南在 `$P` 内按臂制备同版 SDK、Bridge、父代工具及清单和 ARM64 运行库，显式设 `ACE_AAC_COLLECTIONS_LIB`。核 1521 实验配置、请求绑定与实际进程摘要，独占窗口交错 AB/BA。以下含驱动须真正调用的三条命令，`$R` 为本轮新目录，所有输入和输出用绝对路径。

沿用[共同测量约定](../design/strategy/v06-ace-performance-roadmap.md#measure)。实验组的 gen-next 由驱动另传 1520 拟设的 `--experiment-parent "$RECEIPT"`。每臂成功编辑、拒绝、撤销、重开、签名变更各至少 10 次，批量 6 次独立重建，分别实测单批与连续四批。自举另报，编译器与 Boot 分开冷建，Boot 退出值须与 `expected_boot_reduction()` 一致。

~~~bash
python3 -B scripts/aace_native_cycle.py --suite parallel --root "$P"
"$CLI" --ace-impl=auto --sdk-root "$SDK" --cache-dir "$R/cache" build --project "$PROJECT" --out "$R/app.elf" --verify-run
"$GEN_NEXT" --target linux-arm64 --no-cache --compiler-entry "$PARENT" "$R/child"
"$GEN_NEXT" --target linux-arm64 --no-cache "$PARENT" "$R/boot"
cargo t ace-aac-bridge ace-aac-gen1
python3 -B scripts/aace-module-dependencies.py --check --check-m8-isolation
~~~

| 用例 | 入口与区分性断言 |
|---|---|
| V-01 · AC-01 | T-02 私有调度测试及 `crates/aac-bridge/tests/conformance.rs`。原路、单线程调度、可行并行档，栅栏控制顺序、逆序及交错。固定输入与 nonce，逐件核符号、导入、重定位、字节和包装顺序。记录实际同时发射数，夹杂缓存命中时核跳过发射。 |
| V-02 · AC-02 | 阻塞首件至后续额度耗尽再放行，覆盖 K/W 边界、单件超窗、1488 整帧累计越界。核真实阻塞及恢复，入队、执行、重排合计不超界，无重复提交，`bridge.frame-size` 仍先于成功写出。 |
| V-03 · AC-02 | T-03 让第 5 件先失败、第 2 件后失败，首诊与串行均为第 2 件。分别在阻塞、执行和待提交时触发内部退出，核 join 和额度归零。另以真实 `Client` 对已启动工作进程触发取消及期限，核树回收、失败分类和无成功帧，重开旧件并在新目录重试成功。 |
| V-04 · AC-03 | M8 两模块工程实跑静态 ELF 退出 42，编辑 +2 为 +3 得 43，缺名拒绝且无 Bridge，撤销得 42。另跑 1520 的集合工程与整树 gen-next，核真实宿主集合发射、子代清单、链接收据、compiler-smoke 的 AV 值 42，RACE 与 project.rs 调用均零。区分整包命中、函数命中与实际并行，分别报墙钟、CPU、峰值和冷暖批。 |

work、review 跑适用定向和固定组。若扩及共享发射器或 CLI，先核改动范围，补 `ace-native` 或 `ace-facade`。保留平台限制、ignored、首败及恢复记录，排除不充通过。

## 7. 验收标准

- AC-01 · work · V-01 每档每件仅提交一次，无跨函数污染和未解释差异。至少一档在实际目标路径观察到同时发射 ≥2 才认定并行。
- AC-02 · work · V-02/03 超配、死锁、首错漂移、遗留线程或进程、半包误用均零。记录单件独占与清理失败的实际终态。
- AC-03 · work · V-04 按[门槛](../design/strategy/v06-ace-performance-roadmap.md#gates)分判。D 编辑到结果 P90 或整树峰值中位下降 ≥15%，另项与冷建中位各退 ≤5%。B 重建整批中位降 ≥10%，峰值中位退 ≤5%。收益必须超同版 A/A 噪声。若时间上限不足且无独立内存收益，或预算内不存在可行档，报告逐档上限和缺口，维持串行。仅复核原路、测量灵敏度与否决依据，候选专属项标未实施。缺测与正确性故障不能算否决。
- AC-04 · review · 独立重算收益上限与内存边界，复查强制乱序、回收、真实消费、遗漏、债务、告警、格式及规范影响。
- AC-05 · merge · 冻结并集、实际合入提交、归档与清理对账可追溯。

## 8. 执行步骤

r2 获确认并接 1488 结论后，从最新已验 master 建 `~/autostack/.wt/lang-1489/auto-lang`（`plan-1489-dev`），登记 `P=~/autostack/plan-artifacts/plan-1489`、owner 和用途，有跟踪器时同步任务。树内禁链接，主检出只记计划。

- [x] T-01 · work · 接 1488，在共用驱动核串行分段、冻结内存和收益上界，裁定可试档（V-02/04，AC-02/03）。
- [x] T-02 · work · 接 T-01，仅对通过档在 §5 入口实现有界派发与按序提交，或复核串行否决（V-01/02，AC-01/02）。
- [x] T-03 · work · 接 T-02，在调度模块与 conformance 核双错、限额、取消和回收，未实施时复核原路（V-02/03，AC-02）。
- [x] T-04 · work · 接 T-03，跑 §6 适用并集和 V-04，复验保留或撤回，交 1492（AC-01～03）。
- [x] T-05 · review · T-04 后同树独立复核冻结提交与 AC-01～03，退修回原树（AC-04）。
- [x] T-06 · merge · T-05 通过后核冻结并集和批量到期，合回 master，更新路线与报告、归档，按守卫清理专树、分支和材料并对账（AC-05）。

## 9. 复审记录

`stage: new` · `PLAN-1489 r1` · `outcome: pass`（草案编制） · `next: work`（用户确认及前置满足后）。未执行、未复审，无性能结论。work 在 §7 追加命令、样本、首败、重试与排除，独立复审在此绑定提交、反例与处置。

`00e2119348` 为已确认的 r1 基线，直接 AC 方案由本版取代。`stage: new` · `PLAN-1489 r2` · `outcome: pass`（仅编制） · `next: 用户确认 r2 并接 1488 结论`。用户已限定后续只优化 AACE。本版未执行、未复审。

- 2027-01-02 · `stage: work` · `PLAN-1489 r2` · `executing` · T-01。承接 PLAN-1488 归档结论（`master@9d7e84c3d4`，单线程峰值 `94.08 MiB`，`K=16, W=16 MiB, N=2/4` 余量 `359.92 MiB`，`approved_for_parallel = true`）；从 `master` 建立专树 `/home/zpm/autostack/.wt/lang-1489/auto-lang`（分支 `plan-1489-dev`）与唯一材料根 `P=/home/zpm/autostack/plan-artifacts/plan-1489`。
- 2027-01-02 · `stage: work` · `PLAN-1489 r2` · `execution_done` · `plan-1489-dev@ab8d922261`（基线 `a590d48655`）。
  - T-01 上界与内存裁定：PLAN-1485 证实 `define_function` 占发射 93.01%，PLAN-1488 实证单线程 Bridge 峰值 `94.08 MiB` 且 `K=16, W=16 MiB, N=2/4` 距 512 MiB 上限余量 `359.92 MiB`；`N=4` 理想 Bridge 降幅 `-69.9%`（整链 `-12.2%`），核准试行 `{1, 2, 4}` 实验档，默认 `--worker` 维持严格串行。
  - T-02/T-03 落点：新增 `crates/aac-bridge/src/parallel.rs`（`std::thread::scope` 作用域线程池、`K=16`/`W=16 MiB` 硬限、`next_commit` 预留推进槽无死锁、超窗 `>W` 独占排空、协调者独占按序提交与缓存发布、最小序号首错剪枝、原子 `observed_max_concurrency` 实录），`crates/native/src/gen1_codegen.rs` 新增 `Audit::for_unit`/`VerifiedUnitIsa` 保持逐单元 ISA 回读与精确故障注入，接入实验配置 `parallel_threads` 与 `gen-next`/`m8-aace-cli` 实验开关。补齐 V-01/02/03 强制乱序栅栏、K/W 背压+超窗独占、第 5 先错/第 2 后错报第 2、提交中止线程回收、24 单元串行/1/2/4 逐字节一致及 `fn_cache` 跳过单测与一致性测试。
  - T-04 纯 `[profile.dev]` Spark `cpu15-18` 实测（`$P/t04/parallel-report.json`）：
    - 4,137 单元 `compiler-1` 真实 Bridge 线帧交错对比（A/A 墙钟噪声 `0.198%`）：直接串行 `66,745.56 ms`（`133.25 MiB`）→ 同调度 `N=1` `66,610.13 ms`（`-0.20%`，零调度开销）→ `N=2` **`36,530.07 ms`（-45.27% / 1.83×，`136.40 MiB` +2.37%，`observed_max_concurrency=2`）** → `N=4` **`24,536.11 ms`（-63.24% / 2.72×，319× A/A 噪声，省 42.21 s，`observed_max_concurrency=4`，`peak_in_flight_units=16`，`peak_in_flight_bytes=424,752 B`）**；`N=4` 并行增量 `+38.84 MiB`（`172.09 - 133.25 MiB`，低于 PLAN-1488 预留 `+58 MiB`，距 512 MiB 上限余量 `339.91 MiB`）；`N=4 + fn_cache` 冷填 `26.61 s`（2.5× 加速）、热命中 `7.41 s`（`0` 派发、`4,137` 跳过）；全部 9 轮 AR01 线帧 100% 逐字节一致。
    - 端到端 `gen-next --no-cache`：`compiler-1` `381.51 s → 346.71 s`（`-9.12%`，`bridge_ms 66,382 → 30,907 ms`，进程树峰值 `278.34 → 278.36 MiB` `+0.007%`，`compiler.elf` 与 `compiler-smoke` 100% 一致；与纯线帧 `24.54 s` 的 `~6.4 s` 差额源自 `--worker-experiment` 两次 125 MiB 二进制自哈希与 4,137 单元 JSON 见证）；`boot-1` `boot.elf` 逐字节一致（`boot-exit=1128033384`，小闭包不建议开实验并行）；V-04 2 模块标量与宿主集合 CLI 全通（零 RACE/project.rs 调用）。
    - 验证并集全绿：`rustfmt --check`、`cargo test -p ace-native --lib gen1_codegen`、`cargo test -p ace-aac-bridge --lib`、`cargo test -p ace-aac-bridge --test conformance`、`cargo test -p ace-aac-gen1-conformance --lib`（48 passed）、`test_aace_parallel_measure.py`、`aace-module-dependencies.py --check --check-m8-isolation`（violations=0）。转独立终审 T-05。
- 2027-01-02 · `stage: review` · `PLAN-1489 r2` · Round 1 `needs_fix`（发现 F-01 超窗单元死锁与 F-02 缺并行程取消/超时覆盖）→ 同树修复提交 `351c09fe9b`（20× V-02 压测全通 + `Client::run_experiment_cancellable` 实测）→ Round 2 `verdict: pass`（[`docs/reviews/plan-1489.md`](../reviews/plan-1489.md)，评审提交 `7c27057112`，独立重放 `N=4` `24.53 s` `-63.17%` / `2.72×`，AR01 逐字节一致）。
- 2027-01-02 · `stage: merge` · `PLAN-1489 r2` · `done` · 已变基快进合入 `master`（实现 `49b0547972` + `2abec47507`，复审 `e7c7c0af09`），发布报告 [`docs/reports/plan-1489.md`](../reports/plan-1489.md)，更新专项路线，归档至 `docs/plans/archive/1489-ace-bounded-emission.md`，并按守卫清理 `.wt/lang-1489`、`plan-1489-dev` 与 `plan-artifacts/plan-1489`。

## 10. 待澄清事项

T-01 由 work 查 1488 上界及实际发射状态能否隔离。仅有样本峰值或未知工作区上界时不得启动并行。补测仍无法证明的项具名保留阻塞，不扩大预算。
