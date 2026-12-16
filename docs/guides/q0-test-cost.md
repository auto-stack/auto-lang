# Q0 · 日常回归与时间预算

本指南面向 AutoLang 开发者。原固定组、压力测试和逐组选择见[模块选测规范](../specs/auto-test-case/module-selection.md)。本次日常扩展的验证平台是 Windows x64。

## 选入口

| 想确认的事 | 命令 |
|---|---|
| 基本程序能否执行、移动后非法读取能否拒绝 | `cargo t smoke` |
| 今天的改动有没有破坏常用路径 | `cargo t` 或 `cargo t daily` |
| 哪个模块、原生用例最耗时 | `cargo t daily --timings`，或为对应固定组加 `--timings` |
| 改动涉及的完整职责 | 按 [test-groups.toml](../../scripts/test-groups.toml) 选择完整模块和必要下游。普通 ACE 组沿用已验证的准备清单 |
| Windows 语言仓批量和 ACE 常规集合 | `cargo t all` 与 `cargo t ace` 分别执行，遵守原单实例、准备与平台规则 |

Windows 下 daily 保留 auto-lang 库测试及其默认过滤，再选 daily-core。后者包含 smoke 的原生 ID，另验跨模块数组、只读切片零拷贝与越界、错误诊断、递归、Unicode、泛型取消、外来视图释放，以及同一个 JSON 程序经 AV、原生 AC 产物和 rustc 编译的 A2R 产物得到 42。只在选到需要的日常组时准备文本运行库。独立的 smoke、daily-core 无需手动准备全套 ACE。

测试名和目标写在固定组表的 `[quick]` 和对应组中。缺项或忽略必跑用例会使完整日常入口失败。用 `--test-name` 导航的定向结果不能充当 daily 验收。日常检查也不能代替修改涉及的完整组。其他平台的默认范围维持原状，Linux 使用专用环境。

## 量一次完整命令

在自己的 worktree 中，用本任务已登记的专属材料目录作为 `$P`。每次选未占用的输出目录。第一轮构建标作 cold，改动源码后的第一轮标作 incremental，同树同配置且已准备好产物时才标作 warm。状态由操作者据实声明，程序不删除缓存、不自动预热、不重试。

```powershell
python scripts/test-budget.py daily --state cold --out "$P/first"
python scripts/test-budget.py smoke --state warm --out "$P/smoke"
python scripts/test-budget.py daily --state warm --out "$P/day1"
python scripts/test-budget.py default --state warm --baseline "$P/day1/budget.json" --out "$P/day2"
```

计时从启动 Cargo 到进程返回，包含命令内实际发生的构建、发现、执行和清理。default 调用无组名入口。功能失败保留原退出码。普通入口的驱动计时达到预算 80% 时也会提醒，这个计时不含 Cargo 启动。外部计时的热启动达到预算 80% 提醒，超过 10 秒（smoke）或 60 秒（daily/default）时完整跑完并返回非零。冷启动、增量只记时。比较报告有升幅提示时先检查机器负载和重建原因，即使绝对值仍达标也要解释。

## ACE 聚合预算与慢例归因（Q1）

使用同一专树、冻结提交和独占窗口。`cargo t ace --prepare-only` 默认把普通工具清单和归档放在该树的 `target/test-groups/prepared`，由普通入口自动查找并核验。准备时间另报，不计入热执行。`$P` 是已登记的材料目录，`ace-warm` 必须是新目录。

```powershell
cargo t ace --prepare-only --timings
python -B scripts/test-budget.py ace --state warm --out "$P/ace-warm"
```

只有 workspace、adapters、batch、facade 四组完整执行、各有实际通过项且未使用调试工具时，才对普通 `cargo t ace` 整命令签发预算记录。240 秒提醒，300 秒整仍达标；超出时写 `budget.json` 的 `over_seconds` 并返回 1，不中断测试。功能失败保留原退出码，不产生达标记录。可用 `--baseline` 比较同环境的完整热测；功能门和性能目标分别判读，不按累计用例时间估计墙钟收益。

定向分析 1256 和 1286 可在独占窗口临时设置 `$env:ACE_CASE_TIMINGS='1'`，用下列命令观察 `ACE_STAGE`（用例、阶段、微秒）；分析后恢复原环境。不要用定向结果充当全套收据。

```powershell
cargo nextest run --locked -p ace-av --test conformance --features ace-av/test-case-batch --config-file .config/nextest-full.toml --ignore-default-filter -E 'test(/stdlib_1256_batch2|universal_corpus_shard_0/)' --no-capture --no-fail-fast
```

`front.*` 含模块装配和检查；`emit.*` 含后端生成、存储及其后到达标记前的文件操作；`cl` 包含工具链探测、环境准备、编译和链接；`rustc` 含编译、链接及受控进程开销。1286 的后端名表示本轮余下操作（如执行、断言、清理），`ac` 包括构建。优先核对各阶段和并发负载，再决定优化对象。

## 定位增量

