---
plan_id: PLAN-1197
status: archived
completion_kind: delivered
feature_name: APE 多语言与 Tree-sitter 本地包迁移
author: [Codex]
created_at: 2026-12-03
updated_at: 2026-12-03
plan_revision: 1
current_step: 5
total_steps: 5
supersedes_spec_components: [docs/specs/ace-migration/ape-host.md]
new_spec_components: []
touched_goals: []
affects: [ace-migration, auto-ui, auto-edit]
---

# PLAN-1197 · APE 多语言与 Tree-sitter 本地包迁移

## 0. 变更摘要

把 JSON 和 Python 的 Tree-sitter 查询从 AutoUI 静态表迁入两个独立的本地 APE 语言包，在 Windows AutoEdit 实际编辑区证明按需选择、对拍与卸载。 见 [APE 交付路线](../design/strategy/ape-delivery-roadmap.md) 与 [Design 70](../design/70-auto-plugin-engine.md)。

## 1. 目标

每个普通文档只激活命中的语言包，同语言两个标签页复用同代配置。用单独下载之外的本地发行样本收量。AutoEdit 既有供⑭的 RQHost 落地和发行门由产品线确认后才进入产品集成排程，默认 ts-off/ts-on 与原生 parser 出货方式另行审批。

## 2. 架构方案

APE 管目录、代次、摘要和包选择。AutoUI 负责已有宿主内置 parser、query 编译、解析树及主题渲染。AutoEdit 保留文件状态、后缀选择与 plain 大文件优先级。候选从受信本地目录提供查询和 parser 身份声明，单独绑定已链接的 parser 与 ABI。

## 3. 技术栈

Rust、Auto/Atom、Tree-sitter、AutoUI 原生 code_editor、AutoEdit desktop_mcp。

## 4. 需求分析与背景调查

用户于 2026-12-03 通过 `/goal` 授权按 `docs/design/70-auto-plugin-engine.md` 与 `docs/design/strategy/ape-delivery-roadmap.md` 逐个计划推进 APE 路线（含工作树执行、复审、合入、归档与清理）。本次执行使用工作树组 `D:/autostack/.wt/lang-1197/`（可写分支 `plan-1197-dev`：`auto-lang` `1e271e7ada3522cd778c6d00e2ca65c6358491fc`、`auto-ui` `5306915b5c427fa1c3d92c0d02157832fb981f61`、`auto-edit` `dcf2fad4fc9f359282645107f8c595a81cf25e01`；只读兄弟依赖 detached：`auto-down` `ab065c6aa3870c1450cc35fb21b945567784d81d`、`auto-web` `5d974063ba0d44c6052de0432c211595867f9d45`、`auto-man` `574c3bf844cf85c0bb33bde45655ead77797933b`），唯一暂存区 `D:/autostack/plan-artifacts/plan-1197/` 已登记。

[PLAN-1183 归档](archive/1183-ape-autoedit-syntax.md) 交付了 A、B 两阶段。[APE 宿主规范](../specs/ace-migration/ape-host.md) 记录包、版本事务和 ABI。

| 已核入口 | 当前事实 |
|---|---|
| [AutoUI Tree-sitter 静态路由和增量状态](../../../auto-ui/crates/auto-ui-runtime/src/ui/code_editor/core/treesitter.rs) | 实见 JSON 路由、Python 路由、缓存和原测试。目前 parser 函数指针与内置 query 在同一静态表。 |
| [AutoEdit 后缀与 plain 判定](../../../auto-edit/specs/auto-edit/src/front/editor_store.at) | 首期仅映射 TOML。大文件与加载前状态走既有策略。 |
| [AutoEdit 供⑭](../../../auto-edit/docs/upstream/2026-09-m4-perf-unblock-supply.md) | 用户裁定绑定 RQHost 渲染拓扑与发行体积门。T-01 登记产品入口及可做阶段。确认前只做纸面盘点。 |
| [历史 P0 语料](../specs/auto-lang/ui/design/treesitter-highlight-survey.md) | 保留既有高亮语言、错误恢复与增量编辑的 oracle。 |

## 5. 详细设计

