# ACE 普通测试逐模块预算（一至两分钟）

> PLAN-1060 SD-01：ACE 普通（非正式性能）测试的逐模块预算合同。本文钉住判据与边界；
> 判定工具是 [scripts/test-governance/ace_cost_report.py](../../../scripts/test-governance/ace_cost_report.py)
> 的 `--mode regular`，守恒判定是本计划 §6.2 的具名负控（固定组 `infra-ace-cost-report`）。

## 预算判据

- **适用范围**：`scripts/test-groups.toml` 中 21 个 ACE 职责组（`ace-syntax`、`ace-source`、
  `ace-host`、`ace-a2x` … `ace-stdlib`）各自的**完整单组调用**，以及 71 个 `domain=ace` 的
  TestCase 入口组。
- **T_warm 定义**：一次完整组调用的 `results.json.wall_seconds`——包含准备、发现/准入、运行、
  父判定与复制/清理；**冷构建/工具构建单列为 T_cold**（`--cold-run`），不混入日常判据。
- **门限**：**≤120 秒是验收上限，≤60 秒是目标**。60 不是强杀门：达到 60 需要削减真实覆盖时，
  保留覆盖并在台账记录目标差额，不得以删测试/`#[ignore]`/拆固定组冒充。
- **判定档**：`GREEN`（≤60）、`WITHIN_BUDGET`（60–120）、`OVER_BUDGET`（>120，退出码 1）、
  功能失败（完整选择但 TERMINAL 非 PASS）——三档互不覆盖，边界不取整（120.001 仍越界）。

## 执行入口与排除

- 常规正确性集合统一排除 `::performance::`（PLAN-1016）；正式性能/规模/持续压力只用
  `cargo t ace-perf`，其 `[profile.ace-perf] test-threads = 1` 与父截止不变。
- Linux/WSL 腿按 2026-11-14 裁定不在 Windows 执行（PLAN-1061 承接）：既不判红也不充 PASS，
  台账记"裁定排除"。
- 既存功能红保留 FAIL 并具名登记（`docs/plans/KNOWN-DEBT-AND-RISKS.md`），耗时达标不覆盖它。

## 证据与复用

- 单次运行复核优先；证据失效条件是源码/工具/输入/配置漂移（driver 的 `source_state` 校验）。
  纯文档/注释改动不使既有测量失效；机器负载造成的临界波动按"环境冲突"记录并择机复测。
- 计时口径不含他计划并发负载的修正系数——负载必须与数字一并记录，同代码不同窗口的差值保留。

## 当前基线（PLAN-1060 冻结提交）

21 组全部 ≤120s：17 组 ≤60s，`ace-a2x` 75.8s 为唯一 60–120s 组；3 组因既有功能红为 FAIL
（`ace-host` 101.6s、`ace-runtime` 13.4s、`ace-rust-lowering` 5.8s）。71 个 case 入口组全部 ≤60s。
聚合 `cargo t ace` 的 `ace-workspace` 单趟 320.7s（起点 879.0s）。

## 重冻：24 组与"新增 item ≤10 秒"（PLAN-1098 SD-02，2026-11-19）

- **冻结集合**：24 个日常常规组（22 个模块组 + `ace-toolchain` + `ase-m0`）。`ace-host` 拆出
  显式 `ace-host-suites`（原始套件重放）后不再是日常组的一部分；`ace-perf` 仍为显式专项。
- **预算口径**：组 `T_warm` ≤120s 为验收上限、≤60s 为目标；**≤10 秒只约束新增 item**
  （新出现身份必须 ≤10s），留日常的既有 item 不要求 ≤10s，但其逐行时间必须留档并接受组预算约束
  （2026-11-19 用户裁决）。原判据"逐 item ≤10 秒"不再适用。
- **判定补充**：新增 item 由 `ace_cost_report.py --mode session` 的 `--new-item-cap-seconds`
  对 `added` 身份执行；旧身份继续走组预算。缺失观测（无 exec_time）同样计违规。
- **冻结基线**（提交 `5f04e1d50`，`source_state 51eac69a…`）：24 组全部 ≤120s，其中 21 组 ≤60s，
  最大 `ace-toolchain` 64.2s；显式组 `ace-host-suites` 43.2s、`ace-perf` 677.0s（<3600s 合同）；
  聚合 `ace-workspace` 255.8s。真实编译组（`ace-native`/`ace-a2x`）在连续批次下受 CPU 争用污染时，
  采用**单组空闲复跑**并同时记录两个数字。

## 分母对齐（PLAN-1108 SD-02，2026-12-01）

- **日常分母按固定选择推导，不按某一次测量表**：`domain = ace`、`runner = nextest`、不属于聚合集合
  （`ace-workspace`、`ace-facade`、`ace-adapters`、`ace-batch`）且不是显式组的固定组。当前为 **28 组**，
  即 `experimental/ace` 的 27 个模块组加 `ase-m0`（独立 workspace，经自身入口归属，单列）。