1. 看 `results.json` 的实际选组、首败、缺终态和资源上限。检查准备日志的 profile、工具重建、提供方预热与归档成本。准备失败时没有有效执行成绩。
2. `--timings` 给出各组墙钟、可观测的发现和运行阶段，以及耗时前 20 的模块和单项。工具行区分本次构建、复用与单独准备，单独准备的历史耗时不能再次计入执行。组内累计时间可重叠，不能直接相加充当整条命令的时间。Rust 用 nextest 终态，Python 用 unittest 用例时间，TestCase 用已执行检查的 duration_ms。缺少观测的字段明示未观察到。
3. 比较同配置的两个有效结果。以下命令只读运行目录，写入新的报告路径，旧基线不自动替换。

```powershell
python scripts/test-governance/ace_cost_report.py --mode timings --run "$P/day1" --out "$P/day1.md" --baseline-out "$P/timing-base.json"
python scripts/test-governance/ace_cost_report.py --mode timings --run "$P/day2" --out "$P/day2.md" --baseline "$P/timing-base.json"
```

`timings` 比较的是驱动记录与用例时间。完整 Cargo 墙钟比较用上一节的 budget.json。它们不改变 regular/session 对 ACE 新项 10 秒与模块 60/120 秒的约束。配置、选组、并发或工具链不可比时先重新建立基线。新增、移除与同项时间变化分列。新项超过 5 秒、同项增长超过 20% 且增加超过 3 秒时查明原因。历史故障的复验仍保留原始输入和预期。

## 长期维护

定向复验用 `cargo t ace-artifacts --run-prepared <prepared.json> --test-name <名称片段> --out <新目录>`。名称与清单已有筛选取交集，不替换平台和压力排除；名称片段可能匹配多项，核对实际执行数，不作为整组预算证据。

Q1 定向对照：`ACE_CASE_TIMINGS=1`，`ace-av` conformance（`ace-av/test-case-batch`），nextest `--no-capture -E 'test(/stdlib_1256_batch2|universal_corpus_shard_0/)'`，仅变更 `ace-a2x-core` 测试档优化级别。原档、O2、O2、原档顺序，四次各通过 2 项，nextest 运行分别 44.376 / 40.686 / 41.028 / 43.267s，累计 emit 分别 24.073 / 22.184 / 22.197 / 23.562s。外部 cl 同时波动，不将整段差值归因于 O2，也不外推到整组。

2026-12-15 Q1 `c208e8296d`：Windows，6 线程，`python scripts/test-budget.py ace --state warm` 四组共 6682 项通过、32 项排除，整命令 1660.822s（超 1360.822s），另计准备 1950.374s。`ace-workspace` 占 1519.445s，其中发现 76.571s、运行 1442.732s。期间观察到另一工作树启动归档，不能据此推断独占机器上的改善幅度。优先复核 AV 1286、conformance、ABI source_foreign 和 A2X a2c_coll，累计时间不可当作墙钟相加。

### Q1 第二轮复测（2026-12-15）

冻结代码 `f259927c9a`，Windows x64，`NEXTEST_TEST_THREADS=6`，OMP/MKL/OpenBLAS 各 1 线程。用上节四组普通入口，起跑前两次检查本机 Cargo、编译器和各 worktree 的执行租约，运行中抽查未发现其他批量窗口。此前准备阶段 rustc 编译 release 版 ace-av 时异常退出（0xc0000374），仅准备阶段以 `CARGO_BUILD_JOBS=1` 重试成功，准备 899.474s 另计，不把它算进热测。

| 组 | 执行 / 原条件排除 | 组墙钟 | 构建与发现 | 运行 |
|---|---:|---:|---:|---:|
| ace-workspace | 6295 / 21 | 1086.540s | 49.317s | 1035.412s |
| ace-adapters | 129 / 6 | 20.123s | 1.128s | 18.982s |
| ace-batch | 12 / 0 | 22.514s | 1.121s | 21.383s |
| ace-facade | 248 / 5 | 94.102s | 29.698s | 64.383s |

四组均 PASS，子项校验有效，未执行 0，进程树无残留。对照旧清单删除 0、新增 2（MSVC 路径绑定、并发首次打开）。驱动 1223.665s，`cargo t ace` 退出 0；整命令 **1225.349s，超出 925.349s**，预算脚本按约定退出 1。比上轮观测短 435.473s，旧窗口存在并发，不能将差值全归因于代码。Linux/WSL、正式压力与原 ignore 条件没有改动。