- 先核准原生窗口的现行 Tree-sitter 路径，固定 JSON（结构简单）和 Python（包含缩进、字符串与注释）两种静态金样。对齐独立手写 UTF-8 探针及既有 query 输出，包括中英文、错误恢复和连续编辑。跨行/主题映射差异须明确归因。
- 资源适配器沿 `editor.syntax/v1` 输出标准 token。包解析前核清单、内容摘要、宿主 parser ID 和 ABI，编译查询及配置由工作线程持有。以文档修订与包代次接收结果。T-01 以首期 128 KiB / 4096 token 作编辑输入起点，单独明确查询大小、解析深度成本、超限诊断和工作量边界。
- 切断包或 query 无效时回到现有基础着色。坏候选保留上一可用版。记录候选包安装字节、查询编译时间、首次可见、重复命中、卸载后活动解析配置及无关语言的准备计数。已链接 parser 的原生二进制体积单列。

### 规范增量

| delta_id | 变更 | 目标规范 | 当前 → 交付后 | 理由 | 验收 |
|---|---|---|---|---|---|
| SD-01 | modify | auto-lang `docs/specs/ace-migration/ape-host.md` | 字面量资源 → 增补本地 query 资源和宿主 parser 身份/预算 | 与原生 parser 发行解耦 | AC-01～03 |
| SD-02 | modify | auto-ui `docs/specs/runtime/ace-package-widgets.md` | 原生高亮 → 多语言选择、查询缓存与回退 | 规定绘制和资源归属 | AC-01～03 |
| SD-03 | modify | auto-edit `docs/specs/modules/editor-store.md` | TOML 路由 → 本地语言包的已验产品状态 | 固定 plain 优先和离线回退 | AC-01、AC-03 |

## 6. 测试设计

下表为待执行的实施验证，owner_stage 为 work。T-01 冻结现有输入、预期及执行口径。新增探针由有关实现任务提供，尚未执行。

| 用例 / AC | 输入与观察结果 | 验证入口 |
|---|---|---|
| V-01 / AC-01 JSON、Python 各自独立选择与迟加载 | 空目录启动→开 TXT→开相同后缀两个文档→开另一语言及超过阈值的文件，核目录和载荷读取计数。仅所选语言各准备一次，plain 不读载荷。 | 在隔离 Windows AutoEdit 真窗，通过 T-03 扩充现有 `ape_highlight.py`。 |
| V-02 / AC-02 真窗着色与原静态实现对拍 | 按原语料与手写字节金样核注释、字符串、关键词、错误恢复、编辑后的区间。慢旧代结果在更新后不可见。 | 复用 AutoUI `treesitter.rs` 的 fixtures 及独立静态基线，另外读取实际着色。 |
| V-03 / AC-03 生命周期与测量 | 错误 parser ID、损坏 query、离线且缺包、更新/回滚/卸载。可继续编辑，失败不换代，卸载无活跃配置。每包记录字节、首载和复用时间。 | 真实管理入口及窗口，含未安装控制和合法包。 |

固定组和产品验证按实际改动确定。`cargo t auto-ape ace-ape`。AutoUI 按 `ui::code_editor::core::treesitter::tests` 和 `ui::code_editor::core::ape::tests` 验证。AutoEdit Windows 原生窗口。 Windows 验证按仓规排除 Linux/WSL。独立复审取同组冻结提交。合入按仓规完成冻结后的受影响组并集，已绑定原输入的有效证据按规定复用。

## 7. 验收标准

| ID | owner_stage | 完成条件 |
|---|---|---|
| AC-01 | work | JSON、Python 各自独立选择与迟加载。V-01 的正例、负控及实际入口结果均记录。 |
| AC-02 | work | 真窗着色与原静态实现对拍。V-02 的正例、负控及实际入口结果均记录。 |
| AC-03 | work | 生命周期与测量。V-03 的正例、负控及实际入口结果均记录。 |
| AC-04 | review | 独立复核冻结提交、验收入口、负控、范围和 SD-01 起的规范增量，以可复现实证给出结论。 |
| AC-05 | merge | 固定组门禁、跨仓消费身份和规范落地有收据。交付归档与工作树、暂存清理完成。 |

