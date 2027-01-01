---
plan_id: PLAN-1587
status: archived
feature_name: ape-hosting-mode-and-explorer-preview
author: [Antigravity]
created_at: 2027-01-01
updated_at: 2027-01-02
plan_revision: 1

supersedes_spec_components: [docs/specs/ace-migration/ape-host.md]
new_spec_components: []
touched_goals: []

affects: [auto-ape]
current_step: 7
total_steps: 7
---

# [PLAN-1587] ape-hosting-mode-and-explorer-preview

## 0. 变更摘要

在 `crates/auto-ape` 落地 APE 承载形态选型原则（Design 70 §14）与 AutoExplorer 预览扩展点设计（`explorer-preview-ape.md`）所需的 Phase 1 底座：新增 `state_model` / `hosting` 声明与有效承载形态裁决器、`Payload::NativeCdylib`（按 target triple 绑定平台制品清单与强制 Ed25519 签名信任门控）、分级 `.apepkg` 体积预算、受检媒体节点 `UiNode::Image`、单文件只读权限 `preview.file.read`，以及 `explorer.preview/v1` 扩展点与 `ExtensionRegistry::autoexplorer_default()`。本计划仅交付 `auto-ape` 契约、存储、验签与准入底座，不实现具体图像解码器（Phase 2 `auto-image`）或 Explorer UI 接线（Phase 3）。

## 1. 目标

- 插件可在 `ape.plugin/v2` 中声明 `state_model`（`stateless` / `shared_state` / `scheduled`）与 `hosting`（`supported` / `default` / `abi?`），由统一裁决函数强制执行「`shared_state`/`scheduled` 锁定 `service`、非信任来源禁止进程内 `cdylib`」红线。
- 支持 `Payload::NativeCdylib` 的声明校验、按 target triple 校验制品清单（`native_manifest.json` + `native/` 平台二进制 SHA-256）、强制签名与 `code.native_cdylib` 信任门控、分级 `.apepkg` 打包/解包与引用追踪 GC。
- `UiNode` 新增受检 `Image { asset_handle, width, height, fit, alt }`，拒绝任意外链、`data:` base64 与危险标记，只接受宿主签发的不透明 `asset_handle` 或 `/api/preview/asset/<opaque-token>`。
- `ExtensionRegistry::autoexplorer_default()` 与 `ApeHostSdk::for_autoexplorer()` 可用，`explorer.preview/v1` 接入 `pkg.rs` / `store.rs` 白名单与准入，既有扩展点及全部单测零回归。

## 2. 架构方案

- 新增 `crates/auto-ape/src/preview.rs` 聚合承载形态模型（`StateModel`、`HostingMode`、`HostingSpec`、`resolve_effective_hosting_mode`）、原生动态库清单（`NativeCdylibManifest`、`NativeArtifactEntry`）及 `explorer.preview/v1` 扩展点常量与权限校验（`EXPLORER_PREVIEW_POINT`、`CAP_PREVIEW_FILE_READ`、`CAP_CODE_NATIVE_CDYLIB`、`validate_preview_permissions`）。
- `pkg.rs` / `store.rs` / `trust.rs` 最小增量扩展 `Payload::NativeCdylib`、`Declaration::{state_model, hosting}`、条件追加 `ape.sig/v2` 签名原象（保证既有 v2 包原象逐字节不变），以及 `.apepkg` 对 `native/` 条目的分级体积预算。
- `ui.rs` 增补 `ImageFit` 与 `UiNode::Image`；`host_sdk.rs` 新增 `ExtensionRegistry::autoexplorer_default()` 与 `ApeHostSdk::for_autoexplorer()`；`lib.rs` 统一再导出。
- `CURRENT_HOST_API` 维持 `(1, 0, 0)`；`auto-ape-wasm` 编译零破坏。

## 3. 技术栈

`crates/auto-ape`（Rust，无新增第三方 crate 依赖；复用现有 `serde` / `sha2` / `ring` / `auto-atom` / `auto-val`）。

## 4. 需求分析与背景调查

- **上游设计**：
  - `auto-lang` `docs/design/70-auto-plugin-engine.md` §14（r5，已在 Windows 本地提交 `b6d2ae5b4a`，待与本线合流）
  - `auto-os` `docs/design/11-autoos-capability-system.md` §5（r9，Windows 本地提交 `adaecdd`）
  - `auto-explorer` `docs/design/explorer-preview-ape.md`（D-01..D-04 定稿，Windows 本地提交 `e55cfa5`）
