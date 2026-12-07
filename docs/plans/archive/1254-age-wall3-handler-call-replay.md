---
plan_id: PLAN-1254
status: archived                # drafting → executing → execution_done → reviewed → archived
feature_name: age-wall3-handler-call-replay
author: []
created_at: 2026-12-07
updated_at: 2026-12-07

# /auto-plan:review 结束时填写：
supersedes_spec_components: [ace-migration/m2-autoui.md#plan-1146-wall3]
new_spec_components: [ace-migration/m2-autoui.md#plan-1254-store-self-calls]
touched_goals: []             # 引用 docs/specs/goals.md 的 GOAL-NNN

affects: [ace-migration/m2-autoui.md]   # 受影响的 specs 路径，如 [auto-lang/vm]
current_step: 5
total_steps: 5
---

# [PLAN-1254] AGE 组件面墙③：store 体内未限定自调用按 store 内联展开

## 变更摘要

PLAN-1146 的 T-04（墙③）原按 2026-11-27 裁定关闭未施工；2026-12-07 用户裁定「施工」。
本计划补上：AGE 组件面（`--source`）回放车道对 **store handler 体内不带限定的自调用**
（015 `notes_store.at` 的 `.SeedVocab()` / `.LoadDraft()` / `.ApplyFilter()`）此前报
`source.age.component-unsupported: handler calls require a declared widget message, same-unit
store method, or checked list operation`（退出 4）。现在把它归一成限定拼写
`Store.<Msg>(…)`，走 PLAN-116/105 既有的 store 内联展开；指向宿主通知的调用保持原样
（handler 缺席、零效果），未声明的调用名仍由墙③的具名拒拦住。

## 目标

- G1：store 自己声明的消息在 store 体内可用 `.Msg(…)` / `Msg(…)` 直接调用（无参/带参、
  嵌套在 if/for/while/try 内），展开后的状态与逐个直接派发等价。
- G2：单 store 与同源多 store 两种形态都与作者手写 `Store.<Msg>(…)` 的结果一致。
- G3：不放宽任何既有边界——未声明调用名、实参数不符、（互）递归、widget 体里对 store
  消息的不限定调用、widget 通道调用、宿主通知调用，行为与施工前一致。
- G4：015 在当前 auto-lang 构建的二进制的 `--source` 入口取得装载级收据（PLAN-1146
  只对 `--project` 有效）。

## 架构方案

改动集中在 `experimental/ace/crates/core/src/source/age_component.rs` 的
`inline_store_decl_with_helpers`：把 store handler 体并入组件之前，新增一遍
`normalize_store_self_calls`——语句位的自由调用 `Msg(…)`，`Msg` 属于本 store 的非 helper
handler 名，且未被形参/局部绑定遮蔽——改写成 `Store.Msg(…)`（接收者是 store 自己的名字）。
紧接着的既有步骤 `tag_qualified_store_calls` 会把它归一成 `store.<Msg>(…)`（多 store 时
方法名带上 Store 名），再由 `expand_store_calls`（PLAN-105 内联，递归深度上限 8）展开。

为什么不改 `inline_self_handler_calls`（PLAN-1216）：它在 store 内联**之后**运行，那时
handler 名已带 `St_` 前缀，而调用名还是作者写的原名；在它那里做匹配需要反向剥前缀，
容易误伤 widget 自己的同名消息。在消息名尚未改写的位置归一，语义最窄。

## 需求分析与背景调查

- 墙③的首次记录：PLAN-1146 逐墙表第③行（回放车道 handler 调用）；015 复核时 `--source`
  首错即此诊断。
- 探针（临时 `plan1254_probe`，已被永久测试取代）在施工前后的对照：

| 形态 | 施工前 | 施工后 |
| --- | --- | --- |
| store 体内 `.Helper()` + `.Bump(2)` | 墙③拒绝 | 通过 |
| store 体内 `S.Helper()`（限定） | 通过 | 通过 |
| 嵌套在 `if`/`for` 里的自调用 | 墙③拒绝 | 通过 |
| 同源两个 store 各自 `.Helper()` | 墙③拒绝 | 通过，与 `A.Helper()` 同形 |
| 未声明 `.Nope()` | 墙③拒绝 | 不变 |
| 自递归 / 互递归 | 深度限具名拒 | 不变 |
| 实参数不符 | 具名拒 | 不变 |
| widget 体 `.Helper()`（store 消息，不限定） | 调用者 handler 缺席 | 不变 |
| widget 通道 `on_done()` / 宿主通知 `notify_host()` | handler 缺席 | 不变 |

## 详细设计

`normalize_store_self_calls(stmts, store_name, store_msgs, bound)`：

- 只看 `ComponentStmt::Call` / `ComponentStmt::Effect` 语句位的 `ExprKind::Call { callee }`。
- `callee.name ∈ store_msgs`（本 store 非 helper 的 handler 名集合）且不在 `bound` 里才改写；
  实参（位置/具名/move）原样搬进 `MethodCall.args`。
- `bound` 初值是当前 handler 的形参名；`Let` 追加，`For` 的循环变量只在循环体内追加。
- 改写成 `ExprKind::MethodCall { recv: Var(store_name), name: callee, args, instance: None }`。

顺序（`inline_store_decl_with_helpers` 内）：`clone` handler → `normalize_store_self_calls` →
`tag_qualified_store_calls` → 改消息名 → `rewrite_store_stmts` → 入 `store_bodies` 与
`node.handlers`。调用方与被调用方的体都取归一后的版本，递归展开时两侧一致。

## 测试设计

永久测试 `experimental/ace/crates/av/tests/cases/plan1254_wall3_self_calls.rs`
（conformance 的 ace-av 组，无窗口）：

- V-03 正例 ①：`Load` 内无参 `.Helper()` + 带参 `.Bump(2)`；派发 `Go` 后 `count == 7`，
  与另开会话直接派发 `St_Helper`、`St_Bump(2)` 的结果相等。
- V-03 正例 ②：自调用嵌套在 `if` 与 `for` 内；循环变量作实参逐个累加。
- V-03 正例 ③：同源两个 store 各有同名 `Helper`，各自自调用，值互不串。
- 等价性：`.Helper()` 与 `S.Helper()` 两种拼写编译出的可观测状态一致。
- V-03 负例 a：未声明 `.Nope()` → `source.age.component-unsupported` 且文案为墙③原句。
- V-03 负例 b：自递归、互递归 → `recursive store calls`。
- V-03 负例 c：实参数不符 → 具名拒（`passes 0 arg(s) … takes 1`）。
- V-03 负例 d：widget 体里不限定地调 store 消息 → 调用者 handler 缺席，派发被拒，零效果。
- V-03 负例 e：widget 通道调用、宿主通知调用 → handler 缺席，派发被拒，零效果。
- 负例 f：形参、`let` 局部量、循环变量遮蔽消息名时不改写（复审后补强）。
- 正例 g：`try` 的 catch 块里同样展开；宿主裸调用与 store handler 同名时宿主优先（复审后补）。

## 验收标准

- AC-01：V-03 永久正反例全部为绿，覆盖上表每一行。
- AC-02：受影响的既有用例不变——`plan105_list_handlers`、`plan116_dynamic_equality`、
  `plan1146_stored_list_reads`、`plan131_event_lists`、`plan981_age_package_av` 与
  `cargo t ace-source` 固定组；`cargo t ace-av` 固定组按 PLAN-1146 的口径记录
  （套件截止 1800 秒，1146 两次未跑完）。
- AC-03：015 用当前 auto-lang 构建的桌面二进制 `--source …/app.at` 装载：退出 0、
  `errors=[]`、首错不再是墙③诊断。取不到二进制时如实记为未验证，不以单元测试充数。
- AC-04：墙③不再是规范缺口——`m2-autoui.md` 的 PLAN-1146 节与 KNOWN-DEBT 相应条目
  改为「PLAN-1254 交付」。

## 执行步骤

- [x] **T-01｜work｜实现**：`age_component.rs` 新增 `normalize_store_self_calls` 并在
  `inline_store_decl_with_helpers` 的 store handler 改名之前调用。验证：探针对照表。
- [x] **T-02｜work｜永久测试**：`cases/plan1254_wall3_self_calls.rs` + 在
  `tests/conformance.rs` 注册；删除临时探针。验证：
  `cargo test --locked --offline -p ace-av --test conformance plan1254_wall3`。
- [x] **T-03｜work｜回归**：`cargo t ace-source`；`cargo test -p ace-av --test conformance`
  定向跑 `plan105_list_handlers|plan116_dynamic|plan1146_stored|plan131_event|plan981_age_package_av`；
  `cargo t ace-av` 固定组（按 AC-02 口径记录）。
- [x] **T-04｜work｜015 `--source` 收据**（已取；**AC-03 未达**，见下）：在组目录加 auto-ui detached 兄弟树，构建
  `ace_node_desktop_window`，跑 015 `--source`。
- [x] **T-05｜review+merge｜独立复审 → 规范沉淀 → 合回 master → 清理**。

## 验证记录（2026-12-07，worktree `lang-1254`，代码提交 `2ba85a1451`）

- **T-02 永久测试**：`cargo test --locked --offline -p ace-av --test conformance plan1254_wall3`
  → 9/9 绿（`targeted.log`）。
- **T-03 定向回归**：`plan105_list_handlers|plan116_dynamic|plan1146_stored|plan131_event|plan981_age_package_av`
  → 83/83 绿。
- **T-03 `cargo t ace-source`** → PASS（`target/test-groups/run-9wbkbdwf`）。
- **T-03 `cargo t ace-av`**（`target/test-groups/run-rhrki8vu`，`ace-av.log`）：**门禁 FAIL，套件截止
  1801.7 s 到期**（`discovery_complete=false`），与 PLAN-1146 两次口径相同。选中 2269、执行 2228、
  未执行 41：
  - 2200 绿；
  - 8 个整组负载下红（`c_provider` 之外的 `crypto_x509_1245`×4、`bits_mathx_fmt_prng_1236_v03`、
    `kv_zip_1064_v03`、`sys_d01_d06_1064::v02_d06_spawn_with_output_av`）隔离重放（nextest
    `--test-threads 2`）**8/8 绿**（`replay_failed.log`）→ 环境归因（墙预算/负载），非代码失败；
    其中 `v02_d06_spawn_with_output_av` 在 KNOWN-DEBT 已登记同类偶发；
  - 20 个 `foreign.prepared` 红（`c_provider_1125`×8、`py_lane_probe_1094`×7、`import_fixture_1148`×5）
    隔离重放仍红，原因是 `parity1093_c.descriptor.json` / `py.descriptor.json` 准备件缺席——与
    KNOWN-DEBT「PLAN-1100 merge 追记」所记**逐族逐条相同**（新建 worktree 的 `--prepare-only` 不含
    foreign provider 准备车道），`scripts/test-groups.toml` 与 master 逐字节相同；既登记环境红，不判本计划；
  - 41 个未执行（httpfile_1147×15、plan108/plan117、net、https 等）补跑 **41/41 绿**（`replay_notrun.log`）。
  - 合计：2269 = 2200 + 8（重放绿）+ 20（既登记环境红）+ 41（补跑绿）；本计划新增 9 例含在 2200 内。
- **T-04 015 `--source` 收据**（组目录 `lang-1254/{auto-lang,auto-ui 90370d19,auto-down,auto-web 5d97406}`）：
  - 二进制：`cargo build --locked --offline -p auto-ui-runtime --features ace-bridge --example
    ace_node_desktop_window` → 3 m 32 s，SHA256
    `b087c6db6bb11ee6af4b2c39c9e259a7f5a43663f8948d9337768d36b7ca0914`；`cargo tree` 核实 ace-core
    解析到 `D:utostack\.wt\lang-1254uto-lang\experimentalce\crates\core`。
  - 入口：`P105_MEM_BACKEND=1 ace_node_desktop_window.exe --source examples/ui/015-notes/src/front/app.at
    --evidence <json> --instances 1 --hold-ms 4000 --min-frames 1`（不带 `--back-origin`、不备真实后端）
    → **退出 4**，`event program compile failed (full: …; states-only: …)`，文案仍是墙③那句
    （`r015-source.log`）。未产出 evidence JSON。
  - **对照**：master 自带二进制（PLAN-1146 所记 SHA `210275e9…`）同入口同参 → **退出 4，同句**
    （`r015-source-master.log`）。
  - **定位（临时探针，已撤，未入库）**：本计划归一在 015 上**零次触发**——015 的 `.SeedVocab()` /
    `.LoadDraft()` / `.ApplyFilter()` 抵达 store 内联时已是 `store.<Msg>(…)`（接收者 `store`），
    由既有限定自调用归一与 PLAN-105 展开覆盖，本就能过。015 在 `--source` 上的首错是
    `notes_store.at` 的 `update_note(.draft_id, …).await`（`St_SelectNote` 体内第一条语句）——
    **store handler 体内对 `use back.api` 后端函数的调用**，属墙③句中的"handler 调用"里**另一类**
    （后端 API，非同组件 handler 自调用）。`Init` 的 `list_notes().await` 位于赋值右值，不经该语句位检查。

**AC-03 未达、G4 未达**：015 `--source` 仍退出 4。本计划的前提（"015 首错即 store 自调用"）是
从 PLAN-1146「原先记的 `.SeedVocab()` 位于 store 自身 handler 体内，本路径尚未到达」**推断**出来的，
没有实测支撑；实测推翻了它。已交付的是 G1–G3：单元源（单文件组件面）上 store 体内不带限定的
`.Msg(…)` 由墙③拒绝变为按 store 内联展开，且边界不变。残余缺口另记 KNOWN-DEBT。

## 复审记录（2026-12-07，独立只读复审子代理，verify-don't-trust）

对象：`2ba85a1451`。结论：实现成立、边界守住，三条 SHOULD-FIX，无阻塞项；三条均已修，
修复提交 `e62ad71ee5`。

| # | 级别 | 发现 | 处置 |
| --- | --- | --- | --- |
| 1 | SHOULD-FIX | `normalize_store_self_calls` 的 `Try` 分支只走 `body`，catch 块漏遍历，与 G1「try 内」不符 | 拆出 `Try { body, catch }` 两体都走；加正例 g |
| 2 | SHOULD-FIX | 原 ④f 的 `Run` 体内没有语句位调用，`bound` 逻辑从未被执行到——没有遮蔽逻辑的实现也能过全部 9 例 | 改为形参/`let`/循环变量三例，每例都有语句位调用且结果可区分 |
| 3 | SHOULD-FIX | 宿主裸调用（`console_log` 等）在施工前按宿主调用放行；store 恰有同名 handler 时会被改写成自调用——唯一一类「施工前能编译、施工后行为变」的程序 | 条件加 `!widget_host_ops::is_bare_callee`，宿主优先；加正例 g 的后半 |
| — | OK | 遮蔽逻辑本身、`self_msgs` 取 handler 而非 message（无体的声明消息保持墙③拒）、多 Store 与深度限、其余 8 例非空测、无残留探针/调试输出、计划设计与代码一致 | — |

复审后的复验（`e62ad71ee5`）：`plan1254_wall3` **10/10**；定向回归
`plan105_list_handlers|plan116_dynamic|plan1146_stored|plan131_event|plan981_age_package_av` **96/96**
（`targeted2.log`）；`cargo t ace-source` **PASS**（`ace-source2.log`）。`cargo t ace-av` 整组未在修复
提交上重跑（30 分钟套件）；修复只增加 catch 遍历与一个收紧条件，二者的行为由 10 例直接覆盖。

格式：`cargo fmt --check` 对 `age_component.rs` 与同目录文件本就有大量既有差异，本仓未把 fmt 作为
门禁，未整文件格式化。新增代码无编译警告。

## 完成摘要

- **交付**：AGE 单元源组件面上，store handler 体内不带限定的 `.Msg(…)` 自调用按 store 内联展开
  （`normalize_store_self_calls`）；永久测试 `plan1254_wall3_self_calls.rs` 10 例。
- **未达**：AC-03 / G4——015 `--source` 仍退出 4。本计划的前提被实测推翻：015 卡在后端 API 调用，
  不是自调用。残余缺口登记 KNOWN-DEBT **D-1254-01**（OPEN，需设计裁定）。
- **AC-01** 达（10/10，覆盖对照表每一行，含补强的 catch/遮蔽/宿主优先）。
- **AC-02** 达：定向 96/96、`ace-source` PASS；`ace-av` 按 1146 口径记录——截止 1801.7 s，
  2200 绿 + 8 重放绿 + 20 既登记环境红 + 41 补跑绿，整组门禁 FAIL。
- **AC-04** 达：`m2-autoui.md` PLAN-1146 节已更新，KNOWN-DEBT 已登记残余。

## 待澄清事项

- D-1254-01 需要用户裁定：回放车道上的后端 API 调用是接入后端提供方（`--back-origin` / merged
  拓扑），还是把含后端调用的 store handler 判为需真实后端而整段缺席。

## 待澄清事项

合入 master：merge 提交 `b0b1333f6a`（`--no-ff`，分支提交 `2ba85a1451` + `e62ad71ee5`）。
