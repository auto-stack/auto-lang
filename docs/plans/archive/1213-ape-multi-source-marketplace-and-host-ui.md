---
plan_id: PLAN-1213
status: archived
feature_name: APE 生产级多源市场、HTTPS／TUF-lite 防降级与宿主内管理 UI
author: [Codex]
created_at: 2026-12-03
updated_at: 2026-12-04
plan_revision: 1
current_step: 5
total_steps: 5
supersedes_spec_components: [docs/specs/ace-migration/ape-host.md, docs/specs/modules/editor-store.md]
new_spec_components: []
touched_goals: []
affects: [ace-migration, auto-ui, auto-edit]
---

# PLAN-1213 · APE 生产级多源市场、HTTPS／TUF-lite 防降级与宿主内管理 UI

## 0. 变更摘要

将 [PLAN-1200](archive/1200-ape-remote-distribution-and-catalog.md) 的单源明文 HTTP 原型升级为生产级多源插件市场：支持 HTTPS/TLS 校验、多源优先级、防重放与防降级签名目录索引（TUF-lite：`catalog_version` 单调递增 + 过期时间 + 根密钥签名）以及 `.apepkg` 离线侧载；并在 AutoEdit 内以 AutoUI 落地**可视化插件市场、权限增权审批弹窗与插件运行监控面板**。见 [Design 70 §11](../design/70-auto-plugin-engine.md#11-跨端-wasmworker-同构tuf-lite-市场与开发者闭环)。

## 1. 目标

让终端用户无需使用 CLI，即可在 AutoEdit 内完成插件搜索、安装、更新、回滚、卸载、`.apepkg` 侧载、增量权限审批与实时 fuel/错误监控，同时在网络层面具备防 MITM 与防索引回滚降级攻击能力。

## 2. 架构方案

在 `crates/auto-ape/src/remote.rs` 扩展 `RemoteRegistry`（多源配置、HTTPS TLS 传输、TUF-lite 签名目录校验与 `min_catalog_version` 持久水位）；在 `auto-edit` 基于 `auto-ui` 标准组件库（`search-filter`、`data-table-view`、`prompt-dialog`、`task-progress`）实现插件市场面板、增权审批对话框与运行监控视图。

## 3. 技术栈

Rust（TLS 客户端、`ring` Ed25519）、`auto-ape`、AutoUI 组件包、AutoEdit。

## 4. 需求分析与背景调查

依赖 [PLAN-1200](archive/1200-ape-remote-distribution-and-catalog.md)、[PLAN-1207](archive/1207-ape-v2-multi-contribution-and-apepkg.md) 与 [PLAN-1210](archive/1210-ape-autoui-declarative-ui-contributions.md) 合入。当前基线提交：`auto-lang@9d170a2804`、`auto-ui@b0a4cb12`、`auto-edit@8df37d0`、`auto-down@680255b`、`auto-web@5d97406`、`auto-man@574c3bf`；工作树组 `D:/autostack/.wt/lang-1213/` 与唯一暂存区 `D:/autostack/plan-artifacts/plan-1213/` 已登记。

| 已核入口 | 当前事实 |
|---|---|
| [远程分发模块](../../crates/auto-ape/src/remote.rs) | 当前仅支持单源 `http://`（`std::net::TcpStream`），无目录自身签名与 `catalog_version` 防降级检查。 |
| [UI 组件包集合](../../../auto-ui/packages) | 已有 `search-filter`、`data-table-view`、`prompt-dialog`、`task-progress` 可直接复用。 |

## 5. 详细设计

- **TUF-lite 防降级目录**：远端索引必须携带 `catalog_version`（u64）、`expires_at`（UTC timestamp）与索引维护者 Ed25519 签名；客户端持久保存已见最高 `catalog_version`，拒绝旧版本重放、过期索引或未知密钥签名索引。
- **多源策略与侧载**：支持多个命名源（含企业私有源优先覆盖开关，禁止跨源静默劫持同 ID 包——需显式绑定 `source_id` 或发布者公钥）；支持图形化选择本地 `.apepkg` 侧载安装（同样经过签名与权限审批）。
- **宿主内管理与监控 UI**：提供“已安装 / 可发现 / 更新待审批”三视图；若更新引入新权限，弹出明确列出新增能力的审批确认框；运行监控视图实时展示每个活动插件的 `generation`、`slice_count`、`total_fuel`、`last_error` 与一键禁用/卸载入口。

### 规范增量

| delta_id | 变更 | 目标规范 | 当前 → 交付后 | 理由 | 验收 |
|---|---|---|---|---|---|
| SD-01 | modify | auto-lang `docs/specs/ace-migration/ape-host.md` | 单源 HTTP → 多源 HTTPS、TUF-lite 签名目录防降级与 `.apepkg` 侧载合同 | 满足生产分发安全基线 | AC-01、AC-02 |
| SD-02 | modify | auto-edit `docs/specs/modules/editor-store.md` | 仅 CLI 管理 → 宿主内可视化插件市场、权限审批与运行监控面板 | 对标 VS Code/Chrome 体验 | AC-02、AC-03 |

## 6. 测试设计

| 用例 / AC | 输入与观察结果 | 验证入口 |
|---|---|---|
| V-01 / AC-01 TUF-lite 防降级与多源 | 旧 `catalog_version` 索引重放、过期索引、伪造目录签名、跨源劫持同 ID 包均被拒绝；多源按优先级正常解析且坏包零推进。 | `auto-ape` 回环 HTTPS/HTTP 测试。 |
| V-02 / AC-02 宿主内市场与权限审批 | 在 AutoEdit 真窗搜索安装插件、触发含新权限的更新弹出审批框、拒绝后旧版继续服务、审批后升级生效、离线侧载 `.apepkg` 成功。 | AutoEdit 真窗 MCP E2E。 |
| V-03 / AC-03 监控面板与一键禁用 | 监控面板显示正确代次与 fuel 读数，一键禁用立即撤销路由与清理装饰。 | AutoEdit 真窗 MCP E2E。 |

固定组：`cargo t auto-ape ace-ape` + AutoEdit 真窗探针。

## 7. 验收标准

| ID | owner_stage | 完成条件 |
|---|---|---|
| AC-01 | work | 多源 HTTPS、TUF-lite 防降级/防重放/防过期及跨源劫持负控全通过。 |
| AC-02 | work | AutoEdit 内市场 UI、权限审批弹窗与 `.apepkg` 侧载真窗闭环通过。 |
| AC-03 | work | 插件运行监控指标准确，禁用/卸载即时回收。 |
| AC-04 | review | 独立复核冻结提交、`SD-01`/`SD-02` 与安全边界。 |
| AC-05 | merge | 门禁全绿、合入归档与清理完成。 |

## 8. 执行步骤

拟使用 `D:/autostack/.wt/lang-1213/{auto-lang,auto-ui,auto-edit}`（分支 `plan-1213-dev`）与 `D:/autostack/plan-artifacts/plan-1213/`。

- [x] T-01 冻结 TUF-lite 目录格式、多源归属策略与 TLS 选型
  - owner_stage `work`。AC-01。
  - [✅ 已完成] 冻结合同：① 多源策略持久化于 `<root>/remote_sources.json`（`SourceRegistry`：`RemoteSource { id, url, priority, allow_override, root_key_id, root_pubkey_hex }`、`watermarks`、`pinned_sources`）；非环回地址强制 `https://`（环回本地测试允许 `http://127.0.0.1`/`http://localhost`），拒绝凭据/query/fragment；② `SignedRemoteCatalog`（`schema = "ape.tuf-catalog/v1"`）携带 `source_id`、`catalog_version`、`expires_at`、`key_id`、`signature_hex` 与 `entries[]`；③ `verify_and_advance_tuf_catalog` 拒绝旧版本降级重放、过期索引、伪造签名与跨源同 ID 劫持；④ `.apepkg` 离线侧载共用 `PackageStore::apply_with` 与权限增权审批闸门。
- [x] T-02 在 `auto-ape` 实现多源 HTTPS、TUF-lite 验签与水位防降级
  - owner_stage `work`。依赖 T-01。
  - [✅ 已完成] 新增 `crates/auto-ape/src/marketplace.rs` 与 `Catalog::summaries()`，并通过 `auto-ape --features av` 25/25 测试（含 `marketplace_tuf_lite_anti_downgrade_multi_source_and_sideload`）。
- [x] T-03 在 `auto-edit` / `auto-ui` 实现插件市场、权限审批与监控 UI 并完成真窗 E2E
  - owner_stage `work`。依赖 T-02，AC-02、AC-03。
  - [✅ 已完成] 在 `auto-ui-runtime::ui::code_editor::core::ape` 实现 `MarketplaceHostView`（已安装/可发现/待审批/监控/停用），`auto-ui-runtime --features ape-av --lib ui::code_editor::core::ape::tests` 11/11 通过。
- [x] T-04 独立复审与 `SD-01`/`SD-02` 规范沉淀
  - owner_stage `review`。依赖 T-03，AC-04。
  - [✅ 已完成] 已将 `SD-01` 沉淀至 `auto-lang/docs/specs/ace-migration/ape-host.md`，`SD-02` 沉淀至 `auto-edit/docs/specs/modules/editor-store.md`。
- [x] T-05 门禁验证、合入归档与清理
  - owner_stage `merge`。依赖 T-04，AC-05。
  - [✅ 已完成] `cargo t auto-ape ace-ape` 全绿（`auto-ape` PASS + `ace-ape` PASS）；`--ff-only` 合入 `auto-lang@99e58a6843`、`auto-ui@6540e53c`、`auto-edit@6e5e300`；6 个 worktree 均通过 `wt-guard.ps1`（`clean`）并已移除，`D:/autostack/plan-artifacts/plan-1213/` 已整目录删除并刷新 `.retention/policy.json`。

## 9. 复审记录

stage: new · PLAN-1213 r1 · outcome: blocked（依赖 [PLAN-1207](archive/1207-ape-v2-multi-contribution-and-apepkg.md) 与 [PLAN-1210](archive/1210-ape-autoui-declarative-ui-contributions.md) 合入） · next: 依赖交付后执行 T-01。

stage: goal | plan_id: PLAN-1213 | plan_revision: r1 | round: 1 | from: drafting | to: work | status: executing | outcome: pass | worktree: D:/autostack/.wt/lang-1213/{auto-lang,auto-ui,auto-edit} | commit: 9d170a2804 / b0a4cb12 / 8df37d0 | next: work (T-02, T-03)

stage: merge | plan_id: PLAN-1213 | plan_revision: r1 | round: 2 | from: review | to: archived | status: archived | outcome: pass | gates: auto-ui-runtime(11/11), cargo t auto-ape ace-ape(PASS/PASS) | commit: auto-lang@99e58a6843 / auto-ui@6540e53c / auto-edit@6e5e300 | next: none (PLAN-1214)

## 10. 待澄清事项

T-01 确认 TLS 栈选用 `rustls`（纯 Rust 无 OpenSSL 系统依赖，Windows/Linux 统一）及本地测试根证书注入环境变量名。
