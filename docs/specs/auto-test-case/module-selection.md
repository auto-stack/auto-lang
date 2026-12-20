# 固定Cargo包与Rust模块测试

> PLAN-896：替换888/895动态叶/顶级/自动消费者图执行体系。旧目录仅保迁移审计价值。

## 固定组与命令

`scripts/test-groups.toml`直接列Cargo workspace/package/lib/test/bin、features/profile、Rust命名空间
及必要工具，职责对应实际源码。小crate整体一组；parser/vm/a2r/a2c/a2py/a2ts等是大crate内的Rust
模块组，不是新的Cargo package。不按20例/一分钟切叶，不维护逐测试新鲜度/动态消费者图。

- `cargo t` 与 `cargo t daily` 等价。保留原库测试和默认过滤，Windows 追加显式登记的 daily-core 代表集。只在这条路径准备所需文本库，完整 ACE 及宿主组仍单独选择。smoke 和 daily-core 是独立快速入口，均不加入 all 或 ace 的分母。
- `cargo t smoke` 运行 daily-core 的确定性子集。未过滤的快速组校验全部必跑 ID，缺失、忽略和改名应报告覆盖漂移。配置见 scripts/test-groups.toml 的 quick 表。[日常回归与时间预算](../../guides/q0-test-cost.md)给出复验命令。
- `--timings` 输出阶段和慢项，普通运行报告驱动墙钟。ACE 的完整组预算仍按原始 regular 合同。整命令的 60/10 秒热启动检查由 scripts/test-budget.py 计量。
- 准备阶段按来源、工具和产物身份核对固定副本。同一轮的第二个消费者也须重新验证收据，不得用共享构建路径上的其他版本替换已固定的字节。Case 准入与库存消费同一固定的父程序。AV 单组与 ACE 聚合显式准备 AV 外部提供方和 SQLite 动态库。
- `cargo t parser`、`cargo t parser vm`：完整命名空间子树及配置内明确的集成测试。
- `cargo t ace`：独立ACE workspace常规自动测试与必要SDK私有桥接；不叠加语言日常包。
- ACE模块组（`ace-syntax`、`ace-semantics`、`ace-comptime`等）：完整常规正确性集合，排除`::performance::`正式性能/压力。
- `cargo t ace-perf`：显式专项套件（原ace-performance改名），平时及普通Plan收尾不执行；明确保留原正式计量/资源campaign，原样本、阈值、ignore及平台条件保持；占用当前nextest全池，避免同轮其他测试干扰。 成本验收合同（≤3600s 负载上限、逐模块分跑口径与预算，PLAN-1017 r6）见 [ace-perf-cost-and-reproduction](ace-perf-cost-and-reproduction.md)。
- `cargo t all`：显式语言仓固定组全集，排除独立 Linux、UI/Man 外仓批次，保留 ignore、平台与里程碑条件。
- `cargo t ace-linux`：显式原生 Linux x86-64 专组。从已校验交付包运行，在 Windows、WSL 或其他架构上于准备前拒绝。默认、`all`、`ace` 和 `ace-perf` 均排除该组。常规 ACE 与正式 PERF 选择均排除根及嵌套的 `linux::` 命名空间，命名导航只收窄既有选择。见 [ACE Linux 原生专组](ace-linux-suite.md)。
- `cargo t --list`：只读配置组名，不触发Cargo元数据、发现或构建。
- `cargo t <组> --select-only [--out <新目录>]`：只输出固定调用计划，不认证实际发现/通过。Case组静态预览只输出stdout，不支持--out，以免绕过需真实owner工具的输出域审查。
- `cargo t aavm --ignored [--test-name <名字>]`：明确手动重放已忽略实验；原平台/T3条件保持。
- `runner = "case"` 的固定组以 `suite` 字段指向该语料**当前活跃作者文件**。PLAN-1066 B 收口后
  **76 个固定组的活跃 include 全为文档式**（183 个 include 文件 = document 183 / 旧围栏 0，
  含 968 调度器 11 项）；四族原生目录发现 1060 项/1171 角色，全部以 `<stem>.case.ad` 为唯一作者源。
  原职责、tier/skip/平台/ignore 条件与证据复用口径不变，575 ignored/6 未注册原态保持；活跃语料为
  AutoDown 文档式 suite 时组名可沿用调用方历史名（如 `case-ace-m1-base` 现读
  `ace-document-base.suite.ad`，`case-ace-m1-console-863`/`case-ace-m1-immutable-avm-920`
  分别读 `ace-document-console`/`ace-document-immutable`）。被取代的旧 suite 保留为
  冻结历史（M1 身份、来源摘要与旧回放输入），不再是日常入口。格式与迁移口径见
  [document-cases](document-cases.md)。

