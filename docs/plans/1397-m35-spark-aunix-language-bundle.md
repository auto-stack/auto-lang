---
plan_id: PLAN-1397
status: executing
feature_name: M3.5 S4d · Spark 制备 x86-64 Aunix 完整语言与标准库验收包
author: [Codex]
created_at: 2026-12-19
updated_at: 2026-12-19
plan_revision: 1
supersedes_spec_components: [docs/specs/auto-test-case/ace-linux-suite.md, docs/specs/stdlib/design/linux-validation.md]
new_spec_components: []
touched_goals: []
affects: [auto-test-case, auto-av, auto-ac, auto-a2r, auto-abi, stdlib]
current_step: 0
total_steps: 12
---

# [PLAN-1397] M3.5 S4d · Spark 制备 x86-64 Aunix 完整语言与标准库验收包

## 0. 变更摘要

**Windows 原 1377 Agent 从 T-01 开始，Spark 主办 Agent 同时从 T-02 开始。** Windows 负责重建基线、独立制备对照、逐项核对和验证回退。Spark 负责唯一可编辑实施树、交叉编译、打包、部署及发起 Aunix 验证。Aunix 是两份候选共同的真实 x86-64 执行环境。两端都读 §5.1，按 §8 的依赖接力，不能把各自的局部通过当作全案通过。

## 1. 目标

1. 同一干净提交在 Windows 和 Linux ARM64 上独立制备同一批输入。保留 Windows 原有命令、测试分组、包格式和失败语义。Spark 不借用 Windows 已编译的 runner、provider、生成代码或测试程序。
2. 在同一代 Aunix 上对照 Hello、REPL、Linux 集成测试、语言三后端、标准库与外部依赖。按实际键、预期、阶段、终态和业务结果验收。记录两端冷、热、单改制备成本与目标机耗时。
3. 交付可重建的输入、可重放的命令和验证过的 Windows 回退。通过的范围才推荐 Spark 优先制备。禁止切换用户全局默认配置、替换系统程序或修改发行选择。

## 2. 架构方案

| 角色 | 运行地点 | 产物和下游 |
|---|---|---|
| 基准负责人 W | Windows x64 MSVC，原 1377 Agent | 从 1375、1377 和当前源码独立列出预期键，交输入说明与样本。对冻结候选沿用 Windows 入口，给出每包摘要、版本、成本和回退记录 |
| 实施负责人 S | DGX Spark，Linux AArch64 | 按宿主选择工具，复用公共编排、计划生成和判定逻辑。向 W 交冻结提交与可复算输入，接两端清单并组织目标机实跑 |
| 目标验证 S，W 复核 | Aunix，Linux x86-64 | 每包校验外部摘要，依次运行包内 suite。回传原始结果，W 从独立预期对账。任何差异按输入、制备、传输、目标环境、业务逐层定位 |
| 独立复审 | 按 §8 T-11 | 复核两条实际生产路径、消费者、反例及首次失败。实施者的自测和 W 的对照均不能代替独立复审 |

**前置**　1377 r5、1381、1386 已归档。1377 交 x86 语义与恢复依据，1381 交 ARM 宿主工具，1386 交 X1 工具检查。无需等待 1390/1391 的 ARM64 输出或 UI 整包。1385/1390 若正改 Native 目标与 Cargo 特性，双方先约定同一采用提交及写入权。1389 未交正式工具时可用已验 C 联调，正式交付按 §5.5 验证。

## 3. 技术栈

Python 3.11+、Cargo/Rust、Cranelift、Zig cc/ar、宿主 rust-lld、目标 GNU ELF 链接器、Aunix 的匹配 CPython 环境。宿主只运行本架构工具，目标程序只在 Aunix 执行。保持 debug/test、已有 runtime-dev 和 provider 自身 profile。脚本用参数数组调用子进程，记录实际返回码、工具版本和摘要，不从交接清单执行命令。

## 4. 需求分析与背景调查

