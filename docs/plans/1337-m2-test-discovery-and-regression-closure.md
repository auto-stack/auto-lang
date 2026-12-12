---
plan_id: PLAN-1337
status: drafting
feature_name: M2 测试发现、失败归因与回归交接
author: [Codex]
created_at: 2026-12-12
updated_at: 2026-12-12
plan_revision: 1
supersedes_spec_components: []
new_spec_components: []
touched_goals: []
affects: [ace-a2x, auto-test-cases, auto-tool-execution, auto-ui-compiler, auto-ui-runtime, age-ace-session]
current_step: 0
total_steps: 7
---

# [PLAN-1337] M2 测试发现、失败归因与回归交接

## 0. 变更摘要

承接[跨仓盘点](../m2-cross-repo-plan-audit-2026-12-12.md)发现的验证缺口。先确认用例实际进入常规测试入口，再逐项解决失败、验证生产路径。交给 [1324](archive/1324-m2-windows-app-acceptance.md) 和 [1336](1336-m2-retirement-tail-and-joint-acceptance.md) 可追溯到候选的结果。当前仅起草。

## 1. 目标

对照已知 8 个 UI 失败、1 个特征组合构建失败、5 个漏发现候选、上次批量回归的 2 个失败项及 2 个语义反例。逐项给出原契约、入口、实际结果和处理结论。重合用例按完整测试名和配置去重。适用项不得带红、缺证或以跳过结案。

## 2. 架构方案

沿用语言仓固定组、UI 自有 Cargo 入口和应用实窗验收。维护一份按用例列出的摘要，比较源码声明、Cargo 目标、运行器发现、实际运行和断言结果。仅在测试接线和小范围修复内工作。遇到新语义、跨层接口变更或大规模重构，先交责任计划设计与修复，保留阻塞记录并复验。M3-A 负责全领域覆盖差量。

## 3. 技术栈

Rust、Cargo、nextest、[固定组](../../scripts/test-groups.toml)、ACE A2X、AutoUI 编译器及桌面桥。确认后在专属分组工作树执行，同组 auto-lang、auto-down、auto-ui，按实际入口补兄弟仓。禁止链接目录。开工登记 `D:/autostack/plan-artifacts/plan-1337/`，按仓隔离临时源码、日志和外置 target。常规构建留在专树。归档前摘要写回本计划，按 AGENTS 清理自有材料。

## 4. 需求分析与背景调查

- [总览](../specs/overview.md)、[Design 55](../design/55-ace-m2-complete-language-and-product-replacement.md)、[61](../design/61-age-ui-async-and-viewport-query.md)、[77](../design/77-autoui-compiler-ace-frontend-cutover.md)、[旧测试分流](../specs/ace-migration/legacy-test-triage.md)和[三端矩阵](../specs/ace-migration/m2-three-backend-parity.md)给出验收边界。迁移记录与实际运行逐项比对。
- 2026-12-12 历史定向样本为 Lang `d78b2245d5`、UI `6d181232`、Down `5133132`、Web `dab82d5`。2,211 实跑中 2,203 通过、8 失败，8 项隔离重放均失败。视频组合编译未过，另有 SDK 夹具未解析。手工运行的 CT 3 项另计。样本不能推断覆盖率或最终结果。
- UI `c5ad517b` 与 `7b5375fb` 已在 1324 Windows 和 1336 开发分支，盘点时 UI 主线 `45c36f5631` 尚未包含。优先消费已有修复。1336 T-01 独占 22 份外部夹具与四仓入口，T-03/04 负责三端和最终批量回归。1324 与 UI-180 保留应用和画廊验收。本计划核对交接身份，避免重复改同一文件或重跑全量。
- [上次批量记录](.last-batch-regression.json)覆盖 `3f9a9926f3`，32 项通过、2 项失败、2 项不适用。旧包名与当前分组需按代码重新定位。

## 5. 详细设计

每行记录仓、提交与脏差异、锁文件摘要、工具链、平台、包/目标/特征/完整名、原判据、发现/执行/过滤/忽略数、首败、责任方、修复提交、复验和未决原因。另列准备、发现、运行、清理和总耗时。区分实现错误、测试过期、接线错误、环境问题和规范未定。缺包或编译失败不得算执行。相同版本、输入与命令才复用结果。

### 规范增量

预期无用户可见语义变更。测试需守住已有协议和负控。若需改变产品契约，须在责任计划记录设计依据、规范增量与复验范围，再由本计划接收。复审时按实际影响核定元数据。

## 6. 测试设计

以下为待执行入口。语言仓运行 `cargo t`，UI 命令在同组 auto-ui 执行。先用 `cargo metadata --locked --offline --format-version 1` 核目标和实际依赖路径，按相同配置用 `-- --list` 或 nextest 清单核名，逐项隔离重放再跑职责组。

