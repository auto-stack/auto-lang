# Design 77：`auto-ui-compiler` 切 ACE 前端与旧前端体系物理清零架构

> 状态：**frozen (T-00, PLAN-1320)** · 日期：2026-12-10 · 承接：[Design 20](20-autoui-separation-architecture.md) · [Design 39](39-ac-incremental-syntax-and-language-platform.md) · [PLAN-1318](../plans/archive/1318-retire-rust-backend-and-vm-remnants.md) · [PLAN-1319](../plans/archive/1319-decouple-non-ui-repos-from-auto-lang-core.md) · 执行载体：[PLAN-1320](../plans/1320-autoui-ace-frontend-and-core-deletion.md)

---

## 1. 目标与边界

随着 PLAN-1318 退役旧 VM 与历史语料、PLAN-1319 将 `auto-os` / `auto-shell` / `auto-man` / `auto-web` 四个非 UI 仓库完全脱离 `auto-lang-core`，全栈仅余以 `auto-ui` 为核心的旧前端依赖面与 `auto-generation-core/src/rust_backend/`（~45k LOC）遗留转译器。本设计旨在：

1. 将 `auto-ui-dialect`、`auto-ui-compiler`、`auto-ui-runtime`、`auto-ui-tools`、`auto-lsp` 及剩余伴随 crate 彻底切换至 ACE 前端体系（`ace-core` / `ace-syntax-runtime` / `ace-source-query` / `ace-vue`），实现 `auto-ui` 全 workspace 对 `auto-lang-core` / `auto-ast` / `auto-lex` / `auto-parser-api` **零依赖**。
2. 扩展 `ace-a2x-rust` 支持 Axum / `a2r_std` / `serde_json::Value` / `async`/`.await` / `try`/`catch` / `db.at` / `image` 库发射并接管 `auto-generation-core/src/shared_generation.rs` 与 `auto-web/src/api_gen.rs`，随后整树物理删除 `crates/auto-generation-core/src/rust_backend/`。
3. 切断全部内外部遗留依赖后，**物理整树删除** `crates/auto-lang-core`、`crates/auto-ast`、`crates/auto-lex`、`crates/auto-parser-api`，并将旧 `crates/auto-lang` 收敛为零旧前端依赖的薄门面（或按需要精简），同步清理 `scripts/test-groups.toml`、`man-install.py` 与 `web-install.py`。

---

## 2. 全 8 仓现存旧前端依赖实测审计（2026-12-10 基线）

按 PLAN-1319 合入后的真实 `Cargo.toml` 与 Rust 源码扫描结果：

1. **`auto-lang` 内部及自身叶子依赖**：
   - `crates/auto-diagnostics` -> `auto-lex`（仅使用 `LexerError`、`Pos` 与 span 辅助类型）
   - `crates/auto-s2s` -> `auto-ast`（`resolver::ModuleResolver` 等少量接口）
   - `crates/auto-macros` -> `[dev-dependencies] auto-lang-core`（仅 3 个展开测试通过 `use auto_lang_core as auto_lang` 访问 `AutoError` / `Value` 族）
   - `crates/auto-playground` -> `auto-lang-core`（`ace_runner` / `ace_session` / `s2s` / `debugger`）
   - `crates/auto-generation-core` -> `auto-lang-core`（仅 `shared_generation.rs` 中调用 `crate::rust_backend::*`）
   - `crates/auto-lang` -> `auto-lang-core` / `auto-ast` / `auto-lex` / `auto-parser-api`（顶层兼容伞包）
2. **外部非 UI 仓零碎旧边缘**：
   - `auto-man`：`crates/{auto,auto-core,auto-man-runtime}/Cargo.toml` 残留 `auto-ast` + `auto-parser-api`（`resolver.rs`、`automan.rs` 中的 `CompilerSession`/`Scenario`）；`crates/auto-man/Cargo.toml` 残留 `auto-lang`
   - `auto-shell`：`ash-gui/ash-server/Cargo.toml` 仅引用 `auto-lang` 消费 `host_runtime::backend_abi`
