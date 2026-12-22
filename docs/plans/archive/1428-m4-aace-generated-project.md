---
plan_id: PLAN-1428
status: archived
feature_name: "M4 · 生成版的源码目录、格式串与跨模块编译"
author: [Codex]
created_at: 2026-12-22
updated_at: 2026-12-23
plan_revision: 2
supersedes_spec_components: [docs/specs/auto-ac/aac-source-frontend.md]
new_spec_components: []
touched_goals: []
affects: [auto-lang/auto-ac]
current_step: 7
total_steps: 7
---

# [PLAN-1428] M4 · 生成版的源码目录、格式串与跨模块编译

## 0. 变更摘要

[第二批路线](../../design/strategy/v06-m4-delivery-roadmap.md#spark-second) · [Design 78 §2.1](../../design/78-v06-aace-and-product-architecture.md#m4-generated-consumers) · [Parser-021](../../../auto-parser/docs/plans/021-aace-frontend-integration-and-m4-m5-parity.md)

从工程原文件读入两个模块，经生成式前端、统一目录、绑定与类型检查产出可执行 ABC。用真实插值和大文件证明源码位置没有走回旧路径。

## 1. 目标

交付研发线的一条真实工程路径。最小算术工程要运行，插值须到原文投影和受检结果，大文件须走完整解析。只验约定样本，不扩展语言语法或改变生产入口。

## 2. 架构方案

主写 `aac/source/source_catalog.at::{catalog_directory,catalog_file}`、1427 交出的生成适配入口与 `tests/aac-syntax/m4_generated_driver.at`。经 `aac/semantics/semantic_tree.at::append_source`、`bind_source`、`infer_source`、`checked_core_atom`、`verify_abc` 到 AV。Rust 宿主只负责装配、执行和独立对照。

## 3. 技术栈

Spark Linux ARM64，Auto 实现与 Rust 验证宿主。在已核对的 `aace-dev` 提交分出 `plan-1428-dev`，实施树 `~/.codex/worktrees/lang-1428/auto-lang`。同组依赖用只读真实检出，不建链接。按[执行指南](../../guides/m35-spark-execution.md)登记 `P=~/autostack/plan-artifacts/plan-1428`。计划簿记留 Spark `master`。

## 4. 需求分析与背景调查

[仓库总览](../../specs/overview.md) · [目标规范](../../specs/auto-ac/aac-source-frontend.md) · [分支与交接](../../design/78-v06-aace-and-product-architecture.md#aace-dev)

调查基面为 `aace-dev@5fd9e92e2`、`auto-parser@2f7175c`，文档基面为 `master@7d40ea303`。以下源码位置按研发线读取。仅授权起草，实施时核实际提交、依赖和上游差额，不改生产默认或 M3/M3.5 候选。

[1424](../../reports/plan-1424.md) 的目录仍直接依赖 `syntax_program`、`syntax_frontend` 和 `source_ast`。[1423](../../reports/plan-1423.md) 的生成驱动只追加 `app.main`。`auto-parser@2f7175c` 的 `parse_cst_for_semantics` 只读 `captures` 长度（已在 `plan-021-dev@288c0bc` 补齐真实捕获，但 `rt_fstr_format_room` 仍遗留 `65536` 上限，待 Parser-021 `T-04b` 解除）。首批复审另发现四项高优历史遗留须在本案收口：① `aac/semantics/semantic_tree.at:82` 与 `aac/source/source_catalog.at:116` 分块解码用 `chunk_end > end` 导致贴 EOF 32,768/65,536 B 越界；② `aac/syntax/syntax_fstr.at:88` 遗留 `65536` 硬上限，导致 >64 KiB 含 `f"..."` 模块被误拒；③ 1427 适配器 `frontend_parse_core` 先 `project_format_text` 后 `assert_lossless` 导致真实非空捕获报 `STRICT=-8`；④ 除 `domains.at`（归 1429）外，`source_catalog.at`、`desugar_{gen,source,sched}.at`、`factory.at` 仍直连旧手写语法模块，且 `tests/aac-syntax/tests/m4/frontend.rs:1291-1340` 存在伪装入口与硬编码断言、`tests/aac-syntax/src/native.rs:264` 指纹仍硬编码 `windows-x64`。手填捕获及 `paged_len` 通过都没有证明生成版能处理原文件。

**依赖与写入边界**　1427 的装配接口冻结后与 1429 并行。先做双文件路径，插值使用 Parser-021 T-04 对 V-03 交付的可复验生成版本。向 T-04 回传真实结果，无需等待其结案。适配器由 1427 移交本案，1429 另写侧表消费模块。

## 5. 详细设计

1. 目录和语义检查按同一 profile、同一份未改源码及同版生成包读取。保留模块名、文件 ID、导入边、声明、字节基址与 AST 行基址。查找规则与字段走生成包，禁止目录先用手写语法确定结构再把行传给生成版。跨文件同名、缺项和环按原目录规则处理。
2. 格式串由生成路径从原文产生捕获。按原语法模式重映射诊断和文本，合成节点位 8、文本位 16、手写 `__fstr` 原身份分开。禁止手填捕获、替换作者文本后伪造位置或借用手写解析器。若需改生成模块，由 Parser-021 交新版及摘要后重装。
3. 沿用 512 KiB 单文件上限、UTF-8 与资源分类。区分 AV 与 ARM64 原生的执行者，记录耗时和峰值。原生跑大文件也须证明装入生成模块。对改动后失败的工程保留最后有效结果，修复后重新读取。

合入后在[第二批路线](../../design/strategy/v06-m4-delivery-roadmap.md#spark-second)回填研发线提交、交件与未验范围。生产采用另记。

### 规范增量

| delta_id | add/modify/retire | target | before/after | rationale | acceptance IDs |
|---|---|---|---|---|---|
| SD-01 | modify | `docs/specs/auto-ac/aac-source-frontend.md` | 手写目录及单文件生成示例 → 同一生成配置驱动工程目录、插值位置和跨模块检查 | 保证目录和下游实际消费同一语法 | AC-01、AC-02 |

## 6. 测试设计

以下均待执行。新增 `tests/aac-syntax/tests/m4/generated_project.rs`，在同目录 `mod.rs` 串行登记。work 先跑具名反例与受影响完整组，review 独立复查，merge 在冻结提交复核并集。起始组为 `cargo t ace-aac ace-aac-frontend ace-aac-incremental ace-semantics ace-lowering ace-spark-av ace-spark-a2r`。按实际触面补组，核新用例确实执行，记录首次失败、发现、执行、排除、未运行、耗时与版本。

触及原生装配时按 [1406](../../reports/plan-1406.md) 预制并补 `cargo t ace-aac-host ace-aac-bridge ace-aac-gen1`。用 [1424 的原生验证](../../reports/plan-1424.md) 与 [1423 的生成驱动](../../reports/plan-1423.md) 作基准。T-02 提供用 `prepare-m4-generated` 或其明确后继选择工程目录、固定包与输出目录的完整命令。重复运行时用全新输出目录，读取实际 ABC 并执行。

| 检查 | 输入与动作 | 可独立核验的结果 |
|---|---|---|
| V-01 | 参照 `use ws.util.hello` 建两文件，函数返回 1，改为 9，再改成 `nosuch`，修回 1 | 生成版和手写对照分别得到 1、9、拒绝、1。核调用绑定到 util 声明、错误只归 util 原文，失败无新可执行体。增补丢导入与循环依赖 |
| V-02 | 第二文件含 `f"中文😀${name}尾"` 与手写 `__fstr`，加入 CRLF、错配分隔符和修复，并构造跨 32,768 B 页边界（含 >65,536 B 含 `f"..."`）的样本 | 从非空真实捕获核文本两段、合成与手写标志、原字节与 UTF-16 坐标。检查成功的 HIR 保留手写调用，错误保留精确切片并拒绝发布。解除 `syntax_fstr.at` 与生成包 `rt_fstr_format_room` 的 65,536 B 硬上限后，>64 KiB 含 `f"..."` 模块不得误报 RESOURCE；禁止以 180 B 短样本或纯注释大文件替代跨页格式串验证 |
| V-03 | 有效源覆盖 59999/60000/60001、204800、524288 B、恰好 32,768/65,536 B 贴 EOF 分块解码和跨 32768 的多字节文本。另测 524289 B 与页边坏 UTF-8 | 有效文件实际完成目录解析并核末尾声明和位置，贴 EOF 分块解码零越界。超限报 RESOURCE，坏编码报 UTF8。只查长度、预算耗尽、超时或在测试中硬编码 `ParseOk`/`lossless: true` 均不算通过 |

## 7. 验收标准

- AC-01 · work · 两文件工程的结果受被调模块实际控制，失败无新产物，修复和重开与干净构建一致。见 V-01、V-02。
- AC-02 · work · 真实插值、精确来源和大小边界均可从未经加工的输入重放，能证明实际执行的前端。见 V-02、V-03。
- AC-03 · review · 核真实调用链、变异确实生效、独立预期、无隐藏回退、无遗漏、格式与新增告警，复核 SD-01。
- AC-04 · merge · 冻结并集与交接可追溯，登记 [M4-W、M4-A](../../design/strategy/v06-m4-m13-platforms.md#m4) 受影响项，归档并按守卫规则清理。

## 8. 执行步骤

按 §2 写入范围与 §6 入口执行，每步记录命令、提交与可区分的结果。

- [x] T-01 · work · 冻结两文件、插值、大小边界和独立位置表，先复现现有生成路径的限制。V-01，AC-01。
- [x] T-02 · work · 接 T-01，接通目录与两文件检查、ABC 执行及失败恢复，交 1431 文件身份与位置接口。V-01、V-02，AC-01。
- [x] T-02b · work · **修复 Phase（首批 1423/1424 复审 P0/P1 缺陷收口，前置 T-03）**。接 T-02，逐项修复：① `aac/semantics/semantic_tree.at:82` 与 `aac/source/source_catalog.at:116` 分块 UTF-8 解码 `chunk_end > end` 改为 `>=` 并补 32,768/65,536 B 贴 EOF 切片回归；② 解除 `aac/syntax/syntax_fstr.at:88,291,307` 扁平 `65536` 硬上限并核实 `aac/support/paged.at:253` `b0 < 0`、`source_position.at` 入口守卫、`source_catalog.at` 流式读取上限及 `syntax_smoke.at:370` 残留 `60000` 检查；③ 修正 `tests/aac-syntax/aace_generated_frontend.at::frontend_parse_core` 先 `assert_lossless` 后 `project_format_text` 的调用顺序（闭环 Parser-021 T-04 发现的 `STRICT=-8`）并对齐 `semantic_frontend.at` 的 `mode`/非空缓冲 `-9`/错误码契约；④ 迁移 `aac/source/source_catalog.at`、`aac/semantics/desugar_{gen,source,sched}.at`、`aac/host/cte-entry/factory.at` 去除对旧手写 `syntax_*`/`source_ast` 的直连导入；⑤ 修复 `tests/aac-syntax/tests/m4/frontend.rs:1291-1340` 伪装 `entrypoint` 与丢弃 `DIAGS\n` 后硬编码 `ParseOk`/`lossless: true` 的测试捷径，补真实跨 256/32,768 B 源码解析测试，并修正 `tests/aac-syntax/src/native.rs:264` 硬编码 `windows-x64` 指纹。V-01、V-02、V-03，AC-01、AC-02。
- [x] T-03 · work · 接 T-02b 与 Parser-021 T-04b，接实际捕获与位置回映，验证错误修复和含 `f"..."` 的跨页/大文件全解析。V-02、V-03，AC-02。
- [x] T-04 · work · 接 T-03，在 1426 基面复验编辑与重开，执行 §6 完整组和原生验证，回交两仓实测差异。V-01～03，AC-01、AC-02。
- [x] T-05 · review · 接 T-04，独立在同树复核 §6 的真实路径与失败出口，记录结论。AC-03。
- [x] T-06 · merge · 接 T-05 通过，复验并合回 `aace-dev`，沉淀 SD-01、报告、路线和归档，核清理结果。AC-04。

## 9. 复审记录

2026-12-22 · stage: new · PLAN-1428 r1 · outcome: pass · next: work（确认并具备 §4 对应输入后）。草案 0/6，未实施、未运行验收。

2026-12-22 · stage: new · PLAN-1428 r2 · outcome: pass · next: work（保留 `drafting` 0/7，由在途 `plan-1428-dev` 按 r2 吸收）。基于首批 M4（1423/1424/Parser-021）代码复审与 Parser-021 T-04 交接，新增修复 Phase `T-02b`（总步骤 6→7）与 V-02/V-03 防复发判据，收口分块解码越界、`syntax_fstr.at` 65,536 上限、1427 适配器 `assert_lossless` 时序、非领域 `aac/` 模块旧手写直连、`frontend.rs` 伪装断言及 `native.rs` 过期指纹。

2026-12-22 · stage: work · PLAN-1428 r2 · outcome: work T-01/T-02/T-02b evidenced on committed code; T-03 blocked on Parser-021 T-04b · worktree: `~/.codex/worktrees/lang-1428/auto-lang` (`plan-1428-dev`, base `aace-dev@e03ffbb90`, HEAD `4789e1d6b`, 依赖 `auto-parser@288c0bc` 只读) · artifacts: `~/autostack/plan-artifacts/plan-1428/`:
- **T-01**：冻结两文件（`main.at` `use ws.util.hello` + `util.at`）、插值（`f"中文😀${name}尾"` + 手写 `__fstr` + CRLF）、大小边界（59999/60000/60001/204800/524288/524289 B + 32768/65536 EOF 分块 + 页边坏 UTF-8）与独立位置表（Rust `LineIndex` 坐标）；复现生成路径原有限制：生成包 `rt_fstr_format_room` 仍带 `65536` 扁平上限（`fstr_over_64k` `rc=-3`）、1427 适配器 `project_format_text` 早于 `assert_lossless` 报 `STRICT=-8`、目录直连手写 `syntax_*`/`source_ast`（`e0d8cf72d`、`c1608fdde`）。
- **T-02**：`aac/source/source_catalog.at` lane-neutral 经 `app.semantic_frontend`（`frontend_catalog_program`/`frontend_parse_profile_source`/`frontend_ast_report`/`frontend_ast_stride`），新增 `catalog_project`（一次读入全部模块并保留模块名/ID/导入边/声明/字节基址/AST 行基址，失败不改输出缓冲）、`catalog_file_identity`（6 列 files 行）与 `catalog_locate`（工程行→原文件相对位置）；手写 `semantic_frontend.at` 补齐同契约导出（`frontend_format_mode`/`frontend_catalog_program`/`frontend_program_ok`/`frontend_ast_report`/`frontend_parse_profile_source` 及规则/类型查询）。两文件 AV 全链（`prepare-m4-project full`，`r18-full`）：`catalog_project` → `build_child_index` → `bind_source` → `infer_source` → `checked_core_atom(control=4)` 产出 `MIR aac.base-mir/1 224` + `ABC 224`，冷执行 `1`、改被调返回 `9` 执行 `9`、`nosuch` 在 `util.at 28..34` 拒绝 `ERROR bind.unresolved 1 util.at 28..34` 且无 ABC（`abc_bytes=0`）、修复后恢复 `1`；缺失导入 `MODULE_ERR MISSING util`、环 `MODULE_ERR IMPORT_CYCLE`（`generated_project.rs` 6 例）。**交 1431**：`catalog_file_identity`/`catalog_locate` 及 `out_files` 6 列行契约已写入 SD-01。
- **T-02b**：① `semantic_tree.at`/`source_catalog.at` 分块解码 `chunk_end >= end`；原生 V-03 矩阵新增 `semantic_tree.span_text` 与 `source_catalog.byte_text_range` 贴 EOF 分块回归（32768/65536 B 中文写 EOF `chars=n-2 tail=20013`，`r19-native`）。② `syntax_fstr.at` 移除 `65536` 扁平上限（`format_room` 仅按 `slots`），核对 `paged.at:272` `b0 < 0`、`source_position.at` `POSITION_ERR` 守卫、`source_catalog.at` `paged_read_file_capped` 流式上限、`syntax_smoke.at` 移除 60000 检查；③ 适配器 `frontend_parse_core` 只校验+解析，严格入口先 `assert_lossless` 后捕获非空才 `project_format_text`，对齐 `semantic_frontend.at` `-10/-9/-3/-4/-7/-8` 契约（`generated_profiles.rs` `v03_invalid_mode...` 与 `frontend.rs` 断言）；④ `source_catalog.at`/`desugar_{gen,source,sched}.at`/`factory.at` 去除旧 `syntax_*`/`source_ast` 直连导入；⑤ `frontend.rs::v02_compare_frontends_rust_hw_and_generated_cst` 改走真实 `frontend_observe_semantic_source` 并从 `DIAGS`/`STRICT` 推导阶段与无损，新增 `v03_real_cross_page_source_parse_generated_and_handwritten`（2163 B 跨 256 页，`STRICT=39 OBS=39 DIAGS=0`）；`native.rs` 指纹按平台取 `linux-aarch64/a2r/dev/stack-16777216/v1`。另修复 Gen1 车道 `verify.view-escape`：`catalog_file_identity`/`catalog_locate` 原 `List<Str>.get` 整元素读改为 `inventory_name` 顺序 `remove(0)`（`ed5b89aaf`，`prepare-gen1` compile-only 重跑 rc=0）。
- **当前阻塞（T-03）**：`auto-parser@288c0bc` 生成包的真实捕获已接入并通过小样本（`v02_generated_fstring_captures_flags_crlf`：`CAPS=2`、片段标志 `16`、合成 `__fstr` `8`、手写 `0`、CRLF 原文范围；`v02_generated_fstring_error_repair`：坏样本 `STRICT=-7 SROWS=0 CAPS=0`、诊断 `malformed format string` 精确指向 `37..38` 引号、修复样本 `CAPS=1 DIAGS=0`）；但 `rt_fstr_format_room` 仍含 `bytes <= 65536 - paged_len(out)`，>64 KiB 含 `f"..."` 模块跑生成路径仍 `FSTR rc=-3`（`r19-native` `fstr_over_64k`）。已向 Parser-021 会话递交 `T-04b` 执行请求（`plan-021-dev@4ed8ec1` 起）；待其交付新提交/8 配置生成包后重锁 `tests/aac-syntax/fixtures/aace-frontend/`、`m4_profiles.rs`、`profiles.locked.json` 并复测。
- **当前验证（`4789e1d6b` 前最后冻结 `ed5b89aaf` 的 10 组并集 `r17-union10`，debug/test）**：`gate_passed=true`，`source_state == prepared_source_state`，prep `117.024s`，driver `124.080s`；10/10 组 PASS 511 例：`ace-aac 28`、`ace-aac-frontend 69（1 excluded: ignored native replay）`、`ace-aac-incremental 24`、`ace-semantics 307`、`ace-lowering 12`、`ace-spark-av 4`、`ace-spark-a2r 19`、`ace-aac-host 15`、`ace-aac-bridge 11`、`ace-aac-gen1 22（13 原条件排除）`；新增 7 例单测最高 `8.607s`（`v01_generated_two_file_edit_reopen_matches_cold_rebuild`），其余 `8.333/8.086/6.963/6.106/4.606/2.777s`，均 `<= 10.000s`。原生矩阵 `r19-native`：build `22.82s`，59999/60000/60001/204800/524288 B parse+position 全绿（`0.010–0.077s`），524289 `RESOURCE`，页边坏 UTF-8 `UTF8`，32768/65536 `decode`+`span`+`parse` 全绿，`fstr_small` `rc=66 rows=66 caps=2`；全链 `r18-full` cold/nine/bad/repaired 全绿（`3.5–4.4s`）。Gen1 制备 `r13-gen1`：`prepare-gen1` compile-only rc=0（`aac1053-compile.exe` 15,959,344 B），`r14-nativegroups` 3 组 48 例 PASS。**首败**：Gen1 `verify.view-escape` `source_catalog.at` 整元素 `List<Str>.get`（已修 `ed5b89aaf`）；`v01_edit_reopen` 初始无差异/溢出已改 `SRCSUM`；`v02` 用错 profile 已改 auto 包。

2026-12-22 · stage: work · PLAN-1428 r2 (update) · HEAD `bfc27b19c` · 增补验证：原生 V-03 矩阵 `r19-native` 加入 `semantic_tree.span_text` 贴 EOF 分块（32768/65536 B 中文写 EOF `SPAN bytes=.. chars=n-2 tail=20013`，build `22.82s`）；两文件全链 `r22-full` cold/nine/bad/repaired 全绿（ABC 224，exec 1/9/null/1，bad `ERROR bind.unresolved 1 util.at 28..34`）；手写对照原生重放 `r21-semantic`（`prepare-native -- <dir> semantic` 产出 `aac1047-driver.exe`，`AAC1047_NATIVE_DIR`）`v01_handwritten_control_native_parity_two_file` PASS（1→9→nosuch(ABC 空)→修回 1，inventory `main\nutil` 格式）；`generated_project.rs` 6+2 例本地单跑通过（含两 ignored 原生重放）。`r20-full` 曾尝试在同 AV 树内编译手写对照，`full-handwritten` 在 aggregates 车道报 `instances_methods` `verify.type-mismatch`（旧手写全语义闭包不走该装配），已回退；手写对照按 1424/1426 既有方式走 `prepare-native semantic` 驱动。

2026-12-22 · stage: work · PLAN-1428 r2 (update 2) · HEAD `96d8eea0e` · 增补：① `generated_project.rs` 绑定驱动新增 `catalog_file_identity`（`FILE 0 main.at public ws.main 0..51 0..36`、`FILE 1 util.at public ws.util 51..83 36..59`）与 `out_imports`/`out_import_text` 通道（`imports=1 itext=17`、`IMPORT owner=0 guard=-1 path=ws.util.hello target=util target_id=1`）断言（`7de719342`）；② 全链 `prepare-m4-project full` 增加 V-02 跨模块插值场景（`r26-full`）：`v02_full_fstr_hir` 在生成闭包全链 HIR 中保留手写 `__fstr` 调用（`call` 到 `ws.util.__fstr`、实参 `"手写"`）并把 `f"中文😀${name}尾"` 降为 `add_str`（`"中文😀"`/`name`/`"尾"`）；`v02_full_fstr_bad` 报 `CATALOG_ERR MODULE_ERR SYNTAX util.at` 且无 ABC；`v02_full_fstr_rep` 恢复编译 `MIR aac.base-mir/1 563` + ABC 563；V-01 四态仍 224 B ABC 执行 1/9/null/1（耗时 `4.3–19.1s`，显式准备道）。③ `ace-aac-frontend` 组在 `7de719342` 复跑 `r23-frontend`：69 执行 / 2 原 ignore 排除，`gate_passed=true`，wall `16.75s`，新增 7 例单测 `3.375s–8.350s` 均 `<=10s`。

2026-12-22 · stage: work · PLAN-1428 r2 (update 3) · HEAD `3483e2eea` · 增补 V-02 坐标：`generated_project.rs` 自动配置捕获驱动通过 `source_position.position_report` 输出真实捕获片段的 `POS <idx> <line col8 col16 back8 back16>|...`，测试用独立 Rust 行/UTF-16 列 oracle（`len_utf16`、CRLF 行号）逐捕获断言起点/终点坐标一致（`v02_generated_fstring_captures_flags_crlf` PASS，`7.41s`）；`source_position.at` 接入 `generated_auto_modules` 闭包。捕获原文范围、片段 `format_text_flag=16`、合成 `__fstr` `flag_generated=8`、手写 `__fstr` `0`、错误诊断精确切片与修复样本 `CAPS=1` 同例复核。`generated_project` 全模块 6 例 + 2 ignored 原生重放全绿（单跑 `8.33s`/`1.02s`）。

2026-12-22 · stage: work · PLAN-1428 r2 (update 4) · HEAD `fb46c80c1` · 增补：① 原生 V-03 矩阵 `r27-native`（build `22.71s`）新增 `fstr_cross_page`：33,091 B（>32768 B 跨 host 页、<65536 B）含真实 `f"中文😀${name}尾"` 源在生成原生驱动得 `FSTR rc=66 rows=66 caps=2 diags=0`，证明跨页真实捕获无诊断；`fstr_small` 87 B 同得 `caps=2`；`fstr_over_64k` 66040 B 仍 `rc=-3`（待 T-04b 重锁）；② `generated_project.rs` 原生重放新增 `fstr190`/`fstr33000` 捕获断言与 >64 KiB 重锁感知断言（当前锁定含 `bytes <= 65536 - paged_len(out)` 时要求 `rc=-3`，重锁后自动要求 `caps=2 diags=0`）；③ Parser-021 `T-04b` 会话正在 `plan-021-dev` 写入（`aace_codegen.rs` `rt_fstr_format_room` 去扁平上限并批处理分页、`parse_semantic_source_host` 双向转换、`ast_merge_lex_diags`、`dialect_cmd.rs` 重复 `--target`/静默标志拒绝；未提交，未重生成 8 配置包），T-03 仍等其交付后重锁重测。

2026-12-22 · stage: work · PLAN-1428 r2 (update 5) · HEAD `812f51b1e` · `v01_generated_two_file_edit_reopen_matches_cold_rebuild` 合并冷读/编辑重开为两次驱动调用（原 9.199s 薄裕量）；`ace-aac-frontend` 组 `r29-frontend` 复跑：69 执行 / 2 原 ignore 排除，`gate_passed=true`，wall `17.37s`，7 个新用例单测 `3.201–9.066s` 均 `<=10s`（`v01_..._binding_failure_and_repair` 9.066s、`edit_reopen` 8.406s、`v02_..._captures_flags_crlf` 8.26s、`cold_and_nine` 8.074s、`missing_import_and_cycle` 6.481s、`error_repair` 4.352s、`v03_real_cross_page` 3.201s）。

2026-12-22 · stage: work · PLAN-1428 r2 (update 6) · HEAD `812f51b1e` · `prepare-m4-generated` scalar 全链复放（`r30-m4gen`，`--features m4-generated-driver`）一致：`module_count=35`、`abc_bytes=280`、`abc_blake3=110ecfaf0ca54cd46e4360fd617650394b93d68624df3169e16ccae7e9666ebb`、`exec_result=14`、`bad=ERROR source.syntax 0 0..32`、`GENERATED_PIPELINE_EXEC_14_OK`。

2026-12-22 · stage: work · PLAN-1428 r2 (update 7) · HEAD `f1ce9722f` · `r32-native`：原生驱动 `fstr` 模式输出捕获 `cap0=.. cap1=..`；33,091 B 样本把 `f"中文😀${name}尾"` 放在 33,000 B 填充之后（捕获 `33054..33064`、`33071..33074` 均在 32,768 B 页界之后）得 `FSTR rc=66 rows=66 caps=2 diags=0`，87 B 样本 `caps=2 diags=0 cap0=50..60 cap1=67..70`；`fstr_over_64k` 66040 B 仍 `rc=-3`（锁定包 65,536 上限，待 T-04b 重锁后按重锁感知断言自动要求 `caps=2`）。`generated_project` 忽略重放 `r32-native` 2/2 PASS（`1.0s`）。

2026-12-22 · stage: work · PLAN-1428 r2 (update 8) · HEAD `664519bc5` · 最新 10 组冻结并集 `r34-union10`（debug/test，Gen1 重制备 `r33-gen1` 绑定 `source_catalog.at` 最新守卫）：`gate_passed=true`、`source_state == prepared_source_state`、driver `125.127s`；10/10 组 PASS 511 执行：`ace-aac 28`、`ace-aac-frontend 69（2 原 ignore 排除）`、`ace-aac-incremental 24`、`ace-semantics 307`、`ace-lowering 12`、`ace-spark-av 4`、`ace-spark-a2r 19`、`ace-aac-host 15`、`ace-aac-bridge 11`、`ace-aac-gen1 22（13 原条件排除）`；新用例单测最高 `8.564s`（`v01_..._binding_failure_and_repair`，含 live valid→bad→repaired 复读），其余 `8.321/8.227/6.913/6.687/4.690/2.696s`，均 `<=10s`。`catalog_locate` 增加行界守卫（越界 `LOCATE_ERR`），绑定驱动测试覆盖。

2026-12-22 · stage: work · PLAN-1428 r2 (update 9) · HEAD `0682c5b8e` · `r35-native`（V-03 实跑峰值，`/usr/bin/time -f %M`，native ARM64）：59999 B `3200 KB`（0.012s）、60000 B `3200 KB`（0.020s）、60001 B `3192 KB`（0.012s）、204800 B `4960 KB`（0.033s）、524288 B `8960 KB`（0.080s）；其余样本（524289 RESOURCE、页边坏 UTF-8、32768/65536 EOF decode+span+parse、小样本/跨页 `f"..."` 捕获）与 `r32-native` 一致。畸形/超限样本不发布产物。

2026-12-22 · stage: work · PLAN-1428 r2 (update 10) · HEAD `ddea83f25` · **两仓实测差异（当前 `auto-parser@288c0bc` 生成包 vs `auto-lang` 消费）**：Parser-021 T-04 记录 `t04_real_format_capture_flags_and_negative_controls` `RC=111 ROWS=111 CAPS=2 DIAGS=0`、捕获 `140..150`/`157..160`、合成 `__fstr` 位 8、片段位 16、手写 `__fstr` 位 0、坏插值严格 `-7`、kind 10 诊断 `36..37`；`t04_real_auto_lang_adapter_dual_path` 记录 1427 适配器严格 `-8`（`project_format_text` 先于 `assert_lossless`），由本案 `e0d8cf72d` 修正后生成适配器同源同输入为 `OK STRICT=111 SROWS=111 OBS=111 OROWS=111 CAPS=2 DIAGS=0`、捕获 `140..150`/`157..160`、标志 16/8/0，与 Parser-021 实测一致；手写对照（`prepare-native semantic`）两文件 1/9/拒绝/1 与生成全链 `r36-full` 一致（ABC 224，bad `ERROR bind.unresolved 1 util.at 28..34`，无 ABC）。仍存差异：生成包 `rt_fstr_format_room` 扁平 `65536` 上限（`fstr_over_64k` 66040 B `rc=-3`，待 Parser-021 T-04b 交付）；生成包五模块 `use` 闭包与手写 `source_ast`/`syntax_*` 不同（设计内），`frontend_parse_semantic_source` 生成适配器 `mode` 只接受 0（设计内契约）。`r36-full` 以 CRLF 第二文件样本复跑 V-02 全链（`v02_full_fstr_hir` 19.30s、`bad` `CATALOG_ERR MODULE_ERR SYNTAX util.at` 5.37s、`rep` `MIR aac.base-mir/1 563` 15.67s）全部符合预期。

2026-12-23 · stage: work · PLAN-1428 r2 (update 11) · HEAD `9d00ec741`（前置 `0dd4db32f`/`e37507906`） · `generated_project.rs` 增补 2 例：① `v01_generated_two_file_same_name_resolves_by_module`：两模块同名 `f` 时按导入路径消歧（`use ws.a.f`→`target_loc=1 a.at 7..`、`use ws.b.f`→`target_loc=2 b.at 7..`，另一模块声明不成为绑定目标）；② `v02_generated_fstring_aac_profile_capture`：`aac` 工程 profile（`format_mode()=3`）真实 `f"中文😀${name}尾"` 捕获 `CAPS=2 DIAGS=0`、片段范围与标志 16、合成 `__fstr` 位 8。`ace-aac-frontend` 组 `r39-frontend`：71 执行 / 2 原 ignore 排除，`gate_passed=true`，wall `17.73s`，9 个新用例单测 `3.337–9.420s` 均 `<=10s`（`edit_reopen` 合并为单次驱动调用后 9.42s、`binding_failure_and_repair` 9.275s、`same_name` 9.056s、`catalog_binding_cold_and_nine` 7.679s、`captures_flags_crlf` 6.785s、`missing_import_and_cycle` 6.746s、`aac_profile_capture` 5.994s、`error_repair` 4.916s、`v03_real_cross_page` 3.337s）；`generated_project` 全模块 10 例（8 + 2 ignored）单跑 `8.59s`。

2026-12-23 · stage: work · PLAN-1428 r2 (update 12) · 复建命令（在 `~/.codex/worktrees/lang-1428/auto-lang`，`RUSTC_WRAPPER=""`）：① 生成工程原生 V-03 矩阵与驱动：`cargo run --offline -p ace-aac-syntax-conformance --features m4-generated-driver --bin prepare-m4-project -- <new-abs-dir>`（写入 `samples/`、`aac1428-project-driver`、`summary.json`）；② 两文件全链（V-01/V-02）：同命令追加 `full`；③ 手写对照原生重放：`cargo run --offline -p ace-aac-syntax-conformance --bin prepare-native -- <new-abs-dir> semantic`，并 `AAC1428_NATIVE_DIR=<①目录> AAC1047_NATIVE_DIR=<③目录> cargo test --offline -p ace-aac-syntax-conformance --features portable-frontend --test portable_frontend m4::generated_project -- --ignored`；④ 固定组：`python3 scripts/fixed-tests.py ace-aac ace-aac-frontend ace-aac-incremental ace-semantics ace-lowering ace-spark-av ace-spark-a2r ace-aac-host ace-aac-bridge ace-aac-gen1 --prepare-only --out <dir>` 后 `--run-prepared <dir>/prepared.json --out <dir2>`（Gen1 组需先按 1406 方式制备 `AAC1053_GEN1_DIR`，本会话 `r33-gen1`：`cargo build --locked --offline --profile runtime-dev --target aarch64-unknown-linux-gnu -p ace-collections-runtime -p ace-text-runtime -p ace-sched-runtime`，`cargo build --locked --offline -p ace-aac-bridge -p ace-aac-gen1-conformance --bin gen1-worker --bin prepare-gen1 --bin ace-aac-bridge`，`objcopy --strip-debug` 两工具副本，`ACE_PREPARE_GEN1_COMPILE_ONLY=1 ACE_LINUX_ELF_LINKER="$(rustc --print sysroot)/lib/rustlib/aarch64-unknown-linux-gnu/bin/gcc-ld/ld.lld" ACE_AAC_COLLECTIONS_LIB=<worktree>/target/aarch64-unknown-linux-gnu/runtime-dev/libace_collections_runtime.a ACE_AAC1053_BRIDGE=... ACE_AAC1053_WORKER=... target/debug/prepare-gen1 <dir>/c3`）；⑤ V-03 原生矩阵报告含 `samples/` 与 `summary.json`；尾部 `fstr_over_64k` 的 `capped` 字段在当前锁定包为 `true`（`FSTR rc=-3`），重锁后自动要求 `caps=2 diags=0`。`r40-native` 原生 parse 增报末尾 `fn-item` 声明位置：59999..524288 B 均 `decl=2 0 entry.at 0..26`（完整目录到文件末尾）。

2026-12-23 · stage: work · PLAN-1428 r2 (update 13) · HEAD `4eeee7097` · ① 原生矩阵 `r43-native` 增加 `fstr_512k`（恰 524,288 B，`f"前缀${name}后缀"` 位于页界后）：当前锁定包仍 `capped=true`→`FSTR rc=-3`（已写入重锁感知断言，T-04b 重锁后要求 `caps=2 diags=0`）；`fstr_over_64k` 66040 B 同。② 手写原生 semantic 驱动（`r21-semantic`）实测 524,288 B 含 `f"..."` 模块可完整 parse 成 `MIR aac.base-mir/1 547`（`1.7s`），66032 B 同（`MIR .../1 547`），对端可作为重锁后生成版预期基准。③ 原生 `run_parse` 增报末尾 `fn-item` 声明位置，59999/60000/60001/204800/524288 B 均 `decl=2 0 entry.at 0..26`，V-03「核末尾声明和位置」已断言。

2026-12-23 · stage: work · PLAN-1428 r2 · outcome: work T-01..T-04 evidenced on committed code · worktree: `~/.codex/worktrees/lang-1428/auto-lang` (`plan-1428-dev`, base `aace-dev@e03ffbb90`, HEAD `bfee2fb9b`, 依赖 `auto-parser@8125b5c` 只读) · artifacts: `~/autostack/plan-artifacts/plan-1428/`:
- **T-03（Parser-021 T-04b 重锁与 >64 KiB 复测）**：Parser-021 于 `plan-021-dev@8125b5c` 交付 T-04b（`AACE_GENERATOR_REVISION=v2-fstr-capture-t04b`，去 `rt_fstr_format_room` 65536 扁平上限与 `paged_len(marks) > 65532`、`rt_paged_append_slice` 分页批写、`parse_semantic_source_host` 256↔32768 双向、`aace_incremental_report` 字节域、`--check` 严格字节比较、`parse_cst` lexd/`project_format_text` 原子/`paged_push_with` 守卫、CLI 重复 `--target`/静默标志拒绝、`emit_aace_frontend_rust_fileset`；`t04b/profiles/` 8 配置新包、`handoff-1428-relock.md`、`profiles-summary.json`）。本案用 `/home/zpm/autostack/plan-artifacts/plan-1428/r44-relock` 以 `plan-021-dev@8125b5c` 的 CLI 自生成 8 配置，与 Parser-021 交付包逐字节一致（0 diff），经 `tools/relock_profiles.py` 重锁 `tests/aac-syntax/fixtures/aace-frontend/` 40 文件 + `profiles.locked.json` + `scalar/manifest.json` + `m4_profiles.rs`（`AUTO_PARSER_COMMIT=8125b5c…`、`grammar_id` 不变、`source_hash`/`domain_hash`/计数/字节/SHA-256 更新），提交 `b0e8d13f9`；SD-01 同步到 `bfee2fb9b`。重锁后 `portable_frontend` **71/71 PASS**（19.34s，2 原生重放 ignored）；`generated_profiles` 14 例、`generated_project` 10 例（8 + 2 ignored）、`domain_rows` 12 例全绿。**生成包 >64 KiB/512 KiB 实测**（`r45-native-relocked`，原生 ARM64 驱动 build `23.30s`，blake3 `735ecb40…`）：`fstr_over_64k` 66,040 B `FSTR rc=66 rows=66 caps=2 diags=0 cap0=66004..66010 cap1=66017..66023`；`fstr_512k` 524,288 B `rc=66 caps=2 diags=0 cap0=524252..524258 cap1=524265..524271`；`fstr_small` `caps=2 cap0=50..60 cap1=67..70`；`fstr_cross_page` 33,091 B `caps=2 cap0=33054..33064 cap1=33071..33074`；59999/60000/60001/204800/524288 B parse 全绿（`0.011–0.077s`，`decl=2 0 entry.at 0..26`），524289 `MODULE_ERR RESOURCE`，页边坏 UTF-8 `MODULE_ERR UTF8`，32768/65536 decode+span+parse 全绿。**两文件全链** `r46-full-relocked`：cold/nine/bad/repaired `ABC 224` exec 1/9/none/1，bad `ERROR bind.unresolved 1 util.at 28..34` 无 ABC；V-02 全链 CRLF：`v02_full_fstr_hir` 保留手写 `__fstr` 调用与 `add_str`（19.0s），`bad` `CATALOG_ERR MODULE_ERR SYNTAX util.at`（5.3s），`rep` `MIR aac.base-mir/1 563`（15.4s）。手写对照 `r21-semantic` 两文件 1/9/bad/repaired 与生成版一致，并实测 66,032 B 与 524,288 B 含 `f"..."` 可成 `MIR aac.base-mir/1 547`（1.7s）。
- **T-04（冻结并集与两仓差异）**：`r47-union10`（`bfee2fb9b`，debug/test，prep `117s` 量级，driver `125.330s`，`gate_passed=true`，`source_state == prepared_source_state == 692ea6a73d299137…`）：10/10 组 PASS 513 执行：`ace-aac 28`、`ace-aac-frontend 71（2 ignored 原排除）`、`ace-aac-incremental 24`、`ace-semantics 307`、`ace-lowering 12`、`ace-spark-av 4`、`ace-spark-a2r 19`、`ace-aac-host 15`、`ace-aac-bridge 11`、`ace-aac-gen1 22（13 原条件排除）`。新用例单测最高 `9.168s`（`generated_project::v01..._catalog_binding_cold_and_nine`），其余 `8.817/8.501/8.092/8.015/7.734/7.645/7.314/7.215/6.878/6.364/6.221/5.568/5.379s`，均 `<=10.000s`。两仓差异：生成包 `8125b5c` 与 Parser-021 实测一致（`RC=66 CAPS=2 DIAGS=0`、捕获偏移、标志 8/16/0、坏插值严格 `-7`、kind 10），1427 适配器严格路径在 `e0d8cf72d` 调序后与 Parser-021 原始预期从 `-8` 变为 `OK STRICT=66`（同源同输入；该差异为此前跨仓发现的缺陷修复结果）；生成包与手写 `source_ast`/`syntax_*` 闭包互斥（设计内）；`frontend_parse_semantic_source` 生成适配器仍仅接受 `mode=0`（契约设计）。**交 1431**：`catalog_file_identity`/`catalog_locate`/`out_files` 6 列行契约。**交 1430**：`catalog_project` 导入边 8 列行 + 文本偏移。待 T-05 独立复审。

2026-12-23 · stage: review · PLAN-1428 r2 (Round 1) · outcome: `needs_fix` · reviewed_commit: `bfee2fb9b9ab732ba10addf0dc550b7eb3d6ad6f` · independent read-only reviewer (separate context) · next: work on F-01.
- Findings: **F-01 (blocking, AC-02/AC-03)** — V-03 "trailing declaration and position" was mislabeled: `big_program` put `fn main` at offset 0 and comment filler at EOF, so `decl=2 0 entry.at 0..26` asserted the first declaration as if trailing. Fix: place filler first and `fn main` at EOF; assert `catalog_locate` returns the EOF range (`N-27..N-1`, name ident `N-24..N-20`) and comment/§9 wording.
- Non-blocking notes: `frontend.rs::v03_real_cross_page_source_parse_generated_and_handwritten` name/comment overstates host 32,768 B coverage (only 256 internal page; host boundary covered natively in `prepare-m4-project`); generated adapter profile stubs/`mode` contract divergence documented in SD-01; unused imports in `source_catalog.at`/`syntax_smoke.at`; V-02 HIR check could pin `ws.util.__fstr`; `position_report` new guard lacks explicit bad-length regression.
- Re-verified in review run: `m4::generated_profiles` 14/14 PASS (37.7s), `m4::generated_project` 8+2 ignored PASS (56.3s), re-lock byte/SHA match 0 mismatches, T-02b items present in code, `rustfmt --check` clean except pre-existing `native.rs` lines.
2026-12-23 · stage: work · PLAN-1428 r2 (review repair) · fix commit `94a3e0c2c`: F-01 `big_program` now filler-first + `fn main` at EOF with byte-exact declaration/name ranges asserted (`59999..524288 B` e.g. 524288 → `decl=2 0 entry.at 524261..524287`); driver derives the trailing name row from the AST (no hardcoded `3..7`); tightened V-02 HIR check to pin declaration `ws.util.__fstr` and `callee: "d40"`; corrected `frontend.rs` cross-page test name/comments to note native host-boundary coverage; removed unused imports in `source_catalog.at` and `syntax_smoke.at`. Rebuilt native driver `r52-native` (build `22.98s`, blake3 `f64c3eff…`) all 13 samples PASS; replay `r52-native` + `r21-semantic` 2/2 PASS; full lane `r53-full` all 7 rows PASS (cold/nine/bad/repair ABC 224 exec 1/9/null/1; `v02_full_fstr_hir` 20.06s; bad 5.60s; rep 16.13s); `generated_project` 10 例（8+2 ignored）PASS. Pending Round 2 independent re-review.

2026-12-23 · stage: review · PLAN-1428 r2 (Round 2) · outcome: **pass** · reviewed_commit: `94a3e0c2c69ad28ca750211277cf0395540fbe40` · independent read-only reviewer (same reviewer, separate context) · [formal review](../../reviews/plan-1428.md). F-01 closed: `big_program` now places filler first and the sole `fn main` declaration at EOF; assertions require `decl=2 0 entry.at <N-27>..<N-1>` and name ident `<N-24>..<N-20>` (independently checked `r52-native/samples` bytes: decl_start 59972/59973/59974/204773/524261 to EOF); driver derives trailing name row from AST. Non-blocking follow-ups confirmed (V-02 HIR pins `name: "ws.util.__fstr"` + `callee: "d40"`; `frontend.rs` comments corrected; unused imports removed). Reviewed scope: AC-01 pass with limits, AC-02 pass, AC-03 pass; residual limits: native/full lanes not re-run by reviewer beyond `r52-native` replay, 10-group union inspected from recorded receipts (merge re-ran at `94a3e0c2c`: `r55-union10` 10/10 groups 513 executed, gate true, state `5b55dc85…`, driver `126.406s`; `r54-gen1` re-prep rc=0), pre-existing stale `auto-parser@2f7175c` comments in `domain_rows.rs`/`incremental.rs` out of fix scope.

2026-12-23 · stage: merge · PLAN-1428 r2 · outcome: **pass** · delivery commit `94a3e0c2c69ad28ca750211277cf0395540fbe40` fast-forwarded onto `auto-lang/aace-dev` (`e03ffbb90…` → `94a3e0c2c…`; `git diff 94a3e0c2c aace-dev` empty; `Cargo.lock` unchanged); SD-01 `docs/specs/auto-ac/aac-source-frontend.md` PLAN-1428 section landed; [report](../../reports/plan-1428.md); [review](../../reviews/plan-1428.md); roadmap row updated; archived at `docs/plans/archive/1428-m4-aace-generated-project.md`. Frozen union re-run at fix commit `r55-union10` (10/10 groups 513 executed, gate true, state `5b55dc85…`, prep `18.716s`, driver `126.406s`, Gen1 re-prep `r54-gen1` rc=0). Pending handoff: 1430/1431/1432, M4-W (Windows), M4-A (Aunix x64), Parser-021 `T-04b` merge to `auto-parser/main`.
2026-12-23 · stage: merge · cleanup verified · worktree `~/.codex/worktrees/lang-1428/auto-lang` (clean, 0 symlinks) removed; merged branch `plan-1428-dev` (`94a3e0c2c`, contained in `aace-dev`) deleted; empty group dir removed; plan scratch `~/autostack/plan-artifacts/plan-1428/` (392,053 files / 8.8 GB) deleted and recorded in `.retention/policy.json` (`deleted` entry with plan/review/report SHA-256 + `landed_commit 94a3e0c2c`). No named holds. Artifact freshness/batch: 1428 not a 10-multiple or milestone closing, no `cargo t all` due.

## 10. 待澄清事项

若生成器只提供空捕获，Parser-021 负责人按既有 V-03 提供修复和回归。本案继续双文件工作，待新版实际从原文产生捕获再验插值。