- 多后端与存储：包级冷构建只装配一次，仍从存储回读并校验，再提交驻留状态。批量发布复用键哈希与 SQLite 语句。复验时比对冷构建、命中与恢复的完整文件和清单，保留配额、冲突回滚及并发打开检查。
- MSVC：普通准备归档的 workspace、a2x、av 多项运行可共用本轮 vcvars 路径。只传 INCLUDE、LIB、LIBPATH 和 PATH 增量，保留子进程自己的 PATH；脚本或摘要不符、显式覆盖、初始化不可用时走原路径。不缓存编译结果。四个 a2c_coll 真实编译用例的 nextest 运行对照为 5.002 / 1.893 / 5.761s（原、共享、原），共享初始化另计；最终整命令内定位与初始化共 1.590s。
- 首败：`07cf8eec0f` 的 workspace 和 facade 用例通过但 vctip 残留；`9bd367714a` 的 facade 恢复，workspace 仍有库内编译残留及 `ac_native_run_exit_oracle_and_red_sibling` 打开共享库报锁冲突。这两轮均无有效预算。新增测试调用真实编译器时复用 `ace_core::link::run_contained_output` 或既有带截止的进程树封装，不把准备阶段辅助进程豁免推广到运行阶段。
- 后续优先级：若其余阶段不变，workspace 运行只剩 110.063s 预算。该组 23888 个 Job 进程，累计用例 4710.468s，最慢 20 项仅占 17.5%。先按 AV、ABI 和 conformance 统计每项的编译器启动、重复不变输入与持久化成本，再评估跨用例复用；冷构建和进程隔离本就是断言的用例保持独立。同步量化归档发现与 facade 成本。最终只用同配置四组完整墙钟验收。

### Q1 P0：Windows 进程画像（2026-12-15）

只在诊断时开启，使用已登记的 `$P`、同一专树和空闲批量窗口。先按原规则准备；若已存在同配置且验证通过的清单，可跳过准备。以下环境设置只在本次专用 PowerShell 会话中使用。

```powershell
$env:NEXTEST_TEST_THREADS = '6'
$env:OMP_NUM_THREADS = $env:MKL_NUM_THREADS = $env:OPENBLAS_NUM_THREADS = '1'
cargo t ace-workspace --prepare-only
if ($LASTEXITCODE) { throw 'prepare failed' }
$env:AUTO_TEST_PROCESS_PROFILE = '1'
try { cargo t ace-workspace --out "$P/p0-workspace" }
finally { Remove-Item Env:AUTO_TEST_PROCESS_PROFILE }
if ($LASTEXITCODE) { throw 'workspace failed' }
python -B scripts/test-governance/process_report.py "$P/p0-workspace/0" --out "$P/p0-report.json"
```

只计 `run` 的 Job 树；准备、外层发现和 MSVC 初始化分别计量。可选采集器在分配根进程前关联完成端口，按通知打开本 Job 进程，用退出时的进程时间计 CPU。只持久化映像文件名、PID/父 PID、时间和 libtest 选择器，不保存完整命令行或环境。仅 nextest 直接子进程的用例选择器算顶层用例，嵌套重放归父用例；按创建和退出时间匹配父 PID，无法唯一定位不猜测。用 `discovery.stdout` 还原同名测试目标，按 `result.json` 的清单对账。

报告含分类、映像、父子映像计数、测试二进制与逐例明细。各进程 CPU 不含子进程；二进制和用例行聚合整棵子树。累计存活包含等待，`covered_s` 为同类存活区间并集，跨类别仍可重叠。两者都不是启动成本或可直接节省的墙钟。通知可能丢失，Job 总账始终权威；缺进程、缺时间、选择器不符或测试失败时只作诊断，不据此认定完整。进程条目上限 100000，超额显式记录。画像不替代普通预算验收。

采集提交 `e17872a826`，与上一轮 141 个二进制的发现清单、6295 个选中 ID 完全相同。等其他批量测试退出后启动，抽查仅本树持有执行租约，另有独立单线程普通构建。准备 130.784s，发现 56.324s（另 286 个进程），MSVC 初始化和定位 1.789s，运行 967.392s，组墙钟 1025.828s，驱动 1025.936s。6295 PASS、原条件排除 21、未执行 0、子项有效，nextest 自身另报 135 skipped，不累加。仅测 workspace，未重测四组预算。

旧轮 23888 无逐进程记录。本轮 **23099**（少 789，不能据此宣称优化），全部有时间且身份唯一。6295 个顶层用例中，4837 个无子进程，1458 个派生 **16518** 个进程；另外 286 个不归用例（282 次运行内枚举、3 个驱动、1 个控制台）。Job CPU 3877.563s，逐进程合计 3850.766s，未分摊差额 26.797s（0.69%）；计量器另耗 CPU 14.906s。

| 运行阶段分类 | 进程数 | CPU 秒 | 累计存活秒 | 同类覆盖秒 |
|---|---:|---:|---:|---:|
| 顶层用例自身 | 6295 | 2063.23 | 4309.49 | 937.91 |
| cl.exe | 1395 | 651.05 | 386.81 | 206.92 |
| Worker 与 auto-case | 1212 | 444.53 | 1022.72 | 230.00 |
| rustc.exe | 5513 | 323.41 | 898.57 | 328.51 |
| rust-lld / link | 2954 | 151.34 | 220.76 | 151.67 |
| Cargo / nextest | 21 | 78.45 | 2947.68 | 967.38 |
| Python | 652 | 59.84 | 152.58 | 58.95 |
| 其余映像（含生成程序） | 2721 | 34.77 | 374.56 | 233.72 |
| reg / vswhere | 1824 | 14.58 | 106.04 | 80.40 |
| 控制台 | 20 | 9.67 | 970.91 | 967.34 |
| Node | 103 | 6.89 | 6.39 | 5.51 |
| 嵌套测试助手 | 14 | 6.09 | 10.10 | 6.91 |
| Shell | 93 | 5.88 | 28.00 | 21.68 |
| 运行内枚举 | 282 | 1.03 | 22.35 | 14.94 |

