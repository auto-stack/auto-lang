---
plan_id: PLAN-1146
status: executing               # drafting → executing → execution_done → reviewed → archived
feature_name: AGE 组件面 015-notes 原样 AV 回放补证
author: []
created_at: 2026-11-26
updated_at: 2026-11-26
plan_revision: 1
depends_on: [PLAN-985, PLAN-105, PLAN-1071]

# /auto-plan:review 结束时填写：
supersedes_spec_components: []
new_spec_components: []
touched_goals: [GOAL-002]

affects: [auto-av, ace-migration]
current_step: 0
total_steps: 7
---

# [PLAN-1146] AGE 组件面 015-notes 原样 AV 回放补证

## 变更摘要

2026-11-26。承接 [AutoUI PLAN-105](../../../auto-ui/docs/plans/archived/105-autoui-u03-local-interactive-apps-av-vue.md) 的具名债务与 [PLAN-985](985-ace-m2-certification.md) r36 W1 对账的 D-985-W1-01。用户裁定（2026-11-26）：015-notes 留在 W1 分母，新开 AutoLang 实现刀补证，不带债务签发 `UI-W1-AV`。

本计划只做规划，未实现、未建树、未运行。开工须等用户对本文确认。

## 目标

让原样 `auto-ui/examples/ui/015-notes/src/front/app.at`（源零改动）在 `ace_node_desktop_window` 装载并回放六 handler 链（Init/新建/编辑/筛选/置顶/删除），frames≥1、errors=0，补上 U03 的 015 AV 行。

非目标：改 015 源；A2Vue/浏览器腿（105 已绿）；其余 W1 缺收据行（归 AutoUI U 组后继计划，D-985-W1-02）。

## 需求分析与背景调查

[PLAN-985 §5「W1 AV 收据对账」](985-ace-m2-certification.md)在 auto-ui 主检出二进制（2026-11-26 13:50 构建）上的实测，四个入口均退出 4：

| 入口 | 开关 | 首个阻断 |
|---|---|---|
| `--source`（组件面） | 无 | `source.age.component-unsupported: the component slice supports int/i32/bool/str/f32 model fields; field st_notes is []Note` |
| `--source` | `P105_MEM_BACKEND=1` | 同上 |
| `--project`（包面） | 无 | `source.age.back-api: …/src/back/api.at: unsupported checked signature for toggle_pin` |
| `--project` | `P105_MEM_BACKEND=1` | 同上 |

三道墙按遇到顺序：

1. **组件事件会话运行时不收列表 model 字段**。`experimental/ace/crates/core/src/source/age_component.rs:3280` 的源侧检查已放行 `[]T`/`[N]T`/`List`，同文件 `:7074` 的事件程序面仍只收五种标量，诊断落在后者。
2. **包面 `back.api` 不收可选返回签名**。门在 auto-ui `crates/auto-ui-runtime/src/ui/ace_back_api.rs`（及 `ace_back_api_legacy.rs`）：`pub fn toggle_pin(id int) ?Note` 报 `unsupported checked signature`。105 当时用 `P105_MEM_BACKEND=1` 把内存后端内联成 remove/insert shim 绕过该面，对 015 无效。
3. **场景重放车道拒 handler 间调用**。`.Init` 体内的 `.SeedVocab()` 是通道调用，`age_component.rs:6005` 一带按「通道调用=宿主通知效应，重放车道无宿主」fail-closed（PLAN-980 #6p）。这是 105 §9 记的原阻断，前两道墙放行后仍会遇到。

既有可复用件：105 交付的 store 内联（`m2-autoui.md` §16.1，`store.<Msg>(args)` 展开为 handler 体）、PLAN-106 的 typed-list 写面、PLAN-116/121 的跨单元 Store、PLAN-120 的受检 `actions` 成员槽。三道墙各自该走「能力补齐」还是「既有机制的接线/内联」，T-01 逐个定。

## 架构方案

AutoLang 维护共享语义与 AV 运行时；auto-ui 维护 `back.api` 受检签名门与 prep 内联。原源、独立预期和 105 的 AV 桥命令不变。共享写面按现有 owner 串行，变化时重验实际受影响的 105/106/116/121/120 用例。

## 详细设计