- **既有契约**：`docs/specs/ace-migration/ape-host.md`。
- **源码现状核验（基线 `origin/master`）**：
  - `pkg.rs`：`Contribution::verify_decl` 维护扩展点白名单与载荷匹配；`MAX_APEPKG_ENTRY_BYTES = 256 KiB`、`MAX_APEPKG_BYTES = 2 MiB`（真实带 `image` 的 `cdylib` 通常超过 256 KiB，须为 `native/` 二进制引入分级上限）。
  - `store.rs`：`Payload` 仅含 `Resource | Source | Abc | TreesitterQuery`；`Declaration` 尚无 `state_model` / `hosting`；`EDITOR_PARSER_POINT` 已有完整的多 blob 打包/解包/缓存/GC 先例；`Package::signing_preimage` 的 `lifecycle` 已示范条件追加 `ape.sig/v2` 字段以保持旧包原象不变。
  - `trust.rs`：`TrustConfig::verify_package` 目前仅对 `Source`（拒）和 `Abc`（查 `code.abc`）做载荷级信任校验。
  - `ui.rs`：`UiNode` 含 11 类原语（含 `Table`），缺 `Image`。
  - `host_sdk.rs`：已有 `automan_default` 等注册表，缺 `autoexplorer_default`。
- **执行环境与权限**：Spark 取号并推送 `origin/master` 后，按用户授权回到 Windows 在隔离 worktree `D:/autostack/.wt/lang-1587/auto-lang`（分支 `plan-1587-dev`，基于 `origin/master`）实施与验证；不触碰 Spark 主检出既有 WIP（`video_source.rs` 等）。

## 5. 详细设计

| 文件 | 变更内容 |
|---|---|
| `crates/auto-ape/src/preview.rs`（新增） | ① 导出常量 `EXPLORER_PREVIEW_POINT`、`NATIVE_CDYLIB_MANIFEST_SCHEMA`、`CAP_PREVIEW_FILE_READ`、`CAP_CODE_NATIVE_CDYLIB`、`MAX_NATIVE_CDYLIB_MANIFEST_BYTES`（64 KiB）、`MAX_NATIVE_CDYLIB_BYTES`（16 MiB）、`MAX_APEPKG_NATIVE_BYTES`（32 MiB）、`MAX_NATIVE_CDYLIB_ARTIFACTS`（16）、`DEFAULT_NATIVE_TARGETS`；<br>② 导出 `StateModel`、`HostingMode`、`HostingSpec`（校验非空去重、`default ∈ supported`、`shared_state`/`scheduled` 仅限 `[Service]`、可选 `abi` 安全字符校验）与 `resolve_effective_hosting_mode`；<br>③ 导出 `NativeArtifactEntry`、`NativeCdylibManifest` 与 `parse_native_cdylib_manifest`（校验 `schema`、`abi`、target triple 格式、`native/` 前缀相对安全路径、`.dll`/`.so`/`.dylib` 扩展与 SHA-256）；<br>④ 导出 `validate_preview_permissions`。 |
| `crates/auto-ape/src/store.rs` | ① `Payload` 新增 `NativeCdylib`（`native_cdylib`，默认清单 `native_manifest.json`，上限 64 KiB）；<br>② `Declaration` 新增可选 `state_model`、`hosting`（`v1` 拒绝；`v2` 校验），`Package` 增只读访问器；<br>③ `signing_preimage` 在 `ape.sig/v2` 中仅当字段存在时追加 `state_model=...`、`hosting=...`；<br>④ `admit_candidate_for_point` 新增 `EXPLORER_PREVIEW_POINT`（`Resource` 校验 `UiNode`、`Abc` 放行、`NativeCdylib` 解析清单，其余拒绝）及非该点拒绝 `NativeCdylib`；<br>⑤ 复用 `EDITOR_PARSER_POINT` 模式扩展 `pack_apepkg`、`open_distribution_any`、`load_payloads_from_store`、`collect_live_digests`，并新增 `PackageStore::read_native_cdylib_artifact`。 |
| `crates/auto-ape/src/pkg.rs` | ① 白名单加入 `EXPLORER_PREVIEW_POINT` 并限定 `Payload::NativeCdylib` 仅可用于 `EXPLORER_PREVIEW_POINT`（拒 `parser`/`parser_abi`）；<br>② `write_apepkg` / `read_apepkg` 分级预算：`native/` 前缀条目 ≤ 16 MiB（含 `native/` 条目时整包 ≤ 32 MiB），其余所有条目 ≤ 256 KiB、无 `native/` 时整包 ≤ 2 MiB。 |
| `crates/auto-ape/src/trust.rs` | `verify_package` 对含 `Payload::NativeCdylib` 的包强制要求已登记信任发布者的 Ed25519 签名（即使 `require_signed == false`）与 `code.native_cdylib` 权限。 |
| `crates/auto-ape/src/ui.rs` | 新增 `ImageFit { Contain, Cover, ScaleDown }` 与 `UiNode::Image { asset_handle, width, height, fit, alt }`；`asset_handle` 仅允许不透明标识符或 `/api/preview/asset/<opaque-token>`，显式拒绝 URL scheme、`data:`、`file://`、`..`、危险标记。 |
| `crates/auto-ape/src/host_sdk.rs` & `lib.rs` | 新增 `ExtensionRegistry::autoexplorer_default()`、`ApeHostSdk::for_autoexplorer(root)` 及 `lib.rs` 统一再导出。 |
| `crates/auto-ape/src/tests.rs` | 新增 V-01..V-06 单元测试与负控。 |
| `docs/specs/ace-migration/ape-host.md` | 补录 `hosting`/`state_model`、`Payload::NativeCdylib`、`UiNode::Image`、`preview.file.read` 与 `explorer.preview/v1` 契约章节。 |

