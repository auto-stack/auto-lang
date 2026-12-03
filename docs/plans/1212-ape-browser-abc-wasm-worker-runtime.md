---
plan_id: PLAN-1212
status: drafting
feature_name: APE 浏览器端 ABC WASM／Web Worker 执行器与跨端同构
author: [Codex]
created_at: 2026-12-03
updated_at: 2026-12-03
plan_revision: 1
current_step: 0
total_steps: 5
supersedes_spec_components: [docs/specs/ace-migration/ape-host.md, docs/specs/runtime/ace-package-widgets.md]
new_spec_components: []
touched_goals: []
affects: [ace-migration, ace-av, auto-ui]
---

# PLAN-1212 · APE 浏览器端 ABC WASM／Web Worker 执行器与跨端同构

## 0. 变更摘要

关闭 [PLAN-1201](archive/1201-ape-browser-resource-host.md) 实证的浏览器端 `abc` 执行三项缺口：在 `ace-av-core` 抽离单调时钟依赖（消除 `wasm32-unknown-unknown` 运行期 `Instant::now()` panic）、构建 `auto-ape-wasm` 并接入 Web Worker 硬超时执行桥与浏览器端 WebCrypto Ed25519 验签，使同一份已签名 ABC 插件在桌面与浏览器端同构运行。见 [Design 70 §11](../design/70-auto-plugin-engine.md#11-跨端-wasmworker-同构tuf-lite-市场与开发者闭环)。

## 1. 目标

让浏览器端不再只限 `resource` 包：`payload: "abc"` 的插件可在浏览器 Web Worker 内完成 Ed25519 验签、ABC 准入校验与带步数/时间预算的执行，支持硬超时终止、代次丢弃与桌面一致的 UTF-8 区间输出。

## 2. 架构方案

1. **时钟抽象（`ace-av-core`）**：引入可注入时钟/截止检查 trait 或 `cfg(target_arch = "wasm32")` 单调时钟后端，确保 `compact_abc.rs`、`abc_verify.rs`、`mir_verify/mod.rs`、`av.rs` 在 `wasm32-unknown-unknown` 零 panic。
2. **`auto-ape-wasm` 与 Web Worker 桥**：新增薄 `wasm32-unknown-unknown` crate 导出 ABC 解码、校验与 `execute_entry_text` 入口；`editorBridge.ts` 在专用 `Worker` 中装载该 `.wasm`，主线程仅传递快照与接收校验结果，超时触发 `Worker.terminate()` 并自动重建干净 Worker。
3. **浏览器验签**：在 `editorBridge.ts` 接入 `crypto.subtle` Ed25519（或同步打包轻量 Ed25519 验签）复核 `ape.sig/v1`/`v2`，不再依赖桌面 `ring`。

## 3. 技术栈

Rust（`wasm32-unknown-unknown`）、`ace-av-core`、`auto-ape-wasm`、Web Worker、WebCrypto Ed25519、`editorBridge.ts`、Playwright。

## 4. 需求分析与背景调查

依赖 [PLAN-1201](archive/1201-ape-browser-resource-host.md)、[PLAN-1207](1207-ape-v2-multi-contribution-and-apepkg.md) 与 [PLAN-1208](1208-ape-host-abi-v2-commands-and-capabilities.md) 合入。基线参考：`auto-lang@73e9777fdb`、`auto-ui@929bf947`。

| 已核入口 | 当前事实 |
|---|---|
| [PLAN-1201 归档](archive/1201-ape-browser-resource-host.md) | 实证 `cargo check -p ace-av-core --lib --target wasm32-unknown-unknown` exit 0，但 `compact_abc.rs`/`abc_verify.rs`/`mir_verify/mod.rs`/`av.rs` 调用 `Instant::now()`；缺 `wasm32` 执行桥与 `ring` 替代验签。 |
| [浏览器宿主桥](../../../auto-ui/crates/auto-ui-tools/src/vue.rs) | `editorBridge.ts` 当前对 `abc`/`source` 返回 `ape.compatibility` 拒绝。 |

## 5. 详细设计

- **同源与 Worker 隔离**：`.wasm` 与 `.abc`/`.apepkg` 均强制同源校验与 SHA-256 校验；Web Worker 内无 DOM、无网络写权限，仅暴露纯消息通道。
- **预算与取消一致性**：对齐桌面端 `250,000` 步、`32` 帧、`1 MiB` slot 与 `50 ms`（`Worker.terminate()` 作为浏览器硬超时兜底）；死循环 ABC（如 `spin\n`）必须终止并清理 Worker 而不卡死 UI 线程。
- **`source` 边界保持**：浏览器仍拒绝原始第三方 `source` 载荷（延续 PLAN-1199/1201 合同）。

### 规范增量

| delta_id | 变更 | 目标规范 | 当前 → 交付后 | 理由 | 验收 |
|---|---|---|---|---|---|
| SD-01 | modify | auto-lang `docs/specs/ace-migration/ape-host.md` | 浏览器仅支持 `resource` → 浏览器支持已签名 `abc`（Web Worker + Ed25519 验签），`source` 仍拒 | 达成跨端 ABC 同构 | AC-01～03 |
| SD-02 | modify | auto-ui `docs/specs/runtime/ace-package-widgets.md` | 拒绝 `abc` → 浏览器 CodeMirror Worker 执行 `abc` 与硬超时恢复合同 | 固定浏览器运行时行为 | AC-01、AC-02 |

## 6. 测试设计

| 用例 / AC | 输入与观察结果 | 验证入口 |
|---|---|---|
| V-01 / AC-01 同包跨端同构 | 同一份签名 `abc` 包（PLAN-1183/1201 `highlight.abc`）在桌面与 Chromium Worker 运行同一 Unicode+CRLF 金样，产出一致 UTF-8 token 与颜色，源码编译 0 次。 | Playwright + `auto-ape` 对拍。 |
| V-02 / AC-02 预算/坏签名/越界负控 | 浏览器投递 `spin\n` 死循环触发燃料/硬超时终止且 UI 零卡顿、`bad\n` 越界拒绝、篡改签名拒绝、跨域拒绝、延迟旧代丢弃。 | Playwright 负控。 |
| V-03 / AC-03 `ace-av-core` 桌面无回退 | 抽离时钟后桌面 `ace-av` 与 `auto-ape` 全套预算/墙钟测试全通过。 | `cargo t auto-ape ace-ape ace-av`。 |

固定组：`cargo t auto-ape ace-ape ace-av` + Playwright 浏览器探针。

## 7. 验收标准

| ID | owner_stage | 完成条件 |
|---|---|---|
| AC-01 | work | `ace-av-core` `wasm32` 无 `Instant::now()` 运行期 panic，`auto-ape-wasm` 编译产出可用。 |
| AC-02 | work | Chromium Web Worker 实跑签名 `abc` 包正例及死循环/坏签名/越界/过期负控全过，主线程不阻塞。 |
| AC-03 | work | 桌面 `ace-av`、`auto-ape` 与既有 `resource` 浏览器路径无回退。 |
| AC-04 | review | 独立复核冻结提交、`SD-01`/`SD-02` 与跨端实证。 |
| AC-05 | merge | 门禁全绿、合入归档与清理完成。 |

## 8. 执行步骤

拟使用 `D:/autostack/.wt/lang-1212/{auto-lang,auto-ui}`（分支 `plan-1212-dev`）与 `D:/autostack/plan-artifacts/plan-1212/`。

- [ ] T-01 抽离 `ace-av-core` 时钟依赖并在 `wasm32-unknown-unknown` 验证桌面等价性
  - owner_stage `work`。AC-01、AC-03。
- [ ] T-02 新增 `auto-ape-wasm` 并构建 `.wasm` 产物与尺寸门控检查
  - owner_stage `work`。依赖 T-01。
- [ ] T-03 在 `editorBridge.ts` 接入 Web Worker、`Worker.terminate()` 硬超时与浏览器 Ed25519 验签，完成 Playwright 验证
  - owner_stage `work`。依赖 T-02，AC-02。
- [ ] T-04 独立复审与 `SD-01`/`SD-02` 规范沉淀
  - owner_stage `review`。依赖 T-03，AC-04。
- [ ] T-05 门禁验证、合入归档与清理
  - owner_stage `merge`。依赖 T-04，AC-05。

## 9. 复审记录

stage: new · PLAN-1212 r1 · outcome: blocked（依赖 [PLAN-1207](1207-ape-v2-multi-contribution-and-apepkg.md) 与 [PLAN-1208](1208-ape-host-abi-v2-commands-and-capabilities.md) 合入） · next: 依赖交付后执行 T-01。

## 10. 待澄清事项

T-01 确认浏览器 Ed25519 验签在目标 Chromium 版本直接走原生 WebCrypto `SubtleCrypto.verify('Ed25519', ...)` 还是携带纯 Rust `ed25519-dalek`（`no_std`）进 `auto-ape-wasm` 以兼容更多浏览器。
