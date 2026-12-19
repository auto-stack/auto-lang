# 固定回归基线与测试归属

> **Status**: active（PLAN-1014 SD-01）
> 范围：`scripts/test-groups.toml` 固定组、`scripts/fixed-tests.py` 选择/守卫/租约、
> `scripts/test-governance/toolchains.json` 工具声明、`scripts/tests/test_fixed_groups.py`
> （`infra-fixed`）与 pilot 治理组的归属纪律。本文钉住"哪个组拥有哪些测试义务、
> 覆盖如何守恒、基线门如何诚实报告"，防删组/缩 coverage 冒绿。

## 当前 owner 与迁移语义

- **固定组是唯一执行入口**：Cargo package/Rust 模块 namespace 定义组；无叶目录/动态
  影响图。`cargo t --list` 只读静态组名；`--select-only` 出静态计划，非执行通过。
- **迁出 crate 的组注册必须退役**：crate 已迁他仓时（如 `auto-lsp` → auto-ui
  `crates/auto-lsp`），本仓 `-p <crate>` 组是失效注册（发现即败）。退役＝本仓不再
  自称运行该测试；owner 入口=目标仓既有测试装配。迁移落地时必须显式记录该映射，
  不得把"本仓不再运行"读作"测试通过"，也不要求语言 `all` 构建外仓。
- **legacy/ACE 家族边界（PLAN-1014 起）**：`test_cases::(ac|abi::|sema::ace_*)` 是
  ACE 桥接族，其 owner=显式 ACE 职责组（`ace-adapters`：正向选择同族表达式）。
  legacy 广组（`daily`/`integration`/`auto-lang-core`）以**族式排除**划界，与
  `run_rust` 守卫前缀表同构——新 ACE 模块自动划归显式组，不靠手工枚举清单
  （枚举式曾漏 8 模块 61 例致三组守卫长红）。守卫不弱化：legacy 选择含 ACE 前缀
  即在执行前拒绝；未知新前缀仍被抓。
- **转移守恒义务**：从 legacy 排除的每个模块必须出现在显式 ACE 组的实际发现里
  （`--discover-only` 可核），且该组实跑绿才算承接完成。删除/改名组不消除义务。

## 工具准备与 pilot 双形态

- ACE 相关检查的组必须**声明工具**（`toolchains.json`，source-bound
  `cargo build --locked --offline`，产物路径+SHA256 收据）；legacy 组不得携带
  tools/experimental workspace（loader 校验）。
- pilot 双 worker 形态：`batch-av`（feature=test-case-batch、
  `experimental/ace/target-batch`）供 group/combined 模式；`av-regular`
  （无 feature、`target/test-tools/regular`）物化 default-off 语义的原路径。
  `infra-pilot-ace`（ACE 域、all=false、tools=case-parent/batch-av/av-regular）
  是真实 CLI 检查的 owner；纯 Python 回合核算留在 legacy `infra-pilot-cli`。
  测试不得依赖环境残留 exe：缺工具=组失败（准备阶段拒绝），不允许 skipUnless
  静默吞覆盖（曾因 ambient exe 差异在冷树/主检出间漂移出假绿/假红）。
- default-off 语义钉住：regular worker 下 independent 真实通过；group 模式明确
  拒绝（exit 2 + error + 全项 NOT_RUN），不 fallback regular 冒 batch。

## PLAN-768 退役诊断与 ACE 行为验收

[PLAN-1336 r5](../../plans/archive/1336-m2-retirement-tail-and-joint-acceptance.md) 将原 21 个 ID、24 项检查保留为只读对照。旧 VM 和 Rust 转译器由 1317 删除。仅按下表分开记账。原字节金样、旧入口首次错误以及原适用范围不得由新一轮结果覆盖。

