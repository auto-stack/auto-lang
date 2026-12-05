---
plan_id: PLAN-1239
status: archived               # drafting → executing → execution_done → reviewed → archived
feature_name: ape-diff-extensions
author: [Antigravity]
created_at: 2026-12-05
updated_at: 2026-12-05
plan_revision: 1
current_step: 6
total_steps: 6
supersedes_spec_components: [docs/specs/ace-migration/ape-host.md]
new_spec_components: []
touched_goals: []
affects: [auto-text-core, auto-ape, ace-av-core, auto-lang-core, auto-ui]
---

# [PLAN-1239] APE Wave VI-A1：Diff 扩展点底座（`diff.filter/v1`、`diff.provider/v1` 与原生桥接）

## 0. 变更摘要

消费下游 `auto-edit` 供料包 `2026-12-ape-diff-supply.md` 的 **Wave VI-A1** 切片，在 `auto-lang` 与 `auto-ui` 双仓交付 Beyond Compare 级 Diff 扩展底座：
1. **供① `auto-text-core`**：新增 `FilterRuleSet` 声明式过滤执行器与 `orig_line_a/b` 原行号透传的扩展 Diff 构建器（`diff_files_envelope_ext` / `diff_lines_envelope_ext`），在行上输出 `imp` 与 `orig_lo`/`orig_ro`，在 hunk 上输出 `important: bool`，保持原有 `diff_files`（9915）与 `diff_files_window`（9921）逐字节不变且 100 MB 窗口快路零退化；
2. **供② `auto-ape` `diff.filter/v1`**：注册到 `ExtensionRegistry::autoedit_default()`，主力支持声明式 `resource` JSON 规则（≤ 16 KiB、≤ 64 条、单正则 ≤ 256 B 且防 ReDoS 编译校验），可选 `abc`/首方 `source` 小文件门控（≤ 256 KiB）；
3. **供③ `auto-ape` `diff.provider/v1` + `ace-av-core` `av.text-entry.str/1`**：注册到 `ExtensionRegistry::autoedit_default()`，仅允许 `abc`（需 `code.abc`，禁 `fs.*`/`net.*`）与首方 `source`（第三方 `source` 继续拒绝）；实现 `canonical_lines` 执行管线、体积门禁（默认单侧 ≤ 512 KiB，可配 ≤ 1 MiB）、AV 预算 + `CancelFlag`、输出完整性校验与结构化自动降级；
4. **供⑤ Step 1 原生桥接**：在 `auto-lang-core` 注册原生 `9927`（`code_editor_ape_diff_catalog`）与 `9928`（`code_editor_ape_diff`），同步打通 `auto-ui-runtime` 与 `auto-ui-compiler`，兼容 merged / split / a2r 三轨。

明确不做：Wave VI-A2（`ui.editor_tab/v1`、`UiNode::Table`、`code_editor_ape_tab_*`）、业务 `.apepkg`（JSON/TOML 语义 Diff、Auto 注释规则）与 `auto-edit` 前端/路由接线（归下游 `auto-edit` `PLAN-030`）。

## 1. 目标

解锁下游 `auto-edit` `PLAN-030`（JSON/TOML 键序无关语义 Diff + 原行号编辑回环 + Beyond Compare 式次要差异忽略），做到：
- 普通文本与 100 MB 大文件 Diff 零插件读取、零 AV 步耗、默认输出逐字节零变更；
- 声明式忽略规则全部在 Rust 侧线性时间执行；
- `diff.provider/v1` 插件在无盘/无网受限 AV 沙箱运行，任何超限、解析诊断错误、trap、超时或取消均结构化降级回原生文本 Diff，绝不静默吞错或 raise。

## 2. 架构方案