**按实测排优先级**（下列数字含后代，不能与上表相加）：

1. `ace-av::conformance` 共 1619.95 CPU 秒。先看 `stdlib_autodown_runner_1286`、`wave9c_protocols_1279`、`stdlib_a2c_a2ts_1256`：24 项共 700.34 CPU 秒、累计用例进程存活 490.59s；仅 43 个 cl 就用了 401.81 CPU 秒（全组 cl 的 61.7%）。三处都调用 `compile_c_fileset`。先对照生成文件大小、重复输入和编译时间，再定是否可复用；保留冷构建断言。
2. `ace-conformance::conformance` 共 666.92 CPU 秒，其中 973 个 Worker / auto-case 消耗 372.31 CPU 秒。先量协议初始化和实际执行，保留进程退出、故障注入、清理的独立验证。
3. ABI、A2X Worker、Native 的 conformance 分别为 479.47、329.98、262.98 CPU 秒。Rust 进程中 2716 个的直接父进程也是 rustc；不能把 5513 当作独立编译次数。例如 `scalar_semantics::full_corpus_true_chain` 的 277 个进程含用例自身、138 个 rustc、69 个链接器和 69 个其他映像。不要根据进程数直接取消隔离或批量关闭慢测。

### Q1 P1–P5：定向优化与验收（2026-12-15）

同一专树、同一主机。以下定向样本用于选择实现，不把样本差值外推为整组收益。

- P1（`6164af82b1`）：只在三个 AV 标准库模块的 ACE nextest 运行中尝试复用 ≥256 KiB 的 generated.c 对象。每次仍做原冷装配，用真实 cl 预处理并校验源文件、预处理结果、冻结选项、cl 路径及内容、c1/c2、vcvars 和对象摘要。首版因 12 条临时目录 #line 未命中，改用 -P -EP 仅在指纹预处理去掉行标记。命中也用原选项编译 main.c、重新链接、执行和比对 AV；未命中按原双源编译。每个标签仅保留一个对象，随专树 target 回收。设置 `ACE_TEST_FORCE_C_REBUILD=1` 走原路径；显式 CL/_CL_ 同样不复用。batch4 冷/热 C 阶段 10.498/2.047s，整例 26.66/17.34s；同名测试程序仍被旧探针占用时一次链接失败，探针退出后重建通过。本轮归档三个模块另测 24/24，127.295s，19 次新写、1 命中，剩余不适用。20 个缓存文件合计 20801037 字节。
- P2（`af48e7e3a0`）：Windows 锁文件先按原选项打开，仅父路径缺失才建目录重试，仍用原跨进程锁。多后端测试先释放存储再清理目录，避免持有 journal 句柄。存储 45 项通过；batch4 回放 17.14s，与 17.34s 差距小，不宣称稳定提速。实测给五个查询/存储依赖加 O2 后 18.71s，已撤掉该配置。
- P3（`c2400dbec7`）：固定准备的 av/ac/mn/mn-collections 使用 Cargo test 档构建，仍是独立进程；显式 debug-tools 保持 dev。工具指纹每次读实际字节，用已有 sha2 实现，边界输入对照协议摘要一致。固定父测试的 `ac_native_suite_full_run_and_ledger_reconcile` 原/新均 186 个 Job 进程、均通过，15.254/6.034s，CPU 54.688/14.328s。AV Worker 首次重建 464.7s，不能视作免费。
- P4（`29d35212c4`）：Windows 已准备的 workspace/a2x/av 多项普通运行仅当 rustc 为 rustup 同一文件、无显式编译器和链接器覆盖且工具完整时共享一次 sysroot 定位。SDK 和注册表探针保留。第一轮被计量器本已禁用的 RUSTC_WRAPPER 误挡，未作为有效对照；修正后 `scalar_semantics::full_corpus_true_chain` 直接/原路径均通过，209/278 个进程，21.769/22.576s。进程差不等同于编译次数差。
- P5（`fd063d7d6e`）：Windows、已准备 ACE 归档，`cargo t ace-workspace --test-name av_owned_semantics:: --pure-batch`（或 `av_closures_semantics::`）。仅用于上述两个纯模块的定向重放，分别 25/33 项单进程串行，保留逐项终态，不伪造逐项耗时。输入文件摘要、数量、二进制及过滤条件不符时拒绝。两个模块实跑 58 项通过；正式入口 owned 发现 21.888s，执行 0.153s。新模块需复核共享状态、异常后续运行、超时、资源限制及失败传播，未将此试点推广至默认回归。完整 `cargo t ace` 仍逐例 nextest 隔离。