| 入口 | 义务 |
|---|---|
| `cargo t case-pilot` | 在普通 all 内与 auto-test-cases 同配置调度。原 runner 必须仍报 24 个精确退役错误且退出 2。输入、判据、合同、映射和显式目标均受检。负控通过只说明退役边界成立。 |
| `cargo t case-pilot-av case-pilot-a2r` | 显式准备后执行。13 项 AV 核值、标准输出和越界陷阱，9 项 A2R 生成、编译并执行。原 ID 对应的目标必须启用，不能把另一目标的 NOT_RUN 算进已执行项。 |
| [Windows C ABI 验收脚本](../../../scripts/verify-pilot-cabi.py) | 两个原始 Rust 快照用锁定的 AutoTerm 源码实测静态链接、动态加载、句柄状态和退出回收。保留旧 JSON 输入，历史 Rust 格式的重新生成已退役。 |

各组接线与 Windows 输入见[操作说明](../../../crates/auto-lang/test/cases/pilot/README.md)。更改输入或支持范围时，先核对逐项映射，分别复验受影响的入口。

## 基线门与诚实报告口径

- 六红基线（covered1005 收据）的闭合=每组根因修复+完整组绿，不以条件排除充 PASS。
- 正式 `cargo t all` 在主检出单实例执行；known-reds-only 不是全绿。发现数/实际
  执行数/原条件 NA/ignore 分别计数；环境归因红须隔离复放绿并具名记录，不据此判
  代码失败，也不静默计入通过。
- 守卫揭示的隐藏存量红按"主检出具名复放同红"三角化归属后处置；不得为全量门
  绿改 NA/收据（正式收据只按真实结果更新，不重写历史收据冒当时全绿）。

## 守卫负控纪律

对"守卫敏感"的复验：伪造 legacy 组选 ACE 前缀（如 `test_cases::ac_mn::refusal_tests::`）
→ 守卫在执行前拒绝；合法 legacy 命名空间对照正常执行。修复前的守卫实跳即天然
正例。`infra-fixed`（60 例）持续钉住 loader/合并/退役/ACE 声明等组级不变量。

## Spark 原生 ARM64 环境准入与宿主判据（PLAN-1379 SD-01）

- **宿主与目标分离**：Spark 原生开发机按 `uname -srm`（`Linux ... aarch64`）、`rustc -vV`
  （`host: aarch64-unknown-linux-gnu`）、页大小（`4096`）、glibc 版本及产物的真实 ELF64
  `Machine: AArch64` + 动态解释器（`/lib/ld-linux-aarch64.so.1`）识别；仅凭主机名或文件名
  后缀不构成原生宿主证明。无图形会话时控制台构建可独立推进，但不得据此宣称 GUI 通过。
- **独立可用组准入边界**：新增或启用原生固定组前，须先验证 `Cargo.lock` 未漂移、工作区
  `cargo metadata --locked` 可解析、单包 `cargo check --locked` 与原生工具依赖（含 user-space
  `cargo-nextest` 等）就绪情况；缺失工具与产品编译错误须按责任方分别登记，不得靠跳过或
  伪造目标三元组放行。`cargo t all` 与 Windows 批量收据仍留在 Windows 主检出单实例口径。

## Spark ARM64 原生准备、工具身份与新组接入规则（PLAN-1381 SD-01）

- **准备清单宿主与工具架构校验**：`scripts/fixed-tests.py::prepare_plan` 写入 `host` 字段
  （`{system, machine, rustc_host}`）；`verify_prepared` 在存在 `host` 时强制核对本机一致，
  并在 Linux 宿主通过 `verify_native_artifact_arch` 对已准备的工具产物读取 ELF64/PE 头，
  启动前拒绝跨架构 ELF 或 Windows PE/COFF 误用（报 `PREPARATION_REQUIRED`）。
- **零命中与平台隔离**：`ace-linux` 仅限 x86-64 原生 Linux，在 ARM64 上只允许 `--select-only`
  与 `--list` 只读预览，实际执行于 `check_platform()` 前置拒绝；原生组选择零实际测试时
  (`fixed group selected zero actual tests`) 一律判 `FAIL`，并在通过或失败后均清理
  `target/test-groups/active` 租约。
