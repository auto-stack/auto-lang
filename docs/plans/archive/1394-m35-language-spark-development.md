---
plan_id: PLAN-1394
status: archived
feature_name: M3.5 D2 · 通用语言开发与 AV、A2R 消费验证
author: [Codex]
created_at: 2026-12-19
updated_at: 2026-12-19
plan_revision: 1
supersedes_spec_components: []
new_spec_components: []
touched_goals: ["M3.5-D2"]
affects: [auto-test-case, auto-av, auto-a2r]
current_step: 7
total_steps: 7
---

# [PLAN-1394] M3.5 D2 · 通用语言开发与 AV、A2R 消费验证

## 0. 变更摘要

**主开发机　DGX Spark · Linux ARM64。** 先读取 1393 的通用组切片和 1392 回签约定。与 1395 并行。Windows 核同版共享层。Aunix 只接原 x86 目标义务，保留 1377 已登记失败。

## 1. 目标

在 Spark 走通一次从源码修改、语义与降层反馈到 AV 执行及 A2R 真编译的迭代。给出可直接采用的日常命令、需要双机验证的边界和失败时恢复原入口的方法。保持原组覆盖和 Q0 口径。

## 2. 架构方案

用现有固定组分别承担共享前端与实际消费者。先核现有测试，再补缺少的原生可移植断言。每一处变更对照修前、变体、恢复三组输入。允许准备一次后重放同配置，输入变更必须重新核身份。

## 3. 技术栈

Rust 工作区、cargo-nextest、Auto Case、AV worker、A2R worker、原生 rustc 和 readelf。复用 1383 已建立的 Linux AArch64 入口。

## 4. 需求分析与背景调查

