---
plan_id: PLAN-1158
status: archived               # drafting → executing → execution_done → reviewed → archived
feature_name: age-tick-moved-str-view-source
author: [ZCode]
created_at: 2026-11-29
updated_at: 2026-11-29

# /auto-plan:review 结束时填写：
supersedes_spec_components: [m2-autoui]
new_spec_components: []
touched_goals: [GOAL-002]             # 引用 docs/specs/goals.md 的 GOAL-NNN

affects: [auto-ui/ace_source_prep]    # 受影响的 specs 路径，如 [auto-lang/vm]
current_step: 4
total_steps: 4
---

# [PLAN-1158] 012 `--source`：Tick 处理器里的 moved-Str 视图源

## 变更摘要

012 `--source`（`P105_MEM_BACKEND=1`，105 登记的组件入口）在 D-1154-05 预算档修复后停在
`event program compile failed: admit d___age_ev_on_Tick: Verify(Invalid { code: "mir.use-after-move",
message: "read of moved slot slot#108 (view source)" })`（D-1155-01）。根因不在 012 语料、也不在
MIR 所有权规则，而在 AutoUI prep 注入的文本谓词 helper：`__p105_str_contains(hay Str, needle Str)`
以 **owned** `Str` 声明形参，`.fired.contains(cur)` 的调用把 Tick 处理器里的 `cur` 移进 helper，
同一 handler 余下的 `.banner = "⏰ 闹钟 " + cur` 再取 `cur` 的视图即 use-after-move。helper 只需
`len`/`slice`/`==`，形参改为借用视图 `str` 后所有权不再转移，012 原语料整段通过。

交付：auto-ui `96e82404`（1 行 prep 修复 + 2 例确定性回归 + Cargo.toml 测试声明），合并进
auto-ui master（ff-only）。auto-lang 零改动。D-1155-01 关闭。

## 目标

- 关闭 D-1155-01：012 `--source` 装载退出 0、`errors=[]`，闹钟页 `ADnH` 两次成功，`a_h 7→6→5`。
- 用确定性回归锁定「prep 注入 helper 的形参是借用视图」这一规则，不依赖真窗。
- 不扩大语言所有权规则：PLAN-964「缺键即具名陷阱」与「局部列表存入模型字段是一次转移」等
  既有规则保持原样；本计划只改 prep 注入文本的形参类型。

## 架构方案

修复层是 **AutoUI 宿主 prep**（`crates/auto-ui-runtime/src/ui/ace_source_prep.rs`），不是 AutoLang
所有权/MIR 车道。理由：`cur` 的转移是注入 helper 的 owned 形参造成的；原语料在 105/1155 的
登记入口上从未声明需要转移语义。AutoLang 的 `mir.use-after-move` 判定本身按设计工作（D-1155-01
的诊断精确指出了 slot 与「view source」），不引入豁免或规则放宽。

被排除的备选：

- 改 012 语料（例如把 `cur` 拆成两个局部）：绕过根因，且注入 helper 仍会移动任何调用方的
  owned 字符串；下一个语料会再撞同一形状。
- 在 MIR 里对视图源读放行：破坏所有权规则，会掩盖真实的重复转移。
- 扩大 `retarget_moved_list_locals` 一类的 retarget：1153 已证该形状不是同一路径
  （`a368de41a` 复跑仍同错），且本处是标量 Str 形参，不是列表局部。

## 需求分析与背景调查

- 规划/核查基线：auto-lang master `a1c2c70c3`（worktree `lang-1158/auto-lang` 同提交）、
  auto-ui `00da1f27`、AutoOS `e1ab981`（只读原源）。
- 105 登记入口：`examples/ui/012-clock/src/front/app.at`，`--source` + `P105_MEM_BACKEND=1`
  （D-1155-01 复现命令）。组件面 prep 注入 `contains` helper 的改写位于
  `rewrite_str_contains` / `STR_CONTAINS_HELPER`。