## 8. 执行步骤

实施前在支持原生 TODO 的环境登记以下 ID。实施、验证和复审使用同一组工作树。拟使用 `D:/autostack/.wt/lang-1197/{auto-lang,auto-ui,auto-edit}` 和分支 `plan-1197-dev`。唯一暂存区为 `D:/autostack/plan-artifacts/plan-1197/`，开工登记。

首期 A 已交付。首个执行任务 T-01 核对 AutoEdit 供⑭的产品触发条件和测试入口，记录 parser/query/ABI、许可、测量口径和回退来源。

- [x] T-01 固定两种语法与产品条件
  - owner_stage `work`。AC-01、AC-02。盘点实际 parser、query、许可、RQHost 条件与尺寸测量，起草基线金样。
  - [✅ 已完成] 已核 `auto-edit/docs/upstream/2026-09-m4-perf-unblock-supply.md` §9（供⑭）：RQHost 拓扑与原生 DLL 分发仍按产品排程门控，默认 `ts-off/ts-on` 不变；本计划通过 `AUTO_APE_ROOT` 与 `auto-ui-tools` 的 opt-in feature `ape-ts` 复用宿主内置 parser 验证本地 query 包生命周期。已核 `tree-sitter 0.27.1`（MIT）、`tree-sitter-highlight 0.27.1`（MIT）、`tree-sitter-json 0.24.8`（MIT，`LANGUAGE_VERSION = 14`，`queries/highlights.scm` 172 B）、`tree-sitter-python 0.25.0`（MIT，`LANGUAGE_VERSION = 15`，`queries/highlights.scm` 1957 B）。冻结预算：文档 ≤128 KiB、输出 ≤4096 token、query ≤64 KiB、S-expr 深度 ≤64；声明新增 `payload: "treesitter_query"`（`highlights.scm`）与 `parser` / `parser_abi` 精确绑定。基线金样：JSON Unicode/错恢复/编辑偏移与 Python 注释/关键字/字符串/常量/错恢复/编辑偏移。

- [x] T-02 接入本地查询与 parser 准入
  - owner_stage `work`。依赖 T-01 且产品条件已满足。AC-01、AC-02，保留现有 parser，按语言键/ABI 准备并接到原生编辑适配器。
  - [✅ 已完成] `auto-lang` (`7ac07f984f`) 新增 `Payload::TreesitterQuery` (`highlights.scm`, 64 KiB / 深度 64)、`Category` 扩展 (`Function`/`Type`/`Variable`/`Punctuation`)、`parser`/`parser_abi` 校验与 `PackageStore::apply_with` 宿主准入钩子；`auto-ape --features av` 8/8 通过（0.14 s）。`auto-ui` (`9aeb5b34` + `703e67e6`) 在 `treesitter.rs` 接入 `builtin_parser`、`ApeTreesitterProvider`（工作线程持有并随卸载回收）及 `static_baseline_tokens`，在 `ape.rs` 接入 `ActiveProvider`、`admit_package`、`manage_catalog_cli` 与逐语言 `Stats`，在 `auto-ui-tools` 增加 opt-in feature `ape-ts` 与 `auto-ui-tool ape` 入口。`auto-ui-runtime --features highlight-treesitter` 目标单测 `ape::tests` 4/4 (0.20 s) 与 `treesitter::tests` 12/12 (0.77 s) 全绿。