3. **`auto-ui` 工作区（共 10 个 crate）**：
   - **Tier 1（轻量，~7 处）**：`shell-pack`（4 处 `host_runtime`）、`auto-cosmic/{demo,host-libcosmic}`（2 处 `set_ui_host_install_hook`）、`age-ace-session`（1 处陈旧 `vm` 引用/注释）
   - **Tier 2（宿主/驱动与外围工具，~546 处）**：
     - `auto-ui-runtime`（306 处：~242 处为已迁出的 `host_runtime` / `file_session` / `RunAce` / `set_ui_host_install_hook` / `state_file`；其余约 60 处涉及 `ast`、`Parser`、`session`）
     - `auto-ui-tools`（165 处：~85 处为 `api` / `config` / `host_runtime` / `AutoResult` / `a2r_std` / `os_paths`；其余涉及 `ast` / `Parser` / `session` / `database`）
     - `autographics-auto-driver`（19 处）、`autographics-node2d-pilot`（76 处 `auto_parser_api::ast` + `parser` + `use_scanner`）
   - **Tier 3（重度前端核心，~1,791 处）**：
     - `auto-ui-dialect`（205 处：`session`、`DomainParseContext`、`DomainDialect`、`DomainStmt`、`token`、`ast`、`error`）
     - `auto-ui-compiler`（1,498 处，分布在 45 个文件：`ast::Expr` 826 / `ast::Type` 142 / `ast::Stmt` 106 / `ast::Arg` 51 / `ast::Key` 16 / `ast::StoreKind` 15，其余为 `session` / `Parser` / `use_scanner` / `os_paths` / `a2r_std` / `host_runtime`）
     - `auto-lsp`（88 处，分布在 11 个文件：`auto_ast::ast` 27、`Parser` 14、`database` 10、`symbols`/`scope`/`indexer`/`resolver`/`types`/`infer`/`token`）

---

## 3. 核心架构决策

### 决策 1：UI 前端切换采用方案 1A（ACE CST/AST 投影 + UI 领域自持 UI IR）

- **方案定义**：废弃 `auto_lang_core::Parser` + `auto-parser-api`（`DomainDialect` / `DomainParseContext`）+ `auto-lex`，由 **`ace-syntax-runtime` + `ace-core::source::cst`（或扩展 UI 领域句法投影器）** 直接将 `.at` / `.ui` 源码解析为 `auto-ui-dialect` 自持的 UI AST（`UiCode` / `UiStmt`：`widget`/`model`/`msg`/`view`/`design`/`style`/`theme`/`store`/`routes`）与自持的 UI 表达式/语句/类型 IR 模块（`auto_ui_dialect::ir::{Code, Stmt, Expr, Type, Arg, Key, StoreKind, ...}`）。
- **选用理由**：
  1. `auto-ui-compiler` 的四个后端（`vue` / `rust` / `jet` / `ark`）与 `aura/` 分析器合计持有近 **1,500 处** 对 `Expr` / `Type` / `Stmt` / `Arg` 的深度模式匹配。通过将 UI-domain IR 契约收归 `auto-ui-dialect::ir` 并由 ACE CST 投影驱动填充，可在**零修改生成器语义**的前提下 100% 物理删除 `auto-lang-core` / `auto-ast` / `auto-lex` / `auto-parser-api`；
  2. 原 `auto run --render vue` 的 ACE Vue 产品车道（`auto_ui_runtime::ui::ace_vue_script::generate_sfc_with_lane_product`、`AUTO_UI_ACE_VUE=1`）保持完整不变，并与新版 ACE UI 前端共享同一底层词法/CST 源坐标与诊断模型；
  3. 避免将 UI 专属语法糖（JSX/view 块、`#{prop}` 绑定、Tailwind class、`$store`、`on Click` 等）硬塞进核心语言 HIR，维护“通用语言核 (`ace-core`) ← UI 方言前端 (`auto-ui-dialect`) ← UI 生成器 (`auto-ui-compiler`)”的单向清晰分层。