- **显式组不计入日常分母**：`ace-toolchain`（真实工具链认证）、`ace-host-suites`（宿主原始套件重放）、
  `ace-perf`（正式性能），三者的墙钟另报。上一节"24 组 = 22 个模块组 + `ace-toolchain` + `ase-m0`"
  把显式认证组混进了日常集合，自本节起以 28 为准。该节的冻结基线（提交 `5f04e1d50`）作为历史记录
  保留，其中 `ace-toolchain` 64.2s 应读作显式组数值。
- **聚合组另报**：`ace-workspace`、`ace-facade`、`ace-adapters` 的墙钟不摊入任何单组预算。
- 60/120 秒规则与"新增 item ≤10 秒"照 2026-11-19 裁定不变。既有的超时 item（如本次观测到的
  `ace-aac-host` `v05_host_diag_scenario` 16.68s）按既有身份受组预算约束并留档，不判为新 item 违规。
- **有效配置是计时的前提**：限额未生效时测得的模块墙钟与逐例时间不作为该组的预算证据，并发 20 下的
  逐例膨胀是资源争用，不是用例成本。配置作用域与 prepared 等价见
  [module-selection.md](module-selection.md)的"组专属资源配置的作用域与 prepared 等价"一节。


## Q1 普通 ACE 聚合计时

`python scripts/test-budget.py ace --state warm --out <新目录>` 对未过滤的 `cargo t ace` 计时。先在同一检出用 `cargo t ace --prepare-only` 完成准备，冷编译与准备耗时单列。整命令计时从启动 Cargo 到返回，含发现、执行与清理。依次核验 workspace、adapters、batch、facade 四组的有效准备、普通工具、非空执行与全部通过。功能失败保留原退出码，覆盖不全或调试准备不能作为预算成绩。

热测达到 240 秒提醒，超过 300 秒记 `OVER`、写出 `over_seconds` 并返回 1。普通固定组仍按功能判定退出。聚合差额不调整日常、单组、压力或单项预算。详见[成本指南](../../guides/q0-test-cost.md)与[复核条件](../../design/strategy/q0-test-optimization-roadmap.md#q1-closeout)。

## Q0 快速入口

smoke、daily-core 都是既有完整职责组的具名子集，按日常代表集的[外部命令预算](../../guides/q0-test-cost.md)验收，不加入完整 ACE 单组数量。原始用例在其完整组保留原身份、判据和资源约束。

## Spark ARM64 原生基线口径与适用范围（PLAN-1380 SD-01，2026-12-18）

- **分机器独立建账（禁止混算）**：DGX Spark（`Linux 6.11.0-1014-nvidia aarch64`、`rustc 1.100.1`、`aarch64-unknown-linux-gnu`、`RUSTC_WRAPPER=unset`、默认 `[build] jobs = 12`）的构建与热测成本按本机基线单独建账，不与 Q1 Windows 样本（`756.815s`）或 Windows 28 日常模块组混算，也不得把首批 Spark 小组当成完整 ACE 全集。
- **计量口径分离**：`cold`（隔离 `CARGO_TARGET_DIR`）、`same`（无改动复建，`fresh` 计数）、`inc`（`syntax-runtime/src/lib.rs` 单点注释前后 SHA-256 与重编集及字节复原）、`--prepare-only` 与 `--run-prepared` 须分开记录；不得把已编译工作树或含下载时间的样本冒作热测或冷构建基准。
- **实测基准（见 [plan-1380](../../reports/plan-1380.md)）**：`ace-syntax`（175 tests）`prepare=30.164s`（`/usr/bin/time` 墙钟 `0:30.50`、单进程峰值 RSS `2,707,604 KB`），两次同版 `--run-prepared` 热测 `2.207s` / `2.202s`（墙钟 `0:02.40` / `0:02.43`、RSS ~`291.9 MB`），满足 ≤60s 目标；Spark 四组并集（`ace-spark-platform-io` 12 + `ace-spark-av` 4 + `ace-spark-a2r` 19 + `ace-spark-stdlib` 13 = 48 tests）`prepare=178.124s`、热测 `91.865s`（在 ≤120s 验收上限内；若逐组分摊另报，不与 `ace-syntax` 混列）。
- **并发与窗口约束**：`ace-syntax-runtime --lib`（9 crate 图）在 `-j 4/8/12/20` 下饱和于 ~`1.72–1.86s`（最高 `-j 12` 为 `1.72s`）；含全套 `prepare` 的重编译阶段单进程峰值已达 ~`2.6 GiB`、`661%` CPU，建议 Spark 默认维持仓库 `build.jobs = 12` 单重编译窗口，独占计量、图形窗口实测与跨机传输错峰进行；`/usr/bin/time -v` 单进程峰值 RSS 不代表多进程总并发内存上限。