冻结 `fd063d7d6e`，6 槽，OMP/MKL/OpenBLAS 各 1 线程，不开进程画像或纯模块批处理。单任务准备 `cargo t ace --prepare-only` 2086.685s（含 ABI 479.9s、A2X 500.8s），随后做上述定向验收与对象预热。使用 `python -B scripts/test-budget.py ace --state warm --out <独立新目录>`；与旧四组清单对照，原项不删除，新增一个 P1 对象损坏负控。

- 首轮 1133.005s，退出 1，非预算成绩。起跑前三次检查空闲，运行中抽查到其他树启动 Forge 测试。workspace 6295 通过、1 失败，19566 个进程、3223.594 CPU 秒；`stdlib_sys_973::sys973_v03_process_spawn_capture_timeout_exit` 在 5.063s 报 ExecutionWall。其他三组通过。原归档同限额单项重放 3.152s 通过，不据此断定根因或覆盖首败。
- 第二轮 1126.684s，退出 1，非预算成绩。起跑前连续六次空闲，期间有 Forge 测试。workspace 6294 通过，前述 AV 用例与 `abi_cache_legacy_v3_envelope_never_served` 失败。后者预期调用真实编译器一次，实际为零；`run-97140/legacyv3-store` 在 20:31 建立、22:19 再次使用，旧 PID 目录未隔离。修复提交 `a19bc874a1` 为进程原子分配未使用的目录，并让 AV 进程墙钟用例独占当前 nextest 调度池；原 1500ms 等待超时、平台执行限额和断言均未修改。两项加新增 PID 冲突负控定向 3/3 通过。驱动单测 127 项、计量和准备 14 项、摘要等价单测 1 项通过。

**最终验收**：`a19bc874a1` 同配置增量准备另计 94.965s。起跑前连续六次核查批量窗口，22:41 启动；22:46 抽查发现另一工作树启动 Forge 测试，非独占。所有原始测试 ID 保留，另加对象校验和 PID 隔离两项；6686 通过、32 原条件排除、未运行 0，子项对账通过，无残留。Linux/WSL 和正式性能组仍按原条件排除。

| 组 | 通过 / 排除 | 组墙钟 | 发现 | 运行 | 运行进程 |
|---|---:|---:|---:|---:|---:|
| ace-workspace | 6297 / 21 | 1021.58s | 21.15s | 997.47s | 19510 |
| ace-adapters | 129 / 6 | 12.88s | 0.40s | 12.47s | 281 |
| ace-batch | 12 / 0 | 16.36s | 0.75s | 15.60s | 106 |
| ace-facade | 248 / 5 | 63.88s | 11.37s | 52.48s | 438 |

驱动 1115.108s，**整命令 1117.217s，cargo 退出 0，预算 OVER 817.217s，预算脚本退出 1**。对比第二轮 Q1 普通四组 1225.349s，观测缩短 108.132s（8.8%）。workspace 运行进程 23888 → 19510（−18.3%），Job CPU 3956.563 → 3138.297s（−20.7%）。相对 P0 画像 23099 个进程、3877.563 CPU 秒分别少 15.5%、19.1%。负载、准备成本和画像开关不同，不能把墙钟差额全部归因于优化。

仍需解决的是实际并行时间与等待，而非只减少进程。对照 P0，workspace 累计用例时间 4632.20 → 4637.93s；AV 三个热点模块累计 492.0 → 522.8s，并未随定向命中明显下降。下一轮先拆分 AV/ABI 的锁等待、文件 I/O 和调度空槽，记录跨仓批量占用；不以多次重跑择优达标。

### Q1 等待与 I/O（2026-12-16）

先用原 P0 逐进程收据重建执行区间，再在 Q1 同一专树采集存储和子进程指标。计量提交 `ba7be90769`。从第一个顶层测试进程创建至最后一个退出，共 944.383s；按在场测试数 0/1/2/3/4/5/6 分别为 6.47/182.30/30.40/38.03/37.25/96.28/553.65s。只计顶层测试，不把辅助进程当并发槽位，不把单例区间都当作可回收的等待。

