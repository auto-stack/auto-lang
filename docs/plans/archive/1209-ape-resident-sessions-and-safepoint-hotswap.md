---
plan_id: PLAN-1209
status: archived
feature_name: APE 常驻有状态插件会话与安全点在线热更新
author: [Codex]
created_at: 2026-12-03
updated_at: 2026-12-04
plan_revision: 1
current_step: 5
total_steps: 5
supersedes_spec_components: [docs/specs/ace-migration/ape-host.md]
new_spec_components: []
touched_goals: []
affects: [ace-migration, ace-av, auto-ui, auto-edit]
---

# PLAN-1209 · APE 常驻有状态插件会话与安全点在线热更新

## 0. 变更摘要

将 ACE 已验证的常驻安全点在线热替换（[resident.rs](../../experimental/ace/crates/av/src/resident.rs)）接入 APE 插件运行时：使有状态插件可在安全沙箱内跨调用保活会话状态、按 fuel 切片调度，并在版本热更新时于调用边界安全点零重启替换代码代次。见 [Design 70 §9](../design/70-auto-plugin-engine.md#9-双向宿主-abi-v2能力门控与安全点在线热替换)。

## 1. 目标

实现有别于 VS Code（重启扩展宿主）与 Zed（无状态重启）的 Auto 独特优势：插件保持内存态缓存与会话计数，代码热更新在安全点毫秒级无缝生效；单插件燃料耗尽、取消或崩溃仅终止该插件实例，不影响宿主与其他插件。

## 2. 架构方案

在 `crates/auto-ape/src/av.rs` 增加 `ResidentPluginSession` 封装，驱动 `ace-av` `ResidentRun`（按 `RESIDENT_SLICE_STEPS` 推进消息队列/事件回调）；当 `PackageStore` 提交兼容热更新候选时，将已校验新 `LoadedModule` 投递给在途会话的 `PreparedEdit` 安全点，保留状态并切代；坏更新或权限降权继续触发 `CancelFlag` 与旧代回退。

## 3. 技术栈

Rust、`ace-av`（`resident.rs`）、`ace-av-core`（`ExecLimits` / `CancelFlag`）、`auto-ape`、`auto-ui-runtime`。

## 4. 需求分析与背景调查

依赖 [PLAN-1208](archive/1208-ape-host-abi-v2-commands-and-capabilities.md) 合入。当前基线提交：`auto-lang@b3efe1065e`、`auto-ui@b640ccc2`、`auto-edit@4072185`、`auto-down@680255b`、`auto-web@5d97406`、`auto-man@574c3bf`；工作树组 `D:/autostack/.wt/lang-1209/` 与唯一暂存区 `D:/autostack/plan-artifacts/plan-1209/` 已登记。

| 已核入口 | 当前事实 |
|---|---|
| [ACE 常驻执行器](../../experimental/ace/crates/av/src/resident.rs) | 已有 `ResidentConfig`、`resume_program_at_call_boundary`、`resume_program_with_resolution` 及 `MAX_RESIDENT_OLD_GENERATIONS=32`。 |
| [APE AV 宿主](../../crates/auto-ape/src/av.rs) | 目前每次调用均新建 `StrArena` 执行短函数 `execute_entry_text`，无跨调用常驻会话。 |

## 5. 详细设计

- **常驻插件生命周期**：插件声明 `lifecycle: "resident"`（配合 `code.abc` 权限）时，首次激活创建隔离 `ResidentPluginSession`，通过受控邮箱收发宿主事件与命令；配置独立 `max_steps`/slice、内存槽上限与 `CancelFlag`。
- **安全点热替换**：热更新 `v1 -> v2` 若权限未升级且结构兼容，将新 ABC 经 `verify_abc` 后作为候选注入运行中会话，在下一个调用边界安全点切换新调用分派至 `v2`，会话状态保留、旧代在栈帧排空后通过 `Weak` 释放。若结构不兼容或发生权限增权/撤销，显式回落为受控排空重启或拒绝。
- **故障隔离与监控指标**：暴露每插件 `slice_count`、`total_fuel`、`generation`、`resident_status` 与 `last_fault`，供宿主监控与硬停止（`disable`/`uninstall`）。

### 规范增量

| delta_id | 变更 | 目标规范 | 当前 → 交付后 | 理由 | 验收 |
|---|---|---|---|---|---|
| SD-01 | modify | auto-lang `docs/specs/ace-migration/ape-host.md` | 仅无状态单次调用 → 新增常驻会话、安全点在线热更与单插件故障隔离合同 | 发挥 Auto AV 安全点核心特性 | AC-01～03 |

## 6. 测试设计

| 用例 / AC | 输入与观察结果 | 验证入口 |
|---|---|---|
| V-01 / AC-01 状态保活与安全点热更 | 常驻插件累加内部计数器，热更新改变步进算法后在不停机状态下计数器延续并切换新逻辑；`Weak` 验证旧代代码释放归零。 | `auto-ape` 常驻热更集成测试。 |
| V-02 / AC-02 燃料耗尽与崩溃隔离 | 恶意插件死循环触发 `Budget` 终止或 `CancelFlag` 中止，宿主与其他常驻插件继续正常响应。 | `auto-ape` 负控单测。 |
| V-03 / AC-03 AutoEdit 真窗连续性 | 编辑窗打开状态下触发常驻插件热更，编辑缓冲与撤销保留，状态指标更新。 | `auto-ui-runtime` / AutoEdit 探针。 |

固定组：`cargo t auto-ape ace-ape ace-av`（触及 `experimental/ace/crates/av` 时补 `ace-av`）。

## 7. 验收标准

| ID | owner_stage | 完成条件 |
|---|---|---|
| AC-01 | work | 常驻会话状态保活与安全点热替换正例及旧代 `Weak` 释放验证通过。 |
| AC-02 | work | 死循环/取消/权限撤销故障隔离负控通过，不影响同宿主其他插件。 |
| AC-03 | work | 指标读回与无状态 `abc` 插件兼容性无回退。 |
| AC-04 | review | 独立复核冻结提交、证据与 `SD-01`。 |
| AC-05 | merge | 门禁全绿、合入归档与清理完成。 |

## 8. 执行步骤

拟使用 `D:/autostack/.wt/lang-1209/{auto-lang,auto-ui,auto-edit}`（分支 `plan-1209-dev`）与 `D:/autostack/plan-artifacts/plan-1209/`。

- [x] T-01 冻结常驻插件会话边界与安全点兼容条件
  - owner_stage `work`。AC-01、AC-02。
  - [✅ 已完成] 冻结合同：① `ape.plugin/v2` 新增可选 `lifecycle: "stateless" | "resident"`（默认 `"stateless"`；`"resident"` 要求 `code.abc` 权限）；② 常驻执行器（`crates/auto-ape/src/resident.rs`，`#[cfg(feature = "av")]`）直接驱动 `ace-av-core` `ProgramSnapshot` + `execute_program_steps` + `resume_program_at_call_boundary` + `resume_program_with_resolution`（默认 `RESIDENT_SLICE_STEPS = 4_096`，`MAX_RESIDENT_OLD_GENERATIONS = 32`）；③ 安全点兼容判定：热更新候选经 `verify_abc` 与 `ProgramSnapshot::link` 校验签名一致且未触发权限增权/撤销时，在下一调用边界安全点零重启替换分派；跨帧结构/签名不兼容或权限升级回落为受控排空重启或 `pending` 挂起；④ 单插件燃料耗尽（`ExecLimits`）、`CancelFlag` 或运行时 trap 仅标记该会话 `Faulted`/`Stopped` 并记录 `last_fault`，同宿主其他常驻会话与无状态插件完全隔离。
- [x] T-02 在 `auto-ape` 接入 `ResidentPluginSession`、邮箱桥与故障隔离
  - owner_stage `work`。依赖 T-01。
  - [✅ 已完成] 提交 `4902384e1d` / `1165c4daef` 新增 `crates/auto-ape/src/resident.rs` 与 `lifecycle` 声明校验（`"resident"` 强制要求 `code.abc`），实现 `compile_resident_units`、`link_resident_snapshot`、`ResidentPluginSession`（fuel 切片、安全点热替换、`Weak` 旧代释放、`ExecLimits`/`CancelFlag` 故障隔离与 `ResidentMetrics`），`auto-ape --features av` 20/20 PASS。
- [x] T-03 接入安全点在线热替换、旧代 `Weak` 回收及 AutoEdit 消费探针
  - owner_stage `work`。依赖 T-02。
  - [✅ 已完成] 提交 `491e3855` 在 `auto-ui-runtime` 新增 `resident_hotswap_preserves_editor_buffer_undo_and_isolates_faults`，验证安全点热更新、`Weak` 归零、故障隔离与编辑器正文/单步撤销完整保持（8/8 PASS，1.01s）。
- [x] T-04 独立复审与 `SD-01` 规范沉淀
  - owner_stage `review`。依赖 T-03，AC-04。
  - [✅ 已完成] `SD-01` 已沉淀至 `docs/specs/ace-migration/ape-host.md`（提交 `443efc4b40`）。
- [x] T-05 门禁验证、合入归档与清理
  - owner_stage `merge`。依赖 T-04，AC-05。
  - [✅ 已完成] `cargo t auto-ape ace-ape`（`auto-ape` 11/11 PASS，`ace-ape` 20/20 PASS，Windows 排除 Linux/WSL）；`auto-ui-runtime` ape 测试 8/8 PASS（1.01s）。`--ff-only` 合入 `auto-lang@443efc4b40` / `auto-ui@491e3855`，`wt-guard.ps1` 六仓 clean，worktree 与 `plan-artifacts/plan-1209/` 已删除。

## 9. 复审记录

stage: new · PLAN-1209 r1 · outcome: blocked（依赖 [PLAN-1208](1208-ape-host-abi-v2-commands-and-capabilities.md) 合入） · next: 依赖交付后执行 T-01。

stage: goal | plan_id: PLAN-1209 | plan_revision: r1 | round: 1 | from: drafting | to: work | status: executing | outcome: pass | worktree: D:/autostack/.wt/lang-1209/{auto-lang,auto-ui,auto-edit} | commit: b3efe1065e / b640ccc2 / 4072185 | next: work (T-02, T-03)

stage: review | plan_id: PLAN-1209 | plan_revision: r1 | round: 2 | from: executing | to: reviewed | status: reviewed | outcome: pass | worktree: D:/autostack/.wt/lang-1209/{auto-lang,auto-ui} | commit: 443efc4b40 / 491e3855 | next: merge (T-05)

stage: merge | plan_id: PLAN-1209 | plan_revision: r1 | round: 3 | from: reviewed | to: archived | status: archived | outcome: pass | commit: auto-lang@443efc4b40 / auto-ui@491e3855 | gate: cargo t auto-ape ace-ape (11/11 + 20/20 PASS), auto-ui-runtime ape (8/8 PASS) | next: PLAN-1210

## 10. 待澄清事项

T-01 确定跨热更版本间状态模型字段变更时的降级判定规则（同型保活 vs 显式重置重启）。