同配置的多个组OR并集一次nextest调用、由原nextest并行调度；不同package/target/feature/profile/
环境/工具合同分别调用。正常Rust发现只针对选择的Cargo目标，新增同namespace测试自然纳入，零匹配
/未知组/缺终态失败。模块过滤缩小运行范围，不保证同crate测试二进制独立编译。

计划按修改明确完整职责组和必要集成/消费组，review核理由。parser局部改动不同于共享AST/语义/IR
变更；后者须显式补下游验证，但Cargo包依赖不自动触发所有消费者单测。不再有tm --changes自动闭包。
未知范围具名解释扩大，不能静默全编experimental，也不能省去已知真实消费者。

- **显式编译门（PLAN-1066 T-06）**：全语料 250 项真实 `rustc` 编译是**显式专项**，固定组
  `a2r-compile`（`all=false`、`tools=[]`、`domain=legacy`、expression 精确
  `tests::a2r_tests::a2r_rustc_real_compile_gate`）。默认/日常组/`all` 均不选择它，测试本身
  `#[ignore]`；重放命令为
  `cargo t a2r-compile --ignored --test-name tests::a2r_tests::a2r_rustc_real_compile_gate`。
  准备（文档源→原转译器→rustc `--emit=metadata`→source-bound 收据）与验证（只读收据、按原始
  exit/stderr 重算分类、ledger 逐条归账）分开；缺/陈旧收据=准备缺失，不得 lazy build。
  三个手动 M guard 仍逐名 ignored 重放，编译文档 `.rs` 产物并在每次调用独占 scope 内运行。
- **文档载体单轴负控（PLAN-1066 T-04）**：显式组 `plan1066-s-doc-controls`
  （`all=false`、`tools=["case-parent","av"]`、`domain=ace`）跑 968 调度器文档载体的五个单轴变异
  （stdout tail-LF/stderr/exit/stage-code/message），clean 镜像必须 11/11 绿。
- **ACE 显式集合**：`ace` set 当前 4 成员（`ace-workspace`/`ace-adapters`/`ace-batch`/`ace-facade`），
  与日常集分离的断言已与注册表同步（PLAN-1066 T-11 跨计划更正）。

## 真实结果与条件

新入口仅薄分发给Cargo/nextest、Python unittest和TestCase原suite/比较器。nextest真实结构化逐测试
终态必须与所选实际枚举相等；重复/额外/缺失、异常退出和清理失败不得冒绿。父包装exit0不能替代原输入/
check的完成；原VM缓存及A2R/C/TS/Cookbook包装通过当前源绑定只读inventory和原execution_trace校验。
只在选到相关包装时读取其inventory，不为parser准备全仓工具。

Python保标准loader真实发现/逐ID执行收据；TestCase保source/oracle身份、逐check原比较，明确的
负控meta-oracle仍独立核实。失败/首红、NOT_RUN、NOT_APPLICABLE及重放结果分列；全组仅条件排除
不认证通过。60秒为成本目标，不是强杀时限，不统一三warm/P90或改变正式样本/预算/金样。

AAVM/AA2R自举实验测试按用户裁定默认ignore，保实现/源码/夹具/期望及显式手动入口；普通VM/Rust A2R
及真实产品消费者不误关。ACE宿主测试位于ace-conformance。PLAN-901测试feature拍平：语言侧私有协议单元桥接常驻编译、仅显式ace组选择，
非ACE路径不准备/构建ACE worker；真正相关任务显式选ACE包/宿主/套件。用途标签不成为批量停用开关。

## 迁移与验证职责