- 默认 Windows Job 收据增加 `job_io`；按 P0 用法开进程画像后，`process_report.py` 增加 `active_test_seconds` 和各层 `io`、`io_observed`。I/O 是操作系统对整个进程树的操作计数与字节量，包含管道等，并非物理盘吞吐；未观测的旧数据不填零。
- `ACE_STORE_TIMINGS=1` 供定向调试，配合 `ACE_CASE_TIMINGS=1` 与 nextest `--no-capture`。正常结束时按线程输出 `ACE_STORE pid=… stage=… calls=… us=…`；嵌套打点扣除子区间。按线程累计不等于墙钟，强杀时可能无记录。只对插桩段计量：lock_open 包括打开锁文件与尝试加锁，lock_wait 是重试退避；不是所有锁等待。SQL 含事务与连接锁。存储打点包含在外层生成阶段内，两层不可相加。
- 对照样本：`ace-av`、`ace-abi` 的 conformance，`ace-av/test-case-batch`，用 `.config/nextest-full.toml`、`--no-capture --no-fail-fast` 逐一执行 `abi_resource939_revision_churn_gc_convergence_and_lease`、`crypto_x509_1245_v04b_x509_ed25519_verify`、`httpfile_1147_get_download_commits_atomically_av`、`stdlib_1256_batch4_crypto_db_13_a2c_a2ts`、`stdlib_autodown_1286_run_universal_corpus_shard_3`。优化前后均通过 5 项，nextest 执行 140.046 → 122.787s。外部负载、编译器和工具初始化有波动，不把总差值当作纯存储收益。

| 五例合计 | 调用次数 | 优化前秒 | 优化后秒 |
|---|---:|---:|---:|
| 批量内容寻址文件落位 | 72 | 18.927 | 18.787 |
| 暂存写入 | 16351 | 9.655 | 9.910 |
| 打开锁文件和尝试加锁 | 25297 | 6.343 | 7.023 |
| 读块及内容校验 | 6666 | 1.889 | 1.604 |
| 空间扫描 | 365 | 0.678 | 0.522 |
| 批量 SQL | 72 | 0.660 | 0.677 |
| 单项 SQL | 138 | 0.142 | 0.290 |

没有记录到文件锁重试退避。以 batch4 做双路、单路、单路、双路写入对照，整例 28.423/23.009/25.831/26.131s，双路增加文件操作累计时间且无稳定收益，试验已撤掉。20 轮交错短进程探针按 Windows 退出时间量到 10ms/25ms 轮询与直接等待的中位观测延迟 6.009/10.707/0.724ms；不把启动耗时算入该差值。

`7531a642ed` 将 Windows 子进程固定睡眠改为带上限的句柄等待，原始总限额、输出上限、采样检查、进程树清理与非 Windows 行为保持。存储在分片目录不存在时才补建，正常扫描一次取得大小和数量，按原共享锁直接读取并校验内容。auto-cache 64、auto-tool-execution 53、ACE 存储和链接控制 62 项通过。

`cf19979e95` 将已有的 ACE 独占用例集中优先调度，不改变槽位、资源组和截止。普通已准备的 Windows workspace、facade 在一次调用内复用发现阶段刚解出的目标和元数据，验证目录、二进制与映射，退出即清理。设置 `ACE_TEST_REEXTRACT=1` 回退到每阶段独立解包。用同一归档定向重放 `sys973_v03_process_spawn_capture_timeout_exit`，单次/二次解包均通过：发现 69.359/54.168s，运行 6.693/59.624s，驱动 76.358/113.845s；运行 Job 写入 3439670/2190862424 字节。用例本体 3.241/3.199s，没有改变样本。固定组驱动 128 项、原生计量 14 项、进程报表 4 项通过。

**完整热测**：冻结代码 `cf19979e95`，Windows x64，6 槽、OMP/MKL/OpenBLAS 各 1，普通入口，不开画像、存储计时或批量试点。共享依赖重编后单任务 `cargo t ace --prepare-only` 耗时 3013.917s，另计，其中 workspace 构建归档 818.74s、facade 411.22s、ABI 585.5s、A2X 329.1s、store-gc 275.0s。连续六次核查工作树租约和 Cargo 测试任务后，06:05:31 启动 `python -B scripts/test-budget.py ace --state warm --out <新目录>`。06:06、06:10、06:18 抽查未见其他批量测试，不保证全程独占。

| 组 | 通过 / 原条件排除 | 组墙钟 s | 发现 s | 运行 s | 运行 Job CPU s | 运行进程 | 运行读 / 写 MiB |
|---|---:|---:|---:|---:|---:|---:|---:|
| ace-workspace | 6297 / 21 | 984.612 | 52.675 | 929.729 | 3141.109 | 19535 | 128247.1 / 5688.9 |
| ace-adapters | 129 / 6 | 11.557 | 0.948 | 10.598 | 13.578 | 281 | 573.4 / 30.6 |
| ace-batch | 12 / 0 | 15.479 | 1.109 | 14.359 | 20.766 | 106 | 3433.5 / 65.9 |
| ace-facade | 248 / 5 | 76.686 | 30.755 | 45.808 | 178.891 | 430 | 253.6 / 127.4 |

与 P5 逐项 ID、原排除清单一致：6686 项全部通过、32 项排除、未执行 0，四组子项核验有效。驱动 1088.659s，整命令 **1090.668s**，Cargo 退出 0；预算 **OVER 790.668s**，预算脚本退出 1。观测比 P5 缩短 26.549s（2.38%），其中 workspace 运行少 67.737s，但发现多 31.525s，facade 发现也多 19.385s。并发环境、实际解包和编译器启动时间会波动，不能把两轮总差值都归因于修改。workspace 用例累计耗时反而由 4637.9s 增至 4941.5s。

