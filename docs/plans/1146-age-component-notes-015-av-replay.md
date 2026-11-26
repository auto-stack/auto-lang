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
2. **包面 `back.api` 不收 PATCH 与文本列表请求体（T-01 更正；原记为「不收可选返回签名」）**。门在 auto-ui `crates/auto-ui-runtime/src/ui/ace_back_api.rs` 的 `write_binding`：`?T` 顶层可选返回早已支持；`toggle_pin` 报 `unsupported checked signature` 是因为方法为 PATCH，`update_tags(id int, tags []str)` 另因请求体列表参数被拒。语言侧 `Http.patch_json` 已在受检闭集内。105 当时用 `P105_MEM_BACKEND=1` 把内存后端内联成 remove/insert shim 绕过该面，对 015 无效。
3. **场景重放车道拒 handler 间调用**。`.Init` 体内的 `.SeedVocab()` 是通道调用，`age_component.rs:6005` 一带按「通道调用=宿主通知效应，重放车道无宿主」fail-closed（PLAN-980 #6p）。这是 105 §9 记的原阻断，前两道墙放行后仍会遇到。

既有可复用件：105 交付的 store 内联（`m2-autoui.md` §16.1，`store.<Msg>(args)` 展开为 handler 体）、PLAN-106 的 typed-list 写面、PLAN-116/121 的跨单元 Store、PLAN-120 的受检 `actions` 成员槽。三道墙各自该走「能力补齐」还是「既有机制的接线/内联」，T-01 逐个定。

## 架构方案

AutoLang 维护共享语义与 AV 运行时；auto-ui 维护 `back.api` 受检签名门与 prep 内联。原源、独立预期和 105 的 AV 桥命令不变。共享写面按现有 owner 串行，变化时重验实际受影响的 105/106/116/121/120 用例。

## 详细设计

| 墙 | 落点（拟） | 不变量 |
|---|---|---|
| ① 列表 model 字段进事件程序 | `age_component.rs` 事件程序编译面；`experimental/ace/crates/av/src/component_event_sessions.rs` | 元素类型走 105/106 的 typed-list 语义；不支持的元素形状继续具名拒，不静默降级 |
| ② PATCH 方法与 `[]str` 请求体参数 | auto-ui `ace_back_api.rs` 的 `write_binding`（用户裁定：本计划在 auto-ui 侧做最小改动） | 不支持的签名形状继续具名拒；错误路径不回退旧 VM |
| — Store 声明预筛误判（T-01 新发现） | auto-lang `experimental/ace/crates/core/src/source/packages.rs` 的 `declares_age_store` | 只把行首 `store` 当声明；注释里的「store」不再触发 Store 投影 |
| ④ 用户声明的 `view fn`（T-01 新发现） | `sidebar.at` 的 `view fn NoteRow(note: Note, active: bool)`；AGE 语法与核心均无此声明。全部示例里只有 015 在真正使用 | 包面 prep 在调用点内联：形参换成实参表达式，未覆盖的名字（调用方循环变量）原样保留 |
| ⑤ 兄弟单元声明的组件包未装配（T-01 新发现） | `ace_node_desktop.rs` `load_front_package` 只从入口单元收集 `use { package: }`；`editor.at` 的 `tag_input` 不进包单元 | 逐个应用单元收集并装配 |
| ⑥ 组件包 handler 的带载荷子事件派发（T-01 新发现，**未动**） | `packages/tag-input/tag_input.at` 里发 `."changed"(json.stringify({ … }))` 的四个 handler（Commit/Pick/Remove/BackspaceDelete）：带引号的子事件派发，载荷是多行 `json.stringify` 记录字面量。报 `source.syntax: module tag_input::tag_input: expected fn, found widget` | 待裁定：属把现成组件包搬上受检面的新集成 |
| ⑦ 内联片段里的下标元素字段读（④ 之后出现，**未动**） | `source.view-escape: app::app:2:1: a whole owned element is a view, not a value`：NoteRow 内联后 `note.title` 成为 `(.store.notes[k]).title`，包面要求经字段投影读 | 待定 |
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

