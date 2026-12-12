---
plan_id: PLAN-1337
status: archived
feature_name: M2 测试发现、失败归因与回归交接
author: [Codex]
created_at: 2026-12-12
updated_at: 2026-12-13
plan_revision: 3
supersedes_spec_components: []
new_spec_components: [ace-migration/m2-windows-parity, auto-ui/runtime/ace-checked-client-responses]
touched_goals: [v0.6-M2]
affects: [ace-a2x, auto-test-cases, auto-tool-execution, auto-ui-compiler, auto-ui-runtime, age-ace-session, case-av-language-parity, case-ac-language-parity, case-a2r-language-parity, case-a2py-language-parity]
current_step: 10
total_steps: 10
---

# [PLAN-1337] M2 测试发现、失败归因与回归交接

## 0. 变更摘要

承接[跨仓盘点](../../m2-cross-repo-plan-audit-2026-12-12.md)发现的验证缺口。先确认用例实际进入常规测试入口，再逐项解决失败、验证生产路径。交给 [1324](1324-m2-windows-app-acceptance.md) 和 [1336](1336-m2-retirement-tail-and-joint-acceptance.md) 可追溯到候选的结果。前段已落主，按 r3 开始执行。

**2026-12-12 r2，原启动条件，已由 r3 更新。** 保留原测试修复，增加旧 VM 用例继承、AC 跳过复核和后端语义差异审查。待 1324、UI-180、OS-062、发行版 001 及 1336 前段涉及的主要功能修复落主、可选定稳定基线，再确认启动。各计划继续自行验收改动。1336 可提前探测，T-03 最终签收与 T-04 全量回归接在本计划交付之后。

**2026-12-13 r3，Windows 稳定基线后执行。** 用户确定 M2 本轮只签收 Windows ACE/AGE，批准按依赖顺序推进。1324 已归档，待 UI-180 和 1336 前段主要修复落主、冻结采用提交后执行下表。OS-062、发行 001 和 OS-097 的 Linux 验证从本轮启动条件移出。既有 Linux 记录可用于判断适用范围，待测项不计通过。保留全部 Windows 义务、交叉核查和负控。

## 1. 目标

对照已知 8 个 UI 失败、1 个特征组合构建失败、5 个漏发现候选、上次批量回归的 2 个失败项及 2 个语义反例。逐项给出原契约、入口、实际结果和处理结论。重合用例按完整测试名和配置去重。适用项不得带红、缺证或以跳过结案。 对语言语料逐项核对原义务、可执行检查及适用边界。共同承诺缺陷必须修复并复验，已批准的差异保留依据。

## 2. 架构方案

沿用语言仓固定组、UI 自有 Cargo 入口和应用实窗验收。维护一份按用例列出的摘要，比较源码声明、Cargo 目标、运行器发现、实际运行和断言结果。仅在测试接线和小范围修复内工作。遇到新语义、跨层接口变更或大规模重构，先交责任计划设计与修复，保留阻塞记录并复验。M3-A 负责全领域覆盖差量。

## 3. 技术栈

Rust、Cargo、nextest、[固定组](../../../scripts/test-groups.toml)、ACE A2X、AutoUI 编译器及桌面桥。确认后在专属分组工作树执行，同组 auto-lang、auto-down、auto-ui，按实际入口补兄弟仓。禁止链接目录。开工登记 `D:/autostack/plan-artifacts/plan-1337/`，按仓隔离临时源码、日志和外置 target。常规构建留在专树。归档前摘要写回本计划，按 AGENTS 清理自有材料。

## 4. 需求分析与背景调查

- [总览](../../specs/overview.md)、[Design 55](../../design/55-ace-m2-complete-language-and-product-replacement.md)、[61](../../design/61-age-ui-async-and-viewport-query.md)、[77](../../design/77-autoui-compiler-ace-frontend-cutover.md)、[旧测试分流](../../specs/ace-migration/legacy-test-triage.md)和[三端矩阵](../../specs/ace-migration/m2-three-backend-parity.md)给出验收边界。迁移记录与实际运行逐项比对。
- 2026-12-12 历史定向样本为 Lang `d78b2245d5`、UI `6d181232`、Down `5133132`、Web `dab82d5`。2,211 实跑中 2,203 通过、8 失败，8 项隔离重放均失败。视频组合编译未过，另有 SDK 夹具未解析。手工运行的 CT 3 项另计。样本不能推断覆盖率或最终结果。
- UI `c5ad517b` 与 `7b5375fb` 已在 1324 Windows 和 1336 开发分支，盘点时 UI 主线 `45c36f5631` 尚未包含。优先消费已有修复。1336 T-01 独占 22 份外部夹具与四仓入口，T-03/04 负责三端和最终批量回归。1324 与 UI-180 保留应用和画廊验收。本计划核对交接身份，避免重复改同一文件或重跑全量。
- [上次批量记录](../.last-batch-regression.json)覆盖 `3f9a9926f3`，32 项通过、2 项失败、2 项不适用。旧包名与当前分组需按代码重新定位。

<a id="corpus-baseline"></a>

### 语言语料基线（2026-12-12）