| ID | 操作与判据 | 验收 |
|---|---|---|
| V-01 | 检查 `crates/a2x-worker/Cargo.toml` 的 `autotests = false` 和 `tests/ct_lane_936.rs`，核显式目标或 conformance 模块注册。`cargo t ace-a2x` 实跑 3 项且各一次。Rust/C 均验证相同调用点随函数体变化得到 42→43，混有数字 4、2 的无关文本必须失败。 | AC-01 |
| V-02 | 复查 `crates/auto-ui-compiler/src/ui_gen/vue/mod.rs` 的 `test_pattern_to_handler_name`、`test_actions_menubar_synthesis`。`cargo test --locked --offline -p auto-ui-compiler --features ui --lib` 核两项真实发现与断言。`cargo test --locked --offline -p auto-ui-compiler --features ui --test vue_theme_container` 核显式 dark_mode、无字段回退、根作用域和切换。错误处理器映射或跨容器取色须被检出。 | AC-01、02 |
| V-03 | `cargo test --locked --offline -p auto-ui-runtime --features ace-bridge --lib -- ui::ace_source_prep:: ui::ace_back_api:: --test-threads=1`，另以 `ace-bridge,mpv-widget` 原样重跑并实跑受改 mpv 模块。四项签名/Optional 须保留 URL、请求体、解码、空值及实际生成客户端编译和等待一次。复核 `mpv/widget.rs` 五处 E0509 与析构。 | AC-02 |
| V-04 | 沿 V-03 隔离 `p112_normalizes_the_real_025_store_model`、`real_u03_apps_load_through_desktop_bridge`、`u3_useweb_vm_adapter_resolves_and_executes_real_auto_fn`。025 核共享 SegRow，原合成行为单设输入。018 与 022 分开装载，核 BooksStore 消费。未挂载拒绝，合法挂载后执行得 42。`cargo test --locked --offline -p age-ace-session --tests -- --test-threads=1` 验集成消费者。 | AC-02 |
| V-05 | `cargo t auto-test-cases auto-tool-execution` 核 `aac_baseline` v01～v06 与 `exec_lifecycle::deadline_covers_blocked_stdin_with_unowned_holder`，留原始失败与隔离结果。目标移动时追等价判据和当前完整职责组。核 1336 T-01 的 22 行和四仓子结果身份，未交付的逐项留在 1336。 | AC-03 |
| V-06 | 普通与调度入口分别对比 `reply(true)`、`let b = true` 后 `reply(b)`，核布尔类型、诊断及结果。用 `print("List<str>")` 对照实际类型位置验证 `normalize_owned_text_lists` 不改字符串。记录默认与显式兼容配置。若命中 M2 承诺则补受影响 `cargo t ace-semantics ace-av`、V-03 和 1336 适用同源格。其余具名交 M3-A 并写明范围依据。 | AC-03 |
| V-07 | 冻结后逐行核首败、真实断言、重放、适用组与消费者。反查零命中、缺一个后端、错特征或错提交的结果均不能签收。检查变更文件格式、告警、调试输出和 `git diff --check`。 | AC-04 |

Windows 排除 Linux/WSL，不计通过。Linux 交专用环境。保留原 ignore、平台和里程碑条件，ACE 压力与图形全量按原档独立安排。不得删例、放宽预期、降低规模或用新增跳过消红。

## 7. 验收标准

- AC-01（work）五项逐一证明是否漏注册，适用项经正式入口各执行一次，保留正反例。
- AC-02（work）8 个历史失败和视频组合逐个追溯到原判据，原组及受影响消费者实跑通过。业务行为变化有规范依据。
- AC-03（work）两项批量失败与两类反例有当前结果、影响判定及责任人。M2 适用缺陷闭合，外部夹具待办与 1336 一一对应。
- AC-04（review/merge）独立复审核对完整分母、差异、负控与身份。落主后把可复用记录、仍需重验的范围交 1324/1336。最终全量及标签归 1336。

## 8. 执行步骤

- [ ] T-01（work）核[盘点](../m2-cross-repo-plan-audit-2026-12-12.md)、`scripts/test-groups.toml`、UI Cargo 入口及两条开发线，冻结 V-01～06 清单，按 AC-01～03 记录首败。
- [ ] T-02（work，依赖 T-01）核 `crates/a2x-worker` 注册与常量判据，执行 V-01，验 AC-01。
- [ ] T-03（work，依赖 T-01）核 UI 编译器 Vue 模块与 `tests/vue_theme_container.rs`，执行 V-02，验 AC-01/02。
- [ ] T-04（work，依赖 T-01）对齐 1324 已有修复，核 UI runtime 的 `ace_back_api.rs`、`ace_source_prep.rs`、`mpv/widget.rs` 及真实调用者，执行 V-03/04，验 AC-02。
- [ ] T-05（work，依赖 T-01）核 `crates/auto-test-cases/src/aac_baseline.rs`、`crates/auto-tool-execution/tests/exec_lifecycle.rs`、异步与预处理反例，执行 V-05/06，验 AC-03。
- [ ] T-06（review，依赖 T-02～05）按 V-07 独立复审所有 AC，未解必做项退回，核规范影响和遗漏。
- [ ] T-07（merge，依赖 T-06 通过）在冻结提交复核受影响组及消费者并集、落主身份和交接，证据摘要折回本计划，清理归档，验 AC-04。

## 9. 复审记录

2026-12-12 · stage: new | PLAN-1337 r1 | outcome: pass | next: work（待确认）。仅完成计划范围与文档核对，未启动实现、重放或独立复审。执行时在此追加各 V 项命令、版本、计数、退出码、首败与复验。

起草核对已逐仓比对 53 份既有编号计划与表内 53 个唯一键，分类计数 5/10/34/4。另核本计划 7 个任务、7 组验证和 4 项验收编号，以及盘点、计划、路线图的本地文件链接。未核远端可见性。

## 10. 待澄清事项

- T-01 由 1324/1336 和 UI 维护者核使用中的分支、修复版本与验收范围。禁止仅按分支名推断采纳。
- T-04 以正式装载和挂载契约决定修夹具还是修实现。T-05 对无规范依据的差异记录待裁定，归属未定时保持未通过。