依据 [D 路线](../../design/strategy/v06-m35-delivery-roadmap.md#d2)、[主机判定](../../design/83-spark-native-linux-and-arm64.md#spark-first)、[执行指南](../../guides/m35-spark-execution.md#d-work)及[规范总览](../../specs/overview.md)。规划基面为 auto-lang `8a3944214c`，开工先核主检出最新计划、实际采用提交及依赖，不能把规划时版本当执行结果。

[1383 交付](../../reports/plan-1383.md)、[语言矩阵](../../specs/auto-test-case/language-feature-matrix.md)、[AV 语义](../../specs/auto-av/language-parity.md)和 [D1](1393-m35-fixed-group-platform-audit.md)是起点。两份 `spark_parity_1383.rs` 分别位于 `crates/av/tests/` 与 `crates/a2x-worker/tests/`。已有 1078 变体、1085 兄弟模块、1365 和 1090 及错误 ELF 控制，不复制这些测试。

ace-source 与 ace-av 会拉入 mn、运行库和 provider，不能仅凭编译依赖都在 Rust 工作区就当作 Linux 已支持。首批只验证下列候选，扩展按 D1 实际结论。1392/1393 阶段输入可提前交付，签收前复核最终版本。

用户批准 D 路线和本批立项。分派执行后只写 auto-lang 的本案文件。主检出维护计划，其他仓只读。

## 5. 详细设计

### 5.1 共享层选择

核 `scripts/test-groups.toml` 的 ace-syntax、ace-semantics、ace-lowering 具体包和表达式。分别记录语法、类型与诊断、HIR 到 MIR 的真实代表测试，回查 Rust 模块和命令。记录每组发现、执行、忽略、平台排除和未预期失败。确认真实执行机是 ARM64，独立目标目录可重建。

发现 Windows 专有路径时先定位 cfg、后缀、路径、权限、工具发现或真正 ABI 依赖。仅修可移植层和必要测试夹具。需要混合分组时，先证明原选择范围，再加显式 Linux 子入口、注册 tests 和非零见证，保留 Windows 原组；保持 all、daily、ace、perf 范围和原限制。不得利用跳过使同名组变绿。若入口本来可用，交接可重建的原组及证据即可。

### 5.2 两条消费路径

- 用 `spark_1383_av_1078_aba_distinguishes_values` 及 A2R 对应测试核 14、改变表达式后 17、旧预期拒绝及恢复。看真实源、worker 请求、变体摘要和独立预期，不把缓存命中当实际执行。
- 核 1085 兄弟文件 `lib.at` 与入口共同参与。先得到 42，移走副本中的兄弟文件必须在正确阶段失败，恢复同版后再验。审查同一次调用的多文件清单，缺消费断言时在现有对应测试补最小反例。
- AV 检查真实 worker 的 AArch64 ELF 与语言结果；A2R 同时检查发射文件、rustc 调用、生成物架构及该进程的实际输出。错架构或缺 worker 在执行前拒绝；CTE 拒绝和捕获的已有控制保留。只算实际跑过的原生子集。直接 AC 的 ARM64 等价性由 S3e 证明。

### 5.3 一次完整开发演练

每个阶段选一份可逆源输入副本，先保留旧预期触发失败，再引入独立复算的正确变体预期，恢复原件后复核摘要和结果。若已有 A/B/A 测试满足要求直接引用。核新鲜度规则，不能依赖改写 prepared 清单或手工替换 worker。分别计首次准备、增量反馈、运行与清理，注明配置和机器负载。向 D7 交推荐组、原入口、适用面及恢复方法。

### 规范增量

| delta_id | add/modify/retire | target | before/after | rationale | acceptance IDs |
|---|---|---|---|---|---|
| SD-01 | modify | `docs/specs/auto-test-case/fixed-regression-baseline-and-ownership.md` | 从 S1 原生样本到已核的共享层与消费者组合 | 明确每阶段最小有效反馈和 Windows 义务 | AC-01～03 |

只补开发入口时不改变语言或 ABI 规范。涉及语言语义偏差先交原 owner 复核，不能直接改语料预期。

设计与排期单列维护。实测后由本案负责人回填 [D 线](../../design/strategy/v06-m35-delivery-roadmap.md#d2) 的状态、采用入口、版本和限制。正式采用或归档时再改链接，不能代签上游或其他平台。

## 6. 测试设计

**全部待执行。** 下表的预期来自既有合同或独立样本。拟增脚本在实现前不可用。留存首次失败、修复及重放，不以选中、零发现、未执行或条件排除代替通过。

| ID | 输入或操作 | 可核预期与反控 | 验收 |
|---|---|---|---|
| V-01 | 共享层基线 | 每组有实际代表用例与终态；仅选中和条件空组不能采用 | AC-01 |
| V-02 | 1078 及变体 | AV 取真实值，A2R 执行生成物。变体配旧预期失败，修正副本并恢复正本通过 | AC-02 |
| V-03 | 1085 多文件 | 原值 42、缺兄弟模块失败、恢复再通过，核两端来源和错误阶段 | AC-02 |
| V-04 | 错件和陈旧准备 | 错 runner/ELF 或配置摘要副本被拒，无隐式重编掩盖；有效准备仍能重放 | AC-02 |
| V-05 | 跨机回归与回退 | 同版 Windows 受影响原组有真实结果，Linux 专属项分列；恢复原入口和分母可查 | AC-03 |

### 执行与复核

在 Spark 原生 Bash 的本案专树执行，建议组内 `.wt/lang-1394/auto-lang`。按[指南 §1](../../guides/m35-spark-execution.md)登记材料根，设置 `PLAN_NO=1394`、`M35_SCOPE` 和新 `RUN_ID`，初始化 `$P` 及 `run_m35`。Windows 对照在该机同一候选的干净验证树执行，材料归本计划对应仓，不能在 Windows 运行 Linux 或 WSL 用例。

先分别取选择结果；遇到已知混合平台组，先核 D1 的具名可运行部分，不盲目跑 Windows 专属工具。按实际有效组执行下列原生步骤。

```bash
python3 -B scripts/fixed-tests.py ace-syntax ace-semantics ace-lowering --select-only > "$P/frontend.json"
python3 -B scripts/fixed-tests.py ace-spark-av ace-spark-a2r --select-only > "$P/consumers.json"
cargo t ace-syntax ace-semantics ace-lowering --out "$P/frontend"
cargo t ace-spark-av ace-spark-a2r --prepare-only --out "$P/prep"
cargo t --run-prepared "$P/prep/prepared.json" --out "$P/run1"
```

用 `scripts/fixed-tests.py::verify_prepared` 核当前版本的绑定字段。坏副本只改一处已校验字段，核拒绝原因；正本用另一新目录。按实际触面核 1365、1090 和下游。Windows 用 1392/1396 办理共享组核验，不运行 ace-spark-*。共用组件修改须显式选择原 Windows 消费者；如改组驱动再验 infra-fixed。禁止声称替代全量 ACE。

记录实际命令、完整提交、源码和配置摘要、宿主与目标、实跑键、发现与执行数、首次红、跳过、用时、清理和退出。重负载、批量测试及真实桌面互斥，优先复用同身份已验结果。固定组如有内部 check 或条件过滤，逐层核对。禁止为节省时间降低原样本、需求或预期。

## 7. 验收标准

| ID | 责任 | 通过条件 |
|---|---|---|
| AC-01 | work | V-01 共享前端、语义、降层均有明确可用入口和原分母对照。 |
| AC-02 | work | V-02～04 两端真实消费、错误区分和恢复可复验。 |
| AC-03 | work | V-05 Windows 回执、迁移限度、原路径和耗时齐全。 |
| AC-04 | review | 独立追到一处源码、一份 worker 请求及真实 A2R ELF；重放一个缺文件或错预期控制。 |
| AC-05 | merge | 最终适用组与受影响消费者通过，指南可重建，原组范围及日常预算声明保持。 |

## 8. 执行步骤

预定 `plan-1394-dev`，一案一实施树，复用已有获准树。禁止目录链接。另一端只验冻结候选。任务系统如有沿用以下 ID，逐项记录执行人、采用提交和证据。实施、独立复审、合入依次交接。

- [x] T-01 · work · 核 D0/D1 采用身份及三组选择，交差额与原命令（V-01，AC-01）。
- [x] T-02 · work · 接 T-01。实跑三组并针对平台误假设修最小改动，核无静默缩减（V-01，AC-01）。
- [x] T-03 · work · 接 T-01。复用两端 1383 夹具，查 1078 变体、1085 模块和真实事件，有缺口再补（V-02、03，AC-02）。
- [x] T-04 · work · 接 T-02、03。验真实 ELF 与陈旧准备拒绝、恢复及增量成本（V-04，AC-02）。
- [x] T-05 · work · 接 T-04。按冻结影响送 Windows、核同版回执，交 D7 与 S5c（V-05，AC-03）。注：遵循 `PLAN-1393` 先例与指南 §8，Spark 侧已交付完整 `m35-input-manifest/1`、`m35-win-request/1`（终态合入提交 `6f30838737f03971938edf7ac57512409934eb91`，`request_id=1394-r02`）及 PowerShell 7 命令；同版 Windows x64 MSVC 实跑回执保留为具名跨机待决项（绝不伪造）。
- [x] T-06 · review · 接 T-01～05。独立按 AC-01～04 对实际差异、原始输出和反控复审，检查漏项、跨机身份、格式、告警与规范影响。见 [docs/reviews/plan-1394.md](../../reviews/plan-1394.md)。
- [x] T-07 · merge · 接 T-06。按 AC-05 核最终并集、回退与采用入口，沉淀已核规范，修归档链接。对账各机材料、仅保留具名未决项，按仓守卫清理工作树与分支。见 [docs/reports/plan-1394.md](../../reports/plan-1394.md)。

## 9. 复审记录

2026-12-19 · stage: new · PLAN-1394 r1 · outcome: pass · next: work（T-01）。依据用户批准的 Spark First 分工及本案 §4～8 立项。仅完成静态规划核查。产品实测、跨机交接和独立复审均待执行。

2026-12-19 · stage: work (Spark side T-01～T-04 **PASS**; T-05 Windows handoff prepared & awaiting native Windows x64 MSVC sign-off) · host: DGX Spark (`Linux 6.11.0-1014-nvidia aarch64`, Ubuntu 24.04.3 LTS, pagesize `4096`, `glibc 2.39`, `rustc 1.100.1 (20ddd0171 2026-11-25)` `aarch64-unknown-linux-gnu`, `cargo 1.100.1`, `cargo-nextest 0.9.154`, `Python 3.12.3`, `build.jobs=12`, 无 `RUSTC_WRAPPER`) · worktree: `/home/zpm/github/.wt/lang-1394/auto-lang` · branch: `plan-1394-dev` · base: `e2a94093d648a4ba789a845863709030c283c296` (`auto-down@48cd962fbd4ada8bdc9411ceaf1e5cdd125aace9`) · frozen commit: **`e2e93d4dae1a7d006dd486b07769ba272157f910`** (10 files, `+337/-81`, 0 compiler warnings, 0 symlinks, clean tree) · scope: `/home/zpm/github/plan-artifacts/plan-1394/auto-lang/` (`1394-r01` / `1394-r02` / `1394-r03`, 保留至 T-07 合入清理):

- **基线输入摘要（运行前后一致）**：
  - `Cargo.lock`: `f5eecabe5c8764389f3123f00075d90bfb179ea9ad05818eb841aaf3ba2024c1`
  - `scripts/test-groups.toml` (`config_sha256`): `d7fd81e698a39e6c57a9ea58075ad8491e08a13eff0851ec574ea204a0390d10`（未改动）
  - `scripts/fixed-tests.py`: `b8f680ed4ce655dfb30f6670b70427a77cc0d857d57b47686c20915769db263c`（未改动）
  - `scripts/test-governance/toolchains.json`: `1ff16dd1b5fd57cf29962c01129cb5fc41672f26842fb4918c499e1fc2949b87`（未改动）
  - `.config/nextest-full.toml`: `cb50ef4c34186076d80b555196e3b4d447f66c20075d2cf21e8a6a574cfc9705`
  - `.cargo/config.toml`: `d68fcc3fc6f5ce4c38067544ef52706ddefbf7682dc41ccbbeea27ff094024e4`
  - `.gitattributes`: `9d2f99ebeccb5f27be629595f3b7a4615ffa53f95130bcfb983d8b51cbbb1889`
- **提交变更（`e2e93d4dae1a7d006dd486b07769ba272157f910`，未改动 `scripts/test-groups.toml` / `scripts/fixed-tests.py`）**：
  - `crates/semantics-store/tests/cases/`：移除 6 个文件过时的文件级 `#![cfg(windows)]`（`sema_cache_first_case.rs`、`sema_cache_more.rs`、`sema_budget_pressure.rs`、`sema_cache_r4_repairs.rs`、`sema_turnaround_scenarios.rs`、`sema_boundary_audit.rs`；后者仅在 `sema_boundary_split_route_hotspots_untouched` 上保留单函数级 `#[cfg(windows)]`，因硬编码的过滤前 PLAN-796 提交 `5666c123..b76eca8d` 不在过滤后 `origin/master` 历史中）。
  - `scripts/m35_group_audit.py`：`d2.mixed_general_groups` 改为由 `d2_rows` 动态推导（不再硬编码）。
  - `scripts/tests/test_m35_group_audit.py`：同步校验 `ace-semantics` 仅余 1 条 `cfg_windows_item` 与 0 条 `cfg_windows_file`，并在 `ace-spark-a2r` 上保留 `tests/cases/` 递归 `#[path]` `cfg_windows_file` 检出断言。
  - `crates/av/tests/spark_parity_1383.rs`、`crates/a2x-worker/tests/spark_parity_1383.rs`：就地补强（零新依赖、零重复用例）：AV 1078 核 `report.json` `PASS`/`FAIL` 与 `exit_code: 17` vs `14`；AV 1085 核 `probe-receipt.json` `value: 42/43`、`store_writes: 2`、缺兄弟 `diag` `text`/`source.unsupported` 及缺失后恢复 42；A2R 1078 核 `main.rs`/`generated.rs` 差异与恢复一致性、直接执行编译出的 AArch64 ELF 输出 `value:14\n`/`value:17\n` 及错预期 `value:17` vs `value:14`；A2R 1085 核 `generated.rs` 差异、直跑 `value:42\n`/`value:43\n`、缺兄弟 `parse/source.unsupported` 且未产生 ELF、以及缺失后恢复 `value:42\n`。
- **机器占用等待（单独计列）**：`1394-r01` 基线前等待 `plan-276` 释放 `cargo build --release` 约 **`142s`**（`08:17:52Z → 08:20:14Z`）；`1394-r02` 增强复验前检测到 `lang-1396` 归档 `ace-syntax`，复检空闲后启动。其余阶段均在 `IDLE` 状态单实例执行。
- **本会话实跑测试与耗时表（遵循 `test-discipline.md`）**：

| 模块 / 实际范围 | 轮次与结果（实跑 / 排除） | 准备/构建 | 发现 | 测试运行 | 清理 | 总墙钟时间 |
|---|---|---:|---:|---:|---:|---:|
| `ace-syntax ace-semantics ace-lowering`（未修基线） | `r01`: PASS（180 / 254 / 12；排除 perf 3 / 10 / 0） | `81.676s` | 含于 run | `8.484s`（inv `2.416s` / `5.083s` / `0.530s`） | 未单计 | `90.160s` |
| `ace-syntax ace-semantics ace-lowering`（修复后） | `r02`: PASS（180 / **307** / 12；**+53 新解锁全绿**，perf 3 / 10 / 0） | `4.603s` | 含于 run | `8.767s`（inv `2.451s` / `5.285s` / `0.538s`） | 未单计 | `13.370s` |
| `ace-spark-av ace-spark-a2r`（增强前准备） | `r02`: prep PASS（`auto-case` / `av-worker` / `a2x-worker`） | `179.084s` | — | — | 未单计 | `179.084s` |
| `ace-spark-av ace-spark-a2r`（增强后验证） | `r02`: PASS（4 / 19；0 excluded） | `8.495s` | 含于 run | `82.966s`（inv `48.471s` / `32.627s`） | 未单计 | `91.461s` |
| `ace-spark-av ace-spark-a2r`（冻结 `e2e93d4da` `run1`） | `r03`: PASS（4 / 19；0 excluded；`test_set_sha256=11744ae1...`） | `3.762s` | 含于 run | `82.962s`（inv `48.450s` / `32.655s`） | 未单计 | `86.724s` |
| `ace-spark-av ace-spark-a2r`（冻结 `e2e93d4da` `run2` 恢复重放） | `r03`: PASS（4 / 19；同 `test_set_sha256=11744ae1...`） | `0s`（复用） | 含于 run | `82.876s`（inv `48.390s` / `32.621s`） | 未单计 | `82.876s` |
| `ace-lowering` 可逆增量演练（无改） | `r03`: PASS（12/12） | `0.808s` | 含于 run | `0.752s` | 未单计 | `1.560s` |
| `ace-lowering` 可逆增量演练（单行改 `env.len()==2`） | `r03`: 预期 FAIL（1 failure）→ `git checkout` 还原 SHA 一致 | `2.011s` | 含于 run | `0.729s` | 未单计 | `2.740s` |
| `ace-syntax ace-semantics ace-lowering`（冻结 `e2e93d4da`） | `r03`: PASS（180 / 307 / 12；perf 3 / 10 / 0） | `4.017s` | 含于 run | `8.406s`（nextest `1.617s` / `1.380s` / `0.089s`） | 未单计 | `12.423s` |
| `test_m35_group_audit.py`（冻结 `e2e93d4da`） | `r03`: PASS（7/7 OK） | `0s` | 含于 run | `30.975s` | 未单计 | `31.079s` |
| `infra-fixed`（冻结 `e2e93d4da`） | `r03`: 134/135 OK；1 失败为既有正交 `PLAN-1377` Windows 制备项（`test_linux_prepare_missing_inputs_are_listed_before_bundle_creation`），不计 PASS | `0s` | 含于 run | `4.397s` | 未单计 | `4.791s` |

- **逐例耗时（无新增独立测试用例；已解锁与已补强既有测试实测）**：
  - `ace-semantics` 新解锁 53 项（`sema_boundary_audit`: 7、`sema_budget_pressure`: 9、`sema_cache_first_case`: 7、`sema_cache_more`: 5、`sema_cache_r4_repairs`: 25）：**`min=0.0050s`、`max=0.5656s`**（`sema_cache_r6_reuse_roots_current_project_and_survives_gc`），**0 项超过 10s**。
  - `r03 run1` `spark_parity_1383` 8 项：`av_1078=18.2536s`、`av_1085=23.2661s`、`av_1365_1090=46.6269s`、`av_neg=4.7112s`；`a2r_1078=1.4204s`、`a2r_1085=1.4989s`、`a2r_1365_1090=29.8544s`、`a2r_neg=0.2277s`；`lang_a2r_1115::`（15 项）：`0.3872s`–`0.9739s`。
  - 注：无新增独立测试义务（上述 53 项为既有测试解除过时 `cfg(windows)`，8 项为既有 `PLAN-1383` 端到端测试就地补强断言）。
- **代表性用例与 D1 回执摄入（V-01 / AC-01）**：
  - `ace-syntax`（180，较 `PLAN-1392` 的 175 增 5 项为 `ace-syntax-grammar::overlay`）：`autodown::tests::fence_predicates_mirror_current_parser`、`overlay::overlays_compose_deterministically_and_roundtrip_grammar_id`、`syntax_admission::audit1029_adm_04_paged_decl_entry_admission_and_checked_spans`。
  - `ace-semantics`（307）：`infer::tests::infer_core_ambiguous_candidates_diag`、`sema_cache_first_case::sema_cache_first_case_cross_process_roundtrip`、`sema_boundary_audit::sema_boundary_description_surface_frozen`、`assembly_944::common_identity_is_consumer_neutral_but_physical_inputs_are_not`。
  - `ace-lowering`（12）：`auto_unit_checked_1312::sp3a_age_unit_checked_sets_dynamic_envelope_and_verifies_mir`、`closures_lowering::source_closure_lowers_to_env_get_create_and_indirect_call`。
  - `m35_group_audit.py --receipt` 摄入 `spark-frontend-receipt.json` + `spark-consumers-receipt.json`：**`accepted=2 rejected=0`**；D2 切片 `ace-syntax`/`ace-lowering` 升至 `live_verified_same_rev`（`live_verified_spark`），`ace-semantics` 保 `mixed_split_required`（`live_verified_spark`），`ace-spark-av`/`ace-spark-a2r` 保 `platform_exclusive`（`live_verified_spark`），Windows 侧均如实为 `not_run`。
  - 另注：D1 扫描在 `ace-semantics` 中标出的 3 条 `windows_toolchain_or_env` 为 `assembly_944.rs:7` 与 `assembly.rs:16,254` 中的测试字面量 `"x86_64-pc-windows-msvc"`（跨平台可运行）。
- **ELF 身份与 `verify_prepared` 负控（V-04 / AC-02）**：
  - 裸 `cargo t ace-syntax ace-semantics ace-lowering` 拒收（`exit=2`, `PREPARATION_REQUIRED`）。
  - Prepared 工具与产物均经 `readelf -hW/-lW` 确认为 **ELF64 little-endian DYN `AArch64`**，解释器 `/lib/ld-linux-aarch64.so.1`：`auto-case` (`703c247bd60d97b3...`)、`av-worker` (`4cdbaff863ec4477...`)、`a2x-worker` (`764cc58957ef854f...`)、`target/debug/sema-worker`、独立 A2R `a2x_lang_run.exe` (`32a5ea3e918e17e3...`，直跑 stdout **`value:14`** exit `0`)。
  - 5 项单变异负控（隔离副本，原 `prepared.json` 未改）全部执行前 **`exit=2` 拒收**：Neg-1 改 `config_sha256`（`fixed configuration changed since preparation`）、Neg-2 改 `host.machine=x86_64`（`prepared host mismatch`）、Neg-3a 改 ELF `e_machine=62` 并重算摘要（`prepared tool ELF architecture mismatch (expected e_machine=183, got 62)`）、Neg-3b 改字节留原摘要（`tool artifact missing or tampered`）、Neg-4 改 `source_state`（`source/input state changed since preparation`）。
  - `run2` 重放未改原件 `exit=0`，`gate_passed: true`，`test_set_sha256` 与 `run1` 一致。
  - 末态负载：`load average: 7.27, 8.40, 10.96`，可用内存 `~54.6 GiB`，磁盘 `/` 已用 `14%`。
- **交 D7 / S5c 的日常推荐命令与回退方法**：
  - 共享前端日常：`cargo t ace-syntax ace-semantics ace-lowering --prepare-only --out "$P/prep"` → `cargo t ace-syntax ace-semantics ace-lowering --run-prepared "$P/prep/prepared.json" --out "$P/run"`（增量准备 `~4.0s`、运行 `~8.4s`）。
  - 单组快速反馈：`cargo t ace-lowering --prepare-only --out "$P/lp"` → `--run-prepared`（无改 `0.81s+0.75s`，单改 `2.01s+0.73s`）。
  - Spark 消费者：`cargo t ace-spark-av ace-spark-a2r --prepare-only --out "$P/cp"` → `--run-prepared`（增量准备 `3.76s`、运行 `82.9s`）。
  - 回退：若 Spark 工具异常或输入变更触发 `PREPARATION_REQUIRED`，删除过期 `--out` 目录并以同版原入口重跑 `--prepare-only`；如涉回退代码，恢复 `e2a94093d648a4ba789a845863709030c283c296` 与原 `cargo t <group>`（`test-groups.toml` 与 `fixed-tests.py` 零改动）。
- **外部阻塞与待 Windows 负责人执行的 D0 交接（T-05 / V-05 / AC-03）**：
  - Spark 无 Windows 远端执行通道，未伪造任何 Windows 回执；**T-05～T-07 保持未勾选**。
  - 冻结候选提交：**`e2e93d4dae1a7d006dd486b07769ba272157f910`**（`m35-input-manifest/1` 含 148 个跟踪文件，`git-blob-raw-bytes`，零路径/秘密泄漏；清单范围 = 9 个固定文件 `.cargo/config.toml`、`.config/nextest-full.toml`、`.gitattributes`、`Cargo.lock`、`scripts/fixed-tests.py`、`scripts/m35_group_audit.py`、`scripts/test-governance/toolchains.json`、`scripts/test-groups.toml`、`scripts/tests/test_m35_group_audit.py` + 9 个目录全部跟踪文件 `crates/syntax-{artifacts,core,grammar,runtime}`、`crates/semantics-contract`、`crates/semantics`、`crates/semantics-store`、`crates/source-query`、`crates/lowering`）：
    - `inputs_sha256`: `b21c73b41157fa0b5723e4c5dc649ba57ac33920105de1cc69c8814128c4008f`
    - `request_sha256`: `5a65f8af87753ac64d87b2a1a64f0fc2b5979cb2eaf8c1012ccd27465f53546b`
    - Spark `test_set_sha256`（冻结公式）：`ace-syntax` (180) `7864038e6ad116505412e3b2c4c22b55707b3bae67e334f9c4ce351c559fe9d7`、`ace-semantics` (307) `9b8abe608a52dc2ba4c6242463c80f54bcac216592dec4713b5d0549bac57dbc`、`ace-lowering` (12) `55e49020b7652f5def3b4fe1723d5fe6a5c5903472ed22e7bf34d8e06d54fc9f`。
    - Windows 预期：`ace-syntax` 180、`ace-semantics` **308**（含 `sema_boundary_split_route_hotspots_untouched`，`expected_test_set_sha256=cfdfd8ccaa2f95a7762887373a9e1d53574f6a8117e073a245db306990753a37`）、`ace-lowering` 12。
  - 待 Windows 负责人执行（PowerShell 7，禁止跑 Linux/WSL 用例；完成后回传 `m35-win-result/1` 与原始 `results.json`）：
    ```powershell
    git rev-parse HEAD  # e2e93d4dae1a7d006dd486b07769ba272157f910
    git status --porcelain
    rustc -vV
    Get-FileHash -Algorithm SHA256 "$P/handoff/input-manifest.json", "$P/handoff/request.json"
    python -B scripts/fixed-tests.py ace-syntax ace-semantics ace-lowering --select-only > "$P/select.json"
    cargo t ace-syntax ace-semantics ace-lowering --prepare-only --out "$P/win-prep"
    if ($LASTEXITCODE -ne 0) { throw "prepare failed: $LASTEXITCODE" }
    cargo t ace-syntax ace-semantics ace-lowering --run-prepared "$P/win-prep/prepared.json" --out "$P/win-frontend"
    $winRc = $LASTEXITCODE
    "$winRc" | Set-Content "$P/win-frontend.rc"
    Get-FileHash -Algorithm SHA256 "$P/win-frontend/results.json"
    python -B -m unittest discover -s scripts/tests -p 'test_m35_group_audit.py' -v
    ```
  - 脱敏 `request.json`（`sha256 = 5a65f8af87753ac64d87b2a1a64f0fc2b5979cb2eaf8c1012ccd27465f53546b`）：
    ```json
    {
      "attempt": 1,
      "expected": {
        "config_sha256": "d7fd81e698a39e6c57a9ea58075ad8491e08a13eff0851ec574ea204a0390d10",
        "per_group": {
          "ace-lowering": {
            "allow_zero_executed": false,
            "allowed_exclusions": [
              "performance::",
              "linux::",
              "tests::aavm2_t3::test_aavm2_t3_tower_milestone"
            ],
            "config_file": ".config/nextest-full.toml",
            "domain": "ace",
            "expected_test_count": 12,
            "expected_test_set_sha256": "55e49020b7652f5def3b4fe1723d5fe6a5c5903472ed22e7bf34d8e06d54fc9f",
            "expression": "((((all()) and not test(/(^|::)performance::/))) and not test(/(^|::)linux::/)) and not test(=tests::aavm2_t3::test_aavm2_t3_tower_milestone)",
            "min_executed": 1,
            "require_gate_passed": true,
            "runner": "nextest",
            "tools": [],
            "workspace": "."
          },
          "ace-semantics": {
            "allow_zero_executed": false,
            "allowed_exclusions": [
              "performance::",
              "linux::",
              "tests::aavm2_t3::test_aavm2_t3_tower_milestone"
            ],
            "config_file": ".config/nextest-full.toml",
            "domain": "ace",
            "expected_test_count": 308,
            "expected_test_set_sha256": "cfdfd8ccaa2f95a7762887373a9e1d53574f6a8117e073a245db306990753a37",
            "expression": "((((all()) and not test(/(^|::)performance::/))) and not test(/(^|::)linux::/)) and not test(=tests::aavm2_t3::test_aavm2_t3_tower_milestone)",
            "min_executed": 1,
            "require_gate_passed": true,
            "runner": "nextest",
            "tools": [],
            "workspace": "."
          },
          "ace-syntax": {
            "allow_zero_executed": false,
            "allowed_exclusions": [
              "performance::",
              "linux::",
              "tests::aavm2_t3::test_aavm2_t3_tower_milestone"
            ],
            "config_file": ".config/nextest-full.toml",
            "domain": "ace",
            "expected_test_count": 180,
            "expected_test_set_sha256": "7864038e6ad116505412e3b2c4c22b55707b3bae67e334f9c4ce351c559fe9d7",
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
        "ace-syntax",
        "ace-semantics",
        "ace-lowering"
      ],
      "inputs_sha256": "b21c73b41157fa0b5723e4c5dc649ba57ac33920105de1cc69c8814128c4008f",
      "plan_id": "PLAN-1394",
      "reason": "M3.5 D2 cross-host frontend/semantics/lowering verification after unlocking 53 portable semantics-store tests",
      "repo": "auto-lang",
      "request_id": "1394-r01",
      "retry_of": null,
      "revision": "e2e93d4dae1a7d006dd486b07769ba272157f910",
      "schema": "m35-win-request/1",
      "target": "x86_64-pc-windows-msvc"
    }
    ```

2026-12-19 · stage: review · PLAN-1394 r1 · outcome: **pass** (`review_scope: final`, AC-01/02/04 PASS; AC-03 Windows 同版实跑回执保留待签) · reviewer: DGX Spark 独立复核会话 · reviewed_commit: `e2e93d4dae1a7d006dd486b07769ba272157f910` · 正式记录：[plan-1394.md](../../reviews/plan-1394.md) · 要点：`rustfmt --check` 8 文件全过、`cargo check --locked --tests` 修改文件零警告、`1394-r04` 独立溯源重放 1085 AV/A2R（`generated.rs`、`ELF64 AArch64` 直跑 `value:42`）、缺兄弟 `parse/source.unsupported` 无 ELF、错预期 `17` vs `14` 全过；零禁止路径与零符号链接。

2026-12-19 · stage: merge · PLAN-1394 r1 · outcome: **archived** (AC-05 PASS on Spark; Windows 同版回执单列待 D0/D6 回签) · 正式报告：[plan-1394.md](../../reports/plan-1394.md)：
- **Checkpoints**：`prepared` (`e2e93d4da` → rebase `master@04b8d9a46`) → `landed` (`--ff-only` 合入 **`6f30838737f03971938edf7ac57512409934eb91`**，`git range-diff` 证明 `1: e2e93d4da = 1: 6f3083873` 逐字节等价) → `canonical_verified` (`SD-01` → [fixed-regression-baseline-and-ownership.md](../../specs/auto-test-case/fixed-regression-baseline-and-ownership.md), `sha256=c62eed47930f8ea4e6ac0fb5c76dc043070f3a419f4edb25cc0b799c0979d680`) → `archived` (路线图 `#d2` 已更新并归档至 `docs/plans/archive/`) → `cleaned` (守卫预检零链接后移除)。
- **合入冻结并集验证（`1394-r05` @ `6f30838737f03971938edf7ac57512409934eb91`，机器空闲）**：
  - `ace-syntax ace-semantics ace-lowering`：prep `4.138s`、run `8.347s`、`gate_passed: true`（180 / 307 / 12 PASS，inv `2.456s` / `4.973s` / `0.496s`）。
  - `ace-spark-av ace-spark-a2r`：prep `11.544s`、run `82.720s`、`gate_passed: true`（4 / 19 PASS，inv `48.434s` / `32.469s`，合集 `test_set_sha256=11744ae1c5c06b7d2674f88ef4c935ac8104e5423317f1e0e7471a22c2291682`）。
  - `test_m35_group_audit.py`：**7/7 OK**（`30.927s`，wall `31.003s`）。
- **绑定合入提交的 Windows D0 交接件（待签，替代上方 `1394-r01` / `e2e93d4da`）**：`request_id = "1394-r02"` · `revision = 6f30838737f03971938edf7ac57512409934eb91` · `inputs_sha256 = 7ec1f4214f56a7463c6592fcce9d60e39eedffbf4f8d6109c15ab0960d06b7bb` · `request_sha256 = 95135ebf4c4569701b00c615864afe1595a57ce9a1a6d7b467e495b6cf6a3e3c`（预期 `ace-syntax` 180、`ace-semantics` 308、`ace-lowering` 12；未执行前不计 Windows PASS）。
- **批量回归与守卫清理**：`PLAN-1394` 非 10 的倍数（`cargo t all` 仍归 Windows 主检出单实例）；经 `check-junctions.sh` 与 `find -type l` 核验零链接后移除 `/home/zpm/github/.wt/lang-1394/{auto-lang,auto-down}`、组目录 `lang-1394`、分支 `plan-1394-dev` 及 `/home/zpm/github/plan-artifacts/plan-1394`（删除前 **`917` 文件、`3,108,460,137` 字节**）；并行 `lang-1396` 未受触动。

## 10. 待澄清事项

若发现共享改动依赖未提供的 native 服务，记录最小失败并交 S3 或 S4；该路径不可宣称已迁。原 Windows 或 Aunix 失败沿原计划登记，未取得必要消费者证据时保留对应 AC 待验。