依据 [Design 83 §§2、5.1、5.2、6](../design/83-spark-native-linux-and-arm64.md#identity)、[S4d 分派](../design/strategy/v06-m35-delivery-roadmap.md#s4d)、[仓库概览](../specs/overview.md)、[执行指南](../guides/m35-spark-execution.md)、[Linux 专组](../specs/auto-test-case/ace-linux-suite.md)与[标准库 §4](../specs/stdlib/design/linux-validation.md)。立项时 Windows 语言仓 `e1c64876b4`，Spark 语言仓 `04b8d9a46`，两端尚需对齐。实施前核共同候选，必须含 1377 最终代码 `e0b7ef36d1` 或经逐文件核验的等价变基提交。不要从缺少 r5 修复的旧 Spark 树取基准。

| 已核来源 | 现在能依赖什么 | 本案要补什么 |
|---|---|---|
| [1377 §9](archive/1377-m3-aunix-language-and-stdlib.md)、[交付报告](../reports/plan-1377.md)、[1375](archive/1375-m3-corpus-and-gen1-reconciliation.md) | 语言 23 模块、821 Case、12 批、2174 声明格，2059 PASS、0 FAIL、115 SKIP。曾失败的 67 格已修复。标准库 5 Case / 17 格。原材料已清理 | 从在库来源重建，不能索取旧临时目录或把历史 36/130 当作现行标准库分母。历史结果只用于校准 |
| [prepare_ace_linux.py](../../scripts/prepare_ace_linux.py) | `prepare` 只收 Windows，`cross_env`、`cross_gnu_env` 写 .cmd，硬编码 MSVC rust-lld.exe。`Preparation.cargo` 取唯一 Cargo artifact | 分离宿主适配。核生成端、运行时、worker、外部库、路径、环境及锁，保留公共编排 |
| [aunix_cross.py](../../scripts/aunix_cross.py) 与 [1386](archive/1386-m35-spark-cross-toolchain.md) | X1 的 GNU 目标使用 Zig `x86_64-linux-gnu.2.42`，提供工具身份、封装和 ELF/归档检查 | 语言主包 musl，GNU 动态支路沿用 `.2.38`。保留 X1 的描述文件与既有 UI 调用语义，分开证明两个目标配置 |
| [ace_linux_suite.py](../../scripts/ace_linux_suite.py) | `check_platform → admit_bundle → run_bundle`，接收 /1～/4、独立 revision 和 manifest 摘要。现有成功条件含“至少一个 PASS 且零 FAIL” | 外层还要逐键核完整覆盖、结构与结果，不能让少跑或替换 oracle 混过。兼容旧包，保留平台门禁 |
| [固定入口](../../scripts/fixed-tests.py)、[现有反控](../../scripts/tests/test_fixed_groups.py) | `ace-linux` 仅原生 Linux x86-64 显式执行，Windows 与 ARM64 可只读选择 | 复用现有 admission 和 oracle 反例。不得把 ace-linux 并入 daily、ace、all 或在 Windows/WSL 执行 Linux 测试 |

## 5. 详细设计

### 5.1 两端如何交接

**一案一主写。** 采用 `plan-1397-dev`。S 在 Spark 按指南 §1 复用 `~/autostack/.wt/lang-1397/auto-lang` 独立实施树。W 在 `D:/autostack/.wt/lang-1397/auto-lang` 使用同候选的 detached 验证树，只做基准制备和核对，无第二条实现分支。S 负责在主检出统一填写 §9、步骤和状态。W 的重建说明、输入草案和核对表只放本案材料区，需入库的通用生成逻辑、测试及正式夹具由 S 接收后实现、提交。禁止双端同时改同一文件。启动时登记两机与 Aunix 的责任人、当前 SHA 和交接渠道。原 1377 树已清理，不恢复旧树。

| 时点 | 发送方 → 接收方 | 应交内容与签收条件 | 未收到时能做什么 |
|---|---|---|---|
| H1 · T-01 | W → S | 1377 实际命令、现有工具与 VM 链接器来源、语言清单及分批算法、5 例标准库来源与预期、跳过及风险、输入摘要。S 独立生成键集合并回报首个差异 | S 做 T-02 和独立工具适配，不签覆盖率 |
| H2 · T-05 | S → W | 候选完整提交、依赖、锁、生成器版本、每批输入及摘要、Windows 原命令、探针结果。W 核干净树和 H1 预期，重建输入。先用 pilot 比较，身份一致再做全批 | W 准备旧入口与容量核查。候选对端不可达时保留待接，不擅自改用另一 HEAD |
| H3 · T-06、07 | W、S → 目标验证人 | 两份独立候选索引。每包含制备宿主、目标、schema、输入摘要、manifest 摘要、来源和耗时。先回签一对 pilot，后续按批送件、核验、回收 | 已签的一对可以先在 Aunix 跑，不能替缺失侧填结果 |
| H4 · T-08、09 | S → W → S | 每阶段原始 `result.json`、标准输出错误摘要、退出码、环境与资源、失败及重放。W 独立复算差异，回传通过范围、首差、归因和可回退版本。S 将未决项写入 §9 | 仅关闭已有证据的步骤。摘要或代际不符则保留旧记录，重新发起受影响轮次 |

W 用 `D:/autostack/plan-artifacts/plan-1397/`，S 和 Aunix 用已登记的本案映射。按仓、机器、轮次、制备方、批号分目录。用已授权的仓库交接提交，用获准的材料渠道交接清单与回执，摘要由发送端独立提供并在接收端重算。大包可由各制备机直接送入 Aunix 各自隔离目录。D0 可复用身份字段，D6 的固定组请求不承载跨机脚本或 Linux 包。临时文件、证据、密钥不入 Git。

每次记录 `plan / round / producer / revision / source_and_lock_sha256 / input_sha256 / target / batch / manifest_sha256 / stage / result_sha256 / status / receiver`。区分“已接收”和“已验证”。重试保留上一轮、失败阶段及关联 ID。变更共享输入或生成器后，更新候选并重放受影响的两侧，不能拼接不同工具或预期的结果。

### 5.2 W 重建独立基线，S 固化输入

1. 使用当前 `auto-case migration-inventory --schema-version 2 --suite crates/auto-lang/test/cases/language.suite.ad`。按 `_module_of`、`LANGUAGE_RECIPES` 与 `LANGUAGE_BACKENDS` 复核 av、ac-direct、a2r 的真实声明。以模块、Case、check 为索引，保留 recipe、源和兄弟文件摘要、预期与跳过三元组。重键先查明来源，不用覆盖写消重。未声明的组合不补成 SKIP。
2. 按 1377 §9 重建 12 批，含 `15_generics` 的 40/40/40 三组，拆批用显式 `--language-cases`，避免再次整模块入选。核分批互斥、并集、按后端小计及历史 67 格。若历史批序无法恢复，W、S 明列等价分批和逐键依据。若现行语料漂移，单列新增、删除和预期变化，交语料负责人确认后双端同版执行，禁止裁剪到旧数字。
3. 按 [SpecCase](../../crates/av/examples/ace-linux-stdlib-prep.rs) 构造独立的 `cases` 输入，逐例保留 `id/bucket/mode/source/entry/caps/backends/expect/peer` 的有效值及来源。原 1377 脚本已清理，优先用在库源码、规范与断言重建。新输入记录自己的哈希，不声称复原已删字节。遇到不可证的输入或预期，W 列缺口，S 暂停该项验收，不能反推当前输出作预期。

| 标准库 Case | 后端 | 独立观察 |
|---|---|---|
| `core_conv_972` | av、a2r、a2py | [stdlib_asm_972.rs](../../crates/av/tests/cases/stdlib_asm_972.rs) 的 `FROM_INT_MAIN`，断言 1111511 |
| `core_math_i32` | 同上 | [math.at](../../stdlib/ace/asm/math.at) 的 square(7)=49、cube(3)=27，保持 i32 自检 |
| `core_text_i32` | 同上 | 同一 `stdlib_asm_972.rs` 的 `TEXT_MAIN`，断言 83343165 |
| `core_file_ops` | 上述三端加 ac-direct | [stdlib_sys_973.rs](../../crates/av/tests/cases/stdlib_sys_973.rs) 的 `sys973_dirs_and_replace`，核目录、替换及缺父目录失败控制。源码含 NUL，可用 `rg -a` 定位 |
| `net_http_loopback` | 上述三端加 ac-direct | [httpclient.at](../../stdlib/ace/sys/httpclient.at) 的 `http_get` 与 suite 的 `_start_loopback_peer`，核真实 `http_canned`、`AUTO_TEST_PORT`、GET 和响应 |

S 将可复用的选择与基线生成逻辑置于拟新增的 `scripts/ace_linux_inputs.py`，配小型固定测试输入或纯源码夹具。将逐键比较置于拟新增的 `scripts/compare_ace_linux_results.py` 或现有同责模块。生成的分批 JSON、报告、源码副本只在材料区。W 独立检查抽样源码和预期，避免两条路径共用一个错误生成器。

### 5.3 S 先验证工具，再接实际生产者

- 保留 `scripts/prepare_ace_linux.py` 为唯一公开制备入口。Windows 不加新必填参数。拟在 Spark 明确提供 `--spark-toolchain <X1 toolchain.json>`，核宿主、Zig 实体与版本，再建立本轮专用 musl 和 GNU 环境。未知宿主、目标错配、污染配置、目录已存在、工具缺失均在消耗大构建之前给出具体原因。禁止用 `--allow-dirty` 签收、隐式切换到桌面目标或修改全局 Cargo 配置。
- 将 `cross_env`、`cross_gnu_env`、宿主 LLD 定位和工具记录按 host 拆开。保留 Windows .cmd 路径和旧工具字段。Spark 用有执行权限、参数逐个透传的 POSIX 包装器，按 `rustc -Vv` host 和 sysroot 找本机 rust-lld，传给 `AC741_RUST_LLD`。`--elf-linker` 是放入包中供 Aunix 运行的 x86-64 工具，来自已核目标环境，单独验架构、动态装载条件及摘要。两者不可互换。
- X1 的 `verify_toolchain`、`inspect_elf`、`inspect_ar_archive` 可复用。X1 的 GNU 2.42 环境不得直接套给语言包。检查 `RUSTFLAGS`、`CARGO_ENCODED_RUSTFLAGS`、CC/AR、目标 linker、缓存与 Python 配置的作用域。宿主生成器、build script、proc macro 保持 ARM64，构建产物从 Cargo JSON 取唯一目标。特别核对 provider 子项目默认 target 路径、独立锁及离线依赖，不将宿主 target 目录误作目标路径。
- 先让 Spark 本机的 `ace-linux-hello`、`ace-linux-ac-lang` 实际生成 x86-64 ELF。核 `crates/native/Cargo.toml` 与 Cranelift 的 x86 特性，缺失时与 1385/1390 协调，优先复用已交的选择入口，必要时为宿主生成器做最小显式启用。保留旧 x86 调用和 ABI。禁止以 `cfg(target_arch)` 代替请求目标，禁止顺带开放未交付的 ARM64 Native 能力。
- 新增宿主适配优先放独立模块。公共组配置、Native、X1 与 1389 的脚本各由原负责人先交写入权。无改动不要求串行。批次输出不可复用旧目录或旧 marker。失败保留命令、错误与已生成材料，缺件或索引未通过不得发布为可运行候选。

### 5.4 S 按实际产物展开

| 步骤 | 入口及产物 | 必查条件 |
|---|---|---|
| /2 基础 | `prepare`、`generate`、`expected_tests` 及 `linux_hello.at` → ABC、AC/A2R/A2C ELF、`mn-linux-av-runner`、`av-repl`、`ace-native-linux`、`linux-text.o` | `x86_64-unknown-linux-musl`，Zig `x86_64-linux-musl`。可执行、可重定位、归档成员分别核验，保留静态约束。测试程序用 `cargo test --no-run` 构建，禁止在 ARM 宿主执行 |
| /3 语言 | `_prepare_language_corpus` → auto-case 清单、宿主 a2x-worker、musl av-worker、`linux-text.o` 与 runtime-dev 的 text/collections/sched 静态库、`language-plan.json` | 检查多文件入口、兄弟模块、AC 诊断与 nonce、A2R 产物。逐件核类型、x86-64 machine、链接输入和实际运行，不用文件名判定架构 |
| /3 外部依赖 | `_prepare_foreign_providers` → `av-worker-gnu`、py、f0_text、parity1093_c 的声明产物 | GNU 动态支路为 `x86_64-unknown-linux-gnu` 加 Zig `x86_64-linux-gnu.2.38`。检查 .so、静态 .a 成员、解释器与目标符号依赖。musl 静态归档与 GNU 动态库分开查。确认传输后 GNU worker 可执行 |
| /4 标准库 | `_prepare_stdlib` → `ace-linux-stdlib-prep`、`stdlib-plan.json` 与声明文件 | 单独用 `--stdlib-spec` 制备，核汇总、17 格准备状态、产物与外部 peer。不能用仅含标准库的 /4 代替 /3 的 language 阶段 |

核 [1377 r5 的 CPython 约定](../specs/auto-test-case/ace-linux-suite.md)。针对现行 Python provider 检查 PYO3_CONFIG_FILE、目标 x86-64 CPython 3.14 SOABI、libpython、numpy 与 torch 的实际导入。沿用 VM 已有匹配环境及 `_gnu_runtime_env`，不改系统 Python。D-1129-04 冷启动首败与暖重放分别记录，不扩时限。真实缺模块、worker 崩溃、基础设施错误不得改为通过或跳过。

### 5.5 发布、对账和回退

1. 保留包内 manifest 的 revision、target、profile、lock、tools、generated、tests、commands、文件摘要和各计划摘要。平台路径、工具身份与输出二进制允许不同，分别记录，不能忽略源、预期、目标、架构或依赖漂移。对照索引放包外，不能修改清单去迎合另一侧。
2. [X0](1389-m35-spark-aunix-transfer.md) 由 1389 主办。开发联调按[已验 C](../guides/m35-spark-execution.md#dev-tunnel) 走 `ssh aunix`。正式跨机优先 B、备用 A，按实际已验能力和获准路径记收据。工具未就绪时可沿用 1377 的既有传输做对照并记录范围，不能冒签 X0 或正式默认切换。不得增改端口、账户、密钥、服务或安装路径。
3. 目标端先从外部核对目标、revision、manifest SHA-256 及包内 suite 本身的文件摘要，确认安全路径和每件内容后才启动已核的 suite。Windows 与 Spark 的同批包放同一 VM 代际下的独立目录，按批串行。先两端小包，再全量。小包及首份全量包核公共阶段，后续批次仅在公共输入与二进制、工具和测试清单一致时复用该制备方的公共结果。切换代际重核依赖和受影响阶段。
4. 以冻结的期望键集合分别对 W、S 核全量，再做 W/S 差分。逐项核源码、项目依赖、期望、实际阶段、退出语义、输出、诊断、结果和 SKIP 原因。nonce、绝对临时路径、计时只按规范归一化，先核真实性。出现未知、重复、缺失、额外、漏跑或首次失败须列明包、键、命令和归因。两边同错仍判失败。重放受影响的正常例与兄弟负例。
5. 保留已验 W 包和原命令。在隔离候选上模拟传输截断、坏摘要和发布失败，确认旧版完整，重新选择 W 包并重跑 Hello 和多文件样例，再恢复 S 包。先测磁盘容量，允许逐批传输、核验和回收可再生大件，保留未决证据与回退包至复核结束。不得覆盖当前用户版本。

**文档回填**　交付后 S 在执行指南新增 S4d 入口，写明两个 linker、平台工具、真实命令、成本、未迁路径与恢复。更新 [Design 83 §6](../design/83-spark-native-linux-and-arm64.md#delivery) 及[路线图](../design/strategy/v06-m35-delivery-roadmap.md#s4d) 的采用提交和签收范围。W 核对 Windows 入口仍有效。归档后保留在库的重建方法。

### 规范增量

拟议变更，review 按交付核定。本案不调整语言语义或扩大后端承诺。

| delta_id | add/modify/retire | target | before/after | rationale | acceptance IDs |
|---|---|---|---|---|---|
| SD-01 | modify | [docs/specs/auto-test-case/ace-linux-suite.md](../specs/auto-test-case/ace-linux-suite.md) | Windows 制备扩展到 Windows 与 Spark 双宿主，保留 x86-64 VM、/1～/4 准入和显式测试入口，记录 musl、GNU 与 X1 的边界 | 可验证地替换制备机并保留回退 | AC-02、03、04、05、06 |
| SD-02 | modify | [docs/specs/stdlib/design/linux-validation.md](../specs/stdlib/design/linux-validation.md) | §4 原材料已清，补可重复生成的五例十七格来源、命令和两宿主验证范围，保留旧历史 | 清除对已删材料目录的依赖 | AC-01、04、05 |

## 6. 测试设计

**以下均为待执行项。** 文中的数字来自 1377 r5，用于校准预期。各产物实际执行须绑定本案候选。V-01～V-10 在 work 留摘要，review 独立核关键路径和反控，merge 核冻结并集。

| ID | 输入与实际入口 | 预期与区分错误实现的检查 | 对应 |
|---|---|---|---|
| V-01 | W、S 独立读 inventory、1375 和标准库 §4 | 批次互斥并覆盖全部键。删一行、重复一行、同数换键、改一个 SKIP 理由逐一报差，不能只看总数 | AC-01 |
| V-02 | 两种宿主、两类 linker、两种 ABI，经 prepare 预检 | 正常绝对路径含空格可用。错架构 linker、宿主工具替目标、GNU 2.42 混入、缺 musl、脏树、重复输出均受控拒绝，旧目录未变 | AC-02 |
| V-03 | /2、/3 pilot 走真实生成、传送、Aunix 启动 | Hello 四端输出 `Hello, world!` 加换行，REPL 2 项，discover 与 tests 名单一致（1377 为 11）。1078、1085 分别观察 14、42，按 AV 值、AC 退出与 A2R 输出分别核查。/2 请求 language 被拒 | AC-03 |
| V-04 | 复制真包。分别篡改 manifest、revision、二进制、兄弟模块、.so 和 /4 行数 | 普通篡改由独立摘要拦住。专门测深层准入时仅对负控副本更新外层摘要，错 ELF machine、重复键、源摘要和数量漂移应在业务前拒绝。套件准入失败 exit 2，无业务输出。正本仍可运行 | AC-02、03 |
| V-05 | 两侧 /3 全批在同一 Aunix 上 `--stage language` | 核 §5.2 分母及每键结果。复查 60 个 Python 原失败格、4 个 capture、1 个 overflow、1 个 entry 共存、1 个 AV 缺入口。真实 capture 绑定 verify 和 `mn.unsupported.capture`，陷阱须 nonce 与 exit 70 匹配，入口共存返回 42。改变一条预期应 exit 1 且明确该键 FAIL | AC-04 |
| V-06 | GNU worker 真实加载和 musl 链接对照 | py、f0_text、parity1093_c 各取实际消费行。替换错误架构库、缺依赖或错误 Python 环境有明确阶段与原因，不能回退到宿主服务或计 SKIP。复原重放并记录首次红 | AC-04 |
| V-07 | 两侧 /4 `--stage stdlib` | 五例十七格逐行核，文件失败保旧与真实 HTTP peer 均可观察。改期望判 FAIL，删已声明产物拒绝，遗漏 peer 不得假绿 | AC-04 |
| V-08 | H4 两份真实回执及单变异副本 | `passed=true` 但删行、错批、错摘要、重复回执、计数矛盾、零执行、结果缺失、残留非空均不能过。核 `work_leftovers`、首败、重试及解释过的环境差异 | AC-05 |
| V-09 | 隔离交付目录下 S 正常 → 错件/中断 → W → S | 核旧包摘要与再次真实启动结果，失败候选不被标为可用。比较等量冷、热、单改、传输和运行成本。分开记录缓存、并发、峰值内存与磁盘，无法采集须标原因 | AC-05、06 |
| V-10 | 固定组、入口兼容和同版对照 | /1～/4 原有合同及平台拒绝保持。受影响工具和使用者有真实回归，独立复审抽查正、反例及最终采用提交 | AC-06、07、08 |

### 6.1 W 的首轮操作

在 Windows 验证树，先核剩余磁盘与编译窗口。`$P` 为本案本轮独立空目录，`$zig` 是 Windows Zig，`$elfLinker` 为已验 x86-64 Linux 链接器，均为绝对路径。先交 H1，待 H2 再做正式同版对照。以下只制备，禁止在 Windows 启动 Linux 产物。

T-01 先做源码和清单核查。下面的 pilot 在 H2 后用冻结候选执行，若 T-01 需要验证旧入口，可在另一轮提前制备一份探针并注明仅供调查。Windows 同时有 1385、1389、1396 的实施树，先记录本案磁盘预算与可用空间。空间不足时先交输入和差异，不清别案材料。

```powershell
$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $true
git rev-parse HEAD
git status --short
python -B scripts/fixed-tests.py ace-linux --select-only
cargo build --locked -p auto-lang --bin auto-case --target-dir target
& ./target/debug/auto-case.exe migration-inventory --schema-version 2 --suite crates/auto-lang/test/cases/language.suite.ad |
    Set-Content -Encoding utf8NoBOM -LiteralPath "$P/inventory.json"
Get-FileHash -Algorithm SHA256 -LiteralPath "$P/inventory.json"
```

T-05 收到 H2 后，核 `$REV` 为 S 发送的完整候选提交，按本轮重新设置 `$P` 和工具变量。

```powershell
$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $true
if (!$REV -or (git rev-parse HEAD) -ne $REV -or (git status --porcelain)) { throw 'wrong or dirty candidate' }
python -B scripts/prepare_ace_linux.py --out "$P/pilot" --zig $zig --elf-linker $elfLinker --language-cases av.parity.1078.baseline-value av.parity.1085.multifile-call
Get-FileHash -Algorithm SHA256 -LiteralPath "$P/pilot/manifest.json"
```

H1 按解析后的有效输入比较，保留原件并另外定义统一的 UTF-8 序列化规则，不能把平台换行误报成语料改变。全量用原 [1377 §6](archive/1377-m3-aunix-language-and-stdlib.md) 的 Windows 命令，传入本轮锁定的模块数组或显式 Case 数组与重新生成的标准库 spec。每次只用一种语言选择器，空数组即停止。检查退出码和独立 SHA-256。

### 6.2 S 的预检和制备

先按[指南 §1](../guides/m35-spark-execution.md)建本轮 `P`，使用 Bash。预设 `ZIG`、`VM_LD`、`STDLIB_SPEC` 均指向已核绝对路径。若缺少 rustup，用该工具链自己的 sysroot 逐一确认，不自动安装。以下前半段是当前入口，后半段 `--spark-toolchain` **由 T-03 实现后**才能执行。

```bash
set -euo pipefail
git rev-parse HEAD
git status --short
uname -m
rustc -Vv
rustup target list --installed
python3 -B scripts/fixed-tests.py ace-linux --select-only
python3 -B scripts/aunix_cross.py configure --zig "$ZIG" --out "$P/x1"
python3 -B scripts/aunix_cross.py verify --toolchain "$P/x1/toolchain.json" --zig "$ZIG"
file "$VM_LD"
```

```bash
set -euo pipefail
prep=(python3 -B scripts/prepare_ace_linux.py --zig "$ZIG" --elf-linker "$VM_LD" --spark-toolchain "$P/x1/toolchain.json")
"${prep[@]}" --out "$P/base"
"${prep[@]}" --out "$P/pilot" --language-cases av.parity.1078.baseline-value av.parity.1085.multifile-call
sha256sum "$P/base/manifest.json" "$P/pilot/manifest.json"
```

两端 pilot 通过后，S 按输入索引逐批以 `"${prep[@]}" --out "$P/$batch" --language-modules "${modules[@]}"` 或 `--language-cases "${cases[@]}"` 生成 /3。独立执行 `"${prep[@]}" --out "$P/stdlib" --stdlib-spec "$STDLIB_SPEC"`。检查同级 `*-preparation/commands.json`、命令退出和文件摘要，不能只看最后一行。工具缺失须回报实际主机、目标和失败命令。

### 6.3 Aunix 端

先比对外部传来的 bundle 身份、文件清单和 runner 摘要。`B` 是本轮包的绝对路径，`REV`、`SHA` 由 H3 提供，`PY` 是与本轮 provider 匹配的目标 Python 解释器。每次用新的 `RUN`，结果目录在包的同级。下例针对 pilot。/2 省去 language，/4 独立运行 stdlib，后续 /3 运行 language。批次失败保留首错，核环境与剩余批次独立性后继续其余项。

```bash
set -euo pipefail
test "$(uname -sm)" = "Linux x86_64"
test "$(sha256sum "$B/manifest.json" | cut -d' ' -f1)" = "$SHA"
for stage in hello repl discover tests language
do
  out="$(dirname "$B")/$RUN-$stage"
  "$PY" -B "$B/ace_linux_suite.py" --bundle "$B" --revision "$REV" \
    --manifest-sha256 "$SHA" --out "$out" --stage "$stage"
  test -s "$out/result.json"
done
```

**测试范围**　S 执行新增工具专测（拟 `python3 -B -m unittest discover -s scripts/tests -p 'test_spark_ace_linux.py'`），按改动核 `cargo t infra-fixed` 及 `scripts/tests/test_fixed_groups.py` 的 Linux bundle 反控。若改动 X1，补 `python3 -B scripts/test_aunix_cross.py` 和原 GNU 探针。若改 Native、AV 或共享语义，按 `scripts/test-groups.toml` 追加实际受影响固定组及真实消费者，考虑宿主特性，Windows 复验对应合法组。`ace-linux` 只在独立 x86-64 Linux 环境验，包外有同版源码时再按规范选择专组入口。禁止以只读选择代替实跑。最终冻结并集由 merge 核，周期全量、ACE 性能与 GUI 专项另排。

## 7. 验收标准

| ID | 负责阶段 | 可核验的完成条件 |
|---|---|---|
| AC-01 | work · W 提供，S 复核 | V-01 有独立来源、重建命令、两端输入身份、分母及差额，历史材料目录不存在仍能恢复输入 |
| AC-02 | work · S | V-02、04 证明宿主/两类目标及 linker 分离、锁与包身份有效，错误输入在预期阶段被拒，既有 X1 不退化 |
| AC-03 | work · S + W | V-03、04 两端真实制备并通过公共阶段和两例 pilot，合法旧包行为不变，错误架构与坏包不执行 |
| AC-04 | work · S | V-05～07 在 Aunix 两侧完整执行。无漏项、无新增无依据跳过、无未解决 FAIL。原失败和控制逐键闭合，provider 与五例 stdlib 均有真实证据 |
| AC-05 | work · W 复算 | V-08 同源同预期，逐键零未解释差异。H1～H4 均有发送及接收记录，未执行、环境阻断和真实失败分别保留 |
| AC-06 | work · W + S | V-09、10 完成退回及再次采用演练、同量成本表、受影响组与重建说明，标出正式通道和仍需原宿主的范围 |
| AC-07 | review · 独立复审 | 逐条核 AC-01～06 和 SD-01/02，抽取实际包复算、复演正反控，审遗漏、债务、告警和清理边界。具名缺口修复并更新证据后复审 |
| AC-08 | merge · S 主办 | 最终提交与生效证据可对应，冻结并集和两端签收齐全，规范与路线准确，三机材料清理有回执。只在获验范围推荐迁移 |

## 8. 执行步骤

在同一计划跟踪 T-01～12，注明 W、S 及依赖，按实际完成数更新 current_step。每步勾选前在 §9 附提交、入口、预期/实际、首次失败、修复重放、接收人和下一步。T-01 与 T-02 可立即并行，T-06 与 T-07 分机并行，T-08、09 按已签批次流水执行。

- [ ] T-01 · work · W 原 1377 Agent，独立启动。按 §5.2、6.1 从 1375、1377、SpecCase 和源码重建独立输入与成本口径，交 H1，记录无法复原项及依据。V-01，AC-01。
- [ ] T-02 · work · S，独立启动。按 §5.3、6.2 检查共同基面、X1、两个 target、两个 linker、磁盘和 Aunix 代际。用只在材料区的微型探针分别验证 ARM 宿主执行、x86 musl 静态与 GNU 动态装载，报告 x86 ISA 和 provider 缺口。V-02，AC-02。
- [ ] T-03 · work · S 接 T-02。改 `scripts/prepare_ace_linux.py` 的宿主适配并补 `scripts/tests/test_spark_ace_linux.py`。先打通 /2、实际 Hello 和错误工具早拒，W 核原命令。V-02～04，AC-02、03。
- [ ] T-04 · work · S 接 T-01、03。实现 §5.2 生成器、§5.4 的 /3、/4 与 provider 适配。核项目/诊断、库身份、GNU worker 和静态归档。W 复查五例与分批。V-01、03～07，AC-01～04。
- [ ] T-05 · work · S 主办，W 接收。接 T-04，冻结候选与输入，完成 H2。双端制备 pilot，按 §6.3 在 Aunix 运行两份，验错件与缺件拒绝，确定批量窗口。V-02～04，AC-02、03。
- [ ] T-06 · work · W 接 T-05。以同一提交和原 Windows 命令制备 12 批 /3 与独立 /4，向 S 逐批交 H3 和成本。只在 Windows 制备，目标执行归 T-08。V-05～09，AC-04～06。
- [ ] T-07 · work · S 接 T-05，与 T-06 并行。独立生成同批完整候选、复核 manifest 和产物身份，交 H3。不得复制 W 的编译产物。V-05～09，AC-04～06。
- [ ] T-08 · work · S 按 T-06、07 每对已到候选执行。依 §5.5、6.3 在 Aunix 逐批验收，记录两侧完整结果、GNU provider、公共阶段、负控与失败恢复，回传 H4。V-03～09，AC-03～06。
- [ ] T-09 · work · W 独立对账，S 维护比较器。逐批接 T-08，复核真实结果与变异副本，签逐键差异表、成本和回退。最终勾选需 T-06～08 全部完成。输入、工具或实现有误则回到责任步骤重验。V-01、05～09，AC-01、04～06。
- [ ] T-10 · work · S 接 T-09。按 §6.3 跑受影响组，W 验原入口。补执行指南、可重建样例、采用边界和未验清单。核两侧交接及 T-01～09，再交 execution_done。V-10，AC-01～06。
- [ ] T-11 · review · 独立复审，接 T-10。按 §7 复算清单、抽取跨宿主到 VM 消费的真实链路，复查首败和变异敏感性、平台排除、SD-01/02。记录冻结提交与结论。V-01～10，AC-07。
- [ ] T-12 · merge · S 接 T-11 通过，W 配合。复核最终受影响并集和双端回签，按实际范围沉淀两份规范与路线、归档并修链接。W 先交验证树及材料清理回执，S 核三机登记、工件及开发树清理，按仓库守卫办理。V-10，AC-08。

## 9. 复审记录

2026-12-19 · stage: new · PLAN-1397 r1 · outcome: pass · next: work（W T-01 ∥ S T-02）。用户已确认先制定 S4d，依据 Design 83 §§2、5、6、M3.5 S4d 和 1377 r5 交付 `e0b7ef36d1`。已静态核对计划前置、生产与消费入口、跨机交接、反控和文档引用。未执行编译、部署或产品验证。后续按实际分派启动，勿据本行勾选实现项。

### 2026-12-19 · work · r1 · T-01 / T-02 开工

- Codex 统筹 W 与 S，由 S 统一维护本主检出的 §9。核两端无在途 1397 所有者。W 在 `D:/autostack/.wt/lang-1397/auto-lang` detached `121d01eea49b2dda914640a5b44d036a1822f15c`。Spark 依 1389 §9 的迁移记录在 `~/autostack/.wt/lang-1397/auto-lang` 建唯一 `plan-1397-dev`，起点为两端均有的 `990598d3f4bfedb6543d202695719d9bd3298ea2`，含 1377 r5。Spark 主线 `c7274550f` 另有 1390 在途，未重置。两份 auto-down 均 detached `48cd962fbd4ada8bdc9411ceaf1e5cdd125aace9`。两侧 Cargo.lock 同为 `f5eecabe5c8764389f3123f00075d90bfb179ea9ad05818eb841aaf3ba2024c1`。本轮为调查，待同版冻结。
- 材料登记在 W 的 `D:/autostack/plan-artifacts/plan-1397/auto-lang/windows`、S 的 `~/autostack/plan-artifacts/plan-1397/auto-lang` 和来宾的 `~/plan-artifacts/plan-1397/auto-lang`。起始可用空间约 144 GiB、3.1 TiB、12 GiB。核过 1389 指纹，C 仅监听 Spark 回环。正式 X0 未签。既有 SSH 只读核验可达。首次跨机发送 Git 增量及计划由自动审批在启动前拒绝，待用户明确授权后再传。
- W 按 §6.1 预览 ace-linux 0.1368595s，未执行 Linux 或 WSL。曾观察到 AutoForge PID 29332 准备，复核无竞争才启动。auto-case 开发构建 exit 0，47.2790332s，有既有编译警告，inventory exit 0，5.2108449s，原始 SHA-256 `668bf7e57d6948d45bbabb3d010f76d565f8fcd8a432efdd5b1dbacc8cbf8250`。Windows rustc 1.98.0、Zig 0.15.1，宿主 rust-lld 摘要前缀 f436ddda。H1 下 `python -B stdlib_w.py` 与 `--check`（在 W 验证树以脚本绝对路径执行）分别 exit 0，0.146s、0.097s。5 例 17 格，conv/text 匹配历史源，math/file/http 为按断言重建，排序紧凑 UTF-8 加 LF 摘要 `e66358ac70f935c669dcf12abb9b85f4df9662b24054dad55628cd49b28d6d85`。
- S 为 DGX Spark、Ubuntu 24.04.3、aarch64、rustc 1.100.1、Zig 0.17.1。原环境只有宿主与 x86 GNU，在登记区 `tools/rustup` 复制工具链并只给副本补 musl，未修改默认项。§6.2 X1 configure/verify 均成功，指纹 `a605934d470ff7bd857a610c0b740f395f6de2e5f99a6e43b0cab7587f53c6c8`。Aunix 为 Linux x86_64、系统代际 `rig5byqhf47sgywip89qxqxb13adjyc5`、glibc 2.42，GNU ld.bfd 2.46 摘要 `aec89023ac8e374bdbc4127c6d531c72c0d2988d186aa40acd2eb95287c6fb60`。Python 3.14 环境按裸名加载 libpython3.14.so 首败，须按 suite 的 sysconfig 绝对路径复查。

## 10. 待澄清事项

| 情况 | 处理人与解除条件 |
|---|---|
| 双端没有共同提交，或 1377 修复未进入 Spark | S 给出可取得的同版候选，W 复核源码、依赖锁和输入一致。此前并行调查，不能签收双端等价 |
| 旧基线缺来源、实际语料变化或需调整 oracle | W 提交最小差异与历史依据，由语料/标准库负责人核定。无法证明等价时暂缓该范围，涉及缩减验收须另获确认 |
| 工具、目标库、磁盘、桌面或 VM 窗口不足 | S 协调工具/环境责任人，W 确认制备窗口，核实同代恢复后重试。不得清理他人缓存或占用其他批量窗口 |
| 必须改变公开 ABI、包 schema、既有 provider 兼容边界或发行默认 | S 列受影响生产者、消费者与回退路径，交对应 owner 和用户裁定后再实施该变更。独立步骤可继续 |
