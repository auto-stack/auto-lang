---
plan_id: PLAN-1526
status: archived
feature_name: m85-windows-station-c-repair-and-revalidation
author: [Codex]
created_at: 2026-12-28
updated_at: 2026-12-30
plan_revision: 1
priority: P0
milestone: v0.6-M8.5
depends_on: [PLAN-1524]
supersedes_spec_components: []
new_spec_components: []
touched_goals: []
affects: [auto-ac/aac-service-boundary, auto-ac/aac-certification, auto-ac/aac-source-frontend]
current_step: 9
total_steps: 9
---

# [PLAN-1526] M8.5 Station C · Windows x64 适配、复验与 Aunix 交接

## 0. 变更摘要

承接 [PLAN-1524](archive/1524-m85-cde-windows-handoff-kit-and-station-e-cutover-rehearsal.md) 的 Windows 实测。Phase C.1 已在旧候选上完成首轮验证，C-02 通过，其余 10 项前置检查有缺口，C-12 拒绝签发。本案负责 Phase C.2 的修复和 Phase C.3 的同版复验。保留 1524 的历史、首轮失败收据和原验收分母。

## 1. 目标

让真实 Windows x64 用户在无开发目录依赖的环境中显式启用 AACE，完成自举、SDK、前端、FFI、IDE、桌面及升级回退验证。交付可由 VMware Aunix x64 领取的同版 Linux AMD64 制备清单和应用组合。C 通过后立即通知用户开启虚拟机。D 站来宾实跑和 E 站四站双轨联合签收由各站另行签收。

> **2026-12-29 用户裁定**：本案与 D 站保持双轨验证口径不变（`RACE` 默认、显式 `--ace-impl=auto` 对照）；下游 Station E 调整为**四站双轨联合签收（`v0.6-M8.5`）并保留 RACE 默认与 5 份盘上手写语法源码**。正式默认切换与 RACE 物理退役后置至 M9+（库级、`AA2R` 与真实应用齐平后）或 v0.6 最终收官里程碑。

## 2. 架构方案