### 规范增量

| delta_id | add/modify/retire | target | before/after | rationale | acceptance IDs |
|---|---|---|---|---|---|
| SD-01 | add | `docs/specs/ace-migration/ape-host.md` | 无承载形态声明与 `native_cdylib` 载荷 → 新增 `state_model`/`hosting` 裁决、`Payload::NativeCdylib` 信任门控与分级 `.apepkg` 预算、`UiNode::Image`、`preview.file.read` 与 `explorer.preview/v1` / `autoexplorer_default()` | 落实 Design 70 §14 与 `explorer-preview-ape.md` Phase 1 底座 | AC-01..AC-05 |

## 6. 测试设计

（均未执行）

| 用例 | 覆盖内容与负控断言 |
|---|---|
| V-01 承载形态裁决 | `stateless` 允许在 `static`/`cdylib`/`service` 间切换；`shared_state`/`scheduled` 声明或运行期覆写为 `cdylib` 均被拒；`trust_allows_inproc_cdylib=false` 时覆写 `cdylib` 返回 `Permission` |
| V-02 `native_cdylib` 签名与权限负控 | 未签名 `native_cdylib`（即使 `require_signed=false`）、缺 `code.native_cdylib`、未知/已撤销发布者或密钥、篡改二进制 SHA-256 均被拒；合法 Ed25519 签名包完成 `pack_apepkg` → `sign_apepkg` → `ApeHostSdk::for_autoexplorer` → `sideload` → `read_native_cdylib_artifact` → 卸载 GC（`*.blob` 清理） |
| V-03 分级体积预算 | `native/` 条目 512 KiB 通过且 > 16 MiB 报 `Budget`；普通非 `native/` 条目 257 KiB 与无 `native/` 整包 > 2 MiB 继续报 `Budget` |
| V-04 `UiNode::Image` 安全负控 | 合法不透明句柄与 `/api/preview/asset/tok_1` 通过；`http://`、`https://`、`data:image/png;base64,...`、`file://`、`../`、`javascript:`、`<script` 与非法 `fit` 全部返回 `Resource` 拒绝 |
| V-05 `autoexplorer_default()` 端到端 | `ApeHostSdk::for_autoexplorer` 正确安装、按后缀选取、撤销、授权、增权挂起 `approve_pending` 与回滚；未登记点仍报 `Compatibility` |
| V-06 向后兼容与回归 | `ape.sig/v2` 不含 `state_model`/`hosting` 时原象逐字节不变；`auto-atom`/`auto-val` 往返合法；`cargo test -p auto-ape`、`cargo test -p auto-ape --features av`、`cargo check -p auto-ape-wasm` 全绿 |

## 7. 验收标准

- [x] **AC-01**（work/review）：`state_model` / `hosting` 校验与 `resolve_effective_hosting_mode` 严格执行防误配红线（V-01）。
- [x] **AC-02**（work/review）：`Payload::NativeCdylib` 完整打通 `.apepkg` 打包/验签/侧载/缓存/GC 与分级体积预算，所有未签名/缺权/篡改负控被拒（V-02、V-03）。
- [x] **AC-03**（work/review）：`UiNode::Image` 通过安全与预算校验，外链/base64/危险标记全部拒绝（V-04）。
- [x] **AC-04**（work/review）：`explorer.preview/v1` 与 `ApeHostSdk::for_autoexplorer` 全生命周期可用，未登记点继续拒绝（V-05）。
- [x] **AC-05**（work/review/merge）：既有 `auto-ape`（默认 + `av`）与 `auto-ape-wasm` 零回归，`ape-host.md` 同步更新（V-06）。

## 8. 执行步骤

工作树：`D:/autostack/.wt/lang-1587/auto-lang`，分支：`plan-1587-dev`（基于 `origin/master`）。