```
auto-edit / VM / a2r
   │  code_editor_ape_diff_catalog() [9927]
   │  code_editor_ape_diff(path_a, path_b, ctx, provider_id, filter_id, hide_unimportant) [9928]
   ▼
auto-lang-core (CodeEditorHostProvider + natives_host + a2r_std::diff)
   ▼
auto-ui-runtime (code_editor/core/ape.rs)
   ├─ 1. 目录发现 & 权限/激活筛选 (Catalog::select_all_for_point)
   ├─ 2. 可选 diff.provider/v1 (auto-ape::diff::DiffProviderRunner → ace-av-core av.text-entry.str/1)
   │     ├─ 门禁：单侧 ≤ 512 KiB (上限 ≤ 1 MiB) / 无 fs.*/net.* / CancelFlag / 500k steps / 150ms
   │     ├─ 校验：canonical_lines 长度对齐、行数 ≤ 32768、单行字节上限、有效 UTF-8
   │     └─ 异常：超限/诊断错/trap/超时/取消/坏输出 → 自动降级原生文本 + 结构化 ape_notice
   ├─ 3. 可选 diff.filter/v1 (auto-ape::diff::DiffFilterRules → auto-text-core::diff::FilterRuleSet)
   │     ├─ 主力 resource JSON (≤ 16 KiB / ≤ 64 条 / 正则 ≤ 256 B / DFA 上限防 ReDoS)
   │     └─ 可选 abc / 首方 source（≤ 256 KiB 小文件门控）
   └─ 4. auto-text-core::diff::envelope::diff_files_envelope_ext (含 imp / orig_lo / orig_ro / hunks[].important)
```

## 3. 技术栈

Rust、`auto-text-core`（`imara-diff` + `regex = "1.11.1"`）、`auto-ape`（`serde`/`serde_json`/`ring`/`regex`）、`ace-av-core`、`auto-lang-core`（VM/codegen/a2r_std）、`auto-ui-runtime`、`auto-ui-compiler`。

## 4. 需求分析与背景调查

- **上游需求源**：`D:/autostack/auto-edit/docs/upstream/2026-12-ape-diff-supply.md`（供①②③ + 供⑤ Step 1）、`D:/autostack/auto-edit/docs/designs/004-ape-diff-extensions.md`。
- **本仓规范与路线基线**：`docs/design/strategy/ape-delivery-roadmap.md`（Wave VI 底座 A）、`docs/specs/ace-migration/ape-host.md`。
- **代码基线**：`auto-lang@dd5e064491`、`auto-ui@1583ebf5`（工作树组 `D:/autostack/.wt/lang-1239/{auto-lang,auto-ui,auto-down,auto-web}` 与唯一暂存区 `D:/autostack/plan-artifacts/plan-1239/`）。
- **已验证约束**：
  - `auto-text-core` 被 `test/fixtures/modularity/text-core-consumer` 锁定不含 `auto-lang`/`auto-man`/`auto-ui`/`auto-vm`；
  - `native_catalog.rs` `9927`/`9928` 空闲无撞号；
  - `CodeEditorHostProvider` 被 `test/fixtures/modularity/code-editor-provider-consumer` 消费，新增 trait 方法必须提供默认实现以保持向后兼容。

## 5. 详细设计

### 5.1 供①：`crates/auto-text-core/src/diff/`

1. **新增依赖**（`crates/auto-text-core/Cargo.toml`）：`regex = "1.11.1"`（显式版本，不依赖 workspace 继承）。
2. **新增模块 `crates/auto-text-core/src/diff/filter.rs`**：`FilterRuleError`、`FilterRuleSpec`、`FilterRuleSet`（编译上限：64 条、正则 ≤ 256 B、`size_limit`/`dfa_size_limit` = 256 KiB、大文件门控 50 MiB）。
3. **扩展 Envelope 接口（`crates/auto-text-core/src/diff/envelope.rs`）**：保持 `diff_files_envelope` / `diff_files_envelope_window` / `build_rows` / `build_rows_windowed` 逐字节不变，新增 `DiffExtOptions`、`diff_lines_envelope_ext` 与 `diff_files_envelope_ext`，输出 `hunks[].important`、`rows[].orig_lo`、`rows[].orig_ro`、`rows[].imp`、`important_adds`、`important_dels`、`unimportant_hunks`。

### 5.2 供② & 供③：`crates/auto-ape` 与 `experimental/ace/crates/av-core`

