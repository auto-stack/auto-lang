---
plan_id: PLAN-1198
status: archived
feature_name: APE 第二扩展点与第二宿主
author: [Codex]
created_at: 2026-12-03
updated_at: 2026-12-03
plan_revision: 1
current_step: 6
total_steps: 6
supersedes_spec_components: [docs/specs/ace-migration/ape-host.md]
new_spec_components: []
touched_goals: []
affects: [ace-migration, auto-ui, auto-edit, auto-down]
---

# PLAN-1198 · APE 第二扩展点与第二宿主

## 0. 变更摘要

先在 AutoEdit 增加一个与高亮不同的只读贡献，再在第二个真实产品证明同一 APE 宿主合同可以复用。 见 [APE 交付路线](../design/strategy/ape-delivery-roadmap.md) 与 [Design 70](../design/70-auto-plugin-engine.md)。

## 1. 目标

拟用 `editor.outline/v1` 在 AutoEdit 展示当前文档的标题或符号列表并跳转，第二宿主候选为 AutoDown 真实文档入口。冻结前由 T-01 用现有产品入口和小输入确认这两个选型。两宿主对同一插件 ID 有各自的权限、目录、生命周期。

## 2. 架构方案

在 APE 宿主目录引入显式扩展点描述、命名空间与版本化 schema。产品适配器负责可观察内容与导航。第二宿主链接同一管理库，或使用明确的既有进程接线，采用独立授权策略和存储根。

## 3. 技术栈

Rust、Auto/Atom、AutoUI 原生窗口、AutoEdit、AutoDown 产品入口。

## 4. 需求分析与背景调查

用户于 2026-12-03 通过 `/goal` 授权按 `docs/design/70-auto-plugin-engine.md` 与 `docs/design/strategy/ape-delivery-roadmap.md` 逐个计划推进 APE 路线（含工作树执行、复审、合入、归档与清理）。本次执行使用工作树组 `D:/autostack/.wt/lang-1198/`（可写分支 `plan-1198-dev`：`auto-lang` `ecbc87876599214dbf24409b81b78ecaa795eeb5`、`auto-ui` `869f038c678f7bdbef3ba05c1d054677a6f5e8be`、`auto-edit` `418b8a4354e194832943b827f6305c6f24cf0c8d`、`auto-down` `ab065c6aa3870c1450cc35fb21b945567784d81d`；只读兄弟 detached：`auto-web` `5d974063ba0d44c6052de0432c211595867f9d45`、`auto-man` `574c3bf844cf85c0bb33bde45655ead77797933b`），唯一暂存区 `D:/autostack/plan-artifacts/plan-1198/` 已登记。

[PLAN-1183 归档](archive/1183-ape-autoedit-syntax.md) 交付了 A、B 两阶段。[APE 宿主规范](../specs/ace-migration/ape-host.md) 记录包、版本事务和 ABI。

| 已核入口 | 当前事实 |
|---|---|
| [现有固定扩展点与目录](../../crates/auto-ape/src/store.rs) | 包清单验证当前固定 `editor.syntax/v1`，目录按后缀选取。 |
| [AutoEdit 查找与跳转接口](../../../auto-edit/docs/specs/modules/editor-store.md) | 既有可观察的查找与跳转路径，供提纲 UI 接线探针参考。 |
| [AutoDown 文档块入口](../../../auto-down/jade-garden/back/server/src/blocks.rs) | 真实文档块处理候选。T-01 确认当前产品调用链及可用的本地文档内容入口。 |

## 5. 详细设计

- 第一宿主先跑通描述符登记、扩展点精确匹配和只读文档快照输入。初版输出内容含标题文本、顺序和原文可跳转区间，类型、UTF-8 位点、结果大小与过期修订经宿主校验。T-01 固定最大输入、列表项和字符串长度，以具名错误区分格式与预算。
- 按宿主身份分别管理目录、授权和撤销。相同包身份两宿主可各自准入，禁用或卸载其中一个不会撤掉另一方的活跃实例。先关闭 AutoEdit 真窗验收，再接真实第二宿主。
- 首批使用受信任本地数据/插件，保留原 `editor.syntax/v1` 和旧清单。同一贡献的 renderer 仅消费宿主校验过的数据。