888/895叶目录、逐义务合同保历史/迁移审计；不在新入口加载，不维持第二套公共执行器。tm/旧叶ID
命令明确报退役，原t/tv/tt/tb/th及tf/taa/ta/t3承接到固定组，外仓UI/Man保owner腿。一次迁移覆盖
对账证明原身份/包装check/条件/oracle去向；不要求新职责组不相交，兼容并集去重。

开发与repair只做反例/完整受影响组；独立审查后merge持冻结固定组/必要集成并集门，保有效证据复用。
周期到期规则与单实例主检出入口不变，不在每次提交附加全局门。原heavy_gate、HTTP串行和资源配置保持。
构建/缓存生命周期见[build-storage-lifecycle](build-storage-lifecycle.md)，A/B/C仍遵守原试点合同。

## 沿用的底层运行与判定约束

以下保留既有API/工具隔离和语义合同；涉及旧“module-case”的名称是现存显式API，不恢复叶调度。

Windows执行经原生Job计父子CPU/峰值、输出上限和截止杀树；HTTP族串行，原nextest资源组、
heavy gate与里程碑条件保留。发现/选择/编译/实际执行/通过分别报告，首次失败、NOT_RUN及
既存红不被重放绿覆盖。结果scope仅认证实际选面，不认证全环境/全生态。

## 门禁与旧入口迁移

计划在最终代码/验收/规范审查通过后，冻结执行实际受影响完整模块及消费者、集成与必要慢
模块并集。替代旧裸t+触面档叠跑；目录守恒用实际枚举/负控核，迁移用代表性真实入口和局部并集核。
可复用本次有效单轮计量与定向验收，不因横切runner再重复全目录。统一门仍由merge持有。

PLAN-898（2026-10-31）：tv/tt/tb/th兼容期与tf/taa/ta/t3周期别名已整体删除（用户
裁定豁免2026-11-30），旧列表/引擎/冻结目录一并退役；历史语义见归档计划888/896/898。
语言周期批量入口=主检出单实例 `cargo t all`（纯语言侧并集，ace域组all=false，
ACE显式 `cargo t ace`）；aavm默认ignored、手动 `cargo t aavm --ignored` 重放。
UI/Man保留owner腿。上次批量回归覆盖的提交之后，若新交付的计划编号为 10 的倍数，
或达成具名里程碑（如 AV 路线完成），触发一次批量回归。T3/手动/ignored条件保持。
显式全仓语言测试使用 `cargo t all`。

关联：[批量试点](batch-execution.md)、[治理守恒](governance-and-inventory.md)。

准备、发现（包括Git/Cargo元数据）和实际执行都使用有界的Windows Job；父进程退出0而后代仍在运行属于基础设施错误，记录实际PID/映像并回收整树，不能据此发布工具就绪或测试通过。临时目录相关TEMP/TMP/TMPDIR参与有效环境指纹。

TestCase在系统短临时目录运行，避免SQLite等原生后端的长输出路径限制；命令仍保留真实runtime argv。退出后先逐文件SHA256校验复制到请求的输出目录，再按目录所有权标记回收临时目录，复制/清理计入模块墙钟。`case_artifacts`直接提供可读报告与复制清单，原始报告/收据字节及其原runtime路径不改。reparse point在遍历前拒绝，不向worktree复制链接，复制失败保留原目录供排查。

原计划的历史写入范围审计绑定其实际可达实施基面和归档交付SHA，不能审查当前计划相对master的无关改动；原命名空间禁区断言保持，当前产品依赖边界继续由实时结构检查负责。

编译准备/发现可显式接受compiler-auxiliaries.json钉住的完整路径+SHA256辅助映像，但必须先实际回收Job并确认active=0；保原错误/PID/映像/回收收据。未知残留、错hash、清理未完成仍失败，实际测试负载不启用此例外。参考机MSVC遥测辅助的原签名核验和实际编译对照见Plan888验收收据。Cargo运行器的包标签不算执行配置；Cargo home与仓内env默认按生效值绑定，真实覆盖保持失效。

Windows受计量命令禁用RUSTC_WRAPPER/RUSTC_WORKSPACE_WRAPPER，保原rustc及编译选项，让编译器实际处于本Job中；不停止系统共享缓存daemon。有效环境指纹反映此策略，冷准备成本单列。

