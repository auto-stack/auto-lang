---
plan_id: PLAN-1320
status: executing               # drafting → executing → execution_done → reviewed → archived
feature_name: auto-ui-compiler 切 ACE 前端与旧前端体系最终物理删除（L2）
author: [Antigravity]
created_at: 2026-12-10
updated_at: 2026-12-10
depends_on: [PLAN-1319]

# /auto-plan:review 结束时填写：
supersedes_spec_components: []
new_spec_components: []
touched_goals: [GOAL-002, GOAL-008]

affects: [auto-lang-core, auto-ast, auto-lex, auto-parser-api, auto-lang, auto-ui-compiler, auto-lsp, auto-ui-tools, auto-man, auto-web]
current_step: 1
total_steps: 4
---

# [PLAN-1320] `auto-ui-compiler` 切 ACE 前端与旧前端体系最终物理删除（L2）

## 变更摘要

2026-12-10 r2（承接 PLAN-1318 Option A 裁定）。承接 [PLAN-1319](1319-decouple-non-ui-repos-from-auto-lang-core.md)，属于 **L2 架构级收官计划**：先撰写并冻结正式设计文档 `docs/design/77-autoui-compiler-ace-frontend-cutover.md`，随后一并完成两项最终切换与物理删除——(a) 将最后的重度消费者 `auto-ui-compiler`（与 `auto-lsp` / `auto-ui-tools`）从旧 `auto-lang-core::{ast,parser,session}`（~1,850 处引用）全面切换至 ACE 前端体系（`ace-core` + `ace-source-query` + `ace-a2x-ts` / `ace-vue`），(b) 扩展 `ace-a2x-rust` 支持惯用 Rust / Axum / `a2r_std` / `serde_json` / `async` / `try-catch` 库发射并接管 `auto-generation-core/src/shared_generation.rs` 与 `auto-web/src/api_gen.rs` 后整树物理删除剩余 `crates/auto-generation-core/src/rust_backend/`，最后物理整树删除剩余全部旧前端包（`auto-lang-core`、`auto-ast`、`auto-lex`、`auto-parser-api` 与旧 `crates/auto-lang` 门面层），完成全栈 100% 纯 ACE 架构闭环。

## 目标

1. 输出并确认 L2 设计文档 `docs/design/77-autoui-compiler-ace-frontend-cutover.md`（登记于 `docs/design/00-intro.md`），定义 `widget`/`model`/`msg`/`view`/`design`/`style`/`store`/SFC 发射在 `ace-core` 语法/HIR 体系下的映射与 parity 门；
2. 完成 `auto-ui-compiler`、`auto-lsp` 与 `auto-ui-tools` 向 ACE 前端的完整迁移，实现 `auto-ui` 全 workspace 对 `auto-lang-core`/`auto-ast`/`auto-lex`/`auto-parser-api` 零依赖；
3. 扩展 `ace-a2x-rust` 支持 Axum / `a2r_std` / `serde_json::Value` / `async`/`.await` / `try/catch` 库发射并接管 `shared_generation.rs` + `auto-web/src/api_gen.rs`，彻底物理删除 `crates/auto-generation-core/src/rust_backend/`；
4. 物理删除 `crates/auto-lang-core`、`crates/auto-ast`、`crates/auto-lex`、`crates/auto-parser-api` 与旧 `crates/auto-lang` 重导出层，同步 `man-install.py`/`web-install.py`/`scripts/test-groups.toml` 并通过全 7 仓终验。

## 架构方案

- **统一单前端**：以 `ace-syntax-grammar` + `ace-syntax-core` + `ace-core`（CST/AST/AGE package/resolve/verify）及 `ace-source-query` 替代旧 `parser` + `ast` + `typeck` + `infer` + `ownership` + `resolver` + `database` + `query`；
- **分阶段保价迁移**：`auto-ui-compiler`（含 `ui_gen::vue` 1,195+ 用例与 `examples/ui/*`）借助金样与 Vue 渲染回归对拍切换，零行为退化；
- **物理清场门禁**：跨 7 仓静态扫描确认零引用后再执行整包物理删除与 workspace member 清理。

## 需求分析与背景调查