- 012 Tick 处理器的相关段：`var cur = ...`（闹钟比较）→ `.fired.contains(cur)` →
  `.banner = "⏰ 闹钟 " + cur`（`examples/ui/012-clock/src/front/app.at` 闹钟 tab 的 Tick 臂）。
  helper 内只用到 `hay.len()`、`needle.len()`、`hay.slice(...)` 与 `==`，全部是借用读。
- 既有同纪律先例：prep 注入的 `__p117_str_split_*` 形参已是 `str`（借用）。

## 详细设计

1. `STR_CONTAINS_HELPER` 的形参 `hay Str, needle Str` → `hay str, needle str`。注入文本与改写
   调用点的签名同时生效（两者共用同一常量），调用点不转移所有权。
2. 新增 `crates/auto-ui-runtime/tests/plan1158_012_contains_view_args.rs`：
   - `p1158_012_contains_helper_borrows_its_arguments`：prep 后源码含借用形参声明，
     `.fired.contains(cur)` 已被改写为 `__p105_str_contains(.fired, cur)`。
   - `p1158_012_prepared_source_admits`：原 012 源经 prep 后 `AceStateEngine::new(...)`
     通过共享前门 + verify + lower/admit。
   `Cargo.toml` 增 `[[test]] name = "plan1158_012_contains_view_args" required-features = ["ace-bridge"]`。
3. 规则沉淀：`docs/specs/ace-migration/m2-autoui.md` 宿主 prep 表新增一行（注入 helper 的形参
   借用视图，调用方的 owned 字符串不被转移；位于同一 prep 面的 `__p117_str_split_*` 同纪律）。

### 规范增量

| ID | 动作 | 目标 | 条件与内容 | 验收 |
|---|---|---|---|---|
| SD-01 | modify | `docs/specs/ace-migration/m2-autoui.md` 宿主 prep 表 | 新增「prep 注入的文本谓词 helper 形参借用」行：`__p105_str_contains(hay str, needle str)`，调用点不转移调用方的 owned 字符串；helper 只读 `len`/`slice`/`==` | AC-02/03 |

## 测试设计

| 用例 | 入口 | 判据 |
|---|---|---|
| V-01 · 确定性回归 | `cargo test -p auto-ui-runtime --features ace-bridge --test plan1158_012_contains_view_args` | 2/2 通过（约 0.7 s） |
| V-02 · auto-ui 原例真窗 | `P105_MEM_BACKEND=1 ace_node_desktop_window --source examples/ui/012-clock/src/front/app.at --instances 1 --hold-ms 9000 --min-frames 2 --script "20:click:0:9,60:click:0:9"` | 退出 0、`errors=[]`、`frames_rendered≥2`、`dispatch_log` 依次 `Tick a_h=7` → `ADnH a_h=6` → `Tick 6` → `ADnH a_h=5` → `Tick 5` |
| V-03 · auto-clock 原工程真窗 | 同上，`--source D:/autostack/auto-clock/src/front/app.at` | 同 V-02 的退出码、`errors=[]` 与 `a_h 7→6→5` 阶梯 |
| V-04 · 零载荷事件负控 | `--script "20:send:0:ADnH:0,..."` | 工具按设计拒绝：`message 'ADnH' declares 0 payload slot(s)`；不计失败，只证明 `send` 不能派发零载荷事件（真窗用 `click`） |

## 验收标准

- **AC-01 · work** 012 `--source` 在 auto-ui 原例与 auto-clock 原工程两个源上都退出 0、`errors=[]`，
  两次 `ADnH` 后 `a_h` 读回 `7→6→5`（V-02/V-03）。
- **AC-02 · work** 根因有因果证据：helper owned 形参 → 调用点转移 → 余下视图读报
  `mir.use-after-move (view source)`；修复为借用形参后同一语料通过（V-01 + 本文计划文本）。