- **跨平台锁原语**：`crates/artifacts/src/store/mod.rs` 的 `#[cfg(not(windows))] mod flock`
  使用 `std::fs::File::{try_lock, try_lock_shared, unlock}` 实现与 Windows `LockFileEx` 等价的
  租约/写入互锁，支撑 `ace-syntax-artifacts` 等 store 租约测试在 Linux 原生闭环。
- **后续显式组接入约定（供 1382～1384）**：候选显式组名 `ace-spark-av`、`ace-spark-a2r`、
  `ace-spark-stdlib` 必须满足 `all = false`、`domain = "ace"`、已有可发现的真实注册测试、
  显式最小工具集且不放宽 `ace-linux` 或改变 Windows 默认/全量范围；配置由当前写入者按序落盘。

## 同组对照、环境负载与十号批量边界（PLAN-1380 SD-02，2026-12-18）

- **同版热测守恒比较**：对比同版 `--run-prepared` 多次运行时，须同时核对 `config_sha256` 一致性与全部选中 `(binary, test)` 全集摘要一致；在副本中缺项（如 `175` vs `174`）或篡改 `config_sha256` 时须在合并统计前拒绝，不得按部分集合折算对比成绩。
- **环境负载必录**：每次独占计量必须同期留档 `Cargo.lock` SHA-256、`RUSTC_WRAPPER`、`rustc -vV`、`uptime` 负载、`free -b`、`df -k` 与 `nvidia-smi` 状态，并注明 `/usr/bin/time -v` 为单进程最大驻留集峰值。
- **十号批量回归边界**：虽然 `PLAN-1380` 为 10 的倍数计划（1380），依据 2026-11-14 用户裁定及 `PLAN-1379`/`1381` 约定，完整 `cargo t all`（含 Windows 全部组）只在 Windows 主检出单实例按既有覆盖提交错峰执行，不在 Spark 上用 `ace-syntax` 或 Spark 显式小组替代 Windows 批量回归；Spark 本机重测仅在新增固定组或改动工作区默认并发后触发。

## Spark 交叉构建宿主与目标执行拆分（PLAN-1386 SD-02，2026-12-19）

- **三段环境隔离**：使用 `scripts/aunix_cross.py` 时，宿主 `build.rs`/过程宏运行于 ARM64（`aarch64-unknown-linux-gnu`），
  目标编译/归档显式绑定 `x86_64-unknown-linux-gnu` 并经 `LC_ALL=C readelf` 校验 ELF64、`EM_X86_64` 与 GNU `ar` 成员架构，
  实际执行仅在 Aunix x86-64 普通用户经 `sha256sum -c` 后进行（Spark 不运行目标 ELF）。
- **语义指纹与兼容边界**：`toolchain.json` 仅存数据并拒绝未知版本/可执行命令串；重定位到新目录生成时语义指纹保持不变。
  `cargo t all` 与 Windows 批量回归仍留在 Windows 主检出单实例口径；新增的 `scripts/tests/test_fixed_groups.py` Windows 专属准备用例
  （如 `PLAN-1377` `test_linux_prepare_missing_inputs_are_listed_before_bundle_creation`）在 Spark Linux 上会触发平台拒绝（不充 `PLAN-1386` 失败）。

## M3.5 固定组平台审计入口、分类证据与失效条件（PLAN-1393 SD-01，2026-12-19）

- **只读审计入口与单测**：
  - `python3 -B scripts/m35_group_audit.py --out <new-file>`（可选 `--receipt <file>`、`--slices-dir <dir>`、`--config`、`--toolchains`、`--repo-root`、`--no-git`）及差异模式 `--diff <old.json> <new.json> --out <new-file>`。
  - 专测：`python3 -B -m unittest discover -s scripts/tests -p 'test_m35_group_audit.py' -v`。
  - 严格只读：禁止调用 `cargo`、`cargo-nextest`、`rustc` 或 `auto-case`；所有 `--out` 与切片输出均拒绝覆盖既有文件，通过同目录临时文件原子写入。