独立module-case调用使用线程局部、panic-safe恢复的私有session作用域：源码闭包fixture的fresh/restart共享本次run输出域内的store，worker仍按原session ID区分存储。普通run_suite/run_suite_selected保留显式session跨调用共享，既有闭包20次restart采样及scalar性能合同不变。真实原fixture连续两次module-case调用都必须满足原fresh miss与restart hit，普通suite的原20次restart也须通过；不修改session字面量、原样本或expected来获得绿。

慢测试沿用原资源/截止/条件并具名报告；本轮不以partition-policy或叶模块重新切分VM。进一步拆分由实际成本和职责另行决定。
既有专项验证脚本仅通过ace-cargo.ps1将声明的语义模块转换为一个conformance测试目标的原生libtest过滤并集；不发现全仓、不查询叶目录、不推消费者。每个声明模块必须有真实通过项（或显式list项）；原必需ID/minimum/oracle仍由各验证器校验，未知旧目标失败。普通生产入口不经过此过渡适配。


真实比较收据的 PID 不能单独视为进程生命期身份：同一次大集合执行中 Windows 可回收 PID。每次 Invocation 先用 create_new 原子保留 PID-sequence.claim，保留至整 trace 目录回收；仅 claim 的 AlreadyExists 分配下一序号，其余 I/O 直接失败。start/finish JSON 仍 create_new，重复事件、已有 JSON 无 claim 等情况不被吞掉；不改变 schema、原输入绑定或判定。


合并并行不改变功能反控中的原墙钟/协议预算。完整nextest配置仅对四个具名短时限反控（native生命周期的cap/阻塞stdin、collections真实漏释放及实际整前端/降低/复制退化、MIR-native rounds的liveness/caps协议故障）保留本次test pool排他，使用num-test-threads随实际-j生效；普通组继续原并行。它不隔离其他会话，失败原收据保留，定向重放不能覆盖首次红，也不扩大时限或用笼统ERROR代替原fault物证。

## ACE慢例策略元数据与只读归因（PLAN-893）

- `scripts/test-governance/ace-test-policy.json`（schema `ace-test-policy/1`）是13项原慢义务的
  **有限策略数据**：家族owner、历史888叶ID→当前原生身份（binary+完整test名+源文件）、迁移
  证据（K-01/02=896 `5d7afcf78` 迁`ac-av-probe`→ace av conformance并去`t07_`前缀）、职责组/
  formal组导航、单项重放命令与适用条件。**不参与日常发现/选择/调度**：`fixed-tests.py`正常
  运行不加载它；执行仍由固定组与原runner决定。治理测试=固定组`infra-ace-policy`
  （`scripts/tests/test_ace_test_policy.py`）：13项守恒/唯一性/迁名证据/旧叶名拒/组注册/
  formal轴（13项均处`::performance::`命名空间，T-01真实发现冻结；静态rg解析曾误判4项）。
- `scripts/test-governance/ace_cost_report.py` 是**只读**归因：输入=既有`cargo t --out`产物
  （results.json/命令meter/libtest终态/TestCase收据），不启动测试/Job/编译，不覆写旧报告；
  治理测试=固定组`infra-ace-cost-report`。两者均不建第二目录/第二runner/影响图。


## 正式性能/压力与常规组分离（PLAN-1016，2026-11-12 用户裁定）

既有 `::performance::` 是正式计量/持续规模压力的语义标签，ACE包组与ace集合均显式排除，
`ace-perf`正向选择同一命名空间，all=false；不新增另一份逐例执行目录，不删除/ignore原测试，
也不改变样本数、水位、阈值及平台条件。`--test-name`只在所选组内导航，不能从普通组绕过排除；
单项正式重放使用 `cargo t ace-perf --test-name <完整原生测试名>`。

常规组绿只证明常规选择内的正确性，不能冒充正式性能/压力通过；消费正式义务的架构证据采集
须显式运行PERF并单独记录，未执行=NOT_RUN，不能把常规entry收据改成原正式事实。
性能修改专项、里程碑或用户明确要求时运行PERF；普通Plan不隐式附加。其他目录中用途不明的慢测试
继续审查，不能按耗时一刀切。

本次核实的漏标正式负载：语义32MiB流式页、1MiB参考负载/30样本阶段与报告/周转硬门，
以及CTE的115fn/256KiB/30修订P90基准，已迁入performance，原体/规模/断言保留。
CTE常规小修订使用8fn/3修订验证相同值、居民generation与未修改函数全阶段零工作；无P90门。


