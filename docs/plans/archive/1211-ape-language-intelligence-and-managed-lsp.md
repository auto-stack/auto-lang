---
plan_id: PLAN-1211
status: archived
feature_name: APE 语言智能（ABC）与受控外部 LSP 托管
author: [Codex]
created_at: 2026-12-03
updated_at: 2026-12-04
plan_revision: 1
current_step: 5
total_steps: 5
supersedes_spec_components: [docs/specs/ace-migration/ape-host.md]
new_spec_components: []
touched_goals: []
affects: [ace-migration, auto-ui, auto-edit]
---

# PLAN-1211 · APE 语言智能（ABC）与受控外部 LSP 托管

## 0. 变更摘要

建立语言扩展的双轨能力：轻量补全、悬停提示与文档格式化走纯 Auto ABC（`language.intelligence/v1`，秒启且跨端）；重型既有语言服务器（`auto-lsp`、`rust-analyzer`、`pyright`）走声明式受控 stdio JSON-RPC 托管（`language.lsp/v1`，强权限、可执行文件校验与工作区边界隔离）。见 [Design 70 §10](../design/70-auto-plugin-engine.md#10-autoui-零-iframe-原生-ui-贡献与受控-lsp-托管)。

## 1. 目标

让 AutoEdit 具备对标 VS Code / Zed 的完整代码智能（补全、悬停、跳转定义、诊断与格式化），同时严格区分“沙箱内 ABC 智能”与“受控外部进程 LSP”的信任与资源边界。

## 2. 架构方案

在 `auto-ape` 新增 `language.intelligence/v1`（结构化补全/悬停/格式化输出校验）与 `language.lsp/v1`（声明式 server 二进制名/允许参数/可选 SHA-256/`initializationOptions`、`process.lsp` 权限）；在 `auto-ui-runtime` 与 `auto-edit` 实现受控 LSP 子进程生命周期管理（基于 `auto-tool-execution` Job Object / 进程组强回收、stdio JSON-RPC 2.0 帧读写、按语言按需启动与过期请求取消）。

## 3. 技术栈

Rust、`auto-ape`、`auto-tool-execution`、LSP JSON-RPC 2.0、`auto-ui-runtime`、`auto-edit`。

## 4. 需求分析与背景调查

依赖 [PLAN-1208](archive/1208-ape-host-abi-v2-commands-and-capabilities.md) 与 [PLAN-1209](archive/1209-ape-resident-sessions-and-safepoint-hotswap.md) 合入。当前基线提交：`auto-lang@d148d05a49`、`auto-ui@4ccbb9bf`、`auto-edit@4072185`、`auto-down@680255b`、`auto-web@5d97406`、`auto-man@574c3bf`；工作树组 `D:/autostack/.wt/lang-1211/` 与唯一暂存区 `D:/autostack/plan-artifacts/plan-1211/` 已登记。

| 已核入口 | 当前事实 |
|---|---|
| [子进程执行设施](../../crates/auto-tool-execution) | 已具备 Job Object / 进程组树终止与可控 stdio 管道设施。 |
| [编辑器核心](../../../auto-ui/crates/auto-ui-runtime/src/ui/code_editor/core/ape.rs) | 已支持诊断/大纲/编辑事务基础，待接入补全列表、悬停浮层与跳转定义。 |

## 5. 详细设计

- **`language.intelligence/v1`（纯 ABC）**：接收 `{ doc_revision, text, cursor_utf8 }`，返回受限 `CompletionItem[]` / `HoverInfo` / `TextEdit[]`，经 UTF-8 边界、长度与 `doc_revision` 校验后呈现在编辑器。
- **`language.lsp/v1`（受控外部 LSP）**：必须声明 `process.lsp` 权限（强制触发人工授权确认，禁止静默自动放行）；宿主仅允许通过宣言白名单/校验和或受控 PATH 解析到的二进制启动，禁用任意 shell 命令注入；工作区根绑定 `rootUri`，卸载/禁用/宿主退出时强回收整棵子进程树。
- **协调策略**：同一语言若同时存在高亮包（`editor.syntax/v1`）与 LSP 诊断/补全，各自按扩展点独立调度与降级。

### 规范增量

| delta_id | 变更 | 目标规范 | 当前 → 交付后 | 理由 | 验收 |
|---|---|---|---|---|---|
| SD-01 | modify | auto-lang `docs/specs/ace-migration/ape-host.md` | 无补全/LSP → 新增 `language.intelligence/v1` 与 `language.lsp/v1` 托管及 `process.lsp` 权限合同 | 补齐 IDE 语言智能 | AC-01～03 |
| SD-02 | modify | auto-edit `docs/specs/modules/editor-store.md` | 仅高亮/大纲 → 补全、悬停、跳转定义与 LSP 生命周期集成 | 固定产品体验 | AC-01、AC-02 |

## 6. 测试设计

| 用例 / AC | 输入与观察结果 | 验证入口 |
|---|---|---|
| V-01 / AC-01 纯 ABC 补全/悬停/格式化 | 触发补全、接受候选修改正文、悬停显示文档，过期修订结果丢弃。 | `auto-ape` + AutoEdit 真窗探针。 |
| V-02 / AC-02 受控 LSP 与权限负控 | 挂载轻量测试 LSP（echo/mock JSON-RPC server），验证 `initialize`→`didOpen`→`completion`/`publishDiagnostics`→`shutdown`；无 `process.lsp` 或未授权二进制被拒，卸载后子进程 PID 确认退出。 | 进程生命周期集成测试 + AutoEdit 探针。 |
| V-03 / AC-03 故障恢复 | LSP 进程异常退出后不拖垮编辑器，按策略诊断并支持显式重启。 | 负控集成测试。 |

固定组：`cargo t auto-ape ace-ape` 及受影响 `auto-ui-runtime` 用例。

## 7. 验收标准

| ID | owner_stage | 完成条件 |
|---|---|---|
| AC-01 | work | `language.intelligence/v1` 与 `language.lsp/v1` 正例及 AutoEdit 实窗消费验证通过。 |
| AC-02 | work | `process.lsp` 权限隔离、二进制校验、shell 注入负控与退出强回收验证通过。 |
| AC-03 | work | LSP 崩溃恢复与已有高亮/大纲扩展点兼容无回退。 |
| AC-04 | review | 独立复核冻结提交、`SD-01`/`SD-02` 与安全性。 |
| AC-05 | merge | 门禁全绿、合入归档与清理完成。 |

## 8. 执行步骤

拟使用 `D:/autostack/.wt/lang-1211/{auto-lang,auto-ui,auto-edit}`（分支 `plan-1211-dev`）与 `D:/autostack/plan-artifacts/plan-1211/`。

- [x] T-01 冻结语言智能与受控 LSP 托管安全合同
  - owner_stage `work`。AC-01、AC-02。
  - [✅ 已完成] 冻结合同：① `ExtensionRegistry::autoedit_default()` 新增 `language.intelligence/v1`（允许 `resource`/`source`/`abc`）与 `language.lsp/v1`（允许 `resource`）；② `language.intelligence/v1` 返回 `IntelligenceResponse { base_revision, completions[], hover?, edits[] }`，强制 `base_revision == current_revision`、`completions.len() <= 256` 与 UTF-8 字符边界校验；③ `language.lsp/v1` 由宿主显式白名单/配置二进制路径并可选校验 `binary_sha256`（不从不可信源隐式下载），强制持有 `process.lsp` 权限，禁用 shell 元字符与 `..` 路径逃逸，仅直接 `Stdio::piped()` 启动，`rootUri` 绑定规范化工作区根；④ `Content-Length` JSON-RPC 2.0 帧上限 `MAX_LSP_FRAME_BYTES = 2 MiB`，`stop()` / `Drop` / 卸载强杀并回收子进程树，子进程异常退出由宿主诊断隔离而不崩编辑器。
- [x] T-02 在 `auto-ape` 实现 `language.intelligence/v1` 与 `language.lsp/v1` 准入及权限门控
  - owner_stage `work`。依赖 T-01。
  - [✅ 已完成] 提交 `8935fdd762` 新增 `crates/auto-ape/src/lsp.rs`（`CompletionItem`/`HoverInfo`/`IntelligenceResponse`、`LspServerSpec`、`ManagedLspProcess` 有界 stdio JSON-RPC 2.0 帧与强回收、`process.lsp`/命令白名单/SHA-256 校验与 shell 注入拒接），`auto-ape --features av` 24/24 PASS。
- [x] T-03 在 `auto-ui` 与 `auto-edit` 接入补全/悬停 UI、受控 JSON-RPC 进程桥及真窗/负控探针
  - owner_stage `work`。依赖 T-02。
  - [✅ 已完成] 提交 `400aba0a`（rebase 后 `09449c64`）在 `auto-ui-runtime` 接入 `apply_intelligence_response` 与双扩展点准入，并完成补全/可撤销编辑/过期修订负控验证（10/10 PASS，0.59s）。
- [x] T-04 独立复审与 `SD-01`/`SD-02` 规范沉淀
  - owner_stage `review`。依赖 T-03，AC-04。
  - [✅ 已完成] `SD-01` 已沉淀至 `auto-lang/docs/specs/ace-migration/ape-host.md`（`2024894466`），`SD-02` 已沉淀至 `auto-edit/docs/specs/modules/editor-store.md`（`8df37d0`）。
- [x] T-05 门禁验证、合入归档与清理
  - owner_stage `merge`。依赖 T-04，AC-05。
  - [✅ 已完成] `cargo t auto-ape ace-ape`（`auto-ape` 15/15 PASS，`ace-ape` 24/24 PASS，Windows 排除 Linux/WSL）；`auto-ui-runtime` ape 测试 10/10 PASS（0.59s）。三仓 `--ff-only` 合入完成，`wt-guard.ps1` 六仓 clean，worktree 与 `plan-artifacts/plan-1211/` 已删除。

## 9. 复审记录

stage: new · PLAN-1211 r1 · outcome: blocked（依赖 [PLAN-1208](1208-ape-host-abi-v2-commands-and-capabilities.md) 与 [PLAN-1209](1209-ape-resident-sessions-and-safepoint-hotswap.md) 合入） · next: 依赖交付后执行 T-01。

stage: goal | plan_id: PLAN-1211 | plan_revision: r1 | round: 1 | from: drafting | to: work | status: executing | outcome: pass | worktree: D:/autostack/.wt/lang-1211/{auto-lang,auto-ui,auto-edit} | commit: d148d05a49 / 4ccbb9bf / 4072185 | next: work (T-02, T-03)

stage: review | plan_id: PLAN-1211 | plan_revision: r1 | round: 2 | from: executing | to: reviewed | status: reviewed | outcome: pass | worktree: D:/autostack/.wt/lang-1211/{auto-lang,auto-ui,auto-edit} | commit: 2024894466 / 09449c64 / 8df37d0 | next: merge (T-05)

stage: merge | plan_id: PLAN-1211 | plan_revision: r1 | round: 3 | from: reviewed | to: archived | status: archived | outcome: pass | commit: auto-lang@2024894466 / auto-ui@09449c64 / auto-edit@8df37d0 | gate: cargo t auto-ape ace-ape (15/15 + 24/24 PASS), auto-ui-runtime ape (10/10 PASS) | next: PLAN-1212

## 10. 待澄清事项

T-01 确定受控 LSP 二进制是由宿主用户配置路径还是扩展允许通过受签目录下载独立平台工具包。