**后续线索**：另开进程画像，不作为上述完整预算样本。用同一受验归档定向联合执行 batch4、ABI revision churn、`scalar_semantics::full_corpus_true_chain`、`ac_native_suite_full_run_and_ledger_reconcile`、`k02_full_seam_sweep_every_injection_traps_clean_or_completes`，5/5 通过，944 个进程均有 I/O 计数。10,644,834,320 个逻辑读取字节中，后两例分别 4826.1、4219.7 MiB；44 个 ace-case-worker.exe 就占 4768.2 MiB。另测 ace-batch 12/12 通过，106 个进程中 12 个测试进程自身占 3172.8 MiB，88 个 worker/父工具占 250.2 MiB。两份画像的读写字节与 Job 对齐，其他操作数差 4240 / 294。下一步需要按工具身份校验、运行库加载及实际路径分别做读取归因；目前进程计数不能证明文件来源，不能靠路径、长度、时间戳缓存替代原内容校验。

### Q1 文件读取和重复哈希

2026-12-16，计量提交 `4af57b55fc`，优化提交 `ee8ee97ac8`。计量与验收共用原 ACE 四组、6 个 nextest 槽位、BLAS 单线程、正式工具配置。每轮完整执行前连续 6 次检查各专树 active 租约及批量测试进程，间隔 10 秒。

#### 重测 125 GiB

原收据只有 Job 逻辑读数 134,476,827,256 B，无法回填历史路径。新一轮打开 `AUTO_TEST_FILE_PROFILE=1` 和 `AUTO_TEST_PROCESS_PROFILE=1`，执行 `cargo t ace --out <独立目录>`。四组均通过，驱动 1251.253s，仅用于诊断。workspace 的 19,514 个进程均已计量，6,297 项全部匹配。进程读取合计与同轮 Job 一致，134,461,224,608 B（125.23 GiB，含管道等逻辑读取）。其中 3,804 次完整工具与运行库摘要读取按实际路径定位 108.28 GiB（86.47%），仍有 16.94 GiB 没有路径。外部链接器、cl、rustc 三类进程分别读了 7.87、1.62、0.06 GiB，不能据此反推其输入文件名。

| workspace 文件及算法 | 实读次数 | 实读 GiB | 同进程重复 GiB | 读取累计 s | 读取和摘要累计 s |
|---|---:|---:|---:|---:|---:|
| rustup sysroot 的 rust-lld.exe / BLAKE3 | 706 | 74.58 | 19.75 | 19.50 | 39.72 |
| prepared/…/tools/av/av-worker.exe / SHA-256 | 488 | 15.40 | 13.00 | 7.61 | 58.48 |
| 同一 rust-lld.exe / SHA-256 | 57 | 6.02 | 1.16 | 2.15 | 12.60 |
| runtime-release/ace_collections_runtime.lib / BLAKE3 | 479 | 3.00 | 1.67 | 0.87 | 1.83 |
| prepared/…/tools/ac/ace-case-worker.exe / SHA-256 | 79 | 1.88 | 0 | 0.67 | 2.41 |
| prepared/…/tools/a2x/a2x-worker.exe / SHA-256 | 54 | 1.35 | 1.07 | 1.37 | 4.95 |

按完整路径、算法、摘要与字节数去重，重复 107.73 GiB，其中同进程 37.80 GiB。每个进程实例独立分片，PID 重用不合并。读取计时 38.65s，读取加摘要 132.44s。后者包含分配、循环等开销，扣除读取无法精确还原纯哈希 CPU。不同进程会重叠，累计秒数不能直接从整命令墙钟扣除。零分片只表明未观察到所覆盖的读取点，缓存命中、失败的部分读取和外部工具内部读取均未当作成功文件读入账。

#### 复用条件与回退

