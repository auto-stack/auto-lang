---
plan_id: PLAN-1395
status: executing
feature_name: M3.5 D3 · AAC 支撑包、前端与增量开发迁移
author: [Codex]
created_at: 2026-12-19
updated_at: 2026-12-19
plan_revision: 2
supersedes_spec_components: []
new_spec_components: []
touched_goals: []
affects: [auto-ac, auto-test-case, auto-av]
current_step: 0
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

依据 [D 路线](../design/strategy/v06-m35-delivery-roadmap.md#d3)、[主机判定](../design/83-spark-native-linux-and-arm64.md#spark-first)、[执行指南](../guides/m35-spark-execution.md#d-work)及[规范总览](../specs/overview.md)。规划基面为 auto-lang `8a3944214c`，开工先核主检出最新计划、实际采用提交及依赖，不能把规划时版本当执行结果。

阅读 [Design 59](../design/59-aac-native-bootstrap-and-compiler-subject.md#spark-first-aac)、[AAC 路线](../design/strategy/aac-delivery-roadmap.md#hosts)、[前端](../specs/auto-ac/aac-source-frontend.md)、[增量](../specs/auto-ac/aac-incremental-driver.md)和[认证](../specs/auto-ac/aac-certification.md)。以 D1 七个相关组为范围，先核其配置、target、feature、预制条件和真实发现数。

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
3. 新入口优先使用已有独立覆盖面。若原 ace-aac-syntax 会混入 Windows 预制项，新增显式组 `ace-spark-aac-frontend`，仅选 portable_frontend，all=false，不改原测试条件和默认集合。先约 1393 和 1394 的分组写入时序。只有在实测发现非零才能推荐该入口。普通 AV 测试不依赖 AAC1046_NATIVE_DIR、AAC1053_GEN1_DIR 或 PE。记录实际运行数和耗时，遵守现有预算，禁止通过无限增大 AV_BUDGET 过关。

### 5.3 对端与后续

按 2026-12-19 用户裁定，沿用 1394 做法，Spark 独立验收后归档。Windows 负责人在同一提交复核新增可移植样本，单列待回签，收到实跑证据前不得记通过。若改共享前端、预制接口或 native 文件，按原 1046/1053 说明重新准备并跑受影响 Windows 组，保留真实工具身份。未触及 PE 链则列明证据范围。列出 Host、Bridge、CTE、Gen1 各入口的现有 cfg、实际请求和消费者、工具格式、平台假设、对应 S3c/S3d/S4 依赖及最小失败，交 D4。禁止将部分 AV 通过升级为 Gen1 或完整自举结论。

### 规范增量

| delta_id | add/modify/retire | target | before/after | rationale | acceptance IDs |
|---|---|---|---|---|---|
| SD-01 | modify | `docs/specs/auto-ac/aac-source-frontend.md` | 标明 AV 反馈入口和真实 Windows 驱动各自验证范围 | 避免零例或调用 Rust 参考自证 | AC-01、02 |
| SD-02 | modify | `docs/specs/auto-ac/aac-incremental-driver.md` | 记录同源冷暖、失效、恢复及平台边界 | 保留原 store 契约 | AC-03 |

本案不改变 `aac-certification.md` 的正式裁定。

设计与排期单列维护。实测后由本案负责人回填 [D 线](../design/strategy/v06-m35-delivery-roadmap.md#d3) 的状态、采用入口、版本和限制。正式采用或归档时再改链接，不能代签上游或其他平台。

## 6. 测试设计

**执行中。** 下表的预期来自既有合同或独立样本。拟增脚本在实现前不可用。留存首次失败、修复及重放，不以选中、零发现、未执行或条件排除代替通过。

| ID | 输入或操作 | 可核预期与反控 | 验收 |
|---|---|---|---|
| V-01 | 七组实际覆盖 | 区分原生/可移植、Windows 限定与条件空集，零例无法签收 | AC-01 |
| V-02 | 支撑包 | 摘要与编码对照真实参考字节，变一字节、截断或超预算可区分 | AC-01 |
| V-03 | 前端 AV | 合法输入逐字节一致，缺闭合符有定位，修改 token 配旧预期失败，恢复成功 | AC-02 |
| V-04 | 增量 | 实际 3→4，缺名修复、错误回滚、冷暖结果一致，计数器证明路径 | AC-03 |
| V-05 | store | 错误身份或坏页被拒，未污染有效 store，正本可恢复 | AC-03 |
| V-06 | 平台边界 | 准备同版 Windows 对照交接，实跑另签。误选 Windows 原生入口不能充 Spark 通过，D4 缺口可复现 | AC-01、02、03 |

### 执行与复核

在 Spark 原生 Bash 的本案专树执行，建议组内 `.wt/lang-1395/auto-lang`。按[指南 §1](../guides/m35-spark-execution.md)登记材料根，设置 `PLAN_NO=1395`、`M35_SCOPE` 和新 `RUN_ID`，初始化 `$P` 及 `run_m35`。Windows 对照在该机同一候选的干净验证树执行，材料归本计划对应仓，不能在 Windows 运行 Linux 或 WSL 用例。

先确认 D1 的采样条件。静态选择不要求预制 Windows 工件。

```bash
export AUTO_PLAN_ARTIFACTS="$P"
python3 -B scripts/fixed-tests.py ace-aac ace-aac-host ace-aac-bridge ace-aac-syntax ace-aac-incremental ace-aac-gen1 --select-only > "$P/aac-select.json"
python3 -B scripts/fixed-tests.py case-aac-gen1-language-parity --select-only > "$P/gen1-select.json"
cargo t ace-aac --out "$P/support"
cargo t ace-aac-incremental --out "$P/incremental"
```

新增 target 后先用 `cargo test --locked -p ace-aac-syntax-conformance --test portable_frontend -- --list` 核发现，执行拟增 `cargo t ace-spark-aac-frontend --out "$P/frontend"` 或记录已核等价入口。增加分组须补 infra-fixed，Windows 另验同一可移植 target。不得在 Spark 伪跑 PE 驱动或为日常测试偷加完整自举。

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

- [ ] T-01 · work · 接 D1 切片，列七组实际 target、环境和排除，核 cfg 差异（V-01，AC-01）。
- [ ] T-02 · work · 接 T-01，核 support、编码和拒绝控制（V-02，AC-01）。
- [ ] T-03 · work · 接 T-01、02，复用或登记 AV 前端 target，补真实正反例与固定入口（V-03，AC-02）。
- [ ] T-04 · work · 接 T-01。核实际增量、store 失效与恢复，和 T-03 可独立推进（V-04、05，AC-03）。
- [ ] T-05 · work · 接 T-02～04，复核 Windows 适用原组和交接件及 D4 前置，冻结覆盖边界（V-06，AC-01～03）。
- [ ] T-06 · review · 接 T-01～05。独立按 AC-01～04 对实际差异、原始输出和反控复审，检查漏项、跨机身份、格式、告警与规范影响。缺项退回对应任务，§9 记录 reviewer 和冻结提交。
- [ ] T-07 · merge · 接 T-06。按 AC-05 核最终并集、回退与采用入口，沉淀已核规范，修归档链接。对账各机材料、仅保留具名未决项，按仓守卫清理工作树与分支。

## 9. 复审记录

2026-12-19 · stage: new · PLAN-1395 r1 · outcome: pass · next: work（T-01）。依据用户批准的 Spark First 分工及本案 §4～8 立项。仅完成静态规划核查。产品实测、跨机交接和独立复审均待执行。

2026-12-19 · stage: work · r2（用户授权执行并调整 V-06、AC-02/05 及 T-05，Spark 验收后归档，Windows 实跑回签单列待验）。r1 原件 SHA-256 `01c4bdb25fdd4bc567743c87d294827bcbc94a9897db9cb9bf96e38353556545`。Codex 在 `~/.codex/worktrees/lang-1395/auto-lang`，分支 `plan-1395-dev`，采用/回退基面 `2a482ac0232924811eaaf6a190bafbf2e69fc23a`，同组 auto-down 只读 `48cd962fbd4ada8bdc9411ceaf1e5cdd125aace9`。1393、1394 已归档，1396 独立。材料映射 `~/autostack/plan-artifacts/plan-1395/auto-lang`。DGX Spark（DMI NVIDIA_DGX_Spark）、Ubuntu 24.04.3、rustc 1.100.1、nextest 0.9.154，编译/运行 `aarch64-unknown-linux-gnu`，无桌面依赖。Cargo.lock SHA-256 `f5eecabe5c8764389f3123f00075d90bfb179ea9ad05818eb841aaf3ba2024c1`。

## 10. 待澄清事项

若缺少可独立调用的前端样本，先查 AV 装配和输入格式。涉及扩展语言能力、引入新原生服务或改变持久化格式时交 AAC 负责人，未获证的项仍待验。D4 的实现另行立项。
