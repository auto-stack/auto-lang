---
plan_id: PLAN-1604
status: archived
feature_name: ape-native-cdylib-loader-and-service-host
author: [antigravity]
created_at: 2027-01-02
updated_at: 2027-01-02

supersedes_spec_components: []
new_spec_components: []
touched_goals: []

affects: [ace-migration/ape-host]
current_step: 4
total_steps: 4
---

# [PLAN-1604] ape-native-cdylib-loader-and-service-host

## 0. 变更摘要

为 `auto-ape`（`#[cfg(not(target_arch = "wasm32"))]`）交付 Phase 2B 原生预览执行层：`NativePreviewCdylib`（进程内 `libloading` 加载器与 `ape.preview.cabi/v1` C ABI 封装）、通用进程外宿主 `ape-service-host` 与 `ServicePreviewClient`（无 shell `Stdio::piped()`、4B LE 帧、≤ 20 MiB、超时/取消强杀不阻塞），以及统一调度入口 `PreviewDispatcher`（按 `HostingMode` 在 `cdylib` 与 `service` 间零代码切换）。配套以真实 `auto_image_preview.dll` 打包 Ed25519 签名 `.apepkg` 的双模端到端测试 `preview_dual_mode_e2e.rs`。

## 1. 目标

1. 实现 `ape.preview.cabi/v1` 进程内动态库加载与安全释放（`OnceLock<Mutex<BTreeMap>>` 缓存，永不 `FreeLibrary`，RAII `ResponseGuard` 调 `ape_preview_response_free`，输出 `UiNode` 经 `validate_ui_node`）。
2. 实现通用进程外宿主二进制 `ape-service-host` 与 `ServicePreviewClient`，通过同一 `cdylib` 证明零代码切换 `cdylib` ↔ `service` 以及崩溃/超时强隔离。
3. 实现 `PreviewDispatcher`，按 `<store_root>/cache/<sha256>/<filename>` 落实内容寻址落盘并复用 `PLAN-1587` 的 `resolve_effective_hosting_mode` 强制信任门控。
4. 保持 `wasm32`（`auto-ape-wasm`）零破坏编译与零新增警告。

## 2. 架构方案

- `crates/auto-ape/Cargo.toml`：目标门控 `[target.'cfg(not(target_arch = "wasm32"))'.dependencies] libloading = "0.8"`。
- `crates/auto-ape/src/preview_host.rs`：`NativePreviewCdylib`、`ServicePreviewClient`、`PreviewDispatcher`、`PreviewRenderRequest`/`PreviewRenderResult`、帧编解码。
- `crates/auto-ape/src/bin/ape-service-host.rs`：通用 stdio 帧协议宿主进程，加载指定 `cdylib` 执行 `ape_preview_render` 并返回 RGBA8 + JSON 元数据。
- `crates/auto-ape/src/lib.rs`：`#[cfg(not(target_arch = "wasm32"))]` 门控导出。
- `crates/auto-ape/tests/preview_dual_mode_e2e.rs`：双模一致性、信任拒载、错误码对齐、崩溃与 250ms 超时隔离实测。

## 3. 技术栈

Rust 2021、`libloading 0.8`（非 wasm32）、`serde`/`serde_json`、`ring`/`sha2`（继承 `auto-ape`）、`std::process::Command`（无 shell `Stdio::piped()`）。

## 4. 需求分析与背景调查

- 承接 `docs/design/70-auto-plugin-engine.md`（r5 §14）与 `PLAN-1587`（`docs/plans/archive/1587-ape-hosting-mode-and-explorer-preview.md`，已交付 `HostingMode`/`StateModel`/`Payload::NativeCdylib`/`UiNode::Image`/`EXPLORER_PREVIEW_POINT`）。
- 现行宿主契约见 `docs/specs/ace-migration/ape-host.md`（PLAN-1587, SD-01）。
- Phase 2A 已在独立仓库 `auto-image` 交付 `auto-image-preview`（`ape.preview.cabi/v1` `auto_image_preview.dll`）。

