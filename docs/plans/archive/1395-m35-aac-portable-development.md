---
plan_id: PLAN-1395
status: archived
feature_name: M3.5 D3 · AAC 支撑包、前端与增量开发迁移
author: [Codex]
created_at: 2026-12-19
updated_at: 2026-12-19
plan_revision: 2
supersedes_spec_components: [docs/specs/auto-ac/aac-source-frontend.md, docs/specs/auto-ac/aac-incremental-driver.md]
new_spec_components: []
touched_goals: [GOAL-002, M3.5-D3]
affects: [auto-ac, auto-test-case, auto-av]
current_step: 7
total_steps: 7
---

# [PLAN-1395] M3.5 D3 · AAC 支撑包、前端与增量开发迁移

## 0. 变更摘要

**主开发机　DGX Spark · Linux ARM64。** 与 1394 并行，接 D1 的 AAC 切片。Windows x64 MSVC 维护既有原生驱动与 PE 认证。无需等待 S3d 即可在 Spark 核可移植开发入口。

## 1. 目标

交付 Spark 可重建的 AAC 支撑包、Auto 源码前端最小 AV 执行及增量恢复验证。逐组区分实际 Auto 主体、Gen0、Rust 参考与原生服务。形成 D4 的输入清单。保持 1143 的分母、缺口和既有 Windows 认证。

## 2. 架构方案

先验证当前源和独立参考，再把被 Windows 集成测试包裹的可移植样本单独注册。用真实 Auto 模块、AV、Rust 参考和增量 store 形成最小反馈。原生可执行文件、Host、Bridge 和完整 Gen1 留给 Windows 及后续 D4。

## 3. 技术栈

Auto 源、Rust、Cargo、nextest、AV、编译器摘要与持久 store。Windows 使用原有 MSVC 与原生预制入口。禁止跨机复用可执行文件、临时缓存和未核的预制目录。

## 4. 需求分析与背景调查