- [x] **T-01｜work｜冻结三道墙的最小复现与落点**。（2026-11-26 收据见 §9；墙②的判断已更正，另发现第四道墙 `view fn`）。在 worktree `D:/autostack/.wt/lang-1146/auto-lang`（跨仓时 `bash scripts/new-wt-group.sh lang-1146 --branch plan-1146-dev`）内，对每道墙取 015 的最小片段，读通门代码，定「补能力 / 接线 / 内联」及各墙的仓归属。
- [ ] **T-02｜work｜墙①**：列表 model 字段进事件程序编译面与运行时。
- [x] **T-03｜work｜墙②**：auto-ui `ace_back_api.rs` 准入 PATCH 与 `[]str` 请求体参数（收据见 §9）。
- [ ] **T-04｜work｜墙③**：回放车道同组件 handler 调用展开，宿主通道调用保持拒。
- [ ] **T-05｜work｜V-04 实跑**：015 六 handler 链回放与回归组。
- [ ] **T-06｜review｜独立复审**：逐项核 AC-01..03、反例与实际 diff。
- [ ] **T-07｜merge**：落主、规范沉淀、归档清理，向 985 交 W1 行。

## 复审记录

2026-11-26 stage: goal | plan_id: PLAN-1146 | plan_revision: r1 | round: 4 | from: work | to: work | status: executing | outcome: pass（用户裁定，未施工）| next: work

**用户裁定（2026-11-26）**：第六道墙（受检包面不收 `json.stringify` 记录字面量里以 handler 局部变量为值的字段）与第七道墙（`view fn` 内联后的下标元素字段读触发 `source.view-escape`）**并入本计划继续**，直至 015 原样源回放取得 frames≥1、errors=0 的收据。本条只记录裁定，本轮未改产品代码；四处已验修复仍在 `plan-1146-dev` 分支。会话目标当前为暂停，恢复后从第六道墙开工。auto-ui 取号建 U 组后继计划一项尚未裁定。

2026-11-26 stage: work | plan_id: PLAN-1146 | plan_revision: r1 | round: 3 | task_ids: T-01 | outcome: partial（又过两道墙，015 仍不可装载；第六道墙待裁定）| worktree: D:/autostack/.wt/lang-1146/{auto-lang,auto-ui,auto-down,auto-web} | commits: auto-lang `7c1b8f973`；auto-ui `ba8af2dc` / `c2daa472` / `63a25b43`（基面 `1e004fc3`）| next: user

**范围说明**：`view fn` 与兄弟单元组件包装配不在本计划立项时列的三道墙里，是 T-01 逐墙推进实测出来的。两处修复按「开工到 T-05」的授权做了，都留在工作树分支，未合入、未走独立复审；你若不要，整支丢弃即可，master 上没有产品代码改动。

**④ `view fn` 调用点内联（auto-ui `c2daa472`）**：包面 prep 的 `prepare_store_units` 逐单元先过 `inline_view_fns`——行首的 `view fn Name(p: T, …) { … }` 声明摘除，独占一行的调用 `Name(key: expr, …)` 换成片段体；形参名换成 `(实参)`（跳过字符串与行注释，属性键位不换），片段里没被形参覆盖的名字（015 的循环变量 `k`）原样保留。形状推不出（缺实参、调用行带尾随记号、声明畸形）一律原样留着，由 AGE 具名拒。单测 `view_fn_tests` 4/4（正例、缺实参反例、畸形声明与注释内声明、带尾随记号的调用）。实跑：`view is not part of this source profile` 不再出现。**只覆盖 015 的 NoteRow 一种形状**；片段体内再调用别的片段、位置实参混用等只有代码路径没有语料验证。

**⑤ 兄弟单元的组件包装配（auto-ui `63a25b43`）**：`load_front_package` 原先只从入口单元（`units[0]`）收集 `use { package: }`，改为对每个 `app` 单元取候选后逐个 `append_widget_packages`（解析不出候选的单元跳过，`append_package_sources` 本身按包名＋模块 id 去重）。没有新增单测；验证是实跑（`missing project component package tag_input` 不再出现）和受影响 lib 测试。