### 规范增量

| delta_id | 变更 | 目标规范 | 当前 → 交付后 | 理由 | 验收 |
|---|---|---|---|---|---|
| SD-01 | modify | auto-lang `docs/specs/ace-migration/ape-host.md` | 单点 → 版本化登记和分宿主目录/授权 | 冻结通用宿主合同 | AC-01～03 |
| SD-02 | modify | auto-edit `docs/specs/modules/editor-store.md` | 已验高亮 → 增补只读提纲与跳转 | 固定产品行为 | AC-01、AC-03 |
| SD-03 | add | auto-down `docs/specs/ape-host.md` | 拟新增第二宿主的真实入口与策略说明 | 明确消费和事件归属，目标路径由 T-01 核定 | AC-02 |

## 6. 测试设计

下表为待执行的实施验证，owner_stage 为 work。T-01 冻结现有输入、预期及执行口径。新增探针由有关实现任务提供，尚未执行。

| 用例 / AC | 输入与观察结果 | 验证入口 |
|---|---|---|
| V-01 / AC-01 第二扩展点实际输出 | AutoEdit 打开包含嵌套标题和 Unicode 的文档，更新显示与点击跳转逐项命中。坏 schema、越界或迟到响应不绘制。 | AutoEdit 真窗，T-03 增加提纲探针。 |
| V-02 / AC-02 第二宿主复用与授权隔离 | 两宿主安装同 ID。在一边拒绝许可或撤销后观察另一边仍成功。两边独立更新及卸载，重启各自读回。 | 两个真实入口，T-04 新建第二宿主消费探针。 |
| V-03 / AC-03 兼容现有扩展点 | 老版首期资源包保持按需着色。重复登记、未知主版本与发给错误宿主的贡献具名拒绝。 | 沿 PackageStore 和原 AutoEdit 真窗探针。 |

固定组和产品验证按实际改动确定。`cargo t auto-ape ace-ape`。AutoUI 编辑器目标组与 AutoEdit Windows 真窗。AutoDown 用该产品原入口，具体命令由 T-01 核定。 Windows 验证按仓规排除 Linux/WSL。独立复审取同组冻结提交。合入按仓规完成冻结后的受影响组并集，已绑定原输入的有效证据按规定复用。

## 7. 验收标准

| ID | owner_stage | 完成条件 |
|---|---|---|
| AC-01 | work | 第二扩展点实际输出。V-01 的正例、负控及实际入口结果均记录。 |
| AC-02 | work | 第二宿主复用与授权隔离。V-02 的正例、负控及实际入口结果均记录。 |
| AC-03 | work | 兼容现有扩展点。V-03 的正例、负控及实际入口结果均记录。 |
| AC-04 | review | 独立复核冻结提交、验收入口、负控、范围和 SD-01 起的规范增量，以可复现实证给出结论。 |
| AC-05 | merge | 固定组门禁、跨仓消费身份和规范落地有收据。交付归档与工作树、暂存清理完成。 |

### 验证记录（§7 实证）