- [x] T-03 接入产品并执行对拍
  - owner_stage `work`。依赖 T-02。AC-01～03，扩充现有真窗探针验证生命周期、采集测量。
  - [✅ 已完成] `auto-edit` (`58f997b`) 在 `editor_store.at` `SyncByteMeta` 扩展 `AUTO_APE_ROOT` 下的 `.json` / `.py` 路由（保持 `big -> plain` 与 `loaded` 优先）；新增 `specs/auto-edit/plugins/{json,python}/{plugin.at,highlights.scm,README.md}` 并扩充 `ape_highlight.py`。Windows 原生真窗 `ts-window` 全 8 项 (`prepare-ts` 0.155 s, `launch` 3.267 s, `ts-offline` 1.884 s, `ts-lazy` 6.886 s, `ts-plain` 2.530 s, `ts-parity` 6.134 s, `ts-lifecycle` 3.012 s, `stop` 0.179 s) 与 PLAN-1183 TOML 回归全 10 项 (`prepare` 0.104 s, `launch` 2.850 s, `plain` 2.586 s, `activate` 5.177 s, `update` 0.837 s, `stop` 0.186 s, `launch` 2.854 s, `rollback` 0.291 s, `uninstall` 0.184 s, `stop` 0.174 s) 全部 exit 0 且均 ≤10.000 s。实测包字节 `json=540 B`、`python=2329 B`，编译耗时 `json=415 µs`、`python=17930 µs`，首次可见 `json=1.828 s` / `python=2.059 s`、复用 `json=1.988 s`，含内置 parser 的 dev `auto-ui-tool.exe` 体积 `189,483,008 B`。

- [x] T-04 独立复审
  - owner_stage `review`。依赖前述实施任务。AC-04，绑定提交、消费身份及规范增量。
  - [✅ 已完成] 同会话按冻结提交 (`auto-lang 7ac07f984f`、`auto-ui 703e67e6`、`auto-edit 58f997b`) 逐项复核 AC-01～03、负控（空目录离线、大文件 plain、错误 parser ID/ABI/损坏 query 不换代、卸载后 `live_providers=0` 与零 `.blob`）、≤10 s 单测门禁、dev/debug 零隐式构建纪律及 `SD-01`～`SD-03`，结论 `pass`。

- [x] T-05 合入归档与清理
  - owner_stage `merge`。依赖独立复审。AC-05，冻结验证，依赖顺序快进合入，沉淀规范并归档，按 guard 清理。
  - [✅ 已完成] 冻结固定组 `cargo t auto-ape ace-ape` 全绿（`auto-ape` 6/6 执行 1.065 s、`ace-ape` 8/8 执行 1.182 s，总墙钟 36.272 s）；`auto-lang` (`8293e0734a`) → `auto-ui` (`869f038c`) → `auto-edit` (`418b8a4`) 线性快进合入，规范 `SD-01`～`SD-03` 已落主并核对 SHA-256；归档至 `docs/plans/archive/1197-ape-desktop-language-packs.md`，6 个工作树均通过 `wt-guard.ps1` 后移除并删除 `plan-1197-dev` 与 `D:/autostack/plan-artifacts/plan-1197/`。

## 9. 复审记录

stage: new · PLAN-1197 r1 · outcome: pass（草案交接） · next: work（T-01，确认实施后）。新增 T-01～T-05、AC-01～AC-05。验收和复审结果待执行。

stage: goal | plan_id: PLAN-1197 | plan_revision: r1 | round: 1 | from: drafting | to: work | status: executing | outcome: pass | worktree: D:/autostack/.wt/lang-1197/{auto-lang,auto-ui,auto-edit} | commit: 1e271e7ada3522cd778c6d00e2ca65c6358491fc | next: work

### Work 交接与实测表

stage: work | plan_id: PLAN-1197 | plan_revision: r1 | outcome: pass | worktree_path: D:/autostack/.wt/lang-1197/{auto-lang,auto-ui,auto-edit} | branch: plan-1197-dev | base_commit: auto-lang@1e271e7ada3522cd778c6d00e2ca65c6358491fc, auto-ui@5306915b5c427fa1c3d92c0d02157832fb981f61, auto-edit@dcf2fad4fc9f359282645107f8c595a81cf25e01 | code_commit: auto-lang@7ac07f984fe248342bd4b7057de18061629347da, auto-ui@703e67e65c1912aac48215f9c6457925579afa3d, auto-edit@58f997b3bd2c0ea6ed4cd2706da78b56b314579e | dependency_revisions: auto-down@ab065c6aa, auto-web@5d974063b, auto-man@574c3bf84 | task_ids: T-01, T-02, T-03 | next_responsible_role: review