- [x] **T-01**（work）：新增 `crates/auto-ape/src/preview.rs`。
- [x] **T-02**（work，依赖 T-01）：更新 `crates/auto-ape/src/{pkg.rs, store.rs, trust.rs}`。
- [x] **T-03**（work，依赖 T-01）：更新 `crates/auto-ape/src/{ui.rs, host_sdk.rs, lib.rs}` 及相关穷尽匹配点。
- [x] **T-04**（work，依赖 T-02、T-03）：在 `crates/auto-ape/src/tests.rs` 补齐 V-01..V-06 并运行 `cargo test -p auto-ape`、`cargo test -p auto-ape --features av`、`cargo check -p auto-ape-wasm`。
- [x] **T-05**（work，依赖 T-04）：更新 `docs/specs/ace-migration/ape-host.md`（SD-01）并更新本计划 §9。
- [x] **T-06**（review）：独立复审 AC-01..AC-05、既有包签名兼容性与负控用例。
- [x] **T-07**（merge）：按 `auto-lang` merge 流程合入 `master`、归档计划并清 worktree（先跑 `wt-guard.ps1`）。

## 9. 复审记录

- `stage: merge` · `PLAN-1587 r1` · `checkpoint: archived` · `outcome: pass` · `next: Phase 2 planning` · Rebase 至 `origin/master`（`e37bb700bb`）零冲突，`git range-diff` 全部 4 个提交逐字节等价（`de6418ea34` / `0d5be81881` / `089d6045f3` / `3cd674e0bc`）；合入闸门 `cargo t auto-ape ace-ape` **`PASS: auto-ape` / `PASS: ace-ape`**（`Driver: 12.851s`，`run-1f0hyxzj`），`cargo check -p auto-ape-wasm` PASS；`SD-01` 已核对落盘于 `docs/specs/ace-migration/ape-host.md`；已发布[交付报告](../../reports/plan-1587.md)并归档至此，随本提交快进推送 `origin/master` 并经 `wt-guard.ps1` 清理 worktree。
- `stage: review` · `PLAN-1587 r1` · `review_scope: final` · `outcome: pass`（Round 2；Round 1 `needs_fix` 已修复 BF-01/BF-02 及 4 项非阻断项）· `reviewed_commit`: `ae1ff5ad4e` · `next: merge T-07` · 独立复审（`0ab793b7-4373-4e50-bd29-2e5843e80335`）复核 AC-01..AC-05 全 PASS、SD-01 冻结，`auto-ape` 45/45（0.45s）、`--features av` 59/59（2.51s）、`auto-ape-wasm` check PASS。详见 [plan-1587 终审](../../reviews/plan-1587.md)。

- `stage: work` · `PLAN-1587 r1` · `outcome: execution_done` · `next: review T-06` · 在隔离 worktree `D:/autostack/.wt/lang-1587/auto-lang`（分支 `plan-1587-dev`，基线 `1516a22c83`）完成 T-01..T-05：`crates/auto-ape/src/preview.rs` 新增承载形态模型/裁决器、`NativeCdylibManifest`、`explorer.preview/v1` 常量与权限校验；`pkg.rs`/`store.rs`/`trust.rs` 接入 `Payload::NativeCdylib`、条件追加 `ape.sig/v2` 原象、分级 `.apepkg` 预算（`native/` ≤ 16 MiB / 整包 32 MiB，非原生维持 256 KiB / 2 MiB）、强制 Ed25519 信任门控与卸载 GC；`ui.rs` 新增受检 `ImageFit` / `UiNode::Image`；`host_sdk.rs` 新增 `ExtensionRegistry::autoexplorer_default()` 与 `ApeHostSdk::for_autoexplorer()`；同步更新 `diff.rs`/`editor_tab.rs`/`editor_view.rs`/`lib.rs` 穷尽匹配与再导出，并更新 `docs/specs/ace-migration/ape-host.md`（SD-01）。实测：`cargo test -p auto-ape` **45/45 passed**（0 failed，0 ignored，0.44s；仅基线既有 `spawn_test_http_server` dead_code 警告）；`cargo test -p auto-ape --features av` **59/59 passed**（0 failed，0 ignored，2.50s）；`cargo check -p auto-ape-wasm` **passed**（0 warnings in `auto-ape-wasm`，3 pre-existing warnings in `ace-av-core`）。
- `stage: new` · `PLAN-1587 r1` · `outcome: pass` · `next: work` · Spark 主检出（`6f63d6b09c`）经 `scripts/new-plan.sh ape-hosting-mode-and-explorer-preview` 分配 `PLAN-1587`（`.next-id` 1587 → 1588），经用户授权立即推送 `origin/master` 后回到 Windows 创建隔离 worktree `D:/autostack/.wt/lang-1587/auto-lang`（`plan-1587-dev`）执行 T-01..T-05。

## 10. 待澄清事项

无阻断项。`auto-image` 拆仓、`asset_handle` 传输形态、首期平台矩阵与 `ape-service-host` 节奏均已在 `auto-explorer/docs/design/explorer-preview-ape.md` §8（D-01..D-04）定稿，属 Phase 2 范围。