## 5. 详细设计

### 规范增量

| delta_id | add/modify/retire | target | before/after | rationale | acceptance IDs |
|---|---|---|---|---|---|
| SD-01 | add | `docs/specs/ace-migration/ape-host.md` | 新增 `preview_host.rs`（`NativePreviewCdylib`、`ServicePreviewClient`、`PreviewDispatcher`）与通用进程外宿主 `ape-service-host`，按 `ape.preview.cabi/v1` 支持 `cdylib`/`service` 零代码切换、内容寻址落盘缓存、20 MiB 帧上限与超时/取消强杀隔离（非 `wasm32` 目标门控）。 | 完成 Design 70 §14 与 Phase 2B 原生双模执行闭环，供 Phase 3 `auto-ui`/`auto-explorer` 直接消费。 | AC-01, AC-02, AC-03, AC-04, AC-05 |

## 6. 测试设计

- `cargo test -p auto-ape --lib`：单元与既有契约回归。
- `AUTO_IMAGE_PREVIEW_CDYLIB=... cargo test -p auto-ape --test preview_dual_mode_e2e -- --nocapture`：真实 `auto_image_preview.dll` 打包 Ed25519 `.apepkg`，覆盖双模逐字节对齐、信任拒绝、错误分类、崩溃与 250ms 超时隔离。
- `cargo test -p auto-ape --features av --lib -j 4`：AV 特性共存回归。
- `cargo check -p auto-ape-wasm`：确认 `wasm32` 不受 `libloading` 与 `preview_host` 影响。

## 7. 验收标准

- **AC-01（work/review）**：真实 `auto_image_preview.dll` 在 `HostingMode::Cdylib` 与 `HostingMode::Service` 下返回逐字节一致的 `(width, height, stride, rgba, meta_json, ui)`。
- **AC-02（work/review）**：`trust_allows_inproc_cdylib == false` 时 `cdylib` 覆写被拒绝，而 `service` 模式正常执行。
- **AC-03（work/review）**：`Corrupt` / `BudgetExceeded` / `Cancelled` 状态码在两种模式下语义一致。
- **AC-04（work/review）**：`ape-service-host` 崩溃及 250ms 超时被正确捕获并强杀回收，不阻塞调用线程（不因孙进程占用管道挂死）。
- **AC-05（work/review/merge）**：`cargo test -p auto-ape --lib`、`--features av --lib -j 4`、`cargo check -p auto-ape-wasm` 与 `cargo t auto-ape ace-ape` 全通过且无新增警告；`Cargo.lock` 仅增加 `libloading` 依赖。

## 8. 执行步骤

1. 在独立 worktree `D:/autostack/.wt/ape-phase2b/auto-lang` 实现 `Cargo.toml`、`preview_host.rs`、`bin/ape-service-host.rs`、`lib.rs` 与 `tests/preview_dual_mode_e2e.rs`。
2. Rebase 至 `origin/master`，保持 `Cargo.lock` 最小化（仅增 `libloading`），更新 `docs/specs/ace-migration/ape-host.md`。
3. 运行全量验证命令与独立只读复审。
4. 合并门禁 `cargo t auto-ape ace-ape` 通过后发布 review/report、归档并执行 `wt-guard.ps1` 清理。

## 9. 复审记录

- `stage: review` / `outcome: pass` (Round 3) / `reviewed_commit: bf23f6924d` / Formal review: [docs/reviews/plan-1604.md](../../reviews/plan-1604.md)
- `stage: merge` / `outcome: pass` / `cargo t auto-ape ace-ape` receipt `run-o_54y2wm` (`Driver: 65.942s`, zero leaked descendants) / Report: [docs/reports/plan-1604.md](../../reports/plan-1604.md) / Spec: `docs/specs/ace-migration/ape-host.md` (`SD-01`)

## 10. 待澄清事项

无。