- **五态分类与证据隔离**：
  - 每组 `platform.classification` 取值为 `candidate_runnable`、`live_verified_same_rev`、`mixed_split_required`、`platform_exclusive` 或 `unknown`，静态分析绝不单独升级为 `live_verified_same_rev`。
  - 静态扫描、历史参考与同版实跑回执严格分列；`--receipt` 仅接受校验通过的 `fixed-test-run/1`、`m35-audit-receipt/1` 或 D0 `m35-win-result/1`。`--select-only`、零执行、`NOT_APPLICABLE`、错 `revision`、错 `config_sha256` 或宿主不符的回执一律拒收并记入 `observation.rejected_receipts`，不得升级状态。
  - `autotests = false` 的测试入口须递归展开 `#[path = "..."]` 子模块；工具缺失（如 `toolchains.json` 缺项）或无法静态解析的 Case 套件必须归为 `unknown` 并给出 `unknown_gaps`。
- **优先交付切片（D2 / D3 / D6）**：
  - **D2（9 组）**：对照 `ace-syntax`、`ace-semantics`、`ace-lowering`、`ace-source`、`ace-av` 与四项 `ace-spark-*`；突出 `ace-semantics-store` 的 6 个 `#![cfg(windows)]` 文件、`ace-source`/`ace-av` 的 `.lib` + `av-providers` 工具面与 Spark 原生子集边界。
  - **D3（7 组）**：覆盖 `ace-aac`、`ace-aac-host`、`ace-aac-bridge`、`ace-aac-syntax`、`ace-aac-incremental`、`ace-aac-gen1` 与 `case-aac-gen1-language-parity`，分别标明 Spark 可编译、非 `cfg` 用例存在（如 `aac1050_mir.rs` 103 例、`protocol.rs` 1 例）与 Windows 预制件依赖（`AAC1046_NATIVE_DIR`、`AAC1053_GEN1_DIR`、`ACE_AAC_COLLECTIONS_LIB`）。
  - **D6（最小 Windows 候选）**：仅列原始组 `ace-syntax`（排除 `all`、`ace`、`default` 集合别名），并固定 `advisory_only_not_execution_permit = true`——报告不直接构成运行许可，须由 D6 自行审定。
- **漂移失效与回退**：
  - `--diff` 对任何新增、删除、改工具、改平台或定义指纹变化的组均将旧推荐标为 `prior_recommendation_revoked = true` 与 `reusable_prior_evidence = false`；未变更项仅在同版本与同输入前提下可沿用证据。
  - 生产调度单一事实源仍为 `scripts/test-groups.toml` 与 `scripts/fixed-tests.py`；回退或移除 `scripts/m35_group_audit.py` 对 `cargo t` 零影响。

## M3.5 D2 共享前端与 AV/A2R 原生开发基线及 Windows 义务（PLAN-1394 SD-01，2026-12-19）

- **共享前端零工具组合（Spark ARM64 原生已实跑，未改动 `scripts/test-groups.toml` 与 `scripts/fixed-tests.py`）**：
  - `ace-syntax`（`180/180`，排除 `3` 项 `performance::`；含新增 `ace-syntax-grammar::overlay` 5 项）。
  - `ace-semantics`（Spark **`307/307`**，排除 `10` 项 `performance::`）：已解除 `crates/semantics-store/tests/cases/` 中 6 个文件的过时文件级 `#![cfg(windows)]`（释放 53 项可移植缓存/预算/边界测试，Spark 单测 `0.0050s`–`0.5656s`）；仅在 `sema_boundary_audit.rs::sema_boundary_split_route_hotspots_untouched` 上保留单函数级 `#[cfg(windows)]`（硬编码过滤前 PLAN-796 哈希 `5666c123..b76eca8d` 不在过滤后历史中），因此 D1 仍将其如实分类为 `mixed_split_required`。
  - `ace-lowering`（`12/12`，`0` 排除）。