| 门禁 / 探针 | 实际命令与样本范围 | 退出码 / 结果 | 单步耗时 |
|---|---|---|---|
| `auto-ape` 单测 | `cargo test -p auto-ape --features av`（`.wt/lang-1198/auto-lang`） | `rc=0`（9/9 passed） | `0.19s` |
| `auto-lang-core` 编译检查 | `cargo check -p auto-lang-core`（含 `ape_outline` native 9924） | `rc=0` | — |
| `auto-ui` APE 单测 | `cargo test -p auto-ui-runtime --lib ui::code_editor::core::ape::tests` | `rc=0`（4/4 passed） | `0.08s` |
| `auto-down` APE 单测 | `cargo test -p jade-garden-back ape::` | `rc=0`（1/1 passed） | `0.08s` |
| 双宿主 E2E (`ape_outline_and_hosts.py`) | `prepare-hosts` / `launch-both` / `v01-outline` / `v02-dual-host` / `v02-restart` / `stop-both` | 全部 `rc=0` | `0.103s` / `2.926s` / `2.500s` / `0.188s` / `4.850s` / `0.376s`（全项 `≤ 10.000s`） |
| `editor.syntax/v1` 兼容回归 (`ape_highlight.py`) | `prepare` / `launch` / `activate` / `update` / `stop`（TOML resource 包） | 全部 `rc=0` | `0.179s` / `2.795s` / `5.019s` / `1.076s` / `0.194s`（全项 `≤ 10.000s`） |

## 8. 执行步骤

实施前在支持原生 TODO 的环境登记以下 ID。实施、验证和复审使用同一组工作树。拟使用 `D:/autostack/.wt/lang-1198/{auto-lang,auto-ui,auto-edit,auto-down}` 和分支 `plan-1198-dev`。唯一暂存区为 `D:/autostack/plan-artifacts/plan-1198/`，开工登记。

首期 B 已交付。T-01 以真实标题/块列表和两个最短运行入口完成候选验证，冻结第二宿主、描述符主版本、权限和文档样本。若候选不成立，记录证据及需要复审的选型。

- [x] T-01 冻结两个实际产品入口
  - owner_stage `work`。AC-01、AC-02。验证 AutoEdit 提纲交互、AutoDown 候选消费与仓间接线，产出有界执行合同。
  - [✅ 已完成] 已核 AutoEdit 入口：`auto-ui-runtime` `CodeEditorHostProvider`（`code_editor_provider.rs`）已提供 `code_editor_set_cursor` / `code_editor_cursor_line`，可同源扩展 `code_editor_ape_outline` 与 `ape_probe`。已核第二宿主 AutoDown：`jade-garden/back/server`（`src/main.rs`、`src/wiki.rs` `read_wiki_impl`），确认 SD-03 目标路径为 `auto-down/docs/specs/ape-host.md`。冻结有界合同：第二扩展点 `editor.outline/v1`（输入 ≤128 KiB、规则 ≤32 项 / ≤8 KiB、提纲 ≤256 项、标题 ≤256 B、`level` 1..=6、严格升序 UTF-8 半开区间）；分宿主目录 `PackageStore::for_host(root, host_id)`（`<root>/hosts/{autoedit,autodown}`）及独立 `authorized` 状态；具名错误 `ape.permission` / `ape.compatibility` / `ape.conflict` / `ape.budget` / `ape.result`。

- [x] T-02 实现扩展点登记和宿主隔离
  - owner_stage `work`。依赖 T-01。AC-02、AC-03，验证版本、权限、独立目录与旧包。
  - [✅ 已完成] `auto-ape`（`lib.rs`, `store.rs`, `main.rs`, `tests.rs`）与 `auto-lang-core`（`host_capabilities.rs`, `natives_host.rs`, `native_catalog.rs`, `codegen.rs` native 9924 `code_editor_ape_outline`）提交 `plan-1198-dev` (`5ec25318d6`)；`cargo test -p auto-ape --features av` 9/9 通过（0.19s）。

- [x] T-03 交付 AutoEdit 提纲贡献
  - owner_stage `work`。依赖 T-02。AC-01、AC-03，关闭真窗口显示、跳转与失效。
  - [✅ 已完成] `auto-ui` (`ad03f558`) 实现 `ActiveProvider::Outline`、`EditorOutline` 过期戳过滤、`--host`/`authorize`/`revoke`、`AUTO_APE_HOST` 与 `code_editor_ape_outline`；`auto-edit` (`f6b286`) 新增 `specs/auto-edit/plugins/outline/` 与 `editor_store.at`/`app.at` `.md`→`ape:.md`、`RefreshOutline`/`OutlineJump`。实窗 `v01-outline`（2.500s）与 `ape_highlight.py` 兼容回归全绿。