### 串行稳定运行

`ace-perf`使用独立nextest profile：`.config/nextest-full.toml`中的
`[profile.ace-perf] test-threads = 1`。该profile同时用于真实发现与执行；
不同测试之间不重叠，普通组的并行设置保持。测试自身用于验证并发安全、同时存活进程树或
竞态窗口的必要并发保留，不能改串行来绕过这些断言。显式PERF与普通组组合时保持不同profile的
独立调用，驱动顺序执行。

正式串行campaign的父驱动截止独立为14400秒；普通组仍1800秒，原nextest每测试900秒警告/
1800秒终止、资源预算和失败判定不变。截止属于调用身份，配置不同的调用不合并。
这不是日常新增的长门，也不自动重试。原ignored/平台条件保留，例如512次native链接压力仍需
`cargo t ace-perf --ignored --test-name mn_incremental_store_512_revisions_gc_bounded`明确重放；
忽略项不充PASS。

全ACE源码审查另将32项漏标的资源负载/规模见证/持续修订/P90测量归入performance，包括每布局
128MiB、512修订、64/96MiB瞬态采样、load256管理预算和原规模CT需求。保留原测试体、夹具
字节及门限；为布局校验/范围拒绝和LRU/暂存释放补了单页/4KiB日常控制。
不将小输入的错误准入、固定资源边界、有限生命周期/弱引用/整数宽度回归按名字批量迁走。


选择表达式使用 `test(/(^|::)performance::/)`，同时覆盖根级 `performance::`
与嵌套 `...::performance::`。只匹配中间双冒号会漏掉native typed-entry的
`performance::typed_v10_four_state_20_samples_p90_gate`；该正式20样本门也属于ace-perf，
不再落入ace-native常规组。

## PLAN-1060 增补（2026-11-15）：ACE 普通组的预算边界

- ACE 普通职责组的完整单组调用以 **120s 验收 / 60s 目标**判定（见
  [ace-regular-test-budget.md](ace-regular-test-budget.md)）；`::performance::` 由
  `cargo t ace-perf` 独立串行运行，不进入日常/收尾门。
- 模块选择仍由 `scripts/test-groups.toml` 固定组决定，不新增发现式选择或第二目录；本计划只
  补了 `ace-a2x` 的工具声明（`tools = ["a2x"]`）。Linux 验收由 [原生专组](ace-linux-suite.md) 承接。
- 有效证据复用：driver 的 `source_state` 校验源码/工具/输入/配置身份；纯文档改动不使测量失效，
  负载窗口差异与数字一并记录。

## 显式组边界与准备/执行握手（PLAN-1098 SD-01）

固定组按用途分三层，`scripts/test-groups.toml` 是唯一登记处：

- **日常常规组**（24 个）：`ace-source-syntax-927` … `ace-rust-lowering` 加上 `ace-toolchain`。
  统一排除 `::performance::`，每组独立预算（见 [ace-regular-test-budget](ace-regular-test-budget.md)）。
- **显式组**（`all = false`，不被 `cargo t` 默认、`all`、`ace` 三个选择隐含选中）：
  `ace-toolchain`（真实 rustc/C/py 认证，见 [ace-toolchain-certification](ace-toolchain-certification.md)）、
  `ace-host-suites`（宿主原始套件重放：`tests::language_conformance::` 与
  `governance::{reuse_obligations_run_green_via_original_suites,v07_emit_not_run}`）、
  `ace-perf`（正式性能）。显式组的墙钟另计，不摊入日常 120 秒。
- **聚合组**：`ace-workspace`、`ace-facade`、`ace-adapters` 覆盖多包并集，墙钟单列。

**准备/执行分离**（`scripts/fixed-tests.py`）：

- `--prepare-only` 产出发现清单、nextest archive、工具与环境、`prepared.json`；
  `--run-prepared <manifest>` 只执行，任何身份不一致即 `PREPARATION_REQUIRED`（退出码 2）。