### 决策 2：`auto-lsp` 切换至 ACE `source` 与 `ace-source-query`

- `auto-lsp`（`backend.rs`、`completion.rs`、`diagnostics.rs`、`goto_def.rs`、`hover_info.rs`、`semantic_tokens.rs`、`inlay_hints.rs`、`signature_help.rs`、`stdlib_index.rs`、`workspace.rs`）全面迁至 `ace-core::source::{cst, item_tree, resolve, typecheck}`、`ace-source-query`（增量单元与符号查询）与 `auto-ui-dialect`（UI widget/model/msg/style 符号与诊断），彻底移除对旧 `database` / `indexer` / `symbols` / `scope` / `infer` 的引用。

### 决策 3：Web Rust 库发射切换至 `ace-a2x-rust` 扩展并物理删除 `rust_backend/`

- 检查确认 `crates/auto-generation-core/src/rust_backend/`（28 个文件、~45k LOC）在全工作区**仅有 2 个产品调用点**，均位于 `crates/auto-generation-core/src/shared_generation.rs`（服务于 `auto-web/src/api_gen.rs` 等代码生成器）：
  - `transpile_handler_body_source_with_proofs`
  - `transpile_module_with_proofs`
- 在 `ace-a2x-rust` 中新增（或扩展）受控库模式发射入口，覆盖 `api.at` handler 体与辅助模块所需子集：Axum extractor/response 签名、`a2r_std` 类型/方法重写、`serde_json::Value` 构造与字段读取、`async`/`.await`、`try`/`catch` 错误传播、`db.at` 与 `image` stdlib 参考证明（`ReferenceProof`）。
- 切换 `shared_generation.rs` 接入该 ACE Rust 库发射入口，以 `auto-web` 全套生成/运行测试（`http_generation`、`http_runtime`、`db_import_context`、`member_delivery`）及 `auto-generation-core` 测试全绿为验收门槛，随即**物理删除** `crates/auto-generation-core/src/rust_backend/`。

### 决策 4：中立基础设施前置下沉（打破删除环路）

为使 `auto-diagnostics`、`auto-s2s`、`auto-playground`、`auto-man` 与 `auto-ui` 在旧前端删码前先行脱钩，在 Wave 1 先完成两项无环抽取：
- `crates/auto-diagnostics` 自主持有 `LexerError` 与 `Pos`（解除 `auto-diagnostics -> auto-lex` 边；过渡期由 `auto-lex` 重导出保持同源类型身份）；
- `crates/auto-host-runtime` 补齐 `resolver`（`ModulePath` / `FilesystemResolver` / `resolve_module_path` / `store_name_snake` / `STORE_EXTRA_FILES`）、`session`（`CompilerSession` / `Scenario` 等纯配置数据）与 `use_scanner`（文本级 `UseStatement` 扫描与 `strip_line_block_comments`）。

---

## 4. 关键数据结构与模块映射表

| 旧前端符号 / 模块 | 新归属（零旧前端依赖） | 适用范围 |
|---|---|---|
| `auto_lex::{LexerError, Pos}` | `auto_diagnostics::{LexerError, Pos}` | 全仓错误与源码位置 |
| `auto_ast::resolver::*`, `resolve_module_path`, `store_name_snake` | `auto_host_runtime::resolver::*` | `auto-s2s`, `auto-man`, `auto-ui-*` |
| `auto_parser_api::session::{CompilerSession, Scenario}` | `auto_host_runtime::session::*` | `auto-man`, `auto-ui-dialect`, `auto-ui-compiler`, `auto-ui-runtime` |
| `auto_lang_core::{use_scanner, strip_line_block_comments}` | `auto_host_runtime::use_scanner::*` | `auto-ui-compiler`, `autographics-*` |
| `auto_lang_core::{Parser, ast::{Code, Stmt, Expr, Type, Arg, Key, StoreKind}}` | `ace_core::source::cst` + `auto_ui_dialect::ir::*` | `auto-ui-dialect`, `auto-ui-compiler`, `auto-ui-runtime`, `auto-ui-tools`, `autographics-*` |
| `auto_lang_core::{database, indexer, symbols, scope, infer}` | `ace_core::source::{cst, item_tree, resolve, typecheck}` + `ace_source_query` + `auto_ui_dialect` | `auto-lsp` |
| `auto_generation_core::rust_backend::*` | `ace_a2x_rust`（Web/Lib 库模式发射） + `ace_core::source` | `auto-generation-core::shared_generation`, `auto-web::api_gen` |

