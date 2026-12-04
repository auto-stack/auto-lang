---
plan_id: PLAN-1227
status: executing
feature_name: APE 产品级最后一公里闭环（真 HTTPS、真 WASM 浏览器、真窗市场/UI 面板与 live dev --watch）
author: [Codex]
created_at: 2026-12-04
updated_at: 2026-12-04
plan_revision: 1
current_step: 1
total_steps: 5
supersedes_spec_components: [docs/specs/ace-migration/ape-host.md, docs/specs/modules/editor-store.md]
new_spec_components: []
touched_goals: []
affects: [ace-migration, auto-ui, auto-edit, auto-man]
---

# PLAN-1227 · APE 产品级最后一公里闭环

## 0. 变更摘要

收口 PLAN-1207 ～ PLAN-1214 之后剩下的 4 项产品级“最后一公里”实窗与真实传输接线：① `auto-ape` 接入真实 `ureq` + `rustls` HTTPS/TLS 传输并与 `TUF-lite` 防降级索引及 `.apepkg` 下载串联；② `auto-man` `auto ape dev --watch` 实现基于 `notify` 的防抖增量热重载守护；③ `auto-ui-tools` `editorBridge.ts` 接入 `auto_ape_wasm.wasm` + Web Worker + `WebCrypto Ed25519` 并在真实 Chromium Playwright 跑通实包端到端；④ `auto-lang-core`（native 9925/9926）+ `auto-ui-runtime` + `auto-edit`（`editor_store.at` / `app.at`）落地 AutoEdit 桌面真窗内插件侧载、UI 面板挂载、权限审批、启用停用与 `[DEV]` 实时热重载监控。

## 1. 目标

让终端用户与插件开发者直接在真实桌面 AutoEdit 窗口、真实 Chromium 浏览器与真实 HTTPS 源上开箱即用完整的 APE 生态，而非停留在单测与 ViewModel 层。

## 2. 架构方案

1. **真实 HTTPS/TLS 传输（`auto-ape`）**：复用 `auto-lang/Cargo.lock` 已有 `ureq 2.12.1` + `rustls 0.23.46` + `webpki-roots 0.26.11`，保持 0 重定向、5s 超时、`Content-Length` 与字节上限，串联 `fetch_and_verify_tuf_catalog_with_roots` / `install_from_tuf_source_with_roots`。
2. **后台文件监听（`auto-man`）**：`auto ape dev --watch` 通过 `notify::recommended_watcher` 防抖监听 `pac.at` / `plugin.at` / `payload/` 并实时刷新 `<sandbox>/dev-sandbox/state.json`。
3. **浏览器真实 `.wasm` 执行（`auto-ui-tools` + `auto-ape-wasm`）**：`editorBridge.ts` 支持 `wasmUrl` 与 `entry.signature`/`entry.pubkey`，在 Web Worker 实例化真实 `auto_ape_wasm.wasm` 并保留 `PLAN-1201` 向后兼容。
4. **AutoEdit 真窗 UI（`auto-lang-core` + `auto-ui-runtime` + `auto-edit`）**：新增 native `code_editor_ape_state`（9925）与 `code_editor_ape_action`（9926），在 AutoEdit 左侧边栏根视图渲染 `PLUGINS (APE)` 面板（挂载 `ui.panel/v1`、增权审批、启停切换、`[DEV]` 实时监控）。

### 规范增量

| delta_id | 变更 | 目标规范 | 当前 → 交付后 | 理由 | 验收 |
|---|---|---|---|---|---|
| SD-01 | modify | auto-lang `docs/specs/ace-migration/ape-host.md` | 仅本地/回环 HTTP → 补齐 `ureq/rustls` HTTPS、浏览器实包 WASM 与 `dev --watch` 合同 | 形成端到端产品闭环 | AC-01～03 |
| SD-02 | modify | auto-edit `docs/specs/modules/editor-store.md` | 仅 ViewModel → 落地 `PLUGINS (APE)` 实窗 UI 与 `9925/9926` 交互契约 | 真窗可点可测 | AC-04 |

## 3. 验收标准

| ID | owner_stage | 完成条件 |
|---|---|---|
| AC-01 | work | 真实 `rustls` HTTPS 回环完成 TUF-lite 验签+安装，未知 CA / 降级 / 302 均被拒绝。 |
| AC-02 | work | `auto ape dev --watch` 实时监听改盘热重载与错码保旧恢复通过。 |
| AC-03 | work | 真实 Chromium Playwright 加载 `auto_ape_wasm.wasm` 完成 Ed25519 验签、高亮染色与死循环 Worker 硬超时兜底。 |
| AC-04 | work | AutoEdit 桌面真窗 MCP E2E 完成 `.apepkg` 侧载、`ui.panel/v1` 呈现、增权审批、禁用回收与 `--watch` `[DEV]` 实时刷新。 |
| AC-05 | merge | 全门禁（`cargo t auto-ape ace-ape`、跨仓单测、Playwright、桌面真窗）通过，规范沉淀、快进合入、守卫清理与归档完成。 |

## 4. 执行步骤

拟使用 `D:/autostack/.wt/lang-1227/{auto-lang,auto-ui,auto-edit,auto-man,auto-down,auto-web}`（`plan-1227-dev`）与 `D:/autostack/plan-artifacts/plan-1227/`。

- [x] T-01 冻结 4 项最后一公里接口与工作树/暂存区初始化
  - owner_stage `work`。AC-01～04。
  - [✅ 已完成] 冻结合同：① `auto-ape` 复用锁文件已有 `ureq` + `rustls` + `webpki-roots`（不引入未审计新 crate）；② `auto ape dev --watch` 默认防抖 150ms 并支持 `--max-reloads`；③ `editorBridge.ts` 仅在 `wasmUrl` 非空时启用 WASM Worker 执行 `abc`，`wasmUrl` 为空时保持 `PLAN-1201` 兼容拒绝；④ `auto-lang-core` 新增 native `9925`（`code_editor_ape_state`）与 `9926`（`code_editor_ape_action`），AutoEdit `app.at` 在左栏根视图渲染 `PLUGINS (APE)` 区块。
- [ ] T-02 实现真实 HTTPS/TLS 传输（`auto-ape`）与 `auto ape dev --watch`（`auto-man`）
  - owner_stage `work`。依赖 T-01，AC-01、AC-02。
- [ ] T-03 实现浏览器 `auto_ape_wasm.wasm` + Web Worker + Ed25519 真实 Chromium Playwright E2E
  - owner_stage `work`。依赖 T-01，AC-03。
- [ ] T-04 实现 AutoEdit 真窗市场、UI 面板、权限审批与 `--watch` 实时热重载 MCP E2E
  - owner_stage `work`。依赖 T-02、T-03，AC-04。
- [ ] T-05 规范沉淀（`SD-01`/`SD-02`）、全门禁、快进合入、守卫清理与归档
  - owner_stage `merge`。依赖 T-04，AC-05。

## 5. 复审记录

stage: goal | plan_id: PLAN-1227 | plan_revision: r1 | round: 1 | from: drafting | to: work | status: executing | outcome: pass | worktree: D:/autostack/.wt/lang-1227/ | next: work (T-02)