**受影响回归（auto-ui）**：`cargo test -p auto-ui-runtime --features ace-bridge --lib -- widget_packages ace_route ace_back_api view_fn_tests plan120_widget plan117 package_units`：19/19。auto-lang：`cargo t ace-source`（先 `--prepare-only`）1135 例中 1133 过、2 败、1 跳过，2 败与 round 2 的基面既有红相同。auto-ui 的固定组与真窗测试本轮未跑。

**015 回放（`--project`，工作树二进制）**：④ ⑤ 之后退出 4，首个阻断 = 表中⑥：`source.syntax: module tag_input::tag_input: expected fn, found widget @Span { start: 1359, end: 1365 }`。`--source` 组件面在 round 2 之后未再重跑（墙①未动）。

**⑥ 的定位（round 3 续，更正）**：上文「widget 头部（带默认值的 props、带引号消息名）不受检」是误判——头部写法与已在受检面跑通的 CommandPalette/FileDialog/TreeView 相同。在工作树里对 `tag_input.at` 做删除二分（文件已逐字节恢复）：删掉整个 `on` 块后该报错消失；只保留单个 handler 时，发 `."changed"(json.stringify({ … }))` 的四个（Commit/Pick/Remove/BackspaceDelete）仍报，其余四个（Tick/Edit/Move/Dismiss）不报。二分输出里逐行删除的结果受括号配平干扰，只取「按 handler 整体」这一层结论。

**⑥ 的进一步定位（探针，临时改动后文件逐字节恢复）**：不是行布局，也不是带引号的事件名——把载荷换成字符串字面量、或 `json.stringify("x")`、或 `json.stringify({a: 1})` 都能过。不收的是记录字面量里**以 handler 局部变量为值的字段**：首个载荷 `{ instanceToken: .instance_token, seq: .seq, contextId: .target, baseRevision: .base_revision, action: "add", tag: clean, tags: arr }` 里去掉 `tag: clean`（`clean` 是局部变量）后语法报错消失；model 字段读、字符串字面量、局部列表 `tags: arr` 单独都不是阻断。把载荷先赋给 `var`/`let` 局部再派发仍然不收，所以不是「实参位置」的问题。去掉 `instanceToken` 那一项的探针输出是另一种报错，属于探针自身改坏，不作结论。

**⑦**：⑥ 不报的那些组合下，首个阻断变成 `source.view-escape`（表中⑦），来自 ④ 内联后的 `(.store.notes[k]).title`。

**停在这里的理由**：⑥ 不在 015 的源里，而在 `packages/tag-input`（PLAN-097 交付、为 VM 面所写）的 handler 里；⑦ 说明 ④ 之后 015 自身还有下一条。继续做等于把现成组件包和 015 的列表读法逐条搬上受检面，影响面超出本计划。是否并入本计划、另立计划、或把 015 的 AV 行改按其他口径验收，需要你定。

证据：`plan-artifacts/plan-1146/`（t04-viewfn-lib.log、t05-lib-affected.log、t03-ace-source.log、015-project-{3,4}.log、`bisect/report-sections.txt`、`bisect/report-per-arm.txt`、`bisect/report-emit{,2,3}.txt`）。

2026-11-26 stage: work | plan_id: PLAN-1146 | plan_revision: r1 | round: 2 | task_ids: T-01/T-03 | outcome: partial（两处修复已在工作树分支提交；015 仍不可装载，新增第四道墙待裁定）| worktree: D:/autostack/.wt/lang-1146/{auto-lang,auto-ui,auto-down,auto-web} | commits: auto-lang `7c1b8f973`（基面 `19de9ab7b`）/ auto-ui `ba8af2dc`（基面 `1e004fc3`）| next: user

**T-01 落点（实测，逐墙推进）**

