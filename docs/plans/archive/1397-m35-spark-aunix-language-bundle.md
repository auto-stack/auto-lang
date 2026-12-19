---
plan_id: PLAN-1397
status: archived
feature_name: M3.5 S4d · Spark 制备 x86-64 Aunix 完整语言与标准库验收包
author: [Codex]
created_at: 2026-12-19
updated_at: 2026-12-19
plan_revision: 1
supersedes_spec_components: [docs/specs/auto-test-case/ace-linux-suite.md, docs/specs/stdlib/design/linux-validation.md]
new_spec_components: []
touched_goals: []
affects: [auto-test-case, auto-av, auto-ac, auto-a2r, auto-abi, stdlib]
current_step: 12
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

依据 [Design 83 §§2、5.1、5.2、6](../../design/83-spark-native-linux-and-arm64.md#identity)、[S4d 分派](../../design/strategy/v06-m35-delivery-roadmap.md#s4d)、[仓库概览](../../specs/overview.md)、[执行指南](../../guides/m35-spark-execution.md)、[Linux 专组](../../specs/auto-test-case/ace-linux-suite.md)与[标准库 §4](../../specs/stdlib/design/linux-validation.md)。立项时 Windows 语言仓 `e1c64876b4`，Spark 语言仓 `04b8d9a46`，两端尚需对齐。实施前核共同候选，必须含 1377 最终代码 `e0b7ef36d1` 或经逐文件核验的等价变基提交。不要从缺少 r5 修复的旧 Spark 树取基准。

| 已核来源 | 现在能依赖什么 | 本案要补什么 |
|---|---|---|
| [1377 §9](1377-m3-aunix-language-and-stdlib.md)、[交付报告](../../reports/plan-1377.md)、[1375](1375-m3-corpus-and-gen1-reconciliation.md) | 语言 23 模块、821 Case、12 批、2174 声明格，2059 PASS、0 FAIL、115 SKIP。曾失败的 67 格已修复。标准库 5 Case / 17 格。原材料已清理 | 从在库来源重建，不能索取旧临时目录或把历史 36/130 当作现行标准库分母。历史结果只用于校准 |
| [prepare_ace_linux.py](../../../scripts/prepare_ace_linux.py) | `prepare` 只收 Windows，`cross_env`、`cross_gnu_env` 写 .cmd，硬编码 MSVC rust-lld.exe。`Preparation.cargo` 取唯一 Cargo artifact | 分离宿主适配。核生成端、运行时、worker、外部库、路径、环境及锁，保留公共编排 |
| [aunix_cross.py](../../../scripts/aunix_cross.py) 与 [1386](1386-m35-spark-cross-toolchain.md) | X1 的 GNU 目标使用 Zig `x86_64-linux-gnu.2.42`，提供工具身份、封装和 ELF/归档检查 | 语言主包 musl，GNU 动态支路沿用 `.2.38`。保留 X1 的描述文件与既有 UI 调用语义，分开证明两个目标配置 |
| [ace_linux_suite.py](../../../scripts/ace_linux_suite.py) | `check_platform → admit_bundle → run_bundle`，接收 /1～/4、独立 revision 和 manifest 摘要。现有成功条件含“至少一个 PASS 且零 FAIL” | 外层还要逐键核完整覆盖、结构与结果，不能让少跑或替换 oracle 混过。兼容旧包，保留平台门禁 |
| [固定入口](../../../scripts/fixed-tests.py)、[现有反控](../../../scripts/tests/test_fixed_groups.py) | `ace-linux` 仅原生 Linux x86-64 显式执行，Windows 与 ARM64 可只读选择 | 复用现有 admission 和 oracle 反例。不得把 ace-linux 并入 daily、ace、all 或在 Windows/WSL 执行 Linux 测试 |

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
3. 按 [SpecCase](../../../crates/av/examples/ace-linux-stdlib-prep.rs) 构造独立的 `cases` 输入，逐例保留 `id/bucket/mode/source/entry/caps/backends/expect/peer` 的有效值及来源。原 1377 脚本已清理，优先用在库源码、规范与断言重建。新输入记录自己的哈希，不声称复原已删字节。遇到不可证的输入或预期，W 列缺口，S 暂停该项验收，不能反推当前输出作预期。

| 标准库 Case | 后端 | 独立观察 |
|---|---|---|
| `core_conv_972` | av、a2r、a2py | [stdlib_asm_972.rs](../../../crates/av/tests/cases/stdlib_asm_972.rs) 的 `FROM_INT_MAIN`，断言 1111511 |
| `core_math_i32` | 同上 | [math.at](../../../stdlib/ace/asm/math.at) 的 square(7)=49、cube(3)=27，保持 i32 自检 |
| `core_text_i32` | 同上 | 同一 `stdlib_asm_972.rs` 的 `TEXT_MAIN`，断言 83343165 |
| `core_file_ops` | 上述三端加 ac-direct | [stdlib_sys_973.rs](../../../crates/av/tests/cases/stdlib_sys_973.rs) 的 `sys973_dirs_and_replace`，核目录、替换及缺父目录失败控制。源码含 NUL，可用 `rg -a` 定位 |
| `net_http_loopback` | 上述三端加 ac-direct | [httpclient.at](../../../stdlib/ace/sys/httpclient.at) 的 `http_get` 与 suite 的 `_start_loopback_peer`，核真实 `http_canned`、`AUTO_TEST_PORT`、GET 和响应 |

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

核 [1377 r5 的 CPython 约定](../../specs/auto-test-case/ace-linux-suite.md)。针对现行 Python provider 检查 PYO3_CONFIG_FILE、目标 x86-64 CPython 3.14 SOABI、libpython、numpy 与 torch 的实际导入。沿用 VM 已有匹配环境及 `_gnu_runtime_env`，不改系统 Python。D-1129-04 冷启动首败与暖重放分别记录，不扩时限。真实缺模块、worker 崩溃、基础设施错误不得改为通过或跳过。

### 5.5 发布、对账和回退

1. 保留包内 manifest 的 revision、target、profile、lock、tools、generated、tests、commands、文件摘要和各计划摘要。平台路径、工具身份与输出二进制允许不同，分别记录，不能忽略源、预期、目标、架构或依赖漂移。对照索引放包外，不能修改清单去迎合另一侧。
2. [X0](1389-m35-spark-aunix-transfer.md) 已由 1389 交付并归档。开发联调按[已验 C](../../guides/m35-spark-execution.md#dev-tunnel) 走 `ssh aunix`。正式跨机优先 B、备用 A，按实际已验能力和获准路径记收据。若在途版本早于该工具，可沿用 1377 的既有传输做对照并记录范围，不能冒签 X0 或正式默认切换。不得增改端口、账户、密钥、服务或安装路径。
3. 目标端先从外部核对目标、revision、manifest SHA-256 及包内 suite 本身的文件摘要，确认安全路径和每件内容后才启动已核的 suite。Windows 与 Spark 的同批包放同一 VM 代际下的独立目录，按批串行。先两端小包，再全量。小包及首份全量包核公共阶段，后续批次仅在公共输入与二进制、工具和测试清单一致时复用该制备方的公共结果。切换代际重核依赖和受影响阶段。
4. 以冻结的期望键集合分别对 W、S 核全量，再做 W/S 差分。逐项核源码、项目依赖、期望、实际阶段、退出语义、输出、诊断、结果和 SKIP 原因。nonce、绝对临时路径、计时只按规范归一化，先核真实性。出现未知、重复、缺失、额外、漏跑或首次失败须列明包、键、命令和归因。两边同错仍判失败。重放受影响的正常例与兄弟负例。
5. 保留已验 W 包和原命令。在隔离候选上模拟传输截断、坏摘要和发布失败，确认旧版完整，重新选择 W 包并重跑 Hello 和多文件样例，再恢复 S 包。先测磁盘容量，允许逐批传输、核验和回收可再生大件，保留未决证据与回退包至复核结束。不得覆盖当前用户版本。

**文档回填**　交付后 S 在执行指南新增 S4d 入口，写明两个 linker、平台工具、真实命令、成本、未迁路径与恢复。更新 [Design 83 §6](../../design/83-spark-native-linux-and-arm64.md#delivery) 及[路线图](../../design/strategy/v06-m35-delivery-roadmap.md#s4d) 的采用提交和签收范围。W 核对 Windows 入口仍有效。归档后保留在库的重建方法。

### 规范增量

拟议变更，review 按交付核定。本案不调整语言语义或扩大后端承诺。

| delta_id | add/modify/retire | target | before/after | rationale | acceptance IDs |
|---|---|---|---|---|---|
| SD-01 | modify | [docs/specs/auto-test-case/ace-linux-suite.md](../../specs/auto-test-case/ace-linux-suite.md) | Windows 制备扩展到 Windows 与 Spark 双宿主，保留 x86-64 VM、/1～/4 准入和显式测试入口，记录 musl、GNU 与 X1 的边界 | 可验证地替换制备机并保留回退 | AC-02、03、04、05、06 |
| SD-02 | modify | [docs/specs/stdlib/design/linux-validation.md](../../specs/stdlib/design/linux-validation.md) | §4 原材料已清，补可重复生成的五例十七格来源、命令和两宿主验证范围，保留旧历史 | 清除对已删材料目录的依赖 | AC-01、04、05 |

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

H1 按解析后的有效输入比较，保留原件并另外定义统一的 UTF-8 序列化规则，不能把平台换行误报成语料改变。全量用原 [1377 §6](1377-m3-aunix-language-and-stdlib.md) 的 Windows 命令，传入本轮锁定的模块数组或显式 Case 数组与重新生成的标准库 spec。每次只用一种语言选择器，空数组即停止。检查退出码和独立 SHA-256。

### 6.2 S 的预检和制备

先按[指南 §1](../../guides/m35-spark-execution.md)建本轮 `P`，使用 Bash。预设 `ZIG`、`VM_LD`、`STDLIB_SPEC` 均指向已核绝对路径。若缺少 rustup，用该工具链自己的 sysroot 逐一确认，不自动安装。以下前半段是当前入口，后半段 `--spark-toolchain` **由 T-03 实现后**才能执行。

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

- [x] T-01 · work · W 原 1377 Agent，独立启动。按 §5.2、6.1 从 1375、1377、SpecCase 和源码重建独立输入与成本口径，交 H1，记录无法复原项及依据。V-01，AC-01。
- [x] T-02 · work · S，独立启动。按 §5.3、6.2 检查共同基面、X1、两个 target、两个 linker、磁盘和 Aunix 代际。用只在材料区的微型探针分别验证 ARM 宿主执行、x86 musl 静态与 GNU 动态装载，报告 x86 ISA 和 provider 缺口。V-02，AC-02。
- [x] T-03 · work · S 接 T-02。改 `scripts/prepare_ace_linux.py` 的宿主适配并补 `scripts/tests/test_spark_ace_linux.py`。先打通 /2、实际 Hello 和错误工具早拒，W 核原命令。V-02～04，AC-02、03。
- [x] T-04 · work · S 接 T-01、03。实现 §5.2 生成器、§5.4 的 /3、/4 与 provider 适配。核项目/诊断、库身份、GNU worker 和静态归档。W 复查五例与分批。V-01、03～07，AC-01～04。
- [x] T-05 · work · S 主办，W 接收。接 T-04，冻结候选与输入，完成 H2。双端制备 pilot，按 §6.3 在 Aunix 运行两份，验错件与缺件拒绝，确定批量窗口。V-02～04，AC-02、03。
- [x] T-06 · work · W 接 T-05。以同一提交和原 Windows 命令制备 12 批 /3 与独立 /4，向 S 逐批交 H3 和成本。只在 Windows 制备，目标执行归 T-08。V-05～09，AC-04～06。
- [x] T-07 · work · S 接 T-05，与 T-06 并行。独立生成同批完整候选、复核 manifest 和产物身份，交 H3。不得复制 W 的编译产物。V-05～09，AC-04～06。
- [x] T-08 · work · S 按 T-06、07 每对已到候选执行。依 §5.5、6.3 在 Aunix 逐批验收，记录两侧完整结果、GNU provider、公共阶段、负控与失败恢复，回传 H4。V-03～09，AC-03～06。
- [x] T-09 · work · W 独立对账，S 维护比较器。逐批接 T-08，复核真实结果与变异副本，签逐键差异表、成本和回退。最终勾选需 T-06～08 全部完成。输入、工具或实现有误则回到责任步骤重验。V-01、05～09，AC-01、04～06。
- [x] T-10 · work · S 接 T-09。按 §6.3 跑受影响组，W 验原入口。补执行指南、可重建样例、采用边界和未验清单。核两侧交接及 T-01～09，再交 execution_done。V-10，AC-01～06。
- [x] T-11 · review · 独立复审，接 T-10。按 §7 复算清单、抽取跨宿主到 VM 消费的真实链路，复查首败和变异敏感性、平台排除、SD-01/02。记录冻结提交与结论。V-01～10，AC-07。
- [x] T-12 · merge · S 接 T-11 通过，W 配合。复核最终受影响并集和双端回签，按实际范围沉淀两份规范与路线、归档并修链接。W 先交验证树及材料清理回执，S 核三机登记、工件及开发树清理，按仓库守卫办理。V-10，AC-08。

## 9. 复审记录

2026-12-19 · stage: new · PLAN-1397 r1 · outcome: pass · next: work（W T-01 ∥ S T-02）。用户已确认先制定 S4d，依据 Design 83 §§2、5、6、M3.5 S4d 和 1377 r5 交付 `e0b7ef36d1`。已静态核对计划前置、生产与消费入口、跨机交接、反控和文档引用。未执行编译、部署或产品验证。后续按实际分派启动，勿据本行勾选实现项。

### 2026-12-19 · work · r1 · T-01 / T-02 开工

- Codex 统筹 W 与 S，由 S 统一维护本主检出的 §9。核两端无在途 1397 所有者。W 在 `D:/autostack/.wt/lang-1397/auto-lang` detached `121d01eea49b2dda914640a5b44d036a1822f15c`。Spark 依 1389 §9 的迁移记录在 `~/autostack/.wt/lang-1397/auto-lang` 建唯一 `plan-1397-dev`，起点为两端均有的 `990598d3f4bfedb6543d202695719d9bd3298ea2`，含 1377 r5。Spark 主线 `c7274550f` 另有 1390 在途，未重置。两份 auto-down 均 detached `48cd962fbd4ada8bdc9411ceaf1e5cdd125aace9`。两侧 Cargo.lock 同为 `f5eecabe5c8764389f3123f00075d90bfb179ea9ad05818eb841aaf3ba2024c1`。本轮为调查，待同版冻结。
- 材料登记在 W 的 `D:/autostack/plan-artifacts/plan-1397/auto-lang/windows`、S 的 `~/autostack/plan-artifacts/plan-1397/auto-lang` 和来宾的 `~/plan-artifacts/plan-1397/auto-lang`。起始可用空间约 144 GiB、3.1 TiB、12 GiB。核过 1389 指纹，C 仅监听 Spark 回环。正式 X0 未签。既有 SSH 只读核验可达。首次跨机发送 Git 增量及计划由自动审批在启动前拒绝，待用户明确授权后再传。
- W 按 §6.1 预览 ace-linux 0.1368595s，未执行 Linux 或 WSL。曾观察到 AutoForge PID 29332 准备，复核无竞争才启动。auto-case 开发构建 exit 0，47.2790332s，有既有编译警告，inventory exit 0，5.2108449s，原始 SHA-256 `668bf7e57d6948d45bbabb3d010f76d565f8fcd8a432efdd5b1dbacc8cbf8250`。Windows rustc 1.98.0、Zig 0.15.1，宿主 rust-lld 摘要前缀 f436ddda。H1 下 `python -B stdlib_w.py` 与 `--check`（在 W 验证树以脚本绝对路径执行）分别 exit 0，0.146s、0.097s。5 例 17 格，conv/text 匹配历史源，math/file/http 为按断言重建，排序紧凑 UTF-8 加 LF 摘要 `e66358ac70f935c669dcf12abb9b85f4df9662b24054dad55628cd49b28d6d85`。
- S 为 DGX Spark、Ubuntu 24.04.3、aarch64、rustc 1.100.1、Zig 0.17.1。原环境只有宿主与 x86 GNU，在登记区 `tools/rustup` 复制工具链并只给副本补 musl，未修改默认项。§6.2 X1 configure/verify 均成功，指纹 `a605934d470ff7bd857a610c0b740f395f6de2e5f99a6e43b0cab7587f53c6c8`。Aunix 为 Linux x86_64、系统代际 `rig5byqhf47sgywip89qxqxb13adjyc5`、glibc 2.42，GNU ld.bfd 2.46 摘要 `aec89023ac8e374bdbc4127c6d531c72c0d2988d186aa40acd2eb95287c6fb60`。Python 3.14 环境按裸名加载 libpython3.14.so 首败，须按 suite 的 sysconfig 绝对路径复查。

### 2026-12-19 · work · V-01 重建、V-02 工具实证

1. W 在 H1 运行 `python -B <H1>/language_w.py` exit 0，0.9378115s（源读取 0.339174s，核对 0.427718s）。独立解析 47 个作者文件和 3104 检查，23 模块 821 Case 中 753 例声明了三端中的至少一端，av/ac-direct/a2r 各 753/751/670，共 2174 键。2059 RUN、115 SKIP 是声明，未计产品通过。SKIP 的 AC-SCOPE-PYTHON、D-1144-01、D-1144-C1 分别 67、36、12。历史 67 按 KNOWN-DEBT 的 D-1377-01～07 逐键取回，全部 RUN。四种单变异（删行、重复、等量替换、改 SKIP 原因）均报到键。H1 的 language-summary.json 摘要 `094bd0f507fc696f7928ab844e54d81bf08c46b8b7d7cb040955d72d7895b308`，language-batches.json 摘要 `ea988b6ca7951c2e1960cd0eb91e8bfc2ca739dfdfc9633abbaf36042938f3dc`。原泛型精确顺序未留存，等价拆分按 list-methods、record-templates、spec-methods、spec-dispatch，文件内按 ID 升序，每 40 例一组，保持 1168 批位。
2. S 在共同基面 990598d3f4 用离线锁定版 auto-case 独立生成（构建 28.689s、清单 4.139s，均 exit 0，原始 cb4773cf…）。按模块、Case、check 排序，无重复，纯键及带完整 semantic 的紧凑排序 JSON（UTF-8 无尾换行）SHA-256 分别为 `180bc7865bed175fe2f09c6d29d573612737110d7b6252061f1bbbbd3000bf30`、`2f559ee118efa3b0fa407606101f5768e8179d399598987e528564fe0c185335`，与 W 一致。待 H1 完整交接，H2 再核同一冻结提交。
3. T-02 完成。S 的 `spark/probe01` 用 rustc 和 Zig 编译只输出架构与 6×7 的样本。ARM 宿主实跑 aarch64 42。GNU 首次错带 musl 的 link-self-contained=no，rustc 拒绝，去掉该参数后正确。静态 musl 和 .2.38 GNU 动态 ELF 经 C 独立验 SHA（0948a81b…、f72c0db0…）后在 Aunix 实跑，均为 x86_64 42，stdout 哈希 08f9d812…，未执行用户程序。W 和 S 分别从 Aunix 取 GNU ld，均匹配上行全摘要。用 sysconfig.LIBDIR 与 LDLIBRARY 拼绝对路径成功加载 libpython3.14.so，CPython 3.14.7、cpython-314-x86_64-linux-gnu、numpy 2.4.4、torch 2.11.0，未修改系统 Python。S 有 pyo3 0.29.3 缓存，实际 provider 构建和加载另验。
4. T-03 初测。默认 Cranelift 只有 host-arch，显式 `-p ace-native --features cranelift-codegen/x86` 构建两个 ARM 生成器 29.476s，不动 1390 的依赖或 Native。仅传 AC741_RUST_LLD 首次 panic，Linux link_driver 还要求 ACE_LINUX_ELF_LINKER。将其指向执行宿主 rust-lld -flavor ld 的临时脚本后产出静态 x86-64 hello-ac.elf。宿主适配提交 `faf28e0b0`。runtime-dev 0.875702s，text/sched/collections 的 376/391/443 个归档成员均为 x86-64 ET_REL，三项 musl runner/REPL/worker 26.283064s，集成程序 test --no-run 32.591740s，均 exit 0。仅为制备，目标端业务待验。

### 2026-12-19 · work · H1 对账完成，开发试制

W 交 H1，S 在本会话核对独立重建值，未发送原始私有 Git 包。两端主线另已同步，直接采用两机已有 `b724004c3c145cb184e2cbba5cba70b62b3ed55f`（含 1385、1395），S 合入专树后 `811dfb93d`，W 验证树切到该共同基面。原发件要求已消除，本案后续候选和包交接仍须核授权。

| H1，W → S | 独立核对结论 |
|---|---|
| 语料与预期 | 纯键、完整语义均同上。12 批声明数 228/207/189/204/171/251/178/120/195/120/120/191，SKIP 1/0/0/0/4/14/2/1/23/0/1/69。按键排序并附整数批号的 SHA-256 两侧同为 `2fc04c738a5ab45d8916016cf7b95aede9a0075e2719cafc9d34231d0dd5605d`，67 旧失败键同为 `9b6d91e93402affc1953ad4d38a71d7295b7d0266c5dfaed30d6ae6d50dc3012`。 |
| 标准库 | S 在 `9db1cd18e` 用 `python3 -B scripts/ace_linux_inputs.py --stdlib --out "$P/stdlib.json"` 生成 5012 B，摘要与 W 的 e66358ac… 全值相等。保留缺父目录写入失败、替换失败保旧与成功替换、GET 3000ms、200/hello。 |
| 工具与命令 | 两端按 §6.1、§6.2 分别制备。S 用本案 RUSTUP_HOME，X1 仅认证 Zig 与工具身份，musl 和 GNU 分开。W 用 0.15.1，保持原 CLI。两侧客机链接器取自同代 Nix binutils-2.46/bin/ld.bfd。 |
| 成本口径 | 等量命令按空目标和缓存、同版复用、独立单输入改动分轮。分记准备、传送、准入、业务、清理和等待。另记实际并发、峰值内存、字节、退出码、首次失败。未测不推算。此次探查存在预编译和逐轮局部缓存，不计正式冷启动。 |

S 的 `8aad267c7` 宿主专测 7/7（发现 0.037424s，含清理 0.042362s），`dc7e489e6` 输入和准入 13/13（发现 0.041502s，含清理 0.661157s），`811dfb93d` 的 FixedGroups.test_linux_* 与 AceLinuxBundleAdmissionControls 20/20（含发现清理 0.362864s），`c52e4e34e` 对账 9/9（发现 0.045872s，含清理 0.083499s）。均为开发证据，新增项最大 0.4037938s。S 单独调用 _prepare_foreign_providers 耗时 51.048149s，三个 .so 和 GNU worker 均为 x86-64，py/f0_text/parity1093_c/worker 最大 GLIBC 版本依次 2.34/2.34/2.14/2.36。两个 .a 核 337、2 个成员。W 调查用制备等待 PID 27832/9544 结束后开工，不作正式 H2 证据。

### 2026-12-19 · work · T-03、T-04 制备，未签目标业务

| 生产者、修订、轮次 | 真实命令与资源 | 实际结果 |
|---|---|---|
| W b724004c3c · investigation01 | §6.1 pilot 原命令，222.871962s，先测 D 盘尚余 147316072448 B | 原入口 29 条命令均 exit 0，20 文件、11 个测试名，manifest `ae6cadcbdfa3aaf2680906efc12570900b8e362e9ddb94cafce59525d81b1e25`。独立重验全部文件及 ELF 身份 0.270357s，6/6 逐项与 H1 源、预期、兄弟吻合。只读 Windows 验包，未执行 Linux。 |
| S c52e4e34e · base01 | §6.2 /2，57.96s，315% CPU，最大 RSS 1488464 KiB | 14 文件，17 条命令均 exit 0，四端生成 ready，manifest `80a8037e07d23aee833f508e014ee9526707413f9638366ac026871ffd049b66`。 |
| S c52e4e34e · pilot01 | §6.2 /3，56.57s，302% CPU，最大 RSS 1525456 KiB | 20 文件，28 条命令均 exit 0，6/6 与独立清单一致，manifest `e84b84a3611077a40e0a544b32c826c6f576a48e51c20f0984e676c34c9208b6`。与 base01 的部分公共二进制摘要不同，不允许跨批直接复用公共结果。 |
| S c52e4e34e · stdlib01 | §6.2 /4，145.50s，743% CPU，最大 RSS 2245012 KiB | 43 文件，26 条命令均 exit 0，17 ready、0 error，manifest `0bcfd95ae903cd1e83f59a0658f47a4631134014b8504ab544cb725b97032ca1`。副本删一行且重签表层 SHA，16/17 被拒，正本复验成功。 |

**开发期修复。** 原离线生成的 py-bridge 锁选中了 target-lexicon 0.13.6，仓库锁为 0.13.5。在 `813fcdae0` 改为从工作区锁出发、用 cargo tree --offline 解析独立目录，逐包核来源，cargo build --locked，精确选 PyO3 0.29.3 缓存及 crate 校验和。W 原基线独立探针 13 条命令全零、51.914796s，三份 .so 与 GNU worker 动态依赖仅 libc 和适用的 ld-linux，最高 GLIBC 2.34。S 修复后 gnu02 15 条全零、22.990047s，两份 .a 仍为 337 和 2 成员。两端各自从工作区锁解析，py-bridge 为 `07bd640144a1bae4b84495d94c8620c3f6f3a63ee03a580202144eb71c0d1878`，f0-text 为 `869692e5232f068d892bd3f0027cd86daddc2dd48d758acda77139c67eced2d0`。新准入另核 PT_INTERP、DT_NEEDED、GLIBC 和 CPython ABI，H4 拒脏候选、错代际、错预期、伪首败及无依据复用。对账补测首次 14/15，A2R 缺省 stderr 触发 KeyError，修复后 15/15。

**候选 freeze01。** S 的 `plan-1397-dev@99a5c403cc3efd5c167f9f6b840951d075f76dfe`，相对 b724004c3c 仅 scripts 下 9 文件，git diff --check 与 git bundle verify 均通过。S 的 `spark/freeze01.bundle` SHA-256 `2130c06e3e02129e6fafa80ea3f7310739e20565c20d9885d293d748f84b59f3`，未外发。X1 复核成功。锁定 auto-case 增量构建 0.261s、inventory 4.137s，`scripts/ace_linux_inputs.py --inventory ... --against ... --out ...` 重建 2174 键零差，freeze01.inputs.json 文件摘要 `4b3424c2c192a8d06c08253b529cf5c942a65023e58e2c9570b06949368ddd6a`，input_sha256 `66a86ee39491f7d066999a76cd0b3a45a77fe5b19507a391a0c35f361b373f00`，freeze01.stdlib.json 仍为 e66358ac…。

- S 的 pilot02，50.06s、330% CPU、1450500 KiB，28 命令全零、20 文件，6 键逐项相等，manifest `7cb73ed18431c567a057c79f1b0f2fa14273c196229e8aff46d4bf8e8086b38d`。真实 CLI 将 ARM 程序、宿主 LLD 误作客机链接器、缺 X1、错 X1 ABI、重复路径、Spark 脏树放行选项、污染的 GNU linker、空选择 8 项均在准备前拒绝，exit 2。隔离副本用 admit_bundle 静态复核 manifest、revision、普通改件、重签表层后错 machine、重复行、改主源、改 lib.at 共 7 项全部拒绝，正本未变。目标 CLI 及业务反例另验。
- S 的 `cargo t infra-fixed --out .../infra01` 通过，发现和执行子命令均为 0，gate_passed=true，137 执行、0 失败、0 跳过、3 项 Windows 盘符专属排除，调用 4.206191s，驱动 4.222207s，含 Cargo 启动 4.61s，发现和清理未独立计时。没有将 ace-linux 纳入固定日常组。
- S 的四个 Python unittest 模块在同一进程合跑 40/40，发现 0.032313s，执行含清理 0.700s，总 0.732196s。单例按 unittest 名字排序，秒数含 setup 和 teardown，全部小于 10s。独立日志 `spark/union-99a5c403cc3efd5c167f9f6b840951d075f76dfe.log`。
  - test_spark_ace_linux.HostTests，0.0005258 / 0.0007068 / 0.0002316 / 0.0314148 / 0.0008202 / 0.0008804 / 0.0003422 / 0.0001210 / 0.0004250 / 0.0004077。
  - test_ace_linux_inputs.LanguageInputs，0.0000551 / 0.0002175 / 0.0002105 / 0.0002402 / 0.0003037。
  - test_ace_linux_admission.LinuxAdmission，0.0001211 / 0.0000820 / 0.0009993 / 0.4043929 / 0.0014928 / 0.2015878 / 0.0004776 / 0.0003021 / 0.0009584 / 0.0005191。
  - test_compare_ace_linux_results.LanguageObservations，0.0004647 / 0.0002399 / 0.0000860 / 0.0001117。ReceiptControls，0.0171302 / 0.0063730 / 0.0027118 / 0.0024869 / 0.0012721 / 0.0016832 / 0.0055435 / 0.0010103 / 0.0035812 / 0.0040108 / 0.0048626。

### 2026-12-19 · work · T-04 真实 provider 首败与修复

- **freeze01 失效，禁止签收。** S 同版 stdlib02，96.67s、562% CPU、2234048 KiB，26 条命令均 0，17/17 ready，manifest `bec5901c7621672729ec198b3235774f02b4ea27852594e1ca06e27b99d1dd9e`。但是 providers02（71.54s，43 条命令均 0，manifest `7045eabc4fd46f9cd430a16eaded74625b0c9debce609b5f9f6fa3a31762c198`）的 1093 rust-length-not-strlen 和 explicit-c-library 的 ac-direct 实际都为 build_error，代码 mn.foreign.platform。查明 Linux 静态制备被 Windows cfg 挡住，C 输入头为 Linux 而原例程用默认 Windows manual。保留失败包，不作为 H2。
- 已核 S 的 1390 树在 b724004c3c，未改本次两处文件，1398 没有活动树。本案只接静态准入，不改 1390 的 emit/缓存、1398 的动态分发或公共 Cargo 特性。`4da9183e1` 使 GNU Linux 宿主复用已准备的闭包校验，Linux 例程取已核头的目标和 sysv64，按原 ManualManifest 校验。Linux AC 另拒错误目标或非 .a，未在 ARM 加载目标 .so。原 Windows C 默认导入函数不变。两个宿主生成器在 Spark 离线构建 exit 0，10.135s。`619b02003` 加发布前逐行错误检查，保留声明的 A2R lowering 等诊断。42 项专测 42 通过，含发现清理 0.757650s。
- **固定组准备首败。** S 空闲后选择两个 invocation，`cargo t ace-native ace-av --prepare-only --out .../native01/prepared` exit 2，154.75s。两份 nextest 归档已生成，trace-runtime 编译成功，但 prepare_tools 只识别 ace_trace_runtime.lib，实产 libace_trace_runtime.a。后续 runtime-warm 亦固定 .lib，prepare-av-providers 非 Windows 入口显式拒绝。未执行两组，未用改名或伪件绕过。保留在 W 的同版待验项。固定入口自行构建的 abi 和 a2x 工具使用其声明的 release profile，未作为日常 debug 成本。新增 Python 专测无编译。

### 2026-12-19 · work · r1 · freeze03 待 H2

S 唯一实施树干净，`plan-1397-dev@619b02003a1c4a6ca47790bdbdf8ac9e92772d0f`，与共同基面 b724004c3c 比较，涉及 9 个脚本与测试文件、上述三个 Rust 文件。Windows 只保留 detached 验证树。已有 1385 的 Native 边界未变。增量 `spark/freeze03.bundle` 仅留 S，git bundle verify 成功，SHA-256 `a5d5086eb972c3965e826577470232d942e398d77691122211d6ec35400eaf90`，先决提交 990598d3f4 与 b724004c3c。H2 取件应先复核该摘要、唯一引用和完整 SHA，再核干净检出、auto-down 及两机工具身份。原 freeze01 不可复用。

- 用 `--language-cases` 选择 19_ffi 全部五例及 av.parity.1094.nested-python-call，providers03 95.86s，259% CPU，最大 RSS 1525504 KiB。32 文件、52 条命令。仅 #45 a2x-worker exit 2，恰为 rust-missing-capability 的 source.foreign-capability 诊断。15 声明键逐行与独立基线相同，两条原 AC build_error 均 ready，3 条预期诊断、1 条声明跳过。C 目标 x86_64-unknown-linux-gnu、sysv64。三份 .so 在隔离副本逐项变更机器号并重签文件摘要，均在准入时报错，恢复后 SHA `9dbf1b44d11b3fe1f1f2f1ddb4aa7282689a16bee8227c39695b1ecedd03a2e1` 仍通过。新门禁能按两个具体键拒绝 providers02。
- `cargo t ace-spark-av ace-spark-stdlib --prepare-only` 两个 invocation，31.74s（驱动 31.600s），`--run-prepared` 57.14s（驱动 56.374588s），gate_passed=true，AV 4/4、47.891349s，stdlib 13/13、7.921525s，无排除。两组是 ARM 宿主证据，缺失的 W 大组与 Aunix 实跑另记。`cargo t infra-fixed` 复验 gate_passed=true，137/137，另排除 3，驱动 4.052930s，命令 4.20s。上述发现与收尾未独立量时。
- `python3 -B` 运行 test_spark_ace_linux、test_ace_linux_inputs、test_ace_linux_admission、test_compare_ace_linux_results，42/42，发现 0.035043s，执行含收尾 0.696s，合计 0.730987s。最大 0.4033264s。按类内测试名排序，逐项秒数如下。
  - HostTests，0.0005391 / 0.0003461 / 0.0007391 / 0.0002318 / 0.0327636 / 0.0011715 / 0.0011370 / 0.0003736 / 0.0001104 / 0.0004272 / 0.0004017 / 0.0001482。
  - LanguageInputs，0.0000480 / 0.0002346 / 0.0002138 / 0.0001925 / 0.0003015。
  - LinuxAdmission，0.0001061 / 0.0000802 / 0.0013101 / 0.4033264 / 0.0014349 / 0.2023278 / 0.0004628 / 0.0002929 / 0.0033600 / 0.0004936。
  - LanguageObservations，0.0004447 / 0.0002383 / 0.0000808 / 0.0001002。ReceiptControls，0.0086511 / 0.0063243 / 0.0027098 / 0.0024905 / 0.0012652 / 0.0016868 / 0.0055820 / 0.0010367 / 0.0036558 / 0.0037468 / 0.0048271。
- X1 在已登记的 RUSTUP_HOME 下复验通过。auto-case 锁定增量构建 0.219s，inventory 4.124s。freeze03.inputs.json 与 H1 同语义，文件 SHA-256 `0407e035b90f069570a8a4444a5e291eaec7aaf65d73f3d2e95585467270a38b`，输入 `10ba29a73c3e48620b44dbe4d12b6b040c958205482d5ff96daf03430bce1564`，pilot 输入 `a08b8ce0a9cc7795c3ed07486015f1405d2b5da3c8cb26859237827401c7d051`。标准库文件 e66358ac… 未变。目标端需另核套件文件本身 `13b742fa359a8810a69e2751f4fb470638bf6d09b93d7fd3f5f534def3e2b711` 及所有清单条目，严禁从交接件执行任意命令。

**S 本地候选清单（开发轮，均由 619b02003 独立制备）。** §6.2 的三个命令分别使用新路径 base03、pilot03、stdlib03。逐件复算哈希、脚本身份、声明集及干净树。每包需独立实跑公共阶段，不能仅凭外观复用，当前四包公共身份不相同。

| 包 | 文件数、含清单字节 | 时间，CPU，最大 RSS KiB | manifest SHA-256 |
|---|---|---|---|
| base03 | 14，318683502 | 42.87s，363%，1468940 | `f822080550e9ad3340842da5b4b418f3f8efca5edbd3d872e0c20e13cd541b2c` |
| pilot03 | 20，489939360 | 50.45s，329%，1466252 | `82dc3206b447aaa188722f80fe864b952178622effa2cf44c8a621e0df754d22` |
| providers03 | 32，694449559 | 95.86s，259%，1525504 | `9dbf1b44d11b3fe1f1f2f1ddb4aa7282689a16bee8227c39695b1ecedd03a2e1` |
| stdlib03 | 43，393941967 | 108.93s，544%，2262404 | `97f5cb7f1e0bd7c5de3654788e00a14993174d30624e5a25479979dc5c23180f` |

base03、pilot03、stdlib03 分别 17、28、26 条命令均为 0。pilot 六格逐项核实。stdlib 的 AV/A2R/A2PY 各五格、AC 两格，17/17 ready，源、entry、caps、peer、预期均和独立 SpecDoc 相符。rustfmt 与基面逐块比较，三个受影响文件分别 33→31、12→12、4→4 处既有格式差异，无新增差异，未批改无关行。构建存在基线告警，未据此宣称无告警。

**stage: work · outcome: blocked · next: H2。** 首次自动审批拒绝由 Windows 向 Spark 发送未公开 Git 增量和计划文件，原动作未重试。两端后来已有共同基面，已用本地引用消除该次发件的需要。已询问本案三机私有材料交接授权，尚待答复。W 尚未接收本案实施提交，S 本地封包不代表 W 收件。下一步核准范围内由 W 接收 freeze03，验包、同版重建并在 W 执行 ace-native、ace-av，S 主持 Aunix 双包实跑。只有架构探针和解释器环境已在 Aunix 核实，尚未在那里执行本案的实际 Hello、REPL、集成、语言、标准库或回退。T-03/04 制备代码已提交，缺目标实跑与同版验收，暂不勾选。未进入 T-06/07 全批和 T-11/12，不作推荐切换，不清在途材料和验证树。

**2026-12-19 · H2 前外部验包演练。** 复核 W 仍未取得 619b02003，S 的工作树、freeze03.bundle 和两份输入摘要未变，Aunix 仍是同一系统代际，本案来宾目录仅 probe01。S 在材料区 `spark/admission03` 以 `python3 -I -B precheck.py <绝对包路径> <revision> <2|3|4> <manifest SHA> <suite SHA> <lock SHA> <ld SHA> <W|S>` 只做数据检查，不加载包内模块。预检脚本 SHA-256 `3eabed554178c4e493cade6ff5b7ea473b240be00a99911f25d9b257b8a60ace`。四份包按上表复算 109 个文件一致。base03、providers03、stdlib03、pilot03 分别用时 0.234217、0.405255、0.252563、0.310134s。错提交、错清单摘要、错 suite 摘要、多出未声明文件、截短 suite、截短 hello-ac.elf、截短 av-worker 七次均 exit 2，用时分别 0.027803、0.015595、0.016812、0.103113、0.100743、0.256976、0.237925s。恢复副本与复核正本均 exit 0，用时 0.281158、0.295678s。run.jsonl SHA-256 `0a9a7a2e462371ee368855824f5d2a43f96cf4e7c7b577e0ccedbfe6476c2bb6`。此为 S 单机控制，不计 Aunix 正式接收、业务实跑或 W 回退。未重试被拒绝的私有文件传输。

### 2026-12-19 · work · H2 双签，开始 H3 / H4

用户授权三机既有 SSH/SCP 做本案交接，随后明确授权 §5.5 分批回收及 T-12 清理。前述传输阻塞解除。1389 收尾后无在途 B/A owner profile，W 沿用 1377 直达，S 用 C 的 `ssh aunix`。没有改账户、服务、转发或宣称正式 X0 切换。S → W 增量 Git bundle SHA-256 `a5d5086eb972c3965e826577470232d942e398d77691122211d6ec35400eaf90`，验前置与唯一 ref 后 detached 于 `619b02003a1c4a6ca47790bdbdf8ac9e92772d0f`。W 同版独立导出，输入文件 2999092 B，SHA 和 input_id 与上节一致。stdlib SHA-256 `e66358ac70f935c669dcf12abb9b85f4df9662b24054dad55628cd49b28d6d85`。check_w 0.493s 核 821 例、2174 格、115 SKIP、89 组有兄弟文件、67 历史格、12 批，8 项变异均拦截。

W 原入口 pilot 28 命令 111.609s，清单 `e2fdef595a229554baa32adc66fac2cb01cc6ad51d3ac44e33eca38bcb719933`。base 17 命令 61.402s，清单 `efe51d93e9db40e8168c7f0d9d48d80b3da2376c4b1d7ed5ed483e2b0d5bd34d`。pilot/base 投递 W 12.869/7.021s，S 15.35/9.79s。Aunix 代际 `/nix/store/rig5byqhf47sgywip89qxqxb13adjyc5-nixos-system-nixos-26.05.19800101.dirty`。两端 /2 与 pilot 分别实跑 Hello 4、REPL 2、discover 11、tests 11 与 REPL 2，pilot 另跑 6 格，含 14/42。S /2 首轮 umask 077，elf02、05 期望 0640 实际 0600，9/11 及 REPL 2 通过。保留 r1，同包恢复常规 0022 后仅重放 tests，11/11 与 REPL 2 通过。W 复核 base-tests 和 pilot-language 报告 SHA-256 分别为 `994cf30d61ba76b7dfc87795c0fe333bb51d049a4a218e0541b371c964255a6e`、`a024815b335a958c264c570b8e095245a3a035bf9f463cc6e74a1cb45a569732`，双方 pilot 观察摘要 `6c7adea1263c85b94ff5144e4b668a9e3f8ca8782956d733550cc1f761cb1244`。

V-03/04/05/09 真包隔离反控 `vm_pilot.py --phase pilot --run-id 01` 17.506s，summary SHA-256 `19166f2080febdb4428a77ddf577d80914e3765d77d8d3c27e220df774234ef6`。/2 误请求语言、错 SHA/revision/target、二进制及兄弟篡改、重复与缺行均 exit 2。1078 错期望 exit 1，恰好一格 FAIL。截断、坏摘要和发布中断后保旧，S → W → S 各次 Hello 4 与含多文件的 pilot 6 通过。W 对真实 pilot 做 V-08，21 项单变异均拒绝，报告 `494b7ce60d62b2d06c858070a38c0f1f6ee3d2934656f32c99d213e1817c0ba7`。

首批对账发现 AC 内存读数随进程变化，另有 /4 AC 两格真实运行时跟踪，旧离线比较器报告差异。保留原始流，需复核采样约束和业务字段，暂未签全量。首次带回收的投递命令审批拒绝，分离投递与回收，获明确授权后才启用独立回收。每批先核制备方正本全件哈希、来宾清单、归档内五阶段成功及无残留，再核本机所有权、链接与活动进程，只回收已验语言副本。

### 2026-12-19 · work · S 完成 H3，来宾首败与离线修复

- T-07 全批同版制备成功，S 12 批 2125 命令，共 892.119s，100% 文件重算，包内含 manifest 10221541374 B。SCP 406.890s，含 SSH 及互斥等待的目标首轮 189.860s。独立 /4 另计。T-06 初步制备 12 批 1302.140s，2125 命令，10036083993 B，等待 /4。这里 current_step 暂按已完成任务数记，T-06/07 允许并行。
- V-06 在同代 Aunix 的独立 V06 下核 providers03 原件、试验件各 32 项，按 §6.3 用 3.14.7 启动。初跑与恢复重放 1.712/1.735s，均 14 PASS、1 既有 AC-SCOPE-PYTHON SKIP、0 FAIL、无残留。f0_text AV/AC/A2R 各 9，parity1093_c AV/AC 各 5，py AV 42。分别移除 C .so、f0_text machine 改 ARM64、py DT_NEEDED 改 libx.so.6 及用 3.13.15 验错 SOABI，均 exit 2、无业务目录、无 stdout，0.597/0.491/0.477/0.578s。原件首尾一致，峰值 62576 KiB，summary SHA-256 `4cced231ea44b279fc617dc0023104f28405394148ea02735bfbbdf931548a33`。
- S lang-12 r1 的 idx67 `py.float-args.1129.torch-lr-computed` AV 首次导入超过 execution-wall，121 PASS、1 FAIL、69 SKIP，保留结果和原件。重放命令一次将 input SHA 多录一位，在启动前拒绝，h3 只重复封存 r1。改回 H3 原值，仅重放同包完整 language，未改超时。r2 32.739s、122 PASS、69 SKIP、0 FAIL，idx67 1.612s。含两轮的 h4 SHA-256 `66fb20e23767e03981d65b3c531aae53ae54425ecf01287840224cb46bea147a`。保留 D-1129-04 的冷启动风险。
- H4 修复仅涉及离线检查，未改生产者、输入或套件。eaff251fc 按 collections-runtime 和 ac_mn 逐项核完整计数、有效页采样、峰值、增量、回收与 128 MiB 约束，仅在差分中替代四个进程读数。两例 /4 AC 严核 text-runtime 事件与分配释放、文件 old/new 读取、URL/Host/响应和 45 个动态端口数字事件。exit 73 须 nonce 和最近的消息前缀，拒绝将 EPOCH 当消息。3da0d209d 针对 lang-09 第 94 格 `av.parity.1090.typed-handle-return`，W 先 one，S 先 two，均 exit 42。按 native-scheduler-and-unwind §3 和 tasks-actors.case.ad 的 AC 约定，仅对该源、该 arm 允许两种各一行的顺序。AV 仍钉顺序。两份原始流摘要保留，归一后该批摘要 `d9ec57e0523970f6cb5ac148786c7e7de33d8e589cc82cdccb9b68f9d2df0ed3`。
- 内部预审 F1 用 pilot 真实 AV 单变异发现，先前离线工具未拒缺 console、截断标志、错误 op/worker/source_hash。b7d870065 增核协议、单文件 FNV-1a、项目源集、规范 base64、1 MiB 上限和回执 revision。collections 特例不接受 console。仅四个离线文件及测试相对 619b02003 改动，S → W `audit06.bundle` SHA-256 `420431973a8aa810c49bee0ccce37c42bfe46afb5bd40dde9e8766700ec05a7b`，W 核先决提交、唯一分支与两个脚本摘要，离线分析独立于制备树。
- V-09 等量子任务首轮 S 手工测量漏传正式命令的 `--features cranelift-codegen/x86`，35.56s 构建后发射拒绝 target-isa，未回退宿主。等待失败路径的后置任务因此未启动。全新空 target 恢复正式参数，冷/热/单改 37.199/0.277/0.271s，4 路，主构建峰值 1764060/95160/95244 KiB。仅测 Hello 宿主生成、musl runtime 对象及 AC/AV 发射，未清 OS/依赖缓存。

<a id="s4d-results"></a>

### 2026-12-19 · work · T-06～09 完成，H3/H4 双端签收

同源制备提交 `619b02003a1c4a6ca47790bdbdf8ac9e92772d0f`，独立离线分析提交 `b7d8700659eb821a22f305d0b926d65e4decc944`，基面 `b724004c3c145cb184e2cbba5cba70b62b3ed55f`。W、S 各自交接清单与原件，Aunix 串行执行每端 15 包的四个公共阶段，再分别跑 pilot 6、12 批语言和独立 /4。没有跨生产者或跨批替用结果。W 逐项核验再向 S 回签。表列每端最终计数，SHA-256 前 12 位，末阶段实耗，W 在前。pilot 不计入正式语料。

| 批 | PASS/SKIP | 输入 | 清单 W / S | 结果 W / S | 秒 W / S |
|---|---:|---|---|---|---:|
| lang-01 | 227/1 | 8cbb17de88c5 | def9a87a4561 / 94c206885b23 | ffa7108e8b46 / fd62f7f06bab | 8.722 / 7.711 |
| lang-02 | 207/0 | a3b8e0ad0ab5 | 624cd5d77e1d / 1487cb1653b3 | 7573640a582e / 011bae3f6445 | 5.477 / 4.975 |
| lang-03 | 189/0 | 725e75975a61 | d0af6688d0d2 / 1a4dd79725fa | ac756a61f3e2 / f4a95010ccf5 | 6.996 / 5.683 |
| lang-04 | 204/0 | da535d2a3b3c | a2bac934a797 / 21da0bcf7318 | 9130f66d7644 / d7db7690a2d9 | 8.739 / 8.133 |
| lang-05 | 167/4 | c93882cceef3 | 0665476a1a47 / e12fb6f03273 | 3d9227e65c85 / 47957543bb8c | 4.726 / 4.633 |
| lang-06 | 237/14 | 9cd7adae0da5 | a3ecb4e86fc6 / 3b30b6edd9b5 | 5d129bf5254a / 1f91a0cf27fb | 13.679 / 8.034 |
| lang-07 | 176/2 | b0c9ad2f7e63 | 2664373a8faa / 5c8736d108c7 | 74d2a4979c7d / b4822f672666 | 5.526 / 7.908 |
| lang-08 | 119/1 | a486bd3916e6 | acf6c555939a / 39ef3d66c815 | 8bc957157517 / 57602808e9a2 | 3.823 / 3.473 |
| lang-09 | 172/23 | 2fe0c14ec5eb | a95d6fb62e8d / 3a919150e65a | cc2a1f9de2ee / 064c20170f28 | 5.627 / 7.607 |
| lang-10 | 120/0 | c093bc8d2e9f | 7ebc0a9b323c / b57d4cce43a9 | cfd7262346ad / 7c6f1c5956bc | 3.877 / 3.978 |
| lang-11 | 119/1 | 21a6efc2b34a | f67d71ebba2c / c41b1016f48c | 40789f66fa2b / b8508191d449 | 3.977 / 4.045 |
| lang-12 | 122/69 | 3ce9bd4471a8 | 2b1a69f3368d / f538c5352e7d | e1a5f29f62ed / ff89ad808ba5 | 41.121 / 32.739 |
| stdlib | 17/0 | e66358ac70f9 | 19ab8309780f / 97f5cb7f1e0b | dfb02dc4374f / 9eb761ac31cc | 4.277 / 5.389 |

- V-05 每端 821 例、2174 声明、2059 PASS、115 既有具名 SKIP、0 未决 FAIL，分批互斥。D-1377-01～07 各 14、33、13、4、1、1、1 格闭合。包含 60 个 Python 原失败格、4 个 verify/mn.unsupported.capture、绑定 nonce 与 70 的溢出、入口共存 42 及 AV 缺入口。AV 每端实跑 py 67、f0_text 3、parity1093_c 2。各 138 个非零制备子项逐项核为 A2R 预期 130 diagnosed、8 build_error。原始流仅语言 290 处进程采样与 1 处调度顺序、标准库 1 处进程采样及 1 处另含端口差异。独立复算 1596 个 AV 请求的 store_root、211 条外部依赖和 51 个导入路径，无错位。
- 532 对 A2R ready 中 506 对 fileset 相同，另 26 对多文件及 pilot 中 1 对差在 `PackageAssemblyContext::local_av()` 将 W/S 的 sys.current、host 1/1 与 2/2 编入 input_hash 及 generated.rs 第 2 行。54/54 哈希按真实上下文复算正确，其余源码及描述字段完全相同。本批未使用宿主条件分支，不能推广到系统条件装配。
- V-07 W /4 26 命令全 0，43 件含清单 389789615 B，450.673s、3210960 KiB，清单 `19ab8309780f73c153e5c4acb0bf56b231f1dffd4d05ccd056f4289f369b89b0`。S 见 freeze03。各 17/17，文件失败保旧再替换，各 4 次真实 GET、200 OK、hello，AC 端口 W 43725、S 38779。Aunix `vm_stdlib.py --phase stdlib --run-id 01` 31.415s，两端均拒误选 language、缺行、重行、缺 peer、缺声明 ELF（exit 2）。改期望与错 HTTP 正文各 1 FAIL（exit 1），错正文实际值 12。恢复后各 17/17，原件首尾验真。
- V-08 W 从 30 个首交及两个补充归档重建索引，150 条与 Aunix 独立摘要 `669ee7b0781dc3ff8210c58f48a508cdeb348b084967c717b7958dd75c304e7b` 一致。S 的首败结果为 `98efd35df286aa6dc13832cdc2bca64733c4a6b54c2dc736399eb15dcca24922` 和 `c80959f346149e198b9c07acc80cf7bd44887f68ac6deb8bc208728e5349d73a`。原检查器保留 15 条拒绝记录，修复后全模式核 74 对、148 最终阶段全 0、无残留，报告 `812637af119e20b258e9dc440f71e1561511ac078fb616498c2db71a70806976`。真实单变异 53/53 拒绝，报告 `e49513a8c40ec0d53236934079b13d1eaa1b68240b5efdff2cc185bc5966aad5`，覆盖缺行、重键、零执行、错身份、残留、采样、HTTP、调度、诊断及 AV 截断、源哈希。
- V-09 每端 15 包、2196 命令，目标终轮 W/S 209.737/198.772s，S 首败另计 37.408s。12 批语言 W/S 制备 1302.140/892.119s、SCP 434.584/406.890s、有效轮目标含公共阶段 188.478/175.357s，S 首败另计 33.768s。制备峰值 3121064/1482028 KiB，W 为进程树 RSS 采样加总，S 用 GNU time 最大 RSS，不能直接比较。目标峰值 391732/392536 KiB。/4 传输 11.584/15.055s，缓存不同。逐批制备与交付重叠，时间按实耗相加。冷/热/单改等量命令为新 target 下 `cargo build --locked --offline -j 4 -p ace-native --example ace-linux-hello`（S 追加上述特性）、musl 文本对象和 AV/AC 发射。W 52.017/0.530/0.528s，主构建峰值 2958736/109072/107616 KiB。W/S 最终占用 2608490350/2483416026 B。输入 b29d31de6b06 → 84076b4d4c26，仅将 world! 改为 world?，热轮 ABC 不变，单改后变化。
- W 回签总表 final.json `760bface91abb880228f4a60439bc48fc326f5d4d22d3fb76b87c69cda8a416e`，批次表 `35a3d329534cefde9dfe59ba727d7a40d4b661eb74fab4a96c31bb26180f0bd5`，明细清单 `cf70e0c7106ce19a83267b40c6c65be1893d928514c66bc6a445de8c2f36ab09`。保留至复核和合入，后续按指南重建。

### 2026-12-19 · T-10 · Spark 收尾与里程碑双端交接

**stage: work · r1 · outcome: pass · next: T-11**。本轮由 Codex 1397 执行位续用 `~/autostack/.wt/lang-1397/auto-lang` 的 `plan-1397-dev`，同组 auto-down 仍为 `48cd962fbd4ada8bdc9411ceaf1e5cdd125aace9`。冻结 `c72bd56333baf67da9449982a98d93e880087f08`。从共同基面 `b724004c3c` 到双端制备 `619b02003a`，其后至 `b7d8700659` 只改离线对账及专测。合入主线 `9b8f5026f` 后新增的非文档文件仅为 X0 工具与两份配套测试文件。T-10 补指南 §10、SD-01/02。Rust、锁、语料、生产者、来宾 suite、固定组用例和工具脚本与制备轮未变。未将后续提交冒写入原清单。T-01～09 实测按上文原始轮次复用。

| 真实范围 | 准备与发现 | 运行与收尾 | 结果与整命令时间 |
|---|---|---|---|
| `python3 -B` 同进程 unittest，指定下列五个模块 | 无编译，发现 0.052061s | 执行含清理 0.735s | 46/46，0 排除。内部 0.786866s，外层 0.83s，exit 0 |
| `cargo t infra-fixed` | 准备及发现子进程 exit 0，未单计 | 执行子进程 exit 0，调用 4.611021s，清理未单计 | 137/137，含 Linux 专项 20 项与 1381 边界 3 项。另排 3 项 Windows 盘符检查，0 SKIP/FAIL，gate_passed=true，驱动 4.635097s，外层 4.78s，exit 0 |
| `ace-spark-av ace-spark-stdlib` | 复用 freeze03 prepare 31.74s | 同版已执行 4/4、13/13，无排除 | 复用 run 57.14s，子项校验有效。未重编 |
| `ace_linux_inputs.py --inventory … --against …` 与 `--stdlib --against …` | 用 619b02003 的 v2 inventory，SHA-256 `cb4773cfc7fe21b435f89a3ea9e9625bf0756b54a207ce8ddb4fc428956ffb17` | 两次 exit 0，发现与清理未分计 | 2174 键对齐，语义 2f559ee1…，0.35s。5/17 SpecDoc 与 e66358ac… 同字节，0.05s |
| 实机原始回执 `compare_ace_linux_results.py` 全模式 | 同代来宾 32 份归档均按另取 SHA-256 复核，选 29 份常规归档及 S-lang-12-h4，150 份逐阶段收据与来宾独立摘要全同，准备与收尾未单计 | 逐件验外层双流、清单和结果，按收据文件名排序重建索引，两个 r2 补前轮 SHA 和原因，均保留首败 | full 1.22s，exit 0，74 对、148 终态，0 未决差异。索引 `73e11ec4c22f280a6d2626409eeea6e0488167c201926bec933990619c283a21`，报告 `017c022a6250fd108eeb44585ea3586838a477698d8faeb8c9db8f94f07517b0`。本轮只取件复算，未在来宾重跑业务 |
| 指南、两份规范及 X1 | 专树内检查，X1 用登记的 RUSTUP_HOME | 六个新增引用、Bash 语法、内嵌 Python 编译与 `git diff --check` 正常 | 引用和语法 0.05s，X1 verify 指纹 a605934d… 通过，后两项未单计 |

本轮测试前检查进程，统一检查开始时无竞争运行，等待 0s。先用 `cargo t --list` 和 `cargo t infra-fixed ace-spark-av ace-spark-stdlib --select-only` 核三个 invocation，配置 `2f9da79214a3ce067cbb3fb9e83559b7d4288b28cecb0d87813bddc824190eba`。每日检查无新增编译。Python 3 按下列类内 `test_*` 名字排序，计时自 startTest 至 stopTest 含 setup 和 teardown，最大 0.4026948s，全低于 10s。

- test_ace_linux_admission.LinuxAdmission　0.0004506 / 0.0001161 / 0.0012627 / 0.4026948 / 0.0104926 / 0.2015501 / 0.0005183 / 0.0003522 / 0.0010301 / 0.0005219。
- test_ace_linux_inputs.LanguageInputs　0.0000559 / 0.0002346 / 0.0002176 / 0.000198 / 0.0003073。
- test_ace_linux_resources.NativeAudit　0.0000468 / 0.0020367 / 0.0070337 / 0.0001425。
- test_compare_ace_linux_results.LanguageObservations　0.0008148 / 0.0006605 / 0.000084 / 0.0001054。ReceiptControls　0.0201727 / 0.0066706 / 0.010736 / 0.0028094 / 0.0015286 / 0.0021636 / 0.0057607 / 0.0010504 / 0.0032918 / 0.0038201 / 0.0049285。
- test_spark_ace_linux.HostTests　0.0002567 / 0.0003426 / 0.0006786 / 0.0002364 / 0.0339342 / 0.0010079 / 0.0015176 / 0.0005261 / 0.0001507 / 0.000617 / 0.0006579 / 0.0002204。

**里程碑双端交接。** M3.5 / auto-lang / PLAN-1397 r1 · V-10。原入口和制备等价按上文 H2～H4 Windows 同提交独立制备 15 包、2196 命令、来宾实跑、W 独立核对和 S→W→S 回退签收，后续没有改该入口。仅覆盖上述语料和工具，保留冷启动风险、未验宿主条件装配、原发行与正式传输边界。按联合路线 r16 的集中验收规则，`1397-W1-AV` 交 1399，`1397-W2-Native` 交 1400。W 在冻结候选上检查原 provider 默认 Win64 行为和 Native，按 Windows 合法条件执行 `cargo t ace-native ace-av` 及其准备阶段，核计数、排除、恢复及旧目标拒绝。上文 ARM 准备失败不变，未收到 W 两个完整组的收据，不计作通过。OS-102 V-09 接 `1397-A-CLI`，按 §10 和本节的提交、锁、语料、工具、代际、五阶段及重放核同版复用。差异时重验受影响批次，不用 SSH 成功代替运行。T-12 必须另核 W 验证树与材料清理回执、三机清单和主线归档，本轮未执行清理。

### 2026-12-19 · stage: work · execution_done · T-10 冻结并集

- r1 生产与分析身份见上，W 保持 detached 619b02003，S `plan-1397-dev` 干净提交 b7d8700659。W 公开 CLI 直接执行指南 §10 的完整三摘要命令，3.606s 通过，原始 CLI JSON `5b4f152313b3df0104fcf2ad085da152957f1e7956645f76011535c2b19a49ef` 和独立紧凑版逐字段相等。V-07 两端反控 summary SHA-256 `5cd3620b74f627aeaa689fa78979697db937ee39ecb5759929149814d66f0628`。
- S 在 b7d8700659 以 unittest 发现 `scripts/tests/test*ace_linux*.py` 46/46，无排除，发现 0.047s、运行含清理 0.708s、总 0.755s。新增资源/诊断三项分别 0.001271/0.000639/0.000043s，调度 0.000122s，补强 AV 0.000619s，含 setup/tearDown。X1 verify exit 0。空闲窗口 `cargo t infra-fixed`，内部 gate_passed=true，137 执行，3 个 Windows 专属路径排除，调用 4.125s、驱动 4.145s、总 4.303s，发现与清理未单列。初次读取错用 summary.json，改查实际 results.json。S 的 ace-spark-av 与 ace-spark-stdlib 4+13 见前，Rust、组配置及输入未变。S 无法制备 Windows 工具的两组由 W 按同版实跑。
- W 在空闲窗口 `cargo t ace-native ace-av --prepare-only --out <R>/fixed-prep` 两个 invocation，准备 736.872s、总 737.55s。沿用原组内 ABI、A2X、store-gc 等既定 release 工具，非性能套件。prepared.json SHA-256 `d6841a5347a9e4ecdd2b8ed2f096c3a7fb7e4a2b7cb2d567482910345855329a`。选两组因触及 GNU 静态导入、Linux C 描述符和 AC 链接，未改共享语义、X1 实现或全仓分组。Windows 上 Linux/WSL 条件排除，来宾验收单列。
- W 初跑 `cargo t ace-native ace-av --run-prepared <R>/fixed-prep/prepared.json --out <R>/fixed-run` exit 1，驱动 265.871s、总 266.790s。20 并发下 native 556/556，AV 2623/2624。唯一红项 `stdlib_matrix_audit_1235::stdlib_matrix_audit_1235_v01_bare_metal_zero_os_and_size_gate`，三项功能和体积 72704/108544/75776 B 符合，每项 ≤524288，耗时 14.839s 超原 10s。等待并行 auto-ape 等任务结束，原归档按 `cargo nextest run --archive-file <R>/fixed-prep/1/archive-1.tar.zst --archive-format tar-zst --workspace-remap <WT> --config-file .config/nextest-full.toml --ignore-default-filter -E 'test(=完整用例名)' --no-tests fail --success-output immediate` 隔离重放，原断言 5.202s，三值一致，含解包 7.595s。
- W 同准备清单、同输入，仅设置进程内 `NEXTEST_TEST_THREADS=4` 并换新输出 fixed-run2，完整两组重验。总 353.266s，驱动 352.058s。native 发现 578、4.561s，执行 556/556、79.941s，20 性能过滤与 2 显式 ignore。AV 发现 2659、2.536s，执行 2624/2624、255.060s，34 性能过滤与 1 ignore。原超时项 1.005s。含解包及清理的调用分别 89.436/262.359s。两组 discovery/run 退出均为 0，child_validation.valid 均真，errors/not_run 均空，总 gate_passed=true，results.json `e60c5cd4657e0438315b7a2251c27caf775bd410fb212877880dcfe70401639c`。保留高并发计时敏感性，未改 oracle。既有编译告警留档，归档及工具日志未指向三份受改 Rust 源。未观察到测试临时解包残留。
- SD-01/02、Design 83 §6、路线 S4d 和指南 §10 增量已在登记区冻结供复审，按主线 9b8f5026f5 保留并行版本，文件名到摘要的紧凑 JSON 指纹 `57feb00801aa3a3e924adadc97a05daa359fe39a6f7bab93a2684226d4d22711`。公开命令、冷/热/单改与跨宿主边界已列。下一步独立终审，未发布、未删除回退件。

### 2026-12-19 · T-11 补记 · W 独立终审

**stage: review · review_scope: final · outcome: pass**。原主办在 Spark 复审时尚未收到 W 完整固定组，现由 `dec298cd9a` 的收据补齐。独立上下文 independent_review 复算 AC-01～07，见[正式复审](../../reviews/plan-1397.md)中的 W 补记。复核了 32 个归档、12852 个原件和 47 个区分性变异。S/W 两个索引仅两条重放原因自由文本不同，实测字段无差异。两端分别保留原摘要。两份 T-10 依据均保留，当前状态以 T-11 双端复核为准。

### 2026-12-19 · T-11 · 独立复审

**stage: review · review_scope: final · r1 · outcome: pass · next: T-12**。[正式复审](../../reviews/plan-1397.md) 单独提交 `de4921baf950a7c3ea4d3b264d0c837d6facfd72`，仅复审文档。reviewed_commit 为 `c72bd56333baf67da9449982a98d93e880087f08`。按主线计划 `9f3054cc1`，AC-01～07 及 SD-01/02 已核。原制备提交及制备与离线检查关系见 T-10。独立重算两端各 15 个原件清单、2196 命令和各阶段结果，核各 2174 个声明与 17 格标准库，业务脚本未在本轮重跑，0.16s。真实 pilot 复制隔离后逐项重签外层结果，原对照通过、10 个变异全部被拒，合计 1.18s，无排除，逐项秒数见复审。旧格式差异未扩大，Rust 警告见复审。具名 Windows 常规验收与 OS-102 交接仍有效。AC-08 和三机清理尚未完成。

### 2026-12-19 · T-12 归档时点 · 清理交接

**stage: merge · r1 · prepared / landed / canonical_verified / archived · cleanup pending**。AC-08 的冻结、合入及规范已核，清理未签，不勾 T-12。主线从 `03cbe05e63ec66ee265a0f6a137e3f95d34a56d4` 快进至 `3039b726903f1edb694403302239ccd3e485f2f4`。见[交付报告](../../reports/plan-1397.md)。未推送，未切换默认入口。

- 变基前已吸收两份计划主线簿记，`git diff dbe242838 HEAD` 为空。以 `git range-diff 9b8f5026f..de4921baf 03cbe05e6..3039b7269` 核 15/15 补丁等价。原制备 `619b02003a` 对应 `bb6556dfa782e147cdbb166f0fa4c572c6aab615`，离线对账 `b7d8700659` 对应 `901a09d0110d4518622b4e210fc96985229dfe9c`，复审冻结 `c72bd5633` 对应 `c982f456a55189b62aa84557d72c7315086eef8d`，复审文档 `de4921baf` 对应合入点。原制备到等价补丁仅多 X0 三份独立脚本及文档。两份真实清单仍按原修订解释。
- 冻结并集 `cargo t infra-fixed ace-spark-av ace-spark-stdlib --select-only` 只用于选组。首轮对账将 nextest 执行摘要直接与静态选择整对象比对未通过，原因是执行摘要不带 title 和 args。改核原始 selection、prepare 的 selection、prepared、run 及其配置和已执行子项，逐一对上 3 个 invocation，0.09s。复用 §9 实测 137 + 4 + 13 = 154 通过，3 项 Windows 原条件排除，无新增运行。冻结与实测的组、选择配置、Rust 源和依赖一致，离线分析专测按 T-10 终版结果。未执行 Windows 专组、全批或压力套件。
- 主线 SD-01 `docs/specs/auto-test-case/ace-linux-suite.md` SHA-256 `cd1bc4d1049181cabb8f3ab549cad6a81d31d3ae233aa435e70d1bc3fedfe21d`，SD-02 `docs/specs/stdlib/design/linux-validation.md` SHA-256 `688f41f6d222a9fe67ae6cd420a00cd9320c66ba728bb7f21f0d84b7db3707c1`。指南 §10 SHA-256 `4d880890cd053920394d8cc55f284e70bdd519d5fd97b4afcd0e7d14417b66ed`。复审文档 SHA-256 `bd64f3d9654f9cac53dc50c957f270d926ad40f168a05e376312ae39d0c09963`。已核主树与实施树相同。
- **HOLD-1397-T12**。W 负责 `D:/autostack/.wt/lang-1397/` 和 `D:/autostack/plan-artifacts/plan-1397/`。未取得 Windows 守卫和清理收据，未从 Spark 代签。S 按 §8 暂持本案 Aunix `~/plan-artifacts/plan-1397/`、Spark `~/autostack/plan-artifacts/plan-1397/` 与 `~/autostack/.wt/lang-1397/{auto-lang,auto-down}`。包括前述 probe01、r03、tools、spark 及 close07 回执副本。W 交树和材料清理回执后，S 复核三机路径及所有权、占用、链接、挂载、提交和恢复入口，按守卫清理，更新登记及释放量并补 T-12。归档状态保持。本轮仅盘点，未删除任何上述目录。

### 2026-12-19 · T-12 补录 · Windows 同版组摘要

归档后复核本案 Spark 收件区。取 `in/W-T10-dec298cd9a.md`（69678 B，SHA-256 `d2753f0c331262d3b6137e1eff4f1f7baa2aaafb394a2988c3409158f993f22d`）。与 `9b8f5026f` 的 r1 逐行比较，差额只含状态、计数、T-10 勾选及九行签收记录。S 的 timed06 和 infra06 与其中 S 段相符，W 段自述验证树为同版 detached `619b02003a`，该版的三个 Rust 文件、suite、测试组配置与落地主线逐字相同。另核 `handoff-s-docs.bundle`、`review-S.bundle` 单一引用分别为 `c72bd5633`、`3039b7269`，`1397-archive.pack` 的 12 个对象与本地一一对应，提交为 `cf67bbbb2`。这些归档对象是 Spark 已有交付，未导入，不作为 W 测试或清理依据。

以下为 **W 侧传入摘要**，补充 T-10 及 T-11 当时未取得的 Windows 结果。核对时本地无 `dec298cd9a` 提交，原始 Windows prepared.json、results.json 和独立发送凭据未随文传入。故只签收为摘要，W1/W2 按采用版本复核，不标为本轮 Spark 重跑或独立验证 Windows 原始数据。

- W 报告原 CLI 三摘要实跑 3.606s，通过，报告 SHA-256 `5b4f152313b3df0104fcf2ad085da152957f1e7956645f76011535c2b19a49ef`。这与本轮 S 从来宾独立重建索引和复算 150 份收据的记录分列。
- W 报告 `cargo t ace-native ace-av --prepare-only` 准备 736.872s、总 737.55s，prepared.json SHA-256 `d6841a5347a9e4ecdd2b8ed2f096c3a7fb7e4a2b7cb2d567482910345855329a`。20 路 `--run-prepared` 首跑 exit 1，驱动 265.871s、总 266.790s。Native 556/556，AV 2623/2624。唯一计时红项 `stdlib_matrix_audit_1235::stdlib_matrix_audit_1235_v01_bare_metal_zero_os_and_size_gate` 14.839s 超原 10s，三个体积 72704、108544、75776 B，均在 524288 B 内。原归档隔离重放 5.202s，含解包 7.595s。
- 同准备清单，`NEXTEST_TEST_THREADS=4` 整组重放，驱动 352.058s、总 353.266s。Native 发现 578 用时 4.561s，执行 556/556 用时 79.941s，20 项性能过滤、2 项 ignore，含解包清理 89.436s。AV 发现 2659 用时 2.536s，执行 2624/2624 用时 255.060s，34 项性能过滤、1 项 ignore，含解包清理 262.359s。原红项 1.005s。W 报告两个 child_validation 有效、errors/not_run 为空、gate_passed=true，results.json SHA-256 `e60c5cd4657e0438315b7a2251c27caf775bd410fb212877880dcfe70401639c`。Windows Linux/WSL 除外。该件未载 Windows 清理收据，HOLD-1397-T12 保持。

### 2026-12-19 · T-12 最终签收 · 三机清理完成

**stage: merge · r1 · outcome: pass · cleaned · 12/12**。AC-08 已核，HOLD-1397-T12 已解除，前述暂存和未收到凭据是分阶段历史状态。S 主线 `3039b726903f1edb694403302239ccd3e485f2f4`，归档 `cf67bbbb23`。W 以 `c8685fa3f0` 合并同一 S 落地点并保留两端 T-10 原文，`7e5e024622` 补签指南、复审与 SD-01，`404d612487` 接同一归档。两端的 12 个实施补丁 range-diff 均等价，14 份产品与测试文件和依赖身份未变。独立复核文档与身份 0.189 秒。两端互收文档补记，保留 S 的 `23dfac889` 接收记录。W 原始固定组由 W 独立复核，跨机只交验收摘要。

| 清理范围 | 件数 | 文件逻辑字节 |
|---|---:|---:|
| W `D:/autostack/plan-artifacts/plan-1397`，含 h1、r03、cost03、固定组、H4 与文档预览 | 108788 | 17849793955 |
| W `D:/autostack/.wt/lang-1397/auto-lang`，含 target | 373157 | 43883240696 |
| W 同组 auto-down | 1376 | 27489539 |
| Aunix `~/plan-artifacts/plan-1397`，含 probe01、r03、V06、失败件、回退件与原始流 | 12916 | 4622930033 |
| S `~/autostack/plan-artifacts/plan-1397`，含工具链、in、spark、cost03/04、close07 | 234205 | 30416478915 |
| S `~/autostack/.wt/lang-1397/auto-lang`，含 target | 65833 | 33415116680 |
| S 同组 auto-down | 1376 | 27489546 |

合并收尾共 797651 件、130242539364 逻辑字节。Aunix 此前另有 23 个获授权回收的已签语言副本，2431 件、19456355172 逻辑字节。硬链接按路径计数，不能当成物理空闲增量。无外部安装、发行根或第二套缓存。nextest 的临时解包路径已核无残留。W 检查活动进程，两个 detached 树及材料根逐个执行 `pwsh -NoProfile -File D:/autostack/wt-guard.ps1`，全部 clean，原生 git 移除树后复查两仓及空组。W 登记与清理回执分别为 `b1f3cdceca0105a825e15b78085918cc03adbe7ed31923c4d78fb7142bda32cd`、`73ae0fa2bd3c6f002d805fa8f8b8cbe2c5e48dbe5dd86bfb60d935b8d2ae698a`。回传尾部换行使 shell 一次退出异常，独立重读 SHA、路径和状态均正确，未重复收件。

S 核 W 回执、采用祖先、分支、归属、真实路径、挂载、进程与链接。Aunix 持来宾锁复核索引、失败件、回退和反控后移除。S 两树各经 `scripts/check-junctions.sh` 和全深扫描，零符号链接及跨范围硬链接。受保护的 systemd、PAM、SSH 进程未枚举全部句柄，另核进程名与命令行无计划路径。移除两树、合入的 plan-1397-dev 及空组，删除专属材料。S 登记中两个 hold 转 deleted，清理时摘要 `e5ed1aa30d149bf2b9a528a646c653efe5cc504630e272c89cbee78897a4a7db`。无具名材料持有。

批量回归按 f9486f370d 至交付窗口复核，1370 已有收据。1380 按其 §9 与 1396 §9 交 Windows 主检出单实例错峰，本案 1397 不新增十号或全路线里程碑。主检出另有无关 WIP，不改批量覆盖指针。后续 W1/W2 与 OS-102 按实际采用差额复核。

### 2026-12-19 · stage: work · execution_done · T-10 冻结并集

- r1 生产与分析身份见上，W 保持 detached 619b02003，S `plan-1397-dev` 干净提交 b7d8700659。W 公开 CLI 直接执行指南 §10 的完整三摘要命令，3.606s 通过，原始 CLI JSON `5b4f152313b3df0104fcf2ad085da152957f1e7956645f76011535c2b19a49ef` 和独立紧凑版逐字段相等。V-07 两端反控 summary SHA-256 `5cd3620b74f627aeaa689fa78979697db937ee39ecb5759929149814d66f0628`。
- S 在 b7d8700659 以 unittest 发现 `scripts/tests/test*ace_linux*.py` 46/46，无排除，发现 0.047s、运行含清理 0.708s、总 0.755s。新增资源/诊断三项分别 0.001271/0.000639/0.000043s，调度 0.000122s，补强 AV 0.000619s，含 setup/tearDown。X1 verify exit 0。空闲窗口 `cargo t infra-fixed`，内部 gate_passed=true，137 执行，3 个 Windows 专属路径排除，调用 4.125s、驱动 4.145s、总 4.303s，发现与清理未单列。初次读取错用 summary.json，改查实际 results.json。S 的 ace-spark-av 与 ace-spark-stdlib 4+13 见前，Rust、组配置及输入未变。S 无法制备 Windows 工具的两组由 W 按同版实跑。
- W 在空闲窗口 `cargo t ace-native ace-av --prepare-only --out <R>/fixed-prep` 两个 invocation，准备 736.872s、总 737.55s。沿用原组内 ABI、A2X、store-gc 等既定 release 工具，非性能套件。prepared.json SHA-256 `d6841a5347a9e4ecdd2b8ed2f096c3a7fb7e4a2b7cb2d567482910345855329a`。选两组因触及 GNU 静态导入、Linux C 描述符和 AC 链接，未改共享语义、X1 实现或全仓分组。Windows 上 Linux/WSL 条件排除，来宾验收单列。
- W 初跑 `cargo t ace-native ace-av --run-prepared <R>/fixed-prep/prepared.json --out <R>/fixed-run` exit 1，驱动 265.871s、总 266.790s。20 并发下 native 556/556，AV 2623/2624。唯一红项 `stdlib_matrix_audit_1235::stdlib_matrix_audit_1235_v01_bare_metal_zero_os_and_size_gate`，三项功能和体积 72704/108544/75776 B 符合，每项 ≤524288，耗时 14.839s 超原 10s。等待并行 auto-ape 等任务结束，原归档按 `cargo nextest run --archive-file <R>/fixed-prep/1/archive-1.tar.zst --archive-format tar-zst --workspace-remap <WT> --config-file .config/nextest-full.toml --ignore-default-filter -E 'test(=完整用例名)' --no-tests fail --success-output immediate` 隔离重放，原断言 5.202s，三值一致，含解包 7.595s。
- W 同准备清单、同输入，仅设置进程内 `NEXTEST_TEST_THREADS=4` 并换新输出 fixed-run2，完整两组重验。总 353.266s，驱动 352.058s。native 发现 578、4.561s，执行 556/556、79.941s，20 性能过滤与 2 显式 ignore。AV 发现 2659、2.536s，执行 2624/2624、255.060s，34 性能过滤与 1 ignore。原超时项 1.005s。含解包及清理的调用分别 89.436/262.359s。两组 discovery/run 退出均为 0，child_validation.valid 均真，errors/not_run 均空，总 gate_passed=true，results.json `e60c5cd4657e0438315b7a2251c27caf775bd410fb212877880dcfe70401639c`。保留高并发计时敏感性，未改 oracle。既有编译告警留档，归档及工具日志未指向三份受改 Rust 源。未观察到测试临时解包残留。
- SD-01/02、Design 83 §6、路线 S4d 和指南 §10 增量已在登记区冻结供复审，按主线 9b8f5026f5 保留并行版本，文件名到摘要的紧凑 JSON 指纹 `57feb00801aa3a3e924adadc97a05daa359fe39a6f7bab93a2684226d4d22711`。公开命令、冷/热/单改与跨宿主边界已列。下一步独立终审，未发布、未删除回退件。

### 2026-12-19 · T-11 补记 · W 独立终审

**stage: review · review_scope: final · outcome: pass**。原主办在 Spark 复审时尚未收到 W 完整固定组，现由 `dec298cd9a` 的收据补齐。独立上下文 independent_review 复算 AC-01～07，见[正式复审](../reviews/plan-1397.md)中的 W 补记。复核了 32 个归档、12852 个原件和 47 个区分性变异。S/W 两个索引仅两条重放原因自由文本不同，实测字段无差异。两端分别保留原摘要。两份 T-10 依据均保留，当前状态以 T-11 双端复核为准。

## 10. 待澄清事项

| 情况 | 处理人与解除条件 |
|---|---|
| 双端没有共同提交，或 1377 修复未进入 Spark | S 给出可取得的同版候选，W 复核源码、依赖锁和输入一致。此前并行调查，不能签收双端等价 |
| 旧基线缺来源、实际语料变化或需调整 oracle | W 提交最小差异与历史依据，由语料/标准库负责人核定。无法证明等价时暂缓该范围，涉及缩减验收须另获确认 |
| 工具、目标库、磁盘、桌面或 VM 窗口不足 | S 协调工具/环境责任人，W 确认制备窗口，核实同代恢复后重试。不得清理他人缓存或占用其他批量窗口 |
| 必须改变公开 ABI、包 schema、既有 provider 兼容边界或发行默认 | S 列受影响生产者、消费者与回退路径，交对应 owner 和用户裁定后再实施该变更。独立步骤可继续 |
