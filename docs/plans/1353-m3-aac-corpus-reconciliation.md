---
plan_id: PLAN-1353
status: drafting
feature_name: M3 W1 A02 AAC 公共语言语料对账与自举输入交接
author: [Codex]
created_at: 2026-12-16
updated_at: 2026-12-16
plan_revision: 1
supersedes_spec_components: []
new_spec_components: []
touched_goals: []
affects: [auto-ac, auto-test-case]
current_step: 0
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

## 8. 执行步骤

执行树 `D:/autostack/.wt/lang-1353/auto-lang`，分支 `plan-1353-dev`。按仓规建组，禁止链接。计划簿记只在主检出。以下任务以本表为准，完成后补证据并更新进度。

- [ ] T-01 · work · Q1 完结并确认后，核 A01 共同版本、套件、运行环境和材料目录，在 §7 固定来源与差异，对应 V-01、AC-01。
- [ ] T-02 · work · 接 T-01，从 1143 和 Git 历史核六类及未配对项，再用 `ac_gen1.rs` 冻结当前输入，交 A01 键表，对应 V-01、AC-01～02。
- [ ] T-03 · work · 接 T-01，按 `tests/aac-gen1/src/lib.rs::prepare_gen1` 准备整机，核四份 manifest、provider 及正反控，对应 V-02、04、AC-02～03。
- [ ] T-04 · work · 接 T-02、03，串行重放，按 `ac_gen1_receipt.rs` 验当前表与变异副本，核固定组，对应 V-03～05、AC-02～03。
- [ ] T-05 · work · 接 T-04，按 §5 汇总到 §7，核 A01、A09 与 M4～M7 的交接键、未决余额和服务依赖，对应 AC-01～03。
- [ ] T-06 · review · 接 T-05，独立核原件与源码、反控、首败、漏项、未经批准的延期及文档健康，记录结论和规范影响，对应 AC-04。
- [ ] T-07 · merge · 接 T-06，核冻结身份和 V-01～05 证据，变化项重验，按仓规检查批量回归是否到期。更新 W1，归档并回读。对账输出路径，按规定清理已登记材料及工作树，移树前运行 wt-guard 并确认 clean，对应 AC-05。

## 9. 复审记录

2026-12-16 · stage: new · PLAN-1353 r1 · outcome: pass · next: work（Q1 完结并确认后从 T-01 开始）。已静态核对 1143 归档、测试选择、准备入口、收据和固定组。当前 0/7，未构建、未重放，无新增认证结论。


## 10. 待澄清事项

没有待定的产品裁定。T-01 由 A01/A02 共同核定 Q1 后的输入身份。历史行级状态缺证由 A02 在 T-02 明示，不能据此认定已修复。若现行入口不能准备或生成可信收据，由 AAC 或适配器责任方另案修复后重放，受影响项保持未验。