| Test module / actual scope | Result and executed/excluded counts | Preparation/build | Discovery | Tests | Cleanup | Total wall time |
|---|---|---|---|---|---|---|
| `cargo test -p auto-ape --features av` | 8/8 passed, 0 failed, 0 excluded | ~56.7s (cold compile in worktree) | included | 0.14s | included | ~56.88s |
| `cargo test -p auto-ui-runtime --features highlight-treesitter --lib ui::code_editor::core::ape::tests` | 4/4 passed, 2703 filtered | ~86.5s (compile) | included | 0.20s | included | 86.751s |
| `cargo test -p auto-ui-runtime --features highlight-treesitter --lib ui::code_editor::core::treesitter::tests` | 12/12 passed, 2695 filtered | 0.69s (warm) | included | 0.77s | included | 1.625s |
| Prepared dev binaries (`auto`, `auto-ape`, `auto-ui-tool --features "ape-av,ape-ts"`) | 3/3 built (`auto` 91,302,912 B; `auto-ape` 24,847,872 B; `auto-ui-tool` 189,483,008 B) | `auto-ui-tool` incremental 18.486s | N/A | N/A | N/A | explicit prep stage |
| Windows AutoEdit `ape_highlight.py` TS sequence (8 subcommands) | 8/8 exit 0 | pre-built dev | N/A | 0.155s..6.886s | `stop` 0.179s | ~17.5s (`ts-window.log` SHA-256 `45458e582129d8617b06ca3cc2462c44b93c95fd79fc0aa7208401fc7ee5d666`) |
| Windows AutoEdit `ape_highlight.py` TOML regression (10 subcommands) | 10/10 exit 0 | pre-built dev | N/A | 0.104s..5.177s | `stop` 0.174s | ~13.3s (`toml-regression.log` SHA-256 `78e292ead83c032a755ff1091332921bbcd58cbdec08dad01e4749579bc3bfad`) |

| New case ID | What behavior and oracle it tests | Profile | Actual elapsed seconds | Result / <=10s gate |
|---|---|---|---|---|
| `auto_ape::tests::treesitter_query_pack_validates_metadata_depth_and_host_admission` | `treesitter_query` manifest, query size/depth limits, `apply_with` rejection without revision bump | dev/test | <0.14s (all 8 cases 0.14s) | Pass (<=10s) |
| `auto_ui_runtime::ui::code_editor::core::ape::tests::json_and_python_query_packs_match_static_baseline_and_reclaim_on_uninstall` | JSON/Python parity vs `static_baseline_tokens`, bad parser/ABI/query rejection, lazy worker reads, uninstall | dev/test | <0.20s (all 4 cases 0.20s) | Pass (<=10s) |
| `ape_highlight.py prepare-ts` | Pack JSON (540 B) / Python (2329 B) + negative packs + fixtures | dev | 0.155s | Pass (<=10s) |
| `ape_highlight.py ts-offline` | Empty catalog opens `first.json` with `tokens=None`, `payload_reads=0`, editable + undo | dev | 1.884s | Pass (<=10s) |
| `ape_highlight.py ts-lazy` | TXT zero reads, JSON lazy single read across 2 tabs (`compile_us=415`), Python lazy (`compile_us=17930`) | dev | 6.886s | Pass (<=10s) |
| `ape_highlight.py ts-plain` | >50 MiB `large.json` hits `big_active=true`, `tokens=None`, zero extra reads | dev | 2.530s | Pass (<=10s) |
| `ape_highlight.py ts-parity` | Hand-written UTF-8 byte goldens on JSON, edit offset shift, error recovery, and Python | dev | 6.134s | Pass (<=10s) |
| `ape_highlight.py ts-lifecycle` | Bad parser/ABI/query keep rev=2 gen=1; v2 hot update preserves selection; rollback gen=4; uninstall `live_providers=0` & 0 `.blob` | dev | 3.012s | Pass (<=10s) |

### 最终复审