Windows 正常受验归档下的 ace-workspace、ace-adapters 和 ace-batch，只把工具收据绑定的 worker 以及本轮默认 sysroot 自动定位的链接器作为候选。驱动不传摘要。每次打开当前路径，首次从同一文件句柄以 64 KiB 分块计算，后续只在原句柄始终限制写入和删除、卷序列号与 128 位文件 ID、路径、算法全部一致时复用。每个进程最多保留 16 个句柄。参见 [CreateFileW 共享模式](https://learn.microsoft.com/en-us/windows/win32/api/fileapi/nf-fileapi-createfilew) 和 [FILE_ID_INFO](https://learn.microsoft.com/en-us/windows/win32/api/winbase/ns-winbase-file_id_info)。打不开受保护句柄或取不到身份则正常读取，失败不缓存。用户覆盖、可变运行库和跨进程不加入新复用。原五类 profile 及 mn 宿主的旧元数据 memo 对候选路径让路。用 `ACE_TEST_REHASH=1` 禁用本次新增的复用，保留原有缓存语义。

同提交、同归档先禁用再开启复用，打开文件计量。每轮用例 ID 一致且子项核验通过。下列时间是运行阶段，未计发现、解包或构建。

| 对照用例 | 关键文件实读次数 | Job 读 GiB | 运行 s |
|---|---|---|---|
| native suite 与 k02，2/2 | rust-lld BLAKE3 53 → 18，SHA-256 17 → 17 | 8.84 → 5.10 | 22.336 → 20.595 |
| ace-batch，12/12 | av-worker SHA-256 84 → 10 | 3.35 → 0.42 | 19.952 → 16.329 |

复核时在新目录开启 `AUTO_TEST_FILE_PROFILE=1`，按需叠加进程画像。对每组执行 `python -B scripts/test-governance/file_report.py <独立目录>/<组序号> --out <独立目录>/<组序号>/paths.json`。报告按路径和调用模块分列，保留未归因字节。发现截断记录或合计超过 Job 时拒绝输出。先看同进程重复量及对应累计耗时，再在关闭画像的同输入暖机命令中验证。原始绝对路径、分片和日志仅留在本地任务目录。

#### 关闭画像的完整验收

`cargo t ace --prepare-only` 为路径计量和优化版分别准备 1811.631s、2237.618s，不计入热测。使用 `python -B scripts/test-budget.py ace --state warm --baseline <上轮>/budget.json --out <新目录>`，退出码分别列 Cargo 与预算脚本。读量只统计各组运行 Job。整命令另含发现、驱动、核验与 Cargo 启动。

| 样本 | workspace 发现 / 运行 s | workspace CPU s | workspace 读 GiB | 四组读 GiB | 整命令 s | 通过 / 失败 / 原排除 | 退出码 |
|---|---:|---:|---:|---:|---:|---:|---|
| 上轮 | 52.675 / 929.729 | 3141.109 | 125.24 | 129.40 | 1090.668 | 6686 / 0 / 32 | 0 / 1 |
| 优化版首次 | 60.566 / 1445.344 | 3450.156 | 90.72 | 91.82 | 1623.035 | 6686 / 0 / 32 | 0 / 1 |
| 优化版独立复测 | 68.874 / 1014.679 | 3385.641 | 90.12 | 91.26 | 1182.912 | 6685 / 1 / 32 | 1 / 1 |

两轮与上轮逐组 ID、排除清单一致，未执行 0，子项核验有效。首轮 workspace 实读减少 34.52 GiB（27.56%），整命令反增 532.367s（48.81%），回退报警成立，超出 300s 预算 1323.035s。复测有失败，不能当作通过的预算样本。未调整 6 槽、原用例、截止、排除、平台或压力分类。

首轮 workspace 用例累计时间由 4941.5 增至 7843.3s，复测 5330.6s。A2X worker、ABI 的 conformance 首轮分别多约 1018、631s，波动很大。对照从中选取 numeric 的 C 与 Rust true chain、scalar full corpus、record_text_release_941 四变体和 ABI revision churn，禁用和开启复用各 5/5 通过，运行 42.074 / 44.992s，均观察到 779 个进程（编译器与链接器 324 个），均无本轮已埋点的文件读取。现有对照不足以把整轮回退归因到具体原因。建议下一步先对这五项拆分外部工具创建、排队与退出等待，同时核对 AV 的用例成本。AV conformance 及其子进程在路径画像中使用 1282 CPU 秒。跨进程重复量需要独立的可验证身份方案。

复测唯一失败为 `ac_a2r_hir::audit1034_ipc_03::hang_hits_exec_deadline_as_error`，与 [D-1141-01](../plans/KNOWN-DEBT-AND-RISKS.md) 症状相符。原 200ms 截止和清理断言满足，PID 文件读到 0 行。关闭复用后单例也首次失败，进程画像中实际启动 1 个 a2x-worker，存活 38.605ms、写入 0 B。随后同一归档开启、关闭复用分别通过，worker 存活 203.120 / 201.912ms，各写 11 B。两边均仅计算一次文件哈希，单例没有重复命中。无画像完整 ace-adapters 重放 129/129 通过，保留原失败及未关闭债务。

附加验证包括固定组入口 129 项、路径报告 2 项、auto-tool-execution 54 项和摘要边界及替换 3 项。离线检查通过，仍有仓内存量编译警告。

### 防回退

- 增加语言能力时，给涉及的完整职责组增加正例和反例。若它能独立捕获重要的系统性回归，在已有目标中挑选稳定代表加入 quick，注明原完整组。禁止为达标删掉慢例或降低压力样本。
- 复审测试变化时记录新增项、入口、基线与候选提交、环境差异、整命令时间、主要增量。复用已有有效记录。超预算先保留失败，再由对应模块在可比负载下复核，稳定超支登记责任人和处置条件。
- 合并时将可重建的摘要写入交付记录，原始报告在对应 scope 清理。跨任务比较应从可复现版本重新测量，不能依赖已经清理的本地路径。
