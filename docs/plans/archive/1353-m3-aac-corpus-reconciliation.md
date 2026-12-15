---
plan_id: PLAN-1353
status: archived
feature_name: M3 W1 A02 AAC 公共语言语料对账与自举输入交接
author: [Codex]
created_at: 2026-12-16
updated_at: 2026-12-16
plan_revision: 1
supersedes_spec_components: []
new_spec_components: []
touched_goals: []
affects: [auto-ac, auto-test-case]
current_step: 7
total_steps: 7
---

# [PLAN-1353] M3 W1 A02 · AAC 公共语言语料对账与自举输入交接

## 0. 变更摘要

W1 在 Windows x64 MSVC 上冻结当前公共语言语料（CL），用当前源码构建一份 Gen1，完整重放一次。把历史遗留、当前缺口、新增承诺及其原生服务依赖分开交接。Q1 结束并确认本计划后开始执行。

## 1. 目标

回答三个问题。哪些历史输入仍在，当前编译器在哪一阶段给出不同结果，M4～M7 需要哪些服务和验收样本。交付可由源码重建的差距清单，结论限于单代。禁止借此修改实现、语料、预期、跳过条件或认证范围。三代固定点、CS 模块认证和签发证书归 M7。

## 2. 架构方案

[1352 A01](1352-m3-language-feature-matrix.md) 负责公共 AV、AC、A2R 矩阵。本计划只写 AAC 观察。两计划先约定相同的源码提交、套件、夹具和预期身份，随后并行。交接键为 Case ID、Check ID、源码与预期摘要，另列后端、适用性和来源。W5 A09 按相同键回收增量。

历史对账从归档记录和 Git 树进入。当前对账由独立冻结清单和真实重放两路输入，逐行比较，最后把未通过项送达语言、宿主服务或语料责任方。

## 3. 技术栈

专属 Windows 工作树、PowerShell、仓内 Cargo 工作区及 MSVC。沿用 `auto-test-cases`、`ace-aac-gen1-conformance`、`ace-aac-bridge` 和原生静态运行库。只读观察目标 PE 的真实结果。Linux、WSL 和正式压力档均不在本次取证范围。

## 4. 需求分析与背景调查