| 序 | 首个阻断 | 落点 | 状态 |
|---|---|---|---|
| ② | `source.age.back-api: … unsupported checked signature for toggle_pin` | auto-ui `ace_back_api.rs` `write_binding`：方法集无 PATCH；请求体参数无文本列表 | 已修 |
| — | `source.age.store-import: cannot project Store declarations in app::sidebar: view is not part of this source profile` | auto-lang `packages.rs` `declares_age_store`：纯文本预筛把注释里的「store＋空白」当成 Store 声明，单元被强制走 Store 声明投影，遇到兄弟 `view` 声明即整包拒 | 已修（计划外的缺陷） |
| ④ | `source.unsupported: module app::sidebar: view is not part of this source profile @3382` | `sidebar.at:40` 的 `view fn NoteRow(note: Note, active: bool)`：调用点内联，体内隐式引用调用方的循环变量 `k` | **未动，待裁定** |

墙①（`--source` 组件面的 `st_notes is []Note`）与墙③（场景重放车道的 handler 调用）本轮没有走到：015 是多单元包，走包面 `--project`；原先记的 `.SeedVocab()` 位于 store 自身 handler 内，本路径尚未到达。`--source` 组件面在两处修复后未重跑。

**T-03 收据**：`write_binding` 增加 `PATCH → Http.patch_json` 与 `("[]str" | "List<str>", Body) → List<Str>`。新增 `plan1146_patch_endpoints_and_text_list_bodies_are_bound`（正例：PATCH 绑定、`?Note` 的 nil 分支、`List<Str>` 参数与 `{tags: arg1}` 载荷）和 `plan1146_a_text_list_outside_the_body_is_still_unsupported`（反例：查询位置的 `[]str` 仍具名拒）。`cargo test -p auto-ui-runtime --features ace-bridge --lib ace_back_api`：7/7。PATCH 与列表载荷在真实 HTTP 代理上的实际收发本轮未验（015 未装载到该步）。

**Store 预筛修复收据**：`declares_age_store` 只认行首（仅空白前导）的 `store`。新增两条单测。`cargo test -p ace-core --lib`：114 过 2 败 1 忽略；2 败（`age_package_legacy_list_default_types_match_their_elements`、`packages_reject_private_access_const_assign_store_export_and_templates`）在基面 stash 对照下同样失败，非本改动引入。`cargo test -p ace-core --test conformance -- plan116 plan111 store_age age_store`：65/65。未跑 `cargo t` 固定组。

**015 回放（工作树二进制，`--project`）**：修②后 → Store 预筛误判；再修预筛后 → `view fn`。仍退出 4，未取得收据。

**工作树补建**：auto-ui 的路径依赖按组内 `../auto-web` 解析，首次构建失败后补建 auto-web detached 树（`5d97406`，wt-guard clean）。

证据：`plan-artifacts/plan-1146/`（t03-lib.log、t01-core-lib-all.log、t01-core-lib-base.log、t01-conformance.log、015-project-{1,2}.log）。


## 待澄清事项

- 墙②的仓归属已由用户裁定（2026-11-26）：本计划在 auto-ui 侧做最小改动。T-01 更正：墙②是 PATCH 方法与 `[]str` 请求体参数，不是 `?T` 返回签名。
- **待裁定**：第六道墙（`packages/tag-input` 里 `."changed"(json.stringify({ … }))` 形式的带载荷子事件派发不受检 AGE 包面文法）及其后的第七道墙怎么承接——并入本计划、另立计划、或 015 改按其他口径验收。
- 墙③的边界：`store.<Msg>(args)` 已由 105 内联；`.Init` 里这类调用是否同一机制可直接覆盖，T-01 核实后再定是否需要新语义。


2026-11-26 stage: work | plan_id: PLAN-1146 | plan_revision: r1 | round: 1 | from: drafting | to: work | status: executing | outcome: pass（用户确认计划并授权开工到 T-05；墙②由本计划在 auto-ui 侧做最小改动）| worktree: D:/autostack/.wt/lang-1146/{auto-lang,auto-ui,auto-down} | branch: plan-1146-dev×2 | base: auto-lang `19de9ab7b` / auto-ui `1e004fc3` | next: T-01