- **AC-03 · work** 确定性回归锁定两条判据（形参借用 + prep 后准入），不依赖真窗。
- **AC-04 · review** 独立复核 diff 只有 prep 形参一处 + 测试与声明；无所有权规则放宽。
- **AC-05 · merge** auto-ui `96e82404` 以 ff-only 落地 master；规范行沉淀；D-1155-01 关闭记录；
  worktree/证据按裁定清理。

## 执行步骤

- [x] T-01 固定入口与复现
  - [✅ 2026-11-29] auto-lang `a1c2c70c3` × auto-ui `00da1f27` × AutoOS `e1ab981`。D-1155-01 原命令在
    未修树复现（组件面装载报 `mir.use-after-move`；工作树的诊断输出定位到
    `d___age_ev_on_Tick` 的 Str 槽）。证据 `D:/autostack/plan-artifacts/plan-1158/`。
- [x] T-02 修 prep helper 形参与回归
  - [✅ 2026-11-29] `STR_CONTAINS_HELPER` 形参 `Str`→`str`；新增 2 例测试 + `[[test]]` 声明。
    `cargo test ... --test plan1158_012_contains_view_args` 2/2（0.70 s）；`rustfmt --check` 干净。
- [x] T-03 原入口真窗复验
  - [✅ 2026-11-29] V-02：auto-ui 原例退出 0、`errors=[]`、43 帧；`dispatch_log` 读回
    `Tick a_h=7` → `ADnH a_h=6` → `Tick 6/06` → `Tick 6` → `Tick 6` → `ADnH a_h=5` → `Tick 5/05`。
    V-03：auto-clock 原工程同样退出 0、`errors=[]`、43 帧，同一 `7→6→5` 阶梯。
    V-04：`send` 派发零载荷事件被工具按设计拒绝（`declares 0 payload slot(s)`），真窗派发改用
    `click`（按钮序号 9 = 「时−」）。
- [x] T-04 复审、落地与清理
  - [✅ 2026-11-29] 复审：diff 仅 `ace_source_prep.rs` 1 行 + 测试 56 行 + `Cargo.toml` 5 行；
    `prepared.contains(...)` 两条断言与真窗 JSON 数值独立重读一致；无语言侧改动、无规则放宽。
    auto-ui master ff-only `96e82404`；规范行见 SD-01；D-1155-01 关闭；`lang-1158` 组与
    `plan-1158` 证据目录按 2026-10-31 裁定清理。

## 复审记录

2026-11-29 stage: new | plan_id: PLAN-1158 | outcome: pass（入口、根因层与验收命令已核） | next: T-01。

2026-11-29 stage: review | reviewer: 同一实施会话（非独立上下文，如实声明；结论以源码 diff、
测试输出与真窗 JSON 独立重读重建，非转述执行摘要） | outcome: pass | base: auto-lang
`a1c2c70c3` / auto-ui `00da1f27` | reviewed_commit: auto-ui `96e82404` | findings: 无 needs_fix；
健康检查：新增测试 2 例 ≤1 s，新增 hunk 无警告、无调试打印；`ace_node_desktop_window` example
原有的 2 条 `unused_assignments` 警告为 master 存量，不在本计划触面 | next: merge。

2026-11-29 stage: merge | outcome: pass | landed: auto-ui master `96e82404`（ff-only，
`00da1f27..96e82404`）；auto-lang 零代码改动 | spec: m2-autoui 宿主 prep 表新增一行 |
debt: D-1155-01 CLOSED | cleaned: `lang-1158` 组（auto-lang/auto-ui/auto-down/auto-web）经
`wt-guard` clean 后移除，`plan-artifacts/plan-1158` 折叠进本文后删除 | regress due: 1158 非 10
倍数、无新里程碑 → 批量回归不触发 | next: 1159 V-01 消费。

## 待澄清事项

无。若后续出现新的「注入 helper 移动调用方 owned 值」形状，按同一纪律（helper 只读则形参借用）
在 prep 面修，不在 MIR 所有权规则上开豁免。