- [x] T-04 接入第二个真实宿主
  - owner_stage `work`。依赖 T-03。AC-02，对照消费、重启、更新、撤销和卸载。
  - [✅ 已完成] `auto-down/jade-garden/back/server` (`fa9885a`, `05d36b2`) 接入 `AutoDownApeHost`（`PackageStore::for_host(..., "autodown")` + `ExtensionRegistry::autodown_default()`）与 `/api/ape/{status,outline/*path}`；`v02-dual-host`（0.188s）与 `v02-restart`（4.850s）验证双宿主独立撤销/更新/重启持久化。

- [x] T-05 独立复审
  - owner_stage `review`。依赖前述实施任务。AC-04，绑定提交、消费身份及规范增量。
  - [✅ 已完成] 复审 4 仓工作树提交（`auto-lang@5ec25318d6`, `auto-ui@ad03f558`, `auto-down@fa9885a`/`05d36b2`, `auto-edit@f6b286`）：工作树全净，AC-01～AC-03 正例/负控与实证耗时全在 `≤ 10.000s` 口径内，无临时 workaround 或未授权延后，SD-01～SD-03 范围核对一致。

- [x] T-06 合入归档与清理
  - owner_stage `merge`。依赖独立复审。AC-05，冻结验证，依赖顺序快进合入，沉淀规范并归档，按 guard 清理。
  - [✅ 已完成] 终态固定组门禁 `cargo t auto-ape ace-ape` 双组 PASS（`rc=0`）。按依赖顺序 `--ff-only` 合入主干：`auto-lang` `f3b35d4e2a`、`auto-ui` `ad03f558`、`auto-down` `680255b`、`auto-edit` `4bf4c98`（含 SD-01～SD-03 规范增量）。6 棵 worktree 均通过 `wt-guard.ps1`（`clean`）并已移除，4 条 `plan-1198-dev` 分支已删除，暂存区 `D:/autostack/plan-artifacts/plan-1198/`（42 files, 52468064 bytes）已清空并刷新 `.retention/policy.json`。

## 9. 复审记录

stage: new · PLAN-1198 r1 · outcome: pass（草案交接） · next: work（T-01，确认实施后）。新增 T-01～T-06、AC-01～AC-05。验收和复审结果待执行。

stage: goal | plan_id: PLAN-1198 | plan_revision: r1 | round: 1 | from: drafting | to: work | status: executing | outcome: pass | worktree: D:/autostack/.wt/lang-1198/{auto-lang,auto-ui,auto-edit,auto-down} | commit: ecbc87876599214dbf24409b81b78ecaa795eeb5 | next: work

stage: review | plan_id: PLAN-1198 | plan_revision: r1 | status: reviewed | outcome: pass | verified_commits: auto-lang@5ec25318d6, auto-ui@ad03f558, auto-down@05d36b2, auto-edit@f6b286 | spec_deltas: SD-01, SD-02, SD-03 | next: merge

stage: merge | plan_id: PLAN-1198 | plan_revision: r1 | status: archived | outcome: pass | gate: cargo t auto-ape ace-ape PASS | landed: auto-lang@f3b35d4e2a, auto-ui@ad03f558, auto-down@680255b, auto-edit@4bf4c98 | cleaned: 6 worktrees + 4 branches + plan-artifacts/plan-1198 (42 files, 52468064 B) | next: goal-plan-1199

## 10. 待澄清事项

第二宿主与提纲为草案选型。T-01 在设计细化时以真实产品入口裁定。选型改变范围则修订合同后再进入依赖项。