1. **`ace-av-core` 新增 `av.text-entry.str/1`**：`TEXT_STR_ENTRY_CAPABILITY`、`mir_verify` 准入 `main(input str) str`、`execute_entry_text` 返回 `Value::Str` 时脱离 guest `StrArena` 确保 `arena.live() == 0`。
2. **`crates/auto-ape/src/diff.rs`**：登记 `diff.filter/v1` 与 `diff.provider/v1` 至 `ExtensionRegistry::autoedit_default()`；实现 16 KiB `diff.filter/v1` 资源校验、`validate_diff_permissions`（禁 `fs.*`/`net.*`、`Abc` 须 `code.abc`、`diff.provider/v1` 禁 `Resource`）、`DiffProviderRunner`（单侧 ≤ 512 KiB 可配 ≤ 1 MiB、500k steps / 32 frames / 2 MiB slot / 150 ms + `CancelFlag`、`validate_diff_provider_output` 与结构化降级 `DiffFallbackNotice`）及 `DiffFilterCodeRunner`。

### 5.3 供⑤ Step 1：原生桥接端点（`auto-lang-core` + `auto-ui-runtime` + `auto-ui-compiler`）

- `9927`: `NATIVE_CODE_EDITOR_APE_DIFF_CATALOG` / `auto.code_editor.ape_diff_catalog` / `code_editor_ape_diff_catalog() -> str`
- `9928`: `NATIVE_CODE_EDITOR_APE_DIFF` / `auto.code_editor.ape_diff` / `code_editor_ape_diff(path_a, path_b, ctx, provider_id, filter_id, hide_unimportant) -> str`
- 同步登记 `CodeEditorHostProvider`、`natives_host.rs`、`native_catalog.rs`、`codegen.rs`、`expr_calls.rs`、`a2r_std.rs`、`call_bare_builtins.rs`、`auto-ui-runtime`（`ape.rs`/`core/mod.rs`/`mod.rs`/`code_editor_provider.rs`）与 `auto-ui-compiler`（`ui_gen/rust.rs`）。

### 规范增量

| delta_id | 变更 | 目标规范 | 当前 → 交付后 | 理由 | 验收 |
|---|---|---|---|---|---|
| SD-01 | modify | `docs/specs/ace-migration/ape-host.md` | 无 Diff 扩展点与 `9927/9928` → 增补 `diff.filter/v1`、`diff.provider/v1`（含 `av.text-entry.str/1`、`canonical_lines`、纯数据边界、自动降级）与原生 `9927/9928` 契约 | 固定 Wave VI-A1 上下游消费契约 | AC-01～AC-06 |

## 6. 测试设计

覆盖 T-M1～T-M10（`9915`/`9921` 逐字节黄金回归、过滤规则与 `hide_unimportant`、`orig_line_a/b`、ReDoS 负控、`text-core-consumer` 闭包、`av.text-entry.str/1`、`diff.filter/v1`、`diff.provider/v1` 权限/降级负控、VM `9927`/`9928` + a2r + `code-editor-provider-consumer`、`auto-ui-runtime` + `auto-ui-compiler` 端到端测试）。

## 7. 验收标准

| ID | owner_stage | 完成条件 |
|---|---|---|
| AC-01 | work | `auto-text-core` 扩展构建器（`FilterRuleSet` + `orig_line_a/b` + `imp`/`hunks[].important`）交付，T-M1～T-M5 全绿，`9915`/`9921` 逐字节不变。 |
| AC-02 | work | `ace-av-core` `av.text-entry.str/1` 交付，T-M6 全绿，guest arena 归零守卫通过。 |
| AC-03 | work | `auto-ape` `diff.filter/v1` 登记、16 KiB 校验、ReDoS 边界与小文件代码门控交付，T-M7 全绿。 |
| AC-04 | work | `auto-ape` `diff.provider/v1` 登记、纯数据权限边界、`canonical_lines` AV 管线、预算/取消/完整性校验与自动降级交付，T-M8 全绿。 |
| AC-05 | work | `auto-lang-core`（9927/9928、VM/a2r）与 `auto-ui`（`auto-ui-runtime` + `auto-ui-compiler`）桥接交付，T-M9～T-M10 全绿。 |
| AC-06 | review/merge | 独立复审核验清单与负控无遗漏；冻结提交跑受影响固定组并集全绿；`SD-01` 沉淀进 `ape-host.md`，`ape-delivery-roadmap.md` 更新，双仓合入 `master`、经 `wt-guard.ps1` 清理 worktree 与 `plan-artifacts/plan-1239/` 并归档。 |