经全仓依赖扫描，在 PLAN-1319 断开 `auto-os`/`auto-shell`/`auto-man`/`auto-web` 后，`auto-lang-core` 的唯一大消费者仅剩 `auto-ui`（以 `auto-ui-compiler` 为主，含 `ast` 1,327 处、`session` 193 处、`parser` 135 处及 `auto-lsp` 索引模块）。完成该切换即可同步消灭：
- `crates/auto-lang-core` 剩余 ~6–7 万行旧前端与兼容层；
- 专为其服务的 `crates/auto-ast`、`crates/auto-lex`、`crates/auto-parser-api` 与旧 `crates/auto-lang` 冗余包装。

## 详细设计

1. **L2 设计文档（T-00）**：制定 `docs/design/77-autoui-compiler-ace-frontend-cutover.md`，明确 UI AST（`Widget`/`View`/`Style`/`Store`/`Msg`/`Event`）与 `ace-core` CST/AGE 节点的映射表及迁移先后顺序；
2. **`auto-ui` 前端与 Web 库发射切换（T-01）**：迁移 `auto-ui-compiler`、`auto-lsp`、`auto-ui-tools` 至 `ace-core` + `ace-source-query` + `ace-vue`（1,195+ 编译器用例与 UI examples 全绿），并扩展 `ace-a2x-rust` 承接 `shared_generation.rs` + `auto-web/api_gen.rs`（PLAN-1318 Option A 遗留清零）；
3. **旧前端与 `rust_backend/` 物理删码（T-02）**：删除 `crates/auto-generation-core/src/rust_backend/`、`crates/auto-lang-core`、`crates/auto-ast`、`crates/auto-lex`、`crates/auto-parser-api` 与旧 `crates/auto-lang` 门面（按需要保留或收敛根包结构），更新 root `Cargo.toml` 与全部 `test-groups.toml`；
4. **工具链与全仓终验（T-03）**：更新并验证 `man-install.py`、`web-install.py`、跨 7 仓冷编与 ACE 全套件回归。

## 测试设计

- `auto-ui`：`cargo test -p auto-ui-compiler`、`cargo test -p auto-lsp`、`cargo test -p auto-ui-runtime`、`cargo test -p auto-ui-tools --features ace-vue`；
- `auto-lang`：`cargo t all`（排除约定条件/Linux 腿）、`cargo t ace`；
- 全 6 仓冷编 + `man-install.py`（`core` / `full` / `ace-candidate`）+ `web-install.py`（`source` / `install` / `verify`）。

## 验收标准

| ID | owner_stage | 关闭条件 |
|---|---|---|
| AC-L2-DESIGN-FROZEN | work | `docs/design/77-autoui-compiler-ace-frontend-cutover.md` 落档并登记于 `docs/design/00-intro.md`。 |
| AC-AUTOUI-ZERO-LEGACY-FRONTEND | work | `auto-ui` 全仓对 `auto-lang-core`/`auto-ast`/`auto-lex`/`auto-parser-api` 零依赖，编译器测试全绿。 |
| AC-CORE-PHYSICAL-DELETION | review | 旧前端 crate 物理删除、安装包全通过、跨 7 仓冷编全绿、独立复审与归档完成。 |

## 执行步骤

- [x] T-00 · design · 撰写并冻结 `docs/design/77-autoui-compiler-ace-frontend-cutover.md`（并登记于 `docs/design/00-intro.md`）。
- [ ] T-01 · work · 将 `auto-ui-compiler`、`auto-lsp` 与 `auto-ui-tools` 全部迁移至 ACE 前端体系，并扩展 `ace-a2x-rust` Web 库发射承接 `shared_generation.rs`/`auto-web/api_gen.rs`。
- [ ] T-02 · work · 物理删除剩余 `crates/auto-generation-core/src/rust_backend/` 与 `crates/auto-lang-core`/`crates/auto-ast`/`crates/auto-lex`/`crates/auto-parser-api` 及旧 `crates/auto-lang` 冗余门面。
- [ ] T-03 · review/merge · 更新安装脚本与测试组配置，完成全 7 仓冷编、测试、`man-install`/`web-install` 终验并独立复审归档。

## 复审记录

- 2026-12-10：stage: drafting，L2 收官架构计划建档，依赖 `PLAN-1319`。