- **原生消费与未覆盖通用消费者边界**：
  - Spark 原生消费者子集 `ace-spark-av`（`4/4`）与 `ace-spark-a2r`（`19/19`，含 `spark_1383_*` 与 `lang_a2r_1115::` 15 项）已在就地补强后覆盖：1078 错预期值诊断与 `generated.rs` 差异/恢复、直接执行编译出的 ELF64 `AArch64`（`value:14/17/42/43`）、1085 双模块 `store_writes: 2` / 缺兄弟文件精确前端拒绝 `source.unsupported`（且 A2R 无 ELF 产出）及缺失后恢复 `42`。
  - 通用消费者 `ace-source`、`ace-av` 仍含 Windows `.lib` / `av-providers` 工具面，维持 `mixed_split_required`，未宣称已在 Spark 覆盖。
- **推荐日常反馈命令与回退规则**：
  - 共享前端：`cargo t ace-syntax ace-semantics ace-lowering --prepare-only --out <prep>` → `cargo t ace-syntax ace-semantics ace-lowering --run-prepared <prep>/prepared.json --out <run>`（Spark 增量准备 `~4.1s`、运行 `~8.3s`；未准备裸跑以 `exit=2` / `PREPARATION_REQUIRED` 拒收）。
  - 单组快速迭代：`cargo t ace-lowering --prepare-only --out <lp>` → `--run-prepared`（Spark 无改 `0.81s+0.75s`、单行改动增量 `2.01s+0.73s`）。
  - 原生消费：`cargo t ace-spark-av ace-spark-a2r --prepare-only --out <cp>` → `--run-prepared`（增量准备 `3.8–11.5s`、运行 `~82.7s`）。
  - 回退：配置/宿主/源码/工具架构或摘要漂移触发 `verify_prepared` 拒收（`exit=2`）时，清理过期 `--out` 目录后以同版入口重新 `--prepare-only`，严禁篡改 `prepared.json`；代码回退恢复至前一提交并继续使用原 `cargo t <group>`。
- **Windows x64 MSVC 跨机义务**：
  - 改动共享前端三组时，按 D0 `m35-win-request/1` / `m35-win-result/1` 在 Windows 主机执行同版原生核验（预期 `ace-syntax` 180、`ace-semantics` **308**、`ace-lowering` 12）；严禁在 Windows 上运行 `ace-spark-*` 或任何 Linux/WSL 用例。

## Windows 一次性定向回签（PLAN-1396，D6）

仅开放 D1 审核过的 `auto-lang` 原组 `ace-syntax`，目标为 Windows x64 MSVC。
组表、nextest 配置、调用参数或工具变化时先重新审定。此入口不接收组合、
筛选器、外部预制件、命令或远端地址。两端都使用已核准提交的干净专树。