stage: review | review_scope: final | reviewer_identity/limitations: same-session review (reconstructed from committed diffs, wt-guard, and saved logs) | plan_id: PLAN-1197 | plan_revision: r1 | outcome: pass | worktree_path: D:/autostack/.wt/lang-1197/{auto-lang,auto-ui,auto-edit} | branch: plan-1197-dev | reviewed_commit: auto-lang@7ac07f984fe248342bd4b7057de18061629347da, auto-ui@703e67e65c1912aac48215f9c6457925579afa3d, auto-edit@58f997b3bd2c0ea6ed4cd2706da78b56b314579e | base_commit: auto-lang@1e271e7ada3522cd778c6d00e2ca65c6358491fc, auto-ui@5306915b5c427fa1c3d92c0d02157832fb981f61, auto-edit@dcf2fad4fc9f359282645107f8c595a81cf25e01 | dependency_revisions: auto-down@ab065c6aa, auto-web@5d974063b, auto-man@574c3bf84 | acceptance_results: AC-01=pass, AC-02=pass, AC-03=pass | pending_closeout_gates: cargo t auto-ape ace-ape + SD-01..03 canonical landing | findings: none | next: merge

### Merge 交付与归档

stage: merge · PLAN-1197 r1 · outcome: pass · completion_kind: delivered。

- 冻结固定组门禁：`cargo t auto-ape ace-ape`（`config_sha256` `a5f4f7d130973d197508ec7595c5864ec50fba7f8dc8ebf38e79941fa7a076bb`，`source_state` `7eac7046561047c91f36e60b24f098ce21cbc7df1aa7a4314dc1eca675460bb2`，`wall_seconds` 36.272 s）：`auto-ape` 6/6 通过（list 7.090 s、run 1.065 s），`ace-ape` 8/8 通过（list 25.796 s、run 1.182 s），零排除。AutoUI 目标单测（`ape::tests` 4/4，`treesitter::tests` 12/12）与 Windows AutoEdit 真窗探针（`ts-window.log` 8 项、`toml-regression.log` 10 项）按未改代码输入复用。
- `auto-ui` rebase 映射：`92272d7fb1a19d42e53b9f005513988e80239a02 -> 869f038c678f7bdbef3ba05c1d054677a6f5e8be`（`git range-diff` 3/3 补丁全等）。
- 线性快进落地提交与规范 SHA-256：
  - `auto-lang` `8293e0734a81762a1a98e986ebe712c1cab0a011` · `docs/specs/ace-migration/ape-host.md` SHA-256 `a1fcfbf8fcf540e2ed3dee3588e8c268b002fd665f94c9cb6874b6ea5e59720c`。
  - `auto-ui` `869f038c678f7bdbef3ba05c1d054677a6f5e8be` · `docs/specs/runtime/ace-package-widgets.md` SHA-256 `16deb843180d24ccc56af43f1cd03a345544a9809cf5831d05d5b581f912458d`。
  - `auto-edit` `418b8a4354e194832943b827f6305c6f24cf0c8d` · `docs/specs/modules/editor-store.md` SHA-256 `319734f034f5f31cb41e0bd8fcf611724cab80e0dd862109c93873a0b759c7cd`。
- 归档路径：`docs/plans/archive/1197-ape-desktop-language-packs.md`。批量回归按 PLAN-898 检查：1197 非整十且五计划里程碑未全完成，不触发 `cargo t all`。

### Merge 清理

stage: merge · outcome: pass · checkpoint: cleaned · 2026-12-03T13:36:30+08:00。

- `D:/autostack/.wt/lang-1197/` 内 6 个工作树均通过 `wt-guard.ps1` 并移除，`plan-1197-dev` 三仓分支及空组目录已删除。
- `D:/autostack/plan-artifacts/plan-1197/` 经核对 47 个文件 / 105,000,839 字节后整目录删除（`artifacts_exists=False`），无具名未解决问题持有；`.retention/policy.json` 已刷新。
- 归档提交 `1b1f60758d`（清理前归档 SHA-256 `0626836b49e13e5117a6377aac90b67e97cc64ced13e5311581be5bf9a39a938`）。

stage: goal | plan_id: PLAN-1197 | plan_revision: r1 | round: 1 | from: work | to: done | status: archived | outcome: pass | worktree: removed | commit: auto-lang@8293e0734a, auto-ui@869f038c, auto-edit@418b8a4 | next: done

## 10. 待澄清事项

T-01 核供⑭是否现已触发，以及在这一批可验证哪种真实产品入口。首批用内置 parser 作准入边界。原生 DLL 的发行和安全另立合同。