- nextest 固定组可用 `--prepare-only --debug-tools` 保留原用例选择。准备阶段把 release worker
  切为 debug，把 `runtime-release` 静态库切为 panic-abort 的 `runtime-dev`。原生运行库
  在准备时预热，执行时核对内容身份，缺件或失配时报 `PREPARATION_REQUIRED`。
  调用方以 `--run-prepared` 显式消费该清单。清单绑定实际 profile 和工具路径。
  debug 清单为每组提供归档并直接调用 nextest，使执行与预热采用一致的 Rust 工具链环境。
- 运行段**零 lazy build / 零下载 / 零 release 回落**：测试通过环境变量取得准备好的产物
  （`AC_AV_CASE_WORKER`、`AC_A2X_HIR_WORKER`、`ACE_TEXT_RUNTIME_LIB`、`ACE_DATA_RUNTIME_LIB`、
  `ACE_COLLECTIONS_RUNTIME_LIB`、`ACE_TRACE_RUNTIME_LIB`、`ACE_STORE_GC_BIN` 等），缺变量即具名准备错误。
- **构件 pin**：工具产物复制到 `target/test-groups/prepared/<identity>/tools/<tool>/`，
  收据、receipts 行与 env 全部绑定 pin；后续别的准备重建 `target/<profile>/<artifact>`
  不会让既有收据变成"被篡改"。
- **工具 profile**：17 个工具 = debug 11、release 3（`abi`、`a2x`、`store-gc`）、
  `runtime-release` 2（text/data）、`runtime-dev` 1（trace）。MSVC 发现探针 deadline 30s
  （并发 `cl` 探针下 10s 会误报 deadline）。
- **feature 门控**：认证用例由 `test-toolchain` feature 逐测试门控；`ace-batch` 由
  `test-case-batch` 门控；未开 feature 的组既编译不到也选不到这些身份。

## TestCase 三种视图的 prepared 绑定与计时归属（PLAN-1421 SD-01）

此前只有带 `--target` 的 TestCase 视图在准备时绑定 `case-parent`；整套（`tools=[]`）与 `--check`
视图带着空的工具集进入清单，统一 `--run-prepared` 在输出审计处以
`PREPARATION_REQUIRED: missing or ambiguous case-parent` 退出 2。

- **准备阶段**：`runner = "case"` 的每个条目（整套、`check`、`target` 三种入口）先绑定同一受验
  `case-parent`，再以该条目清单的 RUN 行经 `case_tools` 求工具；组表声明的显式依赖保留，选择只增不减。
  legacy 域视图选中 ACE 工具即在准备阶段具名拒绝。无 RUN 行的视图只绑定父工具，执行时为 `NOT_APPLICABLE`。
- **校验与重放**：`verify_prepared` 对每个 TestCase 条目要求带 suite、`case-parent` 在工具集内、
  `tool_env.AUTO_FIXED_CASE_PARENT` 等于本条目已验收据的产物路径；缺一即
  `PREPARATION_REQUIRED`（`TestCase entry without a bound case-parent` / `unbound case-parent`）。
  重放时三种视图都把自己清单里的已验条目交给执行，照原规则核选中工具是已备子集、每个工具的环境绑定
  非空，父工具绑定缺失亦拒绝。不借邻组收据、不回退 `target/debug` 默认程序、运行段不构建不下载。
  未制备入口行为不变。
- **计时归属**：`fixed_cost.summarize` 以实际执行报告行的 `execution_key`
  （`suite:摘要:case:check`）取 suite 身份，名称为 `<组>/<suite>/<case>/<check>`，模块累计按 suite；
  同名跨套件互不覆盖，同一键重复出现具名报错。跳过 `SKIP`、`NOT_RUN` 与无有效 `duration_ms` 的行，
  秒数 = `duration_ms / 1000`。缺 `suite` 字段的旧行仍按 `suite/case/check` 读取；两者皆无或
  `suite_id/case_id/check_id` 与键不符属畸形身份，具名报错，不伪造耗时。`complete` 仍取自原总门，
  子项失败不因计时而转绿。
- **Windows 具名平台排除**（2026-11-14 裁定）：Windows 上 nextest 固定组的表达式在驱动选择阶段追加
  `and not test(=<测试路径>)`（nextest 0.9.138 的精确匹配只认测试路径，不带 package/binary 前缀），排除 AV 五项与 Native 十三项 Linux 目标混合例（清单见
  `fixed-tests.WINDOWS_TARGET_EXCLUDES`）；Windows 孪生例保留，组表、生成清单与其余组不变，
  Linux/WSL 腿归专用 Linux 环境。

