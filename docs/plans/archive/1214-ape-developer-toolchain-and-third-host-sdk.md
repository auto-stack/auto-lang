---
plan_id: PLAN-1214
status: archived
feature_name: APE 开发者工具链（auto ape dev）与多宿主通用 SDK
author: [Codex]
created_at: 2026-12-03
updated_at: 2026-12-04
plan_revision: 1
current_step: 5
total_steps: 5
supersedes_spec_components: [docs/specs/ace-migration/ape-host.md]
new_spec_components: []
touched_goals: []
affects: [ace-migration, auto-ui, auto-man, auto-down]
---

# PLAN-1214 · APE 开发者工具链（auto ape dev）与多宿主通用 SDK

## 0. 变更摘要

打通第三方插件作者从“建项目 → 实时开发调试 → 契约测试 → 签名发布”的完整开发者闭环（`auto ape init` / `dev` / `test` / `pack` / `sign` / `publish`），并将迄今在 `auto-ape`、`auto-ui`、`auto-edit`、`auto-down` 积累的宿主接入逻辑抽离为轻量通用 `ape-host-sdk`，在第三个宿主完成端到端复用验证。见 [Design 70 §11](../design/70-auto-plugin-engine.md#11-跨端-wasmworker-同构tuf-lite-市场与开发者闭环)。

## 1. 目标

让任意 Auto 开发者在 1 分钟内通过 CLI 初始化插件工程、边写 `.at` 边在运行中的 AutoEdit/Browser 窗口看到安全点毫秒级热重载、一键运行权限/预算/金样契约测试并产出已签名 `.apepkg`，同时让任何新宿主（如 `auto-man`、`auto-web` 或第三应用）以极小样板接入 APE。

## 2. 架构方案

1. **CLI 开发者闭环（`auto-man` + `auto-ape`）**：把 `auto-ape` 开发期命令统一接进 `auto ape <subcmd>`：`init`（语法/大纲/命令/UI 面板/LSP 五类脚手架）、`dev`（监听源码变更 → 增量编译 ABC/校验资源 → 触发运行中宿主的 `PLAN-1209` 安全点热重载）、`test`（自动注入权限负控/预算极限/UTF-8 金样断言）、`publish`（生成 TUF-lite 目录索引条目与 `.apepkg`）。
2. **通用宿主 SDK（`crates/auto-ape-host` 或 `auto-ape::host_sdk`）**：统一封装 `ExtensionRegistry`、目录轮询/热更、故障隔离与常用指标导出，在第三宿主（如 `auto-down` 扩展点升级或 `auto-man` 扩展工具链）完成接入验证。

## 3. 技术栈

Rust、`auto-ape`、`auto-man`、`auto-ui`、`auto-down`、文件监听、`.apepkg`、`TUF-lite`。

## 4. 需求分析与背景调查

依赖 [PLAN-1209](1209-ape-resident-sessions-and-safepoint-hotswap.md) 与 [PLAN-1213](1213-ape-multi-source-marketplace-and-host-ui.md) 合入。基线参考：`auto-lang@73e9777fdb`、`auto-ui@929bf947`、`auto-down@680255b`、`auto-man@574c3bf`。

| 已核入口 | 当前事实 |
|---|---|
| [APE 管理 CLI](../../crates/auto-ape/src/main.rs) | 仅提供底层仓库操作（`pack`/`sign`/`install`/`remote-*`），尚无脚手架、`dev` 热重载闭环与 `test` 套件。 |
| [AutoMan 主入口](../../../auto-man) | 统一 `auto` CLI 入口尚未集成 `auto ape` 子命令族。 |

## 5. 详细设计

- **`auto ape init <template>`**：生成标准 `pac.at`、`plugin.at`、源码/UI/规则样例与契约测试样例；新工程开箱即过 `auto ape test`。
- **`auto ape dev`**：绑定本地开发会话根目录与运行中宿主；源码修改经 ACE 快速编译后直接投递至开发模式沙箱（带显著 `[DEV]` 标识，不污染正式已签名信任根），并通过安全点热重载即时生效。
- **`auto ape test`**：自动执行声明校验、未声明权限越权负控、死循环燃料/硬超时负控及多字节 UTF-8/CRLF 金样检查。
- **通用宿主 SDK**：提炼零 UI 框架耦合的宿主trait与事务状态机，验证第三宿主仅需声明扩展点描述符与适配器即可获得完整安全/更新/监控能力。

### 规范增量

| delta_id | 变更 | 目标规范 | 当前 → 交付后 | 理由 | 验收 |
|---|---|---|---|---|---|
| SD-01 | modify | auto-lang `docs/specs/ace-migration/ape-host.md` | 仅运行时规范 → 补全开发者工具链合同（`init/dev/test/publish`）与通用宿主 SDK 边界 | 形成完整生态闭环 | AC-01～03 |

## 6. 测试设计

| 用例 / AC | 输入与观察结果 | 验证入口 |
|---|---|---|
| V-01 / AC-01 `init` → `test` → `pack` → `publish` 端到端 | 用 `auto ape init` 生成命令+UI 插件工程，运行 `auto ape test` 全过，打包签名并发布至本地目录，被宿主成功安装。 | CLI 端到端集成测试。 |
| V-02 / AC-02 `auto ape dev` 实时热重载 | 修改示例插件逻辑保存，运行中宿主在安全点切换新行为且无进程重启；引入语法错误时保留旧版并打印诊断，修复后恢复。 | `auto ape dev` + 宿主会话探针。 |
| V-03 / AC-03 第三宿主 SDK 复用 | 第三宿主接入通用宿主 SDK，独立完成安装、调用、更新与撤销隔离验证，不影响 AutoEdit/AutoDown。 | 跨仓集成测试。 |

固定组：`cargo t auto-ape ace-ape` 及受影响 `auto-man` 用例。

## 7. 验收标准

| ID | owner_stage | 完成条件 |
|---|---|---|
| AC-01 | work | `auto ape init/test/pack/sign/publish` 端到端工作流验证通过。 |
| AC-02 | work | `auto ape dev` 增量编译、安全点热重载与错码保旧诊断验证通过。 |
| AC-03 | work | 通用宿主 SDK 抽离并在第三宿主验证复用，既有宿主零回退。 |
| AC-04 | review | 独立复核冻结提交、`SD-01` 与开发者体验闭环。 |
| AC-05 | merge | 门禁全绿、合入归档与清理完成。 |

## 8. 执行步骤

拟使用 `D:/autostack/.wt/lang-1214/{auto-lang,auto-ui,auto-man,auto-down}`（分支 `plan-1214-dev`）与 `D:/autostack/plan-artifacts/plan-1214/`。

- [x] T-01 冻结 `auto ape` CLI 协议、开发态 `[DEV]` 信任隔离与宿主 SDK 接口
  - owner_stage `work`。AC-01～03。
  - [✅ 已完成] 冻结：① 第三宿主采用 `auto-man`（`ExtensionRegistry::automan_default()` 注册 `"automan"` 与 `"tool.command/v1"`，接入 `auto ape` CLI）；② `crates/auto-ape/src/host_sdk.rs` 抽离零 UI 耦合的 `ApeHostSdk`（安装/更新/增权审批/撤权/卸载/侧载/指标）；③ `crates/auto-ape/src/dev.rs` 提供 `init`/`test`/`dev`/`publish`，其中 `dev` 运行于独立 `<sandbox_root>/dev-sandbox/`（带 `[DEV]` 标识，绝不触碰正式 `trust.json`）。
- [x] T-02 实现 `auto ape init`/`test`/`publish` 与通用宿主 SDK 抽离
  - owner_stage `work`。依赖 T-01。
  - [✅ 已完成] 新增 `crates/auto-ape/src/host_sdk.rs`（`ApeHostSdk`、`ExtensionRegistry::automan_default()`、`TOOL_COMMAND_POINT`）与 `crates/auto-ape/src/dev.rs`（`init_plugin_project`、`test_plugin_project`、`dev_reload_once`、`publish_plugin_to_tuf_catalog`），`auto-ape --features av` 27/27 通过（0 警告）。
- [x] T-03 实现 `auto ape dev` 安全点热重载闭环并完成第三宿主接入验证
  - owner_stage `work`。依赖 T-02。
  - [✅ 已完成] 在 `auto-man/crates/auto` 新增 `cmd_ape.rs` 并接入 `auto ape <init|test|dev|publish|host-install|host-list>`，`cmd_ape_cli_parse_and_automan_host_sdk_roundtrip` 通过。
- [x] T-04 独立复审与 `SD-01` 规范沉淀
  - owner_stage `review`。依赖 T-03，AC-04。
  - [✅ 已完成] 已将 `SD-01` 沉淀至 `auto-lang/docs/specs/ace-migration/ape-host.md`。
- [x] T-05 门禁验证、合入归档与清理
  - owner_stage `merge`。依赖 T-04，AC-05。
  - [✅ 已完成] `cargo t auto-ape ace-ape` 全绿（`auto-ape` PASS + `ace-ape` PASS）；`--ff-only` 合入 `auto-lang@3a1502578a`、`auto-man@dc6edc4`；6 个 worktree 均通过 `wt-guard.ps1`（`clean`）并已移除，`D:/autostack/plan-artifacts/plan-1214/` 已整目录删除并刷新 `.retention/policy.json`。

## 9. 复审记录

stage: new · PLAN-1214 r1 · outcome: blocked（依赖 [PLAN-1209](archive/1209-ape-resident-sessions-and-safepoint-hotswap.md) 与 [PLAN-1213](archive/1213-ape-multi-source-marketplace-and-host-ui.md) 合入） · next: 依赖交付后执行 T-01。

stage: goal | plan_id: PLAN-1214 | plan_revision: r1 | round: 1 | from: drafting | to: work | status: executing | outcome: pass | worktree: D:/autostack/.wt/lang-1214/{auto-lang,auto-man,auto-down} | next: work (T-02, T-03)

stage: merge | plan_id: PLAN-1214 | plan_revision: r1 | round: 2 | from: review | to: archived | status: archived | outcome: pass | gates: auto-ape(27/27), auto-man-cmd_ape(1/1), cargo t auto-ape ace-ape(PASS/PASS) | commit: auto-lang@3a1502578a / auto-man@dc6edc4 | next: none (APE Wave II-V complete)

## 10. 待澄清事项

T-01 已裁定：第三宿主优先选择 `auto-man` 插件化工具命令扩展（`tool.command/v1` + `auto ape` CLI 集成）。