沿用 [Design 78 §5](../design/78-v06-aace-and-product-architecture.md#cutover) 与 [M8.5 路线图 §3](../design/strategy/v06-m85-delivery-roadmap.md#station-cd)。生产默认 RACE，显式 `--ace-impl=auto` 或 `AUTO_ACE_IMPL=auto` 选择 AACE；按 2026-12-29 裁定，M8.5 收官保持双轨并行，不删 RACE 与五份手写语法文件。保持五份手写语法文件、原有协议身份、缓存隔离与错误拒绝行为。区分 Windows 宿主 PE、Linux AMD64 客体 ELF 和 Spark ARM64 工具。实现复用现有编译、加载、校验链，禁止通过改写目标字段、放宽校验或静默回退取得成功。

## 3. 技术栈

Spark 主检出 master 只负责本案取号与计划簿记。Windows x64 在 `D:/autostack/.wt/lang-1526/auto-lang` 的 `plan-1526-dev` 上实施，按需在组内检出同版依赖，禁止链接。工具为 MSVC、Rust x86_64-pc-windows-msvc、Python 3、PowerShell、离线 Cargo。开工时登记 `P=D:/autostack/plan-artifacts/plan-1526`，临时文件、日志和安装副本都在 P 下。跨仓产品改动由对应仓独立立项，记录实际交付提交。

## 4. 需求分析与背景调查

[总览](../specs/overview.md)中的多目标语言和 UI 共用宿主能力。按 [服务边界](../specs/auto-ac/aac-service-boundary.md)、[自举认证](../specs/auto-ac/aac-certification.md)、[源码前端](../specs/auto-ac/aac-source-frontend.md) 和 [Windows 手册 §3](../guides/m85-windows-intake-and-runbook.md) 追踪产品入口到最终消费者。

- 首轮使用 auto-lang `4c57dffa3673c3cc6d1f7c06486ea8c99c7fd8a9`、auto-parser `d167ed8917f17a4be2f564573f60f3f341b82021`、auto-ui `05c8068f511bc04f9109745adcf9a6f2451b6116`。Spark 交接清单 SHA-256 为 `4ee156e572e189b377525828d3931397da83cbebba5bacb5af48176ef80e260a`。新案取号基面为 `adf2edb0dba99df1e6e6f723311c145d5786463b`。先复现并做差异核对，禁止把旧候选结果直接转签。
- 六组样例五路径返回值一致，PE 和同架构 ELF 拒控通过。尚无可安装的 Windows SDK。以更改目标字段的清单作负控，6 个项目显式选择 auto 时均在准入处收到 `aace.sdk/wrong-target`，未调用 AACE。Win64 生成的旧 Gen1 清单阻断 Gen2，checked_events 为 0/12。Python 顶层导入 resource、恢复工具依赖 /proc、自举栈和长路径、打包及安装脚本参数均有平台缺口。
- M4 去重后 137 过、18 失败、3 原条件忽略，另有 native 驱动缺少 app.semantic_frontend。Parser 在仓外补齐锁文件并用原生宿主包装后达到 40/40，零种子恢复版仍失败。方言插件组 1/8。Win64 宽标量与结构体组 4/6。session_restore.rs 第 476 行对应用例 20/20，第 944 行单例 10/10 复现 OS 32。原始错误、预制缺失、缓存重跑与仓外诊断必须分列。
- LSP 12/12、AGE 61/61。M5 会话拒绝子目录，UI-290 因缺生成身份 0/3，窗口稳定帧对照依赖仓外脚本。只完成了六组代表样例和静态 aav 共 13 个 AMD64 ELF 的静态检查，尚缺正式 x64 SDK 和产品交接。
- PLAN-1520～1522 属 Spark 性能研究线。与 1521 共用 Bridge、gen-next 或 CLI 时按实际合入顺序核对接口，不引入实验父件、缓存或指标。已归档的 [1525](archive/1525-ace-three-gen-preparation-recovery.md) 可核对制备流程，Windows 三代仍须实测。

## 5. 详细设计

### Phase C.2 · 修复

1. 以 `scripts/m85_cd_windows_handoff.py` 为交接入口，按实际平台加载系统依赖。对照源码修订手册中无效的测试目标、参数和未实现的命令。所有平台拒控都需命中目标校验，参数解析失败不能充当负控。
2. 从 `tests/aac-gen1/src/lib.rs` 的制备和读取两端统一 Windows 的模式、产物和源码身份。保留旧格式拒绝。检查恢复后的解析器参数、长路径和栈储备，在构建源头保证可用。逐条检验上一版 ACE、零 Auto 的 AA2R 快照和冻结 RACE 三路恢复。
3. 由 `scripts/m8_sdk_package.py` 产出真实 Windows 包，经 `crates/auto-host-runtime/src/aace_cli.rs` 和 `crates/auto-lang-ace-host/examples/m8-aace-cli.rs` 消费。校验宿主、目标、文件内容和依赖闭包，保持 ARM64 路径可用。方言插件和产品跨版更新都须先验证再激活，失败后重新读取旧版和用户数据。
4. 追踪 M4 的清单、Windows 路径转义、STRICT 返回值 1（预期 30）、插值诊断阶段及 native 驱动。用真实项目验证编辑、重开、取消和释放。核对 SignedMode 正例传入的 5 与类型声明，保留非法枚举拒控。清理前释放数据库及最后一个会话持有者，验证修复后再次打开。
5. 显式 AACE 在 auto-ui 真实会话中验证诊断、跨目录符号、事件和资源回收。窗口按实际应用状态关联呈现帧，保留像素、输入、断连和时限断言。Linux AMD64 制备须从统一候选交叉构建并核对每个成员，Windows 不执行 Linux 或 WSL 测试。

### Phase C.3 · 同版复验

冻结最终候选、外仓提交、锁文件、种子和工具摘要。对改变的输入由 Spark 原站按影响重验并更新交接清单。Windows 以新清单逐项实跑 C-01～C-12。失败保留具名缺口和失败收据。通过后更新路线图 Station C 与手册的交接状态，D、E 保持各自实测状态。

### 规范增量

| delta_id | add/modify/retire | target | before/after | rationale | acceptance IDs |
|---|---|---|---|---|---|
| SD-1526-01 | modify | docs/specs/auto-ac/aac-service-boundary.md | 从 Spark SDK 准入扩展到 Windows x64 的显式选择、可迁移消费和恢复 | 宿主与目标不能混用 | AC-01、AC-04 |
| SD-1526-02 | modify | docs/specs/auto-ac/aac-certification.md | 在现有认证边界上明确 Windows 三代、三路与 Linux AMD64 交接的独立证据 | 防止跨平台转签 | AC-02、AC-06 |
| SD-1526-03 | modify | docs/specs/auto-ac/aac-source-frontend.md | 补充 Windows 生成前端、方言回退和事件消费的可验边界 | 消费者核对实际生成物 | AC-03、AC-05 |

复审按实交契约定稿。测试夹具修正和纯脚本可移植性不单独增设产品契约。

## 6. 测试设计

本案尚未执行下列验证。先按原始输入重现，再验证修复。命令在对应仓专树执行，Cargo 使用离线锁定依赖。缺失的产品入口在对应任务补齐后执行，记录最终准确命令、退出码、数量、分阶段耗时和平台排除。

| 用例 | 实际入口与独立预期 | 关联验收 |
|---|---|---|
| V-01 | 原生 Python 执行 `python -B scripts/test_m85_cde_readiness.py`、`python -B scripts/test_m85_dual_track_gate.py`、`python -B scripts/aace-module-dependencies.py --check --check-m8-isolation`。原收据、错宿主、错提交、缺项、跳过、伪造零差异、缺 C-09 证据和失配 C-11 摘要必须被拒绝 | AC-01、AC-06 |
| V-02 | `cargo t auto-host-runtime ace-facade`，用 m8-aace-cli 分别省略选择、显式 rust、显式 auto 和环境选项检查六项目。默认不探测 SDK，显式成功须有 AACE 调用且 RACE 为 0。冲突参数、错宿主、污染缓存、缺件和损坏输入均拒绝 | AC-01 |
| V-03 | `cargo t ace-aac-gen1 ace-aac-bridge ace-native`，prepare-gen1 → gen-next → 第三代，分别核 Boot 和 Compiler 的原始 PE 摘要。按手册做三路独立恢复，零种子用 `cargo build --offline --locked --release`。旧格式、错模式、错目标、过期或篡改清单均在消费前拒绝。复核 1143 的 116 项逐例身份和去向 | AC-02 |
| V-04 | `cargo t ace-aac-syntax ace-aac-frontend ace-aac-incremental`，重放 portable_frontend、conformance、m7_generated_frontend_default、Parser-022 及真实 checked_events。核 5/5、40/40、12/12、中文 CRLF 与 UTF-16、1425/1437 原拒控、有效与错误语料的阶段和范围 | AC-03 |
| V-05 | `cargo test --offline --locked -p ace-aac-incremental-conformance --test session_restore -- --test-threads=1`。独立目录重放第 476 行对应单例 20 次、第 944 行对应单例 10 次，清理后查残留并重开。重放 Win64 DLL、结构体、回调、异步取消和末持有者释放，核对计数归零、非法值拒绝和有效正例 | AC-04 |
| V-06 | 干净目录运行 m5-dialect-rebuild、m8_sdk_package.py、m8_b3_install_upgrade_verify.py。冷装 v1，写 UTF-8 数据，升级 v2，坏包改一字节后激活前拒绝，回退并重开，用户数据 SHA-256 不变。检查无符号链接和开发绝对路径 | AC-01、AC-04 |
| V-07 | auto-ui 专树运行 auto-lsp、age-ace-session、auto-ui-tools 命名测试和 PLAN-169 真窗。两轨逐一核对诊断、跳转原文件、悬停、UI-290、点击后相机和像素变化，断连、拒绝和退出时无残留。关闭显式配置的早退或 0 用例不计入通过 | AC-05 |
| V-08 | counter、notes、explorer、launcher、autoterm、settings 同源样例的独立值依次为 32、47、53、61、74、88。核 PE 0x8664 和 ELF 拒控，另核交接应用、ABC、静态 aav、离线 SDK、EM_X86_64、解释器、动态依赖、路径和内容摘要。运行 `python -B scripts/m85_cd_windows_handoff.py --validate-c-receipt <收据> --handoff <同版清单>` 并交叉核对证据 | AC-02、AC-06 |

按实改补齐 `cargo t ace-source ace-av ace-abi ace-foreign-contract ace-a2x ace-adapters` 中相关完整组和下游消费者。work 记录首红和重放，review 独立核对漏项、规避路径、警告和格式，merge 在冻结提交执行受影响组并集并单独核查批量回归是否到期。

## 7. 验收标准

- AC-01（work / review，C-01、C-05）原始工具在 Windows 可直接运行，正式 SDK 和方言插件可离线消费、升级及回退。两轨缓存独立，无静默回落。
- AC-02（work / review，C-02、C-03、C-07）原生四条编译路径与 AAV 有独立预期，三路恢复到同版候选，Gen2 与 Gen3 PE 固定点满足交接判据，旧项逐例有证据。
- AC-03（work / review，C-04、C-07）生成模块、事件与 M4 全部适用项通过，原条件排除独列，保留首次超时和复测结果，未获批准的缺口不得计绿。
- AC-04（work / review，C-06、C-08、C-09）Win64 ABI、资源寿命、安装回退和会话清理实测通过，0 次 OS 32、无残留句柄或临时目录。
- AC-05（work / review，C-10）真实 Windows 桌面与 IDE 在两轨均通过，外仓变更有可领取的正式提交。
- AC-06（review / merge，C-11、C-12）同版目标清单和实际内容相符。12 项均有证据，Windows 实机收据校验 0 违例，未决差异及静默回落均为 0，默认 RACE 保持不变。缺一项即不启动 D。

## 8. 执行步骤

- [✅] T-01（work，起点，V-01 / AC-01）核对最新 master 与旧候选差异、外仓锁和取号提交，建立专树，修复 scripts/m7_baseline_audit.py 及交接依赖的 Windows 导入，固定首红。
- [✅] T-02（work，依赖 T-01，V-03 / AC-02）修复 tests/aac-gen1、tests/aac-syntax/src/m4_checked_events.rs 及 scripts/m8_c1_three_path_recovery.py 的制备、模式、路径、栈和三路恢复。补齐交接清单引用的 scripts/m7_bootstrap_verify.py 或改为可复验的现有命令，逐项核 1143 台账。
- [✅] T-03（work，依赖 T-02，V-02、V-06 / AC-01、AC-04）在宿主、CLI、SDK、插件和安装脚本打通原生正向路径及坏包回退，重跑六项目。
- [✅] T-04（work，依赖 T-02，V-04 / AC-03）按 tests/aac-syntax/tests/m4 与生成驱动定位失败，协调 auto-parser 锁文件，重放 M4、M7 及相关消费者。
- [✅] T-05（work，依赖 T-01，V-05 / AC-04）检查 tests/incremental/tests/session_restore.rs 的会话释放、crates/abi/tests/cases/ffi_2a_repr_c_struct_enum_1306.rs 的枚举正例及 Win64 消费链，保留独立负控。
- [✅] T-06（work，依赖 T-03～T-05，V-07 / AC-05）验证项目会话与 IDE、组件及真实桌面，按 auto-ui 交付版本重测，保留真实窗口证据。
- [✅] T-07（work，依赖 T-03、T-04，V-08 / AC-06）补齐交接清单引用的 scripts/prepare_x64_station_d_bundle.py 与 scripts/verify_elf_bundle.py，或接入等价的现有入口。形成 Linux AMD64 SDK 和六应用交接清单，同步更新手册和清单中的命令。
- [✅] T-08（work，依赖 T-01～T-07，V-01～V-08 / AC-01～AC-06）冻结并核齐同版依赖，按变更范围由上游重验签收。Windows 逐项生成 C 收据，用 scripts/m85_cd_windows_handoff.py 校验，并独立复核原始输入及全部拒控。
- [✅] T-09（review / merge，依赖 T-08，AC-01～AC-06）独立复审和冻结回归，核验 Spec 增量及路线图，按规约归档。C 通过即通知用户开启 VMware Aunix x64，核实交接包已由 D 接收后再清理，未交接材料按具名持有登记。

## 9. 复审记录

2026-12-28 · stage: new · PLAN-1526 r1 · outcome: pass（计划起草）· next: 用户确认 r1 后进入 work。用户已授权在 Spark 取号、rebase、提交和推送。本轮仅交付计划，§6～8 未执行，未授权切换生产默认。

首轮证据位于 Windows `D:/autostack/plan-artifacts/plan-1524/station-c/`。报告 `windows-validation.md` SHA-256 为 `d1280732f5a6f70308fc8c9eb685af446c0a056636121b37d1931ad00418dc7e`，失败收据 `station-c-windows-receipt.json` SHA-256 为 `91653426be2a3afbbe3ba45300194b793a33d5019adc166da6856e969ab990e0`。保留原始命令记录，仓外对照不作为产品通过证据。

2026-12-28 · stage: work · 用户确认 PLAN-1526 r1。执行依据为 `6802d58cccc49a6817d065c927fef0b32aa7159f` 的 §1～§8，Windows 专树 `D:/autostack/.wt/lang-1526/auto-lang`，分支 `plan-1526-dev`，同一提交起步。计划材料已登记为 `lang-1526-win`，默认 RACE。C 通过后通知用户，由用户开启 Aunix 虚拟机。

### T-01 · 2026-12-28 Windows 首轮复现与导入修复

专树提交 `7ef5866593`。核实 1524 清单的 11 仓 Git 对象、各原始 Cargo.lock 与 8 份 Spark 收据，另核组内 Parser、UI 的冻结提交和锁。当前语言仓 Cargo.lock 为 `95d3482696657d4b1765097b9acde232acb82606bac400c739f704a893d90cf1`。从 `4c57dffa36` 到起步提交的锁差异为新增 ace-lowering，另有 native 与三代制备变更，旧签收不外推。Windows 17:48:58 开始时未见竞争，首次冷编译期间有外部构建进入。

- 原生 Python 3.14 执行 §6 V-01。修复前 handoff、CDE、双轨在导入 resource 时均退出 1。将资源限制操作限定在 POSIX 子进程，保留 Linux 行为。修复后 `--validate-handoff` 退出 0（0.580s），CDE 9/9（2.392s），双轨 17/17（0.392s，隔离用户目录放入实收 A1），依赖检查 0 违例（4.990s）。向校验器传入旧 Windows 失败收据，退出 1（0.602s），拒绝未通过的前置项。均为原有检查，未单计发现与清理。
- T-05 基线按 V-05 冷编译 187.496s，命令运行 10.07s（测试 8.72s），11 过 1 失败。独立 child_process_restore_probe 在 session_restore.rs:944 再现 OS 32。T-02 首次组合构建与源码编辑相交，prepare-native 引用尚未重编的导出，E0432，196.92s，待重编。

### T-02～05 · 2026-12-28 Windows 分项实测（在途，未签收）

所有在途产物和每次命令的退出码、起止、耗时记录在 P 的 runs.jsonl 与 logs。多次冷编译期间本机另有 age-2d-studio、autographics_auto_driver 等独立作业，已在 P/occupancy.jsonl 保留观测；单项命令时间含等锁，不作性能结论。

- T-02 原生 release 制备 721.432s，Gen1 编译器 BLAKE3 为 `cf91f1b4eaab8d1161b586a8b66b6a32c17ec79fc90b3b8421283097fdfe3330`。Gen2 Compiler 产生 3833 个对象，冒烟通过，Boot 和 Gen3 待核。冻结 RACE 源来自 `v0.6-M7@ec0e41fe15`，比对 6364 个 Git 对象。首次构建的独立检查缺 windows.0.52.0.lib（退出 1，165.116s），恢复 Cargo 原始 native 路径后构建 7.232s，历史手写前端制备 217.678s，均退出 0。
- T-02 零种子分支 `b7977ecc04`。四套闭包 HIR 导出 103.680s，旧引导器仅用于 prepare（35.868s）。`scripts/m85_windows_seed.py build` 从快照 `3ab5aff8d53935411abb5786464d3409a1dce9377f97ed89124b728b241bb006` 以独立空 Cargo home 执行 `cargo build --offline --locked --release`，外部源码 0，341.332s。verify 109.419s，长中文含空格路径 120/120，前端 8 × 5 全等，AAC 与 AAV 正反例通过。均退出 0。该结果不替代三路收敛。
- T-03 首个 Windows SDK 73 文件、0 链接，SHA-256 身份 `b6fa665e712966aeb7243ce8c0ae0bd804548d2488bba0c5105ab0f0788ff19c`。六项目省略/rust/auto/环境变量 24 次及冲突、错宿主、缓存冲突、缺包 4 项均如期（20.860s）。B3 安装升级与三类坏包、回退均通过（25.640s），v1/v2 Notes 为 41/52，Settings 为 101/202，用户数据 SHA-256 `cfb8982974d0e71d3ddaaa5bfcdcb55de6e00bea673a7d39571ab3a3cbbcbf1f`。迁移消费 gen-frontend 首次退出 1（11.671s），Parser 缺 argv，待重放。方言首次锁失配，再次探针误读热缓存字段和 Win 路径，修正后 18 步均通过（186.294s），正式例组另核。
- T-04 Parser 从 `d167ed8917` 在独立修复树对齐 Cargo.lock 中已有 rustix 依赖，提交 `ec94e23571`。语言仓 Windows 原生 gen-next --build-generator 退出 0（58.688s）。checked_events 首轮编译与新模块交错 E0433，直接运行已编制的原测试后 12/12（1.79s），重新编译后 12/12（1.92s）。STRICT 1/30 问题在仅换 Windows 运行后仍复现，制备端还有 TargetOs::Linux 硬编码，需完整重放。
- T-05 `f70891b4e8` 独立目录重开 20/20、child_process_restore_probe 10/10、无临时残留。session_restore 12/12（7.603s），real_flow 5/5（2.747s）。回调首次 0xc0000005，原入口单步及组合重放一度转绿，发现 worker_done 信号早于线程实际退出，增加线程退出检查后另验。DLL 初次制备找不到 cl，加载 MSVC 开发环境后退出 0（3.071s）。
- V-01 增补 C-09 实测标记、C-11 双处摘要一致和实物复核。交接原单及 9+17 个测试通过，旧 C 失败收据被拒，三路脚本 10 项通过。上述均为分项，C-12、虚拟机 D 及生产切换均未放行。

### T-05 · Windows 会话、DLL 和异步释放复验

- `f70891b4e8` 的 V-05 原组、重开和末持有者结果见上。ABI 夹具 `e4a1222008` 核对 SignedMode 合法成员，并保留 5 等非法值的逐次拒绝计数。Windows 异步 C 提供者保留线程句柄，释放前在原预算内等待并关闭，增加已发 done 但仍未退出的反例，阻止过早卸载。首次错误码和中间环境失败均保留。
- `cargo test --offline --locked -p ace-abi --test conformance --no-run` 240.656s，随后同入口 `-- --test-threads=1`。异步取消单例重放 4/4（整命令含等锁 536.548、125.693、638.669、389.938s），ffi_3a/3b 11/11（运行 15.28s，整条 15.970s），ffi_1b/2a 6/6（7.55s，8.521s）。`sync_cancel_1230` 的 AV 和 AC/PE 2/2（1.98s），`m6_inprocess_service` 6/6（0.14s，含 30 轮关闭与计数检查）。
- AV 首次使用未建成的 DLL 夹具致 6 例失败。开发环境制备后指定 AV_SCALAR_FIXTURES=P/dll2，原二进制重放 p1007_event_ports、p1007_event_provider_threads、p1007_foreign_views、plan1398_dynamic_scalar，分别 18/18、5/5、7/7、6/6（整条 1.967、0.019、0.177、0.415s）。混合目标中 1 条 Linux 腿排除，不计通过。上述重放均退出 0，发现与清理耗时未独立采集。冻结版整组门禁保留在 T-08。

### T-02～04、06～07 · Windows 分项进度，不替代同版门禁

- CLI 与 SDK 适配 `da792ab4a4`。修复 Parser 命令参数后 SDK 第 2 次迁移消费 5 项均成功（46.000s），六项目 24 条及 4 个拒控（22.016s）、安装升级与回退（25.717s）、选择器 13/13（运行 0.05s）通过。M5 插件正式组 8/9，干净目录有 OS 附加模块 apphelp.dll 差异。SDK 负控还误用 /bin/true。以上待修复复验。
- 交叉制备脚本 `127905e4fa`。首次 cc-rs 覆写 Zig 目标（43.682s），重排参数后 GNU/MUSL 交叉构建通过（454.967s）。试制目录 P/x64-diagnostic1 计 104 文件、17 ELF、0 链接，清单 SHA-256 `8057433b4c693a15744d2d14f3a078210a5302de9fc0e662965a74dadd8c14b5`。12 个应用均被 Windows PE 检查拒绝，错误摘要和未冻结候选均被拒绝。六项目五路径 30/30 与独立期望一致（36.654s），6 个异构拒控通过。均为中间候选，尚未签发 D 交接，未运行 Linux 或 WSL 用例。
- LSP 12/12。双轨实测跨目录悬停与定义可指向原文件，但诊断不一致，嵌套路径被 M5 会话拒绝。不能据符号成功签发 C-10。严格保留原手写语法组 54/56 与 20 份相同输入生成前端对照 20/20 的区别。

### T-02～04 · 历史分母、原生前端和 SDK 复验（Windows，在途）

- T-02 以历史提交 `bfda36bfd7` 的 11006 个 Git 对象重建 1143，旧 Gen1 制备 1526.927s，原串行重放 424.835s。44 份、715 条中应执行 624，508 PASS、8 FAIL、108 named_gap、91 无配对，与历史分布逐项相符。116 个原始身份恢复，P/t05/h1143/serial-lznhqobg/1143-reconstructed.json SHA-256 `83a23fa10e1929b3a33b91fe7c84a9a72ce3356f7c15cd27e74375e556a2914f`。新 r1 Gen1 821 条、实跑 752、复用 0，644 PASS、4 FAIL、102 named_gap、69 无配对、2 adapter_error，退出 1（906.740s）。后两项实际缺 fmod/fmodf，修复并复验三代之前不签收。
- T-02 `3e682349e1`。转换检查把合法 AVAD v5/v2 限为 v1（两次原失败 1372.495s 和 433.608s）。按原字节和来源复核首段 ABC，首次补链缺 M7 CRT stub。采用原 M7 发射器后第 1 段余步 105.004s，第 2 段完整重跑 402.345s，封装与实物复验 4.909s、4.817s，均退出 0。P/fs3/promotions.json SHA-256 `1913921db592e0a627452fd20b9655fe0467fe6158ddfeafcb74245a839875d3`。三路脚本含四项新拒控 14/14，尚需实际三路收敛。
- T-03 `859f75a60f`。方言独立套件 9/9（93.09s），M5 SDK 全组首次 19/20，路径断言用硬编码斜杠，改为逐段构造后 20/20（准备 5.862s，整条 257.798s，运行 256.90s）。保留工具/闭包篡改、未申报依赖、非系统路径、损坏缓存与中断恢复拒控。SDK 第 3 轮迁移、六项目、B3 均通过（29.123、15.809、16.356s），前端后续有改动，仍须同版复验。
- T-04 auto-parser 独立复审确认 `d167ed8917→ec94e23571` 仅补 ace-native 已声明的 rustix 锁边，未改版本。原 Parser-022 6/6（实跑 107.59s，命令含等锁 959.286s），40/40 字节全等、5/5 自解析零诊断。rebase、快进及 push 到 main，核远端全 SHA，两个 L0 worktree 经 guard clean 已移除。语言侧 M7 初检 5/6，制备与语义输入不同被拒。重新制备 6 闭包 245.745s，原组 6/6（5.24s，整条 43.307s）。
- T-04 `077c9d30b7` 在手写兼容入口发布前修复 EOF 空白所有权，五锁不变，原 56/56 加编辑恢复 1/1（69.84s）。20/20 份共 3042 行在生成、手写及 Rust 参照中逐字节一致，P/t05/verify20-cpzxrxkl/results.json SHA-256 `9a577efa3471ae2d14e99d95f6a3127cc1d98f30623d26b787737dff980f0f51`。无需豁免。
- `3d81d94c18` 在原相机输入先复现 390..392 后缀误判，再定位 363..374 无参数消息错判。r4 Gen1 制备 374.216s，原相机 M4CE/1 产生 MoveCamera，原 12 + 新 5 共 17/17（0.89s）。`d04b7f55cb` 原生项目 full 补齐 checked_event 和 domains 后 7/7（173.413s）。首组 portable 130 过、13 失败、3 原忽略（2250.75s）。10 条是冷制备超 10s 上限，保持预算待复验。另 3 条完成 Windows 平台重制和 age-component 补制后分项通过，整组待验。真实窗口双轨仍归 C-10。

### T-02～04、06～07 · 2026-12-28 Windows 复验候选冻结

语言仓先核上游仅更新本计划，再把全部 17 笔本地提交 rebase 到 `3425d10ce6`。前后除计划正文外 diff 为空。已推送 `origin/plan-1526-dev@c294ae0833b89aa9dc17973a25b8df64e1141577`，回读远端 SHA 一致。上文未推送的开发提交按顺序对应 77bef7529a、45b2912a1f、53ae250def、ccd9297f4f、a821e3dbf6、fbb02dd3cb、c3e4fdc6c5、351279d89d、52477cd2a2、c3757fd20f、16111defe0。无产品切换。

- T-02 `148f60ae7e` 与 `73ea964544`。Gen1 套件重放 47/47，认证 10/10，gen-next 8/8，另显式运行原忽略的真实编译器探针 1/1，Parser 生成器 30.627s。r5 的 CL 仍有 1 项 adapter_error（695.794s），浮点取余在复核陷阱时混入了两份独立运行库。改用单份有摘要的 typed 支持库后，r6 的 1358 原 5 项和 2 个独立正控全部符合，拒绝缺戳、缺库、替换库 3/3。P/t05/float-prepared-stw3swgo/summary.json SHA-256 `c2518433601485ba06e01b9e47b3bfd1e22668515cee2680f266274428a40f39`。补单测 2/2、集成 1/1（3.48s）。r1 Gen2 的 Compiler 和 Boot 均通过原始准入。r3、r5、r6 的重复 runtime-dev 自举在 19:32 主动停止，不计通过。按 PLAN-1143 T-OPT-2，r7 从冷制备起使用 runtime-release，保持 4200s 编译上限，独立跑原生自举和三路。尚未签收。
- T-03 更新后的 Windows SDK `2c1b3207aef2031e862e76f493bc1c7e8313c0b4ab36f65b4ff47b751cfb606f`，73 个文件、0 链接。重新构建 runtime-release 3.316s、release bridge 63.156s。V-06 打包 0.636s，迁移 24.212s、六项目 24+4 项 11.248s、B3 12.766s，均退出 0。v2 升级、三项拒控、显式回退后 UTF-8 数据摘要均同上。r4 零种子快照文件 SHA-256 `710a3ebf17e8c6c65bb2d5412307eb8eec4a712473f78cd5e2de354f28d6c02d`。离线 build 223.081s，verify 72.858s，120/120 与 40/40 全等。
- T-04 `d963180496` 增量计时前显式制备 18 份输入，冷制备 269.120s。中间一次 16/17，v01-lex-bound 检出驱动身份不同。修正后 17/17（2.12s，整条 2.289s），缺输入、驱动、清单、错身份、多余文件与对调 6 项均拒绝，未调整 10s 上限。编辑诊断原组 23/23，1 原忽略（564.04s）。事件与消费者 40/40。M4CE `c7e8102881` 修复 Win64 夹具，示例 6/8 → 9/9（0.02s）。
- T-06 在 `auto-ui@05c8068f` 原件实跑。AGE 61/61，UI-291 10/10，295 8/8，PLAN-169 渲染队列 3/3。UI-290 8/10，进程内提供 Git for Windows cp 后 9/10。剩余一条是 1482 对清单冲突提前报告 producer-manifest-refused，外仓仍期待请求层 rejected。UI-296 4/8，4 个驱动退出 0xc00000fd，确认 1 MiB 栈，`c294ae0833` 同步 Win64 栈储备与缓存键，待重放。锁屏时真窗首帧生成，断连、非法 AGE 请求通过。焦点检查拒绝点击，未得像素比对，未签 C-10。桌面缺少切换入口，跨目录诊断与 UI-290 需外仓交付。
- T-07 / V-01 `c9fd1f9e1c` 保留旧 Parser 身份仅供读历史，正式 C 要求 ec94e23571 与锁成对且交接物实核。CDE 10/10、双轨 17/17、三路 14/14、SDK 11/11、B3 9/9、ELF 3/3。r4 六应用五路径 30/30，拒控 6/6（21.030s）。尚待冻结版交接物及同版上游的实际核验。

### T-02～07 · 2026-12-28 19:58 Windows 冷恢复与平台声明

- C-03 首次普通 r1 Gen3 以 runtime-dev 达 4200.062s 父编译超时，未产出 ABC，整条 5828.578s，退出 1。r7 改用与 1143 一致的 runtime-release。在 `c294ae0833` 上，普通、previous、frozen 三份 Gen2 Compiler 的 s.abc 都是 `6efbe056e48553c5b913151f62c2f913db224fe2870f6bda9c48953bafb0e862`，zero-auto 的 76 份项目输入相同，但 ABC 为 `f7b2de6121cef05f09c36fb4ed7cbca6d67238f12f9b924b80c52fa21a2c0bd0`，桥在准入时拒绝 host.signature。16 个类别全部被缩写，14 个调用限额有误，HOST 段差 176 字节。因零种子已失败，停止另两路当轮余下的 Boot，保留各路输出，父命令退出 1（814.414s）。
- C-07 先按原 1509 收据 SHA-256 `ce230dd0b7810e77fd5ec70f7176d4a948b7ea76f86e686a39f4bc8d82c65725` 获取逐行基准。r6 Gen1 703.695s、r7 Gen1 803.758s 都执行 752/821，逐行比较 13 个字段无差异。r7 首次因正在运行 r6 而链接写入被拒（15.165s），待 r6 释放后再跑。原始 646 PASS、4 FAIL、102 named_gap、0 adapter_error、69 无配对。四条 av.parity.1084.* 实际在 typecheck 或 resolve 拒绝，原 A2 对账归入 AACE_IMPROVEMENT，未改 oracle，不计为原始 PASS。
- C-04 旧制备整组 portable_frontend 发现 170（0.015s）、实跑通过 167、原忽略 3（1349.67s），原超时未再现。三个原忽略分别为手写分隔符 native 检查、ARM64 手写双文件对照和 1428 独立制备驱动。另在 `c294ae0833` 编译 r8 的 26 份输入，24 个 PE 栈实核 32 MiB、2 份 AV 字节相同、闭包不变，增量 17/17（2.47s），6 项拒控均命中。P/m4-r8/evidence/summary.json SHA-256 `f296fc81893e730dc9c5c26637fe447b591438e0dba6c94871cd3a464f0c145d`。
- C-09 `c294ae0833` 上按手册 10 轮完整 session_restore，120/120、0 OS 32，每轮目录独立且退出后无残留。准备 244.510s、发现 9.522s、各轮整条 7.243、131.751（含等锁）、7.060、7.142、7.348、8.872、7.200、6.948、7.091、7.458s。C-10 UI-296 冷制备的 9 个生成文件逐字相同、三个栈和缓存键同时更新，原组 4/8 → 8/8（运行 23.27s）。LSP 12/12，AGE 61/61，默认工具 2/2，渲染队列 3/3，UI-290/291/295 分别 9/10、10/10、8/8。IDE 七组双轨全部 Job.active=0，跨目录跳转和悬停正确，诊断仍不一致。外仓当前窗口只能创建旧相机会话，未放行。
- `2cad665506` 让 AA2R 与 Gen1 共用平台表生成器，按源声明和 AV 线规读取类别、预算与导入数。绑定 3 个相关源文件及实际使用的快照，原快照因 stale-source 拒绝。C1 脚本 15/15（0.060s），CDE、双轨、SDK、B3、ELF 共 50/50，模块隔离 0 违例。`fee692ff36437b7adca54dd4b873221ce0502664` 为已推送新候选，Cargo.lock 不变。固定入口只在 Windows 排除 1504 的一个与 1499/1503/1505 的三个 Spark ELF 专用测试目标（共 33 项，非 PASS）。两组、ace-workspace 与 host 静态选集已核。
- Windows 新 r8：4 个 HIR 62.702s，快照 21.371s，空目录离线构建 153.694s，回放 64.528s，120/120 文件及 8 配置 × 5 模块相同。快照 SHA-256 `658e30f822047a0bfc7d9436ebb5de3c77ba308e3153168c0f216a0b686baea9`。Spark 同版交叉核对 83 项 sources.sha256、aac-closure.hir 与 platform_data.at 摘要均一致，分别 ca68b6cb、8b25e791、039d11f7 开头。Gen1 冷制备 297.635s。SDK `de5404953b3b0f849c89a2c1e59cb4c01a1ff1b8da1c8f4e3b29e4c9560eb153`，打包、迁移、六项目 24+4、B3 分别 0.556、20.827、10.384、11.853s，退出 0。
- C-11 P/x64-app-bundle-r8 用 --expected-commit 冻结（124.903s），清单 SHA-256 `557f357cb59c048f5937e091d210077d4226b438b140719b2f219c6a5ace963e`，104 文件、17 ELF、0 链接（2.923s）。错摘要与旧提交分别退出 1（0.141、0.146s）。未执行客体、未实证动态库解析。C-02 同版 30/30、6 个异构输入拒绝（22.922s）。源见证仍为 1519 基准。上游 A1/A2 正在复核，旧版 A3/B 收据不得直接使用，Windows 未签 C-12。


### T-02～T-08 · 2026-12-28 20:10 同版交叉检查，未签收

- 本轮语言专树 `fee692ff36437b7adca54dd4b873221ce0502664`。Spark P/candidate-fee692ff36 独立重制，Gen1 冷 101.262s、gen-next 生成器 11.003s、SDK Gen2 256.020s。AAC HIR 的 13 个宿主函数与平台声明表 1440 条分支全部相符，3 缺源 + 3 改摘要均拒绝。SDK 文件 SHA-256 `6171a6217d9bce7757f88abd8262bfca5266e6924311dcba46f7bc33571b4c0d`。A1 8/8 与 6/6、7/7（14.738s），A2 14 项 9 精确、5 既定边界，7 套件 104/104（准备 289.588s，执行 171.224s，复核 0.102s）。两份收据 SHA-256 为 `e0b7c0b7548bfa3de3401c2ede64cad381cd68d6137a1a5791f1ac204fbb80d3`、`88f9edb2c48b9b3a4fdcd22e703a6c39e7d946f204b5f302ac05ecd0ea9453a1`。Spark A2 的 CL 仅读 1509 收据。未重签 A3 / B。
- C-01 / C-05 Windows `cargo t auto-host-runtime ace-facade --prepare-only --debug-tools` 556.370s，归档 145.830 / 408.194s。--run-prepared 105.829s，两命令退出 0。发现 0.388 / 12.580s，执行 3.001 / 88.803s，实跑 171/171 与 264/264，无未运行，后者另 5 个 p1188 冷建按原条件排除，子项检查均有效。P/fhost8p 与 P/fhost8r。
- C-03 四份 Gen2 Compiler 的原始 13624832 字节 PE 逐字节相同，SHA-256 `2c6d1043b0786288c730bbe8b7c77637dc3ebf44c599bd70cdac5f641f5ed3a0`。s.abc 均为 7145842 字节、6efbe056 开头。普通、previous、zero、frozen 分别编译 558.221 / 634.470 / 361.686 / 622.871s。Boot 与 Gen3 待验，未据 Gen2 签发。
- C-07 gen-next --build-generator 33.037s 退出 0，Windows 生成器 SHA-256 `3783358abf3b6c2673dcac161fe03121a64ea4b6f6d2219ec3508a8989e9293d`，ABC 与 PE 都与上一轮相同。首次误用恢复版的 argv 接口，生成器返回 2，探针退出 1（0.275s）。改用其正式 APA_MODE=emit 与 APA_INPUT/APA_OUTPUT，原 8 套请求经带中文和空格的路径处理，响应逐字与零种子相同，按锁表再核 40/40（11.807s，退出 0，P/gen8-apa.py）。新 Gen1 CL 711.400s 退出 0，821 行 13 字段对 1509 零变化，752 配对中仍为 646 / 4 / 102，P/t05/cl-r8/gen1-vs-1509.json。
- C-09 纠正证据范围。上一轮仅改三个 TEMP 变量，未覆盖测试优先选用的 AUTO_PLAN_ARTIFACTS，其空目录不足以独证全程清理。P/session-8.py 在本轮提交上按轮隔离上述四变量，准备 1.347s，发现 12 项 0.140s，完整组十轮 120/120（92.799s）。476 对应 real_restore_gate_refuses_checksum_other_frontend_and_switches 独立 20/20（8.451s），原始崩溃 944 对应 child_process_restore_probe 10/10（1.133s），另核 strict_restore_cold_failure_preserves_session_and_rejects_residue_then_edits_to_4 10/10（1.975s）。退出均 0、OS 32 为 0，50 个独立目录退出后均空。P/session8/result.json SHA-256 `92996703f8e69459ca142de2f21df1bac997f1d4c87f8e60baa89bab52cac70e`。保留旧失败原件。
- C-10 `auto-ui@05c8068f511bc04f9109745adcf9a6f2451b6116`，P/sdkwork/c10-r8/audit.json SHA-256 `f4df69f62dffeae1482e88d027463d110541ae70728229e84425c849a5b7d8da`。总 608.217s，包装退出 1。三驱动冷制备 63.397 / 66.487 / 68.965s。默认 LSP、AGE、tools 与无窗 RQ 分别 12、61、2、3 全过，tools 原过滤 16。显式 UI-290/291/295/296 分别 9/10（exit 101，唯一仍是 PLAN-1482 的拒绝分类差异）、10/10、8/8、8/8。8 组准备 349.577s，测试命令 46.178s，内部运行 36.240s。29 项输入与 M5PS 摘要未变。IDE 七组双轨原断言含负控 9/14，实际 9.414s，14 次磁盘不改、Job 归零。跨目录跳转和悬停正确，诊断一轨 source.unsupported、另一轨 source.syntax.5/8/9；nested 拒绝 unsupported-path 无降级，flat 仅显式正常，direct 缺符号，package 双轨诊断未通过。Windows 会话锁定时不注入输入。该 UI 版本 PLAN-169 真窗未接显式 AACE 会话，待外仓决策与交付。



### T-02～T-08 · 2026-12-28 晚 Windows 固定组与首次差异

- C-02 在 fee692ff36 重新编译 ace-text-runtime（0.640s）、a2x-worker（8.662s），P/t05/five.py prepare 64.058s，沿用同版 sdk8、正式 CLI、path2-r8 和 AMD64 交接树，run 22.188s，dumpbin 0.697s。全部命令退出 0，六应用 30/30，异构格式拒绝 6/6，AAV 活跃分配归零 6/6。24 份原生映像均 PE32+ AMD64，Direct AC / AAC 仅 Kernel32!ExitProcess，A2R / AA2R 9 DLL、84 导入。两轮 24 对程序完整字节 0/24 相等，代码段 24/24 相等。12 个 Direct AC / AAC 仅 COFF 时间戳不同，AA2R 另有调试时间戳及 GUID，A2R 再有 a2x_runtime.rs、generated.rs 的运行目录差异，未归类字节 0。未作归一化，不影响自举原始 PE 独立判据。P/t05/c02-fee/pe-byte-comparison.json SHA-256 `794b243d6f3cd969c260ccb2561115ff9e9904a7d2d1daaf067e04239bd54c28`，P/t05/five/run-1hjpq0fs/five-paths.json `155c192cc0910d2a1891be69698f1bc587751e9062e670efbb16626023e2ed25`。
- C-03 同版四份 Gen2 Boot 的 PE 均为 `22717d549fdea37db6032deaa7e9bdb302260dd7284659819ab6d48fdebd7ea8`，各 s.abc 均为 `c94a8f280ffd1cccea0171e8f339dd81b20035687392309c188acc602d89958e`。尚未签收 Gen3。
- C-04 P/fnext8p、fnext8r：cargo t ace-aac-syntax ace-aac-frontend ace-aac-incremental --prepare-only --debug-tools 整条 278.381s，--run-prepared 761.927s，均退出 0。发现耗时 0.600 / 0.597 / 2.913s，运行 24.373 / 706.412 / 26.265s。实跑 71/71、167/167、41/41，未运行 0。前端原忽略仍为 3 项，checked_events 17 项含原 12 项及 5 项 camera 均通过，CJK / emoji / CRLF、诊断范围和阶段等均实跑。child_validation 均有效。
- C-06 P/t05/c06-fee/summary.json `09460476f132ccedf466b570c4a0b9f90cb42f6f4467374c76336a052758c6a0`。新制备工具 92.935s，夹具 1.162s，核 34 份文件，C 17 导出、Rust 18 导出。首轮采证误取 Rust 不含的 manifest_b64 字段，脚本 KeyError 退出 1，保留 probe-red.json。按实际 Rust 描述符复核。手册四组 87.052s 准备、0.992s 发现，37 项，混合 Linux 的 process_abi_matches_native 按原规则排除 1。6+7+18+5=36 全过（2.750s），含取消和晚到回调、资源单次释放、4 MiB 零拷贝、装卸重载与拒控，无临时残留。
- C-03 / C-07 P/fgen8p、fgen8r：cargo t ace-aac-gen1 ace-aac-bridge ace-native 两段整条 603.241s（准备 0）、187.144s（执行 1），发现 1.569 / 0.357 / 5.719s，执行 20.814 / 0.957 / 156.613s。Gen1 85/88、桥 13/13、native 547/547。原排除 1 / 0 / 2，另有 33 项 Spark 独占目标不计。Gen1 三红为 Boot 仍断言 rustc、迁移仅复制七件缺 v3 preparation.receipt.json，语料 28 个实跑无值差但 11.213s 超 10s。
- C-07 P/cl14plus.py 逐代对 47 个文件、821 行原序和 14 字段核查。r8 Gen1 状态序 SHA-256 `70008d5e11f36814c6d0cfba2c7bc5320bc70ebdd3392ecd8547a5493770442c`，11 / 110 / 23 个拒绝均未执行，27 诊断分类与 67 Python 具名边界对应。1143 的 116 项原始身份均有唯一对应且源和 oracle 不变，其中 37 PASS、4 FAIL、75 named_gap。这里仅对照 1509，非全量 CL 证书。
- r7 与 r8 Gen2 都跑满 752/821，复用 0，内部退出 101。r8 整条 1107.447s，639 PASS、4 FAIL、102 named_gap、7 adapter_error、69 无配对。7 项为 av.parity.1124 的 json-dynamic-tree、json-encodable-schema、json-csv-packages、numbers-exact、pretty-bytes、graft-own-names 和 av.parity.1368.json-dup-type-and-recovery，前 6 项在 1143 内。父申请 25000ms，worker 当前截为 15000ms。单独诊断 P/t05/gen2-diag-cap25（非正式，保留原收据）沿用 1504 显式子代 25/30s 窗口、重放 117 项、复用 635 项，310.531s 仍退出 101，5 项超时。未提高正式时限。P/timing8 仅性能分析，单独从 r8 正式 ABC 生成与原 PE 完全相同的副本和 map。39,540 字节 JSON 输入生成 150,838 字节 MIR 对应的 ABC，采样约 30.063s，代码段内 1644 个样本中 427 个落在 mn_coll_frame_leave 附近。跨负载对照差异大，不能仅据采样归因。
- C-10 解锁后 P/sdkwork/desktop2 真窗重放 47.799s 退出 1。drop-input 和 disconnect 通过，direct、rq 首帧后未在原时限内更新状态，hold-camera、legacy-ui 超时，reject-age 报 RenderHost connection failed，compare 缺输入。此时存在并发外部编译及图形任务，观测 CPU 100%，未据此判绿。


### T-02～T-08 · 2026-12-28 Windows 自举截止与固定组

- fee692ff36 的 P/bootstrap-r8 普通链 5440.919s，P/win-c1-r8 三路 5596.570s，均退出 1。4 份 Gen2 Compiler 与 Boot 各自 PE 和 s.abc 同字节。普通、冻结 RACE、上一版 ACE、零 Auto 分别在 Gen3 Compiler 编译 4200.102 / 4200.105 / 4200.098 / 4200.266s 超时，尚未生成 Gen3 的 s.abc 或执行其 Boot。4 路有重叠并发且同机存在其他重负载，不推断纯编译耗时。r7 属早版，不能为 r8 转签。
- P/fabi8p、fabi8r 的 cargo t ace-source ace-abi ace-foreign-contract 分段 702.027s（退出 0）、940.709s（退出 1）。发现 1.302 / 4.052 / 0.552s，执行 163.033 / 767.785 / 0.812s。1457/1457（另排除 1）、453/459、75/75。source_crt 两例超出 cl 限制，avrs_tls_1123 v02 运行超时、v03 编译超时，avc_1219 与 stdlib_autodown_ffi_1293 缺 sqlite-provider。
- C-10 P/sdkwork/desktop3 38.54s 退出 1。drop-input、disconnect、reject-age 过，direct 清理超时，rq 和 hold-camera 未收到新应用状态，legacy-ui 未派发，compare 缺输入。观测到其他图形任务与 CPU 饱和，未收录相机改变为成功。
- 8fdf05c4f1 修正 Windows AC Boot 身份和 v3 工具迁移测试，保留七件缺回执及缺桥负控。为 ABI 固定组补 sqlite-provider。制备二进制标志搜索改用 skip_until，所有截断、重叠和非 UTF-8 情形仍与逐字节对照一致。仅在 Windows 准入真实显式 Gen2/Gen3 子代且与 1504 原请求吻合时，编译步骤使用 25s。普通阶段、父时限、显式覆盖和已有大小分级不变。r9b-marker 与 r9b-budget 1+4 项通过。对旧制备重放身份和迁移均过，28 探针无值差仍超 10s（13.059s、15.863s）。P/timing8/json-low9 同一诊断输入退出 0，产物逐字节等同，27.259s 仍高于 25s。


### T-02、T-05、T-06 与 T-08 · 2026-12-28 Windows 独立重放

- r8 的负收据 P/station-c/station-c-windows-receipt.json（SHA-256 e6f4394e599135aedd8f074f50f1e8ce7e421a5e43ca2b8ef0bca44de2e0d07e）保留在 fee692ff36，不转签。C-03、06、07、10 未通过，C-12 阻断。本地仅核同提交 7 条，python -B scripts/m85_cd_windows_handoff.py --validate-c-receipt 配原 1524 清单和期望提交退出 1（0.296s），共 10 违例，另三条为旧 auto-lang 与 auto-parser 身份不匹配。C-11 静态通过不能授权来宾实跑。
- 8fdf05c4f1d34649b5a01694b6c1a4d0d79da9df 已 rebase/push 至 plan-1526-dev。P/core9.py 离线 runtime-release 0.321s、工具 7.367s、prepare-gen1 --mode release --cold 224.407s，均退出 0。原工具按摘要保留在 P/frozen8。P/fgen9p、fgen9r 的 cargo t ace-aac-gen1 --prepare-only --debug-tools 与 --run-prepared 13.425 / 19.283s，发现 1.706s、运行 16.915s。93/93（含新增 5 项），原排除 1，未运行 0。语料 28 个探针组整例耗时 8.540s，10s 门通过。P/fabi9p、fabi9r 的 ace-abi 17.752 / 205.320s，发现 1.563s、运行 202.874s。459/459，排除 0、未运行 0。四个命令均退出 0，两组 child_validation 均有效。sqlite-provider 配齐，其他 4 项原时限下重放绿。
- P/sdkwork/desktop4 原 10s 门和 5s 等待均未改，连续 30s 无其他窗口/编译任务后，启用 AUTO_PLAN060_DIAG 和真实 SendInput 复核，整轮 30.40s 退出 1。两条直绘和 RQ 路径的前台、窗口归属与按钮命中均经核实。日志记录 PointerMoved（73.6、31.2），发送按下与抬起各返回 1，但无对应应用事件、无 application-1.json。仍 3/8，compare 明示缺输入，direct 清理退出 0。此前首帧和点击前的第二次呈现不计为相机变化。无新 UI 交付，尚未核实双轨相机。


### T-02 与 T-08 · 2026-12-28 Windows 三代与补充组

- 早版 c294ae0833 的 P/bootstrap-r7/windows-bootstrap.json（SHA-256 ef8c6992ee350cdb8014183a66956a2b4d0a0f48de7deffe0b8dfc608007c753）普通链完整退出 0，8898.815s。Gen3 Compiler 编译 4196.083s、Boot 3358.058s。Gen2→Gen3 PE 与 s.abc 分别逐字节一致。仅证明该次普通链。8fdf05c4f1 的普通与独立三路 P/r9-g2-compare.json，四份 Gen2 Compiler PE 2c6d1043b0786288c730bbe8b7c77637dc3ebf44c599bd70cdac5f641f5ed3a0、s.abc 6efbe056e48553c5b913151f62c2f913db224fe2870f6bda9c48953bafb0e862，Boot 与前轮两项摘要相同。各自工具均为新 worker ead508cd0cdd302105418c4890add675a0565803c8befca3f1b8941b406d0033。
- cargo t ace-av 两段准备 / 执行 89.170 / 514.95s（0 / 1），发现 3.233s、运行 509.227s。P/fav9r 2635/2642，原条件排除 1、未运行 0。原归档 7 项串行 10.59s 首次诊断 3 项因未带 rustup 工具链环境而在运行库身份拒绝，不能替代。按 rustup show active-toolchain 还原 RUSTUP_TOOLCHAIN 再重放 21.40s，内部 17.659s，同 7 项原因全部复现，nextest 退出 100。高精度小数 2 秒执行超时。1286 shard 5 和 1278 两项在 std::decimal 字节 7246 处拒绝 else if（1466），装配面语法只收块。1235 V03 的 API 参考少 8 项（1466 的 3 项舍入标记与 1480 的 5 项异步接口）。httpclient_1184 的 1369 用例 A2PY 报 l2_out 读已移动，1466 在 RecordCtor 写入 moved_locals 的分支传播待验证。1147 旧拒控要求禁止 f64，1448 后实际支持并返回 0。ct_cancel 的执行计数期望 1 实际 0，1478 已在执行前取消。
- cargo t ace-a2x ace-adapters 两段 74.130 / 188.70s（0 / 1），发现 6.524 / 0.314s、运行 172.627 / 6.782s。P/fa2x9r 728/729、131/131，分别排除 15、6，未运行 0。boundaries::manifest_face_only_sanctioned_dependencies 拒绝 1499 引入的 a2x-rust 对 ace-native 的开发依赖，归档单例 8.87s 退出 100 复现。各组 child_validation 有效。以上归因基于源码对照，未在 3425d10ce6 独立重跑，不作基面豁免，不修改题面和限额。产品修复按仓约另案。


### T-07、T-08 · 2026-12-28 Windows 候选 8fdf05c4f1 的静态交接与语料

- 四个工具相关源文件或测试配置相对 fee692ff36 变动。复核 CLI（SHA-256 f627e42fa97ecfcb1c78acedffee4f21e407a9913a48f12f18b986f27a34887e）、M4CE、既有 SDK、AA2R 快照及运行时，身份未变。发射器已重编，P/bundle9.py 复用未变输入，以 8fdf05c4f1 冻结并重建 P/x64-app-bundle-r9，39.29s。清单 SHA-256 77b072b9b52527e81b5033689ca51fd9eb46b04e83a9081e970fa73e61de225b。verify_elf_bundle.py 3.09s，104 文件、17 个 EM_X86_64、0 链接，制备和验证均退出 0。错摘要与旧提交分别按预期退出 1（0.15 / 0.15s）。六样例五路径重放 27.632s 退出 0，30/30、同架构 ELF 格式拒控 6/6。来宾未执行，动态库解析未实证，D 尚未授权。
- P/cl9.py 本轮离线冻结 25.646s，Gen1 643.860s，均退出 0。P/cl14plus9.py 对 P/t05/cl-r9/gen1-e8wwr7zm 比对 Spark 1509，47 文件、821 行、14 字段差 0，实跑 752、复用 0，646 PASS、4 FAIL、102 named_gap、69 无配对。原 1143 的 116 项逐一映射，37 PASS、4 FAIL、75 named_gap，源与 oracle 变化 0。自动确认 11/110/23 拒控均未执行，27 个诊断分类和 67 个 Python 边界仍单列。
- P/ntfs-deps9.json 记录 NTFS 原地压缩闲置的 P/target/debug/deps，限定单硬链接、无 reparse point 的 1379 个编译中间文件，12,176,262,107 字节。逐文件 SHA-256 复核 1379/1379，未删除。P/ntfs-cache.json 另记 P/target/debug/incremental 的 78,674 件 NTFS 压缩。自动审批拒绝删除该缓存及空的 D:/autostack/.wt/fix-1526-parser-lock 组目录，两处保留。


### T-02、T-06、T-08 · 2026-12-29 领取 UI-298 并核验 8fdf05c4f1 的固定点

- Windows 前一晚 P/bootstrap-r9/windows-bootstrap.json（SHA-256 40755540e920773c2a630766044a8bdf3a419f681132baff0ed1e9807baef5fb）普通链退出 0，6481.228s，Gen3 Compiler 编译 2992.873s、Boot 2555.657s。P/win-c1-r9/three-path-recovery.json（aef7ba768699b0147156348b8eafe7bc63a44f91df782bf6aee0ea82f63213b6）独立三路恢复 6849.676s、另以 --validate-receipt 复核 9.417s，二者退出 0。上一版 ACE、零 Auto 和冻结 RACE 的三个独立父件均按真实摘要准入。逐文件重算四路共 8 对 Gen2 / Gen3 原始 PE 与 8 对 s.abc，全部逐字节一致，摘要同上次 Gen2 记录。C-03 此版通过，保留前版失败。
- Gen2 语料 P/t05/cl-r9/gen2-yrv7erw5 在原 25s 编译窗口整条 1165.31s 退出 1（内层 101）。实跑 752、复用 0，643 PASS、4 FAIL、102 named_gap、3 adapter_error、69 无配对。与 1509 逐行差 3，均在 1143 的 116 项内，源与 oracle 未变。av.parity.1124 的 json-dynamic-tree、json-encodable-schema、json-csv-packages 分别 25.017393 / 25.014556 / 25.010618s 超时。C-07 不放行。AV 和 A2X 的 8 项回归由 [1531](1531-windows-av-a2x-regression-repair.md) r1 设计稿承接，尚未批准实施。
- 已核 UI-298 r2 归档及主线合入，未重复取号。语言与 Parser 分别锁 8fdf05c4f1d34649b5a01694b6c1a4d0d79da9df、ec94e23571cce8c454720160e29eb6a81109a027，1526 专树 UI 由 05c8068f5 更新至 96fa0d27b24f7e8576779241d3edcab74831af14（实现 fb2de6eb6、4dc5bf427）。核 11 个变更文件、三项规范。P/station-c/input-ui298.json 摘要 ca12a58340d4c929cdd632098a81a4372eb0485a801f2b5ddaab9bc56b95f277。UI-298 自身通过的 WM_LBUTTONDOWN/UP 模式仅作管线诊断。原生 SendInput、声明符号与生产诊断按本案分别复验。旧 A/B 交接身份不变，C-12 尚未签发。

### T-02、T-04、T-06、T-08 · 2026-12-29 UI-298 原版复验与 M4CE 准入修复

- 以语言 8fdf05c4f1、UI 96fa0d27b2 和 Parser ec94e23571 为 r9，沿用上条 P 内输入。原 UI-298 已交付，不重复取号。Windows 专树离线 locked 构建 age_renderqueue + plan169_age_renderqueue 4.394s，示例 SHA-256 e859f7bf554fc6c83282252f7b42a089e2937989b5ce77d5f9aee3fbf610c420。auto-lsp --lib 25/25（命令 27.257s，测试 0.03s）。同机 desktop-ac-roots 等编译占用使最后一轮联合制备等候约 26 分钟，不计入用例耗时。
- P/sdkwork/c10-298/run.py 和 audit.py 核三种独立前端、工具和制备内容，cp.exe 不在 PATH，未强加替代。原 UI-290/295/291/296 各 10/8/10/8，LSP/AGE/tools/PLAN-169 各 12/61/2/3，合计 114/114（过滤 16，无早退，制备 201.984s、命令 41.775s、测试 33.08s）。原始 IDE 由 9/14 到 11/14，整轮 537.558s 退出 1。14 个独立进程均退出、未强清、未改盘。direct 和 dotted 两端均核实际悬停签名和定义 URI。flat 的 RACE 冒号仍报 source.syntax，package 的 pac 由 RACE 报 source.unsupported、M5PS 报 source.syntax.5/8/9。cross 仅能证明符号，v4 仍有同类差异。nested 是拒控。与 UI-298 SD-298-02 对照，保留原分母。audit.json SHA-256 9fc9c2382db1ada8a07d4c096790cebd60403febe512e2062d2c01e6aebab099。
- P/sdkwork/ide298-extra-1 用 util.hello 和 desk.util.hello 验证 5 轮编辑、UTF-16、悬停及原文件跳转，RACE、M5PS 共 4/4。另行对照的 M4PC 两例均在第二次发布处 9.106/9.103s 超时，强制回收后 Job 活动数 0，快照留存，未计通过。P/sdkwork/ide298-edges-1 另核两个合法正例和七项观察。util/hello.at 与 util/hello/mod.at 共存时跳到 util.at，use util.missing 后调用 hello 仍可跳到 util.at，无导入时无跳转。需由 UI 方复核歧义及导入范围，未把观察项计入通过。
- 真窗使用原生 SendInput，不停止 ToDesk 或其他工具。P/sdkwork/desktop298-sendinput1～3 保留前台焦点丢失等失败。第 4 轮调用 UI 原有 verify_rq.focus，复用同摘要 32d8a5e8 的 M4CE 副本，13/13 同轮通过，耗时 13.223s。两轨 direct/rq 都观测 WINIT 按下及释放、pose 和事件数 0→1，各变化 15314 像素，四组两帧比对差均为 0，hold-camera 为 0，drop-input、断连、legacy、旧 host 拒控通过。AACE 后端 aace-checked/ace-av，m4ce_witness=true。summary.json SHA-256 1fcf7ce5c4b882fd1a219cad643ed66a4627d8d2a4fb8e4ec7864d5538de981a。
- 原包指纹负控等 11/11 通过。另将独立副本 compile.manifest 的 frontend_mode 改为 invalid，旧程序仍输出 application-0.json 和首帧，12.121s 被外层终止。M4CE prepare 逐字段准入仅 6/18。依 T-02 修复公共读取及制备收据、缓存来源的前端核验，补正例和拒控，修订 C-10 手册。提交 31482ab2fa24f12301b385a1f2fa583cefcca906 已 rebase 并推送 plan-1526-dev，未合主线。cargo check --offline --locked -p ace-aac-syntax-conformance --example m4-checked-events --lib 退出 0（98.511s），同范围 test 制备 3.940s、命令 0.692s，库 8/8、示例 10/10。新增 producer_refuses_inconsistent_frontend_before_publishing_identity 单跑 0.7123s 含 Cargo（测试报告 0.01s）。最终工具 7cf3b52856de0040b998422af450d90b1b56ca22dc0869c4a1d37164a334c1e7，P/sdkwork/m4-admit-r10-final 18/18。首次扩展相机探针的临时目录重名，在发起请求前退出。隔离输入和输出后 desktop298-neg-r10-final 13/13（2.090s），清单与收据改动都在建窗前拒绝，无子进程残留。第 5 轮真窗两条 AACE 均过，RACE 两项失焦或指针改变，未以第 4 轮代签。
- r9 的 Gen3 语料 P/t05/cl-r9/gen3-s0xfavab 在原 25s 窗口全量运行 1009.690s 退出 1（内层 101），实跑 752、复用 0。644 PASS、4 FAIL、102 named_gap、69 无配对、2 adapter_error。逐行对照 1509 的 14 列，差异是 av.parity.1124.json-encodable-schema 25.0319905s 与 av.parity.1368.json-dup-type-and-recovery 25.0186624s，前者属于 1143，116 项源码与 oracle 无变化。C-07、C-10、同版签收仍有缺口。生产默认 RACE，C-12 未签发，未启动 D。

### 2026-12-30 · 最终独立复审与归档（合入主线 `21f77a3c35`，由 PLAN-1532 在 `cb0a036d0a` 完成 C-10/C-12 闭环）

- **主线合入**：`plan-1526-dev` 已快进合入 `master@21f77a3c35`（完整包含 `PLAN-1531` 全部功能修复）；随后 `PLAN-1532` 收尾提交合入 `master@cb0a036d0a5a5a06720e992f0a5eacd1c185b3f2`（配合 `auto-ui@9f4b22b56f20f24a7c9a2d38013f8eec62136895`、`auto-parser@ec94e23571cce8c454720160e29eb6a81109a027`）。
- **C-10 最终复验**：无 ToDesk 遮挡桌面下原生 `SendInput` 单轮 **13/13 PASS**（`desktop298-sendinput-1532-r3`，`14s`，退出 0，`all_passed=true`，`sendinput_full_pass=true`，`diagnostic_only=false`，4 组像素比对差均为 0；`summary.json` SHA-256 `454ec52cda16e6645ada35bd205b4d086a2a85f51076e73f882cef3f962bb286`）。
- **C-11 / C-12 与最终收据**：`x64-app-bundle-final`（`bundle-manifest.json` SHA-256 `3f55d32e450143cbbc4f926ce6327f839fa37379ac806b4684a2648b702fa734`，104 文件、17 个 `EM_X86_64` ELF、0 符号链接，`verify_elf_bundle.py` PASS）；`C-12` 绑定 Spark 重签交接清单（SHA-256 `6aade6e6f003815b667698ae163a899e10f6673edcd11fe467e3d50bc3ee4522`）。最终收据 `station-c-windows-final.json`（SHA-256 `1f02940d80a464e2082d244b805fad7a176b8528247785042b005f04743efe24`，`C-01..C-12` 全部 `PASSED`，`passed=true`，`station_d_authorized=true`，`unresolved_diff=0`，`silent_fallbacks=0`）在 Windows 与 Spark 双端通过 `m85_cd_windows_handoff.py --validate-c-receipt`（0 违例）。
- **红线与不变量核验**：生产默认保持 `RACE`、5 份盘上手写语法源码 0 字节未改、`aace-module-dependencies.py --check --check-m8-isolation` 0 违例；`PLAN-1526` 随 `v0.6-M8.5` 正式归档至 `docs/plans/archive/`。

## 10. 待澄清事项

- T-01 由语言仓核对冻结版与现行 Windows 实现，确定受影响上游重验范围。涉及改变固定点判据或跨仓协议的决策，先提交设计复核，沿用现行验收条件直至确认。
- T-02 由认证负责人追溯 1143 余项。首轮 77 项有逐名或规则依据，2 项推定，37 项缺唯一 ID。拿到原始依据或完成可复核映射后再关闭。
- T-04、T-06 由 Parser、UI 对应负责人提供同版提交或确认已有支持范围。外仓待交期间可推进独立任务，签发前必须核对实际采用版本。