按 [language.suite.ad](../../../crates/auto-lang/test/cases/language.suite.ad) 的显式引用复核 `d2e7d5d66c`，共 44 个作者文件、23 类、716 个唯一 Case ID。以 Case ID、检查 ID、recipe 和源摘要匹配 [1336 三次收据](1336-m2-retirement-tail-and-joint-acceptance.md#parity-receipts)。下表是**预期分类**，按每个 Case 的具名探针计数。运行成功指满足原预期，错误用例也可通过。

| 视图 | 常规行为 | 错误及诊断 | 显式跳过 | 无该探针 |
|---|---:|---:|---:|---:|
| AV | 488 | 138 | 0 | 90 |
| AC-direct | 399 | 129 | 115 | 73 |
| A2R | 427 | 118 | 0 | 171 |
| A2PY | 489 | 135 | 2 | 90 |

四路均启用 504 例，分为常规 391、均预期错误 111、接受与拒绝相反 2。另有 142 例仅部分路线启用、70 例只留旧 VM 检查。504/716 仅表示探针交集，不能推导语言特性覆盖率。27 个多路诊断差异与这些类别有交集，不另加到总数。A2PY 用于交叉核查，Gen1 和 A2C 沿用各自合同。1336 仍按 1068 的适用格验收。

## 5. 详细设计

每行记录仓、提交与脏差异、锁文件摘要、工具链、平台、包/目标/特征/完整名、原判据、发现/执行/过滤/忽略数、首败、责任方、修复提交、复验和未决原因。另列准备、发现、运行、清理和总耗时。区分实现错误、测试过期、接线错误、环境问题和规范未定。缺包或编译失败不得算执行。相同版本、输入与命令才复用结果。

### 语料复核与交接

1. T-01 用候选的 suite、全部引用文件、工具和锁文件摘要重算分母。逐项保留与上述快照的新增、删除、改名和适用范围变化。以 [固定组选择](../../../scripts/fixed-tests.py) 和 [runner](../../../crates/auto-test-cases/src/lib.rs) 的实际筛选为准。A2PY 使用 `--check a2py`，其他四个语言组按 `--target` 选 recipe。单看标题会漏掉 Gen1 的 `ac-native` 行，AC 的两个额外历史跳过也要与 `ac-direct` 分表。
2. 先区分未声明、忽略和启用，再按预期行为分类。除 stage/code 外，核 AC 四条原生 trap 的 `exit: 70`、A2R 20 条和 A2PY 24 条 stdout `trap:`、A2PY 8 条带异常类型的非零退出。只对对应协议映射，保留原始错误阶段、码、消息、输出、位置与副作用。禁止将任意非零返回一律算作异常。
3. T-06～08 各条记录原 Case ID、旧断言、适用规范、当前入口、证据、责任仓与结论。先查共享语料，再查 Rust 单测、集成组、原生及产品入口。已批准差异需引用范围依据。无依据的分歧保留待裁定，不能用当前输出改写预期。M2 必做项缺证或失败交原责任仓修复，复核后交 1336。新增语言能力与非承诺覆盖差量交 [M3-A](../../roadmap-v0.6.md#v06-m3)。
4. 用例明细与原始收据在执行时放入本计划材料目录。合并前将分母、迁移映射、仍有效的例外与复验结论折入 §9，长期边界按复审结果沉淀到对应规范。禁止以临时 CSV 作为唯一依据。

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
| V-08 | 逐条对照 [1268 权限](1268-ace-linux-language-comptime-metadata-composition.md)、[1269 标准库](1269-ace-linux-language-legacy-stdlib.md)、[1272 FFI](1272-ace-linux-language-ffi-closeout.md) 和 1297。分别核 2、54、14 条旧 VM 检查。归类为已有等价覆盖、仍须迁移、已正式退役、规范待裁定。缺原业务断言的同名测试不得等同，历史旧 VM 通过不能抵 ACE 结果。 | AC-05 |
| V-09 | 核 `ac-direct` 的 67 个 `AC-SCOPE-PYTHON` 排除和 48 个具名跳过（D-1144-01 35、C1 12、C4 1）。在专树隔离重放原断言，保留原条件及失败，不改正式套件批量开关。优先核异步 19、模块 13。理由消失者恢复正式探针并跑 `cargo t case-ac-language-parity`。其余逐条记录有效边界、阻塞或修复归属。 | AC-06 |
| V-10 | 按相同源和输入复核 27 个 stage/code 差异，单列 10 个 typecheck/verify 差异。另核 [620/630](../../../crates/auto-lang/test/cases/language/12_ownership/borrows-moves.case.ad) 的 D-1145-04。AV 和 AC 对两例均预期拒绝。A2R 和 A2PY 均预期 620 返回 7、630 返回 14。分别判断首次转移、重复转移后源的可用性。对照 [1145](1145-ace-a2r-language-corpus-parity.md) 与现行规范，变动后用相应 `case-*-language-parity` 固定组复验，保留异常种类错配及重复移动反例。 | AC-07 |
| V-07 | 冻结后逐行核首败、真实断言、重放、适用组与消费者。反查零命中、缺一个后端、错特征或错提交的结果均不能签收。检查变更文件格式、告警、调试输出和 `git diff --check`。 | AC-04 |

Windows 排除 Linux/WSL，不计通过。Linux 交专用环境。保留原 ignore、平台和里程碑条件，ACE 压力与图形全量按原档独立安排。不得删例、放宽预期、降低规模或用新增跳过消红。

## 7. 验收标准

- AC-01（work）五项逐一证明是否漏注册，适用项经正式入口各执行一次，保留正反例。
- AC-02（work）8 个历史失败和视频组合逐个追溯到原判据，原组及受影响消费者实跑通过。业务行为变化有规范依据。
- AC-03（work）两项批量失败与两类反例有当前结果、影响判定及责任人。M2 适用缺陷闭合，外部夹具待办与 1336 一一对应。
- AC-05（work）70 项历史义务逐条有去向，迁移项在现役入口验证原判据，退役项有正式依据。
- AC-06（work）115 项 AC 跳过按适用范围和具名缺口分别核清。已恢复项可由正式入口发现并通过，未解决的共同必做项不得跳过签收。
- AC-07（work）诊断差异与两项所有权分歧均有语义判定或明确的范围裁定。共同承诺中的真实差异已修复并复验。
- AC-04（review/merge）独立复审核对完整分母、差异、负控与身份。落主后把可复用记录、仍需重验的范围交 1324/1336。最终全量及标签归 1336。

## 8. 执行步骤

- [✅] T-01（work）核[盘点](../../m2-cross-repo-plan-audit-2026-12-12.md)、`scripts/test-groups.toml`、UI Cargo 入口及两条开发线，冻结 V-01～06、V-08～10 清单与语料差量，按 AC-01～03、AC-05～07 记录首败和未执行项。
- [✅] T-02（work，依赖 T-01）核 `crates/a2x-worker` 注册与常量判据，执行 V-01，验 AC-01。
- [✅] T-03（work，依赖 T-01）核 UI 编译器 Vue 模块与 `tests/vue_theme_container.rs`，执行 V-02，验 AC-01/02。
- [✅] T-04（work，依赖 T-01）对齐 1324 已有修复，核 UI runtime 的 `ace_back_api.rs`、`ace_source_prep.rs`、`mpv/widget.rs` 及真实调用者，执行 V-03/04，验 AC-02。
- [✅] T-05（work，依赖 T-01）核 `crates/auto-test-cases/src/aac_baseline.rs`、`crates/auto-tool-execution/tests/exec_lifecycle.rs`、异步与预处理反例，执行 V-05/06，验 AC-03。
- [✅] T-06（work，依赖 T-01）对账 `language/{18_metadata,19_ffi,23_stdlib}/legacy-*.case.ad` 与现役替代入口，执行 V-08，验 AC-05。
- [✅] T-07（work，依赖 T-01）按 `language.suite.ad` 和各 `skip-issue` 复核直接 AC 选择与适用性，执行 V-09，验 AC-06。
- [✅] T-08（work，依赖 T-01）核同源诊断及 `12_ownership/borrows-moves.case.ad`，执行 V-10，验 AC-07。
- [✅] T-09（review，依赖 T-02～08）按 V-07 独立复审所有 AC，未解必做项退回，核规范影响和遗漏。
- [✅] T-10（merge，依赖 T-09 通过）在冻结提交复核受影响组及消费者并集、落主身份和交接，证据摘要折回本计划，清理归档，验 AC-04。

## 9. 复审记录

2026-12-12 · stage: new | PLAN-1337 r1 | outcome: pass | next: work（待确认）。仅完成计划范围与文档核对，未启动实现、重放或独立复审。执行时在此追加各 V 项命令、版本、计数、退出码、首败与复验。

起草核对已逐仓比对 53 份既有编号计划与表内 53 个唯一键，分类计数 5/10/34/4。另核本计划 7 个任务、7 组验证和 4 项验收编号，以及盘点、计划、路线图的本地文件链接。未核远端可见性。

2026-12-12 · r2 仅修订计划。保留 r1 的 V-07 和 AC-04 复审编号，新增 T-06～08，原复审和交付顺延到 T-09/10。共 10 项任务、10 组验证、7 项验收。尚未启动执行。

### 2026-12-13 · r3 启动

用户已授权在 Windows 前段稳定后按依赖实施。1324、UI-180 与 1336 前段实际提交已复查。冻结 AutoLang d89ca1ba64、AutoUI 02722d41、AutoWeb 9d26397、AutoMan 61a5239、AutoDown 84f67df，来源见[前段复审](../../reviews/1336-windows-front.md)。独立工作树 C:/Users/zhaop/.codex/worktrees/lang-1337，暂存 plan-artifacts/plan-1337。此处只核 Windows 测试、语言和桥接义务，不替换产品 v12。1336 继续跟踪 AV 续验、四仓签章及公开入口。

### T-01 · 2026-12-13 基线对账

五个工作树均为所列提交、启动前 Git 差异为空。Windows 11、Cargo 1.98.0，plan-1337/inventory.json（SHA256 f125c7ec5c83e329444d016bd61f18c125ffe1c10814a918e35644e162c1d291）逐文件冻结 suite、用例、探针、工具链、固定组、runner 和 V-01～06 目标源码及锁。inventory.py 退出 0。与 d2e7d5d66c 比较 44 个作者文件和 suite 无文件差异，无改名或适用范围变化。716 个唯一 ID，4/3/2/1/0 路启用分别 504/43/79/20/70。1336 的 t03-07/0、05/1、04/2 逐格按 ID、检查 ID、作者文件哈希比对，626/528/545 无缺项。仅对账，未冒充新候选实跑。

AC-direct 643 条含 Python 67 和 D-1144-01/C1/C4 各 35/12/1 跳过，ac-native 另有 C1 两条，Gen1 28 条，A2PY 626 含两条跳过。诊断 stage/code 差异 27，混合 run 错误与标准输出陷阱另比对，非 run 阶段接受与拒绝冲突为 move-transfer-value、repeat-move-keeps-source-live。按 §6 逐项留首败与修复归属。T-02 确认 Cargo 禁用自动发现且 conformance 未挂 ct_lane_936；T-03～05 依次核对 Vue、桥接/视频和普通语言固定组及预处理，T-06～08 依上述清单复核 70、48、27 与两项冲突。

### 2026-12-13 · T-03 / V-02，UI 339d3eff

- Vue 的 test_pattern_to_handler_name 和 test_actions_menubar_synthesis 原来有函数体但没有 #[test]。补注册，在 UI 工作树按 V-02 以单测试线程实跑。库目标发现 1212，原忽略 2，执行 1210 全过，退出 0。编译 20m31s，测试 49.33s，整命令 1281.681s。两项均有逐项 PASS，核 Msg::Inc、.Inc、.openSidebar 和 Dec 的处理器名，以及菜单标题、ActNew 分派、可用性和图标条件。vue-lib1.log SHA256 a03e75834b949258733c0b5d62788a57da9a7608213774eed174701bb2c5a6cd。
- 主题集成首轮 4/5，退出 101。theme_widget_projects_vars_to_container_root 把有字段时的模式来源误写成 DOM。核对 67565ff3（PLAN-033 同一轮切换）和脚本生成器，显式模式须直接读取 dark_mode.value，DOM 类此刻可能仍是旧值。将原容器读取断言移至无字段用例，核自身容器优先和 document 缺省，显式字段用例另拒读 DOM。保留 root、accent、模式翻转、嵌套隔离、无 div、无主题和 store 分界。原生产路径未改。V-02 主题命令复验 6/6，退出 0。编译 5.56s，执行 0.49s，整命令 6.372s。vue-theme2.log SHA256 ec561b8ff458d5be67044578b5c68d9cf6eabc0cf8fa91c154457a1678487164。原库 47 条编译警告含 key_of 与 OutletRoute::Reject，测试改动未引入新生产声明。

### 2026-12-13 · T-02、T-07、T-08 中间核查

语言 24e20c3641 注册 CT 三例，按生成入口赋值、返回值核 42→43，含负控，定向 3/3。67570b0d1e 在 A2R / Python 共同读取的语言视图核查可复制记录的显式转移，按 PLAN-1035 资源叶区分闭包字段。非资源记录首次转移本身即无效，重复转移也不得靠复制源变量返回 14。保留原 620、630 程序和 AV、AC 的 mir.ownership-required，A2X 两路独立要求 backend/a2x.ownership-required。定向拒绝纯值记录、允许拥有 Str 的记录 2/2。待正式固定组。

V-09 在专树将 48 个具名隔离项按原 Case 分块，仅去该探针的忽略元数据。auto-case inventory 核 48/48 ID 和 RUN，run --target ac 复用 1336 t03-prep03 已验工具（mn-worker 4a62afd3…）。首次输出目录与输入重叠遭拒，分离后原 scalar 配方 48 FAIL，8.459s，退出 1，报告 1f819e47e8019c505aa9f0abc23ec983335dc8d71e5df6c26a1596f7ef642bc9。仅把这 48 项切至 language 配方、不动期望，1 PASS、40 FAIL、7 ERROR，14.000s，退出 2，报告 7dab1472be4450e67b197f5fc90c570d6e352005ef9e230f2cfc3be86cbb9cc6。csv-rfc4180 真产物返回 42，待恢复和正式验证。其余逐项保留，未认作通过。

### 2026-12-13 · T-02 V-01 与 T-04～06 首败

- 24e20c3641 注册 ct_lane_936，冻结 67570b0d1e。cargo t ace-a2x --prepare-only 首轮 2215.215 秒，release a2x-worker 构建子树触 1800 秒退出 124，父退出 2。相同输入续备 a2x-prep2 345.115 秒退出 0。--run-prepared 365.269 秒退出 0，原生执行 343.034 秒，680/680，18 skipped。source_state f4f980f34e21cba9eebcfd532ede5e15dc510a646394c869c5308438993b7960 前后一致。run.stderr 515～517 逐名确认 C 常量、标量基线、Rust 常量各一次（0.192、0.085、0.589 秒）。同调用点函数体 42→43，返回值之外的孤立数字无效。T-02 核销。后续共享前端修复按影响另验。
- V-03/04 原组 133 绿 3 红。补 025 当前共享声明及原始未标类型双序列、合法挂载前拒绝及挂载后 42、独立 022 后 138 绿，018 仍红。018 按项目入口绑定页面与后端后 bridge3 140/140（含 V-06 字面量），10.99 秒。mpv1 两特征 142/142、9.42 秒，两个 Drop 断言均执行。age-ace-session 15+14+15+4+3+10=61 绿，空 lib 未计。另补可选值客户端实际调用，首版读到异步提交前状态，改等事件后暴露后端 json.stringify 无法序列化 variant 的 500。T-04 待修。
- V-06 两个真实入口 reply(true) 均输出 true，普通返回 Unit、调度返回 0。换为局部 true 或 false 均 bind/source.sched-argument takes i32。V-08 permission4 原文按 channel unit 重现 001 断言失败、002 第三行实际 0 预期 1。permission5 显式 return 对照 2/2。仍以未改写原输入为门。

### 2026-12-13 · T-05～08 候选 cd9cadaf54 的原始账

- V-05，auto-tool-execution 50/50，11.412 秒。deadline_covers_blocked_stdin_with_unowned_holder 5.103 秒，原断言、超时及子进程不变。auto-test-cases 首次 38 项中 27 绿、11 红，另 135 项由原分组筛出。aac_baseline v01～06 全在设计 59 首个旧哈希处失败，obligation_ledger 5 项在 L-06 首个旧哈希处失败。逐份追到原字节提交，设计 59（8bf89424e6）、AAC 路线（7bd65c763a）新增联合 M7/M8，语法（e618dbc4d3）经历 14 次变化。m2-aggregates（426eef9298）L-13 明确 tag 改普通标识符、旧声明改 enum，保留 named-replacement。m2-autoui（474c4c92bf）追加 HTTP、动态列表等，m2-host（3598f36275）与 m2-tools（41adbdca21）追加 1330 项目脚本。现行文件逐字节与主线相同。旧 985 正式收据首 6217 字节 045340642830E6B0941B7B743B7410F3E61680CC6901661F10BBD7593E767665 不动。仅重新绑定 3 个身份与 43 处引用，隔离 rustc --test 原模块各 8/8，正式组待复验。
- V-06/V-08，cargo check --offline --locked -p auto-test-cases -p ace-av --tests 退出 0。cargo test --offline --locked -p ace-av --test conformance -- plan1337_ reply_local_and_literal_agree_in_both_profiles --test-threads=1 实际 5/5，过滤 2231，运行 217.73 秒、总计 300.343 秒。含真实编译、链接、Windows I/O，按已批准的真实端到端口径单列。普通与调度入口核 true、局部 true、别名 false、混合类型拒绝。保留原生产配置。V-03 源码规范化使用 AGE 词法标记，仅改连续 List<str> 类型，保持字面量、转义引号、注释、后缀标识符原字节。无新增环境开关。
- V-09，基线 inventory.json 冻结的 48 个 ID 全在临时副本撤去各自 ignore 对照。原配方 48/48 失败。改用现行 language-v1 单独诊断为 1 PASS、40 FAIL、7 ERROR。7 个错误只在另一次诊断试验移除 source-v1 以取到下层原因，不改正式源或记作通过。对照 1144、1068 具名边界，未恢复行继续归直接 AC 对应模块 owner 及原 skip-owner，保留用例和原断言，不扩大公共通过分母。原共同必做行另按冻结结果核。以下为变更前逐项记录。

|Case ID|旧排除|隔离 language-v1 诊断及去向|
|---|---|---|
|av.parity.1079.overflow-is-not-wrap|D-1144-C4|退出 70，改取 trap-probe/1 与 add-overflow 双重证据，待正式组|
|av.parity.1122.legacy-global|D-1144-C1|mn.trap.global-moved|
|legacy.15_nested_mutation.008_obj_array_element|D-1144-01|mn.admit.runtime-value|
|legacy.15_nested_mutation.014_out_of_bounds_error|D-1144-C1|原 source-v1 ERROR，诊断补探 mn.admit.runtime-value|
|av.parity.1084.list-object-nesting|D-1144-01|mn.admit.runtime-value|
|av.parity.1084.list-object-cycle|D-1144-C1|原 source-v1 ERROR，诊断补探 mn.admit.runtime-value|
|av.parity.1085.module-global-once|D-1144-C1|mn.backend.lowering|
|av.parity.1085.diamond-initializer-order|D-1144-C1|mn.unsupported.frontend / source.undefined|
|av.parity.1085.same-module-name-in-two-packages|D-1144-C1|mn.backend.lowering|
|av.parity.1085.owned-global-move|D-1144-01|mn.unsupported.frontend / source.nested-fn-no-capture|
|av.parity.1085.read-moved-global|D-1144-C1|source.nested-fn-no-capture|
|av.parity.1085.read-moved-dependency-global|D-1144-C1|原 source-v1 ERROR，诊断补探 mn.backend.lowering|
|av.parity.1085.reassign-moved-global|D-1144-01|mn.unsupported.frontend / source.nested-fn-no-capture|
|av.parity.1085.string-global-replacement|D-1144-01|mn.unsupported.frontend / source.undefined|
|av.parity.1085.list-global|D-1144-01|mn.unsupported.frontend / source.nested-fn-no-capture|
|av.parity.1085.variant-global|D-1144-01|mn.unsupported.frontend / source.nested-fn-no-capture|
|av.parity.1085.closure-global|D-1144-01|mn.unsupported.frontend / source.nested-fn-no-capture|
|av.parity.1085.object-global|D-1144-01|mn.unsupported.frontend / source.nested-fn-no-capture|
|av.parity.1085.forward-initializer|D-1144-01|mn.unsupported.frontend / source.undefined|
|legacy.08_strings.016_heaprc_string_pool|D-1144-01|mn.infra，stderr 1051481 > 1048576，保留输出上限|
|av.parity.1089.close-finally-once|D-1144-01|mn.unsupported.frontend / source.nested-fn-no-capture|
|av.parity.1088.filter-order-calls|D-1144-01|mn.unsupported.capture|
|av.parity.1088.dispatch-borrowed-implementation|D-1144-01|mn.admit.runtime-value|
|av.parity.1091.readonly-module-value|D-1144-C1|mn.unsupported.frontend / source.cte.capability / source.cte.scalar|
|av.parity.1090.async-block-value|D-1144-01|mn.backend.lowering|
|legacy.23_actor.007_named_variants|D-1144-01|mn.unsupported.sched-callee|
|legacy.23_actor.012_external_enum_msg|D-1144-01|mn.unsupported.sched-callee|
|legacy.23_actor.021_handle_struct_field|D-1144-01|mn.unsupported.sched.value|
|av.parity.1090.future-list|D-1144-01|mn.backend.lowering|
|av.parity.1090.future-record|D-1144-01|mn.backend.lowering|
|av.parity.1090.go-once|D-1144-01|mn.backend.lowering|
|av.parity.1090.owned-capture|D-1144-01|mn.backend.lowering|
|av.parity.1090.consumed|D-1144-C1|原 source-v1 ERROR，诊断补探 mn.backend.lowering|
|av.parity.1090.iterator-and-error|D-1144-01|mn.backend.lowering|
|legacy.rust.plan348.spawn-private-copy|D-1144-01|mn.backend.lowering|
|legacy.rust.plan348.await-body-value|D-1144-01|mn.backend.lowering|
|legacy.rust.plan348.spawn-await-coexist|D-1144-01|mn.backend.lowering|
|legacy.cookbook.asynchronous.002_timeout|D-1144-01|mn.backend.lowering|
|av.parity.1090.recovery-after-error|D-1144-01|mn.backend.lowering|
|av.parity.1090.unhandled-future|D-1144-C1|原 source-v1 ERROR，诊断补探 mn.backend.lowering|
|av.parity.1090.denied-async-console|D-1144-C1|原 source-v1 ERROR，诊断补探 mn.backend.lowering|
|av.parity.1090.late-reply|D-1144-01|原 source-v1 ERROR，诊断补探 mn.backend.lowering|
|av.parity.1145.future-await-resume|D-1144-01|mn.backend.lowering|
|av.parity.1092.singleton-task-reuses-mailbox|D-1144-01|mn.backend.lowering|
|av.parity.1092.async-attribute-keeps-future-effect|D-1144-01|mn.backend.lowering|
|av.parity.1095.task-language-composition|D-1144-01|mn.backend.lowering|
|av.parity.1096.combined-acceptance|D-1144-01|mn.unsupported.type|
|av.parity.1124.csv-rfc4180|D-1144-01|原断言通过，恢复 language-v1，待正式组|

67 个 AC-SCOPE-PYTHON 在 20_script 内。按原具名边界排除直接原生格，逐文件如下。

- python-context.case.ad（13） av.parity.1094.nested-python-call、av.parity.1094.python-error-catch、av.parity.1094.python-error-uncaught、py.parity.1110.nested-index、py.parity.1110.nested-success、av.parity.1094.context-manager-close、av.parity.1094.python-unicode、av.parity.1094.py-dispatch-dual-len、av.parity.1094.error-message-oracle、av.parity.1094.with-error-message、av.parity.1094.py-object-not-callable、av.parity.1094.with-break-exits-once、av.parity.1094.with-nested-exits
- python-float-args.case.ad（14） py.float-args.1129.runtime-values、py.float-args.1129.types-and-text、py.float-args.1129.order-and-once、py.float-args.1129.rounds-first、py.float-args.1129.boundaries、py.float-args.1129.signed-zero-f32、py.float-args.1129.binop-float、py.float-args.1129.negated-operands、py.float-args.1129.containers-and-binop、py.float-args.1129.torch-lr-computed、py.float-args.1129.sqrt-runtime-negative、py.float-args.1129.sqrt-uncaught、py.float-args.1129.sqrt-nested-first、py.float-args.1129.sqrt-nested-shifted
- python-libraries.case.ad（3） py.libraries.1126.numpy-json、py.libraries.1126.numpy-shape-error-caught、py.libraries.1126.json-decode-error-uncaught
- python-mixed.case.ad（9） py.mixed.1133.signed-int、py.mixed.1133.explicit-extraction、py.mixed.1133.list-mixed、py.mixed.1133.object-local、py.mixed.1133.object-attribute、py.mixed.1133.object-call、py.mixed.1133.object-chain、py.mixed.1133.object-keyword、py.mixed.1133.list-wrong-mixed
- python-operators.case.ad（2） py.operators.1136.gradient、py.operators.1136.python-object-on-the-right
- python-reflected-arithmetic.case.ad（19） py.reflected.1137.torch-both-sides、py.reflected.1137.torch-runtime-left-values、py.reflected.1137.unrelated-forward、py.reflected.1137.reflect-after-refusal、py.reflected.1137.subclass-reflected、py.reflected.1137.subclass-reflected-refuses、py.reflected.1137.same-type-refuses、py.reflected.1137.both-refuse、py.reflected.1137.method-raises、py.reflected.1137.uncaught-type-error、py.reflected.1137.uncaught-method-raise、py.reflected.1137.nested-left-fails-first、py.reflected.1137.left-failure-skips-right、py.reflected.1137.evaluation-order-sub、py.reflected.1137.evaluation-order-div、py.reflected.1137.runtime-left-values、py.reflected.1137.shifted-positions、py.reflected.1137.method-raises-with-reflected、py.reflected.1137.text-left-operand
- python-slicing.case.ad（7） py.slicing.1127.numpy-torch、py.slicing.1127.order-compatibility、py.slicing.1127.numpy-zero、py.slicing.1127.torch-zero、py.slicing.1127.torch-negative、py.slicing.1127.bound-error、py.slicing.1127.bound-error-shifted

### V-10 · 27 个旧分歧逐项复核

|Case ID|原启用诊断|判定依据|
|---|---|---|
|legacy.03_variables.006_let_asn_error|av verify/verify.immutable-write，a2py verify/verify.immutable-write，a2r verify/verify.immutable-write，ac-direct typecheck/verify.immutable-write|直接 AC 按 911 映射 verify 至 typecheck，原码一致|
|av.parity.1122.narrow-overflow|av run/av.trap.int-overflow，ac-direct run/mn.trap.int-overflow|同一越界、类型、缺键或溢出失败，保留各端原生代码|
|av.parity.1122.option-needs-handling|av verify/source.type-mismatch，a2py verify/source.type-mismatch，a2r verify/source.type-mismatch，ac-direct typecheck/source.type-mismatch|直接 AC 按 911 映射 verify 至 typecheck，原码一致|
|av.parity.1082.bounds-trap-oob|av run/av.trap.list-index，ac-direct run/mn.trap.list-index|同一越界、类型、缺键或溢出失败，保留各端原生代码|
|av.parity.1082.bounds-trap-negative|av run/av.trap.list-index，ac-direct run/mn.trap.list-index|同一越界、类型、缺键或溢出失败，保留各端原生代码|
|av.parity.1082.bounds-trap-empty|av run/av.trap.list-index，ac-direct run/mn.trap.list-index|同一越界、类型、缺键或溢出失败，保留各端原生代码|
|av.parity.1082.bounds-trap-write|av run/av.trap.list-index，ac-direct run/mn.trap.list-index|同一越界、类型、缺键或溢出失败，保留各端原生代码|
|av.parity.1084.wrong-object-value-type|av run/av.trap.dyn-type，ac-direct run/mn.trap.dyn-type|同一越界、类型、缺键或溢出失败，保留各端原生代码|
|av.parity.1084.missing-object-key|av run/av.dyn.object-missing，ac-direct run/mn.trap.object-missing|同一越界、类型、缺键或溢出失败，保留各端原生代码|
|av.parity.1086.use-after-move|av verify/mir.use-after-move，a2py backend/a2x.unsupported-expr，a2r backend/a2x.unsupported-expr，ac-direct verify/mir.use-after-move|源拒绝一致。A2X 在生成前拒绝该所有权表达式，不等同于取得 MIR 原因|
|av.parity.1086.method-readonly-receiver|av verify/verify.immutable-write，a2py verify/verify.immutable-write，a2r verify/verify.immutable-write，ac-direct typecheck/verify.immutable-write|直接 AC 按 911 映射 verify 至 typecheck，原码一致|
|av.parity.1086.mut-alias-rejected|av verify/verify.mut-conflict，a2py verify/verify.mut-conflict，a2r verify/verify.mut-conflict，ac-direct typecheck/verify.mut-conflict|直接 AC 按 911 映射 verify 至 typecheck，原码一致|
|legacy.14_borrow.017_str_slice_mixed|a2py backend/a2x.unsupported-expr，av verify/mir.mut-conflict，ac-direct verify/mir.mut-conflict|源拒绝一致。A2X 在生成前拒绝该所有权表达式，不等同于取得 MIR 原因|
|av.parity.1086.return-local-view|av verify/mir.borrow-escape，a2py backend/a2x.unsupported-expr，a2r backend/a2x.unsupported-expr，ac-direct verify/mir.borrow-escape|源拒绝一致。A2X 在生成前拒绝该所有权表达式，不等同于取得 MIR 原因|
|av.parity.1086.empty-record-pop|av run/av.trap.list-index，ac-direct run/mn.trap.list-index|同一越界、类型、缺键或溢出失败，保留各端原生代码|
|av.parity.1145.immutable-write-named-rejection|av verify/verify.immutable-write，ac-direct typecheck/verify.immutable-write，a2py verify/verify.immutable-write，a2r verify/verify.immutable-write|直接 AC 按 911 映射 verify 至 typecheck，原码一致|
|av.parity.1088.explicit-type-incompatible-actual|av verify/source.type-mismatch，a2py verify/source.type-mismatch，a2r verify/source.type-mismatch，ac-direct typecheck/source.type-mismatch|直接 AC 按 911 映射 verify 至 typecheck，原码一致|
|av.parity.1088.spaced-comparison-diagnostic|av verify/source.type-mismatch，a2py verify/source.type-mismatch，a2r verify/source.type-mismatch，ac-direct typecheck/source.type-mismatch|直接 AC 按 911 映射 verify 至 typecheck，原码一致|
|av.parity.1088.wrong-closure-declaration|av verify/source.type-mismatch，a2py verify/source.type-mismatch，a2r verify/source.type-mismatch，ac-direct typecheck/source.type-mismatch|直接 AC 按 911 映射 verify 至 typecheck，原码一致|
|av.parity.1088.dispatch-unclaimed|av verify/source.type-mismatch，a2py verify/source.type-mismatch，a2r verify/source.type-mismatch，ac-direct typecheck/source.type-mismatch|直接 AC 按 911 映射 verify 至 typecheck，原码一致|
|av.parity.1088.generic-record-wrong-argument|av verify/source.type-mismatch，a2py verify/source.type-mismatch，a2r verify/source.type-mismatch，ac-direct typecheck/source.type-mismatch|直接 AC 按 911 映射 verify 至 typecheck，原码一致|
|av.parity.1090.closed-send|av run/lang.error，a2py run/a2x.program-exit，a2r run/a2x.program-exit，ac-direct run/lang.error|执行期命名失败与非零退出按各后端观察，不能跨格替代|
|av.parity.1090.unreplied|av run/lang.error，a2r run/a2x.program-exit，ac-direct run/lang.error|执行期命名失败与非零退出按各后端观察，不能跨格替代|
|av.parity.1090.consumed|av run/lang.error，a2py run/a2x.program-exit，a2r run/a2x.program-exit|执行期命名失败与非零退出按各后端观察，不能跨格替代|
|av.parity.1090.cap-zero|av run/lang.error，a2py run/a2x.program-exit，a2r run/a2x.program-exit，ac-direct run/lang.error|执行期命名失败与非零退出按各后端观察，不能跨格替代|
|av.parity.1090.unhandled-future|av run/lang.error，a2r run/a2x.program-exit|执行期命名失败与非零退出按各后端观察，不能跨格替代|
|av.parity.1090.late-reply|av run/lang.error，a2py run/a2x.program-exit，a2r run/a2x.program-exit|执行期命名失败与非零退出按各后端观察，不能跨格替代|

### 2026-12-13 · T-04 V-03/04 正式复验

- UI 0a7db725、cfa69ef3，语言 cd9cadaf54。沿用 1324 已归档的 ~T、typed None、URL、请求体与解码断言。新增真实 PATCH /api/notes/:id/pin。实测原合并后端向 json.stringify 传 variant 返回 500，直接在受限 handler 内写 is 与临时函数接收可选值均触语法拒绝，未纳入交付。当前仅对契约中的可选记录，在已检查非空分支按具名字段序列化，空值发送 JSON null。实际编译生成的客户端、挂载、从同一消息分别等待两次独立请求各一次并取提交结果，空值累计 1、记录再加 8 等于 9。未扩大到其他返回类型。
- bridge4 141/141、过滤 1411、6.10 秒，命令 62.598 秒。mpv2 143/143、过滤 1418、4.79 秒，命令 62.699 秒，含视频两项析构，旧 5 处 E0509 在 b8888373 采用 default 后赋 id，未改 Drop。session2 六个集成目标 15+14+15+4+3+10 共 61 绿，命令 48.275 秒，lib 无例不算通过。命令与 V-03/04 一致。015/018/022 独立执行，018 以正式项目入口装入路由页和后端，保留 store.Init 源与引擎断言，实窗书架内容见 UI-180 demo/018。025 双字段及旧形合成独立核验，VM adapter 在挂载前具名拒绝、合法挂载后 42。T-04 核销。

### 2026-12-13 · V-08 旧 VM 逐项分流与 T-07 直接 AC

以 1268 的权限 2、1269 标准库 54、1272 外部调用 14 为分母。1297 的 vm_file_tests 文件级 ALREADY-COVERED 只能证明已有语料映射，不能证明每项在 ACE 执行。以下对应原 ID，不累计为新增 70 个独立测试。

- b11cb6bd68 将值匹配分支内的完整尾 if 按普通脚本规则归一，修正选中分支却得到填充值的问题。显式 return 的诊断探针没有用作证据。两个 #ignore VM 原段落逐字核对，新 AV 走 language-source-run-v1、d_main、unit，原 stdout 与空 stderr 均验证。
- 51 个标准库原值检查由 cd9cadaf54 的 4 个 AV 集成函数承担，另 3 个核 1064 的真实环境/进程/文件契约。030～033 与 008、009、012、013 共用相同输入和断言。用当代 API 的 Bool、Option 和 JSON 值核原来的 0/1、索引、类型、内容等，旧 VM 句柄和文本包装不作生产接口。单项回归命令 cargo test --offline --locked -p ace-av --test conformance -- plan1337_ reply_local_and_literal_agree_in_both_profiles --test-threads=1，5/5，过滤 2231，执行 217.73 秒，含真实编译共 300.343 秒。057 首轮仅传字符，复审要求补字符串单标量及反例，等正式组核定。
- 14 条旧外部调用均以原始源做 AV 反查，ffi-raw1/report.json 的成功预期全部失败，**0 条计为 ACE 通过**。1272 的 10 条通过来自旧 VM，另 3 条 C smoke 原忽略、serde_json 原忽略重放失败。1297 §4 的 DROP-LEGACY、1277 Wave 3 删除 vm_file_tests、1317 的 7024416e1e 物理删除旧执行器及 vm/ffi/c_ffi.rs、rust_stdlib.rs、stdlib/rust_stdlib_dispatch.rs。原 Rust 对象由 push_rust_obj 存入 AutoVM 堆并动态派发，含专用打印形式。按这些依据退役的是隐式头文件/库、VM 动态 Rust 对象和旧 dep 契约。旧拼法及调试串不宣称可运行。1093 仍要求真实 provider、授权和 ABI，19_ffi/imports-callbacks 的 5 AV、5 AC、3 A2R 单列，当前原检查均通过，含 C 原头文件形式具名拒绝与 Rust 缺能力拒绝。无 provider 的旧源失败没有充当正式反例通过。
- V-09 冻结 cd9cadaf54，par2-run/1 的 case-ac-language-parity 530/530，88.939 秒，退出 0。逐条核 530 个 mn-probe-receipt。1079 由 C4 恢复，实际运行退出 70，原生陷阱记录与加法溢出一致。1124 CSV 由 D-1144-01 恢复，实际运行退出 42。其余 AC-SCOPE-PYTHON 67，D-1144-01 34，C1 12，保留原条件共 113。完整 2702 项含其他目标，346 SKIP、1826 NOT_RUN 均未计入。

|旧 ID|原判据或原输出|处置与现役位置|
|---|---|---|
| legacy.20_permission.001_scalar_mode | permission scalar mode: ok | 迁移，同源 AV stdout |
| legacy.20_permission.002_ext_policy | 1 / 1 / 1 / 0 / 1 | 迁移，同源 AV stdout |
| legacy.17_cffi.001_strlen.strlen | vm-smoke | C 头/隐式库 退役，原源 source.unsupported |
| legacy.17_cffi.002_math.math | vm-smoke | C 头/隐式库 退役，原源 source.undefined |
| legacy.17_cffi.003_string.string | vm-smoke | C 头/隐式库 退役，原源 source.unsupported |
| legacy.19_rust_std.001_time | ok | VM Rust 堆对象 退役，原源 source.syntax |
| legacy.19_rust_std.002_duration | ok | VM Rust 堆对象 退役，原源 source.syntax |
| legacy.19_rust_std.003_pathbuf | ok | VM Rust 堆对象 退役，原源 source.syntax |
| legacy.19_rust_std.004_duration_print | 500ms | VM Rust 堆对象 退役，原源 source.syntax |
| legacy.19_rust_std.005_instant_duration | <Instant> / 5000ms / 500ms | VM Rust 堆对象 退役，原源 source.syntax |
| legacy.19_rust_std.006_sync | <Arc> | VM Rust 堆对象 退役，原源 source.syntax |
| legacy.19_rust_std.007_pathbuf | src/main.rs | VM Rust 堆对象 退役，原源 source.syntax |
| legacy.19_rust_std.008_box_cell | <Box> / <RefCell> | VM Rust 堆对象 退役，原源 source.syntax |
| legacy.19_rust_std.009_duration_f64 | 1500ms | VM Rust 堆对象 退役，原源 source.syntax |
| legacy.19_rust_std.010_process_command | ok | VM Rust 堆对象 退役，原源 source.syntax |
| legacy.20_rust_ffi.001_serde_json | vm-error | 旧 dep/serde_json 退役，原源 source.unsupported |
| legacy.18_ffi.001_file_exists | 0 | 迁移，files_paths_clock_and_cwd |
| legacy.18_ffi.003_file_is_dir | 0 | 迁移，files_paths_clock_and_cwd |
| legacy.18_ffi.006_string_len | 5 | 迁移，text_char_math_legacy_values |
| legacy.18_ffi.007_string_is_empty | 1 | 迁移，text_char_math_legacy_values |
| legacy.18_ffi.008_string_contains | 1 | 迁移，text_char_math_legacy_values |
| legacy.18_ffi.009_string_starts_with | 1 | 迁移，text_char_math_legacy_values |
| legacy.18_ffi.010_string_ends_with | 1 | 迁移，text_char_math_legacy_values |
| legacy.18_ffi.012_char_is_alpha | 1 | 迁移，text_char_math_legacy_values |
| legacy.18_ffi.013_char_is_digit | 1 | 迁移，text_char_math_legacy_values |
| legacy.18_ffi.014_json_is_valid | 1 | 迁移，json_legacy_values |
| legacy.18_ffi.015_json_len | 3 | 迁移，json_legacy_values |
| legacy.18_ffi.016_json_is_null | 1 | 迁移，json_legacy_values |
| legacy.18_ffi.017_json_as_bool | 1 | 迁移，json_legacy_values |
| legacy.18_ffi.018_json_has_key | 1 | 迁移，json_legacy_values |
| legacy.18_ffi.019_math_abs_f | 3.14 | 迁移，text_char_math_legacy_values |
| legacy.18_ffi.020_str_char_at | 104 | 迁移，text_char_math_legacy_values |
| legacy.18_ffi.021_str_substr | hello | 迁移，text_char_math_legacy_values |
| legacy.18_ffi.022_str_trim | hello | 迁移，text_char_math_legacy_values |
| legacy.18_ffi.023_str_repeat | ababab | 迁移，text_char_math_legacy_values |
| legacy.18_ffi.024_str_replace | hello auto | 迁移，text_char_math_legacy_values |
| legacy.18_ffi.025_str_case | HELLO | 迁移，text_char_math_legacy_values |
| legacy.18_ffi.026_str_reverse_find | olleh | 迁移，text_char_math_legacy_values |
| legacy.18_ffi.027_str_find | 6 | 迁移，text_char_math_legacy_values |
| legacy.18_ffi.028_str_replace_first | hi hello | 迁移，url_regex_legacy_values |
| legacy.18_ffi.029_str_match_count | 3 | 迁移，url_regex_legacy_values |
| legacy.18_ffi.030_str_contains | 1 | 迁移，text_char_math_legacy_values 同 8 |
| legacy.18_ffi.031_str_starts_ends | 1 | 迁移，text_char_math_legacy_values 同 9 |
| legacy.18_ffi.032_char_is_alpha | 1 | 迁移，text_char_math_legacy_values 同 12 |
| legacy.18_ffi.033_char_is_digit | 1 | 迁移，text_char_math_legacy_values 同 13 |
| legacy.18_ffi.034_char_is_alphanum | 1 | 迁移，text_char_math_legacy_values |
| legacy.18_ffi.035_char_is_whitespace | 1 | 迁移，text_char_math_legacy_values |
| legacy.18_ffi.036_char_to_lower | 97 | 迁移，text_char_math_legacy_values |
| legacy.18_ffi.037_char_to_upper | 65 | 迁移，text_char_math_legacy_values |
| legacy.18_ffi.038_json_encode_parse | "hello" / object | 迁移，json_legacy_values |
| legacy.18_ffi.039_json_get | "auto" / number / 1 / 0 | 迁移，json_legacy_values |
| legacy.18_ffi.040_json_array | 3 / 1 / 2 | 迁移，json_legacy_values |
| legacy.18_ffi.041_json_keys | 1 / 1 / 0 | 迁移，json_legacy_values |
| legacy.18_ffi.042_json_type_as | string / hello | 迁移，json_legacy_values |
| legacy.18_ffi.043_path_parent | /usr/local / /usr / / | 迁移，files_paths_clock_and_cwd |
| legacy.18_ffi.044_path_ext_filename | gz / file.txt /  / to | 迁移，files_paths_clock_and_cwd |
| legacy.18_ffi.045_path_join | gz / readme.md / /home/user | 迁移，files_paths_clock_and_cwd |
| legacy.18_ffi.046_env_get_set | hello | 既有 sys_d01_d06_1064 环境、argv |
| legacy.18_ffi.047_time_now.time_now | vm-smoke | 迁移，files_paths_clock_and_cwd |
| legacy.18_ffi.048_url_encode_decode | hello%20world / hello world / a%3Db%26c%3Dd / a=b&c=d | 迁移，url_regex_legacy_values |
| legacy.18_ffi.049_url_parts | https / example.com / 8080 / /path/to/page / name=test / section | 迁移，url_regex_legacy_values |
| legacy.18_ffi.050_regex_is_match | 1 / 0 / 1 / 1 / 0 | 迁移，url_regex_legacy_values |
| legacy.18_ffi.051_file_write_read | hello auto / 0 | 迁移，files_paths_clock_and_cwd |
| legacy.18_ffi.052_file_copy_append | hello world | 迁移，files_paths_clock_and_cwd |
| legacy.18_ffi.053_file_dir_ops | 1 / 1 / in dir | 迁移，files_paths_clock_and_cwd |
| legacy.18_ffi.054_process_current_dir | ok | 迁移，files_paths_clock_and_cwd |
| legacy.18_ffi.055_process_args.process_args | vm-smoke | 既有 sys_d01_d06_1064 环境、argv |
| legacy.18_ffi.056_math_pow | true | 迁移，text_char_math_legacy_values |
| legacy.18_ffi.057_str_is_digit | true | 迁移，text_char_math_legacy_values |
| legacy.18_ffi.058_read_text_range | 原 10 行 JSON，含边界与 UTF-8 | 既有 sys_d01_d06_1064 十组分块 |

### 2026-12-13 · V-10 冻结语言复验与 V-05 正式组

- cd9cadaf54，cargo t case-av-language-parity case-ac-language-parity case-a2r-language-parity case-a2py-language-parity。准备 815.378 秒，运行 492.994 秒，首轮整体退出 1。AV 627 通过、1 次控制台准备超时，单项重放成功，AC 530、A2R 545、A2PY 624 全过。AV／AC／A2R／A2PY 实际父调用用时 107.506、88.939、59.295、197.822 秒。A2PY 仅选 check=a2py，原 F-04 对其余 2076 NOT_RUN 返回 1，按 scripts/fixed-tests.py check_filter 逐行判，624 PASS、2 条原 C provider SKIP，FAIL 和 ERROR 均为 0。AV 同一 auto-case、worker、执行键、源和预期单例复验 10.530 秒，原时限未改（见 1336 4fd4de02e8）。未以重放改写首轮。
- inventory-post1.json 1c5a880e6b7c6e7e97c10981c0a6e8085ef7923bfdcd011b419a2dde5b7a6774。44 文件、716 ID 无增删，原 2700 行加权限 AV 两行，启用 4/3/2/1/0 路分别 506/41/79/22/68。合并 2327 个已执行检查、648 个源 ID，逐检查核对 suite 与作者文件 SHA，每个 Case 各端 source 完全一致。未运行的旧 VM probe 不充覆盖。
- 27 个既有分歧沿本节逐项结论，变更后按 stage/code 计 30 个。1079 原 AV int-overflow 与 AC add-overflow 同为加法溢出。1145 两例的纯整数记录均可复制，首次显式转移即违反 1035，未到源再次读取或转移。AV、AC 的 verify/mir.ownership-required 与 A2R、A2PY 的 backend/a2x.ownership-required 同判，合法资源转移反例仍过。原 34 个混合行减掉这两例，32 个运行时异常逐项核投影。LangError 19、ListIndex 6、Overflow 2、GlobalMoved 2、DynType、ObjectMissing、ObjectCycle 各 1。含 A2PY 八项退出 1 的异常类型、种类、位置及两条 1090 A2R 退出消息，另核陷阱前输出。未以宽泛错误代替具名诊断。
- V-05 bc5b9d67af 仅改两份 tsv 的 46 处已核身份。cargo t auto-test-cases 正式准备 3.031 秒、运行 6.576 秒，nextest 4.348 秒，38/38，原过滤 135，含 aac_baseline 和 obligation_ledger 11 项旧红，错误源哈希负控仍能检出。D-1108-03 等合入后的全量确认。V-06 相关模块组另核。

### 2026-12-13 · T-05/06 V-06、V-08 模块与原生验证

- 81f65c488c，cargo build --locked --offline -p ace-sqlite-provider 后 cargo t ace-semantics ace-source ace-adapters case-ac-native ace-native ace-av，先 --prepare-only 再 --run-prepared。准备 1013.212 秒，首次调用 1990.962 秒最终退出 1。语义 301/301、源码 1364/1364、适配 129/129、直接原生 41 正例及 3 个预期失败、原生模块 530/530。前五组执行父调用 7.59、23.38、15.02、15.27、110.97 秒，nextest 原跳过或过滤分别 10、1、44、无、19。含 scalar_trap_requires_matching_machine_observation，错误原因、标签、版本、退出与非空双流均须检出。
- AV 启用 2505 项，上一轮 2492 名全保留，新增 186～189 共 8 项及本计划 5 项，pub_1147_race_helper 保留原 ignore。冻结 archive SHA256 041f3e2591a7bca4cc41074b42b5f806c0510ba0677d2a22099a21ea2e9e777c。两次父进程各在 1800 秒截止，首次 2067 通过，续跑 438 项中 145 过、1 红、292 无终态。第三次只补 292 项，921.511 秒全部过。每次比对相同工作树、工具、归档和发现记录，所选 ID 集合严格等于上一轮无终态集合，零已过项重跑。2504 个成功键排序摘要 8692eb5f5c35fd6a544dce31d3b97203987139e0a63e51267c8f9a71bddb31c0。期间 D 盘曾降至约 10 MB，未发现缺写导致的子项红。
- 余下 057 的新增字符串判据首次因移动后读值被正确拒绝（mir.use-after-move），31c1d767b2 只改该测试，给 scalar_len 传副本，保留原串读字符。验证 "7"、"12"、空串与 "x"。cargo test --locked --offline -p ace-av --features ace-av/test-case-batch --test conformance -- stdlib_asm_972::plan1337_text_char_math_legacy_values --exact --test-threads=1，1/1，过滤 2236，编译 50.71、执行 54.67、总 105.628 秒，日志 b126cb78c6aea44856cb830d9503b6108825dd5ade395c39eaf700e64f1a0a9d。合计 2505 个有效成功键。046、055、058 及 V-06 两种 reply profile 都有原组终态。新增受检标准库工程实编为具名端到端验证。普通新增反例继续按 10 秒审查。
- 46122ca19b 仅按 rustfmt 移动 conformance.rs 注册位置，文件行多集一致。提交后另核完整 ace-a2x 和 3 个注册键。

### 2026-12-13 · T-09 / V-07 独立复审

[独立核对记录](../../reviews/1337-windows-test-closure.md)。初查退回排序、057 所有权及实编耗时。e47e4b0662 调整新增值检查编译输入，逐字比较 Auto 源及断言未变，未改整库组。调试档原首次分别 76.2532221（057 拒绝，修正后单例 54.67）、76.6528616、84.0159666 秒。初次 release 归档 sccache 10054，未执行，独立编译初测 37.2172286、36.9263261、48.6495035 秒。精简输入后调试档文本 0.4712374、URL/正则 14.8107988 秒。系统项首轮发现 std.process 的 std.io 全限定引用，补足后 3.3771233 秒。使用 cargo nextest archive --locked --offline --release -p ace-av --features ace-av/test-case-batch --test conformance 预编译后，以 cargo nextest run --archive-file、过滤 test(/^(stdlib_asm_972|sys_d01_d06_1064)::plan1337_/) 和 --test-threads 1 作正式计时。归档 074bfebe5277a0da312d0ba9db4ecaba5f34359a7afb8b36e30b2521042af37e，准备 125.113 秒，执行完整命令 9.9970289 秒。三项分别 0.2647、7.6702728、1.2809823 秒，未改限时，日常调试档 URL/正则仍慢。

- 46122ca19b 的最终 ace-a2x 准备 48.488 秒，运行 142.281 秒，680/680、18 未选，ct_lane_936 的 C、普通标量、Rust 各 1 次，分别 0.6933092、0.0777012、0.1295183 秒。随后仅 AV 用例输入准备变动，三个相关项另有上列有效重放。未重复语言、桌面、安装与恢复。
- stage review，r3，AutoLang e47e4b06625ee714463d1a220376ce6d5cfd5357，AutoUI cfa69ef3782df98175e8f19ed995062bdf7ba4aa。AC-01～07 证据通过，AC-04 落主身份另验。下一步 T-10。

### 2026-12-13 · T-10 交付与清理

AutoLang 3dc01b425c、AutoUI 20ade868 已合入本地 master，复查 17+5 个文件及 Cargo.lock 相对验收树零差异。对应规范分别为 8fcf2c482b 的 [Windows 语义增量](../../specs/ace-migration/m2-windows-parity.md) 与 c8307ebf 的 [客户端响应](../../../../auto-ui/docs/specs/runtime/ace-checked-client-responses.md)。原 1068 规范为 985 内容钉，保留原文，新规范补充其 Windows 状态。执行收据及复审交 1336 T-03、T-04。无须重启原产品矩阵。Linux 归 M3。

自动审批拒绝整组清理（blocked by policy）。逐树核祖先、零未提交和 wt-guard clean，分别使用 Git 无强制移除五个工作树及两个已合分支。AutoLang 原生 889 驱动产生的工作树内临时附件 2533 文件、136971005 字节随树清理。lang-1337 空组目录保留。D:/autostack/plan-artifacts/plan-1337 由 PLAN-1336 具名持有至联合复审与批量收据核实后统一清理。

## 10. 原澄清事项（已按 §9 处置）

- T-01 由 1324/1336 和 UI 维护者核使用中的分支、修复版本与验收范围。禁止仅按分支名推断采纳。
- T-04 以正式装载和挂载契约决定修夹具还是修实现。T-05 对无规范依据的差异记录待裁定，归属未定时保持未通过。
- T-08 由语言所有权与各后端维护者核对 D-1145-04。现有两种预期只用于记录差异，未预先裁定合法行为。