- 立项依据为 [Design 78](../design/78-v06-aace-and-product-architecture.md#m3-aunix)、[W1](../design/strategy/v06-m3-delivery-roadmap.md#wave-1)、[版本路线](../roadmap-v0.6.md#v06-m3)及[模块总览](../specs/overview.md)的 [TestCase](../specs/auto-test-case/project.md) 和 [AC](../specs/auto-ac/project.md)。本轮授权为制定路线和计划。执行只涉及 auto-lang 的取证及文档交接。
- 规划基线 `41620c32d0`。执行时重新核对 Q1 收尾提交及 A01 源码身份。以实际内容为准，计划簿记导致的提交差异单独记录。已知入口已迁至根工作区，不能照抄历史 `experimental/ace` 路径。
- [1143 终验与清理](archive/1143-aac-cl-three-generation-certification.md)及[认证规范 §5](../specs/auto-ac/aac-certification.md)在 `bfda36bfd7` 记录 44 文件、715 行，624 必验由 508 PASS、8 FAIL、108 named_gap 组成，另有 91 no_paired_av_check。三代一致，父门仍返回 `cert.cl-incomplete`。原始材料已清理。历史 138 模块 CS 和旧版 551、645 行快照均不并入本次 CL。
- 当前入口为 `crates/auto-test-cases/src/ac_gen1.rs` 的 `gen1_cl_corpus_freeze`（2502）、`gen1_cl_matrix_replay`（2633）与 `ac_gen1_receipt.rs`。二者为显式 ignored 手工测试。固定组不会自动执行这两项。

## 5. 详细设计

**历史输入。** 用 `git ls-tree -r bfda36bfd7 -- crates/auto-lang/test/cases` 和 `git show bfda36bfd7:crates/auto-lang-core/src/test_cases/ac_gen1.rs` 核旧套件、默认规则与选行逻辑。只将所需旧语料和引用夹具按原相对路径导出到材料目录的 history 子目录，以相同冻结入口重建历史键。核旧语法、路径和规则是否仍可解析。若不一致，逐文件核对历史声明与差异，保留不能重建的数量、原因、责任及复核入口。重建只证明输入。无原始收据时，不能按同名、顺序、数量或今天的结果补造历史逐行状态。

按 1143 的 67 项 Python、26 项 objects-null、8 项 json-csv、1 项 AGE node-values、13 项 AAC 语言余量、1 项 `legacy.14_borrow.010_borrow_diff_types` 核对 116 项总账。91 个未配对项单列。每类标出有原文依据的对应项、仍无法配对的余额与来源。历史状态仅在有逐项依据时填写。当前输入按未变、源码或预期变化、新增、移除及待核改名分类。检查 A01 新增承诺是否已进套件，套件外样本列为待接入，保持原分母。

**当前输入。** `crates/auto-lang/test/cases/language.suite.ad` 经发现、应用默认值、筛选 AV 语言检查、解析源码和预期，生成 `cl-corpus-manifest.json`。一个 Case 可有多个 Check。没有匹配检查时记 `none`。仅 `declared_skip` 与 `no_paired_av_check` 排除在必验分母之外，逐项注明原因及是否应补对照。保留 Python 等已批准边界在原账中的真实状态。

**执行与判定。** 重放沿 `run_check_observed → pinned_worker → tests/aac-gen1/src/bin/gen1-worker.rs::run_chain`，由准备好的编译器与桥接服务生成并按预期运行或拒绝。检查实际阶段、返回值、输出、错误码及行内产物身份。预期拒绝须匹配阶段和诊断。核独立冻结文件、JSONL 行表和收据的唯一键集合、逐行适用性、输入、工具摘要和重新统计的数量。空摘要需按原协议查明原因，不能归为已证实的相同输入。

**交接。** 当前必验逐项保留 PASS、FAIL 或 named_gap。非通过项写入本计划 §7 的紧凑表，可按相同原因分组并列出全部键、首个差异、预期与实测、重放命令、责任方及关闭判据。另对照 `tests/aac-gen1/src/lib.rs` 的 `prepare_gen1`、`native_runtime_libraries`、`crates/aac-bridge/src` 与 `crates/av/src/foreign_source.rs`，给出调用者、服务符号或协议、方向、数据和生命周期、平台、失败边界及关联键。区分准备工具、运行时服务、外部 provider 和尚未触达的路径。M4 取语义反例，M5 取接口和依赖清单，M6 取跨语言正反例，M7 取自举重放集。交 A01 和 A09 可复算的身份及差距表索引。路线只更新 A02 实际状态。

### 规范增量

无。复用现行语料、收据格式和认证判据，结果记入本计划。发现缺陷另立修复计划。保留 1143 的历史认证结论。

## 6. 测试设计

以下均未执行。每条命令单独检查退出码，首败与重放分列。在专树根目录启动干净的 PowerShell 进程，登记 `D:/autostack/plan-artifacts/plan-1353/auto-lang` 的用途、owner 和在途状态。每轮在其中新建目录，将该轮绝对路径赋给 `$run`。普通构建使用专树 target。先核 Cargo 实际目标目录，以下按默认路径写。V-01～05 沿用同一进程环境。

```powershell
$env:AUTO_LANG_ROOT = (Get-Location).Path
$env:AUTO_PLAN_ARTIFACTS = $run
$env:TEMP = (New-Item -ItemType Directory -Path (Join-Path $run 'tmp')).FullName
$env:TMP = $env:TEMP
$env:AAC1054_CL_SUITE = (Resolve-Path crates/auto-lang/test/cases/language.suite.ad).Path
$env:AAC1054_CL_OUT = (New-Item -ItemType Directory -Path (Join-Path $run 'current')).FullName
```

**V-01 输入冻结。** 设置 `AAC1054_CL_SUITE` 为当前 suite 绝对路径，`AAC1054_CL_OUT` 为已创建的空输出目录。历史重建单独设置这两个变量并在当前轮恢复。检查当前轮恰好执行 1 项、发现无错、键唯一且必验非空。历史重建若受阻按 §5 核实差异。以 A01 的源、夹具和预期复查新增与变更项。

```powershell
cargo test -p auto-test-cases --lib ac_gen1::tests::gen1_cl_corpus_freeze -- --ignored --exact --nocapture
```

**V-02 构建及身份。** 取消 `ACE_PREPARE_GEN1_COMPILE_ONLY` 以及旧 worker、bridge 覆盖。按 `tests/aac-gen1/src/bin/prepare-gen1.rs` 传全新、尚不存在的绝对目录，准备命令自行建目录。

```powershell
cargo build --profile runtime-release --target x86_64-pc-windows-msvc -p ace-collections-runtime -p ace-text-runtime
$rt = (Resolve-Path target/x86_64-pc-windows-msvc/runtime-release).Path
$env:ACE_AAC_COLLECTIONS_LIB = Join-Path $rt 'ace_collections_runtime.lib'
$env:ACE_AAC_TEXT_LIB = Join-Path $rt 'ac_text_runtime.lib'
$env:ACE_AV_C_PROVIDER_DIR = (Resolve-Path crates/foreign-contract/c/parity1093_c).Path
cargo run -p ace-abi --bin prepare-av-providers
$env:ACE_AV_PROVIDER_ROOT = (Resolve-Path target/debug).Path
cargo build -p ace-aac-bridge --bin ace-aac-bridge
cargo build -p ace-aac-gen1-conformance --bin gen1-worker
$env:AAC1053_GEN1_DIR = Join-Path $run 'gen1'
cargo run -p ace-aac-gen1-conformance --bin prepare-gen1 -- $env:AAC1053_GEN1_DIR
```

核 Rust f0_text 与 C parity1093_c 描述和库。核 `aac1053-gen1.exe`、`aac1053-compile.exe`、`ace-aac-bridge.exe`、`gen1-worker.exe`、`ace_typed_entry_runtime.lib` 与 `driver.manifest`、`compile.manifest`、`tools.manifest`、`scalar-trap.manifest`。准备可能输出 SKIPPED 仍返回 0，缺编译器、身份失配或缺必要 provider 均须查明后重新准备。

**V-03 真实单代重放。** 核对 `AAC1054_CL_SUITE` 和 `AAC1054_CL_OUT` 已恢复为 V-01 的当前输入和输出路径。设置 `AAC1054_CL_GENERATION=gen1`，取消 `AAC1054_CL_RESUME`、`AAC1054_CL_START_CASE`、`AAC1054_CL_STOP_ON_FAIL`、`AAC1054_CL_CHECKPOINT_FILE`、`AAC1054_CL_BOOT_DIR`，复用 V-01 当前输出目录。

```powershell
cargo test -p auto-test-cases --lib ac_gen1::tests::gen1_cl_matrix_replay -- --ignored --exact --nocapture --test-threads=1
```

核 1 项实跑、`reused=0`、`gen1-cl-rows.jsonl` 和 `gen1-cl-receipt.json`，按 §5 复算。检查点及 `-resumed` 文件仅供诊断。至少一项真实 PASS。发现错误、adapter_error、部分重放和身份不符阻塞对账。完整且合法的 FAIL 或 named_gap 进入差距表，不能报告为认证通过。

**V-04 反控。** 运行下列既有测试，核真实选例数及 `pinned_worker_accepts_the_prepared_copy`、`pinned_worker_refuses_a_substituted_copy`，以及重复行、虚降分母、伪造全绿和无责任 gap 均被拒绝。在材料目录对真实行表副本分别去一行、复制一行、换一项 PASS 的预期摘要，再与原始冻结表对照，确认每次能指出错误键。原件应通过同一比较。

```powershell
cargo test -p auto-test-cases --lib ac_gen1_receipt::tests::
cargo test -p auto-test-cases --lib ac_gen1::tests::pinned_worker_
```

**V-05 交叉核验。** 保留 V-02 的编译器目录、库和 provider 环境，按 `scripts/test-groups.toml` 先运行 `cargo t ace-aac-gen1 case-aac-gen1-language-parity --prepare-only --timings`，核本树的准备清单后再执行 `cargo t ace-aac-gen1 case-aac-gen1-language-parity`，分别核 Gen1 整机和显式 Gen1 recipe 视图。分列实际选择、执行、跳过与平台排除，禁止把固定组数量当成 CL 总数。仅复用适用且身份不变的结果。若后续另案修改适配器，责任组包括 `ace-adapters`。本次不修改代码，不扩到无关套件。

## 7. 验收标准

| ID | owner_stage | 判据 |
|---|---|---|
| AC-01 | work | V-01 历史总账与六类余额守恒，91 项单列。输入重建与原始状态依据分开，新增、变更、移除及未决项各有来源。 |
| AC-02 | work | V-01～03 当前来源与 A01 一致，工具和产物身份完整，三份文件逐键一致。必验数等于 PASS、FAIL 和 named_gap 之和，排除项可解释。 |
| AC-03 | work | V-04、05 正负控有效，固定组独立记账。逐项定位当前差异、责任、重放及服务接口，交接对象能由摘要和命令重建。 |
| AC-04 | review | 独立重算总数，逐类核缺口与未配对项，抽核成功和预期拒绝的真实路径，排除误配、遗漏、回退及认证误报。 |
| AC-05 | merge | 冻结输入与复审一致，落实交接、归档、批量回归到期核查和清理，所有结论在删除原始材料后仍可追溯。 |

执行时在此追加两期输入身份、差距表、命令、退出码、耗时（准备、发现、运行、清理、整命令）、实际数量及摘要。原始材料不入库。

### 7.1 两期冻结输入身份（`bfda36bfd7` vs 当前 `a62a17dc0f`）

- **历史基线 `bfda36bfd7`**（[PLAN-1143](archive/1143-aac-cl-three-generation-certification.md)）：`language.suite.ad` SHA-256 `4c051302434046d5ae08527cf8d90d4fd0f48ae2ba3512206ec9e348f5447fe1`，冻结清单 `aac-cl-manifest/1` 共 **715 行**（**624 必验 `av`** + **91 `no_paired_av_check`**）。
- **当前冻结提交 `a62a17dc0fba032f7169e2e4e80ef8b9e5e947ca`**（与 A01 [PLAN-1352](archive/1352-m3-language-feature-matrix.md) 共享相同代码、锁与语料：`Cargo.lock` `f5eecabe5c8764389f3123f00075d90bfb179ea9ad05818eb841aaf3ba2024c1`，`language.suite.ad` `40a0fa58f74212a6f605a8466ec98d8339f18f994705bbdb499e68d15d15badb`）：`aac-cl-manifest/1` 共 **737 行**（**648 必验 `av`** + **89 `no_paired_av_check`**）。
- **A01/A02 口径衔接**：A01 AV 固定组启用的 649 行 = 本清单 **648 必验 `av`** + 1 条 `ac-av/collections-source-run-v1`（`av.parity.1086.collections-str`）。CL `89` 排除行 = `20` `lang.*` + `14` `19_ffi/legacy-foreign-imports`（4 `17_cffi`/`20_rust_ffi` + 10 `19_rust_std`）+ `54` `23_stdlib/legacy-native-library`（`18_ffi`）+ `1` `av.parity.1086.collections-str`。
- **两期逐行变更（688 未变 / 27 变更 / 22 新增 / 0 移除）**：
  - `27` 变更：`25` 条 `source_sha256` 变更（`17_async` 21 条、`18_metadata` 3 条、`21_composition/1095.task-language-composition` 1 条，本次全为 `PASS`）+ `2` 条检查晋升（`legacy.20_permission.001_scalar_mode`/`002_ext_policy` 由 `none` 变为 `av`，本次均为 `named_gap` `hir/hir.unsupported`）。
  - `22` 新增：`11` `av.parity.1346.*`（1 PASS / 3 FAIL / 7 named_gap）+ `10` `av.parity.1347.*`（0 PASS / 7 FAIL / 3 named_gap）+ `1` `av.parity.1090.wait-chain-interleave`（PASS）。

### 7.2 1143 历史六类 116 项与当前 Gen1 实测总账（510 PASS / 18 FAIL / 120 named_gap / 89 excluded）

| 来源桶 | 1143 历史（624 必验） | 当前 Gen1 实测（648 必验） | 变化原因与归属 |
|---|---|---|---|
| **原 PASS 基线 + 变更 PASS** | 508 PASS | **510 PASS** | 原 508 全保 + `+av.parity.1090.wait-chain-interleave` + `+av.parity.1346.missing-element-type-rejected` |
| **1143 桶 1：`AC-SCOPE-PYTHON`** | 67 `named_gap` | **67 `named_gap`**（`ffi/gen1.scope.foreign-python`） | `PLAN-1164` Python provider 边界不变（归宿主/A2PY） |
| **1143 桶 2：`objects-null`（26）** | 7 FAIL + 19 `named_gap` | **7 FAIL + 19 `named_gap`** | `15_nested_mutation.014` + `1084.*`（6 FAIL、`type.*`/`hir.unsupported`/`resource.semantic`/`verify.immutable-write`），交 M4/M6 |
| **1143 桶 3：`json-csv`（8）** | 8 `named_gap` | **8 `named_gap`** | `7` `resolve/bind.unresolved` + `1` `resolve/source.module-missing`（`1124.json-csv-packages`），交 M5/M6 |
| **1143 桶 4：`node-values`（1）** | 1 `named_gap` | **1 `named_gap`** | `av.parity.1095.node-ordinary-coexist`（`nodes/gen1.nodes`，AAC profile 无 AGE 节点域） |
| **1143 桶 5：`14_borrow.010`（1）** | 1 FAIL | **1 FAIL** | `legacy.14_borrow.010_borrow_diff_types`（`result[text]` 期望 `[42, "hello"]`，实测 `["42", "hello"]`），交 M4 |
| **1143 桶 6：AAC 语言余量（13）** | 13 `named_gap` | **13 `named_gap`** | `wide-unsigned` 1、`references-closures` 1、`nested-match` 1、`imports-globals` 3、`catch-finally` 2、`yield-close` 2、`record-templates` 1、`tasks-actors` 1、`python-mixed` 1，交 M4/M6 |
| **新增 M3-A：1346 动态数组（11）** | — | **1 PASS + 3 FAIL + 7 `named_gap`** | PASS：`missing-element-type-rejected`；FAIL：`cross-module-inner-mismatch-rejected`/`move-then-read-rejected`/`length-prefix-stays-rejected`（均 `typecheck/type.unresolved`）；named_gap：5 `type.unresolved` + 1 `source.array-lit-empty` + 1 `parse/source.syntax`，交 M4 |
| **新增 M3-A：1347 只读切片（10）** | — | **7 FAIL + 3 `named_gap`** | FAIL：`slice-index-trap`/`slice-bounds-trap`/`slice-write-rejected`/`slice-is-not-a-value`/`slice-is-not-a-return-type`/`owner-stays-unchanged`（`type.unresolved`）及 `owner-list-is-not-a-slice-argument`（`source.undefined`）；named_gap：`slice-reads-the-owner`/`slice-ends-with-its-block`（`type.unresolved`）+ `slice-parameter-and-offset`（`source.undefined`），交 M4 |
| **晋升：`legacy.20_permission`（2）** | 原属 `91` 排除 | **2 `named_gap`** | `001_scalar_mode`、`002_ext_policy`（`hir/hir.unsupported`），交 M4 |
| **未配对排除** | `91` | **`89` `no_paired_av_check`** | `737 - 648 = 89`（0 `adapter_error`） |

### 7.3 全部非通过项分组交接索引

- **18 条 `FAIL`（`0` 阻塞 `adapter_error`）**：
  1. **动态数组/切片 10 条（`1346` 3 + `1347` 7）**：`av.parity.1346.{cross-module-inner-mismatch-rejected, move-then-read-rejected, length-prefix-stays-rejected}`、`av.parity.1347.{slice-index-trap, slice-bounds-trap, slice-write-rejected, slice-is-not-a-value, slice-is-not-a-return-type, owner-list-is-not-a-slice-argument, owner-stays-unchanged}`。首个差异：AAC Gen1 前端在 `typecheck/type.unresolved` 或 `resolve/source.undefined` 拒绝，与原 `verify`/`resolve`/`run`/`parse` 预期不符。重放：`cargo test --locked --offline -p auto-test-cases --lib ac_gen1::tests::gen1_cl_matrix_replay -- --ignored --exact --nocapture --test-threads=1`。责任：AAC 前端与 M4；关闭条件：AAC `semantic_driver.at` 支持 `[][]T`/`Slice<T>` 类型与借用诊断并对齐。
  2. **动态对象/空值 7 条（`10_dynamic/objects-null`）**：`legacy.15_nested_mutation.014_out_of_bounds_error`（期望 `run/av.trap.list-index`，实测 `verify/hir.unsupported`）、`av.parity.1084.{wrong-object-value-type, missing-object-key, wrong-object-key-type, nil-arithmetic-static, nil-arithmetic-script, null-boxed-callee}`（实测 `type.return`/`type.member`/`type.unresolved`/`source.not-callable`）。责任：M4/M6；关闭条件：AAC 动态对象/Nil 静态边界与运行期 trap 对齐。
  3. **文本借用格式 1 条**：`legacy.14_borrow.010_borrow_diff_types`（期望 `[42, "hello"]`，实测 `["42", "hello"]`）。责任：M4。
- **120 条 `named_gap` 分组（按 `(gap_family, gap_code)`）**：
  - `ffi/gen1.scope.foreign-python`：**67**（`PLAN-1164` Python 范围外）；
  - `typecheck/type.unresolved`：**20**（`objects-null` 10、`1346` 5、`1347` 2、`catch-finally` 1、`yield-close` 1、`python-mixed` 1）；
  - `resolve/bind.unresolved`：**9**（`json-csv` 7、`imports-globals` 2）；
  - `hir/hir.unsupported`：**5**（`wide-unsigned` 1、`objects-null` 1、`imports-globals` 1、`legacy-permission-values` 2）；
  - `compile/hir.reference` **2**（`nested-match` 1、`catch-finally` 1）、`typecheck/type.member` **2**、`resource/resource.semantic` **2**、`typecheck/type.operator` **2**、以及单条项共 **11** 条（`hir.owner`、`source.array-lit-empty`、`parse/source.syntax`、`resolve/source.undefined`、`typecheck/type.return`、`verify.immutable-write`、`typecheck/type.value`、`hir.shape`、`hir.type`、`nodes/gen1.nodes`、`resolve/source.module-missing`）。
  - 交接：`M4` 取 `18 FAIL` 与 `45` 条语言/类型/HIR 语义 `named_gap`；`M5` 取服务与 `json-csv`/`foreign` 边界清单；`M6` 取跨语言正反例；`M7` 取同冻结清单（`suite_sha256=40a0fa58...`、`required=648`）执行三代自举固定点。

### 7.4 原生工具与服务依赖矩阵（§5 审查）

| 角色类型 | 调用方 → 服务 / 符号 / 产物 | 协议 / 数据与生命周期 | 平台与失败边界 | 关联键 / 备注 |
|---|---|---|---|---|
| **准备工具链** | `tests/aac-gen1/src/bin/prepare-gen1.rs` → `tests/aac-gen1/src/lib.rs::prepare_gen1` + `crates/abi` `prepare-av-providers` | 编译全 `S`（60+`.at`）为 `aac1053-gen1.exe`（`568,832 B`，SHA-256 `b4f1589f...`）与 `aac1053-compile.exe`（`6,791,680 B`，`5e33e40b...`），写 4 份 manifest（`driver`/`compile`/`tools`/`scalar-trap`）及 `runtime-release` 静态库 / provider DLL（`f0_text_provider.dll` `58a1bda5...`、`parity1093_c.dll` `d47e115e...`） | Windows x64 MSVC；`SKIPPED`、摘要失配或缺 `ACE_AAC_*`/`ACE_AV_*` 均属准备拒绝 | 所有 648 必验行前置；`scalar-trap.manifest` 锁定整型溢出/越界静态表 |
| **运行时编译服务（跨进程）** | `gen1-worker.exe`（`gen1worker/1`）→ `aac1053-compile.exe` → `ace-aac-bridge.exe`（`AQ01`/`AR01` 二进制帧，44B 头） | `REQUEST_CAP=MAX_ABC_INPUT_BYTES`、`RESPONSE_CAP=MAX_REQUEST_OBJECTS_BYTES`、`BUILD_BUDGET_TIERS`（5s/15s/48s/150s）、COFF 对象束，链接 `native_runtime_libraries`（`ACE_AAC_COLLECTIONS_LIB` `bcfb7fb5...` / `ACE_AAC_TEXT_LIB` `3ccbc652...` / `ace_typed_entry_runtime.lib` `6b42bf88...`）为真实 PE 运行 | Windows x64 MSVC Job 隔离、`PE_STREAM_CAP=4096`；超上限报 `bridge.domains`/`bridge.mir-identity`/`resource.semantic`（仅在 `objects-null` 出现 2 例） | 510 PASS 与绝大多数语言行真实经此链产生 PE |
| **外部 Provider 边界** | `crates/av/src/foreign_source.rs` (`plan1093.provider-descriptor/1`) + `crates/aac-bridge/src/foreign.rs` (`ForeignPermit`) | 仅 `Mode::CompileTime`/`NativeObjects` 允许外部 provider（BLAKE3 固定配置+DLL `LoadLibraryW`） | Python provider（`use.py`）在原生 CL 域外（`gen1.scope.foreign-python`）；C provider 仅经准备闭包进入指定测试 | `67` 条 Python 项、`19_ffi/imports-callbacks` |
| **未触达路径** | `Mode::NativeScheduler`、`nodes` 视图消费者、Linux ELF / WSL | Windows CL 不启用跨平台目标；`nodes` 观察仅返回 `observable: false`（`gen1.nodes`） | 不伪造观测值，未执行不计 PASS | `av.parity.1095.node-ordinary-coexist`、`windows_lane_drops_the_whole_linux_platform_family` |

### 7.5 命令、退出码与耗时实录（V-01～V-05）

| 检验 | 命令与环境（`D:/autostack/.wt/lang-1353/auto-lang`） | 退出码与实测结果 | 耗时 |
|---|---|---|---|
| **V-01 历史** | `gen1_cl_corpus_freeze`（`bfda36bfd7` export） | `exit 0` · `1 passed` · `rows=715 required=624 excluded=91` | `2.72s`（含首次构建总 `~95s`） |
| **V-01 当前** | `gen1_cl_corpus_freeze`（`a62a17dc0f` `language.suite.ad`） | `exit 0` · `1 passed` · `rows=737 required=648 excluded=89` | `2.80s` |
| **V-02 构建** | `--profile runtime-release` + `prepare-av-providers` + `ace-aac-bridge` + `gen1-worker` + `prepare-gen1`（零 `SKIPPED`） | `exit 0` · `f0_text`+`parity1093_c`+`py`+四 manifest+两 PE 全就位 | `7m13s`（与 V-04 Rust 合计） |
| **V-03 重放** | `gen1_cl_matrix_replay -- --ignored --exact --nocapture --test-threads=1`（`reused=0`） | `exit 0` · `1 passed` · **`510 PASS / 18 FAIL / 120 named_gap / 89 no_paired_av_check / 0 adapter_error`** | `431.003s`（总测试 `436.02s`） |
| **V-04 控制** | `ac_gen1_receipt::tests::`（11/11 PASS）+ `ac_gen1::tests::pinned_worker_`（2/2 PASS）+ `check_v04_mutations.py` | 原件对账 `exit 0`；删行(`MISSING_ROW`)、重复(`DUPLICATE_ROW`)、换摘要(`ORACLE_SHA256_MISMATCH`) 三变造均精准拒绝 | `<1s` |
| **V-05 固定组** | `cargo t ace-aac-gen1 case-aac-gen1-language-parity --prepare-only --timings`；`cargo t ace-aac-gen1 case-aac-gen1-language-parity --out "$run/v05_run"` | `ace-aac-gen1` **`31 passed, 2 failed, 1 skipped`**（`gen1_corpus_sweep_ac_native_probes` `28/28 probes, 0 fail` 但 `14.14s > 10s` `D-1142-22`；`gen1_boot_native_matches_independent_reference` 漂移 `1402805989 != 240623602`，转 `A05`/`M7`）；`case-aac-gen1-language-parity` **`PASS 29/29`**（`346 SKIP, 2409 NOT_RUN`） | Prepare `155.004s`；Run `47.581s`（`18.00s` + `26.48s`） |

## 8. 执行步骤

执行树 `D:/autostack/.wt/lang-1353/auto-lang`，分支 `plan-1353-dev`。按仓规建组，禁止链接。计划簿记只在主检出。以下任务以本表为准，完成后补证据并更新进度。

- [x] T-01 · work · Q1 完结并确认后，核 A01 共同版本、套件、运行环境和材料目录，在 §7 固定来源与差异，对应 V-01、AC-01。
- [x] T-02 · work · 接 T-01，从 1143 和 Git 历史核六类及未配对项，再用 `ac_gen1.rs` 冻结当前输入，交 A01 键表，对应 V-01、AC-01～02。
- [x] T-03 · work · 接 T-01，按 `tests/aac-gen1/src/lib.rs::prepare_gen1` 准备整机，核四份 manifest、provider 及正反控，对应 V-02、04、AC-02～03。
- [x] T-04 · work · 接 T-02、03，串行重放，按 `ac_gen1_receipt.rs` 验当前表与变异副本，核固定组，对应 V-03～05、AC-02～03。
- [x] T-05 · work · 接 T-04，按 §5 汇总到 §7，核 A01、A09 与 M4～M7 的交接键、未决余额和服务依赖，对应 AC-01～03。
- [x] T-06 · review · 接 T-05，独立核原件与源码、反控、首败、漏项、未经批准的延期及文档健康，记录结论和规范影响，对应 AC-04。
- [x] T-07 · merge · 接 T-06，核冻结身份和 V-01～05 证据，变化项重验，按仓规检查批量回归是否到期。更新 W1，归档并回读。对账输出路径，按规定清理已登记材料及工作树，移树前运行 wt-guard 并确认 clean，对应 AC-05。

## 9. 复审记录

- **2026-12-16 · stage: new · PLAN-1353 r1 · outcome: pass**：静态核对 1143 归档、测试选择、准备入口、收据与固定组。
- **2026-12-16 · stage: work + review + merge · PLAN-1353 r1 · outcome: pass（AC-01～AC-05 全核验通过；纯只读取证与文档归档，零代码变更，所有实测失败与偏移按原貌交接）**：
  - 独立复核（T-06）：重算 `510 + 18 + 120 = 648`、`648 + 89 = 737` 与 1143 六类 116 项 + 新增 `+24`（`+2 PASS / +10 FAIL / +12 named_gap`）守恒关系；抽核 `gen1-cl-rows.jsonl` 7 条代表 PASS / 预期拒绝行（`1078.baseline-value`/`1078.syntax-neighbor`/`1079.wide-exact`/`1086.mut-reborrow`/`1086.use-after-move`/`1090.wait-chain-interleave`/`1346.missing-element-type-rejected`）阶段、通道、oracle 摘要全部一致；核对 `wt` 零代码脏文件（`WT_STATUS_LEN=0`）、无规范增量或弱化断言；记录 V-05 中 `ace-aac-gen1` 两项既有红（`gen1_boot_native_matches_independent_reference` `1402805989 != 240623602` 与 `D-1142-22` 10s 门超时 `14.14s`）交 `A05`/`M7`。
  - 合并与清理（T-07）：`PLAN-1353` 非 10 的倍数，且 `.last-batch-regression.json` 已覆盖 `PLAN-1357`，无需触发 `cargo t all`；逐树执行 `wt-guard.ps1` 检查 `D:/autostack/.wt/lang-1353/auto-lang` 与 `D:/autostack/.wt/lang-1353/auto-down` 均返回 `clean`；移除双工作树与 `plan-1353-dev` 分支，删除 `D:/autostack/plan-artifacts/plan-1353`（18292 文件 / 348656212 字节，无 holds）并刷新 `.retention/policy.json`；本计划归档至 `docs/plans/archive/1353-m3-aac-corpus-reconciliation.md` 并更新 W1 路线图 A02 行。


## 10. 待澄清事项

没有待定的产品裁定。T-01 由 A01/A02 共同核定 Q1 后的输入身份。历史行级状态缺证由 A02 在 T-02 明示，不能据此认定已修复。若现行入口不能准备或生成可信收据，由 AAC 或适配器责任方另案修复后重放，受影响项保持未验。