| 墙 | 落点（拟） | 不变量 |
|---|---|---|
| ① 列表 model 字段进事件程序 | `age_component.rs` 事件程序编译面；`experimental/ace/crates/av/src/component_event_sessions.rs` | 元素类型走 105/106 的 typed-list 语义；不支持的元素形状继续具名拒，不静默降级 |
| ② `?T` 返回签名 | auto-ui `ace_back_api.rs` 的签名准入（本计划在 auto-ui 侧的最小改动，或交 AutoUI 后继计划——T-01 定） | `nil`/缺失与值区分；错误路径不回退旧 VM |
| ③ 回放车道 handler 调用 | `age_component.rs` 场景重放车道的 `channel_calls` 分支 | 同组件内无参/带参 handler 调用按 105 的 store 内联同法展开；指向宿主通知（外部通道）的调用保持具名拒；零效果部分重放仍禁止 |

## 测试设计

| Case | 判据 |
|---|---|
| V-01 列表 model 字段 | 含 `[]T` model 字段的组件经 `--source` 装载并读写；元素形状不支持时具名拒；标量与 105 的 LIST_FIELD_VIEW 用例不变 |
| V-02 `?T` 签名 | `?Note` 返回的函数在包面准入，`nil` 与值分别读回；不支持的签名仍具名拒 |
| V-03 handler 调用回放 | 同组件 handler 调用展开后状态与直接派发等价；宿主通道调用仍拒且零效果 |
| V-04 015 六 handler 链 | 105 附录命令（`ace_node_desktop_window.exe --source <app.at> --evidence <out> --instances 1 --hold-ms 2000 --min-frames 1`，必要时 `--project`）在当前源上 frames≥1、errors=0，Init/新建/编辑/筛选/置顶/删除各有独立预期 |
| V-05 回归 | `cargo t ace-source ace-av` 及受影响的 105/106/116/121/120 用例；首次红/重放绿分列 |

职责组在 T-01 按实际改动面确认；AG 线只跑受影响文件（2026-10-28 裁定）；窗口回放单实例。固定组命令本轮未运行。

## 验收标准

| ID | 标准 |
|---|---|
| AC-01 | 三道墙各有永久正反例，诊断可区分 |
| AC-02 | 015 原样源六 handler 链回放收据入 985 §5 与 `m2-autoui.md` §14，D-985-W1-01 关闭 |
| AC-03 | 原源零改动；无旧解释回退；同树冻结独立复审后落主 |

## 执行步骤

- [ ] **T-01｜work｜冻结三道墙的最小复现与落点**。在 worktree `D:/autostack/.wt/lang-1146/auto-lang`（跨仓时 `bash scripts/new-wt-group.sh lang-1146 --branch plan-1146-dev`）内，对每道墙取 015 的最小片段，读通门代码，定「补能力 / 接线 / 内联」及各墙的仓归属。
- [ ] **T-02｜work｜墙①**：列表 model 字段进事件程序编译面与运行时。
- [ ] **T-03｜work｜墙②**：`?T` 返回签名准入（auto-ui 侧，或交 AutoUI 后继计划并在此记录）。
- [ ] **T-04｜work｜墙③**：回放车道同组件 handler 调用展开，宿主通道调用保持拒。
- [ ] **T-05｜work｜V-04 实跑**：015 六 handler 链回放与回归组。
- [ ] **T-06｜review｜独立复审**：逐项核 AC-01..03、反例与实际 diff。
- [ ] **T-07｜merge**：落主、规范沉淀、归档清理，向 985 交 W1 行。

## 复审记录

## 待澄清事项

- 墙②的仓归属：`ace_back_api` 的签名门在 auto-ui。本计划动 auto-ui 最小面，还是整面交 AutoUI U 组后继计划，T-01 后请用户定。
- 墙③的边界：`store.<Msg>(args)` 已由 105 内联；`.Init` 里这类调用是否同一机制可直接覆盖，T-01 核实后再定是否需要新语义。


2026-11-26 stage: work | plan_id: PLAN-1146 | plan_revision: r1 | round: 1 | from: drafting | to: work | status: executing | outcome: pass（用户确认计划并授权开工到 T-05；墙②由本计划在 auto-ui 侧做最小改动）| worktree: D:/autostack/.wt/lang-1146/{auto-lang,auto-ui,auto-down} | branch: plan-1146-dev×2 | base: auto-lang `19de9ab7b` / auto-ui `1e004fc3` | next: T-01