---

## 5. 五波次实施顺序与 Parity 验证门

1. **Wave 1 — 中立底座与叶子消费者脱钩**：
   - `auto-diagnostics` 去 `auto-lex`；`auto-host-runtime` 补 `resolver` / `session` / `use_scanner`；
   - `auto-playground`、`auto-macros`（dev-dep）、`auto-shell/ash-gui/ash-server`、`auto-man`（`crates/{auto,auto-core,auto-man-runtime,auto-man}`）、`auto-ui` Tier 1（`shell-pack` / `auto-cosmic` / `age-ace-session`）全部切断对 `auto-lang-core` / `auto-ast` / `auto-lex` / `auto-parser-api` / 旧 `auto-lang` 的直接依赖。
2. **Wave 2 — UI 方言前端与 `auto-ui` 编译/运行/工具切换**：
   - 建立 `auto_ui_dialect::ir` 与 ACE CST 投影解析器（取代 `auto-parser-api` / `auto_lang_core::Parser`）；
   - 迁移 `auto-ui-dialect`、`auto-ui-compiler`、`auto-ui-runtime`、`auto-ui-tools`、`autographics-auto-driver`、`autographics-node2d-pilot`；
   - **Parity 门**：`auto-ui-compiler` 全部 1,195+ 用例、`auto-ui-dialect` 回归组、`auto-ui-tools`（含 `plan980_*` / `plan1073_*`）及 `auto-ui-runtime` 全绿；`examples/ui/*` Vue/Rust/Jet/Ark 生成输出逐一验证无退化。
3. **Wave 3 — `auto-lsp` 切换 ACE**：
   - 将 `auto-lsp` 11 个源码文件迁至 `ace-core` + `ace-source-query` + `auto-ui-dialect`；
   - **验证门**：`cargo test -p auto-lsp` 全绿，`auto-ui` workspace 彻底归零 `auto-lang-core` / `auto-ast` / `auto-lex` / `auto-parser-api` 依赖。
4. **Wave 4 — `ace-a2x-rust` 承接 Web 库发射与删除 `rust_backend/`**：
   - 扩展 `ace-a2x-rust` 库发射并用 `shared_generation.rs` 切换；
   - 运行 `auto-generation-core`、`auto-web`（`lib`、`http_generation`、`http_runtime`、`db_import_context`、`member_delivery`）及 `auto-man`、`auto-ui-tools` 验证通过后，物理删除 `crates/auto-generation-core/src/rust_backend/` 并从 `auto-generation-core/Cargo.toml` 移除 `auto-lang-core`。
5. **Wave 5 — 物理删除旧前端体系与跨 7 仓终验**：
   - 切换 `auto-s2s` 到 `auto_host_runtime::resolver` 并去 `auto-ast`；
   - 物理删除 `crates/auto-lang-core`、`crates/auto-ast`、`crates/auto-lex`、`crates/auto-parser-api`，精简 `crates/auto-lang` 为零旧前端依赖薄门面，清理 `scripts/test-groups.toml` 与 root `Cargo.toml`；
   - 清理非工作区历史 fixture/示例对已删包的无效路径或按 `man-install.py` / `web-install.py` 交付边界更新打包脚本；
   - 执行全 7 仓冷编、测试、`man-install.py`（`core` / `full` / `ace-candidate`）与 `web-install.py` 终验，独立复审后归档。
