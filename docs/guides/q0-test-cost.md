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

- 增加语言能力时，给涉及的完整职责组增加正例和反例。若它能独立捕获重要的系统性回归，在已有目标中挑选稳定代表加入 quick，注明原完整组。禁止为达标删掉慢例或降低压力样本。
- 复审测试变化时记录新增项、入口、基线与候选提交、环境差异、整命令时间、主要增量。复用已有有效记录。超预算先保留失败，再由对应模块在可比负载下复核，稳定超支登记责任人和处置条件。
- 合并时将可重建的摘要写入交付记录，原始报告在对应 scope 清理。跨任务比较应从可复现版本重新测量，不能依赖已经清理的本地路径。