依据 [D 路线](../../design/strategy/v06-m35-delivery-roadmap.md#d3)、[主机判定](../../design/83-spark-native-linux-and-arm64.md#spark-first)、[执行指南](../../guides/m35-spark-execution.md#d-work)及[规范总览](../../specs/overview.md)。规划基面为 auto-lang `8a3944214c`，开工先核主检出最新计划、实际采用提交及依赖，不能把规划时版本当执行结果。

阅读 [Design 59](../../design/59-aac-native-bootstrap-and-compiler-subject.md#spark-first-aac)、[AAC 路线](../../design/strategy/aac-delivery-roadmap.md#hosts)、[前端](../../specs/auto-ac/aac-source-frontend.md)、[增量](../../specs/auto-ac/aac-incremental-driver.md)和[认证](../../specs/auto-ac/aac-certification.md)。以 D1 七个相关组为范围，先核其配置、target、feature、预制条件和真实发现数。

- `tests/aac-support/src/lib.rs` 提供 support_modules、run_av 与 run_program，`tests/incremental/tests/real_flow.rs` 和 store.rs 已有真实执行及恢复控制。
- `tests/aac-syntax/tests/conformance.rs` 有 Windows x64 条件，semantic_conformance 也有 Windows 条件。`tests/aac-syntax/Cargo.toml` 设置 autotests=false。只放新文件或看包构建成功可能得到零例。
- `crates/aac-bridge/src/execution.rs`、桥集成测试、`tests/aac-host/tests/host_files.rs` 及 `tests/aac-gen1` 存在真实平台要求。不能删 cfg、伪造 PE 或把桥返回的 unsupported 计为真实执行。

用户批准 D 路线和本批立项。分派执行后只写 auto-lang 的本案文件。主检出维护计划，其他仓只读。

## 5. 详细设计

### 5.1 清单和两条现成路径

将 D1 清单映射到组、Cargo target、cfg、工具和执行主体。在 Spark 先核 `ace-aac`、`ace-aac-incremental`。对照 `tests/aac-support/tests/conformance.rs` 的 v01_digest_vectors、v02_identity_report、v04_admission_before_allocation 等，复核 Auto 真实输出字节、分段一致性和拒绝原因。若失败先复现并区分路径、字节序、宽度和预算。只修可移植性问题，保留协议和原向量。

按 `real_flow.rs` 的 v04_body_edit_b3 / b4 复核实际执行从 3 到 4，v04_missing_name_then_add、v04_bad_edit_then_repair、v01_real_session_counters 区分重新计算、真正复用和错误回滚。`tests/incremental/tests/store.rs` 覆盖 v02_identity_binding、v02_page_checksum 和 admission。用隔离副本做旧身份、坏页、恢复后的正确结果，不能改写历史 store。以同输入冷构建作独立参照。

### 5.2 真正可运行的 AAC 源码前端样本

1. 查 `tests/aac-syntax/src/lib.rs` 的 syntax_av_modules、product_from_files、run_case。追到 `aac/syntax/syntax_smoke.at` 的 lex_case、parse_case 和 decode_truncated_case，确认可用 profile、固定输入、返回字节和错误格式。检查非 Windows 编译是否引用 native 模块，不假定全部可用。
2. 有等价可移植 target 时复用；没有则拟增 `tests/aac-syntax/tests/portable_frontend.rs` 并在 Cargo.toml 显式登记。按已有三段模块名和真实调用构造最小合法/非法源码，例如一个带返回值的函数和删去闭合符的副本。按实际 profile 的已验证样例定稿。必须经 Auto 前端和 AV 得到词法或语法结果，与已有 Rust 参考或手算的独立规范结果逐字节核对。错误输入检查阶段、位置和恢复。修改一个实际 token，让旧预期确实失败。
3. 新入口优先使用已有独立覆盖面。若原 ace-aac-syntax 会混入 Windows 预制项，新增显式组 `ace-aac-frontend`（D0 §8.2 禁止 Windows 接收 `ace-spark-*`，此组两端共用），仅选 portable_frontend，all=false，不改原测试条件和默认集合。先约 1393 和 1394 的分组写入时序。只有在实测发现非零才能推荐该入口。普通 AV 测试不依赖 AAC1046_NATIVE_DIR、AAC1053_GEN1_DIR 或 PE。记录实际运行数和耗时，遵守现有预算，禁止通过无限增大 AV_BUDGET 过关。

### 5.3 对端与后续

按 2026-12-19 用户裁定，沿用 1394 做法，Spark 独立验收后归档。Windows 负责人在同一提交复核新增可移植样本，单列待回签，收到实跑证据前不得记通过。若改共享前端、预制接口或 native 文件，按原 1046/1053 说明重新准备并跑受影响 Windows 组，保留真实工具身份。未触及 PE 链则列明证据范围。列出 Host、Bridge、CTE、Gen1 各入口的现有 cfg、实际请求和消费者、工具格式、平台假设、对应 S3c/S3d/S4 依赖及最小失败，交 D4。禁止将部分 AV 通过升级为 Gen1 或完整自举结论。

### 规范增量

| delta_id | add/modify/retire | target | before/after | rationale | acceptance IDs |
|---|---|---|---|---|---|
| SD-01 | modify | `docs/specs/auto-ac/aac-source-frontend.md` | 标明 AV 反馈入口和真实 Windows 驱动各自验证范围 | 避免零例或调用 Rust 参考自证 | AC-01、02 |
| SD-02 | modify | `docs/specs/auto-ac/aac-incremental-driver.md` | 记录同源冷暖、失效、恢复及平台边界 | 保留原 store 契约 | AC-03 |

本案不改变 `aac-certification.md` 的正式裁定。

设计与排期单列维护。实测后由本案负责人回填 [D 线](../../design/strategy/v06-m35-delivery-roadmap.md#d3) 的状态、采用入口、版本和限制。正式采用或归档时再改链接，不能代签上游或其他平台。

## 6. 测试设计

**已执行，原验证设计见下表，结果见 §9。** 下表的预期来自既有合同或独立样本。执行使用下方准备命令和 §9 的冻结并集。留存首次失败、修复及重放，不以选中、零发现、未执行或条件排除代替通过。

| ID | 输入或操作 | 可核预期与反控 | 验收 |
|---|---|---|---|
| V-01 | 七组实际覆盖 | 区分原生/可移植、Windows 限定与条件空集，零例无法签收 | AC-01 |
| V-02 | 支撑包 | 摘要与编码对照真实参考字节，变一字节、截断或超预算可区分 | AC-01 |
| V-03 | 前端 AV | 合法输入逐字节一致，缺闭合符有定位，修改 token 配旧预期失败，恢复成功 | AC-02 |
| V-04 | 增量 | 实际 3→4，缺名修复、错误回滚、冷暖结果一致，计数器证明路径 | AC-03 |
| V-05 | store | 错误身份或坏页被拒，未污染有效 store，正本可恢复 | AC-03 |
| V-06 | 平台边界 | 准备同版 Windows 对照交接，实跑另签。误选 Windows 原生入口不能充 Spark 通过，D4 缺口可复现 | AC-01、02、03 |

### 执行与复核

在 Spark 原生 Bash 的本案专树执行，建议组内 `.wt/lang-1395/auto-lang`。按[指南 §1](../../guides/m35-spark-execution.md)登记材料根，设置 `PLAN_NO=1395`、`M35_SCOPE` 和新 `RUN_ID`，初始化 `$P` 及 `run_m35`。Windows 对照在该机同一候选的干净验证树执行，材料归本计划对应仓，不能在 Windows 运行 Linux 或 WSL 用例。

先确认 D1 的采样条件。静态选择不要求预制 Windows 工件。

```bash
export AUTO_PLAN_ARTIFACTS="$P"
python3 -B scripts/fixed-tests.py ace-aac ace-aac-host ace-aac-bridge ace-aac-syntax ace-aac-incremental ace-aac-gen1 --select-only > "$P/aac-select.json"
python3 -B scripts/fixed-tests.py case-aac-gen1-language-parity --select-only > "$P/gen1-select.json"
cargo t ace-aac ace-aac-incremental --prepare-only --out "$P/inc-prep"
cargo t ace-aac ace-aac-incremental --run-prepared "$P/inc-prep/prepared.json" --out "$P/inc"
```

新增 target 后先用 `cargo test --locked -p ace-aac-syntax-conformance --features portable-frontend --test portable_frontend -- --list` 核发现，按 §9 先准备再执行 `ace-aac-frontend`。增加分组须补 infra-fixed，Windows 另验同一可移植 target。不得在 Spark 伪跑 PE 驱动或为日常测试偷加完整自举。

记录实际命令、完整提交、源码和配置摘要、宿主与目标、实跑键、发现与执行数、首次红、跳过、用时、清理和退出。重负载、批量测试及真实桌面互斥，优先复用同身份已验结果。固定组如有内部 check 或条件过滤，逐层核对。禁止为节省时间降低原样本、需求或预期。

## 7. 验收标准

| ID | 责任 | 通过条件 |
|---|---|---|
| AC-01 | work | V-01、02 每组边界和支撑包结果可核。 |
| AC-02 | work | V-03、06 有真实 Auto 前端和独立预期、负控和 Windows 同版交接，Windows 实跑单列。 |
| AC-03 | work | V-04、05、06 增量及恢复可信，D4 有可操作交接清单。 |
| AC-04 | review | 独立追踪 Auto 源到 AV 及参考实现，排除参考自证、零例或伪装原生。 |
| AC-05 | merge | 冻结受影响组、对端交接状态和 SD 实际落点，保留 Windows 认证与回退入口。 |

## 8. 执行步骤

预定 `plan-1395-dev`，一案一实施树，复用已有获准树。禁止目录链接。另一端只验冻结候选。任务系统如有沿用以下 ID，逐项记录执行人、采用提交和证据。实施、独立复审、合入依次交接。

- [x] T-01 · work · 接 D1 切片，列七组实际 target、环境和排除，核 cfg 差异（V-01，AC-01）。
- [x] T-02 · work · 接 T-01，核 support、编码和拒绝控制（V-02，AC-01）。
- [x] T-03 · work · 接 T-01、02，复用或登记 AV 前端 target，补真实正反例与固定入口（V-03，AC-02）。
- [x] T-04 · work · 接 T-01。核实际增量、store 失效与恢复，和 T-03 可独立推进（V-04、05，AC-03）。
- [x] T-05 · work · 接 T-02～04，复核 Windows 适用原组和交接件及 D4 前置，冻结覆盖边界（V-06，AC-01～03）。
- [x] T-06 · review · 接 T-01～05。独立按 AC-01～04 对实际差异、原始输出和反控复审，检查漏项、跨机身份、格式、告警与规范影响。缺项退回对应任务，§9 记录 reviewer 和冻结提交。
- [x] T-07 · merge · 接 T-06。按 AC-05 核最终并集、回退与采用入口，沉淀已核规范，修归档链接。对账各机材料、仅保留具名未决项，按仓守卫清理工作树与分支。

## 9. 复审记录

2026-12-19 · stage: new · PLAN-1395 r1 · outcome: pass · next: work（T-01）。依据用户批准的 Spark First 分工及本案 §4～8 立项。仅完成静态规划核查。产品实测、跨机交接和独立复审均待执行。

2026-12-19 · stage: work · r2（用户授权执行并调整 V-06、AC-02/05 及 T-05，Spark 验收后归档，Windows 实跑回签单列待验）。r1 原件 SHA-256 `01c4bdb25fdd4bc567743c87d294827bcbc94a9897db9cb9bf96e38353556545`。Codex 在 `~/.codex/worktrees/lang-1395/auto-lang`，分支 `plan-1395-dev`，采用/回退基面 `2a482ac0232924811eaaf6a190bafbf2e69fc23a`，同组 auto-down 只读 `48cd962fbd4ada8bdc9411ceaf1e5cdd125aace9`。1393、1394 已归档，1396 独立。材料映射 `~/autostack/plan-artifacts/plan-1395/auto-lang`。DGX Spark（DMI NVIDIA_DGX_Spark）、Ubuntu 24.04.3、rustc 1.100.1、nextest 0.9.154，编译/运行 `aarch64-unknown-linux-gnu`，无桌面依赖。Cargo.lock SHA-256 `f5eecabe5c8764389f3123f00075d90bfb179ea9ad05818eb841aaf3ba2024c1`。

### Spark 核验过程

- 开工时 `CARGO_TARGET_DIR` 外置，选择器以 exit 2 拒绝，改回专树 `target`。首轮 `cargo t --list` 0.305s、六组及 Case 的 `--select-only` 0.068/0.070s。基面组表 SHA-256 `d7fd81e698a39e6c57a9ea58075ad8491e08a13eff0851ec574ea204a0390d10`。执行均用普通 test/dev 增量档、无 Windows 预制目录、无提高 AV_BUDGET。
- T-01/02 · `cargo t ace-aac ace-aac-incremental --prepare-only` 40.944s exit 2，`tests/incremental/src/lib.rs:103` 装配错误漏填 `PackageDiagnostic.function`（E0063）。按模块级错误补 `None`，重放准备 4.634s、`--run-prepared` 10.184s，exit 0。支撑 28/28（atom_data 17、conformance 11，6.146s），增量 20/20（3.618s）。`v01_digest_vectors` 对 14 个 SHA-256 和 8 个 BLAKE3 输入逐段核 64 字节 hex，另验分段与 2049 B 树；`v02_identity_report` 独立长度分帧，`v03_frame_bytes_match_reference` 为 5 载荷 × 11 种，含 NUL、UTF-8，变校验字节及截断拒绝，`v04_admission_before_allocation` 六码 `5,6,0,5,9,0`。入口 `tests/aac-support` 由 Gen0 装配 Auto 支撑包，AV 返回实际字节，Rust 独立算摘要和帧。
- T-01 · `d9df020b5db355811ed7ba010cf60e8775af0549`，`cargo t ace-aac-host ace-aac-bridge ace-aac-syntax ace-aac-gen1 --discover-only` 56.920s exit 1，逐组 21.581/20.682/10.184/4.217s，发现 8/1/0/编译失败。`cargo t case-aac-gen1-language-parity --discover-only` 43.374s exit 0，29 条 RUN 清单、执行 0。七组均为 `domain=ace`、`all=false`、`tools=[]`，前六组 nextest 默认 feature、`--lib --tests`（Bridge 只选 `--lib --test conformance`），Case 单独按 recipe 选。D1 静态分类不担保当前 feature、实跑和预制品。
- T-03 · `run_case` 最早返回 `app::paged_file source.module-missing std.sysplat_win`，去掉该文件后 `app::source_catalog source.module-missing std.file`。仅内存 AV 移除这两个无关模块，保留 native 源集合。再现 `compile_scanner mir.ownership-required`，去掉两处对整数的显式 move，保留 MIR 校验。首次解析（2.62s）实际与预期均 930 B，`main` 的 kind 为 1048672、参考为 1048670。运行 `generate-grammar`（0.340s）确认 8 个 profile 均过期，按 SD-01 对当前语法确定性重建全表，未改语法或迁就旧 token 编号。三例先过（5.06s）。增加截断反控并把错误和恢复合在同一 AV 程序，显式 feature 隔离旧 `--tests`，`--list` 4 例（2.742s），准备 1.012s、固定组实跑 5.623s，exit 0，逐例 2.619/2.688/4.310/1.349s（合法、改宽、缺括号恢复、截断）。
- T-03 · `infra-fixed` 首跑 5.074s exit 1，136 例中 `test_linux_prepare_missing_inputs_are_listed_before_bundle_creation` 在 Linux 先触发 Windows 主机检查。仅给该单测的 preparer 模块传入 Windows 平台名，原生产守卫和缺文件、禁止工具调用、禁止落包断言保持。独立回放 exit 0（单测 0.014s，整命令 0.134s），新选择器隔离断言 0.009s（整命令 0.115s），组重跑 136/136（执行 4.604s、墙钟 5.083s）。各轮未单独计量的清理包含在总时间中。

- T-04 · `cargo test --locked -p ace-aac-incremental-conformance --test session_restore` 2/2（首次 2.687s，增加坏页经 restore 的冷路验证、消除未用参数告警后 2.786s）。`--test real_flow v01_real_session_counters -- --exact` 1/1，0.28s、墙钟 2.869s。`compile_scalar_product` 累计 solver_runs/body_hits 为 3/0 → 3/3 → 4/5，编辑源另起会话 3/0。缺名 `source.module-symbol` → 42。原 Auto `store.at` 六轴及页键与独立 Rust BLAKE3 对照，准入/发布码 0..6、0..3。另经 AV 持久会话核 3 → true 拒绝（LanguageDiagnostics，原 Arc、源、3 保持）→ 4（仅装 d_b，a 代码 Arc 相同），同源冷值及重开 4。独立副本旧身份拒 1、纳入 0，回冷得 4、再开纳入 3 单元；另一副本修改 A09/d_b 首字节，ManagedStore 读报 ChunkAddressMismatch，restore 纳入 0、冷值 3，原库重开 manifest 命中且 3 单元纳入，与冷值 3 一致。AV 消费端恢复和 Auto 策略两项分开证明。

### T-05 · D4 输入与未迁范围

| 入口 | Spark 上的直接证据 | Windows 原链、D4 重验及依赖 |
|---|---|---|
| Host 1045 | `ace-aac-host` 8 个 conformance（Auto 计算、预算、字节、摘要及 Rust 折减对照），文件面未发现 | `host_files/host_sdk/host_diag` 以及 native 受 Windows x64 cfg 保护。以 `host_files::v01_module_read`（非 ASCII 路径、NUL）、`t03_process`、`native_exe_reduction` 验文件、进程和实际 mn 出口。S3c ELF 启动 → S3d 系统服务和集合运行时，SDK/库另核 S4。 |
| Bridge 1051 | `ace-aac-bridge` 仅 `protocol::build_budget_tests::build_budget_follows_the_abc_size_tiers`。另用本树 test rlib 构建隔离探针 2.252s，0.056s 调本机构建的 AArch64 ELF `ace-aac-bridge`。按 `crates/aac-bridge/tests/support/mod.rs` 的 fixture(false)（返回 7）→ encode_abc → request(mode, &mir, 1) → Client::run，NativeObjects、CompileTime 均 Admission / bridge.domains，payload=0。 | `execution.rs::run` 限 Windows x64 MSVC 及 Domains::windows，conformance 同 cfg。S3c 以真实对象、重定位与启动验 NativeObjects，S3d 验 NativeCollections/HostedCollections，外部 provider 到 S4。拒绝不证明发射。 |
| 1046/1047、CTE | 默认 `ace-aac-syntax` 在 Linux 0 例，`conformance` 限 Windows x64。单独加 `aac-semantics` 指定 `--test aac1050_mir -- --list` 2.904s 发现 103，实跑 0，该面消费 1047 预制驱动。`semantic_conformance` 限 Windows。 | `prepare-native` 生成 1046，semantic 模式生成 1047；`aac-ct-bootstrap` 的 ct 模式、`AAC1055_CT_NATIVE_DIR` 和 `ACE_AAC1055_BRIDGE` 连接 CompileTime。D4 先验标量 7 与取消、资源、下一请求，再接 S3d 宿主和 S4 外部绑定。 |
| Gen1 1053、Case | `cargo t ace-aac-gen1 --discover-only` 仍会在 `gen1-worker.rs:617,647` 报 E0282。非 Windows 分支在构造 Some 前返回，None 无法推出 foreign_art 类型。单独 `--lib -- --list` 2.638s 仅 2 例，并未执行。Case 仅有 language.suite.ad 的 probe/run、`ac-aac-gen1/native-run-v1` 29 条可选。 | 原形态为 `prepare-gen1`、`ACE_AAC_COLLECTIONS_LIB`、`AAC1053_GEN1_DIR`、manifest、compile/worker/bridge 和 PE。D4 先核 worker 非 Windows 类型与拒绝，接 S3c/S3d 后验编译、ABC 和 ELF，FFI 再接 S4。未变更 1143 分母、Windows 认证及自举结论。 |

### 冻结验证与交接

2026-12-19 · stage: work · PLAN-1395 r2 · outcome: pass（Spark，用户已将 Windows 回签单列） · T-01～05，AC-01～03 · next: review。实施父提交 `581bd5bb67e1393e9fcbd89207f08b1ea35843c7` 为 r2 簿记，冻结实现 `2284aa151f650f95003e68260144d2528ccea3d4`。工作树干净。r02 在空闲时按下列命令执行，准备和运行前均核全机进程，启动无需额外等待。此前探针与定向用例为 UI/OS 构建错峰，最长一次等待从 17:30:53 到 17:32:15，含静态核查。六组 199 通过，Rust 五组子项 valid、未执行和跳过均 0，infra 排除三项 drive_relative（extensionless_argv / paths / tool_environment）。exit 0，gate_passed=true，results.json SHA-256 `cfb21f039cab0dd303cda0cb682db29dc40c4838c57028415e0e4b87ca174370`。

```bash
groups=(ace-aac ace-aac-frontend ace-aac-incremental ace-aac-host ace-aac-bridge infra-fixed)
cargo t "${groups[@]}" --prepare-only --out "$P/prepare"
cargo t "${groups[@]}" --run-prepared "$P/prepare/prepared.json" --out "$P/verify"
```

| 组 | 发现 / 执行 PASS / 排除 | 组内墙钟，含发现和清理 | 执行 |
|---|---:|---:|---:|
| ace-aac | 28/28/0 | 6.141s | 4.943s |
| ace-aac-frontend | 4/4/0 | 5.302s | 4.314s |
| ace-aac-incremental | 22/22/0 | 3.963s | 1.627s |
| ace-aac-host | 8/8/0 | 1.118s | 0.511s |
| ace-aac-bridge | 1/1/0 | 0.506s | 0.003s |
| infra-fixed | 139/136/3 | 4.883s | 4.618s |

- 整命令 select 0.099s、准备 9.769s、运行 22.434s。准备未逐组分表，发现/清理未单计。`portable_frontend` 的 scalar_cst 2.654s、token_edit_invalidates_old_cst 2.677s、missing_close_reports_span_then_recovers 4.314s、truncated_scalar_program_is_refused 1.352s；`session_restore` 的 rejected_edit_preserves_snapshot_and_repair_reuses_caller 0.117s、stale_identity_and_corrupt_unit_do_not_poison_original_store 0.136s；v01_real_session_counters 0.284s，新增均 ≤10s。
- `generate-grammar` 0.345s，cmp 全表一致，SHA-256 `ced63c80bb5f3e0281864315841505c572a34d52dfbe5a76d5559a4c799f8824`。`python3 -B scripts/m35_group_audit.py --out ... --slices-dir ...` 5.289s，174 组（候选 44、混合 105、独占 15、未知 10），新增 candidate_runnable，`python3 -B scripts/tests/test_m35_group_audit.py -v` 7/7，31.378s。测试包无剩余告警，未改依赖和 workspace 的既有告警单列。5 个 Rust 文件 `rustfmt --check --edition 2021 --config skip_children=true` 和 `git diff --check master` 通过。
- Windows x64 MSVC 负责人按指南 §8.3 人工复核，下方为 D0 请求原件（UTF-8、LF、末尾 LF，SHA-256 `249aa1916518d4a93e7ac7ef11d84ccaf2654749d60c9ee8572ab630a1cd8fc8`）。清单按 §8.3 公式将 paths 设为 revision 的所有非 `docs/` 跟踪 blob（`git ls-tree -rz`，按路径排序，8466 项）；已生成，摘要在请求中。对端 **NOT_RUN，exit_code=null**，未代发、未代签。核准后只准备并重放这三组，验 test_set、计数和 result/results。共享 lexer 和 grammar 影响原预制身份，Windows 还须在独立空目录重新准备 1046、1047 semantic、适用 CT 和 1053，按原入口验 native、Gen1 和语言 Case，记录工具身份与实际执行数。禁止复用旧指纹预制目录。若回退，回到基面和其原配预制件，沿用原组，保留本案已知首红。SD-01、02 仅沉淀已验范围。

```json
{
  "attempt": 1,
  "expected": {
    "config_sha256": "2f9da79214a3ce067cbb3fb9e83559b7d4288b28cecb0d87813bddc824190eba",
    "per_group": {
      "ace-aac": {
        "allow_zero_executed": false,
        "allowed_exclusions": [
          "performance::",
          "linux::",
          "tests::aavm2_t3::test_aavm2_t3_tower_milestone"
        ],
        "config_file": ".config/nextest-full.toml",
        "domain": "ace",
        "expected_test_count": 28,
        "expected_test_set_sha256": "cbf695bfd668e8c7fd81ae03d9fae172157dcd7290254822a5f68c3ef043ba34",
        "expression": "((((all()) and not test(/(^|::)performance::/))) and not test(/(^|::)linux::/)) and not test(=tests::aavm2_t3::test_aavm2_t3_tower_milestone)",
        "min_executed": 1,
        "require_gate_passed": true,
        "runner": "nextest",
        "tools": [],
        "workspace": "."
      },
      "ace-aac-frontend": {
        "allow_zero_executed": false,
        "allowed_exclusions": [
          "performance::",
          "linux::",
          "tests::aavm2_t3::test_aavm2_t3_tower_milestone"
        ],
        "config_file": ".config/nextest-full.toml",
        "domain": "ace",
        "expected_test_count": 4,
        "expected_test_set_sha256": "792657a9da0111fabaeb55daca3060297855622ce8b2c421ad1b7952766bf09a",
        "expression": "((((all()) and not test(/(^|::)performance::/))) and not test(/(^|::)linux::/)) and not test(=tests::aavm2_t3::test_aavm2_t3_tower_milestone)",
        "min_executed": 1,
        "require_gate_passed": true,
        "runner": "nextest",
        "tools": [],
        "workspace": "."
      },
      "ace-aac-incremental": {
        "allow_zero_executed": false,
        "allowed_exclusions": [
          "performance::",
          "linux::",
          "tests::aavm2_t3::test_aavm2_t3_tower_milestone"
        ],
        "config_file": ".config/nextest-full.toml",
        "domain": "ace",
        "expected_test_count": 22,
        "expected_test_set_sha256": "8e6d9a4a9273540d0916431ca93db3acddd5f75606fee6bb82d769fb9bb7ae37",
        "expression": "((((all()) and not test(/(^|::)performance::/))) and not test(/(^|::)linux::/)) and not test(=tests::aavm2_t3::test_aavm2_t3_tower_milestone)",
        "min_executed": 1,
        "require_gate_passed": true,
        "runner": "nextest",
        "tools": [],
        "workspace": "."
      }
    }
  },
  "groups": [
    "ace-aac",
    "ace-aac-frontend",
    "ace-aac-incremental"
  ],
  "inputs_sha256": "850dc97a5c0e8accb9843c9ddb01d22a75f22c22db0badc3a149d605bf1f6c4c",
  "plan_id": "PLAN-1395",
  "reason": "M3.5 D3 portable AAC support, scalar frontend and incremental AV recovery",
  "repo": "auto-lang",
  "request_id": "1395-r01",
  "retry_of": null,
  "revision": "2284aa151f650f95003e68260144d2528ccea3d4",
  "schema": "m35-win-request/1",
  "target": "x86_64-pc-windows-msvc"
}
```

### 独立复审

2026-12-19 · stage: review · PLAN-1395 r2 · review_scope: final · outcome: pass · T-06、AC-01～04（Spark）。独立复审人 Codex /root/review1395，核实现 `2284aa151f650f95003e68260144d2528ccea3d4`，文档提交 `68e61d692966c30db0b7cde4e12434b3db0122ce`。见[正式复审](../../reviews/plan-1395.md)。复用 r02，独立重算输入、回执和请求 1.135s，卫生检查 0.156s、文档检查 0.015s。无须返工。Windows 未执行，原生缺口交 D4。下一步 T-07。

### 合入记录

2026-12-19 · stage: merge · PLAN-1395 r2 · AC-05 · [交付报告](../../reports/plan-1395.md)。冻结实现后仅新增 Review 和两份规范。专树 rebase 已是最新，`git merge --ff-only` 从 `581bd5bb6` 合到 `fc36279d1891262357fb7e725cd5a4ab714c4192`。SD-01 前端规范 SHA-256 `9c03d46000962dac6a20ef5522e6098d2f2e3274ae541efee2a850b08aacb61a`，SD-02 增量规范 `50f41b90f4a8fdaecff83d693d2b5ccf269befc72c39e5366eeaaf505628e6b8`，已核主检出一致。认证规范无变动，更新两份路线，登记 [D-1395-01](../KNOWN-DEBT-AND-RISKS.md)。

复审后在 `fc36279d1891262357fb7e725cd5a4ab714c4192` 对六组运行 `--prepare-only` 和 `--run-prepared`。
总计 199 例通过，3 例按 Windows 路径条件排除。选择 0.119s，准备 4.135s，执行命令 22.065s。
机器空闲，等待 0s。组内墙钟包含发现和清理，两者没有独立计量。

| 组 | 发现 / 通过 / 排除 | 测试耗时 | 组内墙钟 |
|---|---:|---:|---:|
| ace-aac | 28 / 28 / 0 | 4.952s | 6.137s |
| ace-aac-frontend | 4 / 4 / 0 | 4.347s | 5.352s |
| ace-aac-incremental | 22 / 22 / 0 | 1.622s | 3.899s |
| ace-aac-host | 8 / 8 / 0 | 0.499s | 1.068s |
| ace-aac-bridge | 1 / 1 / 0 | 0.005s | 0.491s |
| infra-fixed | 139 / 136 / 3 | 4.389s | 4.632s |

新增及加强用例的普通 test 档耗时均低于 10s。前端合法、改宽、缺括号后恢复、截断分别为
2.647377、2.702426、4.346145、1.345236s。查询计数、AV 回滚复用、旧身份与坏页分别为
0.279849、0.093445、0.120665s。Python 选择隔离、缺输入预检分别为 0.008914、0.013974s。
D1 审计另跑 7/7（31.378s），未计入六组。

r03 按 §9 同一命令并附 `--timings`，exit 0，gate_passed=true。results.json SHA-256 `146c8a3a023697a815d63293a0138301f16fb5b91b502c9648275dbfb1a3bd01`，与 r02 各组实际测试身份、执行与排除计数一致，核原始成功事件和子项状态。D0 请求绑定的 `2284aa151` 保持可达，非 docs 输入无差异。Windows 未取得回执，独立待签。归档提交 `47dd36408fe10e209c8cbd83e7c5e1cbe84c27a4`。

**T-07 完成，outcome: pass（Spark），7/7。** 核对 `git worktree list`、两树干净、合入祖先、只读依赖身份、目录归属、挂载点和可见进程。Linux 采用 1394 的 `scripts/check-junctions.sh` 及全深度 `find -type l`，两树和材料根均无链接。Windows 的 D 盘 PowerShell 守卫不适用于此 Spark 文件系统。首次 /proc 扫描遇 sshd 文件描述符权限限制，核对受保护进程名（sshd、ssh-agent、sd-pam、sd_espeak-ng-mb），其余无占用。
- `~/.codex/worktrees/lang-1395/{auto-lang,auto-down}` 分别移除 36,060 文件 / 12,356,697,214 B（含专树 target 21,257 文件 / 11,805,446,007 B，2.814s）、1,376 文件 / 27,489,546 B（0.034s）。合并分支与空组已删。未动其他在途组。
- `~/autostack/plan-artifacts/plan-1395` 含 r01～03、探针和 D0 原件，共 90,532 文件 / 1,359,561,057 B，已折叠摘要并删除（1.088s），更新同根 `.retention/policy.json`。无额外安装、分发或外置 target。nextest 临时解包已回收。Windows 此轮没有生成材料。D4 缺口及 Windows 请求可按 §9 重建，无材料留置。
- 自动批量判定从上次 `covered_commit=f9486f370d8944e70cfc6c3b94907d8dddef64d9` 起核归档历史。1370 已有批量收据，1380 按其 §9 归 Windows 主检出错峰处理。1395 未触发新十号或整条里程碑，未运行 `cargo t all`，未改批量收据。

## 10. 待澄清事项

若缺少可独立调用的前端样本，先查 AV 装配和输入格式。涉及扩展语言能力、引入新原生服务或改变持久化格式时交 AAC 负责人，未获证的项仍待验。D4 的实现另行立项。