## 组专属资源配置的作用域与 prepared 等价（PLAN-1108 SD-01）

nextest 的 `[test-groups]` 限流只在加载了声明它的配置文件时生效，且配置里的每个 `package()`
算子必须在该工作区的包图里至少命中一个包：任一算子无匹配，nextest 对整次 `list` 报
`operator didn't match any packages` 并以 96 退出，与它是否处于 `not` 之下、是否被 `-p` 选中无关
（0.9.138 实测）。

- **共享配置的每个 `package()` 算子，对加载它的每个工作区都必须有命中成员。** AAC 四组的选择器以
  联合成员满足这一点（root 命中 `auto-lang`，ACE 命中 `ace-core`，`ase-m0` 命中自身），再减去这些
  成员，只留下各自的 conformance 包。固定组 `infra-fixed` 的
  `test_shared_nextest_config_package_operators_match_every_workspace_that_loads_it` 按各工作区自身的
  包图逐算子核对，并以修复前的选择器作负控。不得靠扩大 Cargo 包图或关闭配置检查消除无匹配错误。
- **限额由两半组成，缺一不生效**：`[test-groups].<名>.max-threads`，加一条把它绑定到目标包的
  `profile.default.overrides`。`test_aac_groups_keep_their_bounded_group_and_its_binding` 对 `ace-aac`、
  `ace-aac-host`、`ace-aac-incremental`、`ace-aac-gen1` 各核 `(4, 1)`。限额只约束组内并发，不改输入、
  断言和预算；`-j` 仍由固定组驱动拥有。
- **archive 不内嵌配置文件。** `cargo nextest archive` 只打包二进制与元数据；`list`/`run
  --archive-file` 不带 `--config-file` 时按 nextest 默认配置执行，且没有任何告警，组限流、内存分档、
  slow-timeout 全部失效（实测 3×600ms 用例：不带配置 826ms 并行，带配置 2106ms 串行）。驱动在
  prepared 的发现与运行两段都传入与普通段相同的 `--config-file`，普通、准备与 prepared 运行因此
  使用等价的有效配置。唯一的例外是 `T3_MILESTONE=1` 下的 `aavm`：普通段换用
  `.config/nextest-t3.toml`，prepared 运行仍用组声明的 `nextest-full.toml`。塔里程碑只经显式手动入口
  执行，不走 prepared 路径。
- **配置进入准备身份**：`prepared.json` 的每个 nextest 条目记录 `config_file`（相对工作区；无配置的
  组为 `null`）与 `nextest_config`（绝对路径与 SHA256）。`--run-prepared` 先核对当前文件字节，不一致
  即 `PREPARATION_REQUIRED`（`predates the nextest configuration binding`、
  `missing nextest configuration identity` 或 `nextest configuration changed since preparation`），
  退出码 2，不回落、不重建。早于该绑定的旧清单一律失效。
- **prepared 输入清单**：包装器族（`vm_file_tests` 等）的只读输入清单运行 `auto-lang` 的 lib 测试
  二进制，而 prepared 列表给出的路径位于 nextest 的临时解压目录，`list` 结束即消失。prepared 运行
  改为经 nextest 从同一已校验的 archive 运行该清单用例（`--run-ignored only -E test(=…)`），清单二进制
  本身零构建；普通路径仍直接运行列表给出的二进制。选择实际消费旧 VM、A2R 等包装器的组时，
  预备阶段声明并固定 `case-parent`；执行阶段使用其唯一有效收据、已固定路径与 SHA-256。
  缺少、重复或不匹配时，输入发现给出 `PREPARATION_REQUIRED`，无需在执行阶段补构建。
  兼容的 legacy nextest 分组保留同一次调度，工具并集仍限定在 legacy 所需范围。
- **父截止与补测（PLAN-1253 SD-02）**：保存原调用的截止、正式终态和未执行身份；
  补测从同一原归档按唯一测试身份逐项对账，单列真实结果。正式父调用保留原判决，
  失败和未收据项按具名责任继续处理。