## 8. 执行步骤

拟用分组平铺 worktree：`D:/autostack/.wt/lang-1239/{auto-lang,auto-ui,auto-down,auto-web}`（分支 `plan-1239-dev`），唯一暂存区：`D:/autostack/plan-artifacts/plan-1239/`。

- [x] T-01 落盘 `PLAN-1239`、创建分组 worktree 与唯一暂存区登记
  - [✅ 已完成] 分配 `PLAN-1239` 并提交至 master（`4664874594`），建立 `D:/autostack/.wt/lang-1239/{auto-lang,auto-ui,auto-down,auto-web}` 与 `D:/autostack/plan-artifacts/plan-1239/`。
- [x] T-02 实现供① `auto-text-core` `FilterRuleSet` 与 `diff_files_envelope_ext` / `diff_lines_envelope_ext` 及单测/负控/闭包校验
  - [✅ 已完成] `cargo t auto-text-core` PASS，`text-core-consumer` `cargo test` 3/3 passed，`cargo tree` 闭包纯净。
- [x] T-03 实现 `ace-av-core` `av.text-entry.str/1` 与 `auto-ape` 供② `diff.filter/v1` + 供③ `diff.provider/v1`（含 AV 管线、权限边界与降级负控）
  - [✅ 已完成] `cargo t auto-ape` PASS，`cargo t ace-ape` PASS（32/32），`ace-av-core --lib` 115/115 passed。
- [x] T-04 实现供⑤ `auto-lang-core`（9927/9928、`CodeEditorHostProvider`、VM shim/codegen、`a2r_std`、`call_bare_builtins`）
  - [✅ 已完成] `code-editor-provider-consumer` 7/7 passed，`plan1239_ape_diff_tests` 2/2 passed。
- [x] T-05 实现跨仓联动 `auto-ui-runtime`（`ape.rs`/`code_editor_provider.rs`/`mod.rs`）与 `auto-ui-compiler`（`ui_gen/rust.rs`）及端到端单测
  - [✅ 已完成] `auto-ui-runtime --features ape-av --lib ui::code_editor::core::ape::tests` 14/14 passed，`ui::code_editor_provider::tests` 1/1 passed，`auto-ui-compiler --lib ui_gen::rust::tests` 69/69 passed。
- [x] T-06 独立复审、冻结并集门禁、规范沉淀（`SD-01`）、双仓合入、守卫清理与计划归档
  - [✅ 已完成] 冻结提交（`auto-lang@26f058d9d9`、`auto-ui@40539a71`）验证：`cargo t auto-text-core auto-ape ace-ape` PASS、`auto-lang-core` `plan1239_ape_diff_tests` + `trans::rust::*` 12/12 passed、`envelope.rs` 前 883 行零改动；已沉淀 `SD-01` 至 `docs/specs/ace-migration/ape-host.md` 并更新 `ape-delivery-roadmap.md`；合入 `auto-lang@0e1041e099`、`auto-ui@d13c1cf5`；清理 worktree 与 `plan-artifacts/plan-1239/` 并归档。

## 9. 复审记录

stage: new | plan_id: PLAN-1239 | plan_revision: r1 | status: executing | outcome: pass | next: work (T-01 -> T-02)
stage: merge | plan_id: PLAN-1239 | plan_revision: r1 | status: archived | outcome: pass | delivery: auto-lang@0e1041e099, auto-ui@d13c1cf5 | gates: cargo t auto-text-core auto-ape ace-ape (PASS), ace-av-core --lib (115 passed), text-core-consumer (3 passed), code-editor-provider-consumer (7 passed), auto-lang-core plan1239_ape_diff_tests+trans::rust (12 passed), auto-ui-runtime ape::tests (14 passed), code_editor_provider::tests (1 passed), auto-ui-compiler ui_gen::rust::tests (69 passed) | cleanup: wt-guard clean, worktrees/branches removed, plan-artifacts/plan-1239 deleted-at-merge, SD-01 deposited

## 10. 待澄清事项

无。
