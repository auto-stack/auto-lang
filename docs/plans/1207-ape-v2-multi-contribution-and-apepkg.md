---
plan_id: PLAN-1207
status: drafting
feature_name: APE v2 多贡献点包模型、激活事件与单文件归档（.apepkg）
author: [Codex]
created_at: 2026-12-03
updated_at: 2026-12-03
plan_revision: 1
current_step: 0
total_steps: 5
supersedes_spec_components: [docs/specs/ace-migration/ape-host.md]
new_spec_components: []
touched_goals: []
affects: [ace-migration, auto-ape]
---

# PLAN-1207 · APE v2 多贡献点包模型、激活事件与单文件归档（.apepkg）

## 0. 变更摘要

将 `auto-ape` 包声明从单贡献 `ape.plugin/v1` 升级为兼容 `v1` 的 `ape.plugin/v2`：支持单包多 `contributes`、细粒度激活事件、`host_api` 约束、`settings` Atom Schema、包间依赖以及确定性单文件 `.apepkg` 归档与 `ape.sig/v2` 整包签名。见 [Design 70 §8](../design/70-auto-plugin-engine.md#8-渐进式载荷光谱与-apepluginv2-多贡献模型) 与 [交付路线](../design/strategy/ape-delivery-roadmap.md)。

## 1. 目标

允许一个插件包同时贡献多个扩展点与多后缀规则，按声明式激活事件懒加载，并通过单文件 `.apepkg`（含整包摘要树与签名）完成本地安装、侧载与校验，同时保持已有 `ape.plugin/v1` 包零修改兼容。

## 2. 架构方案

在 `crates/auto-ape` 扩展 `Declaration`（支持 `ape.plugin/v1` 与 `ape.plugin/v2` 双解码），将单包索引与事务发布从 `(point, suffix)` 单键升级为包级 `ManifestV2` + `Vec<Contribution>`；引入 `activation_events` 懒激活索引、`settings` Atom Schema 静态校验，以及无路径穿越/无压缩炸弹的确定性 `.apepkg` 归档读写器。

## 3. 技术栈

Rust、`auto-atom`/`auto-val`、`ring` Ed25519（`ape.sig/v2`）、`sha2`、`serde_json`。

## 4. 需求分析与背景调查

当前基线提交：`auto-lang@73e9777fdb`、`auto-ui@929bf947`、`auto-edit@8a50610`、`auto-down@680255b`、`auto-web@5d97406`、`auto-man@574c3bf`。

| 已核入口 | 当前事实 |
|---|---|
| [包存储与声明](../../crates/auto-ape/src/store.rs) | `Declaration` 强制 `schema == "ape.plugin/v1"` 且仅支持单个 `point`/`suffix`/`payload`，`MAX_PLUGINS=32`。 |
| [信任与签名](../../crates/auto-ape/src/trust.rs) | `ape.sig/v1` 基于单个载荷摘要签名，支持 `require_signed` 与撤销集。 |
| [宿主契约规范](../specs/ace-migration/ape-host.md) | 冻结了 `v1` 字段、`ExtensionRegistry` 与多宿主目录 `<root>/hosts/<host_id>/catalog.json`。 |

## 5. 详细设计

- **`ape.plugin/v2` 静态声明**：支持 `contributes: [{ id, point, language?, suffixes?, payload, entry?, parser?, parser_abi? }]`、`activation_events`（`on_language` / `on_command` / `on_view` / `on_workspace_contains` / `on_startup`）、`host_api`（SemVer 范围）、`dependencies: [{ id, version }]` 与 `settings`（Atom 类型与默认值约束，禁止顶层求值）。
- **激活索引与冲突规则**：启动只读已提交目录；`on_language` / `on_command` / `on_view` / `on_workspace_contains` 未命中时不加载任何载荷；同包多贡献同事务原子发布，依赖缺口或环依赖拒绝安装。
- **`.apepkg` 确定性归档与 `ape.sig/v2`**：采用受限定长头 + 文件表 + 原始载荷字节的确定性归档格式（总包 ≤ 2 MiB、单文件 ≤ 256 KiB、文件数 ≤ 64，拒绝 `..`/前导 `/` 与重复路径），`ape.sig/v2` 对排序后的文件树摘要与声明元数据统一签名；`v1` 目录包与 `.apepkg` 共用 `PackageStore::apply_with`。

### 规范增量

| delta_id | 变更 | 目标规范 | 当前 → 交付后 | 理由 | 验收 |
|---|---|---|---|---|---|
| SD-01 | modify | auto-lang `docs/specs/ace-migration/ape-host.md` | `ape.plugin/v1` 单贡献 → `v1`/`v2` 双兼容、激活事件、`settings` Schema 与 `.apepkg` 归档合同 | 支撑后续双向 ABI 与 UI 贡献 | AC-01～03 |

## 6. 测试设计

| 用例 / AC | 输入与观察结果 | 验证入口 |
|---|---|---|
| V-01 / AC-01 多贡献与懒激活 | 同一 `v2` 包贡献 `editor.syntax/v1` + `editor.outline/v1`，启动 0 载荷读取；命中 `.md` 仅按 `on_language` 激活，卸载原子回收全部贡献。 | `auto-ape` 单测 + CLI。 |
| V-02 / AC-02 `.apepkg` 与 `ape.sig/v2` | 打包、签名、安装、篡改单字节、路径穿越 `../evil`、超限包、缺失依赖与环依赖；非法包零推进零残留，`v1` 旧包回归全绿。 | `auto-ape` 单测（正例+负控）。 |
| V-03 / AC-03 `settings` Schema 与 `host_api` | 合法 `settings` 声明通过；含未求值/非法默认值或 `host_api` 不兼容的包具名 `ape.compatibility`/`ape.manifest` 拒绝。 | `auto-ape` 单测。 |

固定组：`cargo t auto-ape ace-ape`（Windows 排除 Linux/WSL）。

## 7. 验收标准

| ID | owner_stage | 完成条件 |
|---|---|---|
| AC-01 | work | `ape.plugin/v2` 多贡献与激活事件合同通过且 `v1` 兼容无回退。 |
| AC-02 | work | `.apepkg` 打包/解包/签名/撤销及越界、篡改、依赖环负控全通过。 |
| AC-03 | work | `settings` Atom Schema 与 `host_api` 版本门控验证记录完整。 |
| AC-04 | review | 独立复核冻结提交、正/负控证据与 `SD-01`。 |
| AC-05 | merge | `cargo t auto-ape ace-ape` 全绿，快进合入、归档与 worktree/artifacts 清理完成。 |

## 8. 执行步骤

实施前在支持原生 TODO 的环境登记以下 ID；拟使用 `D:/autostack/.wt/lang-1207/`（分支 `plan-1207-dev`）与 `D:/autostack/plan-artifacts/plan-1207/`。

- [ ] T-01 冻结 `ape.plugin/v2`、`settings` Schema 与 `.apepkg` 格式合同
  - owner_stage `work`。AC-01～03，明确 `v1`/`v2` 兼容矩阵、`.apepkg` 二进制头与安全边界。
- [ ] T-02 实现 `ManifestV2`、激活事件索引、依赖解析与 `v1` 兼容层
  - owner_stage `work`。依赖 T-01，修改 `crates/auto-ape/src/{lib.rs,store.rs}`。
- [ ] T-03 实现 `.apepkg` 归档器、`ape.sig/v2` 验签与 CLI `pack-pkg`/`install-pkg`
  - owner_stage `work`。依赖 T-02，修改 `crates/auto-ape/src/{trust.rs,main.rs,tests.rs}`。
- [ ] T-04 独立复审与 `SD-01` 规范沉淀
  - owner_stage `review`。依赖 T-03，AC-04。
- [ ] T-05 门禁验证、合入归档与清理
  - owner_stage `merge`。依赖 T-04，AC-05，`cargo t auto-ape ace-ape` 后按 `wt-guard.ps1` 清理。

## 9. 复审记录

stage: new · PLAN-1207 r1 · outcome: pass（草案登记，Wave II 优先） · next: work（T-01，开工确认后）。

## 10. 待澄清事项

无阻断澄清项；`.apepkg` 采用确定性无压缩归档还是受限 deflate 在 T-01 按确定性哈希最小复杂度冻结。