1. **Spark 发件。** 按[交接指南 §8](../../guides/m35-spark-execution.md#d-work)在
   同版专树制备并实跑对照。用 D0 的 Git 原始字节清单和
   `results[0].selected` 构造 `m35-win-request/1`。每个唯一的 `binary::test`
   按码点排序，逐项加 LF 后按 UTF-8 计算 SHA-256。分母取本轮实际集合。
   交原件，另行登记计划号、完整提交、输入及请求摘要。用途只填简短说明。
2. **Windows 核准。** 负责人独立确认以上身份、锁、工具、组和窗口。
   在专树根运行 `cargo t ace-syntax --prepare-only`，不传输出路径。
   核对驱动打印的本树 `prepared.json`、归档、配置和工具指纹并记录清单摘要。
   `--rustc-sha256` 使用本机 `rustc -vV` 的 UTF-8 文本摘要（换行 LF），与原驱动一致。
   `--out` 必须是已登记的 `D:/autostack/plan-artifacts/plan-<编号>/auto-lang/<request_id>`，
   父目录已存在，末级由工具独占创建。下列变量来自上述独立记录。

   ```powershell
   $tool = 'scripts/m35_windows_regression.py'
   $common = @('--request', $Request, '--plan', $Plan, '--revision', $Revision,
               '--sha256', $RequestSHA, '--inputs-sha256', $InputsSHA,
               '--rustc-sha256', $RustcSHA, '--group', 'ace-syntax')
   python -B $tool validate @common
   if ($LASTEXITCODE) { throw 'request rejected' }
   python -B $tool run @common --prepared-sha256 $PreparedSHA --out $Out --idle
   $runExit = $LASTEXITCODE
   ```

3. **Spark 复核。** 先在 Windows 核对原始报告无敏感信息，仅通过获准渠道
   送回 `result.json` 与同一轮子目录 `fixed/results.json`，另交 Windows 输出的
   回执摘要。禁止交 target、密钥或环境表。Spark 在同版专树执行
   `python3 -B scripts/m35_windows_regression.py verify-result`，带同一组公共参数
   （请求路径指向 Spark 原件），再加 `--result "$P/result.json" --result-sha256 "$RESULT_SHA"`。
   该命令只读静态选择及原始证据。必须核对实际主机、命令、组归属、每例终态、
   子检查、计量与退出码。摘要用于对照独立交接记录，不能单独证明发送者身份。
4. **状态与重试。** `validate` 返回 0 只表示静态准入。`run` 和 `verify-result`
   仅在 PASS 时返回 0。有效非通过回执返回 1，区分 FAIL（实跑失败）、
   BLOCKED（环境、漂移、报告缺失）和 NOT_RUN（未指定 `--idle`）。未启动时
   `exit_code` 为空。错件或缺独立授权返回 2。重复运行同一 ID 只读复核。
   中断时保留独占目录，由负责人先核进程、租约和原结果，必要时人工记录 D0
   BLOCKED。重试须新 ID、递增 `attempt`，`retry_of` 指向上次请求，两端在同级
   上次 ID 目录保留原回执并传 `--previous-sha256`。禁用工具可退回 D0 手工核签。

D2、D3 仅能复用同版同输入的这一组。其他平台和组仍走各自入口。D7 分开计量
制备、运行和交接，不可用选中或历史回执替代实跑。

## M3.5 S5c 同版计量、不可比条件与互斥时段（PLAN-1408）

- **唯一分母与回执校验**：容量和覆盖对照必须绑定同轮 `config_sha256`、`toolchains_sha256`、`stable_sha256` 及 40 位 `revision`（`m35-audit-receipt/1`）。错版、零执行（`executed=0`）、旧 `config_sha256` 均拒收，不得提升为已观测状态。
- **阶段口径分离**：准备、发现、运行、清理、排队与外层墙钟分列；驱动内含 `wall_seconds` 与外层 GNU `time` 墙钟严禁重复相加。`Max RSS` 标注是否仅含单进程峰值。
- **去重、重试与权重完整性**：迁移比例按去重首轮任务数计算；重试与失败秒数单独列出、不得抹去。同机重叠区间按时间并集只算一次。缺失任一首轮权重时拒绝发布总体机时占比，仅报告覆盖子集与绝对耗时。
- **外仓与独占边界**：`auto-ui`、`auto-man` 及各产品仓测试单独成行，不得计入语言固定组。独占计量与重构建、真窗、批量回归错峰执行；受竞争污染的轮次须保留并另择空闲窗口重测。

## M3.5 D7 按职责采用、证据失效与回退条件（PLAN-1409）

- **准入顺序**：任一日常入口拟切换主机前，须依次核实「候选提交与依赖 → 真实选择及终态 → 同源功能等价 → 成本与资源 → 真实回退演练」。受影响用例减少、旧结果冒用、零执行、负控误过、缺失同版对端基线或出现未解释资源激增时，撤销复用并维持原入口。
- **三档结论**：仅允许标为 **可改用 Spark**、**Spark 主办并保留对端验证** 或 **沿用原入口**；禁止以迁移比例目标强制切换或删减样本。没有可切换项属有效结论。
- **回退验证**：切回前须在隔离专树以失配准备清单副本验证拒收（不污染原良品摘要），再以相同输入切回旧入口完成复跑并核退出码与清理；旧入口本身不通时禁止切换。
